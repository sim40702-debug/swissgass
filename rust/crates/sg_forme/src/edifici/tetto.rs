//! Tetti: dalle falde dello scheletro (o, se la pianta è troppo storta, da due falde semplici) a gronde, colmi, timpani,
//! canali, tegole; oppure tetto piatto con parapetto.

use super::guscio::{Guscio, Modo, Vernice};
use super::pianta::Pianta;
use super::scheletro::scheletro;
use crate::forma::dentro;
use crate::strato::Strato;
use glam::{DVec2, Vec2, Vec3};

pub struct Falda {
    pub punti: Vec<Vec3>,
    pianta: Vec<Vec2>,
    /// Quota = x * a + z * b + c.
    piano: [f32; 3],
    /// Direzione della gronda (le file di tegole le sono parallele).
    pub asse: Vec2,
    /// Verso la salita.
    pub sale: Vec2,
    pub pendenza: f32,
}

/// Un pezzo del bordo del tetto, da sinistra a destra visto da fuori.
#[derive(Clone, Copy, Debug)]
pub struct Bordo {
    pub a: Vec3,
    pub b: Vec3,
    pub n: Vec2,
    pub lato: usize,
    pub gronda: bool,
}

#[derive(Default)]
pub struct Tetto {
    pub falde: Vec<Falda>,
    /// Terrazze piatte in cima a tetti troppo larghi.
    pub cime: Vec<Vec<Vec3>>,
    pub bordi: Vec<Bordo>,
    pub colmi: Vec<(Vec3, Vec3)>,
    pub colmo: f32,
}

/// Come si vuole il tetto a falde.
#[derive(Clone, Debug)]
pub struct Voluto {
    /// Lati con il timpano.
    pub timpani: Vec<bool>,
    pub cima: f32,
    pub pendenza: f32,
    /// Altezza vera del colmo sulla gronda, se si sa.
    pub alzata: Option<f32>,
    /// Il colmo non sale oltre (m sopra la gronda).
    pub massima: f32,
    /// Sporto di gronda e di timpano.
    pub gronda: f32,
    pub sporto: f32,
}

fn area(p: &[Vec2]) -> f32 {
    crate::forma::area(p)
}

/// Contorno (positivo) allargato: `fuori[i]` = di quanto esce il lato i → i+1. `None` se si rovina.
fn allarga(p: &[Vec2], fuori: &[f32]) -> Option<Vec<Vec2>> {
    let n = p.len();
    let dir: Vec<Vec2> = (0..n)
        .map(|i| (p[(i + 1) % n] - p[i]).normalize_or(Vec2::X))
        .collect();
    let q: Vec<Vec2> = (0..n)
        .map(|i| {
            let j = (i + n - 1) % n;
            // area positiva: fuori è a destra
            let (m0, m1) = (
                Vec2::new(dir[j].y, -dir[j].x),
                Vec2::new(dir[i].y, -dir[i].x),
            );
            let det = m0.perp_dot(m1);
            if det.abs() < 0.12 {
                return p[i] + (m0 * fuori[j] + m1 * fuori[i]) / 2.0;
            }
            let (w, z) = (fuori[j], fuori[i]);
            let v = Vec2::new(w * m1.y - z * m0.y, m0.x * z - m1.x * w) / det;
            // spigolo molto acuto: la punta si accorcia
            p[i] + v.clamp_length_max(fuori[j].max(fuori[i]) * 2.2)
        })
        .collect();
    for i in 0..n {
        if (q[(i + 1) % n] - q[i]).dot(dir[i]) < 0.02 {
            return None;
        }
    }
    (area(&q) > area(p) * 0.98).then_some(q)
}

fn incrocio(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<f32> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den.abs() < 1e-6 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (-1e-3..=1.001).contains(&u)).then_some(t)
}

impl Tetto {
    /// Quota della falda sopra un punto.
    pub fn quota(&self, p: Vec2) -> Option<f32> {
        let y = |f: &Falda| p.x * f.piano[0] + p.y * f.piano[1] + f.piano[2];
        if let Some(f) = self.falde.iter().find(|f| dentro(&f.pianta, p)) {
            return Some(y(f));
        }
        self.cime
            .iter()
            .find(|c| {
                dentro(
                    &c.iter().map(|v| Vec2::new(v.x, v.z)).collect::<Vec<_>>(),
                    p,
                )
            })
            .and_then(|c| c.first().map(|v| v.y))
    }

