//! Superfici d'acqua: laghi e stagni piatti, fiumi e torrenti che seguono il letto.

use crate::forma::{area, triangola};
use glam::{DVec2, Vec2};
use sg_dati::formato::{Fiume, Specchio};
use std::collections::HashMap;

/// Sotto questa larghezza (m) un corso d'acqua non si disegna: il suo letto è più stretto del passo delle quote (4 m), non
/// c'è nel terreno, e l'acqua affiorerebbe a pezzi bianchi nei prati e lungo le strade.
pub const RUSCELLO: f32 = 4.0;

/// Acqua: posizioni (x, z rispetto all'origine data, y = quota), corrente (m/s nel piano), profondità stimata a riva.
#[derive(Clone, Debug, Default)]
pub struct Acqua {
    pub posizioni: Vec<[f32; 3]>,
    /// Velocità della corrente (x, z); zero per i laghi.
    pub corrente: Vec<[f32; 2]>,
    /// x = distanza laterale dal bordo in metri (99 per i laghi), y = metri lungo il fiume.
    pub uv: Vec<[f32; 2]>,
    pub indici: Vec<u32>,
}

fn locali(p: &[[f64; 2]], o: DVec2) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = p
        .iter()
        .map(|q| Vec2::new((q[0] - o.x) as f32, (q[1] - o.y) as f32))
        .collect();
    v.dedup_by(|a, b| a.distance_squared(*b) < 1e-4);
    if v.len() > 1 && v[0].distance_squared(v[v.len() - 1]) < 1e-4 {
        v.pop();
    }
    v
}

/// Unisce i buchi (isole) al contorno con un taglio, così si può triangolare come un poligono solo.
fn con_buchi(mut contorno: Vec<Vec2>, buchi: Vec<Vec<Vec2>>) -> Vec<Vec2> {
    if area(&contorno) < 0.0 {
        contorno.reverse();
    }
    let mut buchi: Vec<Vec<Vec2>> = buchi.into_iter().filter(|b| b.len() >= 3).collect();
    for b in &mut buchi {
        if area(b) > 0.0 {
            b.reverse();
        }
    }
    let destra = |b: &Vec<Vec2>| b.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    buchi.sort_by(|a, b| destra(b).total_cmp(&destra(a)));
    for b in buchi {
        let Some(k) = (0..b.len()).max_by(|i, j| b[*i].x.total_cmp(&b[*j].x)) else {
            continue;
        };
        let p = b[k];
        // punto del contorno più vicino che si vede dal buco
        let n = contorno.len();
        let taglia = |q: Vec2| {
            (0..n).any(|i| {
                let (a, c) = (contorno[i], contorno[(i + 1) % n]);
                if a == q || c == q {
                    return false;
                }
                let s = |u: Vec2, v: Vec2, w: Vec2| (v - u).perp_dot(w - u);
                s(p, q, a) * s(p, q, c) < 0.0 && s(a, c, p) * s(a, c, q) < 0.0
            })
        };
        let mut ordine: Vec<usize> = (0..n).collect();
        ordine.sort_by(|i, j| {
            contorno[*i]
                .distance_squared(p)
                .total_cmp(&contorno[*j].distance_squared(p))
        });
        let m = ordine
            .iter()
            .copied()
            .take(60)
            .find(|i| !taglia(contorno[*i]))
            .unwrap_or(ordine[0]);
        let mut nuovo = contorno[..=m].to_vec();
        nuovo.extend((0..=b.len()).map(|i| b[(k + i) % b.len()]));
        nuovo.extend_from_slice(&contorno[m..]);
        contorno = nuovo;
    }
    contorno
}

