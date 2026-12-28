//! Opere uniche fuori dalla stazione: gallerie con volta, lampade, nicchie e portali; pile dei ponti; paravalanghe;
//! muri sotto le vie pedonali; ferrovie, funicolari e funivie; fili dei pali di legno.

use super::mezzi::porta_tinta;
use super::officina::*;
use super::stazione::{Opera, rotaie, traverse};
use super::tavola::{BORDO_LETTERE, Faccia, MAIUSCOLA, RIGA_LETTERE, lettera};
use super::{Modello, Oggetto, verso};
use crate::forma::Pennello;
use crate::rete::{Rete, sul_segmento};
use crate::strade::{Campione, campiona_a};
use crate::strato::Strato;
use glam::{Affine3A, DVec2, DVec3, Quat, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Funivia, Strada, TipoStrada};
use std::f32::consts::PI;

/// Altezza interna di una galleria normale (come nella 0.18.0).
pub const ALTA: f64 = 5.0;
/// Una lampada ogni tanti metri di strada, al centro della volta (gli stessi numeri di `strada.wesl`).
pub const PASSO_LAMPADE: f64 = 12.0;
/// Candele di una lampada e luce diffusa di fondo (lux).
pub const CANDELE: f32 = 1700.0;
pub const FONDO: f32 = 80.0;

struct Qui<'a> {
    rete: &'a Rete,
    terreno: &'a dyn Fn(f64, f64) -> f64,
    edificio: &'a dyn Fn(f64, f64, f64) -> bool,
    ox: f64,
    oz: f64,
    id: IdTassello,
}

impl Qui<'_> {
    /// Altre gallerie che passano accanto al punto alla stessa quota: (scarto di lato, mezza larghezza interna).
    /// `lato` = direzione in cui si misura lo scarto.
    fn altre_gallerie(&self, p: DVec2, y: f64, lato: DVec2, io: u32) -> Vec<(f64, f64)> {
        let mut v: Vec<(u32, f64, f64, f64)> = Vec::new();
        self.rete.vicini(p.x, p.y, |s, i| {
            let st = &self.rete.regione.strade[s as usize];
            if s == io || !st.galleria {
                return;
            }
            let (a, b) = self.rete.segmento(s, i);
            let (t, d) = sul_segmento(p, a, b);
            // oltre i capi il tubo non c'è
            let ultimo = st.punti.len() as u32 - 2;
            if (i == 0 && t <= 0.0)
                || (i == ultimo && t >= 1.0)
                || (a.y + (b.y - a.y) * t - y).abs() > 3.0
            {
                return;
            }
            let q = a.lerp(b, t);
            let m = f64::from(st.larghezza_in(i as usize)) / 2.0 + 1.0;
            let e = (s, (DVec2::new(q.x, q.z) - p).dot(lato), m, d);
            match v.iter_mut().find(|k| k.0 == s) {
                Some(k) if k.3 <= d => {}
                Some(k) => *k = e,
                None => v.push(e),
            }
        });
        v.into_iter()
            .map(|k| (if k.1 < 0.0 { -k.3 } else { k.3 }, k.2))
            .collect()
    }
    /// Il punto sta nel vuoto di un'altra galleria (dove due canne si uniscono i muri di mezzo non ci sono).
    /// `h` = altezza sopra la strada: la volta più alta resta.
    fn nel_vuoto(&self, p: DVec2, y: f64, h: f64, io: u32) -> bool {
        self.altre_gallerie(p, y, DVec2::X, io)
            .iter()
            .any(|(d, m)| {
                let k = d.abs() / m;
                d.abs() < m - 0.08 && h < ALTA - 2.4 + 2.4 * (1.0 - k * k).max(0.0).sqrt() - 0.35
            })
    }
    fn p(&self, q: DVec2, y: f64) -> Vec3 {
        Vec3::new((q.x - self.ox) as f32, y as f32, (q.y - self.oz) as f32)
    }
    fn mio(&self, p: DVec3) -> bool {
        IdTassello::che_contiene(p.x, p.z) == self.id
    }
}

/// Luce (lux) su un punto della galleria: `s` lungo la strada, `lat` di lato, `h` sopra l'asfalto, `n` = normale
/// (lungo, lato, su).
fn lux(s: f64, lat: f32, h: f32, alta: f32, n: Vec3) -> f32 {
    let k0 = (s / PASSO_LAMPADE).round() as i64;
    let y = alta - 0.3;
    let mut e = FONDO * (0.75 + 0.25 * n.z);
    for k in k0 - 2..=k0 + 2 {
        let d = Vec3::new((k as f64 * PASSO_LAMPADE - s) as f32, -lat, y - h);
        let l2 = d.length_squared().max(0.25);
        let l = l2.sqrt();
        let v = d / l;
        // la plafoniera spinge in basso e di lato, poco verso l'alto
        let esce = (0.25 + 0.75 * v.z).clamp(0.12, 1.0);
        e += CANDELE * esce * v.dot(n).max(0.0) / l2;
    }
    e
}

/// Primo e ultimo metro coperti davvero dalla montagna (al massimo 40 m dentro i capi).
fn coperta(q: &Qui, s: &Strada, cum: &[f64]) -> (f64, f64) {
    let tot = cum[cum.len() - 1];
    if s.volta > 0.0 {
        return (0.0, tot);
    }
    let si = |d: f64| {
        let c = campiona_a(s, cum, d);
        (q.terreno)(c.p.x, c.p.z) >= c.p.y + ALTA - 1.0
    };
    let (mut a, mut b) = (0.0, tot);
    while a < 40.0 && a < tot / 2.0 && !si(a) {
        a += 2.0;
    }
    while tot - b < 40.0 && b > tot / 2.0 && !si(b) {
        b -= 2.0;
    }
    if si(a) && si(b) { (a, b) } else { (0.0, tot) }
}

/// Contorno della galleria: (lato, altezza) da sinistra a destra passando per la volta.
fn sezione(mezza: f32, alta: f32) -> Vec<(f32, f32)> {
    let spalla = alta - 2.4;
    let mut v = vec![(-mezza, 0.12), (-mezza, 1.2), (-mezza, spalla)];
    let n = 12;
    for k in 1..n {
        let t = PI * k as f32 / n as f32;
        v.push((-mezza * t.cos(), spalla + 2.4 * t.sin()));
    }
    v.extend([(mezza, spalla), (mezza, 1.2), (mezza, 0.12)]);
    v
}

