//! Disegna la tavola dell'arredo: segnali svizzeri, scritte, manifesti, bandiere. Tutto in vettoriale, da programma;
//! nomi e marchi sono inventati.

use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};
use bevy::math::Vec2;
use sg_forme::arredo::tavola::{Faccia, LATO, LETTERE, MAIUSCOLA, RIGA_LETTERE, lettera};
use std::f32::consts::{PI, TAU};

type Colore = u32;
const BIANCO: Colore = 0xf4f4f1;
const NERO: Colore = 0x141414;
const ROSSO: Colore = 0xc4121b;
const BLU: Colore = 0x0a4f9e;
const VERDE: Colore = 0x0b7a45;
const GIALLO: Colore = 0xf3c000;

/// Un foglio su cui dipingere forme piene con i bordi morbidi. Coordinate in 0-1 del riquadro attivo (y in basso).
struct Tela<'a> {
    p: Vec<u8>,
    r: [f32; 4],
    f: FontRef<'a>,
    s: FontRef<'a>,
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn arco(c: Vec2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Vec2> {
    (0..=n)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / n as f32;
            c + v(a.cos(), a.sin()) * r
        })
        .collect()
}

impl Tela<'_> {
    /// Riquadro attivo: da qui in poi 0-1 è tutto il suo lato corto (x va fino a larghezza/altezza).
    fn su(&mut self, f: Faccia) {
        self.r = f.riquadro().map(|q| q as f32);
    }
    fn largo(&self) -> f32 {
        self.r[2] / self.r[3]
    }

    /// Riempie un insieme di contorni (regola pari-dispari). Unità: altezza del riquadro.
    fn piena(&mut self, contorni: &[Vec<Vec2>], c: Colore) {
        let [x0, y0, l, a] = self.r;
        let seg: Vec<(Vec2, Vec2)> = contorni
            .iter()
            .flat_map(|q| (0..q.len()).map(move |i| (q[i] * a, q[(i + 1) % q.len()] * a)))
            .filter(|(p, q)| p.y != q.y)
            .collect();
        if seg.is_empty() {
            return;
        }
        let (mut m0, mut m1) = (f32::MAX, f32::MIN);
        for (p, q) in &seg {
            m0 = m0.min(p.y.min(q.y));
            m1 = m1.max(p.y.max(q.y));
        }
        const S: usize = 5;
        let col = [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|k| k as f32);
        let mut copre = vec![0f32; l as usize];
        let mut tagli = Vec::new();
        for y in m0.floor().max(0.0) as usize..(m1.ceil().min(a)).max(0.0) as usize {
            copre.fill(0.0);
            for s in 0..S {
                let py = y as f32 + (s as f32 + 0.5) / S as f32;
                tagli.clear();
                for (p, q) in &seg {
                    if (p.y > py) != (q.y > py) {
                        tagli.push(p.x + (q.x - p.x) * (py - p.y) / (q.y - p.y));
                    }
                }
                tagli.sort_by(f32::total_cmp);
                for [k0, k1] in tagli.as_chunks::<2>().0 {
                    let (da, a) = (k0.max(0.0), k1.min(l));
                    if a <= da {
                        continue;
                    }
                    let fine = (a.ceil() as usize).min(l as usize);
                    for (x, c) in copre.iter_mut().enumerate().take(fine).skip(da as usize) {
                        *c += (a.min(x as f32 + 1.0) - da.max(x as f32)).max(0.0) / S as f32;
                    }
                }
            }
            let riga = (y0 as usize + y) * LATO + x0 as usize;
            for (x, k) in copre.iter().enumerate().filter(|q| *q.1 > 0.0) {
                let i = (riga + x) * 4;
                for (j, c) in col.iter().enumerate() {
                    let d = self.p[i + j] as f32;
                    self.p[i + j] = (d + (c - d) * k.min(1.0) + 0.5) as u8;
                }
            }
        }
    }
    fn poli(&mut self, p: &[Vec2], c: Colore) {
        self.piena(&[p.to_vec()], c);
    }
    fn rett(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Colore) {
        self.poli(&[v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)], c);
    }
    fn fondo(&mut self, c: Colore) {
        let l = self.largo();
        self.rett(0.0, 0.0, l, 1.0, c);
    }
    fn tondo(&mut self, c: Vec2, r: f32, col: Colore) {
        self.poli(&arco(c, r, 0.0, TAU, 72), col);
    }
    fn anello(&mut self, c: Vec2, r: f32, d: f32, col: Colore) {
        self.piena(&[arco(c, r, 0.0, TAU, 72), arco(c, d, 0.0, TAU, 72)], col);
    }
    /// Rettangolo con gli angoli tondi.
    fn scheda(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: Colore) {
        let mut p = Vec::new();
        for (q, a) in [
            (v(x1 - r, y1 - r), 0.0),
            (v(x0 + r, y1 - r), 1.0),
            (v(x0 + r, y0 + r), 2.0),
            (v(x1 - r, y0 + r), 3.0),
        ] {
            p.extend(arco(q, r, a * PI / 2.0, (a + 1.0) * PI / 2.0, 6));
        }
        self.poli(&p, c);
    }
    /// Linea spessa con i capi tondi.
    fn linea(&mut self, p: &[Vec2], w: f32, c: Colore) {
        for k in p.windows(2) {
            let d = (k[1] - k[0]).normalize_or(Vec2::X);
            let n = v(-d.y, d.x) * w / 2.0;
            self.poli(&[k[0] - n, k[1] - n, k[1] + n, k[0] + n], c);
        }
        for q in p {
            self.poli(&arco(*q, w / 2.0, 0.0, TAU, 20), c);
        }
    }
    /// Freccia: asta larga `w` e punta.
    fn freccia(&mut self, a: Vec2, b: Vec2, w: f32, c: Colore) {
        let d = (b - a).normalize();
        let n = v(-d.y, d.x);
        let g = b - d * w * 1.9;
        self.poli(
            &[
                a - n * w / 2.0,
                g - n * w / 2.0,
                g - n * w * 1.55,
                b,
                g + n * w * 1.55,
                g + n * w / 2.0,
                a + n * w / 2.0,
            ],
            c,
        );
    }

    /// Scritta: `x` = punto d'appoggio (allinea -1 a sinistra, 0 al centro, 1 a destra), `y` = mezzeria, `alta` = altezza
    /// delle maiuscole. Ritorna la larghezza. `max` = larghezza massima (si stringe).
    #[allow(clippy::too_many_arguments)]
    fn testo(
        &mut self,
        t: &str,
        x: f32,
        y: f32,
        alta: f32,
        allinea: i32,
        c: Colore,
        max: f32,
        graziato: bool,
    ) -> f32 {
        let f = if graziato {
            self.s.clone()
        } else {
            self.f.clone()
        };
        let a = self.r[3];
        // maiuscola = 0.72 circa del corpo
        let corpo = alta * a / 0.70 * if graziato { 0.95 } else { 0.86 };
        let largo = |s: PxScale| {
            let s = f.as_scaled(s);
            let mut l = 0.0;
            let mut prima = None;
            for k in t.chars() {
                let id = f.glyph_id(k);
                if let Some(p) = prima {
                    l += s.kern(p, id);
                }
                l += s.h_advance(id);
                prima = Some(id);
            }
            l
        };
        let unita = f.units_per_em().unwrap_or(1000.0);
        let px = corpo * f.height_unscaled() / unita;
        let naturale = largo(PxScale::from(px));
        let stringe = (max * a / naturale).min(1.0);
        let scala = PxScale {
            x: px * stringe,
            y: px,
        };
        let l = naturale * stringe;
        let mut q = x * a - l * (allinea as f32 + 1.0) / 2.0;
        let base = y * a + alta * a / 2.0;
        let s = f.as_scaled(scala);
        let col = [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|k| k as f32);
        let mut prima = None;
        for k in t.chars() {
            let id = f.glyph_id(k);
            if let Some(p) = prima {
                q += s.kern(p, id);
            }
            let g: Glyph = id.with_scale_and_position(scala, point(q, base));
            q += s.h_advance(id);
            prima = Some(id);
            let Some(o) = f.outline_glyph(g) else {
                continue;
            };
            let r = o.px_bounds();
            let quadro = self.r;
            o.draw(|gx, gy, cop| {
                let (px, py) = (r.min.x + gx as f32, r.min.y + gy as f32);
                if px < 0.0 || py < 0.0 || px >= quadro[2] || py >= quadro[3] {
                    return;
                }
                let i = ((quadro[1] + py) as usize * LATO + (quadro[0] + px) as usize) * 4;
                for (j, c) in col.iter().enumerate() {
                    let d = self.p[i + j] as f32;
                    self.p[i + j] = (d + (c - d) * cop.min(1.0) + 0.5) as u8;
                }
            });
        }
        l / a
    }
    fn scritta(&mut self, t: &str, x: f32, y: f32, alta: f32, allinea: i32, c: Colore) {
        let l = self.largo();
        self.testo(t, x, y, alta, allinea, c, l * 0.94, false);
    }

    fn sfuma(&mut self, y0: f32, y1: f32, a: Colore, b: Colore) {
        let l = self.largo();
        let n = 48;
        let k = |c: Colore, s: u32| ((c >> s) & 255) as f32;
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            let m = |s: u32| ((k(a, s) + (k(b, s) - k(a, s)) * t) as u32) << s;
            let h = (y1 - y0) / n as f32;
            self.rett(0.0, y0 + h * i as f32, l, y1, m(16) | m(8) | m(0));
        }
    }
    /// Profilo di monti tra due altezze, da un seme.
    fn monti(&mut self, base: f32, alto: f32, seme: f32, c: Colore) {
        let l = self.largo();
        let mut p = vec![v(0.0, base)];
        for k in 0..=60 {
            let x = k as f32 / 60.0;
            let y = (x * 5.0 + seme).sin() * 0.5
                + (x * 11.0 + seme * 2.3).sin() * 0.28
                + (x * 23.0 + seme * 4.1).sin() * 0.14
                + (x * 47.0 + seme).sin() * 0.06;
            p.push(v(x * l, base - alto * (0.55 + 0.45 * y)));
        }
        p.push(v(l, base));
        self.poli(&p, c);
    }

    /// Omino in cammino (o fermo) attorno a `c`, alto `h`.
    fn omino(&mut self, c: Vec2, h: f32, col: Colore, cammina: bool) {
        let q = |x: f32, y: f32| c + v(x, y) * h;
        self.tondo(q(0.0, -0.40), h * 0.095, col);
        if cammina {
            self.poli(
                &[
                    q(-0.09, -0.27),
                    q(0.1, -0.28),
                    q(0.11, -0.02),
                    q(-0.07, 0.04),
                ],
                col,
            );
            self.linea(
                &[q(0.06, -0.24), q(0.2, -0.1), q(0.27, 0.02)],
                h * 0.065,
                col,
            );
            self.linea(
                &[q(-0.05, -0.23), q(-0.17, -0.08), q(-0.24, -0.02)],
                h * 0.065,
                col,
            );
            self.linea(&[q(0.06, 0.0), q(0.14, 0.2), q(0.25, 0.45)], h * 0.085, col);
            self.linea(
                &[q(-0.02, 0.02), q(-0.1, 0.24), q(-0.25, 0.42)],
                h * 0.085,
                col,
            );
        } else {
            self.poli(
                &[q(-0.13, -0.28), q(0.13, -0.28), q(0.1, 0.04), q(-0.1, 0.04)],
                col,
            );
            self.linea(&[q(-0.15, -0.25), q(-0.17, 0.04)], h * 0.06, col);
            self.linea(&[q(0.15, -0.25), q(0.17, 0.04)], h * 0.06, col);
            self.linea(&[q(-0.055, 0.02), q(-0.06, 0.45)], h * 0.085, col);
            self.linea(&[q(0.055, 0.02), q(0.06, 0.45)], h * 0.085, col);
        }
    }
}

