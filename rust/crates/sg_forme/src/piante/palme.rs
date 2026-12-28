//! Palme: la cinese (foglie a ventaglio, tronco peloso) e quella delle Canarie (foglie a penna, lunghe e arcuate).

use super::chioma::sfera;
use super::rametti::Rametto;
use super::scheletro::{Ramo, Tubi, legno};
use super::{FormaVerde, Genere, Specie, Vertice};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

struct Foglia {
    /// Attacco al tronco, direzione all'attacco.
    p: Vec3,
    dir: Vec3,
    /// Quanto si piega verso il basso.
    cade: f32,
    lunga: f32,
    larga: f32,
    gambo: f32,
    tono: u8,
    fase: u8,
    ao: f32,
}

pub(super) fn costruisci(s: Specie, variante: usize, seme: u64) -> Vec<FormaVerde> {
    let mut caso = Caso::nuovo(seme);
    let c = &mut caso;
    let k = variante as f32 / (s.varianti() - 1) as f32;
    let cinese = s == Specie::PalmaCinese;
    let alta = if cinese { 2.6 + 4.6 * k } else { 3.6 + 4.2 * k };
    let r = if cinese { 0.115 } else { 0.31 };
    let pende = sfera(c) * Vec3::new(1.0, 0.0, 1.0) * if cinese { 0.10 } else { 0.03 };
    let n = (alta / 0.55).ceil() as usize;
    let asse = |t: f32| Vec3::Y * (alta * t) + pende * alta * t * t;
    let mut punti = vec![(Vec3::Y * -0.4, r * 1.1)];
    for i in 0..=n {
        let t = i as f32 / n as f32;
        // la cinese è più grossa in alto: porta ancora le fibre delle foglie vecchie
        let g = if cinese {
            r * (0.86 + 0.5 * t)
        } else {
            r * (1.12 - 0.22 * t + if t > 0.9 { 0.3 } else { 0.0 })
        };
        punti.push((asse(t), g * c.tra(0.96, 1.04)));
    }
    punti.push((asse(1.0) + Vec3::Y * 0.25, r * 0.5));
    let rami = [Ramo { punti, ordine: 1 }];
    let cima = asse(1.0);
    let quante = if cinese { 34 + (8.0 * k) as usize } else { 52 };
    let foglie: Vec<Foglia> = (0..quante)
        .map(|i| {
            // dalle nuove, dritte in cima, alle vecchie che pendono
            let t = (i as f32 + c.uno() * 0.6) / quante as f32;
            let ang = i as f32 * 2.399 + c.tra(-0.2, 0.2);
            let su = if cinese {
                1.35 - 2.15 * t
            } else {
                1.30 - 1.75 * t
            };
            let dir = Vec3::new(ang.cos() * su.cos(), su.sin(), ang.sin() * su.cos());
            let misura = c.tra(0.85, 1.1);
            Foglia {
                p: cima
                    + Vec3::Y * (0.12 - 0.4 * t)
                    + Vec3::new(ang.cos(), 0.0, ang.sin()) * r * 0.7,
                dir,
                cade: if cinese { 0.30 } else { 0.95 },
                lunga: misura
                    * if cinese {
                        1.0
                    } else {
                        3.3 - 0.5 * (1.0 - t).powi(4) * 2.0
                    },
                larga: misura * if cinese { 1.08 } else { 0.92 },
                gambo: if cinese { c.tra(0.55, 0.85) } else { 0.25 },
                tono: (if t > 0.93 { 235.0 } else { c.tra(90.0, 165.0) }) as u8,
                fase: (c.uno() * 255.0) as u8,
                ao: (1.0 - 0.5 * t).clamp(0.3, 1.0),
            }
        })
        .collect();
    let mut out = Vec::new();
    for l in 0..3 {
        let mut f = FormaVerde::default();
        let tubi = [
            Tubi {
                minimo: 0.0,
                lati_massimi: 10,
                salta: 1,
            },
            Tubi {
                minimo: 0.0,
                lati_massimi: 6,
                salta: 3,
            },
            Tubi {
                minimo: 0.0,
                lati_massimi: 4,
                salta: 7,
            },
        ][l];
        let mut c2 = c.clone();
        legno(
            &mut f,
            &rami,
            Strato::TroncoPalma,
            &tubi,
            alta + 3.0,
            &mut c2,
        );
        let salta = if cinese { [1, 1, 2][l] } else { [1, 1, 3][l] };
        let allarga = [1.0, 1.0, 1.35][l];
        for (i, g) in foglie.iter().enumerate() {
            if i % salta == 0 {
                if cinese {
                    ventaglio(&mut f, g, l, allarga);
                } else {
                    penna(&mut f, g, l, allarga);
                }
            }
        }
        out.push(f);
    }
    out
}

