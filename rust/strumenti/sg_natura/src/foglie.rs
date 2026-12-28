//! La singola foglia: contorno, nervature, colore. Tutto calcolato, niente fotografie.
//! Coordinate: `u` da −1 a 1 di traverso, `v` da 0 (picciolo) a 1 (punta).

use glam::Vec3;
use sg_forme::caso::Caso;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    /// Lanceolata, seghettata: castagno.
    Castagno,
    Ovale,
    /// Quasi un triangolo, a denti: betulla.
    Betulla,
    /// A cuore: tiglio, nocciolo.
    Cuore,
    /// A cinque lobi: platano.
    Lobata,
    /// Stretta e lucida: alloro, oleandro.
    Lancia,
    /// Fogliolina ovale liscia: robinia, siepe.
    Fogliolina,
    Ago,
    /// Petalo.
    Petalo,
}

fn segno(x: f32) -> f32 {
    (x.fract() + 1.0).fract()
}

/// Mezza larghezza della foglia a `v` (1 = massima).
fn profilo(t: Tipo, v: f32) -> f32 {
    let pi = std::f32::consts::PI;
    match t {
        Tipo::Castagno => {
            let base = (pi * v.powf(0.92)).sin().max(0.0).powf(0.72);
            let dente = segno(v * 17.0);
            base * (0.90 + 0.13 * dente)
        }
        Tipo::Ovale => {
            (pi * v.powf(0.86)).sin().max(0.0).powf(0.62) * (0.97 + 0.03 * (v * 40.0).sin())
        }
        Tipo::Betulla => {
            let b = if v < 0.28 {
                (v / 0.28).powf(0.55)
            } else {
                (1.0 - (v - 0.28) / 0.72).max(0.0).powf(0.86)
            };
            b * (0.88 + 0.16 * segno(v * 13.0))
        }
        Tipo::Cuore => {
            let b = if v < 0.3 {
                (0.62 + 0.38 * (v / 0.3)).powf(0.8)
            } else {
                (1.0 - ((v - 0.3) / 0.7).powf(1.55)).max(0.0)
            };
            b * (0.93 + 0.08 * segno(v * 21.0))
        }
        Tipo::Lancia => (pi * v.powf(0.95)).sin().max(0.0).powf(0.8),
        Tipo::Fogliolina => (pi * v.powf(0.9)).sin().max(0.0).powf(0.45),
        Tipo::Ago => {
            if v < 0.9 {
                1.0
            } else {
                (1.0 - v) / 0.1
            }
        }
        Tipo::Petalo => (pi * (0.12 + 0.85 * v)).sin().max(0.0).powf(0.6),
        Tipo::Lobata => 1.0,
    }
}

/// Il punto sta sulla foglia? Ritorna (quanto è vicino a una nervatura 0-1, vicinanza al bordo 0-1).
pub fn dentro(t: Tipo, u: f32, v: f32) -> Option<(f32, f32)> {
    if !(0.0..=1.0).contains(&v) {
        return None;
    }
    if t == Tipo::Lobata {
        // polare attorno all'attacco: cinque punte con denti radi
        let (x, y) = (u, (v - 0.22) * 2.05);
        let r = x.hypot(y);
        let a = x.atan2(y);
        let mut massimo: f32 = 0.0;
        let mut nerva: f32 = 0.0;
        for (dir, lunga) in [
            (0.0f32, 1.60f32),
            (0.82, 1.22),
            (-0.82, 1.22),
            (1.62, 0.92),
            (-1.62, 0.92),
        ] {
            let d = (a - dir).abs();
            // ogni lobo: largo alla base, appuntito
            let lobo = lunga * (1.0 - (d / 0.74).min(1.0).powf(1.15));
            let dente =
                0.10 * (1.0 - (segno(r * 3.4) * 2.0 - 1.0).abs()) * (1.0 - (d / 0.5).min(1.0));
            massimo = massimo.max(lobo + dente);
            nerva = nerva.max(1.0 - ((r * (a - dir).sin()).abs() / 0.035).min(1.0));
            // nervature laterali
            let fil = (r * 5.0 - d * 7.0).fract().abs();
            if d < 0.45 {
                nerva = nerva.max(0.45 * (1.0 - (fil / 0.10).min(1.0)));
            }
        }
        massimo = massimo.max(0.74 - 0.25 * (a.abs() / std::f32::consts::PI).powi(3));
        return (r < massimo).then(|| (nerva, (r / massimo).powi(4)));
    }
    let w = profilo(t, v);
    if u.abs() > w || w <= 0.0 {
        return None;
    }
    if t == Tipo::Cuore && v < 0.10 && u.abs() < 0.30 * (1.0 - v / 0.10) {
        return None;
    }
    let quante = match t {
        Tipo::Castagno => 17.0,
        Tipo::Ovale => 8.0,
        Tipo::Betulla | Tipo::Cuore => 7.0,
        _ => 0.0,
    };
    let mezzo = 1.0 - (u.abs() / 0.07).min(1.0);
    let mut nerva = mezzo;
    if quante > 0.0 {
        let k = segno((v - u.abs() * 0.24) * quante);
        let d = (k - 0.5).abs() * 2.0;
        nerva = nerva.max(0.55 * ((d - 0.80) / 0.20).max(0.0));
    }
    Some((nerva, (u.abs() / w).powi(5)))
}

/// Colore di una foglia intera: variazione da foglia a foglia.
#[derive(Clone, Copy, Debug)]
pub struct Tinta {
    pub base: Vec3,
    /// Nervature: quanto più chiare.
    pub nerva: f32,
    /// Parte secca (bordi e macchie) 0-1.
    pub secca: f32,
    pub seme: f32,
    pub passa: f32,
}

impl Tinta {
    pub fn nuova(base: [f32; 3], passa: f32, c: &mut Caso) -> Self {
        let l = c.tra(0.74, 1.30);
        let caldo = c.tra(-1.0, 1.0);
        let b = Vec3::from(base)
            * l
            * Vec3::new(1.0 + 0.16 * caldo, 1.0 + 0.02 * caldo, 1.0 - 0.18 * caldo);
        Self {
            base: b,
            nerva: 0.55,
            secca: if c.capita(0.06) { c.tra(0.2, 0.8) } else { 0.0 },
            seme: c.uno() * 100.0,
            passa,
        }
    }
    /// Colore nel punto; `rovescio` = si vede il lato sotto, più chiaro e grigio.
    pub fn qui(&self, u: f32, v: f32, nerva: f32, bordo: f32, rovescio: bool) -> (Vec3, f32) {
        let onda = ((u * 7.0 + self.seme).sin() * (v * 11.0 + self.seme * 1.7).sin()) * 0.08;
        let mut c = self.base * (1.0 + onda + 0.12 * (v - 0.5));
        let chiara = self.base * Vec3::new(1.9, 1.55, 1.7) + Vec3::splat(0.006);
        c = c.lerp(chiara, nerva * self.nerva);
        if self.secca > 0.0 {
            let s = (self.secca * bordo * 1.4 + (onda * 6.0 - 0.25).max(0.0) * self.secca)
                .clamp(0.0, 1.0);
            c = c.lerp(Vec3::new(0.105, 0.062, 0.022), s);
        }
        if rovescio {
            let g = c.dot(Vec3::new(0.3, 0.6, 0.1));
            c = c.lerp(Vec3::new(g * 1.0, g * 1.12, g * 0.75), 0.4) * 1.35;
        }
        (c, self.passa * (1.0 - 0.6 * nerva))
    }
}