fn galleria(q: &Qui, si: u32, out: &mut Vec<Opera>, vicine: &dyn Fn([f64; 3]) -> bool) {
    let s = &q.rete.regione.strade[si as usize];
    let cum = &q.rete.progressive[si as usize];
    let tot = cum[cum.len() - 1];
    if tot < 1.0 {
        return;
    }
    let alta = if s.volta > 0.0 {
        f64::from(s.volta)
    } else {
        ALTA
    };
    let (inizio, fine) = coperta(q, s, cum);
    let a = alta as f32;
    let intonaco = di(Strato::Cemento).colore(0xcfccc0);
    let volta = di(Strato::Cemento).colore(0x8f8c84);
    let zoccolo = di(Strato::Cemento).colore(0x6d6b66);
    let v = |c: &Campione, lat: f32, h: f32| q.p(c.a(f64::from(lat)), c.p.y + f64::from(h));
    // tubo, a pezzi lunghi al massimo 120 m: ognuno si scarta da solo quando non è inquadrato
    let mut da = inizio;
    while da < fine - 0.5 {
        let a_s = (da + 120.0).min(fine);
        let (mut b, g) = (Banco::grande(), Banco::grande());
        let n = (((a_s - da) / 3.0).ceil() as i32).max(1);
        let d = |k: i32| da + (a_s - da) * f64::from(k) / f64::from(n);
        for k in 0..n {
            let (c0, c1) = (campiona_a(s, cum, d(k)), campiona_a(s, cum, d(k + 1)));
            if !q.mio((c0.p + c1.p) * 0.5) {
                continue;
            }
            let (m0, m1) = (c0.mezza as f32, c1.mezza as f32);
            let (z0, z1) = (sezione(m0 + 1.0, a), sezione(m1 + 1.0, a));
            let mut quadro =
                |p: [(&Campione, f32, f32); 4], n: Vec3, pen: &Pennello, uv: [[f32; 2]; 4]| {
                    // normale nel mondo da (lungo, lato, su) della sezione
                    let l = p[0].0.lato;
                    let mezzo = p
                        .iter()
                        .map(|(c, lat, _)| c.a(f64::from(*lat)))
                        .sum::<DVec2>()
                        / 4.0;
                    let h = p.iter().map(|k| k.2).sum::<f32>() / 4.0;
                    if h > 0.0 && q.nel_vuoto(mezzo, c0.p.y, f64::from(h), si) {
                        return;
                    }
                    let nm = Vec3::new(
                        (l.y as f32) * n.x + (l.x as f32) * n.y,
                        n.z,
                        (-l.x as f32) * n.x + (l.y as f32) * n.y,
                    );
                    let i: Vec<u32> = (0..4)
                        .map(|j| {
                            let (c, lat, h) = p[j];
                            let pen = pen.con(-lux(c.s, lat, h, a, n));
                            b.v(v(c, lat, h), nm, Vec2::from(uv[j]), &pen, 1.0)
                        })
                        .collect();
                    let e = [0, 1, 2].map(|j| Vec3::from(b.f.posizioni[i[j] as usize]));
                    if (e[1] - e[0]).cross(e[2] - e[0]).dot(nm) > 0.0 {
                        b.f.indici.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
                    } else {
                        b.f.indici.extend([i[0], i[2], i[1], i[0], i[3], i[2]]);
                    }
                };
            let (s0, s1) = (c0.s as f32, c1.s as f32);
            let mut giro = 0.0;
            for j in 0..z0.len() - 1 {
                let (p, r) = (z0[j], z0[j + 1]);
                let l = (r.0 - p.0).hypot(r.1 - p.1);
                // il dentro sta a destra di chi sale lungo la sezione
                let nor = Vec3::new(0.0, (r.1 - p.1) / l, -(r.0 - p.0) / l);
                let basso = p.1.max(r.1) <= 1.21;
                let parete = p.1.max(r.1) <= a - 2.39;
                let pen = if basso {
                    &zoccolo
                } else if parete {
                    &intonaco
                } else {
                    &volta
                };
                quadro(
                    [
                        (&c0, p.0, p.1),
                        (&c1, z1[j].0, z1[j].1),
                        (&c1, z1[j + 1].0, z1[j + 1].1),
                        (&c0, r.0, r.1),
                    ],
                    nor,
                    pen,
                    [[s0, giro], [s1, giro], [s1, giro + l], [s0, giro + l]],
                );
                giro += l;
            }
            // fondo sotto l'asfalto: dove due canne si uniscono chiude lo spazio tra le carreggiate
            quadro(
                [
                    (&c0, -m0 - 1.0, -0.05),
                    (&c1, -m1 - 1.0, -0.05),
                    (&c1, m1 + 1.0, -0.05),
                    (&c0, m0 + 1.0, -0.05),
                ],
                Vec3::Z,
                &di(Strato::AsfaltoVecchio),
                [[s0, 0.0], [s1, 0.0], [s1, 4.0], [s0, 4.0]],
            );
            for l in [-1.0f32, 1.0] {
                // banchina rialzata con il cordolo
                quadro(
                    [
                        (&c0, l * m0, 0.12),
                        (&c1, l * m1, 0.12),
                        (&c1, l * (m1 + 1.0), 0.12),
                        (&c0, l * (m0 + 1.0), 0.12),
                    ],
                    Vec3::Z,
                    &intonaco,
                    [[s0, 0.0], [s1, 0.0], [s1, 1.0], [s0, 1.0]],
                );
                quadro(
                    [
                        (&c0, l * m0, -0.06),
                        (&c1, l * m1, -0.06),
                        (&c1, l * m1, 0.12),
                        (&c0, l * m0, 0.12),
                    ],
                    Vec3::new(0.0, -l, 0.0),
                    &di(Strato::Granito),
                    [[s0, 0.0], [s1, 0.0], [s1, 0.18], [s0, 0.18]],
                );
                // riga scura tra zoccolo e parete, tubi dei cavi in alto
                for (h, g) in [(a - 2.55, 0.05), (a - 2.68, 0.035)] {
                    let t = m0 + 1.0 - g;
                    let u = m1 + 1.0 - g;
                    quadro(
                        [
                            (&c0, l * t, h - g),
                            (&c1, l * u, h - g),
                            (&c1, l * u, h + g),
                            (&c0, l * t, h + g),
                        ],
                        Vec3::new(0.0, -l, 0.0),
                        &di(Strato::Metallo).colore(0x7d8286),
                        [[s0, 0.0], [s1, 0.0], [s1, 0.1], [s0, 0.1]],
                    );
                }
            }
        }
        // lampade
        let k0 = (da / PASSO_LAMPADE).ceil() as i64;
        let k1 = (a_s / PASSO_LAMPADE).ceil() as i64;
        for k in k0..k1 {
            let c = campiona_a(s, cum, k as f64 * PASSO_LAMPADE);
            if !q.mio(c.p) {
                continue;
            }
            let giro = verso(c.lato.y, -c.lato.x);
            b.posa(v(&c, 0.0, 0.0), giro, |b| {
                let y = a - 0.12;
                b.cassa(
                    Vec3::new(-0.17, y - 0.12, -0.8),
                    Vec3::new(0.17, y, 0.8),
                    0.0,
                    &zoccolo.con(-90.0),
                );
                b.cassa(
                    Vec3::new(-0.14, y - 0.145, -0.76),
                    Vec3::new(0.14, y - 0.12, 0.76),
                    0.0,
                    &opaco(0xfff2dc).con(-30000.0),
                );
            });
            if s.volta > 0.0 {
                continue;
            }
            // delineatori sul cordolo, nicchie SOS e ventilatori ogni tanto
            for l in [-1.0f32, 1.0] {
                let m = c.mezza as f32;
                if q.nel_vuoto(c.a(f64::from(l * (m + 0.12))), c.p.y, 0.2, si) {
                    continue;
                }
                b.posa(v(&c, l * (m + 0.12), 0.12), giro, |b| {
                    b.cassa(
                        Vec3::new(-0.04, 0.0, -0.05),
                        Vec3::new(0.04, 0.09, 0.05),
                        0.0,
                        &opaco(if l > 0.0 { 0xf0f0e8 } else { 0xf0a030 }).con(-700.0),
                    );
                });
            }
            if k % 12 == 5 {
                let m = c.mezza as f32 + 1.0;
                b.posa(v(&c, m, 0.0), giro - PI / 2.0, |b| {
                    // nicchia: porta verde illuminata, cartelli sporgenti
                    let e = Vec3::new;
                    b.cassa(
                        e(-1.3, 0.12, -0.04),
                        e(1.3, 2.45, 0.0),
                        0.0,
                        &di(Strato::Cemento).colore(0xb9b6aa).con(-160.0),
                    );
                    b.cassa(
                        e(-0.95, 0.14, -0.07),
                        e(0.05, 2.2, -0.03),
                        0.0,
                        &opaco(0x1f8a50).con(-260.0),
                    );
                    b.cassa(
                        e(-0.12, 1.05, -0.11),
                        e(-0.05, 1.25, -0.06),
                        0.0,
                        &opaco(0xc0c4c8).con(-200.0),
                    );
                    b.cassa(
                        e(0.3, 0.7, -0.2),
                        e(1.05, 1.75, -0.03),
                        0.0,
                        &opaco(0xe8590c).con(-200.0),
                    );
                    b.manifesto(
                        0.675,
                        [0.95, 1.5],
                        0.55,
                        -0.202,
                        Faccia::Sos,
                        modo::LUMINOSO,
                    );
                });
                for z in [-1.0f32, 1.0] {
                    // cartello SOS di traverso, leggibile da chi arriva
                    b.posa(
                        v(&c, m - 0.35, 2.75),
                        giro + if z > 0.0 { 0.0 } else { PI },
                        |b| {
                            b.manifesto(0.0, [0.0, 0.5], 0.5, -0.03, Faccia::Sos, modo::LUMINOSO);
                        },
                    );
                }
            }
            if k % 13 == 9 && s.larghezza > 6.0 {
                for l in [-1.25f32, 1.25] {
                    let y = a - 0.88;
                    b.posa(v(&c, l, y), giro, |b| {
                        b.con(Affine3A::from_rotation_x(PI / 2.0), |b| {
                            b.tornio(
                                Vec3::ZERO,
                                &[
                                    [0.24, -1.2],
                                    [0.36, -1.25],
                                    [0.38, -1.15],
                                    [0.34, -0.7],
                                    [0.34, 0.7],
                                    [0.38, 1.15],
                                    [0.36, 1.25],
                                    [0.24, 1.2],
                                ],
                                18,
                                &di(Strato::Metallo).colore(0x9a9ea1).con(-150.0),
                            );
                            for z in [-1.0f32, 1.0] {
                                b.disco(
                                    Vec3::Y * z,
                                    Vec3::Y * z,
                                    0.3,
                                    14,
                                    &opaco(0x15171a).con(-60.0),
                                );
                            }
                        });
                        b.cassa(
                            Vec3::new(-0.04, 0.3, -0.5),
                            Vec3::new(0.04, 0.75, 0.5),
                            0.0,
                            &zoccolo.con(-60.0),
                        );
                    });
                }
            }
        }
        out.extend(Opera::nuova(b, g, 0.0, 620.0, true));
        da = a_s;
    }
    // portali, solo dove la galleria finisce davvero
    for (d, segno) in [(inizio, -1.0f64), (fine, 1.0)] {
        let capo = if segno < 0.0 {
            s.punti[0]
        } else {
            s.punti[s.punti.len() - 1]
        };
        let c = campiona_a(s, cum, d);
        if vicine(capo) || !q.mio(c.p) {
            continue;
        }
        portale(q, si, &c, segno, a, s.volta > 0.0, out);
    }
}

