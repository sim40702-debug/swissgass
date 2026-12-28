//! Azioni di chi gioca e tasti che le comandano. I tasti cambiati si salvano in `Impostazioni.tasti`
//! (chiave dell'azione → nomi dei tasti separati da spazio); tutto il resto segue i tasti di sempre.

use bevy::prelude::*;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Azione {
    Gas,
    Freno,
    Sinistra,
    Destra,
    FrenoDietro,
    PesoDietro,
    PesoAvanti,
    Impennate,
    Riparti,
    Telecamera,
    Mappa,
    Cantone,
    Garage,
    Foto,
    Comandi,
    Ora,
    Meteo,
    Muto,
    Diagnosi,
    SchermoIntero,
}

use KeyCode as K;

impl Azione {
    pub const TUTTE: [Self; 20] = [
        Self::Gas,
        Self::Freno,
        Self::Sinistra,
        Self::Destra,
        Self::FrenoDietro,
        Self::PesoDietro,
        Self::PesoAvanti,
        Self::Impennate,
        Self::Riparti,
        Self::Telecamera,
        Self::Mappa,
        Self::Cantone,
        Self::Garage,
        Self::Foto,
        Self::Comandi,
        Self::Ora,
        Self::Meteo,
        Self::Muto,
        Self::Diagnosi,
        Self::SchermoIntero,
    ];
    /// Quante delle prime azioni dell'elenco servono a guidare (le altre aprono schermate o cambiano qualcosa).
    pub const DI_GUIDA: usize = 10;

    /// Nome usato nel file delle impostazioni: non cambia mai.
    pub fn chiave(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::Freno => "freno",
            Self::Sinistra => "sinistra",
            Self::Destra => "destra",
            Self::FrenoDietro => "freno_dietro",
            Self::PesoDietro => "peso_dietro",
            Self::PesoAvanti => "peso_avanti",
            Self::Impennate => "impennate",
            Self::Riparti => "riparti",
            Self::Telecamera => "telecamera",
            Self::Mappa => "mappa",
            Self::Cantone => "cantone",
            Self::Garage => "garage",
            Self::Foto => "foto",
            Self::Comandi => "comandi",
            Self::Ora => "ora",
            Self::Meteo => "meteo",
            Self::Muto => "muto",
            Self::Diagnosi => "diagnosi",
            Self::SchermoIntero => "schermo_intero",
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Gas => "Gas",
            Self::Freno => "Freno davanti",
            Self::Sinistra => "Sterza a sinistra",
            Self::Destra => "Sterza a destra",
            Self::FrenoDietro => "Freno dietro",
            Self::PesoDietro => "Peso indietro",
            Self::PesoAvanti => "Peso in avanti",
            Self::Impennate => "Mappa impennate",
            Self::Riparti => "Torna sulla strada",
            Self::Telecamera => "Cambia telecamera",
            Self::Mappa => "Mappa e partenza",
            Self::Cantone => "Mappa del Ticino",
            Self::Garage => "Garage",
            Self::Foto => "Modalità foto",
            Self::Comandi => "Elenco dei comandi",
            Self::Ora => "Cambia ora del giorno",
            Self::Meteo => "Cambia meteo",
            Self::Muto => "Suono sì / no",
            Self::Diagnosi => "FPS e tempi",
            Self::SchermoIntero => "Schermo intero",
        }
    }
    /// Una riga che spiega a cosa serve.
    pub fn spiegazione(self) -> &'static str {
        match self {
            Self::Gas => "Accelera.",
            Self::Freno => "Da fermi, tenuto premuto, va in retromarcia.",
            Self::Sinistra | Self::Destra => "Più vai forte, più la moto si piega.",
            Self::FrenoDietro => {
                "Blocca la ruota dietro per derapare. In macchina è il freno a mano."
            }
            Self::PesoDietro => "Con il gas alza la ruota davanti. Il freno dietro la fa scendere.",
            Self::PesoAvanti => "Con il freno davanti alza la ruota dietro.",
            Self::Impennate => "Con il gas la moto impenna e resta su da sola; senza gas scende.",
            Self::Riparti => "Ti rimette sulla strada più vicina.",
            Self::Telecamera => "Dietro, dall'alto, casco, ruota.",
            Self::Mappa => "La mappa della zona: scegli da dove partire.",
            Self::Cantone => "Tutto il cantone con le sue regioni.",
            Self::Garage => "Scegli la moto, la macchina e i colori.",
            Self::Foto => "Ferma il gioco e gira libero con la macchina fotografica.",
            Self::Comandi => "Questo elenco, mentre guidi.",
            Self::Ora => "Mattina, mezzogiorno, tramonto, notte.",
            Self::Meteo => "Sereno, nuvole, nebbia, pioggia, neve.",
            Self::Muto => "Spegne e riaccende tutti i suoni.",
            Self::Diagnosi => "Mostra la velocità del gioco e della scheda video.",
            Self::SchermoIntero => "Passa dalla finestra allo schermo intero.",
        }
    }
    /// I tasti di sempre.
    pub fn di_solito(self) -> [Option<KeyCode>; 2] {
        let uno = |a| [Some(a), None];
        let due = |a, b| [Some(a), Some(b)];
        match self {
            Self::Gas => due(K::KeyW, K::ArrowUp),
            Self::Freno => due(K::KeyS, K::ArrowDown),
            Self::Sinistra => due(K::KeyA, K::ArrowLeft),
            Self::Destra => due(K::KeyD, K::ArrowRight),
            Self::FrenoDietro => uno(K::Space),
            Self::PesoDietro => due(K::ShiftLeft, K::ShiftRight),
            Self::PesoAvanti => uno(K::KeyE),
            Self::Impennate => uno(K::KeyI),
            Self::Riparti => uno(K::KeyR),
            Self::Telecamera => uno(K::KeyC),
            Self::Mappa => due(K::KeyP, K::KeyN),
            Self::Cantone => uno(K::KeyK),
            Self::Garage => uno(K::KeyG),
            Self::Foto => uno(K::KeyV),
            Self::Comandi => uno(K::KeyH),
            Self::Ora => uno(K::KeyT),
            Self::Meteo => uno(K::KeyB),
            Self::Muto => uno(K::KeyM),
            Self::Diagnosi => uno(K::KeyF),
            Self::SchermoIntero => uno(K::F11),
        }
    }
}

