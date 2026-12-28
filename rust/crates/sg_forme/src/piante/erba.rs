//! Erba in zolle da un metro: fili veri, disegnati uno per uno. I fili sono in ordine d'importanza (`fase`): lo shader
//! accorcia fino a zero gli ultimi man mano che la zolla si allontana e allarga gli altri, così non c'è mai uno scatto.
//! Anche le felci stanno qui.

use super::rametti::Rametto;
use super::{FormaVerde, Genere, Specie, Vertice};
use crate::caso::Caso;
use glam::{Vec2, Vec3};

/// Fili per zolla nei tre livelli.
pub const FILI: [usize; 3] = [340, 116, 34];

#[derive(Clone, Copy)]
struct Filo {
    x: f32,
    z: f32,
    alto: f32,
    largo: f32,
    /// Direzione in cui si piega e quanto.
    ang: f32,
    piega: f32,
    tono: u8,
}

pub(super) fn costruisci(s: Specie, variante: usize, seme: u64) -> Vec<FormaVerde> {
    let mut caso = Caso::nuovo(seme);
    if s == Specie::Canna {
        return canna(variante, &mut caso);
    }
    if s == Specie::Felce {
        return felce(variante, &mut caso);
    }
    let c = &mut caso;
    // altezza media, larghezza, piega
    let (alto, largo, piega, densita) = match s {
        Specie::ErbaTosata => (0.105, 0.0072, 0.55, 1.0),
        Specie::ErbaPrato => (0.25, 0.0085, 0.62, 1.0),
        _ => (0.44, 0.0088, 0.78, 0.9),
    };
    // ciuffi: l'erba non è un tappeto, cresce a gruppi con altezze diverse
    let ciuffi: Vec<(f32, f32, f32, f32)> = (0..40)
        .map(|_| {
            (
                c.uno(),
                c.uno(),
                c.tra(0.6, 1.25),
                c.tra(0.0, std::f32::consts::TAU),
            )
        })
        .collect();
    let mut fili = Vec::with_capacity(FILI[0]);
    for i in 0..(FILI[0] as f32 * densita) as usize {
        // i primi fili coprono la zolla in modo regolare, gli altri riempiono
        let n = 5.0;
        let (mut x, mut z) = if i < 25 {
            (
                ((i % 5) as f32 + c.uno()) / n,
                ((i / 5) as f32 + c.uno()) / n,
            )
        } else {
            (c.uno(), c.uno())
        };
        let q = ciuffi
            .iter()
            .min_by(|a, b| {
                ((a.0 - x).powi(2) + (a.1 - z).powi(2))
                    .total_cmp(&((b.0 - x).powi(2) + (b.1 - z).powi(2)))
            })
            .copied()
            .unwrap_or((0.5, 0.5, 1.0, 0.0));
        x += (q.0 - x) * 0.10;
        z += (q.1 - z) * 0.10;
        fili.push(Filo {
            x: x * 1.06 - 0.53,
            z: z * 1.06 - 0.53,
            alto: alto * q.2 * c.tra(0.55, 1.2),
            largo: largo * c.tra(0.7, 1.3),
            ang: q.3 + c.tra(-1.3, 1.3),
            piega: piega * c.tra(0.3, 1.4),
            tono: (128.0 + (q.2 - 0.92) * 90.0 + c.tra(-60.0, 60.0)).clamp(0.0, 255.0) as u8,
        });
    }
    let mut out = Vec::new();
    for (l, quanti) in FILI.into_iter().enumerate() {
        let mut f = FormaVerde::default();
        let n = quanti.min(fili.len());
        let passi = if s == Specie::ErbaTosata {
            [1, 1, 1][l]
        } else {
            [3, 2, 1][l]
        };
        for (i, q) in fili.iter().take(n).enumerate() {
            filo(
                &mut f,
                q,
                passi,
                ((i as f32 / fili.len() as f32).sqrt() * 255.0) as u8,
            );
        }
        if s == Specie::ErbaTosata && variante == 1 && l < 2 {
            margherite(&mut f, l, &mut c.clone());
        }
        if s == Specie::ErbaAlta && l < 2 {
            fiori(&mut f, variante, l, &mut c.clone());
        }
        out.push(f);
    }
    if s == Specie::ErbaTosata {
        // tutti i livelli hanno un triangolo per filo: basta il numero
        out.truncate(3);
    }
    out
}