/// Facciata di cemento con l'apertura ad arco, cornice in rilievo, muri d'ala dove dietro c'è la montagna.
fn portale(
    q: &Qui,
    si: u32,
    c: &Campione,
    segno: f64,
    alta: f32,
    basso: bool,
    out: &mut Vec<Opera>,
) {
    let (mut b, g) = (Banco::grande(), Banco::grande());
    let d = DVec2::new(c.lato.y, -c.lato.x) * segno;
    let (qui, fuori) = (DVec2::new(c.p.x, c.p.z), 0.35);
    let m = c.mezza as f32 + 1.0;
    // accanto a un'altra canna la facciata è una sola: ognuna ne fa metà, e in mezzo non c'è muro d'ala
    let vicine = q.altre_gallerie(qui - d * 3.0, c.p.y, c.lato, si);
    let sbalzo = |l: f32| {
        let v = vicine
            .iter()
            .filter(|(s, _)| (*s > 0.0) == (l > 0.0))
            .map(|(s, mo)| ((s.abs() - f64::from(m) - mo) / 2.0) as f32)
            .fold(f32::MAX, f32::min);
        if v < 3.6 {
            (m + v.max(0.0), true)
        } else {
            (m + 3.2, false)
        }
    };
    let (largo_s, largo_d) = (sbalzo(-1.0).0, sbalzo(1.0).0);
    let mut sopra = f64::MIN;
    for t in [1.5, 4.0, 7.0] {
        let p = qui - d * t;
        sopra = sopra.max((q.terreno)(p.x, p.y));
    }
    let alto = (f64::from(alta) + 0.6)
        .max((sopra + 0.9 - c.p.y).min(f64::from(alta) + if basso { 1.2 } else { 3.2 }))
        as f32;
    let cemento = di(Strato::Cemento).colore(0xa19e95);
    let chiaro = di(Strato::Cemento).colore(0xbab7ae);
    let sasso = di(Strato::MuroSasso);
    let nor = Vec3::new(d.x as f32, 0.0, d.y as f32);
    // x locale = lato della strada, fuori = verso chi arriva
    let p = |lat: f32, h: f32, f: f32| {
        q.p(
            qui + c.lato * f64::from(lat) + d * (fuori + f64::from(f)),
            c.p.y + f64::from(h),
        )
    };
    // soletta ai piedi della facciata: il terreno è bucato fino a qui e accanto alla strada resterebbe il vuoto
    b.verso(
        [
            p(-largo_s, -0.1, -2.0),
            p(largo_d, -0.1, -2.0),
            p(largo_d, -0.3, 8.0),
            p(-largo_s, -0.3, 8.0),
        ],
        Vec3::Y,
        &cemento,
    );
    let z = sezione(m, alta);
    let mut arco: Vec<(f32, f32)> = z.clone();
    arco[0].1 = -0.3;
    let n = arco.len();
    arco[n - 1].1 = -0.3;
    for w in arco.windows(2) {
        let (a, e) = (w[0], w[1]);
        if (a.0 - e.0).abs() > 1e-3 {
            b.verso(
                [
                    p(a.0, a.1, 0.0),
                    p(e.0, e.1, 0.0),
                    p(e.0, alto, 0.0),
                    p(a.0, alto, 0.0),
                ],
                nor,
                &cemento,
            );
        }
        // spessore dell'imbocco e cornice in rilievo larga 45 cm
        let centro = p(0.0, 1.5, 0.0);
        let mz = p((a.0 + e.0) / 2.0, (a.1 + e.1) / 2.0, 0.0);
        b.verso(
            [
                p(a.0, a.1, 0.12),
                p(e.0, e.1, 0.12),
                p(e.0, e.1, -0.8),
                p(a.0, a.1, -0.8),
            ],
            centro - mz,
            &chiaro,
        );
        let largo = |v: (f32, f32)| {
            let k = Vec2::new(v.0, (v.1 - (alta - 2.4)).max(0.0)).normalize_or(Vec2::X) * 0.45;
            (v.0 + k.x, v.1 + k.y)
        };
        let (a2, e2) = (largo(a), largo(e));
        b.verso(
            [
                p(a.0, a.1, 0.12),
                p(e.0, e.1, 0.12),
                p(e2.0, e2.1, 0.12),
                p(a2.0, a2.1, 0.12),
            ],
            nor,
            &chiaro,
        );
        b.verso(
            [
                p(a2.0, a2.1, 0.12),
                p(e2.0, e2.1, 0.12),
                p(e2.0, e2.1, 0.0),
                p(a2.0, a2.1, 0.0),
            ],
            mz - centro,
            &chiaro,
        );
    }
    for l in [-1.0f32, 1.0] {
        let (largo, unita) = sbalzo(l);
        b.verso(
            [
                p(l * m, -0.4, 0.0),
                p(l * largo, -0.4, 0.0),
                p(l * largo, alto, 0.0),
                p(l * m, alto, 0.0),
            ],
            nor,
            &cemento,
        );
        b.verso(
            [
                p(l * largo, -0.4, 0.0),
                p(l * largo, alto, 0.0),
                p(l * largo, alto, -1.2),
                p(l * largo, -0.4, -1.2),
            ],
            Vec3::new(c.lato.x as f32 * l, 0.0, c.lato.y as f32 * l),
            &cemento,
        );
        if unita {
            continue;
        }
        // muro d'ala: segue il terreno e tiene la montagna
        let bordo = |t: f64| qui + c.lato * f64::from(l * largo) + d * (fuori + t);
        let quota = |t: f64| {
            let e = bordo(t);
            let e2 = e + c.lato * f64::from(l * 1.5);
            (q.terreno)(e.x, e.y).max((q.terreno)(e2.x, e2.y)) - c.p.y
        };
        let mut t = 0.0;
        while t < 14.0 {
            let (h0, h1) = (quota(t) + 0.45, quota(t + 2.0) + 0.45);
            let (h0, h1) = (
                h0.min(f64::from(alto)) as f32,
                h1.min(f64::from(alto)) as f32,
            );
            if h1 < 0.9 {
                break;
            }
            let w = l * largo;
            let dentro = Vec3::new(-c.lato.x as f32 * l, 0.0, -c.lato.y as f32 * l);
            let (t0, t1) = (t as f32, t as f32 + 2.0);
            b.verso(
                [p(w, -0.4, t0), p(w, -0.4, t1), p(w, h1, t1), p(w, h0, t0)],
                dentro,
                &sasso,
            );
            b.verso(
                [
                    p(w, h0, t0),
                    p(w, h1, t1),
                    p(w + l * 0.35, h1, t1),
                    p(w + l * 0.35, h0, t0),
                ],
                Vec3::Y,
                &chiaro,
            );
            t += 2.0;
        }
    }
    // cappello con la gronda
    b.verso(
        [
            p(-largo_s, alto, 0.15),
            p(largo_d, alto, 0.15),
            p(largo_d, alto + 0.25, 0.15),
            p(-largo_s, alto + 0.25, 0.15),
        ],
        nor,
        &chiaro,
    );
    b.verso(
        [
            p(-largo_s, alto + 0.25, 0.15),
            p(largo_d, alto + 0.25, 0.15),
            p(largo_d, alto + 0.25, -1.2),
            p(-largo_s, alto + 0.25, -1.2),
        ],
        Vec3::Y,
        &chiaro,
    );
    b.verso(
        [
            p(-largo_s, alto, 0.15),
            p(largo_d, alto, 0.15),
            p(largo_d, alto, 0.0),
            p(-largo_s, alto, 0.0),
        ],
        Vec3::NEG_Y,
        &chiaro,
    );
    out.extend(Opera::nuova(b, g, 0.0, 1300.0, true));
}