/// Triangolo di pericolo: tocca i bordi come la sagoma di lamiera (base larga quanto il riquadro, centrata).
fn triangolo(giu: bool, k: f32) -> Vec<Vec2> {
    let h = 0.866;
    // baricentro a un terzo dalla base
    let (y0, y1) = (0.5 - h / 2.0, 0.5 + h / 2.0);
    let (p, g) = if giu {
        ([v(0.0, y0), v(1.0, y0), v(0.5, y1)], v(0.5, y0 + h / 3.0))
    } else {
        ([v(0.0, y1), v(1.0, y1), v(0.5, y0)], v(0.5, y1 - h / 3.0))
    };
    p.iter().map(|q| g + (*q - g) * k).collect()
}
fn poligono(n: usize, r: f32, gira: f32) -> Vec<Vec2> {
    arco(v(0.5, 0.5), r, gira, gira + TAU, n)[..n].to_vec()
}

#[allow(clippy::too_many_lines)]
fn disegna(t: &mut Tela, f: Faccia) {
    use Faccia as F;
    t.su(f);
    let l = t.largo();
    let c = v(0.5, 0.5);
    let blu_quadro = |t: &mut Tela| {
        t.fondo(BIANCO);
        t.scheda(0.03, 0.03, 0.97, 0.97, 0.04, BLU);
    };
    let direzione = |t: &mut Tela, col: Colore, testo: Colore, righe: &[&str], freccia: f32| {
        t.fondo(testo);
        t.scheda(0.05, 0.05, l - 0.05, 0.95, 0.08, col);
        // freccia: 0 dritto, -1 sinistra, 1 destra
        let q = v(if freccia > 0.0 { l - 0.45 } else { 0.45 }, 0.5);
        let d = if freccia == 0.0 {
            v(0.0, -0.3)
        } else {
            v(0.3 * freccia, 0.0)
        };
        t.freccia(q - d, q + d, 0.13, testo);
        let x = if freccia > 0.0 { 0.25 } else { 0.95 };
        let n = righe.len() as f32;
        for (i, s) in righe.iter().enumerate() {
            let y = 0.5 + (i as f32 - (n - 1.0) / 2.0) * 0.42;
            t.testo(
                s,
                x,
                y,
                if n > 1.0 { 0.25 } else { 0.33 },
                -1,
                testo,
                l - 1.25,
                false,
            );
        }
    };
    let insegna = |t: &mut Tela, sfondo: Colore, testo: Colore, s: &str| {
        t.fondo(sfondo);
        t.scritta(s, l / 2.0, 0.5, 0.44, 0, testo);
    };
    let led = |t: &mut Tela, s: &str| {
        t.fondo(0x0c0a08);
        t.testo(s, l / 2.0, 0.5, 0.52, 0, 0xffa030, l * 0.94, false);
        // griglia dei punti luminosi
        for k in 0..64 {
            let x = k as f32 / 16.0;
            t.rett(x - 0.006, 0.0, x + 0.006, 1.0, 0x0c0a08);
        }
        for k in 0..16 {
            let y = k as f32 / 16.0;
            t.rett(0.0, y - 0.006, l, y + 0.006, 0x0c0a08);
        }
    };
    match f {
        F::Stop => {
            t.fondo(BIANCO);
            let r = |k: f32| poligono(8, k / (PI / 8.0).cos(), PI / 8.0);
            t.poli(&r(0.5), BIANCO);
            t.poli(&r(0.468), ROSSO);
            t.testo("STOP", 0.5, 0.5, 0.31, 0, BIANCO, 0.8, false);
        }
        F::Cedere => {
            t.fondo(ROSSO);
            t.poli(&triangolo(true, 0.60), BIANCO);
        }
        F::Principale => {
            t.fondo(BIANCO);
            t.poli(&poligono(4, 0.462, 0.0), NERO);
            t.poli(&poligono(4, 0.445, 0.0), BIANCO);
            t.poli(&poligono(4, 0.355, 0.0), NERO);
            t.poli(&poligono(4, 0.338, 0.0), GIALLO);
        }
        F::Limite50 | F::Limite30 => {
            t.fondo(ROSSO);
            t.tondo(c, 0.375, BIANCO);
            t.testo(
                if f == F::Limite50 { "50" } else { "30" },
                0.5,
                0.5,
                0.33,
                0,
                NERO,
                0.6,
                false,
            );
        }
        F::Zona30 => {
            t.fondo(BIANCO);
            t.tondo(v(0.5, 0.38), 0.31, ROSSO);
            t.tondo(v(0.5, 0.38), 0.235, BIANCO);
            t.testo("30", 0.5, 0.38, 0.21, 0, NERO, 0.4, false);
            t.testo("ZONA", 0.5, 0.84, 0.15, 0, NERO, 0.8, false);
        }
        F::Rotonda => {
            t.fondo(BIANCO);
            t.tondo(c, 0.478, BLU);
            for k in 0..3 {
                let a = k as f32 * TAU / 3.0 - 0.3;
                // senso antiorario: con y in basso gli angoli calano
                let p = arco(c, 0.25, a, a - 1.25, 16);
                t.linea(&p, 0.085, BIANCO);
                let e = p[16];
                let d = v((a - 1.25).sin(), -(a - 1.25).cos());
                let n = v(-d.y, d.x);
                t.poli(&[e - n * 0.12, e + d * 0.17, e + n * 0.12], BIANCO);
            }
        }
        F::DivietoAccesso => {
            t.fondo(BIANCO);
            t.tondo(c, 0.48, ROSSO);
            t.rett(0.14, 0.41, 0.86, 0.59, BIANCO);
        }
        F::SensoUnico => {
            blu_quadro(t);
            t.freccia(v(0.5, 0.86), v(0.5, 0.13), 0.17, BIANCO);
        }
        F::Pedoni => {
            blu_quadro(t);
            t.poli(&[v(0.5, 0.1), v(0.93, 0.86), v(0.07, 0.86)], BIANCO);
            // strisce e omino
            for k in 0..5 {
                let x = 0.22 + k as f32 * 0.125;
                t.poli(
                    &[
                        v(x, 0.8),
                        v(x + 0.06, 0.8),
                        v(x + 0.075, 0.74),
                        v(x + 0.025, 0.74),
                    ],
                    NERO,
                );
            }
            t.omino(v(0.5, 0.52), 0.44, NERO, true);
        }
        F::TieniDestra => {
            t.fondo(BIANCO);
            t.tondo(c, 0.478, BLU);
            t.freccia(v(0.27, 0.27), v(0.76, 0.76), 0.14, BIANCO);
        }
        F::OmoFermo | F::OmoCammina => {
            t.fondo(0x000000);
            t.omino(v(l / 2.0, 0.52), 0.82, 0xffffff, f == F::OmoCammina);
        }
        F::Freccia => {
            t.fondo(BLU);
            t.freccia(v(0.15, 0.5), v(l - 0.15, 0.5), 0.2, BIANCO);
        }
        F::Parcheggio => {
            blu_quadro(t);
            t.testo("P", 0.5, 0.5, 0.62, 0, BIANCO, 0.8, false);
        }
        F::DivietoSosta => {
            t.fondo(ROSSO);
            t.tondo(c, 0.40, BLU);
            t.linea(&[v(0.2, 0.2), v(0.8, 0.8)], 0.1, ROSSO);
        }
        F::SenzaUscita => {
            blu_quadro(t);
            t.rett(0.43, 0.3, 0.57, 0.88, BIANCO);
            t.rett(0.2, 0.15, 0.8, 0.31, ROSSO);
        }
        F::Bambini => {
            t.fondo(ROSSO);
            t.poli(&triangolo(false, 0.70), BIANCO);
            t.omino(v(0.40, 0.60), 0.36, NERO, true);
            t.omino(v(0.59, 0.64), 0.29, NERO, true);
        }
        F::Ciclisti => {
            t.fondo(BIANCO);
            t.tondo(c, 0.478, BLU);
            for x in [0.3, 0.7] {
                t.anello(v(x, 0.6), 0.14, 0.11, BIANCO);
            }
            t.linea(
                &[
                    v(0.3, 0.6),
                    v(0.42, 0.42),
                    v(0.62, 0.42),
                    v(0.5, 0.6),
                    v(0.3, 0.6),
                ],
                0.03,
                BIANCO,
            );
            t.linea(&[v(0.5, 0.6), v(0.42, 0.42)], 0.03, BIANCO);
            t.linea(&[v(0.7, 0.6), v(0.6, 0.34), v(0.7, 0.32)], 0.03, BIANCO);
        }
        F::FermataBus => {
            blu_quadro(t);
            t.scheda(0.12, 0.26, 0.88, 0.70, 0.06, BIANCO);
            for k in 0..4 {
                let x = 0.17 + k as f32 * 0.17;
                t.rett(x, 0.32, x + 0.14, 0.48, BLU);
            }
            for x in [0.29, 0.71] {
                t.tondo(v(x, 0.71), 0.085, BLU);
                t.tondo(v(x, 0.71), 0.06, BIANCO);
            }
        }
        F::AltaTensione => {
            t.fondo(GIALLO);
            t.poli(&[v(0.5, 0.06), v(0.96, 0.9), v(0.04, 0.9)], NERO);
            t.poli(&[v(0.5, 0.17), v(0.875, 0.85), v(0.125, 0.85)], GIALLO);
            t.poli(
                &[
                    v(0.56, 0.3),
                    v(0.38, 0.6),
                    v(0.49, 0.6),
                    v(0.42, 0.8),
                    v(0.63, 0.52),
                    v(0.51, 0.52),
                ],
                NERO,
            );
        }
        F::Galleria => {
            blu_quadro(t);
            let mut p = vec![v(0.14, 0.88)];
            p.extend(arco(v(0.5, 0.48), 0.36, PI, TAU, 24));
            p.push(v(0.86, 0.88));
            t.poli(&p, BIANCO);
            let mut p = vec![v(0.24, 0.88)];
            p.extend(arco(v(0.5, 0.5), 0.26, PI, TAU, 24));
            p.push(v(0.76, 0.88));
            t.poli(&p, NERO);
            t.poli(
                &[v(0.34, 0.88), v(0.47, 0.55), v(0.53, 0.55), v(0.66, 0.88)],
                BIANCO,
            );
        }
        F::Sos => {
            t.fondo(0xe8590c);
            t.testo("SOS", 0.5, 0.5, 0.36, 0, BIANCO, 0.9, false);
        }
        F::Taxi => insegna(t, GIALLO, NERO, "TAXI"),
        F::Generale => {
            t.fondo(BIANCO);
            t.testo("Limite", l / 2.0, 0.32, 0.22, 0, NERO, 1.2, false);
            t.testo("generale", l / 2.0, 0.68, 0.22, 0, NERO, 1.2, false);
        }
        F::DirAutostrada => direzione(t, VERDE, BIANCO, &["Bellinzona", "Lugano"], 1.0),
        F::DirAscona => direzione(t, BLU, BIANCO, &["Ascona", "Brissago"], 0.0),
        F::DirCentro => direzione(t, BIANCO, NERO, &["Centro"], -1.0),
        F::DirStazione => direzione(t, BIANCO, NERO, &["Stazione"], 1.0),
        F::DirLungolago => direzione(t, BIANCO, NERO, &["Lungolago"], -1.0),
        F::DirOrselina => direzione(t, BIANCO, NERO, &["Orselina", "Cardada"], 0.0),
        F::DirBellinzona => direzione(t, BLU, BIANCO, &["Bellinzona", "Minusio"], 1.0),
        F::DirPosteggi => direzione(t, BLU, BIANCO, &["P  Posteggi"], -1.0),
        F::Paese => {
            t.fondo(BIANCO);
            t.scheda(0.04, 0.04, l - 0.04, 0.96, 0.06, BLU);
        }
        F::Alfabeto => {
            t.fondo(BLU);
            for (c, _) in LETTERE {
                if let Some(r) = lettera(*c) {
                    t.r = r.map(|k| k as f32);
                    let alta = MAIUSCOLA / RIGA_LETTERE as f32;
                    t.testo(
                        &c.to_string(),
                        t.r[2] / t.r[3] / 2.0,
                        0.5,
                        alta,
                        0,
                        BIANCO,
                        9.0,
                        false,
                    );
                }
            }
        }
        F::Manifesto0 => {
            t.sfuma(0.0, 0.55, 0x3f86b8, 0xd8e8ea);
            t.monti(0.56, 0.24, 1.0, 0x5d7f93);
            t.monti(0.56, 0.13, 4.0, 0x2f5a45);
            t.sfuma(0.56, 1.0, 0x3d7f9c, 0x173f5c);
            // battello
            t.poli(
                &[v(0.16, 0.66), v(0.54, 0.66), v(0.5, 0.71), v(0.2, 0.71)],
                BIANCO,
            );
            t.rett(0.24, 0.62, 0.46, 0.66, BIANCO);
            t.rett(0.33, 0.57, 0.37, 0.62, ROSSO);
            t.testo(
                "Lago Maggiore",
                l / 2.0,
                0.09,
                0.055,
                0,
                BIANCO,
                l * 0.86,
                true,
            );
            t.testo(
                "Una giornata sull'acqua",
                l / 2.0,
                0.93,
                0.028,
                0,
                BIANCO,
                l * 0.86,
                false,
            );
        }
        F::Manifesto1 => {
            t.fondo(0xf0e6d0);
            for k in 0..9 {
                let a = k as f32 * TAU / 9.0;
                t.poli(
                    &[
                        v(0.35, 0.42),
                        v(0.35, 0.42) + v(a.cos(), a.sin()) * 0.6,
                        v(0.35, 0.42) + v((a + 0.35).cos(), (a + 0.35).sin()) * 0.6,
                    ],
                    0xe9b44c,
                );
            }
            t.tondo(v(0.35, 0.42), 0.2, 0xc8452c);
            // nota musicale
            t.tondo(v(0.29, 0.5), 0.042, BIANCO);
            t.tondo(v(0.43, 0.47), 0.042, BIANCO);
            t.linea(
                &[v(0.325, 0.5), v(0.325, 0.33), v(0.465, 0.3), v(0.465, 0.47)],
                0.02,
                BIANCO,
            );
            t.testo(
                "Musica in Piazza",
                l / 2.0,
                0.78,
                0.055,
                0,
                0x2a2320,
                l * 0.88,
                true,
            );
            t.testo(
                "ogni venerdì d'estate",
                l / 2.0,
                0.87,
                0.03,
                0,
                0x2a2320,
                l * 0.8,
                false,
            );
        }
        F::Manifesto2 => {
            t.fondo(0x1c2b3a);
            t.tondo(v(0.35, 0.36), 0.22, 0x8a5a35);
            t.tondo(v(0.35, 0.36), 0.185, 0x2e1a10);
            t.anello(v(0.35, 0.36), 0.26, 0.245, 0xe8dcc4);
            t.testo(
                "Caffè Verbano",
                l / 2.0,
                0.74,
                0.055,
                0,
                0xe8dcc4,
                l * 0.86,
                true,
            );
            t.testo(
                "tostato a Locarno",
                l / 2.0,
                0.83,
                0.028,
                0,
                0xe8dcc4,
                l * 0.8,
                false,
            );
        }
        F::Manifesto3 => {
            t.sfuma(0.0, 0.8, 0xf2a65a, 0xf7e4c0);
            t.tondo(v(0.5, 0.3), 0.1, 0xfff4d0);
            t.monti(0.7, 0.3, 7.0, 0x9a5a4a);
            t.monti(0.8, 0.2, 2.6, 0x5a3a3a);
            t.rett(0.0, 0.79, l, 1.0, 0x2c2226);
            t.testo("Cardada", l / 2.0, 0.87, 0.06, 0, 0xf7dfb0, l * 0.86, true);
            t.testo(
                "1340 m sopra i pensieri",
                l / 2.0,
                0.945,
                0.025,
                0,
                0xf7dfb0,
                l * 0.86,
                false,
            );
        }
        F::Manifesto4 => {
            t.fondo(0xd8141c);
            for k in 0..3 {
                let y = 0.2 + k as f32 * 0.17;
                t.testo("GAS", l / 2.0, y, 0.12, 0, BIANCO, l * 0.86, false);
            }
            t.testo(
                "il giro della valle",
                l / 2.0,
                0.76,
                0.035,
                0,
                BIANCO,
                l * 0.86,
                false,
            );
            t.testo(
                "domenica 14, ore 9",
                l / 2.0,
                0.84,
                0.03,
                0,
                0xffd9a0,
                l * 0.86,
                false,
            );
        }
        F::Manifesto5 => {
            t.fondo(0xe7efe9);
            for (x, y, r, k) in [
                (0.24, 0.3, 0.11, 0xe2562f),
                (0.45, 0.34, 0.12, 0xe9a12a),
                (0.33, 0.48, 0.12, 0x7aa33c),
                (0.52, 0.52, 0.09, 0xb8303a),
            ] {
                t.tondo(v(x, y), r, k);
                t.linea(&[v(x, y - r), v(x + 0.02, y - r - 0.05)], 0.012, 0x3d5a2a);
            }
            t.testo("Mercato", l / 2.0, 0.74, 0.07, 0, 0x22402f, l * 0.86, true);
            t.testo(
                "giovedì, Piazza Grande",
                l / 2.0,
                0.84,
                0.03,
                0,
                0x22402f,
                l * 0.86,
                false,
            );
        }
        F::Manifesto6 => {
            t.fondo(0x14121c);
            // fascio di un proiettore
            t.poli(&[v(0.12, 0.5), v(l, 0.05), v(l, 0.4)], 0xe8d9a0);
            t.scheda(0.05, 0.43, 0.22, 0.56, 0.02, 0x8b8f99);
            t.tondo(v(0.09, 0.4), 0.045, 0x8b8f99);
            t.tondo(v(0.18, 0.4), 0.035, 0x8b8f99);
            t.testo("Film", l / 2.0, 0.71, 0.075, 0, 0xe8d9a0, l * 0.86, true);
            t.testo(
                "sotto le stelle",
                l / 2.0,
                0.80,
                0.045,
                0,
                0xe8d9a0,
                l * 0.86,
                true,
            );
            t.testo(
                "ogni sera ad agosto",
                l / 2.0,
                0.88,
                0.027,
                0,
                0xe8d9a0,
                l * 0.86,
                false,
            );
        }
        F::PiantaCitta => {
            t.fondo(0xe9e6dc);
            t.rett(0.0, 0.0, l, 0.12, 0x1c4f8f);
            t.testo("Locarno", 0.05, 0.06, 0.05, -1, BIANCO, l * 0.7, false);
            // lago, isolati, strade
            t.poli(
                &[
                    v(l, 0.42),
                    v(0.5, 0.6),
                    v(0.36, 0.8),
                    v(0.4, 1.0),
                    v(l, 1.0),
                ],
                0x9cc6e0,
            );
            for (a, b, w) in [
                (v(0.0, 0.3), v(l, 0.2), 0.02),
                (v(0.0, 0.52), v(0.62, 0.36), 0.028),
                (v(0.0, 0.76), v(0.42, 0.62), 0.02),
                (v(0.16, 0.14), v(0.3, 0.95), 0.018),
                (v(0.4, 0.14), v(0.48, 0.55), 0.018),
                (v(0.04, 0.14), v(0.1, 0.98), 0.014),
            ] {
                t.linea(&[a, b], w, 0xffffff);
            }
            for (x, y, w, h) in [
                (0.18, 0.34, 0.09, 0.05),
                (0.29, 0.22, 0.07, 0.06),
                (0.05, 0.42, 0.07, 0.04),
                (0.2, 0.55, 0.06, 0.05),
                (0.33, 0.48, 0.08, 0.05),
                (0.13, 0.65, 0.04, 0.06),
                (0.5, 0.24, 0.1, 0.05),
            ] {
                t.rett(x, y, x + w, y + h, 0xd8b79a);
            }
            t.tondo(v(0.27, 0.46), 0.018, ROSSO);
            t.testo("Voi siete qui", 0.3, 0.46, 0.02, -1, NERO, 0.3, false);
        }
        F::Locarno => insegna(t, 0x1d2a6b, BIANCO, "Locarno"),
        F::Gas => insegna(t, 0xd8141c, BIANCO, "GAS GAS GAS"),
        F::Fart => insegna(t, 0x1b57b5, BIANCO, "FERROVIA LOCARNO-DOMODOSSOLA"),
        F::Num1 | F::Num2 | F::Num3 | F::SettoreA | F::SettoreB | F::SettoreC => {
            t.fondo(0x1d2a6b);
            t.piena(
                &[
                    vec![v(0.08, 0.08), v(0.92, 0.08), v(0.92, 0.92), v(0.08, 0.92)],
                    vec![v(0.12, 0.12), v(0.88, 0.12), v(0.88, 0.88), v(0.12, 0.88)],
                ],
                BIANCO,
            );
            let s = match f {
                F::Num1 => "1",
                F::Num2 => "2",
                F::Num3 => "3",
                F::SettoreA => "A",
                F::SettoreB => "B",
                _ => "C",
            };
            t.testo(s, 0.5, 0.5, 0.5, 0, BIANCO, 0.8, false);
        }
        F::Tabellone1 | F::Tabellone2 | F::Tabellone3 => {
            t.fondo(0x1a1f7c);
            let (treno, col, ora, dove, via, n) = match f {
                F::Tabellone1 => (
                    "S 20",
                    0x1d8a4a,
                    "14:02",
                    "Castione-Arbedo",
                    "Tenero, Cadenazzo",
                    "1",
                ),
                F::Tabellone2 => (
                    "IR 46",
                    0x8a4a2c,
                    "14:45",
                    "Zürich HB",
                    "Göschenen, Arth-Goldau",
                    "2",
                ),
                _ => (
                    "S 20",
                    0x1d8a4a,
                    "14:32",
                    "Bellinzona",
                    "Tenero, Cadenazzo",
                    "3",
                ),
            };
            t.rett(0.12, 0.13, 0.98, 0.43, col);
            t.testo(treno, 0.55, 0.28, 0.2, 0, BIANCO, 0.8, false);
            t.testo(ora, 1.15, 0.28, 0.24, -1, BIANCO, 1.2, false);
            t.testo(dove, 0.12, 0.7, 0.32, -1, BIANCO, l - 1.0, false);
            t.testo(via, l - 0.75, 0.28, 0.15, 1, 0xd8dcff, 2.0, false);
            t.testo(n, l - 0.35, 0.5, 0.55, 0, BIANCO, 0.6, false);
        }
        F::Orologio => {
            t.fondo(0x22252a);
            t.tondo(c, 0.475, 0xfbfbf7);
            for k in 0..60 {
                let a = k as f32 * TAU / 60.0;
                let d = v(a.sin(), -a.cos());
                let n = v(-d.y, d.x);
                let (r, w) = if k % 5 == 0 {
                    (0.33, 0.017)
                } else {
                    (0.415, 0.0065)
                };
                t.poli(
                    &[
                        c + d * r - n * w,
                        c + d * 0.455 - n * w,
                        c + d * 0.455 + n * w,
                        c + d * r + n * w,
                    ],
                    NERO,
                );
            }
        }
        F::Orario => {
            t.fondo(0xf6f4ec);
            t.rett(0.0, 0.0, 1.0, 0.16, 0xe9b800);
            t.testo("Partenze", 0.05, 0.08, 0.08, -1, NERO, 0.8, false);
            for k in 0..26 {
                let y = 0.21 + k as f32 * 0.0295;
                let s = (k * 37 % 11) as f32 / 11.0;
                t.rett(0.05, y, 0.13, y + 0.012, NERO);
                t.rett(
                    0.17,
                    y,
                    0.24,
                    y + 0.012,
                    if k % 4 == 0 { ROSSO } else { 0x555555 },
                );
                t.rett(0.28, y, 0.5 + 0.35 * s, y + 0.012, 0x555555);
                t.rett(0.92, y, 0.95, y + 0.012, NERO);
            }
        }
        F::Biglietti => {
            t.fondo(0xb3161e);
            t.testo("Biglietti", 0.5, 0.09, 0.08, 0, BIANCO, 0.8, false);
            t.scheda(0.1, 0.18, 0.9, 0.56, 0.02, 0x10151c);
            t.scheda(0.13, 0.21, 0.87, 0.53, 0.01, 0xdfe9f2);
            for k in 0..6 {
                let (x, y) = (0.16 + (k % 3) as f32 * 0.235, 0.25 + (k / 3) as f32 * 0.13);
                t.scheda(
                    x,
                    y,
                    x + 0.2,
                    y + 0.1,
                    0.012,
                    if k == 1 { 0xb3161e } else { 0x3a6ea5 },
                );
            }
            t.rett(0.12, 0.63, 0.42, 0.67, 0x1a1a1a);
            t.scheda(0.55, 0.6, 0.86, 0.78, 0.015, 0x2a2d31);
            for k in 0..12 {
                t.rett(
                    0.59 + (k % 3) as f32 * 0.08,
                    0.62 + (k / 3) as f32 * 0.037,
                    0.65 + (k % 3) as f32 * 0.08,
                    0.647 + (k / 3) as f32 * 0.037,
                    0xc9ccd0,
                );
            }
            t.scheda(0.2, 0.84, 0.8, 0.94, 0.02, 0x2a0f10);
        }
        F::Bandiera0 => {
            t.fondo(0xd8141c);
            t.rett(l / 2.0 - 0.1, 0.18, l / 2.0 + 0.1, 0.82, BIANCO);
            t.rett(l / 2.0 - 0.32, 0.4, l / 2.0 + 0.32, 0.6, BIANCO);
        }
        F::Bandiera1 => {
            t.fondo(0xd8141c);
            t.rett(0.0, 0.5, l, 1.0, 0x1d4fa3);
        }
        F::Bandiera2 => {
            t.fondo(0x1d3f94);
            for k in 0..12 {
                let a = k as f32 * TAU / 12.0;
                let q = v(l / 2.0, 0.5) + v(a.cos(), a.sin()) * 0.32;
                let p: Vec<Vec2> = (0..10)
                    .map(|i| {
                        let w = i as f32 * TAU / 10.0 - PI / 2.0;
                        q + v(w.cos(), w.sin()) * if i % 2 == 0 { 0.065 } else { 0.026 }
                    })
                    .collect();
                t.poli(&p, 0xffd617);
            }
        }
        F::Bandiera3 => {
            t.fondo(0x2b62b8);
            t.rett(0.0, 0.0, l, 0.33, BIANCO);
        }
        F::Bandiera4 => {
            t.fondo(0xf0c419);
            t.rett(l / 2.0, 0.0, l, 1.0, 0xc0242b);
        }
        F::Lavagna => {
            // il riquadro è largo e il cartello è alto: le scritte sono schiacciate apposta
            t.fondo(0x1c211f);
            for (s, y, h) in [
                ("Oggi", 0.12, 0.09),
                ("Risotto", 0.32, 0.07),
                ("Polenta e brasato", 0.45, 0.06),
                ("Gelato", 0.58, 0.07),
                ("Caffè", 0.71, 0.07),
                ("buon appetito", 0.88, 0.05),
            ] {
                t.testo(s, l / 2.0, y, h, 0, 0xeae6d8, l * 0.86, true);
            }
        }
        F::Ricarica => {
            t.fondo(0x0f1a22);
            t.testo("Ricarica", l / 2.0, 0.08, 0.05, 0, BIANCO, l * 0.86, false);
            t.scheda(0.12, 0.17, l - 0.12, 0.52, 0.03, 0x1f7a4a);
            t.poli(
                &[
                    v(0.38, 0.21),
                    v(0.24, 0.37),
                    v(0.32, 0.37),
                    v(0.27, 0.48),
                    v(0.43, 0.32),
                    v(0.34, 0.32),
                ],
                BIANCO,
            );
            t.testo("Libera", l / 2.0, 0.6, 0.045, 0, 0x7be0a5, l * 0.86, false);
            t.testo("22 kW", l / 2.0, 0.7, 0.045, 0, BIANCO, l * 0.86, false);
            t.scheda(0.1, 0.8, l - 0.1, 0.93, 0.02, 0x2b3a45);
        }
        F::Parchimetro => {
            t.fondo(0x30363a);
            t.testo(
                "Parcheggio",
                l / 2.0,
                0.07,
                0.045,
                0,
                BIANCO,
                l * 0.86,
                false,
            );
            t.scheda(0.08, 0.14, l - 0.08, 0.38, 0.015, 0x9db3a0);
            t.testo("10:42", l / 2.0, 0.26, 0.08, 0, 0x1b2a1e, l * 0.7, false);
            for k in 0..12 {
                let (x, y) = (0.13 + (k % 3) as f32 * 0.14, 0.44 + (k / 3) as f32 * 0.075);
                t.scheda(x, y, x + 0.11, y + 0.055, 0.008, 0xc7cbce);
            }
            t.tondo(v(0.2, 0.84), 0.045, 0x2f9a4a);
            t.tondo(v(0.45, 0.84), 0.045, ROSSO);
            t.rett(0.28, 0.92, 0.42, 0.935, 0x101010);
        }
        F::Posta => {
            t.fondo(0xf4c400);
            t.testo(
                "AuraPostale",
                l / 2.0,
                0.42,
                0.075,
                0,
                0x1a1a1a,
                l * 0.82,
                false,
            );
            // corno stilizzato
            t.anello(v(l / 2.0, 0.6), 0.075, 0.05, 0x1a1a1a);
            t.poli(
                &[
                    v(l / 2.0 + 0.04, 0.62),
                    v(l / 2.0 + 0.2, 0.55),
                    v(l / 2.0 + 0.2, 0.69),
                    v(l / 2.0 + 0.04, 0.655),
                ],
                0x1a1a1a,
            );
            t.scheda(0.14, 0.74, l - 0.14, 0.93, 0.01, BIANCO);
            for k in 0..4 {
                t.rett(
                    0.18,
                    0.77 + k as f32 * 0.037,
                    0.36 + (k * 7 % 5) as f32 * 0.02,
                    0.782 + k as f32 * 0.037,
                    0x333333,
                );
            }
        }
        F::FermataOrari => {
            t.fondo(0xfaf9f4);
            t.rett(0.0, 0.0, l, 0.13, 0x1f6fc4);
            t.testo("Locarnese", 0.04, 0.065, 0.05, -1, BIANCO, l * 0.8, false);
            for r in 0..3 {
                let y = 0.17 + r as f32 * 0.27;
                t.scheda(
                    0.05,
                    y,
                    0.17,
                    y + 0.06,
                    0.01,
                    [0xd8141c, 0x1d8a4a, 0xe9a12a][r],
                );
                for k in 0..7 {
                    t.rett(
                        0.05,
                        y + 0.08 + k as f32 * 0.024,
                        0.1,
                        y + 0.092 + k as f32 * 0.024,
                        NERO,
                    );
                    t.rett(
                        0.14,
                        y + 0.08 + k as f32 * 0.024,
                        0.35 + ((k * 5 + r) % 7) as f32 * 0.04,
                        y + 0.092 + k as f32 * 0.024,
                        0x666666,
                    );
                }
            }
        }
        F::Idrante => {
            t.fondo(BIANCO);
            t.rett(0.05, 0.05, l - 0.05, 0.95, ROSSO);
            t.testo("H 100", l / 2.0, 0.5, 0.4, 0, BIANCO, 1.1, false);
        }
        F::Rifiuti => {
            t.fondo(0xe9ece6);
            t.omino(v(0.45, 0.52), 0.75, 0x2c4a3c, false);
            t.poli(
                &[v(0.8, 0.5), v(1.12, 0.5), v(1.07, 0.88), v(0.85, 0.88)],
                0x2c4a3c,
            );
            t.rett(0.7, 0.32, 0.78, 0.4, 0x2c4a3c);
        }
        F::Defibrillatore => {
            t.fondo(VERDE);
            t.testo("AED", l / 2.0, 0.2, 0.12, 0, BIANCO, l * 0.8, false);
        }
        F::Edicola => insegna(t, 0x274b3d, 0xf4e6b8, "Edicola"),
        F::Caffe => insegna(t, 0x6b2a22, 0xf4e6b8, "Caffè"),
        F::BusGass => insegna(t, 0xe9e1c4, 0x1f6fc4, "GASS Locarnese"),
        F::BusPosta => insegna(t, 0xf7c600, 0xc8161d, "AuraPostale"),
        F::TrenoGas => insegna(t, 0xd9d6cd, 0xc4121b, "GAS GAS GAS"),
        F::TrenoGottardo => insegna(t, 0x8d5a3b, 0xf0dcc0, "Treno Gottardo"),
        F::LedAscona => led(t, "1 Ascona"),
        F::LedVallemaggia => led(t, "Vallemaggia"),
        F::LedBellinzona => led(t, "S20 Bellinzona"),
        F::LedZurigo => led(t, "IR46 Zürich"),
        F::Targa0 | F::Targa1 | F::Targa2 | F::Targa3 => {
            t.fondo(NERO);
            t.scheda(0.05, 0.05, l - 0.05, 0.95, 0.08, BIANCO);
            t.scheda(0.2, 0.25, 0.65, 0.75, 0.05, 0xd8141c);
            t.rett(0.385, 0.33, 0.465, 0.67, BIANCO);
            t.rett(0.27, 0.46, 0.58, 0.54, BIANCO);
            let s = match f {
                F::Targa0 => "TI 000 417",
                F::Targa1 => "TI 000 288",
                F::Targa2 => "TI 000 905",
                _ => "TI 000 046",
            };
            t.testo(s, 2.2, 0.5, 0.5, 0, NERO, 2.6, false);
        }
        F::Gelateria => insegna(t, 0xf2e2e4, 0xb8305c, "Gelateria del Molo"),
        F::Traghetti => insegna(t, 0x143a63, BIANCO, "Battelli · Biglietteria"),
        F::Funicolare => insegna(t, 0x9c1f24, 0xf0e2c0, "Locarno - Orselina"),
        F::Cardada => insegna(t, 0xb8202a, BIANCO, "Cardada"),
        F::Fanali => t.fondo(0x202020),
        F::Stelo => t.fondo(0x808080),
    }
}