/// Un lago o uno stagno; se la quota non è nota segue il terreno.
pub fn specchio(s: &Specchio, origine: DVec2, terreno: &dyn Fn(f64, f64) -> f64) -> Acqua {
    let mut a = Acqua::default();
    let c = con_buchi(
        locali(&s.contorno, origine),
        s.buchi.iter().map(|b| locali(b, origine)).collect(),
    );
    if c.len() < 3 {
        return a;
    }
    // Senza quota è un fiume largo: il contorno sta sulla sponda, più alta dell'acqua. Il pelo dell'acqua è il punto più
    // basso lì attorno, lisciato lungo il fiume perché scenda piano.
    let quote: Vec<f64> = match s.quota {
        Some(q) => vec![q; c.len()],
        None => {
            let basso = |p: &Vec2| {
                let (x, z) = (p.x as f64 + origine.x, p.y as f64 + origine.y);
                let mut m = terreno(x, z);
                for k in 0..12 {
                    let (sn, cs) = (f64::from(k) / 12.0 * std::f64::consts::TAU).sin_cos();
                    for r in [8.0, 18.0, 30.0] {
                        m = m.min(terreno(x + cs * r, z + sn * r));
                    }
                }
                m
            };
            let q: Vec<f64> = c.iter().map(basso).collect();
            (0..c.len())
                .map(|i| {
                    let (mut somma, mut pesi) = (0.0, 0.0);
                    for (j, p) in c.iter().enumerate() {
                        let d2 = f64::from(p.distance_squared(c[i])) / (90.0 * 90.0);
                        if d2 < 6.0 {
                            let w = (-d2).exp();
                            somma += q[j] * w;
                            pesi += w;
                        }
                    }
                    somma / pesi + 0.3
                })
                .collect()
        }
    };
    for (p, y) in c.iter().zip(&quote) {
        a.posizioni.push([p.x, *y as f32, p.y]);
        a.corrente.push([0.0, 0.0]);
        a.uv.push([99.0, 0.0]);
    }
    for t in triangola(&c) {
        a.indici.extend(t.map(|i| i as u32));
    }
    a
}

/// Un corso d'acqua: nastro che scende con il letto e non risale mai. `tombino(x, z, quota)`: lì sopra passa una strada e
/// l'acqua scorre sotto, in un tubo.
pub fn fiume(
    f: &Fiume,
    origine: DVec2,
    terreno: &dyn Fn(f64, f64) -> f64,
    tombino: &dyn Fn(f64, f64, f64) -> bool,
) -> Acqua {
    let mut a = Acqua::default();
    if f.punti.len() < 2 {
        return a;
    }
    // Il terreno si guarda ogni 4 m, il passo delle quote: con i soli punti dei dati il nastro tagliava le gobbe del terreno e
    // spuntava qua e là come una chiazza.
    let mut p: Vec<DVec2> = vec![DVec2::from(f.punti[0])];
    for w in f.punti.windows(2) {
        let (a, b) = (DVec2::from(w[0]), DVec2::from(w[1]));
        let k = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
        let punto = |i: usize| a.lerp(b, i as f64 / k as f64);
        // com'è lì il terreno, e se ci passa sopra una strada
        let posto: Vec<(f64, bool)> = (0..=k)
            .map(|i| {
                let q = punto(i);
                let y = terreno(q.x, q.y);
                (y, tombino(q.x, q.y, y))
            })
            .collect();
        // si tengono solo i punti che servono: dove il pendio è uniforme ne bastano pochi
        let mut da = 0;
        while da < k {
            let mut al = da + 1;
            while al < k {
                let ((y0, s), (y1, _)) = (posto[da], posto[al + 1]);
                let dritto = (da..=al + 1).all(|j| {
                    let t = (j - da) as f64 / (al + 1 - da) as f64;
                    (posto[j].0 - (y0 + (y1 - y0) * t)).abs() < 0.3 && posto[j].1 == s
                });
                if !dritto {
                    break;
                }
                al += 1;
            }
            p.push(punto(al));
            da = al;
        }
    }
    let n = p.len();
    let h = f.larghezza as f64 / 2.0;
    let letto: Vec<f64> = p.iter().map(|q| terreno(q.x, q.y)).collect();
    // l'acqua va dal capo più alto a quello più basso
    let verso = if letto[0] >= letto[n - 1] { 1.0 } else { -1.0 };
    let mut quota = letto.clone();
    let mut livella = |i: usize, prima: usize| quota[i] = quota[i].min(quota[prima]);
    if verso > 0.0 {
        for i in 1..n {
            livella(i, i - 1);
        }
    } else {
        for i in (0..n - 1).rev() {
            livella(i, i + 1);
        }
    }
    let alto = (0.12 + 0.03 * f.larghezza as f64).min(0.6);
    let mut lunga = 0.0;
    for i in 0..n {
        let d = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(DVec2::X);
        let lato = DVec2::new(-d.y, d.x);
        if i > 0 {
            lunga += p[i].distance(p[i - 1]);
        }
        let j = (i + 1).min(n - 1);
        let k = i.saturating_sub(1);
        let pende = ((quota[k] - quota[j]).abs() / p[k].distance(p[j]).max(0.5)).min(0.5);
        let v = (0.35 + 5.0 * pende.sqrt()) * verso;
        for (m, l) in [-1.0, 0.0, 1.0].into_iter().enumerate() {
            let q = p[i] + lato * (h * l);
            let suolo = terreno(q.x, q.y);
            // un ruscello scavalca le piccole gobbe del terreno: sparire lì sotto lo ridurrebbe a chiazze
            let quota = if f.larghezza < 6.0 && letto[i] - quota[i] < 1.2 {
                letto[i]
            } else {
                quota[i]
            };
            // la riva bassa non resta sospesa: di traverso l'acqua segue il pendio
            let mut y = quota.min(suolo) + alto;
            if tombino(q.x, q.y, y) {
                y = y.min(suolo) - 1.0;
            }
            let q = q - origine;
            a.posizioni.push([q.x as f32, y as f32, q.y as f32]);
            a.corrente.push([(d.x * v) as f32, (d.y * v) as f32]);
            a.uv.push([if m == 1 { h as f32 } else { 0.0 }, lunga as f32]);
        }
        if i > 0 {
            let b = (i as u32 - 1) * 3;
            for m in 0..2 {
                let (x, y) = (b + m, b + m + 1);
                a.indici.extend_from_slice(&[x, y, y + 3, x, y + 3, x + 3]);
            }
        }
    }
    // rivolta verso l'alto
    for t in a.indici.chunks_exact_mut(3) {
        let [p, q, r] = [t[0], t[1], t[2]].map(|i| glam::Vec3::from(a.posizioni[i as usize]));
        if (q - p).cross(r - p).y < 0.0 {
            t.swap(1, 2);
        }
    }
    a
}

