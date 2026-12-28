//! Il tempo del gioco: passi fissi da 1/120 s qualunque sia la velocità dello schermo, e pose interpolate per il disegno.

use crate::comandi::Comandi;
use crate::danni::Danni;
use crate::posa::Posa;
use crate::scheda::IdVeicolo;
use crate::segni::{SegniGomme, Segno};
use crate::suolo::{PuntoStrada, Suolo};
use crate::veicolo::{Motivo, Veicolo};

/// Durata di un passo.
pub const PASSO: f64 = 1.0 / 120.0;
/// Tempo massimo recuperato in una chiamata: sotto i 20 FPS il gioco rallenta invece di saltare, come nella 0.18.0.
pub const TEMPO_MASSIMO: f64 = 0.05;
/// Se manca meno di questo a un passo intero lo si fa lo stesso: gli arrotondamenti del tempo non contano.
const TOLLERANZA: f64 = 1e-6;

/// Cose successe durante [`Simulatore::avanza`] (suoni, particelle, scritte).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Evento {
    Caduta {
        motivo: Motivo,
        kmh: f64,
    },
    Staccato,
    /// Ruote di nuovo a terra; `molla` = quanto si schiacciano le sospensioni (m).
    Atterrato {
        molla: f64,
    },
    /// Rimesso sulla strada (tasto R o fine di una caduta): la telecamera deve seguirlo subito.
    Ripartito,
    Segno(Segno),
}

/// Un veicolo con i suoi danni che avanza a passi fissi.
#[derive(Clone, Debug)]
pub struct Simulatore {
    veicolo: Veicolo,
    danni: Danni,
    segni: SegniGomme,
    prima: Posa,
    accumulato: f64,
    passi: u64,
    da_ripartire: bool,
    eventi: Vec<Evento>,
}

impl Simulatore {
    /// `seme` decide i piccoli scarti a caso del pilota che cade.
    pub fn new(id: IdVeicolo, seme: u32) -> Self {
        let veicolo = Veicolo::new(id, seme);
        Self {
            prima: veicolo.posa,
            veicolo,
            danni: Danni::default(),
            segni: SegniGomme::default(),
            accumulato: 0.0,
            passi: 0,
            da_ripartire: false,
            eventi: Vec::new(),
        }
    }

    pub fn veicolo(&self) -> &Veicolo {
        &self.veicolo
    }
    pub fn danni(&self) -> &Danni {
        &self.danni
    }
    /// Passi fatti dall'inizio: due partite con gli stessi comandi sono identiche a parità di passi.
    pub fn passi(&self) -> u64 {
        self.passi
    }
    /// Cose successe nell'ultima chiamata ad [`Self::avanza`], in ordine.
    pub fn eventi(&self) -> &[Evento] {
        &self.eventi
    }

    /// Fa passare `tempo` secondi veri. Ritorna quanti passi ha fatto.
    pub fn avanza(&mut self, tempo: f64, comandi: &Comandi, suolo: &(impl Suolo + ?Sized)) -> u32 {
        self.eventi.clear();
        if tempo.is_finite() {
            self.accumulato += tempo.clamp(0.0, TEMPO_MASSIMO);
        }
        let mut fatti = 0;
        while self.accumulato >= PASSO - TOLLERANZA {
            self.accumulato -= PASSO;
            self.un_passo(comandi, suolo);
            fatti += 1;
        }
        fatti
    }

    fn un_passo(&mut self, comandi: &Comandi, suolo: &(impl Suolo + ?Sized)) {
        let m = &mut self.veicolo;
        if self.da_ripartire || m.riparti {
            self.da_ripartire = false;
            if let Some(punto) = suolo.punto_strada_vicino(m.x, m.z) {
                m.posiziona(punto);
                self.eventi.push(Evento::Ripartito);
            }
            m.riparti = false;
        }
        self.prima = m.posa;
        let in_aria = m.in_aria;
        m.passo(comandi, PASSO, suolo);
        if m.in_aria != in_aria && m.caduta <= 0.0 {
            self.eventi.push(if m.in_aria {
                Evento::Staccato
            } else {
                Evento::Atterrato { molla: m.molla }
            });
        }
        if m.nuova_caduta
            && let Some(motivo) = m.motivo_caduta
        {
            let kmh = m.velocita_urto;
            self.eventi.push(Evento::Caduta { motivo, kmh });
        }
        self.danni.aggiorna(m, PASSO);
        let eventi = &mut self.eventi;
        self.segni.aggiorna(m, |s| eventi.push(Evento::Segno(s)));
        self.passi += 1;
    }

    /// Posa da disegnare adesso, tra gli ultimi due passi.
    pub fn posa(&self) -> Posa {
        let t = (self.accumulato / PASSO).clamp(0.0, 1.0);
        self.prima.verso(&self.veicolo.posa, t)
    }

    /// Tasto R: al prossimo passo si riparte dalla strada più vicina.
    pub fn riparti(&mut self) {
        self.da_ripartire = true;
    }
    /// Mette il veicolo in un punto (partenza, scelta sulla mappa), da fermo.
    pub fn posiziona(&mut self, punto: PuntoStrada) {
        self.veicolo.posiziona(punto);
        self.prima = self.veicolo.posa;
        self.segni = SegniGomme::default();
    }
    /// Garage.
    pub fn cambia_veicolo(&mut self, id: IdVeicolo) {
        self.veicolo.cambia(id);
        self.prima = self.veicolo.posa;
        self.segni = SegniGomme::default();
    }
    /// Tasto I. Sulla macchina non fa niente. Ritorna se adesso è accesa.
    pub fn cambia_mappa_impennate(&mut self) -> bool {
        if self.veicolo.ha_mappa_impennate() {
            self.veicolo.mappa_impennate = !self.veicolo.mappa_impennate;
        }
        self.veicolo.mappa_impennate
    }
    pub fn imposta_mappa_impennate(&mut self, accesa: bool) {
        self.veicolo.mappa_impennate = accesa;
    }
    /// Velocità iniziale in m/s (per esempio passando da una regione all'altra).
    pub fn imposta_velocita(&mut self, velocita: f64) {
        self.veicolo.velocita = velocita;
    }
}
