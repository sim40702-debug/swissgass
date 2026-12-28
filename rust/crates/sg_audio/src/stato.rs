//! Ciò che il gioco racconta al suono a ogni fotogramma.

use sg_dati::formato::Superficie;
use sg_fisica::{IdVeicolo, Motivo, Veicolo};

/// Da dove si ascolta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vista {
    #[default]
    Esterna,
    /// Dentro il casco: tutto ovattato, più vento.
    Casco,
}

/// Quale voce usare per il motore.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoceMotore {
    /// La SM 450 suona come nella 0.18.0, gli altri veicoli con il modello nuovo.
    #[default]
    Predefinita,
    /// Tutti i veicoli come nella 0.18.0.
    Oggi,
    /// Tutti con il modello nuovo; la SM 450 tiene il suo carattere con più corpo.
    Ricca,
}

/// Volumi da 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumi {
    pub generale: f32,
    pub motore: f32,
    /// Tutto il resto del mondo: gomme, vento, urti, pioggia, natura, traffico.
    pub ambiente: f32,
    pub interfaccia: f32,
    pub muto: bool,
}

impl Default for Volumi {
    fn default() -> Self {
        Self {
            generale: 1.0,
            motore: 1.0,
            ambiente: 1.0,
            interfaccia: 1.0,
            muto: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TipoTraffico {
    #[default]
    Auto,
    Moto,
    /// Camion e autobus.
    Pesante,
    Treno,
}

/// Un veicolo vicino. Posizione e velocità sono relative a chi ascolta: `x` a destra, `z` davanti.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sorgente {
    /// Sempre lo stesso finché è lo stesso veicolo: serve a non mescolare i suoni di due macchine.
    pub id: u32,
    pub tipo: TipoTraffico,
    /// Metri.
    pub x: f32,
    pub z: f32,
    /// Velocità relativa (m/s): dà l'effetto Doppler.
    pub vx: f32,
    pub vz: f32,
    /// Velocità sulla sua strada (m/s): dà motore e rotolamento.
    pub velocita: f32,
}

/// Com'è il posto, ognuno da 0 a 1; si possono mescolare.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambiente {
    pub citta: f32,
    pub bosco: f32,
    /// 0 giorno (uccelli), 1 notte (grilli).
    pub notte: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoClic {
    /// Ci si sposta tra le voci.
    Passa,
    Conferma,
    Indietro,
    Errore,
}

/// Cose che succedono una volta. Le forze vanno da 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventoSuono {
    /// Colpo contro qualcosa.
    Urto {
        forza: f32,
    },
    /// La moto va a terra: colpo, rimbalzi, plastica.
    Caduta {
        forza: f32,
    },
    /// Ruote di nuovo a terra dopo un salto.
    Atterraggio {
        forza: f32,
    },
    /// Un rintocco di campana (per esempio le ore), oltre a [`StatoSuono::campane`].
    Rintocco {
        forza: f32,
    },
    Clic(TipoClic),
}

/// Al massimo [`Eventi::POSTI`] eventi in un fotogramma; quelli in più si perdono.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eventi {
    posti: [Option<EventoSuono>; Self::POSTI],
}

impl Eventi {
    pub const POSTI: usize = 8;
    pub fn aggiungi(&mut self, evento: EventoSuono) {
        if let Some(posto) = self.posti.iter_mut().find(|p| p.is_none()) {
            *posto = Some(evento);
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = EventoSuono> {
        self.posti.into_iter().flatten()
    }
}

/// Fotografia del gioco per il suono. Si parte da `default()` e si riempie ciò che serve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatoSuono {
    pub veicolo: IdVeicolo,
    /// Da falso a vero si sente l'avviamento; da vero a falso il motore si spegne.
    pub motore_acceso: bool,
    pub giri: f32,
    /// 0-1.
    pub gas: f32,
    pub marcia: u8,
    /// Mentre il cambio è in corso (anche senza, il cambio di [`Self::marcia`] fa sentire l'innesto).
    pub cambio_in_corso: bool,
    /// m/s.
    pub velocita: f32,
    pub in_aria: bool,
    /// Radianti, positiva con la ruota davanti alta.
    pub impennata: f32,
    /// A terra dopo una caduta.
    pub caduto: bool,
    /// Carena che striscia sull'asfalto, 0-1.
    pub strisciata: f32,
    /// Quanto strisciano le gomme, 0-1.
    pub slitta_davanti: f32,
    pub slitta_dietro: f32,
    pub superficie: Superficie,
    /// Fondo bagnato, 0-1.
    pub bagnato: f32,
    pub vista: Vista,
    pub in_galleria: bool,
    /// Case vicine sui due lati, 0-1: eco corta.
    pub muri_vicini: f32,
    pub pioggia: f32,
    /// Vento del tempo che fa (quello della corsa viene dalla velocità), 0-1.
    pub vento: f32,
    /// Vicinanza, 0-1.
    pub fiume: f32,
    pub lago: f32,
    pub campane: f32,
    /// Treno in lontananza, 0-1.
    pub treno: f32,
    pub ambiente: Ambiente,
    pub traffico: [Option<Sorgente>; 6],
    /// Tutto tace, tranne l'interfaccia.
    pub pausa: bool,
    pub eventi: Eventi,
}

impl Default for StatoSuono {
    fn default() -> Self {
        Self {
            veicolo: IdVeicolo::Sm450,
            motore_acceso: true,
            giri: IdVeicolo::Sm450.scheda().minimo as f32,
            gas: 0.0,
            marcia: 1,
            cambio_in_corso: false,
            velocita: 0.0,
            in_aria: false,
            impennata: 0.0,
            caduto: false,
            strisciata: 0.0,
            slitta_davanti: 0.0,
            slitta_dietro: 0.0,
            superficie: Superficie::Asfalto,
            bagnato: 0.0,
            vista: Vista::Esterna,
            in_galleria: false,
            muri_vicini: 0.0,
            pioggia: 0.0,
            vento: 0.0,
            fiume: 0.0,
            lago: 0.0,
            campane: 0.0,
            treno: 0.0,
            ambiente: Ambiente::default(),
            traffico: [None; 6],
            pausa: false,
            eventi: Eventi::default(),
        }
    }
}

/// Dentro i limiti; i numeri non validi diventano il minimo.
fn entro(x: f32, a: f32, b: f32) -> f32 {
    if x.is_nan() { a } else { x.clamp(a, b) }
}

/// Come [`entro`] ma simmetrico: i numeri non validi diventano 0.
fn attorno(x: f32, b: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(-b, b) }
}