impl Acqua {
    pub fn unisci(&mut self, b: Acqua) {
        let n = self.posizioni.len() as u32;
        self.posizioni.extend(b.posizioni);
        self.corrente.extend(b.corrente);
        self.uv.extend(b.uv);
        self.indici.extend(b.indici.into_iter().map(|i| i + n));
    }

    /// Tiene solo ciò che sta nei rettangoli (x min, x max, z min, z max, rispetto alla stessa origine), tagliando i triangoli
    /// sul bordo. Due regioni vicine hanno lo stesso lago: ognuna ne disegna la sua parte e i tagli combaciano.
    pub fn ritaglia(&self, rettangoli: &[[f32; 4]]) -> Acqua {
        let mut a = Acqua::default();
        // vertici interi già copiati: solo quelli tagliati sono nuovi
        let mut copiati: HashMap<u32, u32> = HashMap::new();
        for r in rettangoli {
            let dentro =
                |p: &Punto| p.0[0] >= r[0] && p.0[0] <= r[1] && p.0[2] >= r[2] && p.0[2] <= r[3];
            for t in self.indici.chunks_exact(3) {
                let tre = [t[0], t[1], t[2]].map(|i| self.punto(i));
                if tre.iter().all(dentro) {
                    for i in t {
                        let n = *copiati.entry(*i).or_insert_with(|| a.metti(self.punto(*i)));
                        a.indici.push(n);
                    }
                    continue;
                }
                let mut pol = tre.to_vec();
                for (asse, limite, verso) in [
                    (0, r[0], 1.0f32),
                    (0, r[1], -1.0),
                    (2, r[2], 1.0),
                    (2, r[3], -1.0),
                ] {
                    let mut tagliato = Vec::with_capacity(pol.len() + 1);
                    for i in 0..pol.len() {
                        let (p, q) = (pol[i], pol[(i + 1) % pol.len()]);
                        let (dp, dq) = ((p.0[asse] - limite) * verso, (q.0[asse] - limite) * verso);
                        if dp >= 0.0 {
                            tagliato.push(p);
                        }
                        if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) {
                            let mut m = tra(p, q, dp / (dp - dq));
                            m.0[asse] = limite;
                            tagliato.push(m);
                        }
                    }
                    pol = tagliato;
                }
                if pol.len() < 3 {
                    continue;
                }
                let v: Vec<u32> = pol.into_iter().map(|p| a.metti(p)).collect();
                for i in 1..v.len() - 1 {
                    a.indici.extend_from_slice(&[v[0], v[i], v[i + 1]]);
                }
            }
        }
        a
    }

    fn punto(&self, i: u32) -> Punto {
        let i = i as usize;
        (self.posizioni[i], self.corrente[i], self.uv[i])
    }
    fn metti(&mut self, p: Punto) -> u32 {
        self.posizioni.push(p.0);
        self.corrente.push(p.1);
        self.uv.push(p.2);
        self.posizioni.len() as u32 - 1
    }
}

