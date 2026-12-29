//! Mezzi fermi: carrozze in stazione, cabine e vetture di funivia e funicolare.

use super::officina::*;
use super::tavola::Faccia;
use crate::forma::Pennello;
use crate::strato::Strato;
use glam::{Affine3A, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn spezzata(p: &[(f32, f32)], z: f32) -> f32 {
    if z <= p[0].0 {
        return p[0].1;
    }
    for k in p.windows(2) {
        if z <= k[1].0 {
            return k[0].1 + (k[1].1 - k[0].1) * (z - k[0].0) / (k[1].0 - k[0].0);
        }
    }
    p[p.len() - 1].1
}

impl Banco {
    /// Guscio tirato tra sezioni intere (da destra a sinistra passando sopra): il fuori lo trova da solo.
    fn guscio(&mut self, mut sezioni: Vec<Vec<Vec3>>, pen: &Pennello, spigolo: f32) {
        let tutti: Vec<Vec3> = sezioni.iter().flatten().copied().collect();
        let c = tutti.iter().sum::<Vec3>() / tutti.len() as f32;
        let mut s = 0.0;
        for r in sezioni.windows(2) {
            for j in 0..r[0].len() - 1 {
                let n = (r[1][j + 1] - r[0][j]).cross(r[0][j + 1] - r[1][j]);
                s += n.dot((r[0][j] + r[1][j + 1]) / 2.0 - c);
            }
        }
        if s < 0.0 {
            for r in &mut sezioni {
                r.reverse();
            }
        }
        self.pelle(&sezioni, pen, spigolo);
    }

    /// Ruota sull'asse x: gomma, cerchio, razze. `fuori` = +1 a destra.
    fn ruota(&mut self, c: Vec3, r: f32, larga: f32, fuori: f32, liv: u8, razze: usize) {
        let n = [28, 12, 7][liv.min(2) as usize];
        self.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_z(-fuori * PI / 2.0), c),
            |b| {
                let m = larga / 2.0;
                let g = gomma(0x161617);
                let k = r * 0.66;
                let ce = acciaio().colore(0xa7abae).con(modo::METALLO);
                if liv >= 1 {
                    b.tornio(
                        Vec3::ZERO,
                        &[[r, -m], [r, m * 0.8], [r * 0.93, m], [k, m]],
                        n,
                        &g,
                    );
                    b.disco(
                        v(0.0, m * 0.97, 0.0),
                        Vec3::Y,
                        k,
                        n,
                        &if liv == 1 { ce.colore(0x74787b) } else { ce },
                    );
                    if liv == 1 {
                        b.disco(v(0.0, m * 1.0, 0.0), Vec3::Y, k * 0.3, 6, &ce);
                    }
                    return;
                }
                b.tornio(
                    Vec3::ZERO,
                    &[
                        [k, -m],
                        [r * 0.93, -m],
                        [r, -m * 0.7],
                        [r, m * 0.7],
                        [r * 0.93, m],
                        [k, m * 0.96],
                        [k * 0.97, m * 0.7],
                    ],
                    n,
                    &g,
                );
                b.disco(v(0.0, m * 0.1, 0.0), Vec3::Y, k, n, &opaco(0x0c0d0e));
                b.tornio(
                    Vec3::ZERO,
                    &[[k * 0.86, m * 0.62], [k * 0.9, m * 0.8], [k, m * 0.82]],
                    n,
                    &ce,
                );
                for i in 0..razze {
                    let a = i as f32 / razze as f32 * TAU;
                    let (s, co) = a.sin_cos();
                    let p = |q: f32| v(co * q, m * 0.68, s * q);
                    b.sbarra(p(0.0), p(k * 0.93), 0.05 * r / 0.32, 0.035, &ce);
                }
                b.tornio(
                    Vec3::ZERO,
                    &[[k * 0.24, m * 0.6], [k * 0.22, m * 0.9], [0.0, m * 0.92]],
                    12,
                    &ce,
                );
            },
        );
    }
}

