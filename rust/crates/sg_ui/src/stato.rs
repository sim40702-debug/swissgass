//! Cosa si scambiano il gioco e l'interfaccia. Il gioco scrive [`Strumenti`] e [`Avanzamento`], l'interfaccia manda
//! [`Richiesta`]: così questa cassa non conosce la guida, il benchmark o la telecamera, e si fotografa da sola.

use bevy::prelude::*;
use sg_dati::impostazioni::Impostazioni;
use sg_fisica::IdVeicolo;

/// Le scelte di chi gioca. Chi le cambia non deve fare altro: il gioco vede che sono cambiate, le applica e le salva.
#[derive(Resource, Clone, Debug, Default)]
pub struct Scelte(pub Impostazioni);

/// Il gioco è fermo (menu, mappa, garage): la fisica non va avanti e tutto tace.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pausa(pub bool);

/// Qualcuno sta scrivendo del testo (ricerca) o sta scegliendo un tasto: le lettere non sono comandi.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct Digitando(pub bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Scheda {
    #[default]
    Grafica,
    Suono,
    Telecamera,
    Meteo,
    Schermo,
    Tasti,
}

impl Scheda {
    pub const TUTTE: [Self; 6] = [
        Self::Grafica,
        Self::Suono,
        Self::Telecamera,
        Self::Meteo,
        Self::Schermo,
        Self::Tasti,
    ];
    pub fn nome(self) -> &'static str {
        match self {
            Self::Grafica => "Grafica",
            Self::Suono => "Suono",
            Self::Telecamera => "Telecamera",
            Self::Meteo => "Meteo, ora, traffico",
            Self::Schermo => "Strumenti e mappa",
            Self::Tasti => "Comandi",
        }
    }
}

/// Cosa c'è sullo schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Pagina {
    Caricamento,
    #[default]
    Guida,
    Menu,
    Impostazioni(Scheda),
    Mappa,
    Cantone,
    Garage,
    Foto,
    Comandi,
    Attribuzioni,
    /// Cerca, scarica e installa la versione nuova.
    Aggiornamenti,
    /// Risultato del benchmark.
    Esito,
}

/// La pagina aperta e quelle da cui si è arrivati.
#[derive(Resource, Clone, Debug, Default)]
pub struct Schermo {
    pagina: Pagina,
    prima: Vec<Pagina>,
}

impl Schermo {
    pub fn pagina(&self) -> Pagina {
        self.pagina
    }
    /// Quante pagine ci sono sotto a questa.
    pub fn profondita(&self) -> usize {
        self.prima.len()
    }
    /// In guida: niente menu aperti.
    pub fn in_guida(&self) -> bool {
        self.pagina == Pagina::Guida
    }
    pub fn apri(&mut self, p: Pagina) {
        if p == self.pagina {
            return;
        }
        if p == Pagina::Guida {
            self.prima.clear();
        } else if !(matches!(p, Pagina::Impostazioni(_))
            && matches!(self.pagina, Pagina::Impostazioni(_)))
        {
            // da una scheda all'altra non si allunga la strada per tornare
            self.prima.push(self.pagina);
        }
        self.pagina = p;
    }
    /// Al posto della pagina aperta (dalla mappa al garage con un tasto): indietro si torna dove si era prima di tutte e due.
    pub fn scambia(&mut self, p: Pagina) {
        self.pagina = p;
    }
    /// Un passo indietro; da un menu aperto guidando si torna a guidare.
    pub fn indietro(&mut self) {
        self.pagina = self.prima.pop().unwrap_or_default();
        if self.pagina == Pagina::Caricamento {
            self.pagina = Pagina::Guida;
        }
    }
}

