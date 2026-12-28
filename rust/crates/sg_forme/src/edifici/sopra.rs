//! Quello che sta sui tetti: comignoli, abbaini, lucernari, antenne, pannelli, macchine dell'aria, torrini.

use super::casa::{Casa, Sito};
use super::guscio::{Guscio, Modo, TUTTE, Vernice};
use super::stile::Famiglia;
use super::tetto::{Falda, Livello, Tetto};
use crate::caso::Caso;
use crate::forma::dentro;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

/// Un punto a caso ben dentro una falda: posizione e quota.
fn sulla_falda(f: &Falda, c: &mut Caso, basso: f32, alto: f32, margine: f32) -> Option<Vec3> {
    let p: Vec<Vec2> = f.punti.iter().map(|q| Vec2::new(q.x, q.z)).collect();
    let (y0, y1) = f
        .punti
        .iter()
        .fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.y), a.1.max(q.y)));
    let su = |q: Vec2| q.dot(f.sale);
    let lungo = |q: Vec2| q.dot(f.asse);
    let (s0, s1) = p.iter().fold((f32::MAX, f32::MIN), |a, q| {
        (a.0.min(su(*q)), a.1.max(su(*q)))
    });
    let (l0, l1) = p.iter().fold((f32::MAX, f32::MIN), |a, q| {
        (a.0.min(lungo(*q)), a.1.max(lungo(*q)))
    });
    if s1 - s0 < 1.0 {
        return None;
    }
    for _ in 0..8 {
        let k = c.tra(basso, alto);
        let q = f.asse * c.tra(l0 + margine, (l1 - margine).max(l0 + margine))
            + f.sale * (s0 + (s1 - s0) * k);
        let bordo = [
            f.asse * margine,
            f.asse * -margine,
            f.sale * (margine * 0.6),
            f.sale * (-margine * 0.6),
        ];
        if dentro(&p, q) && bordo.iter().all(|b| dentro(&p, q + *b)) {
            return Some(Vec3::new(q.x, y0 + (y1 - y0) * k, q.y));
        }
    }
    None
}

fn terna(f: &Falda) -> (Vec3, Vec3, Vec3) {
    // lungo la gronda, in salita sul piano, normale
    let u = Vec3::new(f.asse.x, 0.0, f.asse.y);
    let s = Vec3::new(f.sale.x, f.pendenza, f.sale.y).normalize();
    let n = u.cross(s);
    if n.y > 0.0 { (u, s, n) } else { (-u, s, -n) }
}

fn comignolo(
    g: &mut Guscio,
    casa: &Casa,
    p: Vec3,
    asse: Vec2,
    colmo: f32,
    c: &mut Caso,
    vicino: bool,
) {
    let rustico = casa.stile.famiglia == Famiglia::Rustico;
    let v = if rustico {
        Vernice::nuova(Strato::MuroRustico)
    } else {
        casa.stile.muro.per(0.92)
    };
    let u = Vec3::new(asse.x, 0.0, asse.y);
    let w = Vec3::new(-asse.y, 0.0, asse.x);
    let (a, b) = (c.tra(0.24, 0.42), c.tra(0.22, 0.3));
    let alto = (colmo - p.y).clamp(0.0, 2.2) + c.tra(0.5, 0.9);
    // terna destrorsa: u, su, z
    let z = u.cross(Vec3::Y);
    let _ = w;
    let m = p + Vec3::Y * (alto / 2.0 - 0.25);
    g.scatola(
        m,
        u * a,
        Vec3::Y * (alto / 2.0 + 0.25),
        z * b,
        &v,
        0b01_1111,
        0.95,
    );
    if !vicino {
        return;
    }
    let cima = p.y + alto;
    let q = Vec3::new(p.x, cima, p.z);
    let pietra = Vernice::nuova(if rustico {
        Strato::Piode
    } else {
        Strato::Cemento
    })
    .per(0.85);
    // bocca scura, quattro piedini e cappello
    let nero = Vernice::nuova(Strato::Cemento).per(0.06);
    g.scatola(
        q + Vec3::Y * 0.08,
        u * (a - 0.06),
        Vec3::Y * 0.1,
        z * (b - 0.06),
        &nero,
        0b00_1111,
        0.4,
    );
    for (i, j) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        g.scatola(
            q + u * (i * (a - 0.05)) + z * (j * (b - 0.05)) + Vec3::Y * 0.09,
            u * 0.05,
            Vec3::Y * 0.1,
            z * 0.05,
            &v,
            0b00_1111,
            0.8,
        );
    }
    if rustico || c.capita(0.5) {
        g.scatola(
            q + Vec3::Y * 0.22,
            u * (a + 0.09),
            Vec3::Y * 0.035,
            z * (b + 0.09),
            &pietra,
            TUTTE,
            1.0,
        );
    } else {
        // cappello a due falde di coppi
        let coppo = Vernice::nuova(Strato::Coppi).colore(casa.stile.colore_tetto);
        let (e, f) = (u * (a + 0.08), z * (b + 0.1));
        let k = q + Vec3::Y * 0.19;
        let su = Vec3::Y * 0.2;
        g.quadro([k - e + f, k + e + f, k + e + su, k - e + su], &coppo, 1.0);
        g.quadro([k + e - f, k - e - f, k - e + su, k + e + su], &coppo, 1.0);
        g.tre(
            [k + e + f, k + e - f, k + e + su],
            [Vec2::ZERO; 3],
            &v,
            0.0,
            0.8,
        );
        g.tre(
            [k - e - f, k - e + f, k - e + su],
            [Vec2::ZERO; 3],
            &v,
            0.0,
            0.8,
        );
        g.quadro([k - e - f, k + e - f, k + e + f, k - e + f], &nero, 0.4);
    }
}

