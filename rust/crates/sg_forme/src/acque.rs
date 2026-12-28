//! Superfici d'acqua: laghi e stagni piatti, fiumi e torrenti che seguono il letto.

use crate::forma::{area, triangola};
use glam::{DVec2, Vec2};
use sg_dati::formato::{Fiume, Specchio};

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
        let Some(k) = (0..b.len()).max_by(|i, j| b[*i].x.total_cmp(&b[*j].x)) else { continue };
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
        let m = ordine.iter().copied().take(60).find(|i| !taglia(contorno[*i])).unwrap_or(ordine[0]);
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
    let c = con_buchi(locali(&s.contorno, origine), s.buchi.iter().map(|b| locali(b, origine)).collect());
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

/// Un corso d'acqua: nastro che scende con il letto e non risale mai.
pub fn fiume(f: &Fiume, origine: DVec2, terreno: &dyn Fn(f64, f64) -> f64) -> Acqua {
    let mut a = Acqua::default();
    let n = f.punti.len();
    if n < 2 {
        return a;
    }
    let p: Vec<DVec2> = f.punti.iter().map(|q| DVec2::from(*q)).collect();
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
            let q = p[i] + lato * (h * l) - origine;
            a.posizioni.push([q.x as f32, (quota[i] + alto) as f32, q.y as f32]);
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
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn un_lago_con_isola() {
        let q = |x: f64, z: f64, l: f64| vec![[x, z], [x + l, z], [x + l, z + l], [x, z + l]];
        let s = Specchio { contorno: q(0.0, 0.0, 100.0), buchi: vec![q(40.0, 40.0, 10.0)], quota: Some(193.3) };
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
        let f = Fiume { larghezza: 6.0, punti: (0..20).map(|i| [i as f64 * 5.0, 0.0]).collect() };
        let a = fiume(&f, DVec2::ZERO, &|x, _| 100.0 - x * 0.05 + (x * 0.7).sin());
        for w in a.posizioni.chunks(3).collect::<Vec<_>>().windows(2) {
            assert!(w[1][1][1] <= w[0][1][1] + 1e-4);
        }
    }
}
