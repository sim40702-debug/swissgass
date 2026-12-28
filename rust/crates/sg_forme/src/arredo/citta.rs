//! Modelli della città: panchine, cestini, fontane, bici, posta, tavolini, ombrelloni, cartelloni, pensiline…

use super::officina::*;
use super::strada::palo;
use super::tavola::Faccia;
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Affine3A, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Panchina con listoni di legno e fianchi di ghisa. Chi siede guarda -z.
pub fn panchina(b: &mut Banco, liv: u8, rossa: bool) {
    let l = if rossa {
        di(Strato::LegnoVerniciato)
            .colore(0x9c2a20)
            .con(modo::VERNICE)
    } else {
        di(Strato::Legno).colore(0x8f6a45)
    };
    let g = vernice(0x23272a);
    let m = 0.9;
    // profilo della seduta e dello schienale: (z, y, inclinazione)
    let listoni: &[(f32, f32, f32)] = &[
        (-0.23, 0.435, 0.08),
        (-0.12, 0.445, 0.02),
        (-0.01, 0.44, -0.04),
        (0.1, 0.425, -0.08),
        (0.205, 0.55, 1.35),
        (0.235, 0.665, 1.33),
        (0.265, 0.78, 1.3),
    ];
    if liv >= 2 {
        b.cassa(v(-m, 0.41, -0.27), v(m, 0.45, 0.15), 0.0, &l);
        b.cassa(v(-m, 0.52, 0.2), v(m, 0.83, 0.24), 0.0, &l);
        for x in [-0.72, 0.72] {
            b.cassa(v(x - 0.03, 0.0, -0.2), v(x + 0.03, 0.41, 0.2), 0.0, &g);
        }
        return;
    }
    for (z, y, a) in listoni {
        b.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_x(-a), v(0.0, *y, *z)),
            |b| {
                b.cassa(
                    v(-m, -0.017, -0.048),
                    v(m, 0.017, 0.048),
                    if liv == 0 { 0.006 } else { 0.0 },
                    &l,
                );
            },
        );
    }
    for x in [-0.7, 0.7] {
        b.posa(v(x, 0.0, 0.0), 0.0, |b| {
            let n = if liv == 0 { 8 } else { 4 };
            // gamba davanti, gamba dietro che sale e regge lo schienale, bracciolo
            b.curva(
                &[
                    v(0.0, 0.0, -0.27),
                    v(0.0, 0.06, -0.24),
                    v(0.0, 0.22, -0.2),
                    v(0.0, 0.36, -0.22),
                    v(0.0, 0.41, -0.26),
                ],
                0.022,
                n,
                &g,
            );
            b.curva(
                &[
                    v(0.0, 0.0, 0.3),
                    v(0.0, 0.07, 0.25),
                    v(0.0, 0.25, 0.15),
                    v(0.0, 0.41, 0.17),
                    v(0.0, 0.62, 0.25),
                    v(0.0, 0.84, 0.31),
                ],
                0.022,
                n,
                &g,
            );
            b.curva(
                &[v(0.0, 0.405, -0.27), v(0.0, 0.42, -0.1), v(0.0, 0.4, 0.17)],
                0.02,
                n,
                &g,
            );
            if liv == 0 {
                b.curva(
                    &[
                        v(0.0, 0.41, -0.26),
                        v(0.0, 0.52, -0.29),
                        v(0.0, 0.62, -0.24),
                        v(0.0, 0.645, -0.1),
                        v(0.0, 0.64, 0.1),
                        v(0.0, 0.66, 0.24),
                    ],
                    0.017,
                    n,
                    &g,
                );
                b.curva(
                    &[v(0.0, 0.1, -0.23), v(0.0, 0.17, 0.0), v(0.0, 0.13, 0.22)],
                    0.014,
                    n,
                    &g,
                );
                for z in [-0.27, 0.3] {
                    b.cassa(v(-0.04, 0.0, z - 0.05), v(0.04, 0.012, z + 0.05), 0.003, &g);
                }
            }
        });
    }
}

/// Cestino di lamiera forata con coperchio e posacenere.
pub fn cestino(b: &mut Banco, liv: u8) {
    let verde = vernice(0x2c4a3c);
    let scuro = opaco(0x0d0f10);
    if liv >= 2 {
        b.tornio(
            Vec3::ZERO,
            &[[0.2, 0.06], [0.22, 0.86], [0.1, 0.98], [0.0, 0.98]],
            6,
            &verde,
        );
        return;
    }
    let n = if liv == 0 { 28 } else { 12 };
    b.tornio(
        Vec3::ZERO,
        &[[0.16, 0.0], [0.16, 0.03], [0.05, 0.05], [0.05, 0.12]],
        n,
        &verde,
    );
    b.tornio(
        v(0.0, 0.1, 0.0),
        &[
            [0.0, 0.0],
            [0.195, 0.0],
            [0.2, 0.01],
            [0.215, 0.62],
            [0.222, 0.62],
            [0.222, 0.65],
            [0.205, 0.65],
            [0.2, 0.5],
        ],
        n,
        &verde,
    );
    b.disco(v(0.0, 0.6, 0.0), Vec3::Y, 0.2, n, &scuro);
    // tettuccio su tre montanti
    for k in 0..3 {
        let (s, c) = (k as f32 * TAU / 3.0 + 0.5).sin_cos();
        b.asta(
            v(c * 0.2, 0.74, s * 0.2),
            v(c * 0.2, 0.94, s * 0.2),
            0.009,
            6,
            &verde,
        );
    }
    b.tornio(
        v(0.0, 0.93, 0.0),
        &[
            [0.0, 0.0],
            [0.225, 0.0],
            [0.232, 0.01],
            [0.2, 0.055],
            [0.1, 0.085],
            [0.0, 0.09],
        ],
        n,
        &verde,
    );
    if liv == 0 {
        // nervature e figura
        for y in [0.2, 0.62] {
            b.tornio(
                v(0.0, y, 0.0),
                &[[0.2, 0.0], [0.216, 0.004], [0.216, 0.018], [0.2, 0.022]],
                n,
                &verde,
            );
        }
        b.manifesto(
            0.0,
            [0.34, 0.46],
            0.16,
            -0.214,
            Faccia::Rifiuti,
            modo::STAMPA,
        );
    }
}