fn vertice(p: Vec3, n: Vec3, u: f32, v: f32, strato: Rametto, g: &Foglia, flette: f32) -> Vertice {
    Vertice {
        p,
        flette,
        n: n.normalize_or(Vec3::Y),
        ao: g.ao,
        uv: Vec2::new(u, v),
        strato: strato as u8,
        genere: Genere::Foglia,
        tono: g.tono,
        fase: g.fase,
    }
}

/// Foglia a ventaglio: gambo sottile e un disco quasi tondo, piegato al centro, con le punte che cadono.
fn ventaglio(f: &mut FormaVerde, g: &Foglia, livello: usize, allarga: f32) {
    let giu = Vec3::NEG_Y * g.gambo * g.gambo * g.cade * 0.6;
    let attacco = g.p + g.dir * g.gambo + giu;
    let verso = (g.dir + Vec3::NEG_Y * g.cade * 0.8).normalize_or(g.dir);
    let destra = verso.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let su = destra.cross(verso).normalize_or(Vec3::Y);
    if livello < 2 {
        let w = destra * 0.016;
        let (a, b) = (g.p, attacco);
        let legno = |p: Vec3, u: f32, v: f32| Vertice {
            strato: Strato::Prato as u8,
            genere: Genere::Legno,
            uv: Vec2::new(u, v),
            ..vertice(p, su, u, v, Rametto::PalmaVentaglio, g, 0.35)
        };
        f.quadro([
            legno(a - w, 0.0, 0.0),
            legno(a + w, 0.05, 0.0),
            legno(b + w, 0.05, 0.8),
            legno(b - w, 0.0, 0.8),
        ]);
    }
    let (l, h) = (g.larga * allarga, g.lunga * allarga);
    // il ventaglio comincia un po' prima dell'attacco: i segmenti bassi tornano indietro
    let o = attacco - verso * h * 0.22;
    let punto = |u: f32, v: f32| {
        let x = (u - 0.5) * 2.0;
        o + destra * (x * l * 0.5) + verso * (v * h) + su * (0.14 * l * x.abs() - 0.20 * h * v * v)
    };
    let (nu, nv) = [(4, 2), (2, 1), (2, 1)][livello];
    griglia(f, nu, nv, |u, v| {
        let e = 0.02;
        let n = (punto(u + e, v) - punto(u - e, v)).cross(punto(u, v + e) - punto(u, v - e));
        vertice(
            punto(u, v),
            n + su * 0.02 * l + Vec3::Y * 0.0005,
            u,
            1.0 - v,
            Rametto::PalmaVentaglio,
            g,
            0.4 + 0.25 * v,
        )
    });
}

/// Foglia a penna: un nastro arcuato a V.
fn penna(f: &mut FormaVerde, g: &Foglia, livello: usize, allarga: f32) {
    let lato = g.dir.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let nv = [7, 4, 2][livello];
    let nu = 2;
    let l = g.larga * allarga;
    let asse = |v: f32| {
        let s = v * g.lunga;
        g.p + g.dir * s * (1.0 - 0.12 * v)
            + Vec3::NEG_Y * (g.cade * 0.30 * s * s / g.lunga * (0.55 + 0.45 * v) * 1.35)
    };
    griglia(f, nu, nv, |u, v| {
        let x = (u - 0.5) * 2.0;
        let t = (asse(v + 0.02) - asse(v - 0.02)).normalize_or(g.dir);
        let su = lato.cross(t).normalize_or(Vec3::Y);
        let p = asse(v) + lato * (x * l * 0.46) + su * (x.abs() * l * 0.20);
        vertice(
            p,
            su - lato * x * 0.35,
            u,
            1.0 - v,
            Rametto::PalmaPenna,
            g,
            0.3 + 0.4 * v,
        )
    });
}

fn griglia(f: &mut FormaVerde, nu: usize, nv: usize, v: impl Fn(f32, f32) -> Vertice) {
    let b = f.vertici.len() as u32;
    for j in 0..=nv {
        for i in 0..=nu {
            f.vertici
                .push(v(i as f32 / nu as f32, j as f32 / nv as f32));
        }
    }
    let g = nu as u32 + 1;
    for j in 0..nv as u32 {
        for i in 0..nu as u32 {
            let a = b + j * g + i;
            f.indici.extend([a, a + 1, a + g + 1, a, a + g + 1, a + g]);
        }
    }
}
