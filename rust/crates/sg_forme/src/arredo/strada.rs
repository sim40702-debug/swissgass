//! Modelli della strada: semafori, segnali, specchi, paletti, transenne, pali.

use super::officina::*;
use super::tavola::Faccia;
use crate::forma::Pennello;
use crate::strato::Strato;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn lati(liv: u8, vicino: usize) -> usize {
    match liv {
        0 => vicino,
        1 => (vicino / 2).max(5),
        _ => 4,
    }
}

/// Palo tondo zincato con la piastra e i bulloni a terra e il tappo in cima.
pub fn palo(b: &mut Banco, alto: f32, r: f32, liv: u8) {
    let z = zinco();
    if liv >= 2 {
        b.cassa(v(-r, 0.0, -r), v(r, alto, r), 0.0, &z);
        return;
    }
    let n = lati(liv, 16);
    b.tornio(
        Vec3::ZERO,
        &[
            [r, 0.0],
            [r, alto - 0.01],
            [r * 0.8, alto],
            [0.0, alto + 0.004],
        ],
        n,
        &z,
    );
    if liv == 0 {
        // collare di malta e manicotto
        b.tornio(
            Vec3::ZERO,
            &[[r * 2.6, 0.0], [r * 2.4, 0.012], [r * 1.05, 0.03]],
            n,
            &di(Strato::Cemento),
        );
        b.tornio(
            Vec3::ZERO,
            &[[r * 1.18, 0.02], [r * 1.18, 0.12], [r, 0.13]],
            n,
            &z,
        );
    }
}

/// Lanterna a `luci.len()` luci appesa con il centro davanti in `c`; guarda -z. Le luci vanno dall'alto in basso.
pub fn lanterna(b: &mut Banco, c: Vec3, luci: &[u8], raggio: f32, liv: u8, bordo: bool) {
    let nero = opaco(0x17181a).con(modo::GOMMA);
    let passo = raggio * 2.0 + 0.085;
    let alta = passo * luci.len() as f32;
    let m = raggio + 0.045;
    b.posa(c, 0.0, |b| {
        let lente = |b: &mut Banco, y: f32, quale: u8| {
            let n = lati(liv, 20);
            let pen = Pennello {
                strato: Strato::TUTTI[quale as usize],
                tinta: [1.0; 3],
                parametro: modo::LENTE,
            };
            let zl = -0.075;
            let centro = b.v(v(0.0, y, zl - 0.014), Vec3::NEG_Z, Vec2::ZERO, &pen, 1.0);
            for k in 0..n {
                let (s, co) = (k as f32 / n as f32 * TAU).sin_cos();
                b.v(
                    v(co * raggio, y + s * raggio, zl),
                    v(co * 0.35, s * 0.35, -1.0).normalize(),
                    Vec2::new(-co, s),
                    &pen,
                    1.0,
                );
            }
            for k in 0..n as u32 {
                b.tri(centro, centro + 1 + (k + 1) % n as u32, centro + 1 + k);
            }
        };
        for (i, q) in luci.iter().enumerate() {
            let y = alta / 2.0 - passo * (i as f32 + 0.5);
            // camera della luce: un cassetto per colore, con la fessura tra uno e l'altro
            b.cassa(
                v(-m, y - passo / 2.0 + 0.004, -0.07),
                v(m, y + passo / 2.0 - 0.004, 0.09),
                if liv == 0 { 0.02 } else { 0.0 },
                &nero,
            );
            lente(b, y, *q);
            if liv >= 2 {
                continue;
            }
            // visiera: tubo aperto sotto, più lungo in alto, visto dalle due parti
            let n = if liv == 0 { 14 } else { 6 };
            let rv = raggio + 0.012;
            let fine = |a: f32| -0.07 - 0.21 * (0.22 + 0.78 * a.sin().max(0.0));
            for k in 0..n {
                let (a0, a1) = (
                    -0.45 + (PI + 0.9) * k as f32 / n as f32,
                    -0.45 + (PI + 0.9) * (k + 1) as f32 / n as f32,
                );
                let p = |a: f32, r: f32, z: f32| v(a.cos() * r, y + a.sin() * r, z);
                let base = b.f.posizioni.len() as u32;
                for (r, verso) in [(rv + 0.006, 1.0), (rv, -1.0)] {
                    for a in [a0, a1] {
                        for z in [-0.07, fine(a)] {
                            b.v(
                                p(a, r, z),
                                v(a.cos(), a.sin(), 0.0) * verso,
                                Vec2::new(a * r, z),
                                &nero,
                                if verso > 0.0 { 1.0 } else { 0.55 },
                            );
                        }
                    }
                }
                b.f.indici
                    .extend([0, 3, 2, 0, 1, 3, 4, 7, 5, 4, 6, 7].map(|i| base + i));
                // bordo della visiera
                b.quadro(
                    [
                        p(a0, rv, fine(a0)),
                        p(a0, rv + 0.006, fine(a0)),
                        p(a1, rv + 0.006, fine(a1)),
                        p(a1, rv, fine(a1)),
                    ],
                    &nero,
                );
            }
        }
        if bordo {
            // schermo di contrasto nero con il filo bianco riflettente
            let (l, h) = (m + 0.13, alta / 2.0 + 0.13);
            let s = tondo(
                Vec2::new(-l, -h),
                Vec2::new(l, h),
                0.09,
                if liv == 0 { 5 } else { 1 },
            );
            let d = tondo(
                Vec2::new(-l + 0.035, -h + 0.035),
                Vec2::new(l - 0.035, h - 0.035),
                0.06,
                if liv == 0 { 5 } else { 1 },
            );
            b.lastra(&s, -0.012, -0.006, &opaco(0xe9e9e6));
            b.lastra(&d, -0.02, -0.002, &nero);
        }
    });
}

