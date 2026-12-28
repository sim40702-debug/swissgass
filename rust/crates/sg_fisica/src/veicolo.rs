//! Lo stato di un veicolo e ciò che moto e macchina hanno in comune.

use crate::comandi::Comandi;
use crate::matematica::{Casuale, FOTOGRAMMA, atan2, hypot};
use crate::posa::Posa;
use crate::scheda::{IdVeicolo, Scheda, TipoVeicolo};
use crate::suolo::{IdStrada, PuntoStrada, Suolo};
use crate::volo::Volo;
use crate::{auto, moto};
use sg_dati::formato::Superficie;

/// Perché si è caduti.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    Ribaltamento,
    Stoppie,
    Highside,
    Scivolata,
    Montagna,
    Edificio,
    Atterraggio,
    AutoMontagna,
    AutoEdificio,
}

impl Motivo {
    /// La scritta mostrata a chi gioca.
    pub fn testo(self) -> &'static str {
        match self {
            Self::Ribaltamento => "Impennata troppo alta: sei andato all'indietro",
            Self::Stoppie => "Stoppie troppo forte: sei volato in avanti",
            Self::Highside => "Derapata troppo veloce: highside",
            Self::Scivolata => "Hai perso aderenza in curva",
            Self::Montagna => "Sei finito contro la montagna",
            Self::Edificio => "Sei finito contro un edificio",
            Self::Atterraggio => "Atterraggio troppo duro",
            Self::AutoMontagna => "Macchina distrutta contro la montagna",
            Self::AutoEdificio => "Macchina distrutta contro un edificio",
        }
    }
}

/// Il contatto con il suolo (stacco da terra, cordoli, muri di roccia) nella versione JavaScript si decide una volta per
/// fotogramma, confrontando dove si era e dove si è 1/60 s dopo. Le soglie sono tarate su quella distanza, quindi qui
/// si ricorda da dove è cominciata la "finestra" da 1/60 s e si decide quando è finita, qualunque sia il passo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Finestra {
    pub tempo: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vy: f64,
    /// Il suolo sta sparendo sotto le ruote: si aspetta la fine della finestra per sapere se è un salto o un gradino.
    pub sospeso: bool,
}

/// Una moto o la macchina, con tutto il suo stato. I campi sono quelli di `moto.js`; "angolo" 0 = nord (-z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veicolo {
    pub scheda: &'static Scheda,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Dove punta il veicolo.
    pub angolo: f64,
    /// Dove va davvero (solo macchina: la differenza è la derapata).
    pub direzione: f64,
    /// m/s, negativa in retromarcia.
    pub velocita: f64,
    /// Piega (moto) o rollio (macchina), positiva a sinistra.
    pub piega: f64,
    pub beccheggio: f64,
    pub sterzo_visto: f64,
    /// Sterzo dopo l'ammorbidimento, positivo a SINISTRA.
    pub sterzo_dolce: f64,
    pub marcia: usize,
    pub giri: f64,
    pub gas: f64,
    pub strada: IdStrada,
    pub superficie: Superficie,
    pub in_galleria: bool,
    pub su_strada: bool,
    /// Velocità verso l'alto (m/s).
    pub vy: f64,
    pub in_aria: bool,
    /// Quanto sono schiacciate le sospensioni (m).
    pub molla: f64,
    pub affondamento: f64,
    /// Oltre 1 la gomma perde aderenza.
    pub slittamento: f64,
    pub derapata: f64,
    /// Ruota davanti in alto (+) o ruota dietro in alto (-), radianti.
    pub impennata: f64,
    pub vel_impennata: f64,
    /// Tasto I: l'impennata si tiene da sola (solo moto).
    pub mappa_impennate: bool,
    /// Secondi a terra che mancano, 0 = in piedi.
    pub caduta: f64,
    pub motivo_caduta: Option<Motivo>,
    /// km/h al momento della caduta.
    pub velocita_urto: f64,
    /// Vero nel passo in cui si cade; lo spegne [`crate::Danni::aggiorna`].
    pub nuova_caduta: bool,
    /// La caduta è finita: va rimesso sulla strada.
    pub riparti: bool,
    pub giro_auto: f64,
    pub senza_asfalto: f64,
    /// Il pilota staccato dalla moto dopo una caduta.
    pub volo: Option<Volo>,
    pub posa: Posa,
    /// Macchina: media delle quote sotto le quattro ruote al passo prima.
    pub(crate) quota_auto: Option<f64>,
    pub(crate) lato_caduta: f64,
    pub(crate) finestra: Finestra,
    pub(crate) casuale: Casuale,
}