/// Quello che il gioco racconta agli strumenti, a ogni fotogramma.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Strumenti {
    pub kmh: f32,
    /// `R`, `A` (automatico) o il numero della marcia.
    pub marcia: String,
    /// Giri tra il minimo (0) e il limitatore (1).
    pub giri: f32,
    pub su_strada: bool,
    /// Nome della via, vuoto se non ne ha.
    pub strada: String,
    pub posizione: [f64; 3],
    /// Direzione: 0 = nord, cresce verso ovest (come `Veicolo::angolo`).
    pub angolo: f64,
    pub mappa_impennate: bool,
    pub caduta: Option<Caduta>,
    pub veicolo: Option<IdVeicolo>,
    /// Ora del gioco adesso (0-24) e se è notte (0-1).
    pub ora: f32,
    pub notte: f32,
    /// Vista dal casco: gli strumenti si fanno piccoli e lasciano libero il manubrio.
    pub casco: bool,
    /// Testo mentre gira il benchmark: gli altri strumenti spariscono.
    pub prova: Option<String>,
}

/// Da mostrare al centro finché si è a terra.
#[derive(Clone, Debug, PartialEq)]
pub struct Caduta {
    pub motivo: String,
    pub kmh: f64,
    pub gravita: sg_fisica::Gravita,
}

/// A che punto è il caricamento (0-1) e cosa si sta facendo.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Avanzamento {
    pub parte: f32,
    pub testo: String,
    pub finito: bool,
    /// Da quanti secondi si carica.
    pub secondi: f32,
    /// Qualcosa non va e bisogna dirlo a chi gioca: in rosso, con parole semplici.
    pub errore: Option<String>,
}

impl Default for Avanzamento {
    fn default() -> Self {
        Self {
            parte: 0.0,
            testo: "Apro i dati del Ticino".into(),
            finito: false,
            secondi: 0.0,
            errore: None,
        }
    }
}

/// Una riga del risultato del benchmark.
#[derive(Clone, Debug, Default)]
pub struct RigaEsito {
    pub nome: String,
    pub fps: f32,
    pub media_ms: f32,
    pub p99_ms: f32,
    pub blocchi: usize,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Risultato {
    pub righe: Vec<RigaEsito>,
    /// Dove sta il file completo.
    pub file: String,
    /// Il testo completo, da copiare.
    pub testo: String,
}

/// A che punto sono gli aggiornamenti. Lo scrive il gioco.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum Aggiornamento {
    /// Non si è ancora cercato.
    #[default]
    Fermo,
    Cerco,
    /// Nessuna versione pubblicata, o nessuna più nuova di questa.
    Niente(String),
    Nuova {
        versione: String,
        note: String,
        megabyte: u32,
        /// Perché qui non si installa da sola; vuoto = si può.
        a_mano: String,
    },
    /// Parti 0-100.
    Scarico(u8),
    /// Scaricata e controllata: si installa solo se chi gioca dice di sì.
    Pronta(String),
    Installo,
    Errore(String),
}

impl Aggiornamento {
    /// Da segnalare nel menu.
    pub fn nota(&self) -> String {
        match self {
            Self::Nuova { versione, .. } => format!("c'è la {versione}"),
            Self::Scarico(n) => format!("{n} %"),
            Self::Pronta(_) => "da installare".into(),
            _ => String::new(),
        }
    }
}

/// Regioni che non sono su questo computer. Lo scrive il gioco.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Regioni {
    pub stati: std::collections::BTreeMap<String, StatoRegione>,
    /// Perché l'elenco non c'è (ancora).
    pub nota: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StatoRegione {
    /// Megabyte.
    DaScaricare(u32),
    InFila,
    /// Parti 0-100.
    Scarico(u8),
    /// Cominciata e fermata: riprende da dove era.
    Ferma(u32),
    /// Sul disco e pronta.
    Arrivata,
    Errore(String),
}

