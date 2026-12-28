//! Gli urti con ciò che si muove. La fisica non sa niente del traffico: chiede "c'è un muro qui?" e a rispondere è
//! [`ConOstacoli`], che ai muri veri aggiunge le sagome delle auto vicine. Senza auto vicine si passa direttamente il
//! mondo vero: i conti sono gli stessi, bit per bit.

use bevy::prelude::*;
use sg_fisica::{Contatto, Limiti, PuntoStrada, Simulatore, Suolo};
use sg_vita::traffico::Sagoma;

/// Sopra questa velocità di avvicinamento è uno schianto, sotto una spinta.
const SPINTA: f64 = 5.0;

/// Sagome vicine a chi gioca, rifatte a ogni fotogramma.
#[derive(Resource, Default)]
pub struct Ostacoli(pub Vec<Sagoma>);

/// Il mondo con in più delle sagome piene.
pub struct ConOstacoli<'a, S: Suolo + ?Sized> {
    suolo: &'a S,
    pieni: Vec<Sagoma>,
    /// Mezza lunghezza e mezza larghezza di chi guida, e dove guarda.
    mezzo: [f64; 2],
    avanti: glam::DVec2,
}

/// Di quanto si allarga una sagoma per tenere conto di chi ci va contro.
fn margini(s: &Sagoma, avanti: glam::DVec2, mezzo: [f64; 2]) -> (f64, f64) {
    let (c, k) = (avanti.dot(s.avanti).abs(), avanti.perp_dot(s.avanti).abs());
    (c * mezzo[0] + k * mezzo[1], k * mezzo[0] + c * mezzo[1])
}

fn verso(angolo: f64) -> glam::DVec2 {
    glam::DVec2::new(-angolo.sin(), -angolo.cos())
}

fn tocca(s: &Sagoma, p: [f64; 3], avanti: glam::DVec2, mezzo: [f64; 2]) -> bool {
    let (l, w) = margini(s, avanti, mezzo);
    s.contiene(p[0], p[1] + 0.5, p[2], l, w)
}

impl<'a, S: Suolo + ?Sized> ConOstacoli<'a, S> {
    pub fn nuovo(suolo: &'a S, vicini: &[Sagoma], sim: &Simulatore, mezzo: [f64; 2]) -> Self {
        let v = sim.veicolo();
        let avanti = verso(v.angolo);
        let p = [v.x, v.y, v.z];
        let pieni = vicini
            .iter()
            // da dentro si deve poter uscire; chi va quasi come noi si spinge soltanto
            .filter(|s| !tocca(s, p, avanti, mezzo) && !dolce(s, avanti * v.velocita))
            .copied()
            .collect();
        Self {
            suolo,
            pieni,
            mezzo,
            avanti,
        }
    }
}

/// Un'auto in moto a cui ci si avvicina piano: ci si appoggia, non ci si schianta.
fn dolce(s: &Sagoma, mia: glam::DVec2) -> bool {
    s.velocita > 1.0 && (mia - s.avanti * s.velocita).length() < SPINTA
}

impl<S: Suolo + ?Sized> Suolo for ConOstacoli<'_, S> {
    fn quota_suolo(&self, x: f64, z: f64, y_attuale: f64) -> Contatto {
        self.suolo.quota_suolo(x, z, y_attuale)
    }
    fn dentro_edificio(&self, x: f64, z: f64, y: f64) -> bool {
        self.suolo.dentro_edificio(x, z, y) || {
            // `y` è già mezzo metro sopra le ruote
            self.pieni.iter().any(|s| {
                let (l, w) = margini(s, self.avanti, self.mezzo);
                s.contiene(x, y, z, l, w)
            })
        }
    }
    fn livello_lago(&self, x: f64, z: f64) -> f64 {
        self.suolo.livello_lago(x, z)
    }
    fn limiti(&self, x: f64, z: f64) -> Limiti {
        self.suolo.limiti(x, z)
    }
    fn punto_strada_vicino(&self, x: f64, z: f64) -> Option<PuntoStrada> {
        self.suolo.punto_strada_vicino(x, z)
    }
}

/// Dopo il passo: chi si è appoggiato a un'auto va come lei, un filo più piano.
pub fn appoggia(sim: &mut Simulatore, vicini: &[Sagoma], mezzo: [f64; 2]) {
    let v = sim.veicolo();
    if v.caduta > 0.0 {
        return;
    }
    let (avanti, p, mia) = (verso(v.angolo), [v.x, v.y, v.z], v.velocita);
    for s in vicini.iter().filter(|s| s.velocita > 0.3) {
        if tocca(s, p, avanti, mezzo) {
            let r = glam::DVec2::new(s.centro.x - p[0], s.centro.z - p[2]);
            let sua = s.avanti.dot(avanti) * s.velocita;
            // conta solo se ce l'ho davanti e gli vado addosso
            if r.dot(avanti) > 0.0 && mia > sua {
                sim.imposta_velocita((sua - 0.6).max(0.0));
            }
        }
    }
}

