//! Le scelte di chi gioca: profilo grafico, effetti, suono, telecamera, tasti, ultima partita. Si salvano in un file
//! JSON leggibile; un campo che manca o che non si capisce torna al suo valore normale, mai un errore a chi gioca.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum Profilo {
    Bassa,
    Media,
    #[default]
    UltraPortatile,
    Alta,
    Ultra,
}

impl Profilo {
    pub const TUTTI: [Self; 5] = [
        Self::Bassa,
        Self::Media,
        Self::UltraPortatile,
        Self::Alta,
        Self::Ultra,
    ];
    pub fn nome(self) -> &'static str {
        match self {
            Self::Bassa => "Bassa",
            Self::Media => "Media",
            Self::UltraPortatile => "Ultra portatile",
            Self::Alta => "Alta",
            Self::Ultra => "Ultra",
        }
    }
    pub fn chiave(self) -> &'static str {
        match self {
            Self::Bassa => "bassa",
            Self::Media => "media",
            Self::UltraPortatile => "ultra_portatile",
            Self::Alta => "alta",
            Self::Ultra => "ultra",
        }
    }
    pub fn da_chiave(c: &str) -> Option<Self> {
        Self::TUTTI.into_iter().find(|p| p.chiave() == c)
    }
}

/// Gli effetti che si spengono uno per uno. Da spenti non costano niente.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Effetto {
    Ombre,
    OmbreMonti,
    OmbreCase,
    Occlusione,
    Riflessi,
    Nuvole,
    Foschia,
    Bagliore,
    Stanze,
    Erba,
    Particelle,
    Segni,
    Gocce,
    SfocaturaMovimento,
    Grana,
    Nitidezza,
}

impl Effetto {
    pub const TUTTI: [Self; 16] = [
        Self::Ombre,
        Self::OmbreMonti,
        Self::OmbreCase,
        Self::Occlusione,
        Self::Riflessi,
        Self::Nuvole,
        Self::Foschia,
        Self::Bagliore,
        Self::Stanze,
        Self::Erba,
        Self::Particelle,
        Self::Segni,
        Self::Gocce,
        Self::SfocaturaMovimento,
        Self::Grana,
        Self::Nitidezza,
    ];
    pub fn nome(self) -> &'static str {
        match self {
            Self::Ombre => "Ombre vicine",
            Self::OmbreMonti => "Ombre dei monti e delle case lontane",
            Self::OmbreCase => "Ombre delle case",
            Self::Occlusione => "Ombre negli angoli",
            Self::Riflessi => "Riflessi sul bagnato e sull'acqua",
            Self::Nuvole => "Nuvole",
            Self::Foschia => "Foschia con raggi di luce",
            Self::Bagliore => "Bagliore delle luci",
            Self::Stanze => "Stanze dietro i vetri",
            Self::Erba => "Erba",
            Self::Particelle => "Fumo, polvere e spruzzi",
            Self::Segni => "Segni delle gomme",
            Self::Gocce => "Gocce sulla visiera",
            Self::SfocaturaMovimento => "Sfocatura di movimento",
            Self::Grana => "Grana della pellicola",
            Self::Nitidezza => "Nitidezza",
        }
    }
    fn di_solito(self) -> bool {
        // la grana è questione di gusti: si accende da sé
        !matches!(self, Self::Grana)
    }
}