/// Tutta la tavola in RGBA (sRGB).
pub fn tavola() -> Vec<u8> {
    let mut t = match (
        FontRef::try_from_slice(include_bytes!("../caratteri/InterDisplay-Bold.otf")),
        FontRef::try_from_slice(include_bytes!("../caratteri/LiberationSerif-Bold.ttf")),
    ) {
        (Ok(f), Ok(s)) => Tela {
            p: vec![128; LATO * LATO * 4],
            r: [0.0; 4],
            f,
            s,
        },
        _ => return vec![128; LATO * LATO * 4],
    };
    for f in Faccia::TUTTE {
        disegna(&mut t, *f);
    }
    for a in t.p.iter_mut().skip(3).step_by(4) {
        *a = 255;
    }
    t.p
}

pub const LIVELLI: u32 = 8;

/// I livelli ridotti, mediati nella luce vera.
pub fn livelli(base: Vec<u8>) -> Vec<Vec<u8>> {
    let lin: Vec<f32> = (0..256).map(|v| (v as f32 / 255.0).powf(2.2)).collect();
    let mut v = vec![base];
    for l in 1..LIVELLI as usize {
        let n = LATO >> l;
        let p = &v[l - 1];
        let mut q = vec![255u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                for c in 0..3 {
                    let s: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(i, j)| lin[p[((y * 2 + j) * n * 2 + x * 2 + i) * 4 + c] as usize])
                        .sum();
                    q[(y * n + x) * 4 + c] = ((s / 4.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
                }
            }
        }
        v.push(q);
    }
    v
}