/// Pile sotto i ponti: una ogni 28 m dove l'aria sotto è più di 3 m.
fn pile(q: &Qui, si: u32, out: &mut Vec<Opera>) {
    let s = &q.rete.regione.strade[si as usize];
    let cum = &q.rete.progressive[si as usize];
    let tot = cum[cum.len() - 1];
    let (mut b, g) = (Banco::grande(), Banco::grande());
    let n = (tot / 28.0).floor() as i32;
    for k in 1..=n {
        let c = campiona_a(s, cum, tot * f64::from(k) / f64::from(n + 1));
        let sotto = (q.terreno)(c.p.x, c.p.z);
        if c.p.y - sotto < 3.0 || !q.mio(c.p) {
            continue;
        }
        // mai in mezzo a un'altra strada che passa sotto
        if q.rete.coperto(c.p.x, c.p.z, sotto, si, 1.2, false) {
            continue;
        }
        let h = (c.p.y - 0.7 - sotto) as f32;
        let cem = di(Strato::Cemento).colore(0xa8a59b);
        b.posa(
            q.p(DVec2::new(c.p.x, c.p.z), sotto),
            verso(c.lato.y, -c.lato.x),
            |b| {
                let m = c.mezza as f32;
                let w = (m * 0.55).max(0.7);
                b.cassa(
                    Vec3::new(-w - 0.5, -1.0, -0.9),
                    Vec3::new(w + 0.5, 0.25, 0.9),
                    0.06,
                    &cem,
                );
                let sez: Vec<Vec<Vec3>> = [
                    (0.0, w, 0.55),
                    (h - 1.1, w * 0.92, 0.5),
                    (h - 0.45, m * 0.95, 0.6),
                    (h, m * 0.95, 0.6),
                ]
                .iter()
                .map(|(y, x, z)| {
                    tondo(Vec2::new(-x, -z), Vec2::new(*x, *z), z * 0.7, 4)
                        .iter()
                        .map(|p| Vec3::new(p.x, *y, p.y))
                        .collect::<Vec<_>>()
                })
                .map(|mut v: Vec<Vec3>| {
                    v.push(v[0]);
                    v
                })
                .collect();
                b.pelle(&sez, &cem, 0.7);
            },
        );
    }
    out.extend(Opera::nuova(b, g, 0.0, 1500.0, true));
}

/// Paravalanghe: soletta su un muro a monte e pilastri a valle.
fn paravalanghe(q: &Qui, si: u32, out: &mut Vec<Opera>) {
    let s = &q.rete.regione.strade[si as usize];
    let cum = &q.rete.progressive[si as usize];
    let tot = cum[cum.len() - 1];
    let n = ((tot / 5.0).ceil() as i32).max(1);
    let campioni: Vec<Campione> = (0..=n)
        .map(|k| campiona_a(s, cum, tot * f64::from(k) / f64::from(n)))
        .collect();
    let monte: f64 = campioni
        .iter()
        .map(|c| {
            let (a, b) = (c.a(c.mezza + 7.0), c.a(-c.mezza - 7.0));
            (q.terreno)(a.x, a.y) - (q.terreno)(b.x, b.y)
        })
        .sum::<f64>()
        .signum();
    let cem = di(Strato::Cemento).colore(0xb3b0a7);
    let (mut b, g) = (Banco::grande(), Banco::grande());
    let (a, sp) = (4.8, 0.55);
    for (k, w) in campioni.windows(2).enumerate() {
        if !q.mio((w[0].p + w[1].p) * 0.5) {
            continue;
        }
        let p = |c: &Campione, lat: f64, h: f64| q.p(c.a(lat), c.p.y + h);
        let (dentro, fuori) = (monte * (w[0].mezza + 0.7), -monte * (w[0].mezza + 1.1));
        let valle = Vec3::new(-w[0].lato.x as f32, 0.0, -w[0].lato.y as f32) * monte as f32;
        let mut f = |l0: f64, h0: f64, l1: f64, h1: f64, n: Vec3| {
            b.verso(
                [
                    p(&w[0], l0, h0),
                    p(&w[1], l0, h0),
                    p(&w[1], l1, h1),
                    p(&w[0], l1, h1),
                ],
                n,
                &cem,
            )
        };
        f(dentro, -0.3, dentro, a, valle);
        f(dentro, a, fuori, a, Vec3::NEG_Y);
        f(dentro, a + sp, fuori, a + sp, Vec3::Y);
        f(fuori, a - 0.35, fuori, a + sp, valle);
        b.posa(
            p(&w[0], -monte * (w[0].mezza + 0.75), 0.0),
            verso(w[0].lato.y, -w[0].lato.x),
            |b| {
                b.cassa(
                    Vec3::new(-0.24, -0.4, -0.24),
                    Vec3::new(0.24, a as f32, 0.24),
                    0.03,
                    &cem,
                );
            },
        );
        for (i, c) in [(0, &w[0]), (n - 1, &w[1])] {
            if k as i32 == i {
                let v = Vec3::new(c.lato.y as f32, 0.0, -c.lato.x as f32)
                    * if i == 0 { -1.0 } else { 1.0 };
                b.verso(
                    [
                        p(c, dentro, a),
                        p(c, fuori, a),
                        p(c, fuori, a + sp),
                        p(c, dentro, a + sp),
                    ],
                    v,
                    &cem,
                );
            }
        }
    }
    out.extend(Opera::nuova(b, g, 0.0, 1300.0, true));
}

/// Muro di sasso dove il bordo di una via pedonale resta sospeso sopra il terreno.
fn muri(q: &Qui, out: &mut Vec<Opera>) {
    let (mut b, g) = (Banco::grande(), Banco::grande());
    let sasso = di(Strato::MuroSasso);
    for via in &q.rete.regione.pedonali {
        if via.tipo == TipoStrada::Pontile || via.punti.len() < 2 {
            continue;
        }
        let n = via.punti.len();
        for i in 1..n {
            let (a, c) = (DVec3::from(via.punti[i - 1]), DVec3::from(via.punti[i]));
            let coperto = |i: usize| via.coperti.get(i).is_some_and(|c| *c != 0);
            if !q.mio((a + c) * 0.5) || (coperto(i) && coperto(i - 1)) {
                continue;
            }
            let d = DVec2::new(c.x - a.x, c.z - a.z).normalize_or(DVec2::X);
            for l in [-1.0, 1.0] {
                let lato = DVec2::new(-d.y, d.x) * l;
                let m = f64::from(via.larghezza_in(i)) / 2.0 - 0.02;
                let (p0, p1) = (
                    DVec2::new(a.x, a.z) + lato * m,
                    DVec2::new(c.x, c.z) + lato * m,
                );
                let giu = |p: DVec2| {
                    let e = p + lato * 0.8;
                    (q.terreno)(p.x, p.y).min((q.terreno)(e.x, e.y))
                };
                let (t0, t1) = (giu(p0), giu(p1));
                let vuoto = (a.y - t0).max(c.y - t1);
                let mz = (p0 + p1) * 0.5;
                if !(0.45..8.0).contains(&vuoto)
                    || q.rete
                        .piu_vicina(mz.x, mz.y, 12.0)
                        .is_some_and(|(s, _, _, d)| {
                            d < f64::from(q.rete.regione.strade[s as usize].larghezza) / 2.0
                        })
                {
                    continue;
                }
                b.verso(
                    [
                        q.p(p0, t0.min(a.y - 0.3) - 0.4),
                        q.p(p1, t1.min(c.y - 0.3) - 0.4),
                        q.p(p1, c.y - 0.01),
                        q.p(p0, a.y - 0.01),
                    ],
                    Vec3::new(lato.x as f32, 0.0, lato.y as f32),
                    &sasso,
                );
            }
        }
    }
    out.extend(Opera::nuova(b, g, 0.0, 700.0, true));
}