/// Fontana di granito con vasca, colonna, bocca d'ottone e acqua.
pub fn fontana(b: &mut Banco, liv: u8, grande: bool) {
    let g = di(Strato::Granito).colore(0xa39f96);
    let acqua = opaco(0x2f4a4c).con(modo::VETRO);
    if grande {
        // vasca ottagonale dei giardini con lo zampillo spento e il piatto alto
        let n = if liv == 0 { 32 } else { 12 };
        b.tornio(
            Vec3::ZERO,
            &[
                [1.75, 0.0],
                [1.75, 0.14],
                [1.55, 0.15],
                [1.55, 0.5],
                [1.68, 0.56],
                [1.68, 0.66],
                [1.42, 0.66],
                [1.4, 0.3],
                [0.0, 0.3],
            ],
            n,
            &g,
        );
        b.disco(v(0.0, 0.58, 0.0), Vec3::Y, 1.42, n, &acqua);
        b.tornio(
            v(0.0, 0.3, 0.0),
            &[
                [0.32, 0.0],
                [0.22, 0.2],
                [0.16, 0.5],
                [0.2, 0.9],
                [0.6, 1.08],
                [0.66, 1.16],
                [0.62, 1.2],
                [0.5, 1.14],
                [0.1, 1.1],
            ],
            n,
            &g,
        );
        b.disco(v(0.0, 1.46, 0.0), Vec3::Y, 0.57, n, &acqua);
        b.tornio(
            v(0.0, 1.35, 0.0),
            &[
                [0.1, 0.0],
                [0.07, 0.3],
                [0.14, 0.38],
                [0.1, 0.5],
                [0.0, 0.56],
            ],
            n / 2,
            &g,
        );
        if liv == 0 {
            // l'acqua che cade dal bordo del piatto
            for k in 0..8 {
                let (s, c) = (k as f32 / 8.0 * TAU + 0.2).sin_cos();
                let p: Vec<Vec3> = (0..=6)
                    .map(|i| {
                        let t = i as f32 / 6.0;
                        v(
                            c * (0.66 + 0.16 * t),
                            1.47 - 0.88 * t * t,
                            s * (0.66 + 0.16 * t),
                        )
                    })
                    .collect();
                b.serpe(
                    &p,
                    &|t| 0.011 - 0.005 * t,
                    5,
                    &opaco(0xcfdde0).con(modo::VETRO),
                );
            }
        }
        return;
    }
    // abbeveratoio rettangolare con la colonna dietro
    let (l, p) = (0.8, 0.42);
    if liv >= 2 {
        b.cassa(v(-l, 0.0, -p), v(l, 0.58, p), 0.0, &g);
        b.cassa(v(-0.17, 0.0, p), v(0.17, 1.35, p + 0.3), 0.0, &g);
        return;
    }
    let s = if liv == 0 { 0.025 } else { 0.0 };
    b.cassa(
        v(-l - 0.08, 0.0, -p - 0.08),
        v(l + 0.08, 0.08, p + 0.42),
        s,
        &g,
    );
    for (a, c) in [
        (v(-l, 0.06, -p), v(l, 0.6, -p + 0.12)),
        (v(-l, 0.06, p - 0.12), v(l, 0.6, p)),
        (v(-l, 0.06, -p + 0.1), v(-l + 0.12, 0.6, p - 0.1)),
        (v(l - 0.12, 0.06, -p + 0.1), v(l, 0.6, p - 0.1)),
    ] {
        b.cassa(a, c, s, &g);
    }
    b.quadro(
        [
            v(-l + 0.1, 0.5, p - 0.1),
            v(l - 0.1, 0.5, p - 0.1),
            v(l - 0.1, 0.5, -p + 0.1),
            v(-l + 0.1, 0.5, -p + 0.1),
        ],
        &acqua,
    );
    b.cassa(v(-0.17, 0.06, p + 0.01), v(0.17, 1.2, p + 0.33), s, &g);
    b.cassa(v(-0.22, 1.2, p - 0.04), v(0.22, 1.29, p + 0.38), s, &g);
    b.sfera(
        v(0.0, 1.37, p + 0.17),
        Vec3::splat(0.12),
        if liv == 0 { 16 } else { 8 },
        8,
        &g,
    );
    if liv == 0 {
        let ottone = acciaio().colore(0x9a7b3f).con(modo::METALLO);
        b.curva(
            &[
                v(0.0, 0.95, p + 0.02),
                v(0.0, 0.96, p - 0.12),
                v(0.0, 0.93, p - 0.2),
                v(0.0, 0.88, p - 0.22),
            ],
            0.018,
            10,
            &ottone,
        );
        b.serpe(
            &[
                v(0.0, 0.885, p - 0.22),
                v(0.0, 0.7, p - 0.225),
                v(0.0, 0.49, p - 0.23),
            ],
            &|t| 0.011 - 0.003 * t,
            6,
            &opaco(0xcfdde0).con(modo::VETRO),
        );
        b.tornio(
            v(0.0, 0.94, p + 0.0),
            &[[0.035, 0.0], [0.035, 0.03]],
            12,
            &ottone,
        );
    }
}

/// Fontanella d'acciaio della stazione.
pub fn fontanella(b: &mut Banco, liv: u8) {
    let a = acciaio();
    let n = if liv == 0 { 20 } else { 8 };
    b.tornio(
        Vec3::ZERO,
        &[
            [0.16, 0.0],
            [0.16, 0.02],
            [0.12, 0.04],
            [0.11, 0.8],
            [0.2, 0.9],
            [0.21, 0.94],
            [0.19, 0.945],
            [0.05, 0.9],
            [0.0, 0.9],
        ],
        n,
        &a,
    );
    if liv == 0 {
        b.curva(
            &[
                v(0.0, 0.9, 0.12),
                v(0.0, 1.02, 0.12),
                v(0.0, 1.05, 0.06),
                v(0.0, 1.03, 0.01),
            ],
            0.011,
            8,
            &cromo(),
        );
    }
}

fn ruota(b: &mut Banco, z: f32, y: f32, r: f32, liv: u8) {
    let n = if liv == 0 { 28 } else { 12 };
    let c = |a: f32, r: f32| v(0.0, y + a.sin() * r, z + a.cos() * r);
    let mut p: Vec<Vec3> = (0..=n).map(|k| c(k as f32 / n as f32 * TAU, r)).collect();
    b.curva(&p, 0.0175, if liv == 0 { 8 } else { 3 }, &gomma(0x1a1a1b));
    if liv == 0 {
        p = (0..=n)
            .map(|k| c(k as f32 / n as f32 * TAU, r - 0.024))
            .collect();
        b.curva(&p, 0.009, 6, &acciaio());
        for k in 0..16 {
            let a = k as f32 / 16.0 * TAU;
            b.asta(
                c(a + 0.5, 0.02) + v(if k % 2 == 0 { 0.025 } else { -0.025 }, 0.0, 0.0),
                c(a, r - 0.03),
                0.0012,
                3,
                &acciaio(),
            );
        }
        b.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_z(PI / 2.0), v(0.045, y, z)),
            |b| {
                b.tornio(
                    Vec3::ZERO,
                    &[[0.0, 0.0], [0.018, 0.0], [0.018, 0.09], [0.0, 0.09]],
                    8,
                    &acciaio(),
                );
            },
        );
    }
}