/// Compressione BC1: per ogni quadretto i due colori estremi lungo la direzione in cui varia di più.
pub fn bc1(p: &[u8], n: usize) -> Vec<u8> {
    use rayon::prelude::*;
    let b = n / 4;
    let mut out = vec![0u8; b * b * 8];
    out.par_chunks_mut(b * 8)
        .enumerate()
        .for_each(|(by, riga)| {
            for bx in 0..b {
                let mut c = [[0f32; 3]; 16];
                for (k, q) in c.iter_mut().enumerate() {
                    let i = ((by * 4 + k / 4) * n + bx * 4 + k % 4) * 4;
                    *q = [p[i] as f32, p[i + 1] as f32, p[i + 2] as f32];
                }
                let m = [0, 1, 2].map(|j| c.iter().map(|q| q[j]).sum::<f32>() / 16.0);
                // direzione principale con poche iterazioni
                let mut d = [1.0f32, 1.0, 1.0];
                for _ in 0..5 {
                    let mut s = [0f32; 3];
                    for q in &c {
                        let e = [q[0] - m[0], q[1] - m[1], q[2] - m[2]];
                        let k = e[0] * d[0] + e[1] * d[1] + e[2] * d[2];
                        for j in 0..3 {
                            s[j] += e[j] * k;
                        }
                    }
                    let l = s.iter().map(|v| v.abs()).fold(1e-6, f32::max);
                    d = s.map(|v| v / l);
                }
                let k = |q: &[f32; 3]| q[0] * d[0] + q[1] * d[1] + q[2] * d[2];
                let (mut a, mut z) = (0, 0);
                for i in 1..16 {
                    if k(&c[i]) > k(&c[a]) {
                        a = i;
                    }
                    if k(&c[i]) < k(&c[z]) {
                        z = i;
                    }
                }
                let q565 = |q: &[f32; 3]| {
                    ((q[0] / 255.0 * 31.0 + 0.5) as u16) << 11
                        | ((q[1] / 255.0 * 63.0 + 0.5) as u16) << 5
                        | (q[2] / 255.0 * 31.0 + 0.5) as u16
                };
                let (mut c0, mut c1) = (q565(&c[a]), q565(&c[z]));
                if c0 < c1 {
                    std::mem::swap(&mut c0, &mut c1);
                }
                let apri = |v: u16| {
                    [
                        (v >> 11) as f32 * 255.0 / 31.0,
                        ((v >> 5) & 63) as f32 * 255.0 / 63.0,
                        (v & 31) as f32 * 255.0 / 31.0,
                    ]
                };
                let (e0, e1) = (apri(c0), apri(c1));
                let tav = [
                    e0,
                    e1,
                    [0, 1, 2].map(|j| (e0[j] * 2.0 + e1[j]) / 3.0),
                    [0, 1, 2].map(|j| (e0[j] + e1[j] * 2.0) / 3.0),
                ];
                let mut ind = 0u32;
                if c0 != c1 {
                    for (i, q) in c.iter().enumerate() {
                        let g = (0..4)
                            .min_by(|x, y| {
                                let e = |t: usize| {
                                    (0..3).map(|j| (tav[t][j] - q[j]).powi(2)).sum::<f32>()
                                };
                                e(*x).total_cmp(&e(*y))
                            })
                            .unwrap_or(0);
                        ind |= (g as u32) << (i * 2);
                    }
                }
                let o = &mut riga[bx * 8..bx * 8 + 8];
                o[..2].copy_from_slice(&c0.to_le_bytes());
                o[2..4].copy_from_slice(&c1.to_le_bytes());
                o[4..].copy_from_slice(&ind.to_le_bytes());
            }
        });
    out
}