/// Muro delle dighe, dal coronamento fino alla roccia, con parapetto e camminamento. Lo costruisce tutto il tassello che
/// ne contiene il centro.
fn dighe(q: &Qui, out: &mut Vec<Opera>) {
    for diga in &q.rete.regione.dighe {
        let c: Vec<DVec2> = diga.contorno.iter().map(|p| DVec2::from(*p)).collect();
        if centro_diga(diga) != Some(q.id) {
            continue;
        }
        let cima = diga.cima;
        let area: f64 = (0..c.len())
            .map(|k| c[k].perp_dot(c[(k + 1) % c.len()]))
            .sum();
        let verso = if area < 0.0 { -1.0 } else { 1.0 };
        let (mut b, g) = (Banco::grande(), Banco::grande());
        // un punto almeno ogni 4 m: per ognuno la quota della roccia ai piedi del muro
        let mut giro: Vec<(DVec2, DVec2, f64, f64)> = Vec::new();
        let mut fatta = 0.0;
        for k in 0..c.len() {
            let (a, d) = (c[k], c[(k + 1) % c.len()]);
            let lungo = a.distance(d);
            if lungo < 0.05 {
                continue;
            }
            let t = (d - a) / lungo;
            let fuori = DVec2::new(t.y, -t.x) * verso;
            let passi = (lungo / 4.0).ceil().max(1.0) as usize;
            for i in 0..=passi {
                let s = lungo * i as f64 / passi as f64;
                let p = a + t * s;
                let roccia = [0.0, 4.0, 9.0, 16.0, 24.0]
                    .iter()
                    .map(|m| {
                        let e = p + fuori * *m;
                        (q.terreno)(e.x, e.y)
                    })
                    .fold(f64::MAX, f64::min);
                giro.push((p, fuori, fatta + s, (roccia - 6.0).min(cima - 2.0)));
            }
            fatta += lungo;
        }
        let cemento = di(Strato::Cemento);
        for w in giro.windows(2) {
            let (a, d) = (&w[0], &w[1]);
            if d.2 - a.2 < 1e-6 {
                continue; // lo stesso spigolo visto dai due lati
            }
            let n = Vec3::new(a.1.x as f32, 0.0, a.1.y as f32);
            let mut faccia =
                |p0: DVec2, p1: DVec2, giu: [f64; 2], su: [f64; 2], n: Vec3, pen: &Pennello| {
                    let i = [
                        (p0, giu[0], a.2),
                        (p1, giu[1], d.2),
                        (p1, su[1], d.2),
                        (p0, su[0], a.2),
                    ]
                    .map(|(p, y, u)| b.v(q.p(p, y), n, Vec2::new(u as f32, -y as f32), pen, 1.0));
                    let k = q.p(p1, 0.0) - q.p(p0, 0.0);
                    // antiorario visto da fuori
                    if k.cross(Vec3::Y).dot(n) > 0.0 {
                        b.tri(i[0], i[1], i[2]);
                        b.tri(i[0], i[2], i[3]);
                    } else {
                        b.tri(i[0], i[2], i[1]);
                        b.tri(i[0], i[3], i[2]);
                    }
                };
            // riprese di getto ogni 12 m, un poco diverse; sotto è più scuro per l'umidità; giunti verticali ogni 16 m
            let blocco = (a.2 / 16.0).floor();
            let scuro = |fascia: usize| {
                let caso = ((blocco * 7.13 + fascia as f64 * 3.71).sin() * 43758.5).rem_euclid(1.0);
                (0.98 - 0.13 * caso as f32) * (1.0 - 0.018 * fascia as f32).max(0.72)
            };
            let fasce = ((cima - a.3.min(d.3)) / 12.0).ceil() as usize;
            for f in 0..fasce {
                let su = cima - 12.0 * f as f64;
                let (g0, g1) = ((su - 12.0).max(a.3), (su - 12.0).max(d.3));
                faccia(
                    a.0,
                    d.0,
                    [g0.min(su), g1.min(su)],
                    [su.max(a.3), su.max(d.3)],
                    n,
                    &cemento.tinto([scuro(f); 3]),
                );
            }
            let (p0, p1) = (a.0 - a.1 * 0.25, d.0 - d.1 * 0.25);
            let parapetto = [cima, cima];
            let alto = [cima + 1.1, cima + 1.1];
            faccia(a.0, d.0, parapetto, alto, n, &cemento);
            faccia(p0, p1, parapetto, alto, -n, &cemento);
            // sopra il parapetto
            let i = [(a.0, a.2), (d.0, d.2), (p1, d.2), (p0, a.2)].map(|(p, u)| {
                let v = if p == a.0 || p == d.0 { 0.0 } else { 0.25 };
                b.v(
                    q.p(p, cima + 1.1),
                    Vec3::Y,
                    Vec2::new(u as f32, v),
                    &cemento,
                    1.0,
                )
            });
            let k = q.p(d.0, 0.0) - q.p(a.0, 0.0);
            if k.cross(-n).y > 0.0 {
                b.tri(i[0], i[1], i[2]);
                b.tri(i[0], i[2], i[3]);
            } else {
                b.tri(i[0], i[2], i[1]);
                b.tri(i[0], i[3], i[2]);
            }
        }
        // camminamento
        let piano: Vec<Vec2> = c
            .iter()
            .map(|p| Vec2::new((p.x - q.ox) as f32, (p.y - q.oz) as f32))
            .collect();
        let base: Vec<u32> = piano
            .iter()
            .map(|p| b.v(Vec3::new(p.x, cima as f32, p.y), Vec3::Y, *p, &cemento, 1.0))
            .collect();
        for t in crate::forma::triangola(&piano) {
            let [x, y, z] = t.map(|k| piano[k]);
            let [i, j, k] = t.map(|k| base[k]);
            if (y - x).perp_dot(z - x) < 0.0 {
                b.tri(i, j, k);
            } else {
                b.tri(i, k, j);
            }
        }
        out.extend(Opera::nuova(b, g, 0.0, 12_000.0, true));
    }
}

/// Il tassello che costruisce una diga.
pub fn centro_diga(d: &sg_dati::formato::Diga) -> Option<IdTassello> {
    if d.contorno.len() < 3 {
        return None;
    }
    let s: DVec2 = d.contorno.iter().map(|p| DVec2::from(*p)).sum();
    let m = s / d.contorno.len() as f64;
    Some(IdTassello::che_contiene(m.x, m.y))
}

/// I nomi sui cartelli d'ingresso dei paesi, lettera per lettera, su una riga o due.
pub fn nomi(rete: &Rete, id: IdTassello, oggetti: &[Oggetto]) -> Option<Opera> {
    let (ox, oz) = id.angolo();
    let mut b = Banco::grande();
    for o in oggetti.iter().filter(|o| o.modello == Modello::Paese) {
        let Some(l) = rete.regione.localita.get(o.tinta as usize) else {
            continue;
        };
        let dove = Vec3::new((o.p.x - ox) as f32, o.p.y as f32, (o.p.z - oz) as f32);
        b.posa(dove, o.angolo, |b| nome(b, &l.nome));
    }
    Opera::nuova(b, Banco::grande(), 0.0, 280.0, false)
}

/// Quanto è lunga una scritta, in altezze di maiuscola.
fn lunga(t: &str) -> f32 {
    t.chars().map(avanza).sum()
}
fn avanza(c: char) -> f32 {
    match lettera(c) {
        Some(r) => (r[2] - 2 * BORDO_LETTERE) as f32 / MAIUSCOLA,
        None => 0.36,
    }
}

/// Scrive un nome sul pannello di `strada::paese` (centro a 2,2 m, 1,3 x 0,65).
fn nome(b: &mut Banco, t: &str) {
    const LARGO: f32 = 1.14;
    let mut righe = vec![t.to_string()];
    if lunga(t) * 0.19 > LARGO * 1.15 {
        // si spezza allo spazio (o dopo il trattino) che lascia le due righe più simili
        let taglio = t
            .char_indices()
            .filter(|(_, c)| matches!(c, ' ' | '-'))
            .map(|(i, c)| (i, i + usize::from(c == '-')))
            .min_by(|a, c| {
                let k = |q: &(usize, usize)| lunga(&t[..q.1]).max(lunga(&t[q.0 + 1..]));
                k(a).total_cmp(&k(c))
            });
        if let Some((i, fine)) = taglio {
            righe = vec![t[..fine].to_string(), t[i + 1..].to_string()];
        }
    }
    let larga = righe.iter().map(|r| lunga(r)).fold(0.1, f32::max);
    let alta = (LARGO / larga).min(if righe.len() > 1 { 0.155 } else { 0.19 });
    let n = righe.len() as f32;
    for (k, r) in righe.iter().enumerate() {
        let y = 2.2 + ((n - 1.0) / 2.0 - k as f32) * alta * 1.62;
        // chi legge guarda verso +z: la sinistra è +x
        let mut x = lunga(r) * alta / 2.0;
        for c in r.chars() {
            let w = avanza(c) * alta;
            if let Some(q) = lettera(c) {
                let q = q.map(|v| v as f32);
                let m = BORDO_LETTERE as f32;
                let mezza = RIGA_LETTERE as f32 / MAIUSCOLA * alta / 2.0;
                let z = -0.0615;
                b.punti(
                    [
                        Vec3::new(x, y - mezza, z),
                        Vec3::new(x - w, y - mezza, z),
                        Vec3::new(x - w, y + mezza, z),
                        Vec3::new(x, y + mezza, z),
                    ],
                    [q[0] + m, q[1] + 0.5, q[0] + q[2] - m, q[1] + q[3] - 0.5],
                    modo::SEGNALE,
                );
            }
            x -= w;
        }
    }
}

/// Punti raddrizzati: nei dati sono arrotondati a 10 cm e le rotaie verrebbero a zig-zag.
fn raddrizza(punti: &[[f64; 3]]) -> Vec<DVec3> {
    let veri: Vec<DVec3> = punti.iter().map(|p| DVec3::from(*p)).collect();
    let mut p = veri.clone();
    for _ in 0..30 {
        let prima = p.clone();
        for i in 1..p.len().saturating_sub(1) {
            let m = (prima[i - 1] + prima[i] * 2.0 + prima[i + 1]) / 4.0;
            p[i] = veri[i] + (m - veri[i]).clamp(DVec3::splat(-0.12), DVec3::splat(0.12));
        }
    }
    p
}