    /// Quota del tetto lungo un muro: coppie (metri dall'inizio, quota) nei punti in cui cambia pendenza.
    pub fn profilo(&self, a: Vec2, b: Vec2) -> Vec<(f32, f32)> {
        let l = a.distance(b);
        let mut t = vec![0.0, 1.0];
        for f in &self.falde {
            let n = f.pianta.len();
            for i in 0..n {
                if let Some(k) = incrocio(a, b, f.pianta[i], f.pianta[(i + 1) % n])
                    && k > 0.01
                    && k < 0.99
                {
                    t.push(k);
                }
            }
        }
        t.sort_by(f32::total_cmp);
        t.dedup_by(|x, y| (*x - *y).abs() * l < 0.04);
        // a sinistra e a destra di ogni punto la falda può essere diversa: si media (su un tetto continuo sono uguali)
        t.iter()
            .filter_map(|k| {
                let e = (0.02 / l).min(0.2);
                let q = |k: f32| self.quota(a.lerp(b, k.clamp(e, 1.0 - e)));
                let (x, y) = (q(k - e), q(k + e));
                let v = match (x, y) {
                    (Some(x), Some(y)) => (x + y) / 2.0,
                    (Some(x), None) | (None, Some(x)) => x,
                    _ => return None,
                };
                Some((k * l, v))
            })
            .collect()
    }

    pub fn a_falde(pianta: &Pianta, v: &Voluto) -> Self {
        Self::scheletrico(pianta, v).unwrap_or_else(|| Self::semplice(pianta, v))
    }

    fn scheletrico(pianta: &Pianta, v: &Voluto) -> Option<Self> {
        let n = pianta.lati.len();
        // i lati della pianta girano al contrario di quelli dello scheletro
        let lato = |k: usize| n - 1 - k;
        let p: Vec<Vec2> = (0..n).map(|k| pianta.lati[lato(k)].b).collect();
        let vel: Vec<f64> = (0..n)
            .map(|k| if v.timpani[lato(k)] { 0.0 } else { 1.0 })
            .collect();
        if vel.iter().all(|v| *v == 0.0) {
            return None;
        }
        let fuori: Vec<f32> = (0..n)
            .map(|k| {
                let l = lato(k);
                if !v.timpani[l] {
                    v.gronda
                } else if pianta.lati[l].attaccato(v.cima - 1.0) > 0.3 {
                    0.0
                } else {
                    v.sporto
                }
            })
            .collect();
        let (g, q) = match allarga(&p, &fuori) {
            Some(q) => (v.gronda, q),
            None => (0.0, p.clone()),
        };
        let d: Vec<DVec2> = q.iter().map(|p| p.as_dvec2()).collect();
        let mut pend = v.pendenza;
        let mut s = scheletro(&d, &vel, f64::INFINITY)?;
        let alto = s.tempo as f32 - g;
        if let Some(a) = v.alzata {
            pend = (a / alto.max(0.5)).clamp(0.1, 0.95);
        }
        let massima = v.alzata.map_or(v.massima, |a| a.max(1.0) * 1.05);
        if alto * pend > massima {
            // prima si abbassa la pendenza, poi si taglia la cima
            pend = pend.min((massima / alto).max(pend * 0.72));
            if alto * pend > massima * 1.02 {
                s = scheletro(&d, &vel, (massima / pend + g) as f64)?;
            }
        }
        let y = |t: f64| v.cima + pend * (t as f32 - g);
        let punto = |q: &(DVec2, f64)| Vec3::new(q.0.x as f32, y(q.1), q.0.y as f32);
        let mut t = Self::default();
        for f in &s.falde {
            let l = &pianta.lati[lato(f.lato)];
            let punti: Vec<Vec3> = f.punti.iter().map(punto).collect();
            if vel[f.lato] == 0.0 {
                // il lato di timpano: il bordo sale e scende lungo la falda
                let m = punti.len();
                for i in 1..m {
                    let (a, b) = (punti[i], punti[(i + 1) % m]);
                    if a.distance(b) > 0.03 {
                        t.bordi.push(Bordo {
                            a,
                            b,
                            n: l.n,
                            lato: lato(f.lato),
                            gronda: false,
                        });
                    }
                }
                continue;
            }
            if punti.len() < 3 {
                continue;
            }
            t.bordi.push(Bordo {
                a: punti[1],
                b: punti[0],
                n: l.n,
                lato: lato(f.lato),
                gronda: true,
            });
            let sale = -l.n;
            t.falde.push(Falda {
                pianta: punti.iter().map(|q| Vec2::new(q.x, q.z)).collect(),
                piano: [
                    sale.x * pend,
                    sale.y * pend,
                    punti[0].y - pend * sale.dot(Vec2::new(punti[0].x, punti[0].z)),
                ],
                punti,
                asse: l.u,
                sale,
                pendenza: pend,
            });
        }
        t.cime = s
            .cime
            .iter()
            .map(|c| {
                c.iter()
                    .map(|q| Vec3::new(q.x as f32, y(s.tempo), q.y as f32))
                    .collect()
            })
            .collect();
        t.colmo = y(s.tempo);
        for (p, lati) in &s.spigoli {
            if lati.iter().any(|l| vel[*l] == 0.0) {
                continue;
            }
            let (a, b) = (punto(&p[0]), punto(&p[1]));
            let m = (a + b) / 2.0;
            let d = Vec2::new(b.x - a.x, b.z - a.z).normalize_or(Vec2::X);
            let f = Vec2::new(-d.y, d.x) * 0.2;
            let m2 = Vec2::new(m.x, m.z);
            let basso = |q: Vec2| t.quota(q).is_none_or(|y| y < m.y + 0.005);
            // le converse (angoli rientranti) non hanno tegole di colmo
            if basso(m2 + f) && basso(m2 - f) {
                t.colmi.push((a, b));
            }
        }
        Some(t)
    }