/// Posizione, corrente, uv.
type Punto = ([f32; 3], [f32; 2], [f32; 2]);

fn tra(p: Punto, q: Punto, t: f32) -> Punto {
    let m = |a: f32, b: f32| a + (b - a) * t;
    (
        [0, 1, 2].map(|i| m(p.0[i], q.0[i])),
        [0, 1].map(|i| m(p.1[i], q.1[i])),
        [0, 1].map(|i| m(p.2[i], q.2[i])),
    )
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn un_lago_con_isola() {
        let q = |x: f64, z: f64, l: f64| vec![[x, z], [x + l, z], [x + l, z + l], [x, z + l]];
        let s = Specchio {
            contorno: q(0.0, 0.0, 100.0),
            buchi: vec![q(40.0, 40.0, 10.0)],
            quota: Some(193.3),
        };
        let a = specchio(&s, DVec2::ZERO, &|_, _| 0.0);
        let mut tot = 0.0;
        for t in a.indici.chunks(3) {
            let [p, q, r] = [t[0], t[1], t[2]].map(|i| glam::Vec3::from(a.posizioni[i as usize]));
            let c = (q - p).cross(r - p);
            assert!(c.y >= -1e-3);
            tot += c.y / 2.0;
        }
        assert!((tot - 9900.0).abs() < 1.0, "{tot}");
    }

    #[test]
    fn un_fiume_non_risale() {
        let f = Fiume {
            larghezza: 6.0,
            punti: (0..20).map(|i| [i as f64 * 5.0, 0.0]).collect(),
        };
        let a = fiume(
            &f,
            DVec2::ZERO,
            &|x, _| 100.0 - x * 0.05 + (x * 0.7).sin(),
            &|_, _, _| false,
        );
        for w in a.posizioni.chunks(3).collect::<Vec<_>>().windows(2) {
            assert!(w[1][1][1] <= w[0][1][1] + 1e-4);
        }
    }

    #[test]
    fn due_regioni_si_dividono_lo_stesso_lago() {
        let superficie = |a: &Acqua| -> f32 {
            a.indici
                .chunks_exact(3)
                .map(|t| {
                    let [p, q, r] = [t[0], t[1], t[2]].map(|i| a.posizioni[i as usize]);
                    ((q[0] - p[0]) * (r[2] - p[2]) - (r[0] - p[0]) * (q[2] - p[2])).abs() / 2.0
                })
                .sum()
        };
        let s = Specchio {
            contorno: vec![[-70.0, -10.0], [80.0, -40.0], [60.0, 90.0], [-30.0, 50.0]],
            buchi: vec![vec![[-5.0, 5.0], [9.0, 5.0], [9.0, 17.0], [-5.0, 17.0]]],
            quota: Some(193.3),
        };
        let tutto = specchio(&s, DVec2::ZERO, &|_, _| 0.0);
        let ovest = tutto.ritaglia(&[[-1000.0, 0.0, -1000.0, 1000.0]]);
        let est = tutto.ritaglia(&[[0.0, 1000.0, -1000.0, 20.0], [0.0, 1000.0, 20.0, 1000.0]]);
        assert!(
            ovest.posizioni.iter().all(|p| p[0] <= 0.0)
                && est.posizioni.iter().all(|p| p[0] >= 0.0)
        );
        let (a, b, c) = (superficie(&tutto), superficie(&ovest), superficie(&est));
        assert!(
            b > 100.0 && c > 100.0 && (a - b - c).abs() < 0.1,
            "{a} {b} {c}"
        );
        assert!(ovest.posizioni.iter().all(|p| (p[1] - 193.3).abs() < 1e-3));
    }
}