fn ferrovie(q: &Qui, out: &mut Vec<Opera>) {
    for f in &q.rete.regione.ferrovie {
        if f.galleria || f.nella_stazione || f.punti.len() < 2 {
            continue;
        }
        let vicino = |p: &[f64; 3]| {
            (p[0] - q.ox - 250.0).abs() < 330.0 && (p[2] - q.oz - 250.0).abs() < 330.0
        };
        if !f.punti.iter().any(vicino) {
            continue;
        }
        let p = raddrizza(&f.punti);
        let mut cum = vec![0.0];
        for w in p.windows(2) {
            cum.push(cum[cum.len() - 1] + (w[1].x - w[0].x).hypot(w[1].z - w[0].z));
        }
        let tot = cum[cum.len() - 1];
        let punto = |s: f64| {
            let i = cum.partition_point(|c| *c <= s).clamp(1, p.len() - 1);
            let t = ((s - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6)).clamp(0.0, 1.0);
            let dir = |i: usize| {
                let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
                DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(DVec3::X)
            };
            (
                p[i - 1].lerp(p[i], t),
                dir(i - 1).lerp(dir(i), t).normalize_or(DVec3::X),
            )
        };
        let normale = f.tipo == "rail";
        let funicolare = f.tipo == "funicular";
        // scartamento ridotto: le stesse rotaie, più vicine
        let stretto = if normale { 1.0 } else { 0.68 };
        let n = (tot / 60.0).ceil().max(1.0) as i32;
        for k in 0..n {
            let (da, a) = (
                tot * f64::from(k) / f64::from(n),
                tot * f64::from(k + 1) / f64::from(n),
            );
            if !q.mio(punto((da + a) / 2.0).0) {
                continue;
            }
            for fine in [true, false] {
                let (mut b, g) = (Banco::grande(), Banco::grande());
                let loc = |s: f64| {
                    let (c, d) = punto(s);
                    (q.p(DVec2::new(c.x, c.z), c.y + 0.02), d.as_vec3())
                };
                // massicciata: piano, scarpate; sui ponti una trave di ferro
                let m = (((a - da) / if fine { 4.0 } else { 10.0 }).ceil() as i32).max(1);
                let pietre = if funicolare {
                    di(Strato::Cemento)
                } else {
                    di(Strato::Massicciata)
                };
                let largo = 1.65 * stretto + if normale { 0.05 } else { 0.0 };
                for i in 0..m {
                    let ((p0, u0), (p1, u1)) = (
                        loc(da + (a - da) * f64::from(i) / f64::from(m)),
                        loc(da + (a - da) * f64::from(i + 1) / f64::from(m)),
                    );
                    let v = |p: Vec3, u: Vec3, l: f32, h: f32| {
                        p + Vec3::new(-u.z, 0.0, u.x) * l + Vec3::Y * h
                    };
                    b.verso(
                        [
                            v(p0, u0, -largo, 0.0),
                            v(p1, u1, -largo, 0.0),
                            v(p1, u1, largo, 0.0),
                            v(p0, u0, largo, 0.0),
                        ],
                        Vec3::Y,
                        &pietre,
                    );
                    for s in [-1.0f32, 1.0] {
                        let fuori = Vec3::new(-u0.z, 0.6, u0.x) * Vec3::new(s, 1.0, s);
                        if f.ponte {
                            let t = vernice(0x4d5a55);
                            b.verso(
                                [
                                    v(p0, u0, s * largo, -0.9),
                                    v(p1, u1, s * largo, -0.9),
                                    v(p1, u1, s * largo, 0.0),
                                    v(p0, u0, s * largo, 0.0),
                                ],
                                Vec3::new(-u0.z * s, 0.0, u0.x * s),
                                &t,
                            );
                            if fine {
                                b.asta(
                                    v(p0, u0, s * (largo + 0.1), 1.05),
                                    v(p1, u1, s * (largo + 0.1), 1.05),
                                    0.025,
                                    6,
                                    &t,
                                );
                                b.asta(
                                    v(p0, u0, s * (largo + 0.1), 0.0),
                                    v(p0, u0, s * (largo + 0.1), 1.05),
                                    0.022,
                                    6,
                                    &t,
                                );
                            }
                        } else {
                            b.verso(
                                [
                                    v(p0, u0, s * largo, 0.0),
                                    v(p1, u1, s * largo, 0.0),
                                    v(p1, u1, s * (largo + 0.75), -0.65),
                                    v(p0, u0, s * (largo + 0.75), -0.65),
                                ],
                                fuori,
                                &pietre,
                            );
                        }
                    }
                    if f.ponte {
                        b.verso(
                            [
                                v(p0, u0, -largo, -0.9),
                                v(p1, u1, -largo, -0.9),
                                v(p1, u1, largo, -0.9),
                                v(p0, u0, largo, -0.9),
                            ],
                            Vec3::NEG_Y,
                            &di(Strato::Cemento),
                        );
                    }
                }
                // rotaie e traverse nello spazio del binario normale, strette per lo scartamento ridotto
                if fine {
                    traverse(
                        &mut b,
                        &loc,
                        [da, a],
                        if normale { 0.62 } else { 0.75 },
                        None,
                        0.0,
                        &|_| true,
                    );
                }
                if normale {
                    rotaie(&mut b, &loc, [da, a], fine, 0.0);
                } else {
                    for s in [-0.5f32, 0.5] {
                        rotaia_stretta(&mut b, &loc, [da, a], fine, s);
                    }
                    if funicolare && fine {
                        // la fune tra le rotaie
                        let k = (((a - da) / 6.0).ceil() as i32).max(1);
                        for i in 0..k {
                            let (p0, p1) = (
                                loc(da + (a - da) * f64::from(i) / f64::from(k)).0,
                                loc(da + (a - da) * f64::from(i + 1) / f64::from(k)).0,
                            );
                            b.asta(
                                p0 + Vec3::Y * 0.12,
                                p1 + Vec3::Y * 0.12,
                                0.016,
                                5,
                                &gomma(0x2b2d30),
                            );
                        }
                    }
                }
                if normale && fine {
                    // pali e filo di contatto
                    let c = (da + a) / 2.0;
                    let (p, u) = loc(c);
                    let lato = Vec3::new(-u.z, 0.0, u.x);
                    let z = zinco().colore(0x8b9196);
                    b.sbarra(
                        p + lato * 2.9 - Vec3::Y * 0.6,
                        p + lato * 2.9 + Vec3::Y * 7.6,
                        0.2,
                        0.2,
                        &z,
                    );
                    b.asta(
                        p + lato * 2.9 + Vec3::Y * 7.0,
                        p + Vec3::Y * 7.0 - lato * 0.4,
                        0.035,
                        6,
                        &z,
                    );
                    b.asta(
                        p + lato * 2.9 + Vec3::Y * 6.2,
                        p + Vec3::Y * 5.85 - lato * 0.2,
                        0.025,
                        6,
                        &z,
                    );
                    let rame = opaco(0x3a2a22).con(modo::GOMMA);
                    for (s0, s1) in [(da, c), (c, a)] {
                        for i in 0..4 {
                            let t = |i: i32| s0 + (s1 - s0) * f64::from(i) / 4.0;
                            let alto = |s: f64| {
                                let t = ((s - c).abs() / ((a - da) / 2.0)) as f32;
                                5.75 + 1.15 - 0.72 * (1.0 - (1.0 - t).powi(2))
                            };
                            let (e0, e1) = (loc(t(i)).0, loc(t(i + 1)).0);
                            b.asta(e0 + Vec3::Y * 5.75, e1 + Vec3::Y * 5.75, 0.012, 3, &rame);
                            b.asta(
                                e0 + Vec3::Y * alto(t(i)),
                                e1 + Vec3::Y * alto(t(i + 1)),
                                0.012,
                                3,
                                &rame,
                            );
                            b.asta(
                                e0 + Vec3::Y * 5.75,
                                e0 + Vec3::Y * alto(t(i)),
                                0.006,
                                3,
                                &rame,
                            );
                        }
                    }
                }
                out.extend(Opera::nuova(
                    b,
                    g,
                    if fine { 0.0 } else { 130.0 },
                    if fine { 130.0 } else { 1400.0 },
                    false,
                ));
            }
        }
    }
}