    /// Due falde lungo l'asse della pianta, qualunque forma abbia: il ripiego quando lo scheletro non riesce.
    fn semplice(pianta: &Pianta, v: &Voluto) -> Self {
        let n = pianta.lati.len();
        let p: Vec<Vec2> = (0..n).map(|k| pianta.lati[n - 1 - k].b).collect();
        let (u, m, c) = super::pianta::rettangolo(&p);
        let w = Vec2::new(-u.y, u.x);
        let alzata = v.alzata.unwrap_or((m.y * v.pendenza).min(v.massima));
        let pend = alzata / m.y.max(0.5);
        let q = allarga(&p, &vec![v.sporto.min(v.gronda); n]).unwrap_or_else(|| p.clone());
        let mut t = Self {
            colmo: v.cima + alzata,
            ..Default::default()
        };
        let quota = |q: Vec2| v.cima + alzata - pend * (q - c).dot(w).abs();
        for segno in [1.0f32, -1.0] {
            let mut meta = Vec::new();
            for i in 0..n {
                let (a, b) = (q[i], q[(i + 1) % n]);
                let (da, db) = ((a - c).dot(w) * segno, (b - c).dot(w) * segno);
                if da >= 0.0 {
                    meta.push(a);
                }
                if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                    meta.push(a + (b - a) * (da / (da - db)));
                }
            }
            if meta.len() < 3 {
                continue;
            }
            let sale = -w * segno;
            t.falde.push(Falda {
                punti: meta
                    .iter()
                    .map(|q| Vec3::new(q.x, quota(*q), q.y))
                    .collect(),
                pianta: meta,
                piano: [
                    sale.x * pend,
                    sale.y * pend,
                    v.cima + alzata - pend * sale.dot(c),
                ],
                asse: u,
                sale,
                pendenza: pend,
            });
        }
        for i in 0..n {
            let (a, b) = (q[(i + 1) % n], q[i]);
            let l = &pianta.lati[n - 1 - i];
            let mut tagli = vec![a, b];
            let (da, db) = ((a - c).dot(w), (b - c).dot(w));
            if da * db < -0.01 {
                tagli.insert(1, a + (b - a) * (da / (da - db)));
            }
            for k in tagli.windows(2) {
                let f = |q: Vec2| Vec3::new(q.x, quota(q), q.y);
                let (a, b) = (f(k[0]), f(k[1]));
                t.bordi.push(Bordo {
                    a,
                    b,
                    n: l.n,
                    lato: n - 1 - i,
                    gronda: (a.y - b.y).abs() < 0.02 * a.distance(b),
                });
            }
        }
        t
    }
}