/// Tasti che si possono assegnare, con il nome mostrato a chi gioca.
const TASTI: &[(KeyCode, &str)] = &[
    (K::ArrowUp, "Freccia su"),
    (K::ArrowDown, "Freccia giù"),
    (K::ArrowLeft, "Freccia sinistra"),
    (K::ArrowRight, "Freccia destra"),
    (K::Space, "Spazio"),
    (K::ShiftLeft, "Maiusc sinistro"),
    (K::ShiftRight, "Maiusc destro"),
    (K::ControlLeft, "Ctrl sinistro"),
    (K::ControlRight, "Ctrl destro"),
    (K::AltLeft, "Alt"),
    (K::AltRight, "Alt Gr"),
    (K::Tab, "Tab"),
    (K::Enter, "Invio"),
    (K::CapsLock, "Blocco maiuscole"),
    (K::Insert, "Ins"),
    (K::Delete, "Canc"),
    (K::Home, "Inizio"),
    (K::End, "Fine"),
    (K::PageUp, "Pagina su"),
    (K::PageDown, "Pagina giù"),
    (K::KeyA, "A"),
    (K::KeyB, "B"),
    (K::KeyC, "C"),
    (K::KeyD, "D"),
    (K::KeyE, "E"),
    (K::KeyF, "F"),
    (K::KeyG, "G"),
    (K::KeyH, "H"),
    (K::KeyI, "I"),
    (K::KeyJ, "J"),
    (K::KeyK, "K"),
    (K::KeyL, "L"),
    (K::KeyM, "M"),
    (K::KeyN, "N"),
    (K::KeyO, "O"),
    (K::KeyP, "P"),
    (K::KeyQ, "Q"),
    (K::KeyR, "R"),
    (K::KeyS, "S"),
    (K::KeyT, "T"),
    (K::KeyU, "U"),
    (K::KeyV, "V"),
    (K::KeyW, "W"),
    (K::KeyX, "X"),
    (K::KeyY, "Y"),
    (K::KeyZ, "Z"),
    (K::Digit0, "0"),
    (K::Digit1, "1"),
    (K::Digit2, "2"),
    (K::Digit3, "3"),
    (K::Digit4, "4"),
    (K::Digit5, "5"),
    (K::Digit6, "6"),
    (K::Digit7, "7"),
    (K::Digit8, "8"),
    (K::Digit9, "9"),
    (K::Comma, "Virgola"),
    (K::Period, "Punto"),
    (K::Minus, "Trattino"),
    (K::Equal, "Uguale"),
    (K::Semicolon, "Punto e virgola"),
    (K::Quote, "Apostrofo"),
    (K::Backquote, "Accento"),
    (K::Backslash, "Barra inversa"),
    (K::Slash, "Barra"),
    (K::BracketLeft, "Parentesi sinistra"),
    (K::BracketRight, "Parentesi destra"),
    (K::IntlBackslash, "Minore"),
    (K::Numpad0, "Tastierino 0"),
    (K::Numpad1, "Tastierino 1"),
    (K::Numpad2, "Tastierino 2"),
    (K::Numpad3, "Tastierino 3"),
    (K::Numpad4, "Tastierino 4"),
    (K::Numpad5, "Tastierino 5"),
    (K::Numpad6, "Tastierino 6"),
    (K::Numpad7, "Tastierino 7"),
    (K::Numpad8, "Tastierino 8"),
    (K::Numpad9, "Tastierino 9"),
    (K::NumpadAdd, "Tastierino +"),
    (K::NumpadSubtract, "Tastierino -"),
    (K::NumpadMultiply, "Tastierino *"),
    (K::NumpadDivide, "Tastierino /"),
    (K::NumpadEnter, "Tastierino Invio"),
    (K::NumpadDecimal, "Tastierino punto"),
    (K::F1, "F1"),
    (K::F2, "F2"),
    (K::F3, "F3"),
    (K::F4, "F4"),
    (K::F5, "F5"),
    (K::F6, "F6"),
    (K::F7, "F7"),
    (K::F8, "F8"),
    (K::F9, "F9"),
    (K::F10, "F10"),
    (K::F11, "F11"),
    (K::F12, "F12"),
];