/// Bicicletta da città, ferma e dritta. La testa guarda -z. Il telaio prende il colore dell'esemplare.
pub fn bici(b: &mut Banco, liv: u8) {
    let t = vernice_varia();
    let nero = gomma(0x18191b);
    let (zf, zr, r) = (-0.54, 0.52, 0.335);
    let n = if liv == 0 { 8 } else { 4 };
    if liv >= 2 {
        for z in [zf, zr] {
            for w in [0.0f32, PI / 4.0] {
                let p = |a: f32| v(0.0, r + (a + w).sin() * r, z + (a + w).cos() * r);
                b.foglio(
                    [p(0.0), p(PI / 2.0), p(PI), p(PI * 1.5)],
                    &opaco(0x1f2022).con(modo::GOMMA),
                );
            }
        }
        b.sbarra(v(0.0, 0.85, zf + 0.12), v(0.0, 0.35, 0.05), 0.04, 0.05, &t);
        b.sbarra(v(0.0, 0.9, 0.2), v(0.0, 0.35, 0.05), 0.04, 0.05, &t);
        b.cassa(v(-0.3, 0.98, zf + 0.1), v(0.3, 1.02, zf + 0.16), 0.0, &nero);
        return;
    }
    ruota(b, zf, r, r, liv);
    ruota(b, zr, r, r, liv);
    let mozzo = v(0.0, 0.29, 0.07);
    let sella = v(0.0, 0.78, 0.23);
    let testa = v(0.0, 0.8, -0.32);
    let sotto = v(0.0, 0.66, -0.345);
    for (a, c, s) in [
        (testa, sella - v(0.0, 0.06, 0.02), 0.014),
        (sotto, mozzo, 0.017),
        (sella, mozzo, 0.015),
        (
            testa + v(0.0, 0.05, 0.01),
            sotto - v(0.0, 0.03, 0.01),
            0.019,
        ),
    ] {
        b.asta(a, c, s, n, &t);
    }
    for x in [-1.0, 1.0] {
        b.curva(
            &[
                sella - v(0.0, 0.1, 0.01),
                v(0.045 * x, 0.6, 0.33),
                v(0.055 * x, r, zr),
            ],
            0.008,
            n,
            &t,
        );
        b.curva(
            &[mozzo, v(0.05 * x, 0.3, 0.2), v(0.055 * x, r, zr)],
            0.009,
            n,
            &t,
        );
        b.curva(
            &[
                sotto - v(0.0, 0.03, 0.0),
                v(0.045 * x, 0.6, -0.37),
                v(0.05 * x, 0.45, -0.46),
                v(0.05 * x, r, zf),
            ],
            0.011,
            n,
            &t,
        );
    }
    b.asta(sella, sella + v(0.0, 0.17, 0.05), 0.012, n, &acciaio());
    b.asta(
        testa + v(0.0, 0.04, 0.0),
        testa + v(0.0, 0.18, 0.04),
        0.013,
        n,
        &acciaio(),
    );
    // manubrio
    b.curva(
        &[
            v(-0.3, 0.98, -0.12),
            v(-0.24, 0.99, -0.2),
            v(-0.1, 1.0, -0.27),
            v(0.1, 1.0, -0.27),
            v(0.24, 0.99, -0.2),
            v(0.3, 0.98, -0.12),
        ],
        0.011,
        n,
        &acciaio(),
    );
    for x in [-1.0, 1.0] {
        b.asta(
            v(0.3 * x, 0.98, -0.12),
            v(0.3 * x, 0.975, -0.01),
            0.016,
            n,
            &nero,
        );
    }
    // sella, parafanghi, pedali, corona, portapacchi, faro
    b.con(Affine3A::from_translation(sella + v(0.0, 0.2, 0.06)), |b| {
        b.sfera(v(0.0, 0.0, 0.06), v(0.085, 0.035, 0.1), 10, 6, &nero);
        b.sfera(v(0.0, 0.005, -0.06), v(0.035, 0.025, 0.12), 8, 6, &nero);
    });
    if liv == 0 {
        for (z, a0, a1) in [(zf, 0.5f32, 2.5f32), (zr, 0.2, 2.9)] {
            let k = 12;
            let p = |i: usize, x: f32, s: f32| {
                let a = a0 + (a1 - a0) * i as f32 / k as f32;
                v(
                    x,
                    r + a.sin() * (r + 0.03 + s),
                    z + a.cos() * (r + 0.03 + s),
                )
            };
            for i in 0..k {
                b.foglio(
                    [
                        p(i, 0.026, 0.0),
                        p(i + 1, 0.026, 0.0),
                        p(i + 1, -0.026, 0.0),
                        p(i, -0.026, 0.0),
                    ],
                    &t,
                );
            }
        }
        b.con(
            Affine3A::from_rotation_translation(
                Quat::from_rotation_z(PI / 2.0),
                mozzo + v(0.06, 0.0, 0.0),
            ),
            |b| {
                b.tornio(
                    Vec3::ZERO,
                    &[[0.0, 0.0], [0.09, 0.0], [0.09, 0.006], [0.0, 0.006]],
                    24,
                    &acciaio(),
                );
            },
        );
        for (x, s) in [(0.075, 1.0), (-0.075, -1.0)] {
            b.asta(
                mozzo + v(x * 0.8, 0.0, 0.0),
                mozzo + v(x, -0.13 * s, 0.1 * s),
                0.009,
                6,
                &acciaio(),
            );
            b.cassa(
                mozzo + v(x, -0.14 * s - 0.01, 0.1 * s - 0.04),
                mozzo + v(x + 0.09 * s, -0.14 * s + 0.01, 0.1 * s + 0.04),
                0.003,
                &nero,
            );
        }
        for x in [-0.05, 0.05] {
            b.curva(&[v(x, 0.72, 0.28), v(x, 0.73, 0.66)], 0.005, 6, &acciaio());
            b.asta(v(x * 1.1, r, zr), v(x, 0.73, 0.6), 0.004, 5, &acciaio());
        }
        for z in [0.36, 0.46, 0.56, 0.66] {
            b.asta(v(-0.05, 0.73, z), v(0.05, 0.73, z), 0.004, 5, &acciaio());
        }
        b.sfera(v(0.0, 0.86, -0.4), v(0.035, 0.035, 0.03), 10, 6, &cromo());
        b.cassa(
            v(-0.025, 0.66, 0.67),
            v(0.025, 0.7, 0.685),
            0.004,
            &vernice(0xa01418),
        );
        // cavalletto
        b.asta(
            mozzo + v(-0.03, 0.0, 0.05),
            v(-0.14, 0.01, 0.2),
            0.008,
            6,
            &nero,
        );
    }
}