/// Un filo: nastro che si stringe e si piega. L'ultimo passo è un triangolo.
fn filo(f: &mut FormaVerde, q: &Filo, passi: usize, fase: u8) {
    let dir = Vec3::new(q.ang.cos(), 0.0, q.ang.sin());
    let lato = Vec3::new(-dir.z, 0.0, dir.x);
    let piede = Vec3::new(q.x, 0.0, q.z);
    let b = f.vertici.len() as u32;
    let punto = |t: f32| {
        piede
            + Vec3::Y * (q.alto * t * (1.0 - 0.28 * q.piega * t))
            + dir * (q.alto * q.piega * t * t * 0.8)
    };
    let mut v = |t: f32, u: f32, w: f32| {
        // normale morbida: verso l'alto, un po' curva sui bordi del filo
        let n = (Vec3::Y * 1.0 + dir * -0.30 + lato * (u - 0.5) * 0.9).normalize_or(Vec3::Y);
        f.vertici.push(Vertice {
            p: punto(t) + lato * ((u - 0.5) * w),
            flette: t * t,
            n,
            ao: 0.72 + 0.28 * t.powf(0.8),
            uv: Vec2::new(u, t),
            strato: 0,
            genere: Genere::Filo,
            tono: q.tono,
            fase,
        });
    };
    for k in 0..passi {
        let t = k as f32 / passi as f32;
        let w = q.largo * (1.0 - t * t * 0.7);
        v(t, 0.0, w);
        v(t, 1.0, w);
    }
    v(1.0, 0.5, 0.0);
    for k in 0..passi as u32 - 1 {
        let a = b + k * 2;
        f.indici.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    let a = b + (passi as u32 - 1) * 2;
    f.indici.extend([a, a + 1, a + 2]);
}

/// Nei prati tosati: trifoglio basso e qualche margherita.
fn margherite(f: &mut FormaVerde, livello: usize, c: &mut Caso) {
    for i in 0..[46usize, 16][livello] {
        let q = Filo {
            x: c.tra(-0.5, 0.5),
            z: c.tra(-0.5, 0.5),
            alto: c.tra(0.035, 0.075),
            largo: c.tra(0.018, 0.028),
            ang: c.tra(0.0, std::f32::consts::TAU),
            piega: 1.4,
            tono: c.tra(70.0, 120.0) as u8,
        };
        filo(f, &q, 1, (i * 3) as u8);
    }
    let (l, h) = Rametto::FioreBianco.misura();
    for _ in 0..[3, 1][livello] {
        let ang = c.tra(0.0, std::f32::consts::TAU);
        let lato = Vec3::new(ang.cos(), 0.0, ang.sin()) * l * 0.36;
        let p = Vec3::new(c.tra(-0.5, 0.5), 0.0, c.tra(-0.5, 0.5));
        let su = Vec3::Y * h * c.tra(0.26, 0.38);
        let v = |p: Vec3, u: f32, v: f32| Vertice {
            p,
            flette: (1.0 - v) * 0.4,
            n: Vec3::Y,
            ao: 0.5 + 0.5 * (1.0 - v),
            uv: Vec2::new(u, v),
            strato: Rametto::FioreBianco as u8,
            genere: Genere::Foglia,
            tono: 128,
            fase: 40,
        };
        f.quadro([
            v(p - lato, 0.0, 1.0),
            v(p + lato, 1.0, 1.0),
            v(p + lato + su, 1.0, 0.0),
            v(p - lato + su, 0.0, 0.0),
        ]);
    }
}

/// Spighe e fiori di campo tra l'erba alta.
fn fiori(f: &mut FormaVerde, variante: usize, livello: usize, c: &mut Caso) {
    let strati: &[(Rametto, usize)] = match variante {
        0 => &[(Rametto::Spiga, 5)],
        1 => &[(Rametto::Spiga, 4), (Rametto::FioreBianco, 2)],
        _ => &[(Rametto::Spiga, 3), (Rametto::FioreGiallo, 2)],
    };
    for (strato, quanti) in strati {
        let (l, h) = strato.misura();
        for _ in 0..(*quanti / (livello + 1)).max(1) {
            let ang = c.tra(0.0, std::f32::consts::TAU);
            let lato = Vec3::new(ang.cos(), 0.0, ang.sin()) * l * 0.5;
            let p = Vec3::new(c.tra(-0.5, 0.5), 0.0, c.tra(-0.5, 0.5));
            let su = (Vec3::Y + Vec3::new(c.tra(-0.2, 0.2), 0.0, c.tra(-0.2, 0.2)))
                * h
                * c.tra(0.75, 1.1);
            let tono = c.tra(90.0, 170.0) as u8;
            let v = |p: Vec3, u: f32, v: f32| Vertice {
                p,
                flette: (1.0 - v) * 0.8,
                n: Vec3::Y,
                ao: 0.4 + 0.6 * (1.0 - v),
                uv: Vec2::new(u, v),
                strato: *strato as u8,
                genere: Genere::Foglia,
                tono,
                fase: 40,
            };
            f.quadro([
                v(p - lato, 0.0, 1.0),
                v(p + lato, 1.0, 1.0),
                v(p + lato + su, 1.0, 0.0),
                v(p - lato + su, 0.0, 0.0),
            ]);
        }
    }
}

/// Un ciuffo di canne di palude: fusti alti con foglie strette e qualche pennacchio.
fn canna(variante: usize, c: &mut Caso) -> Vec<FormaVerde> {
    let alta = 1.55 + 0.3 * variante as f32;
    let fili: Vec<Filo> = (0..46)
        .map(|i| {
            let (a, r) = (c.tra(0.0, std::f32::consts::TAU), 0.62 * c.uno().sqrt());
            Filo {
                x: a.cos() * r,
                z: a.sin() * r,
                alto: alta * c.tra(0.62, 1.15),
                largo: if i % 3 == 0 { 0.016 } else { 0.026 },
                ang: a + c.tra(-1.4, 1.4),
                piega: c.tra(0.06, 0.42),
                tono: c.tra(70.0, 190.0) as u8,
            }
        })
        .collect();
    [(46usize, 1.0f32, 3usize), (18, 1.7, 2), (7, 3.2, 1)]
        .into_iter()
        .enumerate()
        .map(|(l, (quanti, largo, passi))| {
            let mut f = FormaVerde::default();
            for q in fili.iter().take(quanti) {
                filo(
                    &mut f,
                    &Filo {
                        largo: q.largo * largo,
                        ..*q
                    },
                    passi,
                    0,
                );
            }
            let (w, h) = Rametto::Spiga.misura();
            for q in fili.iter().take([5, 3, 1][l]) {
                let lato = Vec3::new(q.ang.sin(), 0.0, q.ang.cos()) * w * 1.1;
                let p = Vec3::new(q.x, q.alto * 0.62, q.z);
                let v = |p: Vec3, u: f32, v: f32| Vertice {
                    p,
                    flette: 0.5,
                    n: Vec3::Y,
                    ao: 1.0,
                    uv: Vec2::new(u, v),
                    strato: Rametto::Spiga as u8,
                    genere: Genere::Foglia,
                    tono: 110,
                    fase: 255,
                };
                let su = Vec3::Y * h;
                f.quadro([
                    v(p - lato, 0.0, 1.0),
                    v(p + lato, 1.0, 1.0),
                    v(p + lato + su, 1.0, 0.0),
                    v(p - lato + su, 0.0, 0.0),
                ]);
            }
            f
        })
        .collect()
}

/// Felce: una corona di fronde arcuate.
fn felce(variante: usize, c: &mut Caso) -> Vec<FormaVerde> {
    let n = 9 + variante * 2;
    let (l, h) = Rametto::Felce.misura();
    let fronde: Vec<(f32, f32, f32, u8)> = (0..n)
        .map(|i| {
            (
                (i as f32 + c.tra(-0.3, 0.3)) / n as f32 * std::f32::consts::TAU,
                c.tra(0.55, 1.15),
                c.tra(0.75, 1.1),
                c.tra(80.0, 180.0) as u8,
            )
        })
        .collect();
    let mut out = Vec::new();
    for livello in 0..3 {
        let mut f = FormaVerde::default();
        let nv = [4, 2, 1][livello];
        for (i, (ang, alza, scala, tono)) in fronde.iter().enumerate() {
            if livello == 2 && i % 2 == 1 {
                continue;
            }
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let lato = Vec3::new(-ang.sin(), 0.0, ang.cos())
                * l
                * scala
                * if livello == 2 { 0.8 } else { 0.5 };
            let lungo = h * scala;
            let b = f.vertici.len() as u32;
            for k in 0..=nv {
                let t = k as f32 / nv as f32;
                let p = dir * (lungo * t * (0.45 + 0.42 * t))
                    + Vec3::Y * (lungo * *alza * (t - 0.62 * t * t) + 0.02);
                let n = (Vec3::Y - dir * 0.35 * (1.0 - t) + dir * 0.3 * t).normalize_or(Vec3::Y);
                for u in [0.0, 1.0] {
                    f.vertici.push(Vertice {
                        p: p + lato * (u * 2.0 - 1.0),
                        flette: t * 0.4,
                        n,
                        ao: 0.35 + 0.65 * t,
                        uv: Vec2::new(u, 1.0 - t),
                        strato: Rametto::Felce as u8,
                        genere: Genere::Foglia,
                        tono: *tono,
                        fase: (i * 23 % 255) as u8,
                    });
                }
            }
            for k in 0..nv as u32 {
                let a = b + k * 2;
                f.indici.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
        out.push(f);
    }
    out
}
