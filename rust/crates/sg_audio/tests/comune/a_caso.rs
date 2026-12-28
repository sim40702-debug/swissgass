//! Una partita a caso che attraversa tutto lo spazio degli stati, con cambi bruschi e valori non validi.

use sg_audio::{Ambiente, EventoSuono, Sorgente, StatoSuono, TipoClic, TipoTraffico, Vista};
use sg_dati::formato::Superficie;
use sg_fisica::ORDINE;

/// Numeri a caso con seme (xorshift).
pub struct Dadi(u64);

impl Dadi {
    pub fn new(seme: u64) -> Self {
        Self(seme.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn u(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn tra(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.u()
    }
    pub fn capita(&mut self, probabilita: f32) -> bool {
        self.u() < probabilita
    }
    fn scelta(&mut self, n: usize) -> usize {
        ((self.u() * n as f32) as usize).min(n - 1)
    }
    /// Spesso zero o uno, a volte in mezzo.
    fn quota(&mut self) -> f32 {
        match self.scelta(4) {
            0 | 1 => 0.0,
            2 => 1.0,
            _ => self.u(),
        }
    }
}

pub struct Partita {
    d: Dadi,
    s: StatoSuono,
    /// Con quanta frequenza arrivano urti e altri eventi.
    eventi: f32,
}

const FONDI: [Superficie; 9] = [
    Superficie::Asfalto,
    Superficie::Marciapiede,
    Superficie::Lastre,
    Superficie::Porfido,
    Superficie::Legno,
    Superficie::Ciottoli,
    Superficie::Ghiaia,
    Superficie::Massicciata,
    Superficie::Prato,
];

impl Partita {
    pub fn new(seme: u64, eventi: f32) -> Self {
        Self {
            d: Dadi::new(seme),
            s: StatoSuono::default(),
            eventi,
        }
    }

    pub fn prossimo(&mut self) -> StatoSuono {
        let d = &mut self.d;
        let s = &mut self.s;
        s.eventi = Default::default();
        if d.capita(0.004) {
            s.veicolo = ORDINE[d.scelta(8)];
        }
        if d.capita(0.004) {
            s.motore_acceso = !d.capita(0.25);
        }
        let scheda = s.veicolo.scheda();
        if d.capita(0.05) {
            s.gas = d.quota();
        }
        // giri a scatti e a rampe, anche oltre il limitatore
        let limite = scheda.limitatore as f32 * 1.05;
        s.giri = if d.capita(0.01) {
            d.tra(0.0, limite)
        } else {
            (s.giri + d.tra(-250.0, 250.0) + (s.gas - 0.4) * 180.0).clamp(0.0, limite)
        };
        if d.capita(0.02) {
            s.marcia = 1 + d.scelta(6) as u8;
        }
        s.cambio_in_corso = d.capita(0.05);
        s.velocita = if d.capita(0.005) {
            d.tra(-5.0, 90.0)
        } else {
            (s.velocita + d.tra(-0.5, 0.52)).clamp(-5.0, 95.0)
        };
        if d.capita(0.03) {
            s.in_aria = d.capita(0.3);
            s.impennata = if d.capita(0.5) { d.tra(-0.5, 1.2) } else { 0.0 };
            s.slitta_davanti = d.quota();
            s.slitta_dietro = d.quota();
        }
        if d.capita(0.01) {
            s.caduto = d.capita(0.3);
            s.strisciata = if s.caduto { d.u() } else { 0.0 };
            s.superficie = FONDI[d.scelta(9)];
            s.bagnato = d.quota();
        }
        if d.capita(0.008) {
            s.vista = if d.capita(0.5) {
                Vista::Casco
            } else {
                Vista::Esterna
            };
            s.in_galleria = d.capita(0.3);
            s.muri_vicini = d.quota();
            s.pioggia = d.quota();
            s.vento = d.quota();
        }
        if d.capita(0.005) {
            s.fiume = d.quota();
            s.lago = d.quota();
            s.campane = d.quota();
            s.treno = d.quota();
            s.ambiente = Ambiente {
                citta: d.quota(),
                bosco: d.quota(),
                notte: d.quota(),
            };
        }
        s.pausa = if d.capita(0.01) {
            d.capita(0.2)
        } else {
            s.pausa
        };
        for (i, posto) in s.traffico.iter_mut().enumerate() {
            if d.capita(0.01) {
                *posto = d.capita(0.6).then(|| Sorgente {
                    id: d.scelta(20) as u32 + 100 * i as u32,
                    tipo: [
                        TipoTraffico::Auto,
                        TipoTraffico::Moto,
                        TipoTraffico::Pesante,
                        TipoTraffico::Treno,
                    ][d.scelta(4)],
                    x: d.tra(-60.0, 60.0),
                    z: d.tra(-120.0, 120.0),
                    vx: d.tra(-5.0, 5.0),
                    vz: d.tra(-60.0, 60.0),
                    velocita: d.tra(0.0, 50.0),
                });
            }
            if let Some(t) = posto {
                t.x += t.vx / 60.0;
                t.z += t.vz / 60.0;
            }
        }
        if d.capita(self.eventi) {
            let forza = d.u();
            s.eventi.aggiungi(match d.scelta(8) {
                0 => EventoSuono::Urto { forza },
                1 => EventoSuono::Caduta { forza },
                2 => EventoSuono::Atterraggio { forza },
                3 => EventoSuono::Rintocco { forza },
                4 => EventoSuono::Clic(TipoClic::Passa),
                5 => EventoSuono::Clic(TipoClic::Conferma),
                6 => EventoSuono::Clic(TipoClic::Indietro),
                _ => EventoSuono::Clic(TipoClic::Errore),
            });
        }
        let mut dato = *s;
        // ogni tanto il gioco sbaglia: il suono non deve accorgersene
        if d.capita(0.002) {
            dato.giri = f32::NAN;
            dato.velocita = f32::INFINITY;
            dato.gas = f32::NAN;
            dato.pioggia = -4.0;
            dato.impennata = f32::NEG_INFINITY;
        }
        dato
    }
}