/// Rastrelliera: cinque archi di tubo su due guide. Le bici stanno a passo 0.55 lungo x, con la testa verso -z.
pub fn rastrelliera(b: &mut Banco, liv: u8) {
    let z = zinco();
    let n = if liv == 0 { 10 } else { 4 };
    for k in 0..6 {
        let x = -1.375 + k as f32 * 0.55;
        let mut p = vec![v(x, 0.02, -0.75)];
        for i in 0..=(if liv == 0 { 8 } else { 2 }) {
            let a = PI - i as f32 / if liv == 0 { 8.0 } else { 2.0 } * PI;
            p.push(v(x, 0.55 + a.sin() * 0.2, -0.55 + a.cos() * 0.2));
        }
        p.push(v(x, 0.02, -0.35));
        b.curva(&p, 0.017, n, &z);
    }
    for q in [-0.75, -0.35] {
        b.cassa(v(-1.45, 0.0, q - 0.03), v(1.45, 0.03, q + 0.03), 0.003, &z);
    }
}

/// Idrante a colonna, rosso con la testa bianca e i tappi.
pub fn idrante(b: &mut Banco, liv: u8) {
    let r = vernice(0xb3161c);
    let n = if liv == 0 { 24 } else { 10 };
    b.tornio(
        Vec3::ZERO,
        &[
            [0.17, 0.0],
            [0.17, 0.03],
            [0.11, 0.05],
            [0.1, 0.62],
            [0.125, 0.65],
            [0.125, 0.72],
            [0.1, 0.74],
            [0.095, 0.86],
            [0.13, 0.88],
        ],
        n,
        &r,
    );
    b.tornio(
        v(0.0, 0.88, 0.0),
        &[
            [0.13, 0.0],
            [0.125, 0.05],
            [0.09, 0.1],
            [0.03, 0.125],
            [0.03, 0.16],
            [0.0, 0.16],
        ],
        n,
        &vernice(0xe8e8e4),
    );
    if liv < 2 {
        for (a, y, s) in [
            (PI / 2.0, 0.55, 0.05),
            (-PI / 2.0, 0.55, 0.05),
            (0.0, 0.45, 0.065),
        ] {
            b.con(
                Affine3A::from_rotation_translation(
                    Quat::from_rotation_y(a) * Quat::from_rotation_x(-PI / 2.0),
                    v(0.0, y, 0.0),
                ),
                |b| {
                    b.tornio(
                        Vec3::ZERO,
                        &[
                            [s * 0.8, 0.08],
                            [s * 0.8, 0.13],
                            [s, 0.13],
                            [s, 0.18],
                            [s * 0.35, 0.185],
                            [s * 0.35, 0.215],
                            [0.0, 0.215],
                        ],
                        n / 2,
                        &vernice(0xc9a227),
                    );
                },
            );
        }
    }
}

/// Cassetta delle lettere gialla di AuraPostale, su piedistallo.
pub fn cassetta(b: &mut Banco, liv: u8) {
    let g = vernice(0xf4c400);
    let s = if liv == 0 { 0.03 } else { 0.0 };
    b.cassa(
        v(-0.09, 0.0, -0.06),
        v(0.09, 0.62, 0.1),
        s * 0.3,
        &vernice(0x3a3d40),
    );
    b.cassa(v(-0.24, 0.6, -0.17), v(0.24, 1.36, 0.17), s, &g);
    if liv < 2 {
        b.cassa(v(-0.255, 1.35, -0.2), v(0.255, 1.385, 0.185), s * 0.3, &g);
        b.manifesto(
            0.0,
            [0.68, 1.33],
            0.43,
            -0.1712,
            Faccia::Posta,
            modo::STAMPA,
        );
        // feritoia con lo sportellino
        b.cassa(
            v(-0.17, 1.2, -0.187),
            v(0.17, 1.245, -0.17),
            0.004,
            &vernice(0x2a2c2e),
        );
        b.cassa(v(-0.16, 1.215, -0.192), v(0.16, 1.262, -0.182), 0.002, &g);
    }
}

/// Armadietto tecnico di lamiera grigia, con le ante, la feritoia d'aria e lo zoccolo.
pub fn armadietto(b: &mut Banco, liv: u8) {
    let g = vernice(0x9aa19d);
    let s = if liv == 0 { 0.012 } else { 0.0 };
    b.cassa(
        v(-0.62, 0.0, -0.2),
        v(0.62, 0.1, 0.2),
        s,
        &di(Strato::Cemento),
    );
    b.cassa(v(-0.6, 0.1, -0.19), v(0.6, 1.2, 0.19), s, &g);
    b.cassa(v(-0.64, 1.2, -0.23), v(0.64, 1.25, 0.23), s, &g);
    if liv == 0 {
        let scuro = opaco(0x2b2e2d);
        for x in [-0.596, 0.0, 0.594] {
            b.cassa(
                v(x - 0.003, 0.13, -0.1925),
                v(x + 0.003, 1.17, -0.189),
                0.0,
                &scuro,
            );
        }
        for a in [-0.3, 0.3] {
            for k in 0..6 {
                let y = 0.95 + k as f32 * 0.03;
                b.cassa(
                    v(a - 0.16, y, -0.196),
                    v(a + 0.16, y + 0.012, -0.189),
                    0.001,
                    &scuro,
                );
            }
        }
        b.cassa(
            v(0.04, 0.6, -0.21),
            v(0.07, 0.75, -0.19),
            0.005,
            &vernice(0x33373a),
        );
        b.manifesto(
            -0.4,
            [0.62, 0.74],
            0.12,
            -0.1915,
            Faccia::AltaTensione,
            modo::STAMPA,
        );
    }
}