/// Attacco della lanterna al palo.
fn staffa(b: &mut Banco, y: f32, alta: f32, z: f32) {
    let g = vernice(0x4a4d50);
    for s in [-1.0, 1.0] {
        let q = y + s * alta * 0.32;
        b.cassa(v(-0.03, q - 0.022, z), v(0.03, q + 0.022, 0.0), 0.004, &g);
        b.tornio(
            v(0.0, q - 0.03, 0.0),
            &[[0.062, 0.0], [0.062, 0.06]],
            14,
            &g,
        );
    }
}

pub const LUCI_AUTO: [u8; 3] = [0, 1, 2];
pub const LUCI_PEDONI: [u8; 2] = [3, 4];
/// Centri delle lanterne (locali) da cui partono chiarore e luce vera: (posizione, quota tra una luce e l'altra).
pub const LANTERNA: Vec3 = Vec3::new(0.0, 2.95, -0.2);
pub const LANTERNA_ALTA: Vec3 = Vec3::new(3.4, 5.35, -0.16);
pub const PASSO_LUCI: f32 = 0.285;

pub fn semaforo(b: &mut Banco, liv: u8, pedoni: bool) {
    palo(b, 3.55, 0.052, liv);
    lanterna(b, LANTERNA, &LUCI_AUTO, 0.1, liv, true);
    if liv < 2 {
        staffa(b, LANTERNA.y, 0.85, -0.14);
        pulsante(b, liv);
    }
    if pedoni {
        // la lanterna dei pedoni guarda di lato, verso chi attraversa
        b.posa(Vec3::ZERO, -PI / 2.0, |b| {
            lanterna(b, v(0.0, 2.32, -0.17), &LUCI_PEDONI, 0.1, liv, false)
        });
    }
}

fn pulsante(b: &mut Banco, liv: u8) {
    if liv > 0 {
        return;
    }
    let giallo = vernice(0xf0b800);
    b.cassa(v(-0.05, 0.98, -0.12), v(0.05, 1.2, -0.045), 0.012, &giallo);
    b.tornio(
        v(0.0, 1.03, -0.118),
        &[[0.02, 0.0], [0.02, 0.005]],
        10,
        &opaco(0x202224),
    );
    b.con(
        glam::Affine3A::from_rotation_translation(
            glam::Quat::from_rotation_x(-PI / 2.0),
            v(0.0, 1.06, -0.12),
        ),
        |b| {
            b.tornio(
                Vec3::ZERO,
                &[[0.03, 0.0], [0.03, 0.006], [0.024, 0.012], [0.0, 0.014]],
                14,
                &vernice(0x1d1f22),
            );
        },
    );
    b.manifesto(
        0.0,
        [1.11, 1.18],
        0.05,
        -0.1215,
        Faccia::OmoCammina,
        modo::STAMPA,
    );
}