/// Risoluzione interna.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Scala {
    /// Cambia da sola per tenere gli FPS.
    #[default]
    Dinamica,
    /// Sempre la stessa, in rapporto allo schermo.
    Fissa(f32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grafica {
    /// `None` = al primo avvio lo sceglie il gioco.
    pub profilo: Option<Profilo>,
    /// Solo quelli diversi dal solito.
    pub effetti: BTreeMap<Effetto, bool>,
    pub scala: Scala,
    /// 0 = nessun limite.
    pub limite_fps: u32,
    pub sincronia: bool,
    pub schermo_intero: bool,
    /// Correzione della luminosità, in diaframmi.
    pub luminosita: f32,
}

impl Default for Grafica {
    fn default() -> Self {
        Self {
            profilo: None,
            effetti: BTreeMap::new(),
            scala: Scala::Dinamica,
            limite_fps: 0,
            sincronia: true,
            schermo_intero: false,
            luminosita: 0.0,
        }
    }
}

impl Grafica {
    pub fn profilo(&self) -> Profilo {
        self.profilo.unwrap_or_default()
    }
    pub fn acceso(&self, e: Effetto) -> bool {
        self.effetti.get(&e).copied().unwrap_or(e.di_solito())
    }
    pub fn imposta(&mut self, e: Effetto, acceso: bool) {
        if acceso == e.di_solito() {
            self.effetti.remove(&e);
        } else {
            self.effetti.insert(e, acceso);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suono {
    pub generale: f32,
    pub motore: f32,
    pub ambiente: f32,
    pub interfaccia: f32,
    pub muto: bool,
    /// Voce arricchita della SM 450: solo se chi gioca la sceglie.
    pub voce_ricca: bool,
}

impl Default for Suono {
    fn default() -> Self {
        Self {
            generale: 0.8,
            motore: 1.0,
            ambiente: 1.0,
            interfaccia: 0.7,
            muto: false,
            voce_ricca: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Telecamera {
    /// Quanto si allarga il campo visivo con la velocità (0 = mai).
    pub campo: f32,
    pub vibrazione: f32,
    /// Quanto si sfoca il movimento (0-1), se l'effetto è acceso.
    pub sfocatura: f32,
    pub campo_base: f32,
}

impl Default for Telecamera {
    fn default() -> Self {
        Self {
            campo: 1.0,
            vibrazione: 1.0,
            sfocatura: 0.5,
            campo_base: 62.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Partita {
    /// Sigla del veicolo (`sm450`…).
    pub veicolo: String,
    /// Partenza in coordinate svizzere LV95 (est, nord): valgono anche se il gioco sposta il suo centro.
    pub partenza: Option<[f64; 2]>,
    pub nome_partenza: String,
    pub ora: f32,
    pub meteo: String,
    pub ciclo: bool,
    pub realistico: bool,
    /// 1-12.
    pub mese: u32,
    /// 0-1.
    pub traffico: f32,
    /// Tasto I acceso l'ultima volta.
    pub mappa_impennate: bool,
}

impl Default for Partita {
    fn default() -> Self {
        Self {
            veicolo: "sm450".into(),
            partenza: None,
            nome_partenza: String::new(),
            ora: 14.0,
            meteo: "sereno".into(),
            ciclo: false,
            realistico: true,
            mese: 8,
            traffico: 0.5,
            mappa_impennate: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schermata {
    /// Strumenti ridotti al minimo.
    pub essenziale: bool,
    pub nascondi_mappa: bool,
    pub mappa_ruota: bool,
    /// Ingrandimento della minimappa: 0 = da lontano, 4 = da vicino.
    pub mappa_zoom: u8,
    /// Grandezza delle scritte: 0 = normale, 1 = grande.
    pub scritte: f32,
    /// Niente vibrazione, allargamenti, sfocature e pannelli che scivolano.
    pub meno_movimento: bool,
    /// Livelli spenti nella mappa grande (chiavi di `sg_ui::mappa::Livello`).
    pub livelli_spenti: Vec<String>,
}

impl Default for Schermata {
    fn default() -> Self {
        Self {
            essenziale: false,
            nascondi_mappa: false,
            mappa_ruota: true,
            mappa_zoom: 2,
            scritte: 0.0,
            meno_movimento: false,
            livelli_spenti: Vec::new(),
        }
    }
}

/// Obiettivo della modalità foto. Si ricorda da una volta all'altra.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Foto {
    /// Lunghezza focale in mm, come su una pellicola da 35 mm.
    pub focale: f32,
    /// Gradi.
    pub inclinazione: f32,
    /// Mette a fuoco da sola quello che sta al centro.
    pub fuoco_da_solo: bool,
    /// Metri.
    pub distanza: f32,
    /// Numero f; 0 = tutto a fuoco.
    pub apertura: f32,
    /// Scatta con il doppio dei punti per lato.
    pub doppia: bool,
}

impl Default for Foto {
    fn default() -> Self {
        Self {
            focale: 35.0,
            inclinazione: 0.0,
            fuoco_da_solo: true,
            distanza: 5.0,
            apertura: 4.0,
            doppia: false,
        }
    }
}

/// Tutte le impostazioni.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Impostazioni {
    pub grafica: Grafica,
    pub suono: Suono,
    pub telecamera: Telecamera,
    pub partita: Partita,
    pub schermata: Schermata,
    pub foto: Foto,
    /// Tasti cambiati da chi gioca: azione → nome del tasto.
    pub tasti: BTreeMap<String, String>,
    /// Garage: opzioni scelte, veicolo → opzione → valore.
    pub garage: BTreeMap<String, BTreeMap<String, String>>,
}

impl Impostazioni {
    /// La telecamera da usare davvero: con «meno movimento» sta ferma, qualunque cosa dicano i cursori.
    pub fn telecamera_vera(&self) -> Telecamera {
        let mut t = self.telecamera.clone();
        if self.schermata.meno_movimento {
            (t.vibrazione, t.campo, t.sfocatura) = (0.0, 0.0, 0.0);
        }
        t
    }

    /// All'avvio: il file, o al primo avvio quello che si trova della versione di prima.
    pub fn all_avvio() -> Self {
        let f = file();
        if f.exists() {
            return Self::leggi(&f);
        }
        crate::vecchio::importa(&dati_dei_programmi()).unwrap_or_default()
    }

    /// Legge il file; se manca o è rotto si parte da zero (il file rotto resta accanto, con `.rotto`).
    pub fn leggi(file: &Path) -> Self {
        let Ok(testo) = std::fs::read_to_string(file) else {
            return Self::default();
        };
        match serde_json::from_str(&testo) {
            Ok(i) => i,
            Err(_) => {
                // si salvano le parti ancora buone
                let _ = std::fs::copy(file, file.with_extension("rotto"));
                let v: serde_json::Value = serde_json::from_str(&testo).unwrap_or_default();
                let mut i = Self::default();
                let parte = |n: &str| v.get(n).cloned().unwrap_or_default();
                if let Ok(x) = serde_json::from_value(parte("grafica")) {
                    i.grafica = x;
                }
                if let Ok(x) = serde_json::from_value(parte("suono")) {
                    i.suono = x;
                }
                if let Ok(x) = serde_json::from_value(parte("telecamera")) {
                    i.telecamera = x;
                }
                if let Ok(x) = serde_json::from_value(parte("partita")) {
                    i.partita = x;
                }
                if let Ok(x) = serde_json::from_value(parte("schermata")) {
                    i.schermata = x;
                }
                if let Ok(x) = serde_json::from_value(parte("foto")) {
                    i.foto = x;
                }
                if let Ok(x) = serde_json::from_value(parte("tasti")) {
                    i.tasti = x;
                }
                i
            }
        }
    }

    /// Scrive su un file a parte e poi lo scambia: se va via la corrente resta quello di prima.
    pub fn scrivi(&self, file: &Path) -> std::io::Result<()> {
        if let Some(c) = file.parent() {
            std::fs::create_dir_all(c)?;
        }
        let testo = serde_json::to_string_pretty(self)?;
        let nuovo = file.with_extension("nuovo");
        std::fs::write(&nuovo, testo)?;
        std::fs::rename(&nuovo, file)
    }
}

/// Cartella personale del gioco: impostazioni, regioni scaricate, risultati del benchmark.
/// La versione portatile (file `portatile.txt` accanto al programma) tiene tutto nella propria cartella.
pub fn cartella() -> PathBuf {
    if let Ok(c) = std::env::var("SG_CARTELLA") {
        return c.into();
    }
    if let Some(accanto) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
        && accanto.join("portatile.txt").is_file()
    {
        return accanto.join("Dati personali");
    }
    dati_dei_programmi().join("Swissgass")
}

/// Dove il sistema fa tenere ai programmi i dati di chi li usa.
fn dati_dei_programmi() -> PathBuf {
    let da = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        da("APPDATA")
    } else if cfg!(target_os = "macos") {
        da("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        da("XDG_CONFIG_HOME").or_else(|| da("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
}

/// Dove si mettono le regioni scaricate ([`crate::scarico`]). Il gioco le legge all'avvio insieme a quelle installate, e a
/// parità di regione preferisce queste.
pub fn cartella_scaricate() -> PathBuf {
    cartella().join("regioni")
}

pub fn file() -> PathBuf {
    cartella().join("impostazioni.json")
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn giro_completo() {
        let mut i = Impostazioni::default();
        i.grafica.imposta(Effetto::Nuvole, false);
        i.grafica.profilo = Some(Profilo::Alta);
        i.partita.partenza = Some([2_704_804.0, 1_114_018.0]);
        i.tasti.insert("gas".into(), "KeyW".into());
        let c = std::env::temp_dir().join(format!("sg_imp_{}", std::process::id()));
        let f = c.join("impostazioni.json");
        i.scrivi(&f).unwrap();
        assert_eq!(Impostazioni::leggi(&f), i);
        assert!(!i.grafica.acceso(Effetto::Nuvole));
        // riaccendere toglie la riga: il file resta corto
        i.grafica.imposta(Effetto::Nuvole, true);
        assert!(i.grafica.effetti.is_empty());
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn file_rotto_non_ferma_il_gioco() {
        let c = std::env::temp_dir().join(format!("sg_rotto_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let f = c.join("impostazioni.json");
        std::fs::write(
            &f,
            r#"{"grafica":{"profilo":"fantastica"},"suono":{"generale":0.3}}"#,
        )
        .unwrap();
        let i = Impostazioni::leggi(&f);
        assert_eq!(i.suono.generale, 0.3);
        assert_eq!(i.grafica, Grafica::default());
        std::fs::write(&f, "{ mezzo file").unwrap();
        assert_eq!(Impostazioni::leggi(&f), Impostazioni::default());
        std::fs::remove_dir_all(c).unwrap();
    }
}