/// Cespo di fiori: foglie e corolle di piccole facce, dentro un ellissoide.
fn fiori(b: &mut Banco, c: Vec3, r: Vec3, quanti: usize, colori: &[u32], seme: u64) {
    let mut k = Caso::nuovo(seme);
    let verdi = [0x3c5a26, 0x4e6f30, 0x2f4a22, 0x5d7d3a];
    let folto = b.terra.take();
    b.sfera(c, r * 0.72, 10, 6, &opaco(0x2a3d1c));
    for i in 0..quanti {
        // punti ben sparsi sulla mezza sfera
        let y = 1.0 - (i as f32 + 0.5) / quanti as f32 * 1.25;
        let a = i as f32 * 2.39996 + k.uno() * 0.5;
        let q = (1.0 - y * y).max(0.0).sqrt();
        let d = v(a.cos() * q, y, a.sin() * q);
        let p = c + d * r * k.tra(0.72, 1.04);
        let n = (d + v(k.tra(-0.5, 0.5), k.tra(-0.1, 0.6), k.tra(-0.5, 0.5))).normalize();
        let t = n.any_orthonormal_vector();
        let w = n.cross(t);
        let fiore = i % 3 == 0;
        let s = if fiore {
            k.tra(0.028, 0.045)
        } else {
            k.tra(0.045, 0.08)
        };
        let col = if fiore {
            *k.scegli(colori)
        } else {
            *k.scegli(&verdi)
        };
        let pen = opaco(col);
        // per la luce contano le normali del cespo, non della singola foglia
        let base = b.f.posizioni.len() as u32;
        for (x, y) in [(-1.0f32, 0.0f32), (0.0, -0.7), (1.0, 0.0), (0.0, 0.7)] {
            b.v(
                p + t * x * s + w * y * s + n * if fiore { 0.02 } else { 0.0 },
                (d + n * 0.4).normalize(),
                Vec2::new(x, y) * s,
                &pen,
                0.7 + 0.3 * d.y.max(0.0),
            );
        }
        b.f.indici.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    b.terra = folto;
}

const GERANI: [u32; 4] = [0xc21f26, 0xd8403a, 0xb8305c, 0xe06a86];
const PETUNIE: [u32; 4] = [0x7b3f98, 0xd98ab8, 0xf0ead8, 0xe8c12c];

/// Fioriera lunga di cemento con i gerani.
pub fn fioriera(b: &mut Banco, liv: u8) {
    let c = di(Strato::Cemento).colore(0xb5b0a6);
    if liv >= 2 {
        b.cassa(v(-0.6, 0.0, -0.25), v(0.6, 0.5, 0.25), 0.0, &c);
        b.cassa(
            v(-0.55, 0.5, -0.22),
            v(0.55, 0.75, 0.22),
            0.0,
            &opaco(0x6b4a33),
        );
        return;
    }
    let s = if liv == 0 { 0.02 } else { 0.0 };
    b.cassa(v(-0.55, 0.0, -0.21), v(0.55, 0.06, 0.21), s, &c);
    b.cassa(v(-0.6, 0.05, -0.25), v(0.6, 0.46, 0.25), s, &c);
    b.cassa(v(-0.62, 0.44, -0.27), v(0.62, 0.5, 0.27), s, &c);
    b.quadro(
        [
            v(-0.57, 0.505, 0.22),
            v(0.57, 0.505, 0.22),
            v(0.57, 0.505, -0.22),
            v(-0.57, 0.505, -0.22),
        ],
        &di(Strato::Terra),
    );
    for (i, x) in [-0.38, 0.0, 0.38].iter().enumerate() {
        fiori(
            b,
            v(*x, 0.58, 0.0),
            v(0.25, 0.24, 0.24),
            if liv == 0 { 150 } else { 36 },
            &GERANI,
            31 + i as u64,
        );
    }
}

/// Vaso tondo di terracotta o cemento con le petunie.
pub fn vaso(b: &mut Banco, liv: u8) {
    let c = di(Strato::IntonacoRuvido).colore(0xa8694a);
    let n = if liv == 0 { 28 } else { 10 };
    b.tornio(
        Vec3::ZERO,
        &[
            [0.26, 0.0],
            [0.27, 0.02],
            [0.38, 0.48],
            [0.42, 0.49],
            [0.42, 0.58],
            [0.36, 0.58],
            [0.34, 0.5],
            [0.0, 0.5],
        ],
        n,
        &c,
    );
    if liv < 2 {
        b.disco(v(0.0, 0.52, 0.0), Vec3::Y, 0.35, 12, &di(Strato::Terra));
        fiori(
            b,
            v(0.0, 0.62, 0.0),
            v(0.4, 0.32, 0.4),
            if liv == 0 { 330 } else { 60 },
            &PETUNIE,
            77,
        );
    } else {
        b.sfera(
            v(0.0, 0.66, 0.0),
            v(0.38, 0.28, 0.38),
            6,
            4,
            &opaco(0x6d5a5a),
        );
    }
}

fn sedia(b: &mut Banco, liv: u8) {
    // tubo d'alluminio e intreccio
    let t = acciaio();
    let i = di(Strato::Tessuto).colore(0x8a6f52);
    let n = if liv == 0 { 8 } else { 4 };
    if liv < 2 {
        for x in [-0.22, 0.22] {
            b.curva(
                &[
                    v(x, 0.0, -0.22),
                    v(x, 0.44, -0.21),
                    v(x * 1.1, 0.66, -0.17),
                    v(x * 1.1, 0.68, 0.1),
                    v(x, 0.7, 0.2),
                ],
                0.011,
                n,
                &t,
            );
            b.curva(
                &[v(x, 0.0, 0.25), v(x, 0.44, 0.17), v(x, 0.84, 0.25)],
                0.011,
                n,
                &t,
            );
        }
        b.asta(v(-0.22, 0.84, 0.25), v(0.22, 0.84, 0.25), 0.011, n, &t);
    }
    b.cassa(
        v(-0.215, 0.435, -0.22),
        v(0.215, 0.46, 0.2),
        if liv == 0 { 0.008 } else { 0.0 },
        &i,
    );
    b.con(
        Affine3A::from_rotation_translation(Quat::from_rotation_x(0.18), v(0.0, 0.5, 0.185)),
        |b| {
            b.cassa(v(-0.205, 0.02, -0.006), v(0.205, 0.34, 0.008), 0.0, &i);
        },
    );
}

/// Tavolino da bar con due sedie (davanti e dietro, lungo z), posacenere e porta-menù.
pub fn tavolino(b: &mut Banco, liv: u8) {
    let t = acciaio();
    let n = if liv == 0 { 32 } else { 10 };
    b.tornio(
        Vec3::ZERO,
        &[
            [0.23, 0.0],
            [0.23, 0.012],
            [0.05, 0.05],
            [0.026, 0.07],
            [0.026, 0.7],
            [0.12, 0.72],
        ],
        n / 2,
        &t,
    );
    b.tornio(
        v(0.0, 0.715, 0.0),
        &[
            [0.0, 0.0],
            [0.35, 0.0],
            [0.355, 0.008],
            [0.355, 0.02],
            [0.35, 0.026],
            [0.0, 0.026],
        ],
        n,
        &di(Strato::Granito).colore(0x8b8781).con(modo::VERNICE),
    );
    if liv == 0 {
        b.tornio(
            v(0.1, 0.741, 0.06),
            &[
                [0.0, 0.0],
                [0.04, 0.0],
                [0.045, 0.025],
                [0.038, 0.025],
                [0.035, 0.008],
                [0.0, 0.008],
            ],
            16,
            &vernice(0x2b2d30),
        );
        b.posa(v(-0.08, 0.741, -0.05), 0.6, |b| {
            b.cassa(
                v(-0.05, 0.0, -0.004),
                v(0.05, 0.14, 0.004),
                0.0,
                &opaco(0xf0ece0),
            );
        });
        b.tornio(
            v(0.14, 0.741, -0.12),
            &[[0.0, 0.0], [0.035, 0.0], [0.04, 0.006], [0.0, 0.006]],
            14,
            &vernice(0xf2f2ee),
        );
        b.tornio(
            v(0.14, 0.747, -0.12),
            &[[0.018, 0.0], [0.026, 0.045], [0.023, 0.045], [0.0, 0.03]],
            14,
            &vernice(0xf2f2ee),
        );
    }
    for (a, d) in [(0.12f32, 0.66f32), (PI - 0.2, 0.74)] {
        // la sedia guarda il tavolo: -z della sedia verso il centro
        b.posa(v(a.sin() * d, 0.0, a.cos() * d), a, |b| sedia(b, liv));
    }
}

/// Ombrellone quadrato da 3 m del colore dell'esemplare, con il piede di cemento.
pub fn ombrellone(b: &mut Banco, liv: u8, aperto: bool) {
    let legno = di(Strato::Legno).colore(0xb08a5c);
    let telo = di(Strato::Tessuto).colore(0xffffff).con(modo::TINTA);
    let n = if liv == 0 { 14 } else { 5 };
    b.cassa(
        v(-0.3, 0.0, -0.3),
        v(0.3, 0.09, 0.3),
        0.012,
        &di(Strato::Cemento),
    );
    b.asta(v(0.0, 0.05, 0.0), v(0.0, 2.72, 0.0), 0.027, n, &legno);
    if !aperto {
        // chiuso e legato: pieghe attorno al palo
        let mut p = Vec::new();
        for (y, r) in [
            (1.25, 0.07),
            (1.32, 0.14),
            (1.7, 0.12),
            (1.78, 0.09),
            (1.86, 0.12),
            (2.3, 0.085),
            (2.66, 0.035),
        ] {
            let m = if liv == 0 { 24 } else { 8 };
            p.push(
                (0..=m)
                    .map(|k| {
                        let a = k as f32 / m as f32 * TAU;
                        let q = r * (1.0 + 0.22 * (a * 6.0).cos());
                        v(a.cos() * q, y, a.sin() * q)
                    })
                    .collect::<Vec<_>>(),
            );
        }
        b.pelle(&p, &telo, 0.3);
        b.tornio(
            v(0.0, 1.76, 0.0),
            &[[0.1, 0.0], [0.105, 0.01], [0.105, 0.04], [0.1, 0.05]],
            n,
            &opaco(0xddd8ca),
        );
        return;
    }
    let (m, bordo, cima) = (1.5, 2.18, 2.72);
    let giro = [
        v(-m, bordo, -m),
        v(0.0, bordo + 0.03, -m),
        v(m, bordo, -m),
        v(m, bordo + 0.03, 0.0),
        v(m, bordo, m),
        v(0.0, bordo + 0.03, m),
        v(-m, bordo, m),
        v(-m, bordo + 0.03, 0.0),
    ];
    let mezzo = |p: Vec3, t: f32| {
        // il telo pende un poco tra le stecche
        let q = v(0.0, cima, 0.0).lerp(p, t);
        q - Vec3::Y * 0.05 * (t * PI).sin()
    };
    let passi = if liv == 0 { 4 } else { 1 };
    for k in 0..8 {
        let (a, c) = (giro[k], giro[(k + 1) % 8]);
        for i in 0..passi {
            let (t0, t1) = (i as f32 / passi as f32, (i + 1) as f32 / passi as f32);
            let q = [mezzo(a, t0), mezzo(c, t0), mezzo(c, t1), mezzo(a, t1)];
            let (q0, tri) = (q, i == 0);
            if tri {
                // davanti in su: verso scelto dalla normale
                let nn = (q0[3] - q0[0]).cross(q0[2] - q0[0]);
                let g = if nn.y > 0.0 {
                    [q0[0], q0[3], q0[2]]
                } else {
                    [q0[0], q0[2], q0[3]]
                };
                b.quadro([g[0], g[1], g[2], g[2]], &telo);
            } else {
                let nn = (q0[1] - q0[0]).cross(q0[3] - q0[0]);
                let g = if nn.y > 0.0 {
                    q0
                } else {
                    [q0[1], q0[0], q0[3], q0[2]]
                };
                b.quadro(g, &telo);
            }
        }
        // mantovana
        let giu = Vec3::Y * 0.2;
        b.foglio([a - giu, c - giu, c, a], &telo);
        if liv == 0 {
            for i in 0..4 {
                let t = |i: i32| 0.03 + 0.95 * i as f32 / 4.0;
                b.sbarra(
                    mezzo(a, t(i)) - Vec3::Y * 0.02,
                    mezzo(a, t(i + 1)) - Vec3::Y * 0.02,
                    0.018,
                    0.025,
                    &legno,
                );
            }
            b.sbarra(
                v(0.0, 1.95, 0.0),
                mezzo(a, 0.5) - Vec3::Y * 0.03,
                0.016,
                0.02,
                &legno,
            );
        }
    }
    b.tornio(
        v(0.0, cima, 0.0),
        &[[0.04, 0.0], [0.045, 0.03], [0.0, 0.08]],
        n,
        &legno,
    );
}

/// Lavagna a cavalletto davanti ai bar.
pub fn lavagna(b: &mut Banco, liv: u8) {
    let l = di(Strato::Legno).colore(0x6b4a2f);
    for giro in [0.0, PI] {
        b.posa(Vec3::ZERO, giro, |b| {
            b.con(
                Affine3A::from_rotation_translation(
                    Quat::from_rotation_x(0.22),
                    v(0.0, 0.0, -0.24),
                ),
                |b| {
                    b.cassa(
                        v(-0.3, 0.05, 0.0),
                        v(0.3, 1.08, 0.02),
                        if liv == 0 { 0.004 } else { 0.0 },
                        &l,
                    );
                    b.manifesto(
                        0.0,
                        [0.18, 1.04],
                        0.52,
                        -0.002,
                        Faccia::Lavagna,
                        modo::STAMPA,
                    );
                },
            );
        });
    }
}

/// Cartellone per manifesti (F4) su due piedi, con un manifesto per faccia.
pub fn cartellone(b: &mut Banco, liv: u8, facce: [Faccia; 2]) {
    let g = vernice(0x54595d);
    let s = if liv == 0 { 0.01 } else { 0.0 };
    for x in [-0.5, 0.5] {
        b.cassa(v(x - 0.035, 0.0, -0.035), v(x + 0.035, 2.25, 0.035), s, &g);
    }
    b.cassa(v(-0.52, 0.75, -0.045), v(0.52, 2.2, 0.045), s, &g);
    for (k, f) in facce.iter().enumerate() {
        b.posa(Vec3::ZERO, k as f32 * PI, |b| {
            b.manifesto(0.0, [0.83, 2.12], 0.9, -0.047, *f, modo::STAMPA)
        });
    }
}

/// Totem luminoso con la pianta della città.
pub fn totem(b: &mut Banco, liv: u8) {
    let g = vernice(0x2f3437);
    b.cassa(
        v(-0.42, 0.0, -0.07),
        v(0.42, 2.35, 0.07),
        if liv == 0 { 0.02 } else { 0.0 },
        &g,
    );
    for k in 0..2 {
        b.posa(Vec3::ZERO, k as f32 * PI, |b| {
            b.manifesto(
                0.0,
                [0.95, 2.05],
                0.77,
                -0.0715,
                Faccia::PiantaCitta,
                modo::LUMINOSO,
            )
        });
    }
    b.cassa(
        v(-0.42, 2.16, -0.075),
        v(0.42, 2.27, 0.075),
        0.0,
        &vernice(0x1c5fc0),
    );
}

/// Colonnina di ricarica con lo schermo, le prese e il cavo.
pub fn colonnina(b: &mut Banco, liv: u8) {
    let s = if liv == 0 { 0.025 } else { 0.0 };
    b.cassa(
        v(-0.26, 0.0, -0.17),
        v(0.26, 0.07, 0.17),
        0.005,
        &di(Strato::Cemento),
    );
    b.cassa(
        v(-0.2, 0.06, -0.12),
        v(0.2, 1.5, 0.12),
        s,
        &vernice(0xeceeee),
    );
    b.cassa(
        v(-0.205, 1.34, -0.125),
        v(0.205, 1.505, 0.125),
        s,
        &vernice(0x1f7a4a),
    );
    if liv < 2 {
        b.manifesto(
            0.0,
            [0.8, 1.32],
            0.34,
            -0.1212,
            Faccia::Ricarica,
            modo::LUMINOSO,
        );
        for x in [-1.0, 1.0] {
            b.posa(
                v(0.2 * x, 0.75, 0.0),
                if x > 0.0 { -PI / 2.0 } else { PI / 2.0 },
                |b| {
                    b.cassa(
                        v(-0.06, -0.08, -0.02),
                        v(0.06, 0.08, 0.0),
                        0.01,
                        &gomma(0x202325),
                    );
                },
            );
        }
        if liv == 0 {
            b.curva(
                &[
                    v(0.23, 0.75, 0.0),
                    v(0.33, 0.6, -0.02),
                    v(0.34, 0.3, 0.02),
                    v(0.27, 0.12, 0.05),
                    v(0.22, 0.3, 0.06),
                ],
                0.012,
                8,
                &gomma(0x15171a),
            );
        }
    }
}

/// Parchimetro.
pub fn parchimetro(b: &mut Banco, liv: u8) {
    let g = vernice(0x4c5357);
    let s = if liv == 0 { 0.02 } else { 0.0 };
    b.cassa(v(-0.13, 0.0, -0.1), v(0.13, 1.0, 0.1), s, &g);
    b.cassa(v(-0.18, 0.95, -0.14), v(0.18, 1.58, 0.14), s, &g);
    if liv < 2 {
        b.manifesto(
            0.0,
            [1.0, 1.52],
            0.32,
            -0.1412,
            Faccia::Parchimetro,
            modo::STAMPA,
        );
        b.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_x(0.35), v(0.0, 1.6, 0.0)),
            |b| {
                b.cassa(
                    v(-0.19, 0.0, -0.15),
                    v(0.19, 0.02, 0.15),
                    0.003,
                    &vernice(0x10141c),
                );
            },
        );
        b.posa(v(0.0, 1.58, 0.1), 0.0, |b| palo(b, 0.62, 0.02, 1));
        let q = tondo(Vec2::new(-0.16, 2.08), Vec2::new(0.16, 2.4), 0.02, 2);
        b.lastra(&q, 0.07, 0.08, &zinco());
        b.sagoma(
            &q,
            0.0685,
            Faccia::Parcheggio,
            [-0.16, 2.08, 0.16, 2.4],
            modo::SEGNALE,
        );
    }
}