/// Semaforo con lo sbraccio sopra la corsia (strade larghe).
pub fn semaforo_braccio(b: &mut Banco, liv: u8, pedoni: bool) {
    let z = zinco();
    let n = lati(liv, 18);
    if liv >= 2 {
        b.cassa(v(-0.08, 0.0, -0.08), v(0.08, 5.9, 0.08), 0.0, &z);
        b.cassa(v(0.0, 5.85, -0.05), v(3.6, 5.95, 0.05), 0.0, &z);
    } else {
        b.tornio(
            Vec3::ZERO,
            &[
                [0.2, 0.0],
                [0.2, 0.025],
                [0.115, 0.03],
                [0.11, 0.6],
                [0.095, 1.2],
                [0.08, 5.3],
            ],
            n,
            &z,
        );
        let mut p = vec![v(0.0, 5.28, 0.0)];
        for k in 1..=8 {
            let a = k as f32 / 8.0 * PI / 2.0;
            p.push(v(0.6 * (1.0 - a.cos()), 5.28 + 0.6 * a.sin(), 0.0));
        }
        p.push(v(3.75, 5.98, 0.0));
        b.serpe(&p, &|t| 0.08 - 0.03 * t, n, &z);
        if liv == 0 {
            for k in 0..4 {
                let a = PI / 4.0 + k as f32 * PI / 2.0;
                b.tornio(
                    v(a.cos() * 0.155, 0.02, a.sin() * 0.155),
                    &[[0.018, 0.0], [0.018, 0.03], [0.0, 0.034]],
                    6,
                    &z,
                );
            }
            b.cassa(v(-0.06, 0.55, 0.07), v(0.06, 0.95, 0.116), 0.006, &z);
        }
    }
    lanterna(b, LANTERNA_ALTA, &LUCI_AUTO, 0.15, liv, true);
    lanterna(b, LANTERNA + v(0.0, 0.0, -0.05), &LUCI_AUTO, 0.1, liv, true);
    if liv < 2 {
        b.cassa(
            v(LANTERNA_ALTA.x - 0.03, LANTERNA_ALTA.y - 0.5, -0.07),
            v(LANTERNA_ALTA.x + 0.03, 6.0, -0.03),
            0.004,
            &vernice(0x4a4d50),
        );
        staffa(b, LANTERNA.y, 0.85, -0.18);
        pulsante(b, liv);
    }
    if pedoni {
        b.posa(Vec3::ZERO, -PI / 2.0, |b| {
            lanterna(b, v(0.0, 2.32, -0.2), &LUCI_PEDONI, 0.1, liv, false)
        });
    }
}

