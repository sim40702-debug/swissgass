//! Massi, tronchi caduti e ceppi: geometria vera, con roccia, muschio e corteccia della libreria dei materiali.

use super::scheletro::{Ramo, Tubi, legno};
use super::{FormaVerde, Genere, Specie, Vertice};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

pub(super) fn costruisci(s: Specie, variante: usize, seme: u64) -> Vec<FormaVerde> {
    let mut c = Caso::nuovo(seme);
    match s {
        Specie::Masso => masso(variante, &mut c),
        Specie::TroncoCaduto => tronco(variante, &mut c),
        _ => ceppo(variante, &mut c),
    }
}

/// Icosaedro suddiviso `n` volte (sfera di raggio 1).
fn sfera(n: usize) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|p| Vec3::new(p.0, p.1, p.2).normalize())
    .collect();
    let mut f: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..n {
        let mut mezzi: HashMap<(u32, u32), u32> = HashMap::new();
        let mut g = Vec::with_capacity(f.len() * 4);
        for t in &f {
            let mut m = |a: u32, b: u32| {
                *mezzi.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    v.push(((v[a as usize] + v[b as usize]) * 0.5).normalize());
                    v.len() as u32 - 1
                })
            };
            let (a, b, c) = (m(t[0], t[1]), m(t[1], t[2]), m(t[2], t[0]));
            g.extend([[t[0], a, c], [t[1], b, a], [t[2], c, b], [a, b, c]]);
        }
        f = g;
    }
    (v, f)
}

/// Masso di gneiss: una sfera tagliata da molti piani (facce di frattura) e poi appena mossa.
fn masso(variante: usize, c: &mut Caso) -> Vec<FormaVerde> {
    let misura = Vec3::new(c.tra(0.75, 1.15), c.tra(0.5, 0.8), c.tra(0.6, 0.95))
        * if variante == 3 { 1.5 } else { 1.0 };
    let tagli: Vec<(Vec3, f32)> = (0..15)
        .map(|_| {
            let n = super::chioma::sfera(c);
            (
                Vec3::new(n.x, n.y * 0.8, n.z).normalize_or(Vec3::Y),
                c.tra(0.56, 0.92),
            )
        })
        .collect();
    let onde: Vec<(Vec3, f32, f32)> = (0..7)
        .map(|i| {
            (
                super::chioma::sfera(c) * (2.0 + i as f32 * 1.7),
                c.tra(0.0, std::f32::consts::TAU),
                0.035 / (1.0 + i as f32 * 0.6),
            )
        })
        .collect();
    let forma = |d: Vec3| -> Vec3 {
        let mut r: f32 = 1.0;
        for (n, q) in &tagli {
            let k = d.dot(*n);
            if k > 0.05 {
                // minimo appena arrotondato: spigoli consumati
                let x = q / k;
                let h = (0.5 + 0.5 * (x - r) / 0.06).clamp(0.0, 1.0);
                r = x + (r - x) * h - 0.06 * h * (1.0 - h);
            }
        }
        for (k, f, a) in &onde {
            r += (d.dot(*k) * 2.2 + f).sin() * a;
        }
        d * r * misura
    };
    [2usize, 1, 0]
        .into_iter()
        .map(|n| {
            let (v, t) = sfera(n);
            let mut f = FormaVerde::default();
            // proiezione dai tre lati: i vertici si dividono per faccia dominante
            let mut gia: HashMap<(u32, u8), u32> = HashMap::new();
            for tri in &t {
                let p = tri.map(|i| forma(v[i as usize]));
                let nf = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
                let a = nf.abs();
                let asse = if a.y > a.x && a.y > a.z {
                    1u8
                } else if a.x > a.z {
                    0
                } else {
                    2
                };
                let ind = tri.map(|i| {
                    *gia.entry((i, asse)).or_insert_with(|| {
                        let d = v[i as usize];
                        let q = forma(d);
                        let (s1, s2) = (
                            d.any_orthonormal_vector(),
                            d.cross(d.any_orthonormal_vector()),
                        );
                        let e = 0.05;
                        let n = (forma((d + s1 * e).normalize()) - forma((d - s1 * e).normalize()))
                            .cross(
                                forma((d + s2 * e).normalize()) - forma((d - s2 * e).normalize()),
                            )
                            .normalize_or(d);
                        let n = if n.dot(d) < 0.0 { -n } else { n };
                        let uv = match asse {
                            0 => Vec2::new(q.z, q.y),
                            1 => Vec2::new(q.x, q.z),
                            _ => Vec2::new(q.x, q.y),
                        };
                        f.vertici.push(Vertice {
                            p: q + Vec3::Y * misura.y * 0.28,
                            flette: 0.0,
                            n,
                            ao: (0.45 + 0.55 * ((q.y / misura.y) * 0.5 + 0.62)).clamp(0.25, 1.0),
                            uv,
                            // il muschio lo aggiunge lo shader dove la roccia guarda in alto
                            strato: Strato::Roccia as u8,
                            genere: Genere::Legno,
                            tono: 128,
                            fase: 0,
                        });
                        f.vertici.len() as u32 - 1
                    })
                });
                f.indici.extend(ind);
            }
            f
        })
        .collect()
}