/// Con che cosa è fatto il tetto.
#[derive(Clone, Copy, Debug)]
pub struct Copertura {
    pub sopra: Vernice,
    pub sotto: Vernice,
    pub bordo: Vernice,
    pub canale: Option<Vernice>,
    pub spesso: f32,
    pub colmi: bool,
    pub travetti: bool,
}

impl Copertura {
    pub fn nuova(strato: Strato, colore: [f32; 3], sotto: Vernice, bordo: Vernice) -> Self {
        Self {
            sopra: Vernice::nuova(strato).colore(colore).modo(Modo::Tetto),
            sotto,
            bordo,
            canale: Some(Vernice::nuova(Strato::Metallo).esa(0x7a5a48)),
            spesso: 0.16,
            colmi: true,
            travetti: false,
        }
    }
}

/// Dettaglio con cui si disegna una casa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Livello {
    Vicino,
    Medio,
    Lontano,
}

pub fn disegna(g: &mut Guscio, t: &Tetto, c: &Copertura, liv: Livello) {
    let su = Vec3::Y * c.spesso;
    for f in &t.falde {
        let sopra: Vec<Vec3> = f.punti.iter().map(|p| *p + su).collect();
        g.poligono(&sopra, true, f.asse, &c.sopra, 1.0);
        if liv == Livello::Vicino {
            g.poligono(&f.punti, false, f.asse, &c.sotto, 0.5);
        }
    }
    for cima in &t.cime {
        let sopra: Vec<Vec3> = cima.iter().map(|p| *p + su).collect();
        let v = Vernice::nuova(Strato::TettoPiatto)
            .esa(0x7c7871)
            .modo(Modo::Tetto);
        g.poligono(&sopra, true, Vec2::X, &v, 1.0);
    }
    if liv == Livello::Lontano {
        return;
    }
    for b in &t.bordi {
        // spessore delle tegole visto di taglio
        g.quadro([b.a, b.b, b.b + su, b.a + su], &c.bordo, 0.85);
    }
    if liv != Livello::Vicino {
        return;
    }
    if c.travetti {
        // le teste dei travetti, una ogni 85 cm: da sotto la gronda si legge la struttura
        for b in t.bordi.iter().filter(|b| b.gronda) {
            let l = b.a.distance(b.b);
            let n = ((l - 1.4) / 0.85).floor().max(0.0) as usize;
            let u = (b.b - b.a) / l.max(1e-3);
            let dentro_ = -Vec3::new(b.n.x, 0.0, b.n.y);
            let pend = t.falde.first().map_or(0.4, |f| f.pendenza);
            let sale = (dentro_ + Vec3::Y * pend).normalize();
            let giu = u.cross(sale);
            let giu = if giu.y > 0.0 { -giu } else { giu };
            for k in 0..n {
                let s = (l - (n - 1) as f32 * 0.85) / 2.0 + k as f32 * 0.85;
                let m = b.a + u * s + sale * 0.4 + giu * 0.035;
                // terna destrorsa: u, giù, il resto
                let z = u.cross(giu);
                g.scatola(
                    m,
                    u * 0.045,
                    giu * 0.035,
                    z * 0.38,
                    &c.sotto,
                    0b01_1111,
                    0.6,
                );
            }
        }
    }
    if let Some(can) = &c.canale {
        for b in t
            .bordi
            .iter()
            .filter(|b| b.gronda && b.a.distance(b.b) > 0.8)
        {
            let n = Vec3::new(b.n.x, 0.0, b.n.y);
            canale(
                g,
                b.a + n * 0.01 + Vec3::Y * 0.1,
                b.b + n * 0.01 + Vec3::Y * 0.1,
                n,
                can,
            );
        }
    }
    if c.colmi {
        for (a, b) in &t.colmi {
            colmo(g, *a + su, *b + su, &c.sopra);
        }
    }
}