/// Riga sottile scura (fessura di porta o cofano) su un fianco verticale x = `x`.
fn fessura(b: &mut Banco, x: f32, p: &[(f32, f32)], larga: f32) {
    let s = opaco(0x0b0c0d);
    for k in p.windows(2) {
        let (a, c) = (v(x, k[0].1, k[0].0), v(x, k[1].1, k[1].0));
        let d = (c - a).normalize_or(Vec3::Y);
        let n = v(x.signum(), 0.0, 0.0);
        let t = n.cross(d) * larga / 2.0;
        b.quadro([a + t, a - t, c - t, c + t], &s);
    }
}

/// Vetro di una vettura con le luci interne: (si illumina di notte, vedi lo shader). uv = metri dal pavimento.
fn finestrini() -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(0x1a2025)
        .con(modo::VETRO + modo::TINTA)
}

/// Vetro con una luce calda dietro (di notte): `Tessuto` = locale chiuso, `AsfaltoVecchio` = parabrezza di un bus
/// (corridoio in profondità), gli altri strati = vettura vista di fianco.
pub fn porta_tinta(strato: Strato) -> Pennello {
    Pennello::nuovo(strato)
        .tinto([0.012, 0.016, 0.02])
        .con(modo::VETRO + modo::TINTA)
}

/// Finestra su un fianco (x costante): sporge di un niente, con la guarnizione attorno.
fn finestra(b: &mut Banco, x: f32, z: [f32; 2], y: [f32; 2], liv: u8, pen: &Pennello) {
    let l = x.signum();
    let q = |z: f32, y: f32, d: f32| v(x + l * d, y, z);
    let p = [
        q(z[0], y[0], 0.004),
        q(z[1], y[0], 0.004),
        q(z[1], y[1], 0.004),
        q(z[0], y[1], 0.004),
    ];
    let p = if l > 0.0 { [p[1], p[0], p[3], p[2]] } else { p };
    b.quadro(p, pen);
    // le uv dicono allo shader a che altezza e in che punto del vagone si guarda
    let n = b.f.uv.len();
    for (k, c) in p.iter().enumerate() {
        b.f.uv[n - 4 + k] = [c.z, c.y];
    }
    if liv == 0 {
        let g = gomma(0x111213);
        for (a, c) in [
            ((z[0], y[0]), (z[1], y[0])),
            ((z[1], y[0]), (z[1], y[1])),
            ((z[1], y[1]), (z[0], y[1])),
            ((z[0], y[1]), (z[0], y[0])),
        ] {
            b.sbarra(q(a.0, a.1, 0.003), q(c.0, c.1, 0.003), 0.022, 0.022, &g);
        }
    }
}

