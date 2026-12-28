//! Segni neri delle gomme: dove metterne uno nuovo (il disegno sta altrove).

use crate::matematica::{atan2, cos, hypot, sin};
use crate::veicolo::Veicolo;

/// Un rettangolo di gomma sull'asfalto (16 x 36 cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segno {
    pub posizione: [f64; 3],
    pub angolo: f64,
}

/// Una ruota dietro per la moto, due per la macchina: di ognuna si ricorda l'ultimo segno.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SegniGomme {
    ultimi: [Option<[f64; 3]>; 2],
}

/// Distanza tra due segni.
const OGNI: f64 = 0.3;

impl SegniGomme {
    /// Da chiamare dopo ogni passo; `nuovo` riceve i segni da aggiungere.
    pub fn aggiorna(&mut self, m: &Veicolo, mut nuovo: impl FnMut(Segno)) {
        if !m.sgomma() {
            self.ultimi = [None; 2];
            return;
        }
        let meta = m.scheda.carreggiata / 2.0;
        let auto = meta > 0.0;
        let avanti = [-sin(m.angolo), -cos(m.angolo)];
        // la moto di traverso ha la ruota dietro spostata, la macchina no (il suo angolo è già quello del muso)
        let angolo = if auto {
            m.angolo
        } else {
            m.angolo + m.derapata
        };
        let asse = [-sin(angolo), -cos(angolo)];
        let indietro = m.scheda.passo / 2.0;
        for (i, lato) in [-meta, meta].into_iter().enumerate() {
            if i == 1 && !auto {
                break;
            }
            let qui = [
                m.x - asse[0] * indietro + avanti[1] * lato,
                m.y,
                m.z - asse[1] * indietro - avanti[0] * lato,
            ];
            self.ruota(i, qui, angolo, &mut nuovo);
        }
    }

    fn ruota(&mut self, i: usize, qui: [f64; 3], mut angolo: f64, nuovo: &mut impl FnMut(Segno)) {
        if let Some(prima) = self.ultimi[i] {
            let distanza = hypot(prima[0] - qui[0], prima[2] - qui[2]);
            if distanza < OGNI {
                return;
            }
            // tanta strada in un passo: si riempie il buco, la riga resta continua
            let pezzi = (distanza / OGNI).floor().min(15.0) as u32;
            angolo = atan2(prima[0] - qui[0], prima[2] - qui[2]);
            for k in 1..pezzi {
                let t = f64::from(k) / f64::from(pezzi);
                let posizione = std::array::from_fn(|a| prima[a] + (qui[a] - prima[a]) * t);
                nuovo(Segno { posizione, angolo });
            }
        }
        self.ultimi[i] = Some(qui);
        nuovo(Segno {
            posizione: qui,
            angolo,
        });
    }
}