fn tronco(variante: usize, c: &mut Caso) -> Vec<FormaVerde> {
    let lungo = 3.6 + 2.6 * variante as f32;
    let r = 0.15 + 0.05 * variante as f32;
    let punti: Vec<(Vec3, f32)> = (0..=7)
        .map(|i| {
            let t = i as f32 / 7.0;
            (
                Vec3::new(
                    (t - 0.5) * lungo,
                    r * 0.55 + 0.04 * (t * 5.0).sin(),
                    0.10 * (t * 4.0).sin(),
                ),
                r * (1.0 - 0.45 * t),
            )
        })
        .collect();
    let mut rami = vec![Ramo {
        punti: punti.clone(),
        ordine: 1,
    }];
    for k in 0..4 {
        let p = punti[3 + k % 4].0;
        let d = (Vec3::new(0.6, c.tra(0.2, 1.0), c.tra(-1.0, 1.0))).normalize_or(Vec3::Y);
        let l = c.tra(0.25, 0.8);
        rami.push(Ramo {
            punti: vec![(p, 0.035), (p + d * l * 0.5, 0.028), (p + d * l, 0.02)],
            ordine: 1,
        });
    }
    [(0.0, 9, 1), (0.03, 6, 2), (0.06, 4, 4)]
        .into_iter()
        .map(|(minimo, lati_massimi, salta)| {
            let mut f = FormaVerde::default();
            legno(
                &mut f,
                &rami,
                Strato::CortecciaScura,
                &Tubi {
                    minimo,
                    lati_massimi,
                    salta,
                },
                50.0,
                &mut c.clone(),
            );
            for v in &mut f.vertici {
                // muschio sul dorso, buio sotto
                if v.n.y > 0.55 {
                    v.tono = 90;
                }
                v.ao = (0.55 + 0.45 * v.n.y).clamp(0.2, 1.0);
                v.flette = 0.0;
            }
            tappo(&mut f, punti[0].0, Vec3::NEG_X, r * 0.97, lati_massimi);
            f
        })
        .collect()
}

fn ceppo(variante: usize, c: &mut Caso) -> Vec<FormaVerde> {
    let r = 0.2 + 0.08 * variante as f32;
    let h = c.tra(0.28, 0.5);
    let rami = [Ramo {
        punti: vec![
            (Vec3::Y * -0.3, r * 1.1),
            (Vec3::Y * 0.02, r * 1.05),
            (Vec3::Y * h * 0.5, r),
            (Vec3::Y * h, r * 0.96),
        ],
        ordine: 0,
    }];
    [(12, 1), (7, 2), (5, 4)]
        .into_iter()
        .map(|(lati_massimi, salta)| {
            let mut f = FormaVerde::default();
            legno(
                &mut f,
                &rami,
                Strato::CortecciaScura,
                &Tubi {
                    minimo: 0.0,
                    lati_massimi,
                    salta,
                },
                50.0,
                &mut c.clone(),
            );
            tappo(&mut f, Vec3::Y * h * 0.985, Vec3::Y, r * 0.98, lati_massimi);
            f
        })
        .collect()
}

/// Taglio di sega: un disco di legno.
fn tappo(f: &mut FormaVerde, centro: Vec3, n: Vec3, r: f32, lati: usize) {
    let u = n.any_orthonormal_vector();
    let w = n.cross(u);
    let v = |p: Vec3, uv: Vec2| Vertice {
        p,
        n,
        ao: 1.0,
        uv,
        strato: Strato::Legno as u8,
        genere: Genere::Legno,
        tono: 128,
        ..Default::default()
    };
    let b = f.vertici.len() as u32;
    f.vertici.push(v(centro, Vec2::ZERO));
    for k in 0..=lati {
        let a = k as f32 / lati as f32 * std::f32::consts::TAU;
        f.vertici.push(v(
            centro + (u * a.cos() + w * a.sin()) * r,
            Vec2::new(a.cos(), a.sin()) * r,
        ));
    }
    for k in 0..lati as u32 {
        f.indici.extend([b, b + 1 + k, b + 2 + k]);
    }
}
