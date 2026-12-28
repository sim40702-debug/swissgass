//! Piccole funzioni comuni. Le trigonometriche vengono da `libm`, così il risultato è lo stesso su ogni sistema.

pub use libm::{atan, atan2, cos, hypot, pow, sin, tan};

/// Durata di un fotogramma della versione JavaScript a 60 FPS: gli smorzamenti sono tarati su questa.
pub const FOTOGRAMMA: f64 = 1.0 / 60.0;

/// Quanta parte della distanza si recupera in `dt` secondi, se a 60 FPS se ne recupera `parte` a ogni fotogramma.
/// Con `dt` = 1/60 vale esattamente `parte`; due passi da 1/120 insieme danno lo stesso risultato.
pub fn per_fotogramma(parte: f64, dt: f64) -> f64 {
    1.0 - resto(parte, dt)
}

/// Quanta parte RESTA dopo `dt` secondi, se a 60 FPS a ogni fotogramma se ne perde `parte`.
pub fn resto(parte: f64, dt: f64) -> f64 {
    pow((1.0 - parte).max(0.0), dt * 60.0)
}

/// Come `Math.min(1, dt * velocita)` di moto.js, ma indipendente dalla lunghezza del passo.
pub fn smorza(velocita: f64, dt: f64) -> f64 {
    per_fotogramma((velocita * FOTOGRAMMA).min(1.0), dt)
}

/// Una grandezza che a ogni fotogramma diventa `resta * v + aggiunta` (spinta e smorzamento insieme), portata avanti di
/// `dt` secondi: dopo un fotogramma intero il risultato è lo stesso, in quanti passi lo si divida non conta.
pub fn passo_lineare(v: f64, resta: f64, aggiunta: f64, dt: f64) -> f64 {
    let persa = 1.0 - resta;
    let r = resto(persa, dt);
    let quota = if persa.abs() < 1e-9 {
        dt * 60.0
    } else {
        (1.0 - r) / persa
    };
    r * v + aggiunta * quota
}

/// `v` insegue una meta che si muove da `prima` ad `adesso`, recuperando `parte` della distanza a ogni fotogramma.
/// Con meta ferma è uguale a `v += (meta - v) * per_fotogramma(parte, dt)`; su una meta che corre resta indietro
/// esattamente quanto a 60 FPS (con passi più corti il ritardo cambierebbe).
pub fn insegui(v: f64, prima: f64, adesso: f64, parte: f64, dt: f64) -> f64 {
    let r = resto(parte, dt);
    let ritardo = (1.0 - parte) * (1.0 - r) / (parte * dt * 60.0);
    adesso - r * (prima - v) - (adesso - prima) * ritardo
}

/// Spostamento di un passo con la velocità appena aggiornata. Moto.js fa `x += v * dt` con la velocità di FINE
/// fotogramma: con passi più corti si arriverebbe un po' meno lontano, e un'impennata in bilico andrebbe diversamente.
/// Qui si aggiunge la parte che manca; a 1/60 s non cambia niente.
pub fn sposta(v_prima: f64, v: f64, dt: f64) -> f64 {
    v * dt + (v - v_prima) * (FOTOGRAMMA - dt) / 2.0
}

/// `Math.sign`: a differenza di `f64::signum`, zero resta zero.
pub fn segno(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// `v` avvicinato a `meta` di al massimo `passo`.
pub fn avvicina(v: f64, meta: f64, passo: f64) -> f64 {
    v + (meta - v).clamp(-passo, passo)
}

/// Lo stesso angolo tra -π e π.
pub fn normale(mut angolo: f64) -> f64 {
    use std::f64::consts::PI;
    if !angolo.is_finite() {
        return 0.0;
    }
    while angolo > PI {
        angolo -= PI * 2.0;
    }
    while angolo < -PI {
        angolo += PI * 2.0;
    }
    angolo
}

/// Numeri a caso con seme (mulberry32), lo stesso generatore usato per registrare le tracce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Casuale(u32);

impl Casuale {
    pub fn new(seme: u32) -> Self {
        Self(seme)
    }
    /// Da 0 (compreso) a 1 (escluso).
    pub fn prossimo(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn due_mezzi_passi_come_uno_intero() {
        for parte in [0.02, 0.1, 0.3, 2.0 / 3.0] {
            assert!((per_fotogramma(parte, FOTOGRAMMA) - parte).abs() < 1e-15);
            let mezzo = resto(parte, FOTOGRAMMA / 2.0);
            assert!((mezzo * mezzo - (1.0 - parte)).abs() < 1e-15);
        }
    }

    #[test]
    fn due_passi_lineari_come_uno() {
        for (resta, aggiunta) in [(1.0 / 3.0, -0.18), (1.0, 0.05), (0.96, 0.1)] {
            let intero = passo_lineare(1.7, resta, aggiunta, FOTOGRAMMA);
            assert!((intero - (resta * 1.7 + aggiunta)).abs() < 1e-14);
            let mezzo = passo_lineare(1.7, resta, aggiunta, FOTOGRAMMA / 2.0);
            let due = passo_lineare(mezzo, resta, aggiunta, FOTOGRAMMA / 2.0);
            assert!((due - intero).abs() < 1e-14);
        }
    }

    #[test]
    fn inseguimento_uguale_a_60_e_120() {
        let guida = |parti: u32| {
            let dt = FOTOGRAMMA / f64::from(parti);
            let (mut v, mut meta) = (0.0, 0.0);
            for _ in 0..200 * parti {
                let prima = meta;
                meta += 4.0 * dt;
                v = insegui(v, prima, meta, 0.2, dt);
            }
            meta - v
        };
        assert!((guida(1) - guida(2)).abs() < 1e-12);
    }

    #[test]
    fn segno_come_javascript() {
        assert_eq!((segno(0.0), segno(-3.0), segno(2.0)), (0.0, -1.0, 1.0));
    }
}