/// Palina della fermata con gli orari.
pub fn palina(b: &mut Banco, liv: u8) {
    palo(b, 2.75, 0.03, liv);
    let q = tondo(
        Vec2::new(-0.25, 2.2),
        Vec2::new(0.25, 2.7),
        0.03,
        if liv == 0 { 4 } else { 1 },
    );
    b.lastra(&q, -0.05, -0.036, &zinco());
    b.sagoma(
        &q,
        -0.0512,
        Faccia::FermataBus,
        [-0.25, 2.2, 0.25, 2.7],
        modo::SEGNALE,
    );
    if liv < 2 {
        b.cassa(
            v(-0.17, 1.12, -0.055),
            v(0.17, 1.66, -0.032),
            0.006,
            &vernice(0x3a4045),
        );
        b.manifesto(
            0.0,
            [1.15, 1.63],
            0.31,
            -0.0562,
            Faccia::FermataOrari,
            modo::STAMPA,
        );
    }
}

/// Struttura della pensilina: si entra da -z (il lato strada). I vetri sono a parte ([`vetri_pensilina`]).
pub fn pensilina(b: &mut Banco, liv: u8) {
    let g = vernice(0x3b4247);
    let s = if liv == 0 { 0.012 } else { 0.0 };
    for x in [-1.75, 0.0, 1.75] {
        b.cassa(v(x - 0.04, 0.0, 0.62), v(x + 0.04, 2.45, 0.7), s, &g);
        b.cassa(v(x - 0.035, 2.38, -0.75), v(x + 0.035, 2.46, 0.7), s, &g);
    }
    // tetto curvo, grondaia e fascia davanti
    let n = if liv == 0 { 8 } else { 2 };
    let y = |t: f32| 2.47 + 0.13 * (t * PI).sin();
    for k in 0..n {
        let (a, c) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let z = |t: f32| 0.8 - 1.7 * t;
        for (d, su) in [(0.045, true), (0.0, false)] {
            let q = [
                v(-1.95, y(a) + d, z(a)),
                v(1.95, y(a) + d, z(a)),
                v(1.95, y(c) + d, z(c)),
                v(-1.95, y(c) + d, z(c)),
            ];
            if su {
                b.quadro(q, &g);
            } else {
                b.quadro_ao([q[1], q[0], q[3], q[2]], &vernice(0xc9cdcf), [0.7; 4]);
            }
        }
    }
    b.cassa(v(-1.95, 2.44, -0.93), v(1.95, 2.56, -0.89), 0.004, &g);
    b.cassa(v(-1.95, 2.44, 0.78), v(1.95, 2.52, 0.83), 0.004, &g);
    b.manifesto(
        -1.2,
        [2.455, 2.55],
        0.95,
        -0.9315,
        Faccia::Gas,
        modo::STAMPA,
    );
    // panca di legno
    if liv < 2 {
        for k in 0..3 {
            b.cassa(
                v(-1.45, 0.45, 0.24 + k as f32 * 0.12),
                v(0.6, 0.485, 0.34 + k as f32 * 0.12),
                s * 0.5,
                &di(Strato::Legno).colore(0x9a7148),
            );
        }
        for x in [-1.2, 0.3] {
            b.cassa(v(x - 0.03, 0.0, 0.3), v(x + 0.03, 0.45, 0.54), s * 0.5, &g);
        }
        // luce sotto il tetto
        b.cassa(
            v(-0.6, 2.415, -0.12),
            v(0.6, 2.45, 0.0),
            0.0,
            &crate::forma::Pennello::nuovo(Strato::Bianco)
                .tinto([0.95, 0.98, 1.0])
                .con(crate::lampioni::acceso(35.0)),
        );
        b.cassa(v(1.02, 0.95, 0.6), v(1.68, 1.9, 0.625), 0.004, &g);
        b.manifesto(
            1.35,
            [1.0, 1.85],
            0.6,
            0.5985,
            Faccia::FermataOrari,
            modo::STAMPA,
        );
    }
}