fn rotaia_stretta(
    b: &mut Banco,
    q: &dyn Fn(f64) -> (Vec3, Vec3),
    tratto: [f64; 2],
    fine: bool,
    lato: f32,
) {
    let n = (((tratto[1] - tratto[0]) / if fine { 3.0 } else { 9.0 }).ceil() as i32).max(1);
    let (ruggine, lucida) = (di(Strato::Metallo).colore(0x5a4334), acciaio());
    for k in 0..n {
        let s = |k: i32| tratto[0] + (tratto[1] - tratto[0]) * f64::from(k) / f64::from(n);
        let ((p0, u0), (p1, u1)) = (q(s(k)), q(s(k + 1)));
        let g = |p: Vec3, u: Vec3, o: f32, h: f32| {
            p + Vec3::new(-u.z, 0.0, u.x) * (lato + o) + Vec3::Y * h
        };
        b.verso(
            [
                g(p0, u0, -0.03, 0.15),
                g(p1, u1, -0.03, 0.15),
                g(p1, u1, 0.03, 0.15),
                g(p0, u0, 0.03, 0.15),
            ],
            Vec3::Y,
            &lucida,
        );
        for e in [-1.0f32, 1.0] {
            b.verso(
                [
                    g(p0, u0, e * 0.05, 0.0),
                    g(p1, u1, e * 0.05, 0.0),
                    g(p1, u1, e * 0.03, 0.15),
                    g(p0, u0, e * 0.03, 0.15),
                ],
                Vec3::new(-u0.z * e, 0.2, u0.x * e),
                &ruggine,
            );
        }
    }
}

/// Altezza della fune sul sostegno e distanza tra le due vie, per tipo di impianto (come nella 0.18.0).
fn impianto(tipo: &str) -> (f64, f64) {
    match tipo {
        "cable_car" => (22.0, 3.0),
        "gondola" => (14.0, 2.5),
        "chair_lift" => (9.0, 1.6),
        _ => (12.0, 2.0),
    }
}

/// La fune di una via, con la pancia tra un sostegno e l'altro. `lato` = +1 / -1.
pub fn fune(f: &Funivia, lato: f64) -> Vec<DVec3> {
    let (alto, meta) = impianto(&f.tipo);
    let sopra: Vec<DVec3> = f
        .punti
        .iter()
        .map(|(p, st)| DVec3::new(p[0], p[1] + if *st { 6.0 } else { alto }, p[2]))
        .collect();
    let mut c = Vec::new();
    for w in sopra.windows(2) {
        let pancia = w[0].distance(w[1]) * 0.02;
        for k in 0..16 {
            let t = f64::from(k) / 16.0;
            c.push(w[0].lerp(w[1], t) - DVec3::Y * 4.0 * pancia * t * (1.0 - t));
        }
    }
    c.extend(sopra.last());
    let n = c.len();
    (0..n)
        .map(|i| {
            let (a, b) = (c[i.saturating_sub(1)], c[(i + 1).min(n - 1)]);
            let d = DVec2::new(b.x - a.x, b.z - a.z).normalize_or(DVec2::X);
            c[i] + DVec3::new(-d.y, 0.0, d.x) * meta * lato
        })
        .collect()
}

fn funivie(q: &Qui, out: &mut Vec<Opera>) {
    let z = zinco().colore(0x7b8086);
    for f in &q.rete.regione.funivie {
        if f.punti.len() < 2 {
            continue;
        }
        let (alto, meta) = impianto(&f.tipo);
        let (mut b, g) = (Banco::grande(), Banco::grande());
        for l in [-1.0, 1.0] {
            for w in fune(f, l).windows(2) {
                if q.mio((w[0] + w[1]) * 0.5) {
                    let p = |v: DVec3| q.p(DVec2::new(v.x, v.z), v.y);
                    b.asta(p(w[0]), p(w[1]), 0.035, 3, &gomma(0x2b2d30));
                }
            }
        }
        out.extend(Opera::nuova(b, g, 0.0, 2600.0, false));
        for (i, (p, stazione)) in f.punti.iter().enumerate() {
            let c = DVec3::from(*p);
            if !q.mio(c) {
                continue;
            }
            let v = DVec3::from(f.punti[if i == 0 { 1 } else { i - 1 }].0);
            let giro = verso(v.x - c.x, v.z - c.z);
            // se nei dati la stazione è già una casa, o lì passa una strada, l'edificio non si rifà
            let posto = |a: f64, b: f64| {
                let (s, k) = f64::from(giro).sin_cos();
                DVec2::new(c.x + a * k + b * s, c.z - a * s + b * k)
            };
            let occupato = [
                (0.0, 0.0),
                (6.0, -5.0),
                (-6.0, -5.0),
                (6.0, 8.0),
                (-6.0, 8.0),
                (0.0, 8.0),
                (6.0, 2.0),
                (-6.0, 2.0),
            ]
            .iter()
            .any(|(a, b)| {
                let p = posto(*a, *b);
                (q.edificio)(p.x, p.y, c.y + 1.0)
                    || q.rete.coperto(p.x, p.y, c.y, u32::MAX, 0.3, false)
            });
            let (mut b, g) = (Banco::grande(), Banco::grande());
            b.posa(q.p(DVec2::new(c.x, c.z), c.y), giro, |b| {
                let e = Vec3::new;
                let w = meta as f32;
                if *stazione {
                    // edificio di arrivo: basamento, vetrate, tetto a sbalzo, bocca aperta verso la fune
                    if occupato {
                        return;
                    }
                    let m = w + 3.6;
                    let cem = di(Strato::Cemento).colore(0xb9b5aa);
                    b.cassa(e(-m, -3.0, -5.0), e(m, 0.4, 8.0), 0.1, &cem);
                    b.cassa(
                        e(-m, 0.4, 3.0),
                        e(m, 8.2, 8.0),
                        0.1,
                        &di(Strato::IntonacoLiscio).colore(0xd9d3c4),
                    );
                    for s in [-1.0f32, 1.0] {
                        b.cassa(
                            e(s * m - 0.25, 0.4, -5.0),
                            e(s * m + 0.25, 8.2, 3.0),
                            0.05,
                            &cem,
                        );
                        for k in 0..3 {
                            let z = -4.3 + k as f32 * 2.4;
                            let x = s * (m + 0.26);
                            b.verso(
                                [
                                    e(x, 2.0, z),
                                    e(x, 2.0, z + 2.0),
                                    e(x, 5.6, z + 2.0),
                                    e(x, 5.6, z),
                                ],
                                Vec3::X * s,
                                &porta_tinta(Strato::Tessuto),
                            );
                        }
                    }
                    b.cassa(
                        e(-m - 0.9, 8.2, -7.0),
                        e(m + 0.9, 8.7, 9.0),
                        0.08,
                        &di(Strato::Lamiera).colore(0x6b6f72),
                    );
                    b.con(Affine3A::from_rotation_y(PI), |b| {
                        b.manifesto(0.0, [6.6, 7.5], 4.6, -8.02, Faccia::Cardada, modo::STAMPA)
                    });
                    for x in [-w, w] {
                        b.con(
                            Affine3A::from_rotation_translation(
                                Quat::from_rotation_z(PI / 2.0),
                                e(x + 0.1, 6.0, 1.5),
                            ),
                            |b| {
                                b.tornio(
                                    Vec3::ZERO,
                                    &[
                                        [1.2, 0.0],
                                        [1.35, 0.0],
                                        [1.25, 0.1],
                                        [1.35, 0.2],
                                        [1.2, 0.2],
                                        [1.2, 0.0],
                                    ],
                                    24,
                                    &z,
                                )
                            },
                        );
                        for k in 0..6 {
                            let a = k as f32 / 6.0 * PI;
                            b.asta(
                                e(x, 6.0 + a.cos() * 1.2, 1.5 + a.sin() * 1.2),
                                e(x, 6.0 - a.cos() * 1.2, 1.5 - a.sin() * 1.2),
                                0.04,
                                6,
                                &z,
                            );
                        }
                    }
                } else {
                    // sostegno: traliccio per le funivie grandi, tubo per le seggiovie
                    let h = alto as f32;
                    b.cassa(
                        e(-1.6, -1.5, -1.6),
                        e(1.6, 0.4, 1.6),
                        0.08,
                        &di(Strato::Cemento),
                    );
                    if alto > 15.0 {
                        let r = |y: f32| 1.25 - 0.75 * y / h;
                        let n = 7;
                        for k in 0..n {
                            let (y0, y1) = (h * k as f32 / n as f32, h * (k + 1) as f32 / n as f32);
                            let v = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                            for j in 0..4 {
                                let (a, c) = (v[j], v[(j + 1) % 4]);
                                let p = |v: (f32, f32), y: f32| e(v.0 * r(y), y, v.1 * r(y));
                                b.sbarra(p(a, y0), p(a, y1), 0.14, 0.14, &z);
                                b.sbarra(p(a, y0), p(c, y1), 0.07, 0.07, &z);
                                b.sbarra(p(c, y0), p(a, y1), 0.07, 0.07, &z);
                                b.sbarra(p(a, y1), p(c, y1), 0.08, 0.08, &z);
                            }
                        }
                    } else {
                        b.tornio(Vec3::ZERO, &[[0.42, 0.0], [0.28, h]], 14, &z);
                    }
                    b.cassa(
                        e(-w - 0.7, h - 0.25, -0.25),
                        e(w + 0.7, h + 0.2, 0.25),
                        0.03,
                        &z,
                    );
                    for x in [-w, w] {
                        b.cassa(
                            e(x - 0.12, h - 0.55, -1.4),
                            e(x + 0.12, h - 0.1, 1.4),
                            0.04,
                            &z,
                        );
                        b.asta(e(x, h + 0.2, -0.8), e(x, h + 1.0, -0.8), 0.02, 5, &z);
                        b.asta(e(x, h + 0.2, 0.8), e(x, h + 1.0, 0.8), 0.02, 5, &z);
                        b.asta(e(x, h + 1.0, -0.8), e(x, h + 1.0, 0.8), 0.02, 5, &z);
                    }
                }
            });
            out.extend(Opera::nuova(b, g, 0.0, 2600.0, true));
        }
    }
}