impl Veicolo {
    pub fn new(id: IdVeicolo, seme: u32) -> Self {
        let mut v = Self {
            scheda: id.scheda(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            angolo: 0.0,
            direzione: 0.0,
            velocita: 0.0,
            piega: 0.0,
            beccheggio: 0.0,
            sterzo_visto: 0.0,
            sterzo_dolce: 0.0,
            marcia: 1,
            giri: 0.0,
            gas: 0.0,
            strada: IdStrada::Nessuna,
            superficie: Superficie::Asfalto,
            in_galleria: false,
            su_strada: false,
            vy: 0.0,
            in_aria: false,
            molla: 0.0,
            affondamento: 0.0,
            slittamento: 0.0,
            derapata: 0.0,
            impennata: 0.0,
            vel_impennata: 0.0,
            mappa_impennate: false,
            caduta: 0.0,
            motivo_caduta: None,
            velocita_urto: 0.0,
            nuova_caduta: false,
            riparti: false,
            giro_auto: 0.0,
            senza_asfalto: 0.0,
            volo: None,
            posa: Posa::default(),
            quota_auto: None,
            lato_caduta: 1.0,
            finestra: Finestra::default(),
            casuale: Casuale::new(seme),
        };
        v.posa_ferma();
        v
    }

    /// Cambia veicolo (garage) restando dove si è, da fermi.
    pub fn cambia(&mut self, id: IdVeicolo) {
        self.scheda = id.scheda();
        self.velocita = 0.0;
        self.caduta = 0.0;
        self.volo = None;
        // Moto e macchina usano alcuni di questi in modo diverso: non devono passare dall'una all'altra
        self.direzione = self.angolo;
        self.giro_auto = 0.0;
        self.senza_asfalto = 0.0;
        self.impennata = 0.0;
        self.vel_impennata = 0.0;
        self.derapata = 0.0;
        self.piega = 0.0;
        self.molla = 0.0;
        self.affondamento = 0.0;
        self.quota_auto = None;
        self.finestra = Finestra::default();
        self.posa_ferma();
    }

    /// Mette il veicolo in un punto, girato verso (dx, dz).
    pub fn posiziona(&mut self, punto: PuntoStrada) {
        [self.x, self.y, self.z] = punto.posizione;
        self.velocita = 0.0;
        self.angolo = atan2(-punto.direzione[0], -punto.direzione[1]);
        self.vy = 0.0;
        self.in_aria = false;
        self.piega = 0.0;
        self.slittamento = 0.0;
        self.caduta = 0.0;
        self.riparti = false;
        self.impennata = 0.0;
        self.vel_impennata = 0.0;
        self.derapata = 0.0;
        self.direzione = self.angolo;
        self.giro_auto = 0.0;
        self.volo = None;
        self.quota_auto = None;
        self.finestra = Finestra::default();
        self.posa_ferma();
    }

    /// La mappa impennate c'è su tutte le moto, non sulla macchina.
    pub fn ha_mappa_impennate(&self) -> bool {
        self.scheda.tipo == TipoVeicolo::Moto
    }
    pub(crate) fn mappa_attiva(&self) -> bool {
        self.mappa_impennate && self.ha_mappa_impennate()
    }

    /// Le gomme strisciano: segni neri, fumo e stridio.
    pub fn sgomma(&self) -> bool {
        self.su_strada
            && !self.in_aria
            && self.caduta <= 0.0
            && self.velocita.abs() > 3.0
            && self.derapata.abs() > 0.1
    }

    /// Un passo di `dt` secondi. Il gioco passa da [`crate::Simulatore`], che usa sempre 1/120 s; con 1/60 il risultato è
    /// quello di `aggiornaMoto` della versione JavaScript.
    pub fn passo(&mut self, comandi: &Comandi, dt: f64, suolo: &(impl Suolo + ?Sized)) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let comandi = comandi.puliti();
        match self.scheda.tipo {
            TipoVeicolo::Moto => moto::passo(self, &comandi, dt, suolo),
            TipoVeicolo::Auto => auto::passo(self, &comandi, dt, suolo),
        }
    }

    /// Fa avanzare la finestra del contatto; vero quando si è chiusa (a 60 passi al secondo: sempre).
    pub(crate) fn avanza_finestra(&mut self, dt: f64) -> bool {
        if self.finestra.tempo == 0.0 {
            self.finestra = Finestra {
                tempo: 0.0,
                x: self.x,
                y: self.y,
                z: self.z,
                vy: self.vy,
                sospeso: false,
            };
        }
        self.finestra.tempo += dt;
        self.finestra.tempo >= FOTOGRAMMA - 1e-9
    }

    /// Contro un muro di roccia o una montagna ripida non si sale: oltre ~52 gradi e almeno 30 cm di dislivello nella
    /// finestra ci si schianta. L'asfalto non è mai un muro.
    pub(crate) fn urto_contro_montagna(
        &self,
        x: f64,
        z: f64,
        v: f64,
        suolo: &(impl Suolo + ?Sized),
    ) -> bool {
        if v < 6.0 || self.in_aria {
            return false;
        }
        let f = &self.finestra;
        let sotto = suolo.quota_suolo(x, z, f.y);
        if sotto.su_strada {
            return false;
        }
        let dy = sotto.y - f.y;
        let mut passo = hypot(x - f.x, z - f.z);
        if passo == 0.0 {
            passo = 0.01;
        }
        dy > 0.3 && dy / passo > 1.3
    }
}