/// Vetri della pensilina: fondo e un fianco.
pub fn vetri_pensilina(b: &mut Banco) {
    let g = opaco(0xffffff);
    for (a, c) in [(-1.7, -0.05), (0.05, 1.7)] {
        b.foglio(
            [
                v(a, 0.2, 0.655),
                v(c, 0.2, 0.655),
                v(c, 2.3, 0.655),
                v(a, 2.3, 0.655),
            ],
            &g,
        );
    }
    b.foglio(
        [
            v(-1.75, 0.2, -0.5),
            v(-1.75, 0.2, 0.6),
            v(-1.75, 2.3, 0.6),
            v(-1.75, 2.3, -0.5),
        ],
        &g,
    );
}

/// Edicola con i giornali: chiosco ottagonale di lamiera verde con il tetto a cappello.
pub fn chiosco(b: &mut Banco, liv: u8) {
    let g = vernice(0x274b3d);
    let r = 1.35;
    let n = 8;
    b.tornio(
        Vec3::ZERO,
        &[[r + 0.12, 0.0], [r + 0.12, 0.12], [r, 0.12]],
        n,
        &di(Strato::Granito),
    );
    b.tornio(
        v(0.0, 0.12, 0.0),
        &[
            [r, 0.0],
            [r, 0.85],
            [r + 0.05, 0.87],
            [r + 0.05, 0.92],
            [r - 0.03, 0.93],
        ],
        n,
        &g,
    );
    b.tornio(
        v(0.0, 1.05, 0.0),
        &[[r - 0.06, 0.0], [r - 0.06, 1.15]],
        n,
        &vetro_scuro(),
    );
    b.tornio(
        v(0.0, 2.2, 0.0),
        &[
            [r - 0.05, 0.0],
            [r + 0.35, 0.05],
            [r + 0.38, 0.09],
            [r + 0.38, 0.28],
            [r + 0.1, 0.4],
            [0.5, 0.85],
            [0.16, 1.1],
            [0.12, 1.3],
            [0.0, 1.45],
        ],
        n,
        &g,
    );
    if liv < 2 {
        for k in 0..n {
            let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
            b.asta(v(c * r, 1.0, s * r), v(c * r, 2.24, s * r), 0.035, 8, &g);
            let a = (k as f32 + 0.5) / n as f32 * TAU;
            let d = r * (PI / 8.0).cos();
            b.posa(
                v(a.cos() * (d + 0.36), 2.3, a.sin() * (d + 0.36)),
                -a - PI / 2.0,
                |b| {
                    if k % 2 == 0 {
                        b.manifesto(
                            0.0,
                            [0.02, 0.17],
                            0.95,
                            -0.001,
                            Faccia::Edicola,
                            modo::LUMINOSO,
                        );
                    }
                },
            );
            if k % 2 == 1 {
                b.posa(
                    v(a.cos() * (d + 0.01), 0.0, a.sin() * (d + 0.01)),
                    -a - PI / 2.0,
                    |b| {
                        b.manifesto(
                            0.0,
                            [1.1, 1.95],
                            0.6,
                            -0.002,
                            [
                                Faccia::Manifesto1,
                                Faccia::Manifesto3,
                                Faccia::Manifesto5,
                                Faccia::Manifesto2,
                            ][k / 2],
                            modo::STAMPA,
                        );
                    },
                );
            }
        }
    }
}