fn quanti_comignoli(casa: &Casa) -> usize {
    match casa.stile.famiglia {
        Famiglia::Palazzo | Famiglia::Popolare => {
            (casa.pianta.area / 130.0).ceil().clamp(1.0, 5.0) as usize
        }
        Famiglia::Paese | Famiglia::Villa => 1 + (casa.id().is_multiple_of(3)) as usize,
        Famiglia::Rustico => (casa.pianta.area > 34.0 && casa.id() % 10 < 6) as usize,
        Famiglia::Condominio => 2,
        _ => 0,
    }
}

fn metti_comignoli(casa: &Casa, t: &Tetto, g: &mut Guscio, vicino: bool) {
    if t.falde.is_empty() {
        return;
    }
    for k in 0..quanti_comignoli(casa) {
        let c = &mut Caso::nuovo(casa.id() ^ (k as u64 * 977 + 13));
        let f = c.scegli(&t.falde);
        if let Some(p) = sulla_falda(f, c, 0.45, 0.9, 0.5) {
            comignolo(g, casa, p, f.asse, t.colmo, c, vicino);
        }
    }
}

/// A media distanza dei tetti si vedono i comignoli e basta.
pub fn comignoli_soli(casa: &Casa, t: &Tetto, g: &mut Guscio) {
    metti_comignoli(casa, t, g, false);
}

pub fn falde(casa: &Casa, t: &Tetto, g: &mut Guscio, vetri: &mut Guscio) {
    let spess = casa.copertura().spesso;
    metti_comignoli(casa, t, g, true);
    let fam = casa.stile.famiglia;
    let c = &mut Caso::nuovo(casa.id() ^ 0xab);
    let nuova = matches!(
        fam,
        Famiglia::Villa | Famiglia::Condominio | Famiglia::Popolare | Famiglia::Palazzo
    );
    for (i, f) in t.falde.iter().enumerate() {
        let (u, s, n) = terna(f);
        let telaio = Vernice::nuova(Strato::Metallo).esa(0x4c5054);
        // lucernari
        if nuova && c.capita(0.35) {
            for _ in 0..1 + c.intero(3) {
                if let Some(p) = sulla_falda(f, c, 0.25, 0.65, 1.0) {
                    let p = p + n * (spess * n.y + 0.05);
                    let (a, b) = (0.42, 0.6);
                    g.scatola(
                        p,
                        u * (a + 0.05),
                        n * 0.06,
                        -(u.cross(n)) * (b + 0.05),
                        &telaio,
                        if u.cross(n).dot(u.cross(n)) > 0.0 {
                            0b01_1111
                        } else {
                            0
                        },
                        1.0,
                    );
                    let q = p + n * 0.065;
                    vetri.vetro(
                        [
                            q - u * a - s * b,
                            q + u * a - s * b,
                            q + u * a + s * b,
                            q - u * a + s * b,
                        ],
                        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                        [2, 0, 20, (casa.id() >> (i % 8)) as u8],
                        [17, 60, 20, 100],
                        [90, 95, 100, 255],
                    );
                }
            }
        }
        // pannelli solari sulle falde a sud
        if matches!(
            fam,
            Famiglia::Villa | Famiglia::Condominio | Famiglia::Garage
        ) && f.sale.y < -0.5
            && casa.id().is_multiple_of(4)
        {
            pannelli(casa, f, g, spess, c);
        }
        // abbaini sui palazzi
        if matches!(fam, Famiglia::Palazzo | Famiglia::Popolare) && casa.id() % 5 < 2 {
            abbaini(casa, f, g, vetri, c);
        }
    }
    // antenna
    if !matches!(fam, Famiglia::Rustico | Famiglia::Garage | Famiglia::Chiesa)
        && c.capita(0.45)
        && !t.falde.is_empty()
    {
        let f = c.scegli(&t.falde);
        if let Some(p) = sulla_falda(f, c, 0.6, 0.95, 0.5) {
            antenna(g, p, c);
        }
    }
}