/// Pannello di un segnale: la figura davanti, lamiera grezza dietro, bordo piegato, due morsetti.
fn pannello(b: &mut Banco, contorno: &[Vec2], faccia: Faccia, rett: [f32; 4], z: f32, liv: u8) {
    if liv < 2 {
        b.lastra(contorno, z, z + 0.012, &zinco());
        b.sagoma(contorno, z - 0.0015, faccia, rett, modo::SEGNALE);
    } else {
        b.sagoma(contorno, z, faccia, rett, modo::SEGNALE);
        let dietro: Vec<Vec2> = contorno.iter().rev().copied().collect();
        // il retro: la stessa sagoma vista da +z
        let base = b.f.posizioni.len() as u32;
        for p in &dietro {
            b.v(p.extend(z + 0.004), Vec3::Z, Vec2::ZERO, &zinco(), 1.0);
        }
        for t in crate::forma::triangola(&dietro) {
            let q = t.map(|k| dietro[k]);
            let i = t.map(|k| base + k as u32);
            if (q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0 {
                b.tri(i[0], i[1], i[2])
            } else {
                b.tri(i[0], i[2], i[1])
            }
        }
    }
    if liv == 0 {
        let (y0, y1) = (rett[1], rett[3]);
        let triangolo = contorno.len() == 15;
        for t in if triangolo {
            [0.42, 0.66]
        } else {
            [0.28, 0.72]
        } {
            let y = y0 + (y1 - y0) * t;
            let w = (rett[2] - rett[0]) * if triangolo { 0.1 } else { 0.27 };
            b.cassa(
                v(-w, y - 0.016, z + 0.012),
                v(w, y + 0.016, z + 0.022),
                0.002,
                &zinco(),
            );
            b.tornio(
                v(0.0, y - 0.016, 0.0),
                &[[0.036, 0.0], [0.036, 0.032]],
                12,
                &zinco(),
            );
        }
    }
}

/// La sagoma di un segnale, in metri attorno al centro, e il rettangolo coperto dalla figura.
pub enum Sagoma {
    Tondo(f32),
    Quadrato(f32),
    Rombo(f32),
    Ottagono(f32),
    Triangolo(f32),
    TriangoloGiu(f32),
    Rettangolo(f32, f32),
}

impl Sagoma {
    fn alto(&self) -> f32 {
        match self {
            Sagoma::Tondo(d) | Sagoma::Quadrato(d) | Sagoma::Rombo(d) | Sagoma::Ottagono(d) => *d,
            Sagoma::Triangolo(l) | Sagoma::TriangoloGiu(l) => l * 0.9,
            Sagoma::Rettangolo(_, a) => *a,
        }
    }
    fn contorno(&self, c: Vec2, liv: u8) -> (Vec<Vec2>, [f32; 4]) {
        let n = [40, 16, 8][liv.min(2) as usize];
        let smusso = |p: Vec<Vec2>, r: f32| -> Vec<Vec2> {
            if liv > 1 {
                return p;
            }
            let k = p.len();
            let mut o = Vec::new();
            for i in 0..k {
                let (a, q, z) = (p[(i + k - 1) % k], p[i], p[(i + 1) % k]);
                let (d, e) = ((a - q).normalize(), (z - q).normalize());
                let s = if liv == 0 { 4 } else { 1 };
                for j in 0..=s {
                    let t = j as f32 / s as f32;
                    // curva quadratica che taglia l'angolo
                    o.push((q + d * r).lerp(q, t).lerp(q.lerp(q + e * r, t), t));
                }
            }
            o
        };
        let quadro = |w: f32, h: f32| [c.x - w, c.y - h, c.x + w, c.y + h];
        match *self {
            Sagoma::Tondo(d) => (regolare(n, d / 2.0, 0.0, c), quadro(d / 2.0, d / 2.0)),
            Sagoma::Quadrato(d) => (
                tondo(
                    c - d / 2.0,
                    c + d / 2.0,
                    d * 0.05,
                    if liv == 0 { 4 } else { 1 },
                ),
                quadro(d / 2.0, d / 2.0),
            ),
            Sagoma::Rettangolo(w, h) => (
                tondo(
                    c - Vec2::new(w, h) / 2.0,
                    c + Vec2::new(w, h) / 2.0,
                    h * 0.08,
                    if liv == 0 { 4 } else { 1 },
                ),
                quadro(w / 2.0, h / 2.0),
            ),
            Sagoma::Rombo(d) => (
                smusso(regolare(4, d / 2.0, 0.0, c), 0.05),
                quadro(d / 2.0, d / 2.0),
            ),
            Sagoma::Ottagono(d) => (
                regolare(8, d / 2.0 / (PI / 8.0).cos(), PI / 8.0, c),
                quadro(d / 2.0, d / 2.0),
            ),
            Sagoma::Triangolo(l) => {
                let h = l * 0.866;
                let p = [
                    Vec2::new(-l / 2.0, -h / 2.0),
                    Vec2::new(l / 2.0, -h / 2.0),
                    Vec2::new(0.0, h / 2.0),
                ]
                .map(|q| c + q);
                (smusso(p.to_vec(), 0.055), quadro(l / 2.0, l / 2.0))
            }
            Sagoma::TriangoloGiu(l) => {
                let h = l * 0.866;
                let p = [
                    Vec2::new(l / 2.0, h / 2.0),
                    Vec2::new(-l / 2.0, h / 2.0),
                    Vec2::new(0.0, -h / 2.0),
                ]
                .map(|q| c + q);
                (smusso(p.to_vec(), 0.055), quadro(l / 2.0, l / 2.0))
            }
        }
    }
}

/// Segnale su palo: i pannelli vanno dall'alto in basso, il primo con la cima a `cima` metri.
pub fn segnale(b: &mut Banco, cima: f32, pannelli: &[(Sagoma, Faccia)], liv: u8) {
    palo(b, cima + 0.03, 0.03, liv);
    let mut y = cima;
    for (s, f) in pannelli {
        let h = s.alto();
        let (c, r) = s.contorno(Vec2::new(0.0, y - h / 2.0), liv);
        pannello(b, &c, *f, r, -0.058, liv);
        y -= h + 0.03;
    }
}

/// Frecce di direzione: due pali e i pannelli uno sotto l'altro.
pub fn direzioni(b: &mut Banco, facce: &[Faccia], liv: u8) {
    for x in [-0.55, 0.55] {
        b.posa(v(x, 0.0, 0.0), 0.0, |b| {
            palo(b, 2.35 + facce.len() as f32 * 0.4, 0.038, liv)
        });
    }
    for (i, f) in facce.iter().enumerate() {
        let y = 2.35 + (facce.len() - i) as f32 * 0.4 - 0.2;
        let (c, r) = Sagoma::Rettangolo(1.5, 0.375).contorno(Vec2::new(0.0, y), liv);
        pannello(b, &c, *f, r, -0.066, liv);
    }
}

/// Cartello con il nome del paese e il limite generale sotto.
pub fn paese(b: &mut Banco, liv: u8) {
    for x in [-0.5, 0.5] {
        b.posa(v(x, 0.0, 0.0), 0.0, |b| palo(b, 2.55, 0.03, liv));
    }
    let (c, r) = Sagoma::Rettangolo(1.3, 0.65).contorno(Vec2::new(0.0, 2.2), liv);
    pannello(b, &c, Faccia::Paese, r, -0.058, liv);
    let (c, r) = Sagoma::Tondo(0.6).contorno(Vec2::new(-0.18, 1.52), liv);
    pannello(b, &c, Faccia::Limite50, r, -0.06, liv);
    let (c, r) = Sagoma::Rettangolo(0.4, 0.3).contorno(Vec2::new(0.36, 1.52), liv);
    pannello(b, &c, Faccia::Generale, r, -0.06, liv);
}

/// Specchio parabolico per gli incroci ciechi: calotta lucida, bordo a tratti bianchi e rossi, palo.
pub fn specchio(b: &mut Banco, liv: u8) {
    palo(b, 3.0, 0.038, liv);
    let n = if liv == 0 { 32 } else { 12 };
    let c = v(0.0, 2.6, -0.16);
    b.con(
        glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(-0.12), c),
        |b| {
            let r = 0.36;
            let pen = cromo();
            let anelli = if liv == 0 { 7 } else { 3 };
            let base = b.f.posizioni.len() as u32;
            for j in 0..=anelli {
                let t = j as f32 / anelli as f32;
                for k in 0..=n {
                    let (s, co) = (k as f32 / n as f32 * TAU).sin_cos();
                    let q = r * t;
                    b.v(
                        v(co * q, s * q, 0.07 * t * t - 0.07),
                        v(co * q * 1.08, s * q * 1.08, -1.0).normalize(),
                        Vec2::new(co, s) * q,
                        &pen,
                        1.0,
                    );
                }
            }
            let g = n as u32 + 1;
            for j in 0..anelli as u32 {
                for k in 0..n as u32 {
                    let (a, e) = (base + j * g + k, base + j * g + k + 1);
                    if j > 0 {
                        b.tri(a, e, e + g);
                    }
                    b.tri(a, e + g, a + g);
                }
            }
            // cornice
            let pezzi = [16, 8, 4][liv.min(2) as usize];
            for k in 0..pezzi {
                let col = if k % 2 == 0 { 0xd9d9d6 } else { 0xb8151c };
                let p: Vec<Vec3> = (0..=3)
                    .map(|i| {
                        let (s, co) = ((k as f32 + i as f32 / 3.0) / pezzi as f32 * TAU).sin_cos();
                        v(co * (r + 0.02), s * (r + 0.02), 0.0)
                    })
                    .collect();
                b.curva(&p, 0.032, [8, 4, 3][liv.min(2) as usize], &vernice(col));
            }
            b.con(glam::Affine3A::from_rotation_x(PI / 2.0), |b| {
                b.tornio(
                    Vec3::ZERO,
                    &[[0.37, 0.005], [0.3, 0.05], [0.08, 0.08], [0.0, 0.08]],
                    n,
                    &vernice(0x9a9c9e),
                );
            });
            b.cassa(v(-0.03, -0.03, 0.06), v(0.03, 0.03, 0.2), 0.004, &zinco());
        },
    );
}