/// Coltre di neve sulle falde, con il suo spessore lungo i bordi.
pub fn neve(g: &mut Guscio, t: &Tetto, spesso: f32) {
    const ALTA: f32 = 0.2;
    let su = Vec3::Y * spesso;
    for f in &t.falde {
        let p: Vec<Vec3> = f.punti.iter().map(|p| *p + su).collect();
        g.neve_falda(&p, f.asse, ALTA);
    }
    for b in &t.bordi {
        g.neve_bordo(b.a + su, b.b + su, ALTA);
    }
}

/// Canale di gronda a mezzo tondo: fuori e dentro.
fn canale(g: &mut Guscio, a: Vec3, b: Vec3, n: Vec3, v: &Vernice) {
    const R: f32 = 0.075;
    const LATI: usize = 4;
    let c = |q: Vec3, k: usize| {
        let t = std::f32::consts::PI * k as f32 / LATI as f32;
        q + n * (R - R * t.cos()) - Vec3::Y * (R * t.sin())
    };
    for k in 0..LATI {
        // da sotto si vede il fuori; da sopra, dentro, basta un fondo solo
        g.quadro(
            [c(a, k + 1), c(b, k + 1), c(b, k), c(a, k)].map(|p| p),
            &v.per(0.9),
            0.8,
        );
    }
    let fondo = Vec3::Y * -0.04;
    g.quadro(
        [
            a + n * (2.0 * R) + fondo,
            b + n * (2.0 * R) + fondo,
            b + fondo,
            a + fondo,
        ],
        &v.per(0.35),
        0.4,
    );
}

/// Tegole di colmo: mezzo tubo appoggiato sullo spigolo.
fn colmo(g: &mut Guscio, a: Vec3, b: Vec3, v: &Vernice) {
    let d = (b - a).normalize_or(Vec3::X);
    let l = a.distance(b);
    if l < 0.3 {
        return;
    }
    let lato = d.cross(Vec3::Y).normalize_or(Vec3::Z);
    let su = lato.cross(d);
    let r = 0.12;
    let q = |p: Vec3, k: usize| {
        let t = std::f32::consts::PI * (k as f32 / 3.0);
        p + lato * (r * t.cos()) + su * (r * t.sin() * 0.8 - 0.02)
    };
    for k in 0..3 {
        let p = [q(a, k), q(b, k), q(b, k + 1), q(a, k + 1)];
        let (v0, v1) = (k as f32 * 0.12, (k + 1) as f32 * 0.12);
        g.quattro(
            p,
            [
                Vec2::new(v0, 0.0),
                Vec2::new(v0, l),
                Vec2::new(v1, l),
                Vec2::new(v1, 0.0),
            ],
            v,
            [0.0; 4],
            [1.0; 4],
        );
    }
}

/// Contorno rientrato di `quanto` verso l'interno (stesso numero di punti), per parapetti e cornicioni.
pub fn rientra(pianta: &Pianta, quanto: f32) -> Vec<Vec2> {
    let n = pianta.lati.len();
    (0..n)
        .map(|i| {
            let (l, m) = (&pianta.lati[pianta.prima(i)], &pianta.lati[i]);
            let det = l.n.perp_dot(m.n);
            if det.abs() < 0.12 {
                return m.a - (l.n + m.n) * (quanto / 2.0);
            }
            let v = Vec2::new(m.n.y - l.n.y, l.n.x - m.n.x) / det;
            m.a - (v * quanto).clamp_length_max(quanto.abs() * 2.5)
        })
        .collect()
}

/// Tetto piatto: superficie di ghiaia dentro un parapetto spesso, con la copertina di lamiera.
pub fn piatto(
    g: &mut Guscio,
    pianta: &Pianta,
    cima: f32,
    sotto: f32,
    muro: &Vernice,
    sopra: &Vernice,
    copertina: &Vernice,
    liv: Livello,
) -> f32 {
    let n = pianta.lati.len();
    if liv == Livello::Lontano {
        let p: Vec<Vec3> = pianta.punti().map(|p| Vec3::new(p.x, cima, p.y)).collect();
        g.poligono(&p, true, pianta.asse, sopra, 1.0);
        return cima;
    }
    let q = cima - sotto;
    let interno = rientra(pianta, 0.24);
    let p: Vec<Vec3> = interno.iter().map(|p| Vec3::new(p.x, q, p.y)).collect();
    g.poligono(&p, true, pianta.asse, sopra, 0.9);
    let esterno = rientra(pianta, -0.05);
    let v = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    for i in 0..n {
        let j = (i + 1) % n;
        let (e, f) = (esterno[i], esterno[j]);
        let (a, b) = (interno[i], interno[j]);
        // sopra e fronte della copertina, poi il parapetto visto da dentro
        g.quadro(
            [
                v(e, cima + 0.03),
                v(f, cima + 0.03),
                v(b, cima + 0.03),
                v(a, cima + 0.03),
            ],
            copertina,
            1.0,
        );
        g.quadro(
            [
                v(e, cima - 0.05),
                v(f, cima - 0.05),
                v(f, cima + 0.03),
                v(e, cima + 0.03),
            ],
            copertina,
            1.0,
        );
        g.quadro(
            [v(b, q), v(a, q), v(a, cima + 0.03), v(b, cima + 0.03)],
            muro,
            0.75,
        );
    }
    q
}