/// Fili tra i pali di legno, con la pancia.
fn fili(q: &Qui, linee: &[[DVec3; 2]], out: &mut Vec<Opera>) {
    let (mut b, g) = (Banco::grande(), Banco::grande());
    for [a, c] in linee {
        let l = a.distance(*c);
        let p = |t: f64| {
            let v = a.lerp(*c, t) - DVec3::Y * l * 0.09 * t * (1.0 - t);
            q.p(DVec2::new(v.x, v.z), v.y)
        };
        for k in 0..8 {
            b.asta(
                p(f64::from(k) / 8.0),
                p(f64::from(k + 1) / 8.0),
                0.011,
                3,
                &gomma(0x202225),
            );
        }
    }
    out.extend(Opera::nuova(b, g, 0.0, 170.0, false));
}

/// Tutte le opere di un tassello.
pub fn opere(
    rete: &Rete,
    id: IdTassello,
    terreno: &dyn Fn(f64, f64) -> f64,
    edificio: &dyn Fn(f64, f64, f64) -> bool,
    linee: &[[DVec3; 2]],
) -> Vec<Opera> {
    let (ox, oz) = id.angolo();
    let q = Qui {
        rete,
        terreno,
        edificio,
        ox,
        oz,
        id,
    };
    let mut out = Vec::new();
    let mut fatte = Vec::new();
    let reg = &rete.regione;
    let vuoto = Vec::new();
    for (s, _) in rete.per_tassello.get(&id).unwrap_or(&vuoto) {
        if fatte.contains(s) {
            continue;
        }
        fatte.push(*s);
        let st = &reg.strade[*s as usize];
        if st.galleria {
            // il capo tocca un'altra galleria: niente portale lì
            let vicine = |p: [f64; 3]| {
                reg.strade.iter().enumerate().any(|(j, o)| {
                    j != *s as usize
                        && o.galleria
                        && !o.punti.is_empty()
                        && [o.punti[0], o.punti[o.punti.len() - 1]]
                            .iter()
                            .any(|k| (k[0] - p[0]).hypot(k[2] - p[2]) < 1.5)
                })
            };
            galleria(&q, *s, &mut out, &vicine);
        } else if st.paravalanghe {
            paravalanghe(&q, *s, &mut out);
        }
        if st.ponte && !st.riempimento && !st.galleria {
            pile(&q, *s, &mut out);
        }
    }
    muri(&q, &mut out);
    dighe(&q, &mut out);
    ferrovie(&q, &mut out);
    funivie(&q, &mut out);
    fili(&q, linee, &mut out);
    out
}

/// Una linea su cui si muove qualcosa.
#[derive(Clone, Debug)]
pub struct Linea {
    /// Le due vie (per la funicolare la stessa).
    pub vie: [Vec<DVec3>; 2],
    pub modello: Modello,
    /// Metri al secondo, e distanza tra una cabina e l'altra (0 = due soltanto, a va e vieni).
    pub velocita: f64,
    pub distanza: f64,
}

/// Funivie e funicolari di una regione, per farle muovere.
pub fn linee_mobili(rete: &Rete) -> Vec<Linea> {
    let reg = &rete.regione;
    let mut v: Vec<Linea> = reg
        .funivie
        .iter()
        .filter(|f| f.punti.len() > 1)
        .map(|f| {
            let (modello, velocita, distanza) = match f.tipo.as_str() {
                "cable_car" => (Modello::CabinaFunivia, 8.0, 0.0),
                "chair_lift" => (Modello::Seggiola, 2.5, 22.0),
                _ => (Modello::CabinaFunivia, 5.0, 90.0),
            };
            Linea {
                vie: [fune(f, 1.0), fune(f, -1.0)],
                modello,
                velocita,
                distanza,
            }
        })
        .collect();
    // funicolari: i pezzi, anche in galleria, si uniscono in catene
    let mut pezzi: Vec<Vec<DVec3>> = reg
        .ferrovie
        .iter()
        .filter(|f| f.tipo == "funicular" && f.punti.len() > 1)
        .map(|f| raddrizza(&f.punti))
        .collect();
    while let Some(mut c) = pezzi.pop() {
        while let Some(i) = pezzi.iter().position(|p| {
            [p[0], p[p.len() - 1]]
                .iter()
                .any(|k| k.distance(c[0]) < 1.5 || k.distance(c[c.len() - 1]) < 1.5)
        }) {
            let mut p = pezzi.swap_remove(i);
            if p[0].distance(c[c.len() - 1]) < 1.5 {
                c.extend(p.into_iter().skip(1));
            } else if p[p.len() - 1].distance(c[c.len() - 1]) < 1.5 {
                p.reverse();
                c.extend(p.into_iter().skip(1));
            } else {
                if p[p.len() - 1].distance(c[0]) >= 1.5 {
                    p.reverse();
                }
                p.pop();
                p.extend(c);
                c = p;
            }
        }
        let lunga: f64 = c.windows(2).map(|w| w[0].distance(w[1])).sum();
        if lunga > 50.0 {
            v.push(Linea {
                vie: [c.clone(), c],
                modello: Modello::Funicolare,
                velocita: 4.0,
                distanza: 0.0,
            });
        }
    }
    v
}

impl Linea {
    fn lunga(v: &[DVec3]) -> f64 {
        v.windows(2).map(|w| w[0].distance(w[1])).sum()
    }
    fn punto(v: &[DVec3], s: f64) -> (DVec3, DVec3) {
        let mut resto = s.max(0.0);
        for w in v.windows(2) {
            let l = w[0].distance(w[1]);
            if resto <= l {
                return (
                    w[0].lerp(w[1], resto / l.max(1e-6)),
                    (w[1] - w[0]).normalize_or(DVec3::X),
                );
            }
            resto -= l;
        }
        let n = v.len();
        (v[n - 1], (v[n - 1] - v[n - 2]).normalize_or(DVec3::X))
    }
    /// Dove sono le vetture al tempo `t` (secondi).
    pub fn vetture(&self, t: f64) -> Vec<Oggetto> {
        let l = Self::lunga(&self.vie[0]);
        let posa = |p: DVec3, d: DVec3| {
            let mut o = Oggetto::nuovo(self.modello, p, verso(d.x, d.z));
            if self.modello == Modello::Funicolare {
                o.pende = d.y.asin() as f32;
                o.p.y += 0.15;
            }
            o
        };
        if self.distanza == 0.0 {
            // va e vieni con 15 secondi di sosta ai capi
            let durata = l / self.velocita;
            let giro = (durata + 15.0) * 2.0;
            let q = t.rem_euclid(giro);
            let f = if q < durata {
                q / durata
            } else if q < durata + 15.0 {
                1.0
            } else if q < durata * 2.0 + 15.0 {
                1.0 - (q - durata - 15.0) / durata
            } else {
                0.0
            };
            return (0..2)
                .map(|k| {
                    let l = Self::lunga(&self.vie[k]);
                    let (p, d) = Self::punto(&self.vie[k], (if k == 0 { f } else { 1.0 - f }) * l);
                    posa(p, d)
                })
                .collect();
        }
        let giro = l * 2.0;
        let n = ((giro / self.distanza) as usize).max(2);
        (0..n)
            .map(|k| {
                let s = (t * self.velocita + k as f64 * giro / n as f64).rem_euclid(giro);
                let (p, d) = if s < l {
                    Self::punto(&self.vie[0], s)
                } else {
                    Self::punto(&self.vie[1], giro - s)
                };
                posa(p, d)
            })
            .collect()
    }
    /// Distanza in pianta dal punto più vicino della linea.
    pub fn distanza_da(&self, x: f64, z: f64) -> f64 {
        self.vie[0]
            .iter()
            .map(|p| (p.x - x).hypot(p.z - z))
            .fold(f64::MAX, f64::min)
    }
}