/// Paletto d'acciaio con la fascia riflettente.
pub fn paletto(b: &mut Banco, liv: u8) {
    let a = vernice(0x33373b);
    let n = lati(liv, 18);
    b.tornio(
        Vec3::ZERO,
        &[
            [0.042, 0.0],
            [0.042, 0.93],
            [0.036, 0.955],
            [0.018, 0.968],
            [0.0, 0.97],
        ],
        n.max(6),
        &a,
    );
    if liv == 0 {
        b.tornio(
            Vec3::ZERO,
            &[[0.075, 0.0], [0.075, 0.008], [0.044, 0.012]],
            n,
            &a,
        );
    }
    for y in [0.74, 0.84] {
        b.tornio(
            v(0.0, y, 0.0),
            &[[0.0435, 0.0], [0.0435, 0.045]],
            n.max(6),
            &opaco(0xf0f0ec),
        );
    }
}

/// Dissuasore di granito a testa tonda.
pub fn dissuasore(b: &mut Banco, liv: u8) {
    let g = di(Strato::Granito).colore(0xa8a59e);
    if liv == 0 {
        b.tornio(
            Vec3::ZERO,
            &[
                [0.19, 0.0],
                [0.19, 0.05],
                [0.165, 0.08],
                [0.15, 0.5],
                [0.137, 0.505],
                [0.137, 0.525],
                [0.15, 0.53],
                [0.147, 0.62],
                [0.13, 0.69],
                [0.09, 0.745],
                [0.04, 0.77],
                [0.0, 0.775],
            ],
            24,
            &g,
        );
    } else {
        b.tornio(
            Vec3::ZERO,
            &[[0.18, 0.0], [0.15, 0.6], [0.09, 0.74], [0.0, 0.775]],
            if liv == 1 { 10 } else { 5 },
            &g,
        );
    }
}