impl StatoSuono {
    /// Riempie tutto ciò che si ricava dal veicolo della fisica.
    pub fn da_veicolo(v: &Veicolo) -> Self {
        let mut s = Self::default();
        s.leggi_veicolo(v);
        s
    }

    /// Aggiorna le parti che dipendono dal veicolo e lascia stare il resto (tempo, luogo, traffico…).
    pub fn leggi_veicolo(&mut self, v: &Veicolo) {
        let veloce = v.velocita.abs() as f32;
        let a_terra = v.su_strada && !v.in_aria && v.caduta <= 0.0;
        self.veicolo = v.scheda.id;
        self.giri = v.giri as f32;
        self.gas = v.gas as f32;
        self.marcia = v.marcia as u8;
        self.velocita = v.velocita as f32;
        self.in_aria = v.in_aria;
        self.impennata = v.impennata as f32;
        self.caduto = v.caduta > 0.0;
        self.strisciata = if v.caduta > 0.0 && !v.in_aria {
            (veloce / 12.0).min(1.0)
        } else {
            0.0
        };
        // la ruota dietro come nella 0.18.0; quella davanti quando la gomma è vicina a perdere aderenza
        self.slitta_dietro = if a_terra && veloce > 3.0 {
            (v.derapata.abs() as f32 * 2.5).min(1.0)
        } else {
            0.0
        };
        self.slitta_davanti = if a_terra && veloce > 3.0 {
            ((v.slittamento as f32 - 0.85) / 0.4).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.superficie = v.superficie;
        self.in_galleria = v.in_galleria;
    }

    /// Traduce in suoni un evento della fisica.
    pub fn evento_fisica(&mut self, evento: &sg_fisica::Evento) {
        match evento {
            sg_fisica::Evento::Caduta { motivo, kmh } => {
                let forza = (*kmh as f32 / 90.0).clamp(0.25, 1.0);
                self.eventi.aggiungi(match motivo {
                    Motivo::Ribaltamento
                    | Motivo::Stoppie
                    | Motivo::Highside
                    | Motivo::Scivolata
                    | Motivo::Atterraggio => EventoSuono::Caduta { forza },
                    Motivo::Montagna
                    | Motivo::Edificio
                    | Motivo::AutoMontagna
                    | Motivo::AutoEdificio => EventoSuono::Urto { forza },
                });
            }
            sg_fisica::Evento::Atterrato { molla } => {
                let forza = (molla.abs() as f32 / 0.12).clamp(0.1, 1.0);
                self.eventi.aggiungi(EventoSuono::Atterraggio { forza });
            }
            sg_fisica::Evento::Staccato
            | sg_fisica::Evento::Ripartito
            | sg_fisica::Evento::Segno(_) => {}
        }
    }

    /// Lo stesso stato con tutti i numeri validi e nei limiti.
    pub(crate) fn pulito(&self) -> Self {
        let mut s = *self;
        s.giri = entro(s.giri, 0.0, 20_000.0);
        s.velocita = attorno(s.velocita, 150.0);
        s.impennata = attorno(s.impennata, 3.2);
        for v in [
            &mut s.gas,
            &mut s.strisciata,
            &mut s.slitta_davanti,
            &mut s.slitta_dietro,
            &mut s.bagnato,
            &mut s.muri_vicini,
            &mut s.pioggia,
            &mut s.vento,
            &mut s.fiume,
            &mut s.lago,
            &mut s.campane,
            &mut s.treno,
            &mut s.ambiente.citta,
            &mut s.ambiente.bosco,
            &mut s.ambiente.notte,
        ] {
            *v = entro(*v, 0.0, 1.0);
        }
        for t in s.traffico.iter_mut().flatten() {
            t.x = attorno(t.x, 2000.0);
            t.z = attorno(t.z, 2000.0);
            t.vx = attorno(t.vx, 120.0);
            t.vz = attorno(t.vz, 120.0);
            t.velocita = attorno(t.velocita, 120.0);
        }
        for e in s.eventi.posti.iter_mut().flatten() {
            match e {
                EventoSuono::Urto { forza }
                | EventoSuono::Caduta { forza }
                | EventoSuono::Atterraggio { forza }
                | EventoSuono::Rintocco { forza } => *forza = entro(*forza, 0.0, 1.0),
                EventoSuono::Clic(_) => {}
            }
        }
        s
    }
}

impl Volumi {
    pub(crate) fn pulito(&self) -> Self {
        Self {
            generale: entro(self.generale, 0.0, 1.0),
            motore: entro(self.motore, 0.0, 1.0),
            ambiente: entro(self.ambiente, 0.0, 1.0),
            interfaccia: entro(self.interfaccia, 0.0, 1.0),
            muto: self.muto,
        }
    }
}