#[cfg(test)]
mod prove {
    use super::*;

    /// Le larghezze scritte in `sg_forme` sono quelle del carattere vero.
    #[test]
    fn lettere_larghe_il_giusto() {
        let testo = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzàèéìòùôü'()-.";
        let mut t = Tela {
            p: vec![0; LATO * LATO * 4],
            r: [0.0, 0.0, 64.0, 64.0],
            f: FontRef::try_from_slice(include_bytes!("../caratteri/InterDisplay-Bold.otf"))
                .unwrap(),
            s: FontRef::try_from_slice(include_bytes!("../caratteri/LiberationSerif-Bold.ttf"))
                .unwrap(),
        };
        let vere: Vec<(char, usize)> = testo
            .chars()
            .skip(1)
            .map(|c| {
                let l = t.testo(
                    &c.to_string(),
                    0.0,
                    0.5,
                    MAIUSCOLA / 64.0,
                    -1,
                    BIANCO,
                    9.0,
                    false,
                );
                (c, (l * RIGA_LETTERE as f32).round() as usize)
            })
            .collect();
        assert_eq!(LETTERE, vere);
    }

    #[test]
    fn ogni_figura_e_disegnata() {
        let t = tavola();
        for f in Faccia::TUTTE {
            if matches!(f, Faccia::Fanali | Faccia::Stelo) {
                continue;
            }
            let [x, y, l, a] = f.riquadro();
            let mut colori = std::collections::HashSet::new();
            for j in 0..a {
                for i in 0..l {
                    let k = ((y + j) * LATO + x + i) * 4;
                    colori.insert([t[k], t[k + 1], t[k + 2]]);
                }
            }
            assert!(colori.len() > 1, "{f:?}: {} colori", colori.len());
        }
        let b = bc1(&t, LATO);
        assert_eq!(b.len(), LATO * LATO / 2);
        // in sviluppo la tavola si può guardare
        if let Ok(p) = std::env::var("SG_TAVOLA") {
            std::fs::write(p, &t).unwrap();
        }
        // il rosso dello stop resta rosso dopo la compressione
        let i = (20 / 4 * (LATO / 4) + 96 / 4) * 8;
        let c = u16::from_le_bytes([b[i], b[i + 1]]);
        assert!(c >> 11 > 20 && (c >> 5) & 63 < 12, "{c:x}");
    }
}