/// Il tasto si può assegnare? (Esc no: apre e chiude sempre il menu.)
pub fn assegnabile(k: KeyCode) -> bool {
    TASTI.iter().any(|t| t.0 == k)
}

fn da_testo(t: &str) -> Option<KeyCode> {
    TASTI.iter().map(|t| t.0).find(|k| format!("{k:?}") == t)
}

/// I tasti in uso adesso.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Tastiera(BTreeMap<Azione, [Option<KeyCode>; 2]>);

impl Default for Tastiera {
    fn default() -> Self {
        Self(
            Azione::TUTTE
                .into_iter()
                .map(|a| (a, a.di_solito()))
                .collect(),
        )
    }
}

impl Tastiera {
    /// Dai tasti salvati; quelli che non si capiscono si ignorano.
    pub fn da_impostazioni(salvati: &BTreeMap<String, String>) -> Self {
        let mut t = Self::default();
        for a in Azione::TUTTE {
            if let Some(s) = salvati.get(a.chiave()) {
                let mut nomi = s.split_whitespace().map(da_testo);
                t.0.insert(a, [nomi.next().flatten(), nomi.next().flatten()]);
            }
        }
        t
    }

    /// Solo le azioni diverse dal solito.
    pub fn in_impostazioni(&self) -> BTreeMap<String, String> {
        self.0
            .iter()
            .filter(|(a, k)| **k != a.di_solito())
            .map(|(a, k)| {
                let nomi: Vec<String> = k.iter().flatten().map(|k| format!("{k:?}")).collect();
                (a.chiave().to_string(), nomi.join(" "))
            })
            .collect()
    }

    pub fn tasti(&self, a: Azione) -> [Option<KeyCode>; 2] {
        self.0.get(&a).copied().unwrap_or_default()
    }

    /// Tenuto premuto.
    pub fn premuto(&self, tasti: &ButtonInput<KeyCode>, a: Azione) -> bool {
        self.tasti(a)
            .into_iter()
            .flatten()
            .any(|k| tasti.pressed(k))
    }
    /// Premuto in questo momento.
    pub fn appena(&self, tasti: &ButtonInput<KeyCode>, a: Azione) -> bool {
        self.tasti(a)
            .into_iter()
            .flatten()
            .any(|k| tasti.just_pressed(k))
    }

    /// Mette un tasto a un'azione (posto 0 o 1). Se lo usava un'altra azione, a quella si toglie e si ritorna qual è.
    pub fn assegna(&mut self, a: Azione, posto: usize, k: KeyCode) -> Option<Azione> {
        let mut tolto = None;
        for (b, t) in &mut self.0 {
            for s in t.iter_mut() {
                if *s == Some(k) {
                    *s = None;
                    if *b != a {
                        tolto = Some(*b);
                    }
                }
            }
        }
        if let Some(t) = self.0.get_mut(&a) {
            t[posto.min(1)] = Some(k);
        }
        // un'azione non resta con il primo posto vuoto e il secondo pieno
        for t in self.0.values_mut() {
            if t[0].is_none() {
                t.swap(0, 1);
            }
        }
        tolto
    }
}

