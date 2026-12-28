//! Un giro di prova guidato dalla fisica vera su una strada piana: minimo, accelerazione con i cambi, gas chiuso,
//! frenata, impennata tenuta, ritorno al minimo.

use sg_audio::StatoSuono;
use sg_dati::formato::Superficie;
use sg_fisica::{Comandi, Contatto, IdStrada, IdVeicolo, Limiti, PuntoStrada, Simulatore, Suolo};

/// Asfalto piano senza fine.
struct Piano;

impl Suolo for Piano {
    fn quota_suolo(&self, _: f64, _: f64, _: f64) -> Contatto {
        Contatto {
            superficie: Superficie::Asfalto,
            su_strada: true,
            strada: IdStrada::Marciapiede,
            ..Contatto::terreno(0.0)
        }
    }
    fn dentro_edificio(&self, _: f64, _: f64, _: f64) -> bool {
        false
    }
    fn livello_lago(&self, _: f64, _: f64) -> f64 {
        f64::NEG_INFINITY
    }
    fn limiti(&self, _: f64, _: f64) -> Limiti {
        Limiti::NESSUNO
    }
    fn punto_strada_vicino(&self, _: f64, _: f64) -> Option<PuntoStrada> {
        None
    }
}

/// Durata del giro in secondi.
pub const DURATA: f64 = 22.0;

/// Gli stati del giro, uno ogni `fotogramma` secondi.
pub fn giro(id: IdVeicolo, fotogramma: f64) -> Vec<StatoSuono> {
    let mut sim = Simulatore::new(id, 1);
    let quanti = (DURATA / fotogramma).ceil() as usize + 1;
    (0..quanti)
        .map(|n| {
            let t = n as f64 * fotogramma;
            let mut c = Comandi::default();
            match t {
                2.0..10.0 | 14.5..18.5 => c.gas = 1.0,
                12.0..14.5 | 20.0.. => c.freno_davanti = 0.8,
                _ => {}
            }
            sim.imposta_mappa_impennate((14.5..18.5).contains(&t));
            // da fermi il freno farebbe partire la retromarcia
            if sim.veicolo().velocita < 1.0 || (t < 14.5 && sim.veicolo().velocita < 9.0) {
                c.freno_davanti = 0.0;
            }
            sim.avanza(fotogramma, &c, &Piano);
            let mut s = StatoSuono::da_veicolo(sim.veicolo());
            for e in sim.eventi() {
                s.evento_fisica(e);
            }
            s
        })
        .collect()
}
