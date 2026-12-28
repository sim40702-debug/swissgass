//! Dove disegnare ogni parte del veicolo.

use crate::matematica::{cos, sin};
use crate::volo::Volo;

/// Posizione e inclinazione delle parti mobili. Gli angoli sono radianti.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Posa {
    /// Origine del modello: a terra, a metà tra le ruote.
    pub posizione: [f64; 3],
    /// Rotazioni x (beccheggio), y (direzione), z (piega) nell'ordine YXZ: vedi [`Posa::quaternione`].
    pub rotazione: [f64; 3],
    /// Quanto sono girate le ruote attorno al loro perno (asse x del modello).
    pub ruota_davanti: f64,
    pub ruota_dietro: f64,
    /// Manubrio (moto) o ruote davanti (macchina), attorno all'asse verticale, positivo a sinistra.
    pub sterzo: f64,
    /// Il pilota staccato dalla moto: posizione del bacino nel mondo e rotazioni x, y, z nell'ordine XYZ.
    /// `None` = seduto al suo posto ([`crate::Scheda::posto_pilota`]).
    pub pilota: Option<([f64; 3], [f64; 3])>,
}

fn tra(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn tra3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [tra(a[0], b[0], t), tra(a[1], b[1], t), tra(a[2], b[2], t)]
}

impl Posa {
    /// Posa intermedia: `t` = 0 questa, 1 `dopo`. Gli angoli crescono senza salti, quindi basta la via dritta.
    pub fn verso(&self, dopo: &Self, t: f64) -> Self {
        Self {
            posizione: tra3(self.posizione, dopo.posizione, t),
            rotazione: tra3(self.rotazione, dopo.rotazione, t),
            ruota_davanti: tra(self.ruota_davanti, dopo.ruota_davanti, t),
            ruota_dietro: tra(self.ruota_dietro, dopo.ruota_dietro, t),
            sterzo: tra(self.sterzo, dopo.sterzo, t),
            pilota: match (self.pilota, dopo.pilota) {
                (Some(a), Some(b)) => Some((tra3(a.0, b.0, t), tra3(a.1, b.1, t))),
                (_, b) => b,
            },
        }
    }
    /// Rotazione del telaio come quaternione (x, y, z, w).
    pub fn quaternione(&self) -> [f64; 4] {
        quaternione_yxz(self.rotazione)
    }
    pub(crate) fn metti_pilota(&mut self, volo: Option<&Volo>) {
        self.pilota = volo.map(|v| (v.posizione, v.rotazione));
    }
}

fn mezzi([x, y, z]: [f64; 3]) -> [f64; 6] {
    [
        cos(x / 2.0),
        sin(x / 2.0),
        cos(y / 2.0),
        sin(y / 2.0),
        cos(z / 2.0),
        sin(z / 2.0),
    ]
}

/// Quaternione (x, y, z, w) da rotazioni nell'ordine YXZ (telaio).
pub fn quaternione_yxz(r: [f64; 3]) -> [f64; 4] {
    let [cx, sx, cy, sy, cz, sz] = mezzi(r);
    [
        sx * cy * cz + cx * sy * sz,
        cx * sy * cz - sx * cy * sz,
        cx * cy * sz - sx * sy * cz,
        cx * cy * cz + sx * sy * sz,
    ]
}

/// Quaternione (x, y, z, w) da rotazioni nell'ordine XYZ (pilota in volo).
pub fn quaternione_xyz(r: [f64; 3]) -> [f64; 4] {
    let [cx, sx, cy, sy, cz, sz] = mezzi(r);
    [
        sx * cy * cz + cx * sy * sz,
        cx * sy * cz - sx * cy * sz,
        cx * cy * sz + sx * sy * cz,
        cx * cy * cz - sx * sy * sz,
    ]
}