/// Transenna zincata da 2 m.
pub fn transenna(b: &mut Banco, liv: u8) {
    let z = zinco();
    let n = if liv == 0 { 10 } else { 4 };
    let r = 0.019;
    let (l, y0, y1) = (1.0, 0.16, 1.08);
    let c = 0.12;
    let mut p = Vec::new();
    for (cx, cy, a0) in [
        (l - c, y1 - c, 0.0f32),
        (-l + c, y1 - c, 1.0),
        (-l + c, y0 + c, 2.0),
        (l - c, y0 + c, 3.0),
    ] {
        for k in 0..=(if liv == 0 { 5 } else { 1 }) {
            let a = (a0 + k as f32 / if liv == 0 { 5.0 } else { 1.0 }) * PI / 2.0;
            p.push(v(cx + a.cos() * c, cy + a.sin() * c, 0.0));
        }
    }
    p.push(p[0]);
    b.curva(&p, r, n, &z);
    if liv < 2 {
        let q = if liv == 0 { 16 } else { 8 };
        for k in 1..q {
            let x = -l + 2.0 * l * k as f32 / q as f32;
            b.asta(
                v(x, y0, 0.0),
                v(x, y1, 0.0),
                0.007,
                if liv == 0 { 6 } else { 3 },
                &z,
            );
        }
    }
    for x in [-0.62, 0.62] {
        b.curva(
            &[
                v(x, 0.015, -0.3),
                v(x, 0.05, -0.2),
                v(x, 0.17, 0.0),
                v(x, 0.05, 0.2),
                v(x, 0.015, 0.3),
            ],
            0.016,
            n,
            &z,
        );
    }
}