/// Carrozza lunga `lungo`: `rame` = Treno Gottardo, se no regionale. Con `testa` il muso è verso -z.
pub fn carrozza(b: &mut Banco, rame: bool, testa: bool, lungo: f32, liv: u8) {
    let (corpo, spalla, tetto, muso) = if rame {
        (
            vernice(0x8d5a3b),
            vernice(0x5e3823),
            vernice(0x5d5550),
            vernice(0x8d5a3b),
        )
    } else {
        (
            vernice(0xd9d6cd),
            vernice(0xa3202e),
            vernice(0x8f9190),
            vernice(0xb3161e),
        )
    };
    let m = 1.42;
    let l = lungo / 2.0 - 0.18;
    let naso = 2.6;
    let a = if testa { -l + naso } else { -l };
    // sezione: sotto rientra, fianco quasi dritto, spalla tonda, tetto
    let sez: [(f32, f32); 12] = [
        (1.28, 0.34),
        (1.38, 0.5),
        (1.42, 0.9),
        (1.42, 1.9),
        (1.41, 2.7),
        (1.38, 3.2),
        (1.32, 3.45),
        (1.18, 3.68),
        (0.95, 3.84),
        (0.6, 3.95),
        (0.3, 3.99),
        (0.0, 4.0),
    ];
    let fascia = |i0: usize, i1: usize| -> [Vec<Vec<Vec3>>; 2] {
        [1.0f32, -1.0].map(|lato| {
            [a, l]
                .iter()
                .map(|zz| {
                    let mut s: Vec<Vec3> = sez[i0..=i1]
                        .iter()
                        .map(|p| v(p.0 * lato, p.1, *zz))
                        .collect();
                    if lato < 0.0 {
                        s.reverse();
                    }
                    s
                })
                .collect()
        })
    };
    for (i0, i1, pen) in [(0, 5, &corpo), (5, 7, &spalla), (7, 11, &tetto)] {
        for s in &fascia(i0, i1) {
            // il fuori sta lontano dall'asse: si sceglie il verso con la normale
            let n = (s[1][1] - s[0][0]).cross(s[0][1] - s[1][0]);
            let c = (s[0][0] + s[1][1]) / 2.0;
            if n.dot(v(c.x, 0.3, 0.0)) > 0.0 {
                b.pelle(s, pen, 0.6);
            } else {
                let r: Vec<Vec<Vec3>> = s
                    .iter()
                    .map(|q| q.iter().rev().copied().collect())
                    .collect();
                b.pelle(&r, pen, 0.6);
            }
        }
    }
    // fondo e sottocassa
    b.quadro(
        [
            v(1.28, 0.34, a),
            v(-1.28, 0.34, a),
            v(-1.28, 0.34, l),
            v(1.28, 0.34, l),
        ],
        &gomma(0x1c1e20),
    );
    if liv < 2 {
        for (z, k) in [(-0.12f32, 1.9f32), (0.18, 1.3)] {
            b.cassa(
                v(-1.25, 0.2, z * l * 2.0 - k),
                v(1.25, 0.5, z * l * 2.0 + k),
                0.02,
                &gomma(0x26282b),
            );
        }
    }
    // finestrini, porte, scritte
    let porte = [-l * 0.42, l * 0.46];
    let vi = finestrini();
    let (y0, y1) = (1.42, 2.45);
    for lato in [-1.0f32, 1.0] {
        let x = lato * m;
        // fascia nera continua tra i finestrini
        let k = |z: f32, y: f32| v(x + lato * 0.0015, y, z);
        let p = [
            k(a + 0.25, y0 - 0.08),
            k(l - 0.25, y0 - 0.08),
            k(l - 0.25, y1 + 0.08),
            k(a + 0.25, y1 + 0.08),
        ];
        b.quadro(
            if lato > 0.0 {
                [p[1], p[0], p[3], p[2]]
            } else {
                p
            },
            &vernice(0x16181b),
        );
        for z in porte {
            // porta doppia
            let q = [
                k(z - 0.72, 0.5),
                k(z + 0.72, 0.5),
                k(z + 0.72, 2.75),
                k(z - 0.72, 2.75),
            ]
            .map(|p| p + v(lato * 0.002, 0.0, 0.0));
            b.quadro(
                if lato > 0.0 {
                    [q[1], q[0], q[3], q[2]]
                } else {
                    q
                },
                if rame { &spalla } else { &muso },
            );
            finestra(
                b,
                x + lato * 0.003,
                [z - 0.6, z - 0.1],
                [0.95, 2.5],
                liv,
                &vi,
            );
            finestra(
                b,
                x + lato * 0.003,
                [z + 0.1, z + 0.6],
                [0.95, 2.5],
                liv,
                &vi,
            );
            if liv < 2 {
                fessura(
                    b,
                    x + lato * 0.0045,
                    &[
                        (z - 0.72, 0.5),
                        (z - 0.72, 2.75),
                        (z + 0.72, 2.75),
                        (z + 0.72, 0.5),
                    ],
                    0.02,
                );
                fessura(b, x + lato * 0.0045, &[(z, 0.5), (z, 2.75)], 0.02);
                b.cassa(
                    v(x, 0.36, z - 0.75),
                    v(x + lato * 0.06, 0.42, z + 0.75),
                    0.005,
                    &zinco(),
                );
                b.cassa(
                    v(x, 1.2, z + 0.8),
                    v(x + lato * 0.012, 1.32, z + 0.88),
                    0.004,
                    &vernice(0xe0b414),
                );
            }
        }
        let mut z = a + 0.4;
        while z < l - 1.2 {
            let e = z + 1.5;
            if let Some(p) = porte.iter().find(|p| z < *p + 0.8 && e > *p - 0.8) {
                z = p + 0.85;
                continue;
            }
            finestra(b, x + lato * 0.002, [z, e.min(l - 0.3)], [y0, y1], liv, &vi);
            z = e + 0.12;
        }
        b.posa(
            v(x + lato * 0.004, 0.0, l * 0.02),
            if lato > 0.0 { -PI / 2.0 } else { PI / 2.0 },
            |b| {
                b.manifesto(
                    0.0,
                    [0.72, 1.12],
                    2.13,
                    0.0,
                    if rame {
                        Faccia::TrenoGottardo
                    } else {
                        Faccia::TrenoGas
                    },
                    modo::STAMPA,
                );
            },
        );
    }
    // testate piatte con il soffietto
    for (z, verso, piatta) in [(-l, -1.0f32, !testa), (l, 1.0, true)] {
        if !piatta {
            continue;
        }
        let mut c: Vec<Vec2> = sez.iter().map(|p| Vec2::new(p.0, p.1)).collect();
        c.extend(sez.iter().rev().skip(1).map(|p| Vec2::new(-p.0, p.1)));
        b.lastra(&c, z - 0.01 * verso, z, &gomma(0x2a2c30));
        b.cassa(
            v(-0.95, 0.6, z),
            v(0.95, 3.05, z + verso * 0.18),
            0.05,
            &gomma(0x1c1e21),
        );
    }
    if testa {
        testa_treno(b, a, l, &sez, &muso, &spalla, rame, liv);
    }
    // carrelli
    let r = 0.43;
    if liv >= 2 {
        for zc in [-l + 3.0, l - 2.6] {
            b.cassa(
                v(-1.05, 0.05, zc - 1.6),
                v(1.05, 0.6, zc + 1.6),
                0.0,
                &gomma(0x25272b),
            );
        }
        b.cassa(
            v(-0.8, 3.86, -l * 0.5),
            v(0.8, 4.2, l * 0.5),
            0.0,
            &vernice(0x85888a),
        );
        return;
    }
    for zc in [-l + if testa { 3.4 } else { 2.6 }, l - 2.6] {
        let g = gomma(0x25272b);
        for x in [-0.98f32, 0.98] {
            b.cassa(
                v(x - 0.06, 0.34, zc - 1.5),
                v(x + 0.06, 0.56, zc + 1.5),
                0.02,
                &g,
            );
            if liv < 2 {
                for d in [-1.1, 1.1] {
                    b.cassa(
                        v(x - 0.1, 0.3, zc + d - 0.16),
                        v(x + 0.12, 0.58, zc + d + 0.16),
                        0.03,
                        &g,
                    );
                }
                b.asta(
                    v(x, 0.5, zc - 0.3),
                    v(x, 0.8, zc - 0.3),
                    0.09,
                    10,
                    &vernice(0x3a3d41),
                );
                b.asta(
                    v(x, 0.5, zc + 0.3),
                    v(x, 0.8, zc + 0.3),
                    0.09,
                    10,
                    &vernice(0x3a3d41),
                );
            }
        }
        for d in [-1.1, 1.1] {
            for x in [-0.76f32, 0.76] {
                b.con(
                    Affine3A::from_rotation_translation(
                        Quat::from_rotation_z(-x.signum() * PI / 2.0),
                        v(x, r, zc + d),
                    ),
                    |b| {
                        b.tornio(
                            Vec3::ZERO,
                            &[
                                [0.0, -0.06],
                                [r + 0.03, -0.06],
                                [r + 0.03, -0.03],
                                [r, -0.03],
                                [r, 0.06],
                                [r * 0.8, 0.065],
                                [r * 0.7, 0.03],
                                [0.1, 0.05],
                                [0.0, 0.08],
                            ],
                            if liv == 0 { 28 } else { 10 },
                            &acciaio().colore(0x6f6a63).con(modo::METALLO),
                        );
                    },
                );
            }
            b.asta(v(-0.76, r, zc + d), v(0.76, r, zc + d), 0.08, 8, &g);
        }
    }
    // tetto: condizionatori e, sulle motrici, il pantografo
    for t in [-0.45f32, 0.4] {
        let z = l * t;
        b.cassa(
            v(-0.8, 3.86, z - 1.6),
            v(0.8, 4.2, z + 1.6),
            0.06,
            &vernice(0x85888a),
        );
        if liv == 0 {
            for k in 0..3 {
                b.tornio(
                    v(0.0, 4.2, z - 1.0 + k as f32),
                    &[[0.36, 0.0], [0.36, 0.02], [0.32, 0.025], [0.0, 0.012]],
                    18,
                    &gomma(0x2b2d2f),
                );
            }
        }
    }
    if testa {
        pantografo(b, l * 0.02);
    }
}

