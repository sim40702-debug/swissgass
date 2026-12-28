//! La voce della 0.18.0: `anteprima/src/audio.js` rifatto nodo per nodo.
//!
//! ```text
//! sawtooth (scoppi) ─────────┐
//! square (scoppi/2) ─ ×0,35 ─┴─ lowpass (500 + gas·1500 + cilindri·200) ─ volume (0,05 + gas·0,09) ─ uscita
//! rumore ─ bandpass (180-440 Hz, Q 1,2) ─ inviluppo di 9 centesimi ─ uscita          (un colpo di scoppiettio)
//! ```

use crate::base::{BLOCCO, Caso, Pezzo, Tempi};
use crate::nodi::{Biquad, Onda, Oscillatore, Parametro, Tabelle};
use crate::regia::Colpo;

/// Ogni quanti campioni si riaccorda il filtro (Chromium lo fa a ogni campione; la differenza è sotto i -90 dB).
const RIACCORDA: usize = 8;

#[derive(Clone, Debug)]
pub(crate) struct VoceOggi {
    dt: f64,
    sega: Tabelle,
    quadra: Tabelle,
    principale: Oscillatore,
    rombo: Oscillatore,
    nota_principale: Parametro,
    nota_rombo: Parametro,
    taglio: Parametro,
    volume: Parametro,
    filtro: Biquad,
}

impl VoceOggi {
    pub fn new(t: &Tempi) -> Self {
        let dt = 1.0 / f64::from(t.fc);
        Self {
            dt,
            sega: Tabelle::new(Onda::DenteDiSega, f64::from(t.fc)),
            quadra: Tabelle::new(Onda::Quadra, f64::from(t.fc)),
            principale: Oscillatore::default(),
            rombo: Oscillatore::default(),
            nota_principale: Parametro::new(440.0, 0.03, dt),
            nota_rombo: Parametro::new(440.0, 0.03, dt),
            taglio: Parametro::new(900.0, 0.05, dt),
            volume: Parametro::new(0.0, 0.05, dt),
            filtro: Biquad::default(),
        }
    }

    /// `aggiornaSuono`: le mete dei parametri per questo fotogramma.
    pub fn imposta(&mut self, giri: f64, gas: f64, cilindri: f64, suona: bool) {
        let scoppi = giri / 60.0 * (cilindri / 2.0);
        self.nota_principale.meta = scoppi.max(20.0);
        self.nota_rombo.meta = (scoppi / 2.0).max(10.0);
        self.taglio.meta = 500.0 + gas * 1500.0 + cilindri * 200.0;
        self.volume.meta = if suona { 0.05 + gas * 0.09 } else { 0.0 };
    }

    /// Scrive un blocco; in `fasi` lascia la fase del dente di sega, per chi vuole andare a tempo con lui.
    pub fn rendi(&mut self, uscita: &mut Pezzo, fasi: &mut Pezzo) {
        for i in 0..BLOCCO {
            fasi[i] = self.principale.fase as f32;
            let sega = self
                .principale
                .avanti(&self.sega, self.nota_principale.avanti(), self.dt);
            let quadra = self
                .rombo
                .avanti(&self.quadra, self.nota_rombo.avanti(), self.dt);
            let taglio = self.taglio.avanti();
            if i % RIACCORDA == 0 {
                self.filtro.passa_basso(taglio, 1.0, self.dt);
            }
            let y = self
                .filtro
                .passa(f64::from(sega) + 0.35 * f64::from(quadra));
            uscita[i] = (y * self.volume.avanti()) as f32;
        }
    }
}

/// Un colpo di scoppiettio che sta suonando o sta per farlo.
#[derive(Clone, Copy, Debug)]
struct ColpoVivo {
    /// Campioni passati dalla partenza (negativi: deve ancora partire).
    t: f64,
    forza: f64,
    inizio: f64,
    filtro: Biquad,
}

/// Gli scoppiettii di `audio.js`.
#[derive(Clone, Debug)]
pub(crate) struct ColpiOggi {
    fc: f64,
    /// Un secondo di rumore bianco, sempre lo stesso.
    rumore: Vec<f32>,
    vivi: [Option<ColpoVivo>; 16],
}

impl ColpiOggi {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        let mut caso = Caso::new(seme);
        Self {
            fc: f64::from(t.fc),
            rumore: (0..t.fc as usize)
                .map(|_| (caso.unita() * 2.0 - 1.0) as f32)
                .collect(),
            vivi: [None; 16],
        }
    }

    pub fn aggiungi(&mut self, c: &Colpo) {
        if let Some(posto) = self.vivi.iter_mut().find(|v| v.is_none()) {
            let mut filtro = Biquad::default();
            filtro.passa_banda(c.nota, 1.2, 1.0 / self.fc);
            *posto = Some(ColpoVivo {
                t: -c.ritardo * self.fc,
                forza: c.forza,
                inizio: c.inizio * self.fc,
                filtro,
            });
        }
    }

    /// Somma gli scoppi al blocco.
    pub fn rendi(&mut self, uscita: &mut Pezzo) {
        let (salita, fine, coda) = (0.004 * self.fc, 0.09 * self.fc, 0.12 * self.fc);
        for posto in &mut self.vivi {
            let Some(c) = posto else { continue };
            for y in uscita.iter_mut() {
                if c.t >= 0.0 && c.t < coda {
                    let dove = c.inizio + c.t;
                    let i = dove as usize;
                    let f = (dove - i as f64) as f32;
                    let n = self.rumore.len();
                    let (a, b) = (self.rumore[i % n], self.rumore[(i + 1) % n]);
                    let massimo = 0.9 * c.forza;
                    let forte = if c.t < salita {
                        massimo * c.t / salita
                    } else {
                        massimo
                            * (0.001 / massimo).powf(((c.t - salita) / (fine - salita)).min(1.0))
                    };
                    *y += (c.filtro.passa(f64::from(a + (b - a) * f)) * forte) as f32;
                }
                c.t += 1.0;
            }
            if c.t >= coda {
                *posto = None;
            }
        }
    }
}