/// Mezza lunghezza e mezza larghezza di chi guida, per gli urti.
pub fn ingombro(sim: &Simulatore) -> [f64; 2] {
    if sim.veicolo().scheda.carreggiata > 0.0 {
        [2.1, 0.92]
    } else {
        [0.95, 0.36]
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use glam::{DVec2, DVec3};
    use sg_dati::formato::Superficie;
    use sg_fisica::{Comandi, Evento, IdVeicolo, Motivo};

    struct Piano;
    impl Suolo for Piano {
        fn quota_suolo(&self, _: f64, _: f64, _: f64) -> Contatto {
            Contatto {
                superficie: Superficie::Asfalto,
                su_strada: true,
                ..Contatto::terreno(0.0)
            }
        }
        fn dentro_edificio(&self, x: f64, z: f64, _: f64) -> bool {
            x.abs() < 5.0 && z < -900.0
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

    fn auto_a(z: f64, velocita: f64) -> Sagoma {
        Sagoma {
            centro: DVec3::new(0.0, 0.0, z),
            avanti: DVec2::NEG_Y,
            mezza_lunga: 2.3,
            mezza_larga: 0.9,
            alta: 1.5,
            velocita,
        }
    }

    /// Verso nord (-z) a `v` m/s con il gas fisso; `auto` dice dove sono le sagome dopo `t` secondi.
    fn corri(
        v: f64,
        secondi: f64,
        auto: impl Fn(f64) -> Vec<Sagoma>,
    ) -> (Vec<[u64; 4]>, Vec<Motivo>, Simulatore) {
        let mut sim = Simulatore::new(IdVeicolo::Sm450, 1);
        sim.posiziona(PuntoStrada {
            posizione: [0.0; 3],
            direzione: [0.0, -1.0],
        });
        sim.imposta_velocita(v);
        let com = Comandi {
            gas: 0.25,
            sterzo: 0.0,
            ..Comandi::default()
        };
        let (mut traccia, mut cadute) = (vec![], vec![]);
        for k in 0..(secondi * 60.0) as usize {
            let s = auto(k as f64 / 60.0);
            let mezzo = ingombro(&sim);
            if s.is_empty() {
                sim.avanza(1.0 / 60.0, &com, &Piano);
            } else {
                let mondo = ConOstacoli::nuovo(&Piano, &s, &sim, mezzo);
                sim.avanza(1.0 / 60.0, &com, &mondo);
                appoggia(&mut sim, &s, mezzo);
            }
            cadute.extend(sim.eventi().iter().filter_map(|e| match e {
                Evento::Caduta { motivo, .. } => Some(*motivo),
                _ => None,
            }));
            let m = sim.veicolo();
            traccia.push([m.x, m.z, m.velocita, m.giri].map(f64::to_bits));
        }
        (traccia, cadute, sim)
    }

    #[test]
    fn senza_auto_vicine_la_traccia_e_identica() {
        let sola = corri(14.0, 20.0, |_| vec![]);
        // un'auto lontana passa per ConOstacoli: ogni numero deve restare uguale, muro in fondo compreso
        let lontana = corri(14.0, 20.0, |_| {
            vec![Sagoma {
                centro: DVec3::new(300.0, 0.0, 300.0),
                ..auto_a(0.0, 10.0)
            }]
        });
        assert_eq!(sola.0, lontana.0);
        assert_eq!(sola.1.len(), lontana.1.len());
    }

    #[test]
    fn contro_un_auto_ferma_ci_si_schianta() {
        let (_, c, sim) = corri(15.0, 6.0, |_| vec![auto_a(-40.0, 0.0)]);
        assert_eq!(c, vec![Motivo::Edificio]);
        assert!(
            sim.veicolo().z > -40.0 + 2.3,
            "non si passa attraverso: {}",
            sim.veicolo().z
        );
    }

    #[test]
    fn piano_si_rimbalza() {
        let (_, c, sim) = corri(4.0, 5.0, |_| vec![auto_a(-12.0, 0.0)]);
        assert!(c.is_empty());
        assert!(sim.veicolo().z > -12.0 + 2.3);
    }

    #[test]
    fn dietro_a_chi_va_quasi_uguale_ci_si_appoggia() {
        // l'auto davanti va a 13 m/s, la moto a 16: la raggiunge, la spinge e resta in piedi
        let (_, c, sim) = corri(16.0, 8.0, |t| vec![auto_a(-12.0 - 13.0 * t, 13.0)]);
        assert!(c.is_empty(), "{c:?}");
        let coda = -12.0 - 13.0 * 8.0 + 2.3;
        assert!(
            sim.veicolo().z > coda - 1.0,
            "dentro l'auto: {} contro {coda}",
            sim.veicolo().z
        );
    }
}