/// Come si chiamano davvero i tasti su questa tastiera: su quelle svizzere Y e Z sono scambiate rispetto a quelle
/// americane. Si impara dai tasti premuti.
#[derive(Resource, Default)]
pub struct Etichette(HashMap<KeyCode, String>);

impl Etichette {
    pub fn impara(&mut self, k: KeyCode, scritto: &str) {
        let mut c = scritto.chars();
        if let (Some(l), None) = (c.next(), c.next())
            && (l.is_alphabetic() || l.is_ascii_punctuation())
            && !matches!(k, K::Space)
            && !format!("{k:?}").starts_with("Numpad")
        {
            self.0.insert(k, l.to_uppercase().collect());
        }
    }
    pub fn nome(&self, k: KeyCode) -> String {
        if let Some(n) = self.0.get(&k) {
            return n.clone();
        }
        TASTI
            .iter()
            .find(|t| t.0 == k)
            .map_or_else(|| "?".into(), |t| t.1.to_string())
    }
    /// Solo il primo tasto dell'azione.
    pub fn nome_primo(&self, t: &Tastiera, a: Azione) -> String {
        t.tasti(a)[0].map_or_else(|| "nessuno".into(), |k| self.nome(k))
    }
    /// Per esempio "W o Freccia su"; "nessuno" se l'azione non ha tasti.
    pub fn di(&self, t: &Tastiera, a: Azione) -> String {
        let v: Vec<String> = t
            .tasti(a)
            .into_iter()
            .flatten()
            .map(|k| self.nome(k))
            .collect();
        if v.is_empty() {
            "nessuno".into()
        } else {
            v.join(" o ")
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn i_tasti_di_sempre_non_si_ripetono() {
        let mut visti = std::collections::HashSet::new();
        for a in Azione::TUTTE {
            for k in a.di_solito().into_iter().flatten() {
                assert!(visti.insert(k), "{k:?} usato due volte");
                assert!(assegnabile(k), "{k:?} senza nome");
            }
        }
        assert!(!assegnabile(K::Escape));
    }

    #[test]
    fn andata_e_ritorno() {
        let mut t = Tastiera::default();
        assert!(
            t.in_impostazioni().is_empty(),
            "si salvano solo le differenze"
        );
        assert_eq!(t.assegna(Azione::Gas, 0, K::KeyK), Some(Azione::Cantone));
        assert_eq!(t.tasti(Azione::Gas), [Some(K::KeyK), Some(K::ArrowUp)]);
        assert_eq!(t.tasti(Azione::Cantone), [None, None]);
        let salvati = t.in_impostazioni();
        assert_eq!(salvati.len(), 2);
        assert_eq!(salvati["gas"], "KeyK ArrowUp");
        assert_eq!(Tastiera::da_impostazioni(&salvati), t);
    }

    #[test]
    fn primo_posto_mai_vuoto() {
        let mut t = Tastiera::default();
        assert_eq!(t.assegna(Azione::Garage, 0, K::KeyW), Some(Azione::Gas));
        assert_eq!(t.tasti(Azione::Gas), [Some(K::ArrowUp), None]);
        // lo stesso tasto sulla stessa azione non toglie niente a nessuno
        assert_eq!(t.assegna(Azione::Garage, 1, K::KeyW), None);
        assert_eq!(t.tasti(Azione::Garage), [Some(K::KeyW), None]);
    }

    #[test]
    fn file_strano() {
        let mut m = BTreeMap::new();
        m.insert("gas".to_string(), "Pippo KeyL".to_string());
        m.insert("volare".to_string(), "KeyV".to_string());
        let t = Tastiera::da_impostazioni(&m);
        assert_eq!(t.tasti(Azione::Gas), [None, Some(K::KeyL)]);
        assert_eq!(t.tasti(Azione::Freno), Azione::Freno.di_solito());
    }

    #[test]
    fn nomi_dalla_tastiera_vera() {
        let mut e = Etichette::default();
        assert_eq!(e.nome(K::KeyY), "Y");
        e.impara(K::KeyY, "z");
        e.impara(K::Numpad4, "4");
        assert_eq!(e.nome(K::KeyY), "Z");
        assert_eq!(e.nome(K::Numpad4), "Tastierino 4");
        assert_eq!(e.di(&Tastiera::default(), Azione::Mappa), "P o N");
    }
}