/// Palo di legno della linea elettrica o telefonica, con la traversa e gli isolatori. I fili partono da [`ISOLATORI`].
pub const ISOLATORI: [Vec3; 3] = [
    Vec3::new(-0.55, 7.72, 0.0),
    Vec3::new(0.0, 8.12, 0.0),
    Vec3::new(0.55, 7.72, 0.0),
];
pub fn palo_legno(b: &mut Banco, liv: u8) {
    let l = di(Strato::Legno).colore(0x6d5a48);
    let n = lati(liv, 14).max(5);
    b.tornio(
        Vec3::ZERO,
        &[[0.15, 0.0], [0.13, 2.0], [0.105, 7.9], [0.0, 7.96]],
        n,
        &l,
    );
    b.cassa(v(-0.7, 7.42, 0.08), v(0.7, 7.54, 0.18), 0.008, &l);
    if liv < 2 {
        let c = vernice(0x5a2f1e);
        for q in ISOLATORI {
            let y = if q.x == 0.0 { 7.93 } else { 7.52 };
            let z = if q.x == 0.0 { 0.0 } else { 0.13 };
            b.tornio(
                v(q.x, y, z),
                &[
                    [0.012, 0.0],
                    [0.012, 0.05],
                    [0.045, 0.06],
                    [0.048, 0.11],
                    [0.03, 0.125],
                    [0.04, 0.15],
                    [0.025, 0.2],
                    [0.0, 0.205],
                ],
                10,
                &c,
            );
        }
        if liv == 0 {
            // targhetta di pericolo e pioli
            b.con(glam::Affine3A::from_translation(v(0.0, 2.1, -0.128)), |b| {
                b.manifesto(
                    0.0,
                    [0.0, 0.16],
                    0.16,
                    -0.004,
                    Faccia::AltaTensione,
                    modo::STAMPA,
                );
            });
            for (k, y) in (0..9).map(|k| (k, 3.0 + k as f32 * 0.45)) {
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                b.asta(
                    v(s * 0.1, y, 0.0),
                    v(s * 0.26, y + 0.01, 0.0),
                    0.009,
                    6,
                    &zinco(),
                );
            }
        }
    }
}

/// Lampione basso dei giardini e della passeggiata: la lampada sta a [`LAMPADA_PARCO`].
pub const LAMPADA_PARCO: f32 = 3.75;
pub fn lampione_parco(b: &mut Banco, liv: u8) {
    let f = vernice(0x25302c);
    let n = lati(liv, 16).max(6);
    b.tornio(
        Vec3::ZERO,
        &[
            [0.13, 0.0],
            [0.13, 0.04],
            [0.085, 0.09],
            [0.075, 0.75],
            [0.09, 0.78],
            [0.05, 0.84],
            [0.042, 3.35],
            [0.06, 3.38],
            [0.06, 3.44],
            [0.1, 3.5],
        ],
        n,
        &f,
    );
    let luce = Pennello::nuovo(Strato::Bianco)
        .tinto([1.0, 0.78, 0.5])
        .con(crate::lampioni::acceso(55.0));
    b.tornio(
        v(0.0, 3.5, 0.0),
        &[[0.1, 0.0], [0.15, 0.1], [0.17, 0.32], [0.0, 0.33]],
        n,
        &luce,
    );
    b.tornio(
        v(0.0, 3.82, 0.0),
        &[
            [0.0, 0.0],
            [0.27, 0.0],
            [0.28, 0.015],
            [0.2, 0.08],
            [0.05, 0.13],
            [0.03, 0.17],
            [0.0, 0.18],
        ],
        n,
        &f,
    );
    if liv == 0 {
        for k in 0..4 {
            let (s, c) = (k as f32 * PI / 2.0 + 0.4).sin_cos();
            b.curva(
                &[
                    v(c * 0.1, 3.5, s * 0.1),
                    v(c * 0.165, 3.6, s * 0.165),
                    v(c * 0.185, 3.83, s * 0.185),
                ],
                0.007,
                5,
                &f,
            );
        }
    }
}