fn antenna(g: &mut Guscio, p: Vec3, c: &mut Caso) {
    let v = Vernice::nuova(Strato::Metallo).esa(0x9a9da0);
    let h = c.tra(1.6, 2.6);
    g.tubo(p, p + Vec3::Y * h, 0.018, 4, &v, 1.0);
    let a = c.tra(0.0, std::f32::consts::TAU);
    let d = Vec3::new(a.cos(), 0.0, a.sin());
    let w = Vec3::new(-d.z, 0.0, d.x);
    let q = p + Vec3::Y * (h - 0.1);
    g.tubo(q - d * 0.5, q + d * 0.5, 0.012, 3, &v, 1.0);
    for k in 0..6 {
        let m = q + d * (k as f32 * 0.18 - 0.45);
        let l = 0.34 - k as f32 * 0.03;
        g.tubo(m - w * l, m + w * l, 0.007, 3, &v, 1.0);
    }
}

fn pannelli(casa: &Casa, f: &Falda, g: &mut Guscio, spess: f32, c: &mut Caso) {
    let (u, s, n) = terna(f);
    let Some(p) = sulla_falda(f, c, 0.4, 0.6, 1.6) else {
        return;
    };
    let pianta: Vec<Vec2> = f.punti.iter().map(|q| Vec2::new(q.x, q.z)).collect();
    let v = Vernice::nuova(Strato::Metallo)
        .colore([0.012, 0.018, 0.035])
        .seme(casa.id() as u8);
    let righe = 1 + c.intero(3);
    for r in 0..righe {
        for k in -4i32..=4 {
            let q = p
                + u * (k as f32 * 1.03)
                + s * ((r as f32 - righe as f32 / 2.0) * 1.72)
                + n * (spess * n.y + 0.1);
            let ok = [(-0.6, -1.0), (0.6, -1.0), (0.6, 1.0), (-0.6, 1.0)]
                .iter()
                .all(|(a, b)| {
                    let z = q + u * *a + s * *b;
                    dentro(&pianta, Vec2::new(z.x, z.z))
                });
            if ok {
                g.scatola(q, u * 0.5, n * 0.02, u.cross(n) * 0.84, &v, 0b01_1111, 1.0);
            }
        }
    }
}