#[cfg(test)]
mod prove {
    use super::super::pianta::prove::deserto;
    use super::*;

    fn casa(p: &[(f32, f32)]) -> Pianta {
        let c: Vec<Vec2> = p.iter().map(|q| Vec2::new(q.0, q.1)).collect();
        Pianta::nuova(&c, &[], &[], &deserto(), 0.0).unwrap()
    }
    fn voluto(n: usize) -> Voluto {
        Voluto {
            timpani: vec![false; n],
            cima: 6.0,
            pendenza: 0.5,
            alzata: None,
            massima: 5.0,
            gronda: 0.6,
            sporto: 0.3,
        }
    }

    #[test]
    fn padiglione_e_timpani() {
        let p = casa(&[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]);
        let t = Tetto::a_falde(&p, &voluto(4));
        assert_eq!(t.falde.len(), 4);
        assert!((t.colmo - 8.0).abs() < 0.05, "{}", t.colmo);
        // sul filo del muro il tetto è alla quota di gronda
        assert!((t.quota(Vec2::new(6.0, 0.01)).unwrap() - 6.0).abs() < 0.02);
        assert!((t.quota(Vec2::new(6.0, 4.0)).unwrap() - 8.0).abs() < 0.05);
        let mut v = voluto(4);
        for (i, l) in p.lati.iter().enumerate() {
            v.timpani[i] = l.l < 9.0;
        }
        let t = Tetto::a_falde(&p, &v);
        assert_eq!(t.falde.len(), 2);
        let corto = p.lati.iter().find(|l| l.l < 9.0).unwrap();
        let q = t.profilo(corto.a, corto.b);
        assert_eq!(q.len(), 3, "{q:?}");
        assert!((q[1].1 - 8.0).abs() < 0.05 && (q[1].0 - 4.0).abs() < 0.05);
        assert_eq!(t.colmi.len(), 1);
    }

    #[test]
    fn alzata_vera_e_tetto_largo() {
        let p = casa(&[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]);
        let t = Tetto::a_falde(
            &p,
            &Voluto {
                alzata: Some(3.0),
                ..voluto(4)
            },
        );
        assert!((t.colmo - 9.0).abs() < 0.05);
        let p = casa(&[(0.0, 0.0), (50.0, 0.0), (50.0, 40.0), (0.0, 40.0)]);
        let t = Tetto::a_falde(&p, &voluto(4));
        assert_eq!(t.cime.len(), 1);
        assert!(t.colmo < 11.3);
    }

    #[test]
    fn il_disegno_e_valido() {
        let p = casa(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 8.0),
            (8.0, 8.0),
            (8.0, 18.0),
            (0.0, 18.0),
        ]);
        let t = Tetto::a_falde(&p, &voluto(6));
        let v = Vernice::nuova(Strato::Bianco);
        let mut g = Guscio::default();
        disegna(
            &mut g,
            &t,
            &Copertura::nuova(Strato::Coppi, [0.4, 0.2, 0.1], v, v),
            Livello::Vicino,
        );
        piatto(&mut g, &p, 6.0, 0.5, &v, &v, &v, Livello::Vicino);
        assert!(g.controlla().is_ok());
        // cinque spigoli in fuori e un colmo ad angolo (due pezzi); la conversa non ha tegole di colmo
        assert_eq!(t.colmi.len(), 7, "{:?}", t.colmi);
    }
}