impl StatoRegione {
    /// Cosa dire, e il pulsante (testo, vero = scarica, falso = ferma).
    pub fn racconto(&self) -> (String, Option<(&'static str, bool)>) {
        match self {
            Self::DaScaricare(m) => (
                format!("Questa regione si può scaricare: {m} MB."),
                Some(("Scarica", true)),
            ),
            Self::InFila => (
                "In attesa: prima finisce l'altra.".into(),
                Some(("Togli", false)),
            ),
            Self::Scarico(n) => (format!("Scarico la regione: {n} %"), Some(("Ferma", false))),
            Self::Ferma(m) => (
                format!("Scaricamento fermo ({m} MB in tutto): riprende da dove era."),
                Some(("Riprendi", true)),
            ),
            Self::Arrivata => ("Regione scaricata: ora puoi partire da qui.".into(), None),
            Self::Errore(e) => (e.clone(), Some(("Riprova", true))),
        }
    }
}

/// Quello che l'interfaccia chiede al gioco.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Richiesta {
    /// Metti il veicolo sulla strada più vicina a questo punto (coordinate del gioco).
    Parti {
        x: f64,
        z: f64,
    },
    CambiaVeicolo(IdVeicolo),
    Benchmark,
    MisuraScheda,
    CercaAggiornamenti,
    ScaricaAggiornamento,
    InstallaAggiornamento,
    /// Apre nel browser la pagina delle versioni.
    PaginaVersioni,
    /// Quali regioni si possono scaricare (si chiede aprendo la mappa del Ticino).
    ElencoRegioni,
    ScaricaRegione(String),
    FermaRegione(String),
    /// Copia il risultato del benchmark negli appunti.
    CopiaRisultato,
    /// Scatta la fotografia.
    Scatta,
    Esci,
}

/// Un suono dei menu.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suonino {
    /// Ci si sposta su una voce.
    Passa,
    Conferma,
    Indietro,
    /// Qui non si può.
    Errore,
}

/// Modalità foto: quello che il gioco racconta al pannello, e quello che il pannello chiede.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct StatoFoto {
    /// Il pannello è nascosto: resta solo la scena.
    pub nascosto: bool,
    /// Per un attimo non si vede niente dell'interfaccia: si sta scattando.
    pub pulita: bool,
    /// Quanto l'immagine è rifinita, 0-1.
    pub rifinita: f32,
    /// Distanza (m) di ciò che sta al centro.
    pub al_centro: f32,
    /// Scatto a risoluzione doppia in corso, 0-1.
    pub scatto: Option<f32>,
}

/// Colori che il modello scelto lascia cambiare: chiave della voce e nome da mostrare. Lo riempie il gioco.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Tingibili(pub Vec<String>);

/// Punto d'attacco per la telecamera del garage: quando è attiva il gioco le fa girare attorno al veicolo.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct VistaGarage {
    pub attiva: bool,
    /// Giro attorno al veicolo in radianti, spostato trascinando con il mouse.
    pub angolo: f32,
}

/// Scritte brevi in alto ("Partenza salvata", "Suono spento"…).
#[derive(Resource, Default)]
pub struct Avvisi {
    pub(crate) coda: Vec<(String, f32)>,
}

impl Avvisi {
    /// L'ultimo avviso ancora da mostrare o in vista.
    pub fn ultimo(&self) -> Option<&str> {
        self.coda.last().map(|a| a.0.as_str())
    }
    pub fn di(&mut self, testo: impl Into<String>) {
        let t = testo.into();
        // lo stesso avviso non si ripete: si allunga
        self.coda.retain(|a| a.0 != t);
        self.coda.push((t, 0.0));
        if self.coda.len() > 3 {
            self.coda.remove(0);
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn avanti_e_indietro() {
        let mut s = Schermo::default();
        s.apri(Pagina::Menu);
        s.apri(Pagina::Impostazioni(Scheda::Grafica));
        s.apri(Pagina::Impostazioni(Scheda::Suono));
        s.indietro();
        assert_eq!(s.pagina(), Pagina::Menu);
        s.indietro();
        assert!(s.in_guida());
        s.indietro();
        assert!(s.in_guida(), "più indietro di così non si va");
        s.apri(Pagina::Mappa);
        s.apri(Pagina::Guida);
        s.apri(Pagina::Garage);
        s.scambia(Pagina::Cantone);
        s.indietro();
        assert!(s.in_guida());
    }

    #[test]
    fn avvisi_senza_doppioni() {
        let mut a = Avvisi::default();
        for t in ["uno", "due", "uno", "tre", "quattro"] {
            a.di(t);
        }
        let v: Vec<_> = a.coda.iter().map(|a| a.0.as_str()).collect();
        assert_eq!(v, ["uno", "tre", "quattro"]);
    }
}