/// Abbaino a due falde, con la sua finestra che guarda la gronda.
fn abbaini(casa: &Casa, f: &Falda, g: &mut Guscio, vetri: &mut Guscio, c: &mut Caso) {
    let pianta: Vec<Vec2> = f.punti.iter().map(|q| Vec2::new(q.x, q.z)).collect();
    let (a, b) = (f.punti[0], f.punti[1]);
    let l = a.distance(b);
    if l < 9.0 || f.pendenza < 0.25 {
        return;
    }
    let u = Vec3::new(f.asse.x, 0.0, f.asse.y);
    let fuori = -Vec3::new(f.sale.x, 0.0, f.sale.y);
    let n = ((l - 4.0) / 5.0).floor().clamp(1.0, 4.0) as usize;
    let st = &casa.stile;
    let (w, h) = (0.62, 1.25);
    for k in 0..n {
        let m = a.lerp(b, (k as f32 + 0.5) / n as f32);
        // un metro e mezzo dentro la gronda
        let base = m - fuori * 1.7 + Vec3::Y * (1.7 * f.pendenza + 0.1);
        let lungo = (h + 0.45) / f.pendenza;
        let fondo = base - fuori * lungo;
        if !dentro(&pianta, Vec2::new(fondo.x, fondo.z))
            || !dentro(&pianta, Vec2::new(base.x, base.z))
        {
            continue;
        }
        let p = |s: f32, y: f32, d: f32| base + u * s + Vec3::Y * y - fuori * d;
        // u × su deve guardare fuori
        let gira = u.cross(Vec3::Y).dot(fuori) < 0.0;
        let quad = |g: &mut Guscio, q: [Vec3; 4], v: &Vernice, ao: f32| {
            g.quadro(if gira { [q[1], q[0], q[3], q[2]] } else { q }, v, ao)
        };
        let muro = st.muro.modo(Modo::Semplice);
        quad(
            g,
            [
                p(-w, -0.2, 0.0),
                p(w, -0.2, 0.0),
                p(w, h, 0.0),
                p(-w, h, 0.0),
            ],
            &muro,
            0.9,
        );
        // fianchi triangolari
        let d = h / f.pendenza;
        for lato in [-1.0f32, 1.0] {
            let q = [
                p(w * lato, -0.1, 0.0),
                p(w * lato, h, 0.0),
                p(w * lato, h, d),
            ];
            let q = if ((q[1] - q[0]).cross(q[2] - q[0])).dot(u * lato) > 0.0 {
                q
            } else {
                [q[0], q[2], q[1]]
            };
            g.tre(q, [Vec2::ZERO, Vec2::Y, Vec2::new(d, 1.0)], &muro, 0.0, 0.8);
        }
        let cop = casa.copertura().sopra;
        let (e, su) = (w + 0.2, 0.42);
        for lato in [-1.0f32, 1.0] {
            let q = [
                p(e * lato, h - 0.06, -0.25),
                p(0.0, h + su, -0.25),
                p(0.0, h + su, lungo),
                p(e * lato, h - 0.06, d),
            ];
            let q = if ((q[1] - q[0]).cross(q[2] - q[0])).y > 0.0 {
                q
            } else {
                [q[0], q[3], q[2], q[1]]
            };
            g.poligono(&q, true, f.sale, &cop, 1.0);
        }
        // timpano
        let q = [p(-w, h, 0.0), p(w, h, 0.0), p(0.0, h + su - 0.05, 0.0)];
        g.tre(
            if gira { [q[1], q[0], q[2]] } else { q },
            [Vec2::ZERO; 3],
            &muro,
            0.0,
            0.8,
        );
        let z = [
            p(-0.42, 0.12, -0.02),
            p(0.42, 0.12, -0.02),
            p(0.42, 1.12, -0.02),
            p(-0.42, 1.12, -0.02),
        ];
        vetri.vetro(
            if gira { [z[1], z[0], z[3], z[2]] } else { z },
            [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
            [0, 0, 20, c.u32() as u8],
            [17, 50, 20, 90],
            [st.telaio[0], st.telaio[1], st.telaio[2], 1.0].map(|v| (v.sqrt() * 255.0) as u8),
        );
    }
}

/// Tetti piatti: torrino, macchine, tubi, antenne, pannelli.
pub fn piatto(casa: &Casa, q: f32, g: &mut Guscio, liv: Livello, _s: &Sito) {
    let fam = casa.stile.famiglia;
    if casa.pianta.area < 90.0 {
        return;
    }
    let interno = super::tetto::rientra(&casa.pianta, 1.3);
    let c = &mut Caso::nuovo(casa.id() ^ 0xfa);
    let u = Vec3::new(casa.pianta.asse.x, 0.0, casa.pianta.asse.y);
    let z = u.cross(Vec3::Y);
    let (min, max) = interno
        .iter()
        .fold((Vec2::MAX, Vec2::MIN), |a, p| (a.0.min(*p), a.1.max(*p)));
    let posto = |c: &mut Caso, r: f32| {
        for _ in 0..10 {
            let p = Vec2::new(c.tra(min.x, max.x), c.tra(min.y, max.y));
            let d = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
            if dentro(&interno, p) && d.iter().all(|d| dentro(&interno, p + *d * r)) {
                return Some(Vec3::new(p.x, q, p.y));
            }
        }
        None
    };
    // torrino dell'ascensore: si vede anche da lontano
    if matches!(fam, Famiglia::Condominio | Famiglia::Uffici)
        && casa.piani.len() > 3
        && let Some(p) = posto(c, 2.0)
    {
        let v = casa.stile.muro.per(0.95).modo(Modo::Semplice);
        let (a, b, h) = (c.tra(1.3, 2.2), c.tra(1.1, 1.6), c.tra(1.0, 1.35));
        g.scatola(
            p + Vec3::Y * h,
            u * a,
            Vec3::Y * h,
            z * b,
            &v,
            0b00_1111,
            0.95,
        );
        let cop = Vernice::nuova(Strato::Metallo).esa(0x8e9296);
        g.scatola(
            p + Vec3::Y * (h * 2.0 + 0.05),
            u * (a + 0.12),
            Vec3::Y * 0.05,
            z * (b + 0.12),
            &cop,
            TUTTE,
            1.0,
        );
    }
    if liv != Livello::Vicino {
        return;
    }
    let lamiera = Vernice::nuova(Strato::Lamiera).esa(0xb4b8ba);
    let scuro = Vernice::nuova(Strato::Metallo).esa(0x33373a);
    if fam != Famiglia::Villa {
        let n = (casa.pianta.area / 220.0).ceil().clamp(1.0, 7.0) as usize;
        for _ in 0..n {
            let Some(p) = posto(c, 0.8) else { continue };
            if c.capita(0.55) {
                // macchina dell'aria con la griglia
                let h = c.tra(0.4, 0.8);
                g.scatola(
                    p + Vec3::Y * (h + 0.12),
                    u * 0.75,
                    Vec3::Y * h,
                    z * 0.45,
                    &lamiera,
                    TUTTE,
                    0.95,
                );
                g.scatola(
                    p + Vec3::Y * (h + 0.12) + z * 0.455,
                    u * 0.6,
                    Vec3::Y * (h * 0.75),
                    z * 0.01,
                    &scuro.modo(Modo::Doghe),
                    1,
                    0.7,
                );
            } else {
                // sfiato
                g.tubo(p, p + Vec3::Y * 0.9, 0.11, 8, &lamiera, 1.0);
                g.scatola(
                    p + Vec3::Y * 0.98,
                    u * 0.17,
                    Vec3::Y * 0.05,
                    z * 0.17,
                    &lamiera,
                    TUTTE,
                    1.0,
                );
            }
        }
    }
    if c.capita(0.4)
        && let Some(p) = posto(c, 0.5)
    {
        antenna(g, p, c);
    }
    // file di pannelli inclinati verso sud
    if matches!(
        fam,
        Famiglia::Capannone | Famiglia::Condominio | Famiglia::Villa
    ) && casa.id().is_multiple_of(3)
    {
        let v = Vernice::nuova(Strato::Metallo).colore([0.012, 0.018, 0.035]);
        let s = Vec3::new(0.0, 0.26, -0.96);
        let n = Vec3::X.cross(s);
        let n = if n.y > 0.0 { n } else { -n };
        let mut messi = 0;
        let mut y = min.y + 1.0;
        while y < max.y && messi < 60 {
            let mut x = min.x;
            while x < max.x {
                let p = Vec2::new(x, y);
                if dentro(&interno, p)
                    && dentro(&interno, p + Vec2::new(1.0, 0.8))
                    && dentro(&interno, p + Vec2::new(-1.0, -0.8))
                {
                    g.scatola(
                        Vec3::new(x, q + 0.38, y),
                        Vec3::X * 0.98,
                        n * 0.02,
                        Vec3::X.cross(n) * 0.55,
                        &v,
                        TUTTE,
                        1.0,
                    );
                    messi += 1;
                }
                x += 2.02;
            }
            y += 2.1;
        }
    }
}
