//! Cosa succede al pilota dopo una caduta.
//! - piano (meno di 30 km/h): ci si rialza
//! - forte (30-75 km/h): la vista si annebbia e si riprende in circa 20 secondi
//! - molto forte (da 75 km/h): morto, schermo nero e si riparte dalla strada

use crate::veicolo::{Motivo, Veicolo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gravita {
    Leggera,
    Ferito,
    Morto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Danni {
    /// 0 = vista pulita, 1 = annebbiata al massimo.
    pub annebbiamento: f64,
    pub morto: bool,
    pub tempo_morte: f64,
    /// Da mostrare al centro dello schermo finché si è a terra: motivo, km/h, gravità.
    pub messaggio: Option<(Motivo, f64, Gravita)>,
}

impl Danni {
    /// Da chiamare dopo ogni passo del veicolo.
    pub fn aggiorna(&mut self, m: &mut Veicolo, dt: f64) {
        if m.nuova_caduta {
            m.nuova_caduta = false;
            let kmh = m.velocita_urto;
            let gravita = if kmh >= 75.0 {
                self.morto = true;
                self.tempo_morte = 4.0;
                m.caduta = 4.0; // resta a terra finché lo schermo è nero
                Gravita::Morto
            } else if kmh >= 30.0 {
                self.annebbiamento = (self.annebbiamento + (kmh - 20.0) / 55.0).min(1.0);
                Gravita::Ferito
            } else {
                Gravita::Leggera
            };
            self.messaggio = m.motivo_caduta.map(|motivo| (motivo, kmh, gravita));
        }
        if m.caduta <= 0.0 && !self.morto {
            self.messaggio = None;
        }
        if self.morto {
            self.tempo_morte -= dt;
            if self.tempo_morte <= 0.0 {
                self.morto = false;
                self.annebbiamento = 0.0;
                self.messaggio = None;
            }
        } else {
            self.annebbiamento = (self.annebbiamento - dt * 0.05).max(0.0);
        }
    }
    /// Quanto è coperto lo schermo (0-1): nero se morto, rosso ai bordi se ferito.
    pub fn velo(&self) -> f64 {
        if self.morto {
            0.92
        } else {
            self.annebbiamento * 0.8
        }
    }
    /// Sfocatura in pixel (come il filtro della versione JavaScript).
    pub fn sfocatura(&self) -> f64 {
        if self.morto {
            0.0
        } else {
            self.annebbiamento * 6.0
        }
    }
}
