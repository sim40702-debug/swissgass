//! Mezzi fermi: auto parcheggiate, bus alle fermate, carrozze in stazione, cabine e vetture di funivia e funicolare.

use super::officina::*;
use super::tavola::Faccia;
use crate::forma::Pennello;
use crate::strato::Strato;
use glam::{Affine3A, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Curva morbida per punti (z crescente), senza oltrepassarli.
fn curva(p: &[(f32, f32)], z: f32) -> f32 {
    if z <= p[0].0 {
        return p[0].1;
    }
    for k in p.windows(2) {
        if z <= k[1].0 {
            let t = (z - k[0].0) / (k[1].0 - k[0].0);
            return k[0].1 + (k[1].1 - k[0].1) * t * t * (3.0 - 2.0 * t);
        }
    }
    p[p.len() - 1].1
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

/// Come [`fessura`], ma segue un fianco bombato: `x(z, y)` è la superficie.
fn fessura_su(b: &mut Banco, lato: f32, x: &dyn Fn(f32, f32) -> f32, p: &[(f32, f32)], larga: f32) {
    let s = opaco(0x0b0c0d);
    let q = |z: f32, y: f32| v(lato * (x(z, y) + 0.0025), y, z);
    for k in p.windows(2) {
        for i in 0..5 {
            let t = |i: i32| {
                let t = i as f32 / 5.0;
                (
                    k[0].0 + (k[1].0 - k[0].0) * t,
                    k[0].1 + (k[1].1 - k[0].1) * t,
                )
            };
            let (a, c) = (t(i), t(i + 1));
            let d = Vec2::new(c.0 - a.0, c.1 - a.1).normalize_or(Vec2::Y);
            let n = Vec2::new(-d.y, d.x) * larga / 2.0;
            let g = |p: (f32, f32), s: f32| q(p.0 + n.x * s, p.1 + n.y * s);
            let f = [g(a, -1.0), g(a, 1.0), g(c, 1.0), g(c, -1.0)];
            let su = (f[1] - f[0]).cross(f[3] - f[0]).x * lato > 0.0;
            b.quadro(if su { f } else { [f[1], f[0], f[3], f[2]] }, &s);
        }
    }
}

/// Le tre auto parcheggiate.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Auto {
    Compatta,
    Familiare,
    Furgone,
}

/// Auto ferma, larga 1.78, che guarda -z. La carrozzeria prende il colore dell'esemplare.
pub fn auto(b: &mut Banco, tipo: Auto, liv: u8) {
    let vern = vernice_varia();
    let vetro = vetro_scuro();
    let nero = gomma(0x1b1d1f);
    let (zf, zr, r) = match tipo {
        Auto::Compatta => (-1.24, 1.24, 0.31),
        Auto::Familiare => (-1.38, 1.36, 0.325),
        Auto::Furgone => (-1.5, 1.52, 0.34),
    };
    // profilo del cofano e della linea di cintura
    let (cofano, cima, dietro): (&[(f32, f32)], &[(f32, f32)], f32) = match tipo {
        Auto::Compatta => (
            &[
                (-1.98, 0.6),
                (-1.9, 0.73),
                (-1.7, 0.81),
                (-0.95, 0.95),
                (-0.7, 0.97),
                (1.2, 1.0),
                (1.8, 1.0),
                (1.95, 0.93),
                (2.0, 0.8),
            ],
            &[
                (-0.98, 0.94),
                (-0.1, 1.42),
                (0.35, 1.49),
                (1.1, 1.46),
                (1.5, 1.38),
                (1.86, 1.0),
            ],
            2.0,
        ),
        Auto::Familiare => (
            &[
                (-2.24, 0.58),
                (-2.14, 0.71),
                (-1.9, 0.79),
                (-1.0, 0.92),
                (-0.75, 0.95),
                (1.2, 0.99),
                (2.05, 1.0),
                (2.22, 0.92),
                (2.26, 0.78),
            ],
            &[
                (-1.05, 0.91),
                (-0.12, 1.4),
                (0.35, 1.46),
                (1.4, 1.44),
                (1.9, 1.36),
                (2.18, 0.99),
            ],
            2.26,
        ),
        Auto::Furgone => (
            &[
                (-2.3, 0.62),
                (-2.22, 0.86),
                (-1.95, 1.0),
                (-1.55, 1.08),
                (-1.3, 1.1),
                (2.0, 1.12),
                (2.3, 1.12),
                (2.35, 1.1),
            ],
            &[
                (-1.62, 1.05),
                (-0.85, 1.8),
                (-0.5, 1.88),
                (2.1, 1.88),
                (2.28, 1.82),
                (2.34, 1.12),
            ],
            2.36,
        ),
    };
    let davanti = cofano[0].0;
    let w0 = if tipo == Auto::Furgone { 0.93 } else { 0.885 };
    let larga = |z: f32| {
        let a = ((davanti + 0.42 - z) / 0.42).clamp(0.0, 1.0);
        let c = ((z - dietro + 0.3) / 0.3).clamp(0.0, 1.0);
        w0 * (1.0 - 0.2 * a * a - 0.09 * c * c)
    };
    let arco = r + 0.055;
    let basso = |z: f32| {
        let mut y: f32 = 0.2
            + 0.05
                * (((davanti + 0.3 - z) / 0.3).clamp(0.0, 1.0)
                    + ((z - dietro + 0.3) / 0.3).clamp(0.0, 1.0));
        for c in [zf, zr] {
            let d = (z - c).abs();
            if d < arco && liv < 2 {
                y = y.max(r + (arco * arco - d * d).sqrt());
            }
        }
        y
    };
    let fianco = |y: f32, alto: f32| {
        let t = (y / alto).clamp(0.0, 1.0);
        // bombato: massimo a metà, rientra sotto e sopra
        0.93 + 0.07 * (1.0 - ((t - 0.62) / 0.62).powi(2)).max(0.0)
            - 0.035 * ((t - 0.86) / 0.14).clamp(0.0, 1.0)
    };
    // stazioni: fitte attorno ai passaruota
    let mut zs: Vec<f32> = vec![];
    let passo = [0.12, 0.8, 1.4][liv.min(2) as usize];
    let mut z = davanti;
    while z < dietro {
        zs.push(z);
        z += passo;
    }
    zs.push(dietro);
    if liv < 2 {
        for c in [zf, zr] {
            let k = [14, 5][liv as usize];
            for i in 0..=k {
                zs.push(c - (i as f32 / k as f32 * PI).cos() * (arco - 0.0005));
            }
            zs.push(c - arco - 0.002);
            zs.push(c + arco + 0.002);
        }
        zs.extend(
            cofano
                .iter()
                .enumerate()
                .filter(|(i, _)| liv == 0 || i % 2 == 0)
                .map(|(_, p)| p.0),
        );
    } else {
        zs.extend([
            davanti + 0.3,
            cofano[3].0,
            cofano[4].0,
            cofano[cofano.len() - 2].0,
        ]);
    }
    zs.sort_by(f32::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 0.0015);
    let sezione = |z: f32| -> Vec<Vec3> {
        let (y0, y1, w) = (basso(z), curva(cofano, z), larga(z));
        let y0 = y0.min(y1 - 0.02);
        let mut s = Vec::new();
        let quote: &[f32] = match liv {
            0 => &[0.0, 0.14, 0.34, 0.56, 0.74, 0.88, 0.96],
            1 => &[0.0, 0.3, 0.62, 0.95],
            _ => &[0.0, 0.62, 0.96],
        };
        for t in quote {
            let y = y0 + (y1 - y0) * t;
            s.push(v(w * fianco(y, y1), y, z));
        }
        s.push(v(w * 0.86, y1 + 0.004, z));
        if liv == 0 {
            s.push(v(w * 0.5, y1 + 0.022, z));
        }
        s.push(v(0.0, y1 + 0.03, z));
        let altra: Vec<Vec3> = s.iter().rev().skip(1).map(|p| v(-p.x, p.y, p.z)).collect();
        s.extend(altra);
        s
    };
    let mut sez: Vec<Vec<Vec3>> = zs.iter().map(|z| sezione(*z)).collect();
    // muso e coda chiusi: l'ultima sezione si schiaccia verso il mezzo
    let chiudi = |s: &[Vec3], x: f32, y: f32, dz: f32| -> Vec<Vec3> {
        s.iter()
            .map(|p| v(p.x * x, 0.45 + (p.y - 0.45) * y, p.z + dz))
            .collect()
    };
    let (s0, s1) = (sez[0].clone(), sez[sez.len() - 1].clone());
    let chiusure: &[(f32, f32, f32)] = if liv == 0 {
        &[(0.985, 0.9, 0.035), (0.95, 0.62, 0.055), (0.9, 0.0, 0.06)]
    } else {
        &[(0.93, 0.0, 0.06)]
    };
    for &(x, y, d) in chiusure {
        sez.insert(0, chiudi(&s0, x, y, -d));
        sez.push(chiudi(&s1, x, y, d * 0.8));
    }
    b.guscio(sez, &vern, 0.86);
    // sotto: vasca scura che chiude i passaruota
    b.cassa(
        v(-w0 * 0.8, 0.2, davanti + 0.12),
        v(w0 * 0.8, 0.62, dietro - 0.1),
        0.0,
        &nero,
    );

    // abitacolo di vetro
    let (c0, c1) = (cima[0].0, cima[cima.len() - 1].0);
    let mut zc: Vec<f32> = cima.iter().map(|p| p.0).collect();
    let k = [18, 3, 0][liv.min(2) as usize];
    zc.extend((0..=k).map(|i| c0 + (c1 - c0) * i as f32 / k as f32));
    zc.sort_by(f32::total_cmp);
    zc.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    let tetto = if tipo == Auto::Furgone { 0.74 } else { 0.61 };
    let vetrata = |z: f32, fuori: f32| -> Vec<Vec3> {
        let base = curva(cofano, z) - 0.01;
        let y = spezzata(cima, z).max(base + 0.004);
        let alto = (y - base) / (if tipo == Auto::Furgone { 0.76 } else { 0.48 });
        let wb = larga(z) * 0.915 + fuori;
        let wt = (wb + (tetto - wb) * alto.clamp(0.0, 1.0)) + fuori;
        let mut s = vec![
            v(wb, base, z),
            v(wt + (wb - wt) * 0.45, base + (y - base) * 0.55, z),
            v(wt, base + (y - base) * 0.92, z),
            v(wt - 0.05, y + fuori, z),
            v(wt * 0.5, y + 0.025 * alto + fuori, z),
            v(0.0, y + 0.035 * alto + fuori, z),
        ];
        let altra: Vec<Vec3> = s.iter().rev().skip(1).map(|p| v(-p.x, p.y, p.z)).collect();
        s.extend(altra);
        s
    };
    b.guscio(zc.iter().map(|z| vetrata(*z, 0.0)).collect(), &vetro, 0.8);
    // tetto e montanti verniciati, appena fuori dal vetro
    let dentro: Vec<f32> = zc
        .iter()
        .copied()
        .filter(|z| *z > cima[1].0 - 0.03 && *z < cima[cima.len() - 2].0 + 0.03)
        .collect();
    let tetti: Vec<Vec<Vec3>> = dentro
        .iter()
        .map(|z| {
            let s = vetrata(*z, 0.006);
            s[2..s.len() - 2].to_vec()
        })
        .collect();
    b.guscio(tetti, &vern, 0.8);
    if liv < 2 {
        let orlo = |z: f32, lato: f32, j: usize| {
            let p = vetrata(z, 0.004)[j];
            v(p.x * lato, p.y, p.z)
        };
        let montante = |b: &mut Banco, z0: f32, z1: f32, l: f32, pen: &Pennello| {
            for lato in [-1.0, 1.0] {
                let q: Vec<Vec3> = (0..3)
                    .map(|j| orlo(z0 + (z1 - z0) * j as f32 / 2.0, lato, j))
                    .collect();
                for j in 0..2 {
                    b.sbarra(q[j], q[j + 1], l, 0.03, pen);
                }
            }
        };
        // davanti: segue il bordo del parabrezza
        for lato in [-1.0, 1.0] {
            let (p, q) = (orlo(cima[0].0 + 0.05, lato, 2), orlo(cima[1].0, lato, 2));
            b.sbarra(p, q, 0.06, 0.05, &vern);
            let e = cima.len();
            let (p, q) = (
                orlo(cima[e - 2].0, lato, 2),
                orlo(cima[e - 1].0 - 0.05, lato, 1),
            );
            b.sbarra(p, q, 0.09, 0.05, &vern);
        }
        let porte = if tipo == Auto::Furgone {
            vec![-0.32, 0.9]
        } else {
            vec![0.22, 1.12]
        };
        for z in &porte {
            if tipo != Auto::Furgone {
                montante(b, *z, *z + 0.03, 0.07, &nero);
            }
        }
    }
    if tipo == Auto::Furgone {
        // vano di carico cieco: lamiera su tutto il giro, vetro solo nel portellone
        let mut zf: Vec<f32> = zc
            .iter()
            .copied()
            .filter(|z| *z > -0.26 && *z < 2.24)
            .collect();
        zf.insert(0, -0.28);
        zf.push(2.25);
        b.guscio(zf.iter().map(|z| vetrata(*z, 0.007)).collect(), &vern, 0.8);
    }
    // ruote
    for z in [zf, zr] {
        for l in [-1.0, 1.0] {
            b.ruota(
                v(l * (w0 - if liv < 2 { 0.115 } else { 0.08 }), r, z),
                r,
                0.2,
                l,
                liv,
                5 + (tipo as usize) * 2,
            );
        }
    }
    // fanali, calandra, targhe, specchi, fessure
    let fanale = vernice(0xc3cbd0);
    let rosso = vernice(0x7c0c12);
    for l in [-1.0f32, 1.0] {
        let y = curva(cofano, davanti + 0.1) - 0.09;
        let xf = larga(davanti + 0.09) * 0.8;
        b.con(
            Affine3A::from_rotation_translation(
                Quat::from_rotation_y(-l * 0.5),
                v(l * xf, y, davanti + 0.075),
            ),
            |b| {
                if liv >= 2 {
                    b.cassa(v(-0.15, -0.05, -0.045), v(0.15, 0.05, 0.03), 0.0, &fanale);
                } else {
                    b.sfera(
                        Vec3::ZERO,
                        v(0.17, 0.062, 0.05),
                        if liv == 0 { 16 } else { 8 },
                        if liv == 0 { 6 } else { 4 },
                        &fanale,
                    );
                }
            },
        );
        let yp = curva(cofano, dietro - 0.1) - 0.14;
        b.con(
            Affine3A::from_rotation_translation(
                Quat::from_rotation_y(l * 0.35),
                v(l * larga(dietro) * 0.82, yp, dietro - 0.02),
            ),
            |b| {
                b.cassa(v(-0.11, -0.08, -0.04), v(0.11, 0.08, 0.035), 0.025, &rosso);
            },
        );
        if liv < 2 {
            let zs = cima[0].0 + 0.42;
            b.con(
                Affine3A::from_translation(v(l * (w0 + 0.055), curva(cofano, zs) + 0.07, zs)),
                |b| {
                    b.sfera(
                        Vec3::ZERO,
                        v(0.09, 0.06, 0.05),
                        if liv == 0 { 10 } else { 5 },
                        if liv == 0 { 6 } else { 3 },
                        &vern,
                    );
                    b.manifesto_specchio();
                },
            );
            let pelle = |z: f32, y: f32| larga(z) * fianco(y, curva(cofano, z));
            let yc = curva(cofano, 0.2) - 0.012;
            let q = porte_fianco(tipo);
            if liv > 0 {
                continue;
            }
            fessura_su(
                b,
                l,
                &pelle,
                &[(q[0], yc), (q[0] + 0.02, 0.34), (q[1], 0.29), (q[1], yc)],
                0.009,
            );
            if tipo != Auto::Furgone {
                fessura_su(
                    b,
                    l,
                    &pelle,
                    &[
                        (q[1], 0.29),
                        (q[2] - 0.12, 0.33),
                        (q[2], 0.68),
                        (q[2] + 0.02, yc),
                    ],
                    0.009,
                );
            } else {
                fessura_su(
                    b,
                    l,
                    &pelle,
                    &[(q[1], 0.29), (0.72, 0.29), (0.72, yc)],
                    0.009,
                );
            }
            for z in [
                q[1] - 0.14,
                if tipo == Auto::Furgone {
                    q[1] + 0.2
                } else {
                    q[2] - 0.14
                },
            ] {
                let x = l * pelle(z, yc - 0.1);
                b.cassa(
                    v(x - l * 0.004, yc - 0.115, z - 0.09),
                    v(x + l * 0.022, yc - 0.088, z + 0.09),
                    0.008,
                    &vern,
                );
            }
            if liv == 0 {
                // fascia paracolpi scura in basso
                let k: Vec<(f32, f32)> = (0..=8)
                    .map(|i| {
                        (
                            zf + arco + 0.02 + (zr - zf - 2.0 * arco - 0.04) * i as f32 / 8.0,
                            0.245,
                        )
                    })
                    .collect();
                fessura_su(b, l, &pelle, &k, 0.075);
            }
        }
    }
    let targa = [Faccia::Targa0, Faccia::Targa1, Faccia::Targa2][tipo as usize];
    b.cassa(
        v(-0.5, 0.27, davanti - 0.066),
        v(0.5, 0.37, davanti + 0.1),
        0.015,
        &nero,
    );
    b.manifesto(0.0, [0.4, 0.5], 0.32, davanti - 0.066, targa, modo::STAMPA);
    b.posa(v(0.0, 0.0, dietro + 0.05), PI, |b| {
        b.manifesto(0.0, [0.52, 0.64], 0.42, -0.006, targa, modo::STAMPA);
        b.cassa(v(-0.6, 0.25, -0.006), v(0.6, 0.33, 0.1), 0.015, &nero);
    });
    if liv == 0 {
        b.cassa(
            v(-0.42, 0.52, davanti - 0.052),
            v(0.42, 0.62, davanti + 0.05),
            0.012,
            &nero,
        );
        for k in 0..3 {
            b.cassa(
                v(-0.4, 0.537 + 0.028 * k as f32, davanti - 0.057),
                v(0.4, 0.543 + 0.028 * k as f32, davanti),
                0.002,
                &cromo(),
            );
        }
    }
}

fn porte_fianco(t: Auto) -> [f32; 3] {
    match t {
        Auto::Compatta => [-0.68, 0.24, 0.86],
        Auto::Familiare => [-0.78, 0.22, 0.98],
        Auto::Furgone => [-1.0, -0.3, 0.0],
    }
}

impl Banco {
    /// Vetrino dello specchio retrovisore, rivolto indietro.
    fn manifesto_specchio(&mut self) {
        self.quadro(
            [
                v(-0.07, -0.042, 0.051),
                v(0.07, -0.042, 0.051),
                v(0.07, 0.042, 0.051),
                v(-0.07, 0.042, 0.051),
            ],
            &cromo(),
        );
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

/// Quanto arretra la fronte di un bus alla quota `y`: dritta fino al cruscotto, poi inclinata.
fn inclina(y: f32) -> f32 {
    let t = ((y - 0.95) / 2.1).max(0.0);
    0.34 * t.powf(1.4)
}

/// Bus. `snodato` = 17.8 m in due casse con il soffietto, se no 12 m. Le porte stanno a destra (+x).
pub fn bus(b: &mut Banco, snodato: bool, liv: u8) {
    let (corpo, fascia, logo, led) = if snodato {
        (
            vernice(0xe9e1c4),
            vernice(0x1f6fc4),
            Faccia::BusGass,
            Faccia::LedAscona,
        )
    } else {
        (
            vernice(0xf7c600),
            vernice(0xc8161d),
            Faccia::BusPosta,
            Faccia::LedVallemaggia,
        )
    };
    let m = 1.27;
    let lungo = if snodato { 17.8 } else { 12.0 };
    let casse: Vec<(f32, f32, Vec<f32>, Vec<f32>)> = if snodato {
        vec![
            (-8.9, 1.3, vec![-6.2, -0.6], vec![-8.25, -3.4]),
            (2.5, 8.9, vec![5.6], vec![3.4, 7.2]),
        ]
    } else {
        vec![(-6.0, 6.0, vec![-3.3, 3.0], vec![-5.35, 0.1])]
    };
    let r = 0.48;
    let arco = r + 0.07;
    for (ic, (z0, z1, ruote, porte)) in casse.iter().enumerate() {
        let muso = ic == 0;
        let coda = ic + 1 == casse.len();
        let mut zs: Vec<f32> = (0..=[24, 8, 3][liv.min(2) as usize])
            .map(|k| z0 + (z1 - z0) * k as f32 / [24.0, 8.0, 3.0][liv.min(2) as usize])
            .collect();
        for c in ruote {
            let k = [14, 8, 4][liv.min(2) as usize];
            if liv < 2 {
                zs.extend((0..=k).map(|i| c - (i as f32 / k as f32 * PI).cos() * (arco - 0.0005)));
                zs.extend([c - arco - 0.003, c + arco + 0.003]);
            }
        }
        if muso {
            zs.extend([z0 + 0.03, z0 + 0.08, z0 + 0.16]);
        }
        if coda {
            zs.extend([z1 - 0.03, z1 - 0.08, z1 - 0.16]);
        }
        zs.sort_by(f32::total_cmp);
        zs.dedup_by(|a, b| (*a - *b).abs() < 0.002);
        let sezione = |z: f32| -> Vec<Vec3> {
            let mut y0: f32 = 0.32;
            for c in ruote {
                let d = (z - c).abs();
                if d < arco && liv < 2 {
                    y0 = y0.max(r + (arco * arco - d * d).sqrt());
                }
            }
            // spigoli tondi davanti e dietro
            let t = (if muso {
                ((z0 + 0.16 - z) / 0.16).clamp(0.0, 1.0)
            } else {
                0.0
            })
            .max(if coda {
                ((z - z1 + 0.16) / 0.16).clamp(0.0, 1.0)
            } else {
                0.0
            });
            let w = m - 0.16 * (1.0 - (1.0 - t * t).sqrt());
            let k = 0.14 * (1.0 - (1.0 - t * t).sqrt());
            let mut s = Vec::new();
            let quote: &[f32] = [
                &[0.0, 0.05, 0.45, 0.7, 1.0, 1.8, 2.72][..],
                &[0.0, 0.7, 1.8, 2.72],
                &[0.0, 2.72],
            ][liv.min(2) as usize];
            for y in quote {
                s.push(v(w, (0.32f32 + y).max(y0 + y * 0.02).min(3.02 - k), z));
            }
            let tondi: &[(f32, f32)] = [
                &[(0.03, 0.09), (0.1, 0.15), (0.3, 0.19)][..],
                &[(0.1, 0.15)],
                &[(0.1, 0.15)],
            ][liv.min(2) as usize];
            for (dx, dy) in tondi {
                s.push(v(w - dx, 2.95 - k + dy, z));
            }
            s.push(v(0.0, 3.17 - k, z));
            let altra: Vec<Vec3> = s.iter().rev().skip(1).map(|p| v(-p.x, p.y, p.z)).collect();
            s.extend(altra);
            s
        };
        let piega = |p: Vec3| {
            if muso {
                p + Vec3::Z * inclina(p.y) * ((z0 + 0.95 - p.z) / 0.95).clamp(0.0, 1.0)
            } else {
                p
            }
        };
        b.guscio(
            zs.iter()
                .map(|z| sezione(*z).into_iter().map(piega).collect())
                .collect(),
            &corpo,
            0.8,
        );
        // chiusure
        for (z, verso) in [(*z0, -1.0f32), (*z1, 1.0)] {
            if muso && verso < 0.0 {
                continue; // davanti c'è la fronte bombata
            }
            let w = if (verso < 0.0 && muso) || (verso > 0.0 && coda) {
                m - 0.16
            } else {
                m
            };
            let q = [
                v(-w * verso, 0.32, z),
                v(w * verso, 0.32, z),
                v(w * verso, 3.0, z),
                v(-w * verso, 3.0, z),
            ];
            b.quadro(q, &corpo);
        }
        b.cassa(
            v(-m * 0.85, 0.3, z0 + 0.2),
            v(m * 0.85, 1.05, z1 - 0.2),
            0.0,
            &gomma(0x121314),
        );
        // fascia colorata in basso, vetrate, porte
        let v_int = finestrini();
        for l in [-1.0f32, 1.0] {
            let x = l * m;
            let mut tagli: Vec<[f32; 2]> = vec![];
            if l > 0.0 {
                for p in porte {
                    tagli.push([p - 0.66, p + 0.66]);
                    finestra(b, x, [p - 0.62, p - 0.02], [0.42, 2.62], liv, &v_int);
                    finestra(b, x, [p + 0.02, p + 0.62], [0.42, 2.62], liv, &v_int);
                    if liv == 0 {
                        for s in [-0.08, 0.08] {
                            b.asta(
                                v(x + 0.03, 0.9, p + s),
                                v(x + 0.03, 1.9, p + s),
                                0.014,
                                8,
                                &vernice(0xe0b414),
                            );
                        }
                    }
                }
            }
            let mut z = z0 + if muso { 0.98 } else { 0.3 };
            let fine = z1 - 0.25;
            while z < fine - 0.5 {
                let mut e = (z + 1.42).min(fine);
                if let Some(t) = tagli.iter().find(|t| z < t[1] && e > t[0]) {
                    if t[0] - z > 0.5 {
                        e = t[0] - 0.06;
                    } else {
                        z = t[1] + 0.06;
                        continue;
                    }
                }
                finestra(b, x, [z, e - 0.05], [1.28, 2.62], liv, &v_int);
                z = e;
            }
            // vetri incollati: fra un finestrino e l'altro è nero
            if liv < 2 {
                let k = |z: f32, y: f32| v(x + l * 0.002, y, z);
                let (a, c) = (z0 + if muso { 0.95 } else { 0.2 }, z1 - 0.2);
                let p = [k(a, 1.22), k(c, 1.22), k(c, 2.68), k(a, 2.68)];
                b.quadro(
                    if l > 0.0 { [p[1], p[0], p[3], p[2]] } else { p },
                    &gomma(0x15171a),
                );
            }
            // fascia
            let mut q = *z0 + 0.17;
            let mut passi: Vec<(f32, f32)> = vec![];
            let mut buchi: Vec<[f32; 2]> = tagli.clone();
            buchi.extend(ruote.iter().map(|c| [c - arco, c + arco]));
            buchi.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for c in buchi {
                if c[0] > q {
                    passi.push((q, c[0]));
                }
                q = q.max(c[1]);
            }
            if q < z1 - 0.17 {
                passi.push((q, z1 - 0.17));
            }
            for (a, c) in passi {
                let k = |z: f32, y: f32| v(x + l * 0.003, y, z);
                let p = [k(a, 0.4), k(c, 0.4), k(c, 0.72), k(a, 0.72)];
                b.quadro(if l > 0.0 { [p[1], p[0], p[3], p[2]] } else { p }, &fascia);
            }
            // scritta
            if ic == 0 {
                let zc = if snodato {
                    -1.9
                } else {
                    if l > 0.0 { 1.6 } else { -0.2 }
                };
                b.posa(
                    v(x + l * 0.004, 0.0, zc),
                    if l > 0.0 { -PI / 2.0 } else { PI / 2.0 },
                    |b| {
                        b.manifesto(0.0, [0.78, 1.16], 2.0, 0.0, logo, modo::STAMPA);
                    },
                );
            }
        }
        for c in ruote {
            for l in [-1.0, 1.0] {
                b.ruota(
                    v(l * (m - if liv < 2 { 0.17 } else { 0.12 }), r, *c),
                    r,
                    0.27,
                    l,
                    liv,
                    8,
                );
            }
        }
        b.cassa(
            v(-0.8, 3.12, z0 + (z1 - z0) * 0.3),
            v(0.8, 3.36, z0 + (z1 - z0) * 0.62),
            0.05,
            &corpo,
        );
    }
    // fronte bombata: carrozzeria sotto, parabrezza alto e indicatore in un solo vetro scuro
    let zf = -lungo / 2.0;
    let mezza = m - 0.16;
    let fronte = |x: f32, y: f32, fuori: f32| {
        let t = x / mezza;
        v(x, y, zf + inclina(y) - 0.13 * (1.0 - t * t) - fuori)
    };
    let passi = [10, 4, 2][liv.min(2) as usize];
    let pezza = |b: &mut Banco, w: f32, quote: &[f32], fuori: f32, pen: &Pennello, vetro: bool| {
        for y in quote.windows(2) {
            for k in 0..passi {
                let x = |k: usize| w - 2.0 * w * k as f32 / passi as f32;
                let q = [
                    fronte(x(k), y[0], fuori),
                    fronte(x(k + 1), y[0], fuori),
                    fronte(x(k + 1), y[1], fuori),
                    fronte(x(k), y[1], fuori),
                ];
                b.quadro(q, pen);
                // normali della superficie curva, non della faccetta
                let n = b.f.uv.len();
                for (j, p) in q.iter().enumerate() {
                    let c = 2.0 * 0.13 * p.x / (mezza * mezza);
                    let i = (inclina(p.y + 0.05) - inclina(p.y - 0.05)) / 0.1;
                    b.f.normali[n - 4 + j] = v(c, i, -1.0).normalize().into();
                    if vetro {
                        b.f.uv[n - 4 + j] = [p.x, p.y];
                    }
                }
            }
        }
    };
    pezza(
        b,
        mezza,
        &[0.32, 0.6, 1.0, 1.6, 2.3, 3.0],
        0.0,
        &corpo,
        false,
    );
    pezza(
        b,
        1.08,
        &[0.98, 1.6, 2.3, 2.97],
        0.005,
        &gomma(0x101214),
        false,
    );
    pezza(
        b,
        1.03,
        &[1.03, 1.6, 2.3, 2.5],
        0.01,
        &porta_tinta(Strato::AsfaltoVecchio),
        true,
    );
    // l'indicatore sta dietro il vetro, dritto
    b.manifesto(
        0.0,
        [2.6, 2.9],
        1.3,
        fronte(0.0, 2.6, 0.02).z,
        led,
        modo::LUMINOSO,
    );
    b.manifesto(
        0.0,
        [0.44, 0.56],
        0.42,
        fronte(0.0, 0.5, 0.012).z,
        Faccia::Targa3,
        modo::STAMPA,
    );
    // fari: di notte i mezzi in servizio li tengono accesi
    let bianca = Pennello::nuovo(Strato::Bianco)
        .tinto([1.0, 0.96, 0.88])
        .con(crate::lampioni::acceso(45.0));
    let rossa = Pennello::nuovo(Strato::Bianco)
        .tinto([1.0, 0.03, 0.02])
        .con(crate::lampioni::acceso(5.0));
    for l in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, f: f32| fronte(l * x, y, f);
        let lato = |q: [Vec3; 4]| if l > 0.0 { [q[1], q[0], q[3], q[2]] } else { q };
        // gruppo ottico nero con due luci e la striscia
        let gruppo = |b: &mut Banco, x: [f32; 2], y: [f32; 2], f: f32, pen: &Pennello| {
            b.quadro(
                lato([
                    p(x[0], y[0], f),
                    p(x[1], y[0], f),
                    p(x[1], y[1], f),
                    p(x[0], y[1], f),
                ]),
                pen,
            );
        };
        gruppo(b, [0.58, 1.06], [0.62, 0.84], 0.008, &gomma(0x0e1012));
        gruppo(b, [0.64, 0.78], [0.66, 0.76], 0.014, &bianca);
        gruppo(b, [0.86, 1.0], [0.66, 0.76], 0.014, &bianca);
        gruppo(b, [0.62, 1.03], [0.8, 0.82], 0.014, &bianca);
    }
    if liv < 2 {
        // fascia bassa del paraurti
        pezza(
            b,
            mezza - 0.02,
            &[0.33, 0.42],
            0.006,
            &gomma(0x1a1c1f),
            false,
        );
        for l in [-1.0f32, 1.0] {
            let giu = fronte(l * 0.1, 1.06, 0.02);
            let su = fronte(l * 0.82, 1.42, 0.022);
            b.asta(giu, su, 0.012, 6, &gomma(0x101112));
            b.curva(
                &[
                    v(l * 1.14, 2.75, zf + 0.3),
                    v(l * 1.36, 2.74, zf - 0.02),
                    v(l * 1.4, 2.5, zf - 0.12),
                ],
                0.022,
                8,
                &gomma(0x15171a),
            );
            b.cassa(
                v(l * 1.4 - 0.1, 2.02, zf - 0.17),
                v(l * 1.4 + 0.1, 2.52, zf - 0.07),
                0.03,
                &gomma(0x15171a),
            );
        }
    }
    b.posa(v(0.0, 0.0, lungo / 2.0), PI, |b| {
        b.quadro(
            [
                v(0.95, 1.6, -0.005),
                v(-0.95, 1.6, -0.005),
                v(-0.95, 2.6, -0.005),
                v(0.95, 2.6, -0.005),
            ],
            &finestrini(),
        );
        for l in [-1.0f32, 1.0] {
            b.cassa(
                v(l * 0.98, 0.8, -0.02),
                v(l * 1.1, 1.3, 0.02),
                0.01,
                &vernice(0x8c1016),
            );
            let (a, c) = (l * 1.04 + 0.04, l * 1.04 - 0.04);
            b.quadro(
                [
                    v(a, 0.86, -0.024),
                    v(c, 0.86, -0.024),
                    v(c, 1.08, -0.024),
                    v(a, 1.08, -0.024),
                ],
                &rossa,
            );
        }
        if liv < 2 {
            // griglia del motore
            for k in 0..5 {
                let y = 0.92 + k as f32 * 0.09;
                b.cassa(
                    v(-0.75, y, -0.015),
                    v(0.75, y + 0.05, 0.01),
                    0.0,
                    &gomma(0x1b1d20),
                );
            }
        }
        b.manifesto(0.0, [0.7, 0.82], 0.5, -0.006, Faccia::Targa3, modo::STAMPA);
    });
    if snodato {
        // soffietto a fisarmonica
        let g = gomma(0x33363a);
        let n = if liv == 0 { 13 } else { 3 };
        let sez: Vec<Vec<Vec3>> = (0..=n)
            .map(|k| {
                let z = 1.25 + 1.3 * k as f32 / n as f32;
                let w = 1.16 + if k % 2 == 0 { 0.05 } else { -0.03 };
                vec![
                    v(w, 0.42, z),
                    v(w, 2.9, z),
                    v(w - 0.08, 3.0, z),
                    v(-w + 0.08, 3.0, z),
                    v(-w, 2.9, z),
                    v(-w, 0.42, z),
                ]
            })
            .collect();
        b.guscio(sez, &g, 0.3);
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
    b.cassa(
        v(-w + 0.03, y0 + 0.9, -l + 0.03),
        v(w - 0.03, y1 - 0.2, l - 0.03),
        0.05,
        &vetro_scuro(),
    );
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