fn pantografo(b: &mut Banco, z: f32) {
    let g = vernice(0x7a2f2a);
    for x in [-0.55f32, 0.55] {
        b.tornio(
            v(x, 3.95, z - 0.5),
            &[
                [0.05, 0.0],
                [0.05, 0.08],
                [0.07, 0.1],
                [0.05, 0.13],
                [0.07, 0.16],
                [0.04, 0.2],
            ],
            8,
            &vernice(0x6b3b26),
        );
        b.tornio(
            v(x, 3.95, z + 0.5),
            &[
                [0.05, 0.0],
                [0.05, 0.08],
                [0.07, 0.1],
                [0.05, 0.13],
                [0.07, 0.16],
                [0.04, 0.2],
            ],
            8,
            &vernice(0x6b3b26),
        );
        b.asta(v(x, 4.18, z - 0.55), v(x, 4.18, z + 0.55), 0.025, 6, &g);
    }
    for q in [-0.5, 0.5] {
        b.asta(v(-0.55, 4.18, z + q), v(0.55, 4.18, z + q), 0.025, 6, &g);
    }
    b.asta(v(0.0, 4.2, z - 0.4), v(0.0, 4.8, z + 0.75), 0.03, 8, &g);
    for x in [-1.0, 1.0] {
        b.asta(
            v(0.05 * x, 4.8, z + 0.75),
            v(0.42 * x, 5.38, z - 0.2),
            0.018,
            6,
            &g,
        );
    }
    for q in [-0.18, 0.18] {
        b.curva(
            &[
                v(-0.85, 5.28, z - 0.2 + q),
                v(-0.6, 5.42, z - 0.2 + q),
                v(0.6, 5.42, z - 0.2 + q),
                v(0.85, 5.28, z - 0.2 + q),
            ],
            0.02,
            6,
            &gomma(0x2b2d30),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn testa_treno(
    b: &mut Banco,
    a: f32,
    l: f32,
    sez: &[(f32, f32); 12],
    muso: &Pennello,
    spalla: &Pennello,
    rame: bool,
    liv: u8,
) {
    // il muso: ogni quota arretra di quanto dice il profilo, la pianta è arrotondata
    let punta = -l;
    let passi = [14, 6, 3][liv.min(2) as usize];
    let fine = |y: f32| {
        spezzata(
            &[
                (0.34, 0.22),
                (0.6, 0.0),
                (1.25, 0.05),
                (1.6, 0.25),
                (3.2, 1.35),
                (3.7, 1.9),
                (4.0, 2.55),
            ],
            y,
        )
    };
    let punto = |j: usize, lato: f32, t: f32| {
        // t = 0 attacco della cassa, 1 = mezzeria del muso
        let (x, y) = sez[j];
        let f = punta + fine(y);
        let ang = t * PI / 2.0;
        let e = 0.55f32; // superellisse: fianchi dritti e fronte larga
        let px = x * ang.cos().max(0.0).powf(e) * lato;
        let pz = a + (f - a) * ang.sin().max(0.0).powf(e);
        v(px, y, pz)
    };
    let n = sez.len();
    let striscia = |j0: usize, j1: usize| -> Vec<Vec<Vec3>> {
        let mut r = Vec::new();
        for k in 0..=passi * 2 {
            let t = k as f32 / passi as f32;
            let (lato, t) = if t <= 1.0 { (1.0, t) } else { (-1.0, 2.0 - t) };
            r.push((j0..=j1).map(|j| punto(j, lato, t)).collect());
        }
        r
    };
    b.guscio(striscia(0, 3), muso, 0.5);
    b.guscio(striscia(3, 6), &vetro_scuro(), 0.5);
    b.guscio(striscia(6, n - 1), spalla, 0.5);
    // montanti del parabrezza e finestrino laterale
    for lato in [-1.0f32, 1.0] {
        for t in [0.32, 0.5] {
            let q: Vec<Vec3> = (3..=6)
                .map(|j| punto(j, lato, t) * v(1.004, 1.0, 1.0) - v(0.0, 0.0, 0.004))
                .collect();
            for w in q.windows(2) {
                b.sbarra(
                    w[0],
                    w[1],
                    if t < 0.4 { 0.1 } else { 0.05 },
                    0.04,
                    if rame { spalla } else { muso },
                );
            }
        }
        // fari a LED: due sopra il respingente
        let p = v(0.72 * lato, 1.12, punta + 0.17);
        b.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_y(-lato * 0.42), p),
            |b| {
                b.cassa(
                    v(-0.24, -0.09, -0.03),
                    v(0.24, 0.09, 0.05),
                    0.02,
                    &gomma(0x101214),
                );
                let luce = Pennello::nuovo(Strato::Bianco)
                    .tinto([1.0, 0.96, 0.88])
                    .con(crate::lampioni::acceso(70.0));
                for x in [-0.12, 0.06] {
                    b.con(
                        Affine3A::from_rotation_translation(
                            Quat::from_rotation_x(-PI / 2.0),
                            v(x, 0.0, -0.028),
                        ),
                        |b| {
                            b.tornio(
                                Vec3::ZERO,
                                &[[0.065, 0.0], [0.06, 0.012], [0.0, 0.016]],
                                14,
                                &luce,
                            );
                        },
                    );
                }
            },
        );
    }
    b.manifesto(
        0.0,
        [2.9, 3.12],
        0.95,
        punta + 1.16,
        if rame {
            Faccia::LedZurigo
        } else {
            Faccia::LedBellinzona
        },
        modo::LUMINOSO,
    );
    // gancio automatico
    b.cassa(
        v(-0.2, 0.66, punta - 0.3),
        v(0.2, 1.0, punta + 0.2),
        0.04,
        &gomma(0x26282b),
    );
    b.tornio(
        v(0.12, 0.72, punta - 0.3),
        &[[0.05, 0.0], [0.05, 0.2]],
        10,
        &zinco(),
    );
}

/// Cabina della funivia (aperta sulle finestre) con il braccio e il carrello; l'origine è sulla fune.
pub fn cabina(b: &mut Banco, liv: u8) {
    b.terra = None;
    let r = vernice(0xb8202a);
    let g = zinco();
    let (w, l, y0, y1) = (1.15, 1.9, -6.6, -4.2);
    b.cassa(v(-w, y0, -l), v(w, y0 + 1.0, l), 0.12, &r);
    b.cassa(v(-w, y1 - 0.25, -l), v(w, y1, l), 0.1, &r);
    // finestrini con la luce dentro: lo shader vuole la quota come in una carrozza (più in basso: le lampade restano sopra il finestrino)
    let (basso, alto) = (y0 + 0.9, y1 - 0.2);
    for s in [-1.0f32, 1.0] {
        let (x, z) = (s * (w - 0.03), s * (l - 0.03));
        for (a, c) in [
            (v(x, 0.0, s * l), v(x, 0.0, -s * l)),
            (v(-s * w, 0.0, z), v(s * w, 0.0, z)),
        ] {
            let n = b.f.uv.len();
            b.quadro(
                [
                    a.with_y(basso),
                    c.with_y(basso),
                    c.with_y(alto),
                    a.with_y(alto),
                ],
                &finestrini(),
            );
            for (k, p) in [(a, basso), (c, basso), (c, alto), (a, alto)]
                .iter()
                .enumerate()
            {
                b.f.uv[n + k] = [p.0.x + p.0.z, p.1 - y0 - 0.05];
            }
        }
    }
    for x in [-w + 0.05, w - 0.05] {
        for z in [-l + 0.06, -0.65, 0.65, l - 0.06] {
            b.cassa(
                v(x - 0.055, y0 + 0.9, z - 0.05),
                v(x + 0.055, y1 - 0.2, z + 0.05),
                0.01,
                &r,
            );
        }
    }
    for s in [-1.0f32, 1.0] {
        b.posa(
            v(s * (w + 0.003), 0.0, 0.0),
            if s > 0.0 { -PI / 2.0 } else { PI / 2.0 },
            |b| {
                b.manifesto(
                    0.0,
                    [y0 + 0.35, y0 + 0.72],
                    1.97,
                    0.0,
                    Faccia::Cardada,
                    modo::STAMPA,
                )
            },
        );
    }
    if liv < 2 {
        b.curva(
            &[
                v(0.0, y1, 0.0),
                v(0.35, y1 + 1.2, 0.0),
                v(0.35, -1.0, 0.0),
                v(0.0, -0.25, 0.0),
            ],
            0.09,
            10,
            &g,
        );
        b.cassa(v(-0.06, -0.3, -1.4), v(0.06, -0.08, 1.4), 0.03, &g);
        for k in 0..6 {
            let z = -1.25 + k as f32 * 0.5;
            b.con(
                Affine3A::from_rotation_translation(
                    Quat::from_rotation_z(PI / 2.0),
                    v(0.03, 0.1, z),
                ),
                |b| {
                    b.tornio(
                        Vec3::ZERO,
                        &[
                            [0.0, 0.0],
                            [0.16, 0.0],
                            [0.13, 0.03],
                            [0.16, 0.06],
                            [0.0, 0.06],
                        ],
                        14,
                        &gomma(0x2a2c2f),
                    )
                },
            );
        }
    }
}

/// Seggiola biposto; l'origine è sulla fune.
pub fn seggiola(b: &mut Banco, liv: u8) {
    b.terra = None;
    let g = zinco();
    let n = if liv == 0 { 8 } else { 4 };
    b.curva(
        &[
            v(0.0, 0.0, 0.0),
            v(0.25, -0.4, 0.0),
            v(0.55, -2.2, 0.05),
            v(0.55, -2.5, 0.2),
        ],
        0.025,
        n,
        &g,
    );
    b.cassa(
        v(-0.55, -2.52, -0.3),
        v(0.55, -2.46, 0.15),
        0.01,
        &vernice(0x2f6f4f),
    );
    b.cassa(
        v(-0.55, -2.46, 0.15),
        v(0.55, -1.95, 0.2),
        0.01,
        &vernice(0x2f6f4f),
    );
}

/// Vettura della funicolare, a gradoni: la pendenza la dà chi la posa.
pub fn funicolare(b: &mut Banco, liv: u8) {
    let r = vernice(0x9c1f24);
    let c = vernice(0xe9e4d6);
    let s = if liv == 0 { 0.05 } else { 0.0 };
    b.cassa(
        v(-1.05, 0.15, -3.6),
        v(1.05, 0.45, 3.6),
        s,
        &gomma(0x26282b),
    );
    for k in 0..3 {
        let z = -2.4 + k as f32 * 2.4;
        b.cassa(v(-1.1, 0.42, z - 1.2), v(1.1, 1.35, z + 1.2), s, &r);
        b.cassa(
            v(-1.06, 1.3, z - 1.14),
            v(1.06, 2.45, z + 1.14),
            s,
            &finestrini(),
        );
        b.cassa(v(-1.12, 2.4, z - 1.22), v(1.12, 2.62, z + 1.22), s, &c);
        for x in [-1.06f32, 1.06] {
            for q in [-1.12, 0.0, 1.12] {
                b.cassa(
                    v(x - 0.05, 1.3, z + q - 0.04),
                    v(x + 0.05, 2.45, z + q + 0.04),
                    0.01,
                    &c,
                );
            }
        }
    }
    for l in [-1.0f32, 1.0] {
        b.posa(
            v(l * 1.103, 0.0, 0.0),
            if l > 0.0 { -PI / 2.0 } else { PI / 2.0 },
            |b| {
                b.manifesto(
                    0.0,
                    [0.65, 1.05],
                    2.1,
                    0.0,
                    Faccia::Funicolare,
                    modo::STAMPA,
                )
            },
        );
        for z in [-2.8, 2.8] {
            b.ruota(v(l * 0.5, 0.2, z), 0.2, 0.12, l, liv.max(1), 0);
        }
    }
}
