//! La parte del suono che gira con il gioco, a ogni fotogramma: decide il "mem-mem-mem" in impennata e gli
//! scoppiettii in rilascio, con le stesse regole di `audio.js`.
//!
//! Sta qui e non nel filo del suono perché gli scoppi accendono anche le fiammate: devono funzionare pure senza scheda
//! audio e con il volume a zero.

use crate::base::Caso;
use crate::stato::StatoSuono;

/// Uno scoppio dallo scarico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colpo {
    /// Tra quanti secondi.
    pub ritardo: f64,
    pub forza: f64,
    /// Centro del filtro (Hz).
    pub nota: f64,
    /// Da che punto del secondo di rumore si comincia a leggere.
    pub inizio: f64,
}

/// Un fotogramma pronto per la sintesi: `stato.giri` e `stato.gas` comprendono già i colpetti di gas in impennata.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fotogramma {
    pub stato: StatoSuono,
    pub colpi: [Option<Colpo>; 7],
}

impl Fotogramma {
    /// Lo stesso momento senza le cose già successe: serve quando si riapre la scheda audio.
    pub fn senza_eventi(mut self) -> Self {
        self.stato.eventi = Default::default();
        self.colpi = [None; 7];
        self
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Regia {
    caso: Caso,
    ora: f64,
    fase_colpetti: f64,
    gas_aperto: bool,
    /// Quando parte ogni scoppio (secondi di [`Self::ora`]).
    momenti: [f64; 16],
}

/// Quanto dura la fiammata di uno scoppio.
const FIAMMATA: f64 = 0.07;

impl Regia {
    pub fn new(seme: u32) -> Self {
        let mut caso = Caso::new(seme);
        // i primi 48 000 numeri sono il secondo di rumore: vedi `Sintesi`
        caso.salta(48_000);
        Self {
            caso,
            ora: 0.0,
            fase_colpetti: 0.0,
            gas_aperto: false,
            momenti: [f64::NEG_INFINITY; 16],
        }
    }

    /// `dt`: secondi dal fotogramma prima.
    pub fn fotogramma(&mut self, stato: &StatoSuono, dt: f64) -> Fotogramma {
        let mut stato = stato.pulito();
        let scheda = stato.veicolo.scheda();
        self.ora += dt.max(0.0);
        let passato = dt.clamp(0.0, 0.1);
        let (giri_veri, gas_vero) = (f64::from(stato.giri), f64::from(stato.gas));

        // il pilota tiene su la moto a colpetti di gas: giri e volume salgono e scendono circa 3 volte al secondo
        let impennata = f64::from(stato.impennata);
        if scheda.cilindri == 1 && impennata > 0.12 && gas_vero > 0.3 && !stato.caduto {
            self.fase_colpetti = (self.fase_colpetti + passato * 3.3).fract();
            let onda = (self.fase_colpetti * std::f64::consts::TAU).sin();
            let colpetto = onda.max(0.0).powf(0.6);
            let quanto = ((impennata - 0.12) / 0.25).min(1.0);
            stato.giri = (giri_veri * (1.0 + quanto * (colpetto * 0.3 - 0.14))) as f32;
            stato.gas = (gas_vero * (1.0 - quanto * 0.75) + quanto * 0.75 * colpetto) as f32;
        } else {
            self.fase_colpetti = 0.0;
        }

        // gas chiuso di colpo a giri alti: da 3 a 7 colpi nel mezzo secondo dopo
        let mut colpi = [None; 7];
        if gas_vero > 0.85 {
            self.gas_aperto = true;
        }
        let giri_alti = giri_veri > scheda.minimo + (scheda.limitatore - scheda.minimo) * 0.45;
        if self.gas_aperto && gas_vero < 0.5 {
            self.gas_aperto = false;
            if giri_alti && !stato.pausa && stato.motore_acceso {
                let quanti = 3 + (self.caso.unita() * 5.0) as usize;
                for posto in colpi.iter_mut().take(quanti) {
                    let ritardo = 0.05 + self.caso.unita() * 0.55;
                    let forza = 0.4 + self.caso.unita() * 0.6;
                    let nota = 180.0 + self.caso.unita() * 260.0;
                    let inizio = self.caso.unita() * 0.8;
                    *posto = Some(Colpo {
                        ritardo,
                        forza,
                        nota,
                        inizio,
                    });
                    self.ricorda(self.ora + ritardo);
                }
            }
        }
        Fotogramma { stato, colpi }
    }

    /// Prende il posto dello scoppio più vecchio.
    fn ricorda(&mut self, quando: f64) {
        if let Some(posto) = self.momenti.iter_mut().min_by(|a, b| a.total_cmp(b)) {
            *posto = quando;
        }
    }

    /// Vero per 7 centesimi di secondo a ogni scoppio.
    pub fn scoppio_in_corso(&self, dopo: f64) -> bool {
        let ora = self.ora + dopo;
        self.momenti
            .iter()
            .any(|&m| m <= ora && m >= ora - FIAMMATA)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn stato(giri: f32, gas: f32) -> StatoSuono {
        StatoSuono {
            giri,
            gas,
            ..StatoSuono::default()
        }
    }

    #[test]
    fn scoppi_solo_chiudendo_a_giri_alti() {
        for (giri, attesi) in [(9000.0, true), (3000.0, false)] {
            let mut r = Regia::new(1);
            r.fotogramma(&stato(giri, 1.0), 0.016);
            let f = r.fotogramma(&stato(giri, 0.0), 0.016);
            let quanti = f.colpi.iter().flatten().count();
            assert_eq!(
                (3..=7).contains(&quanti),
                attesi,
                "{giri} giri: {quanti} colpi"
            );
            let mut accesa = 0;
            for _ in 0..60 {
                r.fotogramma(&stato(giri, 0.0), 0.016);
                accesa += u32::from(r.scoppio_in_corso(0.0));
            }
            assert_eq!(accesa > 0, attesi);
            assert!(
                !r.scoppio_in_corso(0.0),
                "dopo un secondo la fiammata è spenta"
            );
        }
    }

    #[test]
    fn colpetti_di_gas_solo_sui_monocilindrici() {
        for id in sg_fisica::ORDINE {
            let mut r = Regia::new(1);
            let mut s = stato(6000.0, 0.8);
            s.veicolo = id;
            s.impennata = 0.5;
            let giri: Vec<f32> = (0..120)
                .map(|_| r.fotogramma(&s, 1.0 / 60.0).stato.giri)
                .collect();
            let salti = giri
                .windows(2)
                .filter(|w| w[0] <= 6000.0 && w[1] > 6000.0)
                .count();
            if id.scheda().cilindri == 1 {
                assert!(
                    (6..=7).contains(&salti),
                    "{id:?}: {salti} colpetti in 2 secondi"
                );
            } else {
                assert!(giri.iter().all(|&g| g == 6000.0));
            }
        }
    }
}
