//! Gli otto veicoli: prestazioni da `moto_modelli.js`, misure dai `.json` dei modelli (vedi `modelli3d.js`).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IdVeicolo {
    Sm450,
    Sm690,
    Strada700,
    Naked890,
    Sport1000,
    Enduro450,
    Scooter125,
    DriftGt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoVeicolo {
    Moto,
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheda {
    pub id: IdVeicolo,
    /// Nome breve usato nei salvataggi e nei dati (`sm450`…).
    pub sigla: &'static str,
    pub nome: &'static str,
    pub categoria: &'static str,
    pub motore: &'static str,
    /// Radice dei file del modello 3D (`SM450`…).
    pub modello: &'static str,
    pub tipo: TipoVeicolo,
    pub cv: f64,
    pub kg: f64,
    /// Velocità massima in km/h.
    pub vmax: f64,
    /// Frenata massima in m/s².
    pub frenata: f64,
    pub agilita: f64,
    /// Piega massima in radianti.
    pub piega_max: f64,
    /// Velocità massima sul prato in km/h.
    pub fuoristrada: f64,
    /// Fine di ogni marcia come parte della velocità massima.
    pub marce: &'static [f64],
    pub minimo: f64,
    pub limitatore: f64,
    pub cilindri: u8,
    /// Distanza tra i perni delle ruote.
    pub passo: f64,
    pub raggio_davanti: f64,
    pub raggio_dietro: f64,
    /// Distanza tra le ruote di destra e di sinistra (0 per le moto).
    pub carreggiata: f64,
    /// Bacino del pilota rispetto al centro del veicolo a terra (x destra, y alto, z indietro).
    pub posto_pilota: [f64; 3],
}

/// Ordine del garage.
pub const ORDINE: [IdVeicolo; 8] = [
    IdVeicolo::Sm450,
    IdVeicolo::Sm690,
    IdVeicolo::Strada700,
    IdVeicolo::Naked890,
    IdVeicolo::Sport1000,
    IdVeicolo::Enduro450,
    IdVeicolo::Scooter125,
    IdVeicolo::DriftGt,
];

/// Posto del pilota: `bacino` metri davanti e sopra il perno della ruota dietro.
const fn posto(passo: f64, raggio_dietro: f64, bacino: [f64; 2]) -> [f64; 3] {
    [0.0, raggio_dietro + bacino[1], passo / 2.0 - bacino[0]]
}

static SM450: Scheda = Scheda {
    id: IdVeicolo::Sm450,
    sigla: "sm450",
    nome: "MRW SM 450",
    categoria: "Supermotard (disegno di Simone)",
    motore: "Monocilindrico 450 cc",
    modello: "SM450",
    tipo: TipoVeicolo::Moto,
    cv: 60.0,
    kg: 128.0,
    vmax: 180.0,
    frenata: 10.5,
    agilita: 2.5,
    piega_max: 0.85,
    fuoristrada: 70.0,
    marce: &[0.30, 0.45, 0.58, 0.72, 0.86, 1.0],
    minimo: 1800.0,
    limitatore: 11000.0,
    cilindri: 1,
    passo: 1.48,
    raggio_davanti: 0.30,
    raggio_dietro: 0.31,
    carreggiata: 0.0,
    posto_pilota: posto(1.48, 0.31, [0.55, 0.76]),
};
static SM690: Scheda = Scheda {
    id: IdVeicolo::Sm690,
    sigla: "sm690",
    nome: "MRW SM 690",
    categoria: "Supermotard",
    motore: "Monocilindrico 690 cc",
    modello: "SM690",
    tipo: TipoVeicolo::Moto,
    cv: 74.0,
    kg: 150.0,
    vmax: 195.0,
    frenata: 10.5,
    agilita: 2.4,
    piega_max: 0.85,
    fuoristrada: 60.0,
    marce: &[0.30, 0.44, 0.57, 0.70, 0.84, 1.0],
    minimo: 1600.0,
    limitatore: 9200.0,
    cilindri: 1,
    passo: 1.48,
    raggio_davanti: 0.31,
    raggio_dietro: 0.31,
    carreggiata: 0.0,
    posto_pilota: posto(1.48, 0.31, [0.55, 0.76]),
};
static STRADA700: Scheda = Scheda {
    id: IdVeicolo::Strada700,
    sigla: "strada700",
    nome: "MRW Strada 700",
    categoria: "Stradale",
    motore: "Bicilindrico 700 cc",
    modello: "STRADA700",
    tipo: TipoVeicolo::Moto,
    cv: 75.0,
    kg: 195.0,
    vmax: 205.0,
    frenata: 9.5,
    agilita: 1.9,
    piega_max: 0.85,
    fuoristrada: 35.0,
    marce: &[0.27, 0.41, 0.54, 0.68, 0.84, 1.0],
    minimo: 1300.0,
    limitatore: 9500.0,
    cilindri: 2,
    passo: 1.45,
    raggio_davanti: 0.31,
    raggio_dietro: 0.32,
    carreggiata: 0.0,
    posto_pilota: posto(1.45, 0.32, [0.38, 0.63]),
};
static NAKED890: Scheda = Scheda {
    id: IdVeicolo::Naked890,
    sigla: "naked890",
    nome: "MRW Naked 890",
    categoria: "Naked",
    motore: "Bicilindrico 890 cc",
    modello: "NAKED890",
    tipo: TipoVeicolo::Moto,
    cv: 115.0,
    kg: 185.0,
    vmax: 230.0,
    frenata: 10.5,
    agilita: 2.0,
    piega_max: 0.9,
    fuoristrada: 40.0,
    marce: &[0.28, 0.42, 0.55, 0.68, 0.83, 1.0],
    minimo: 1400.0,
    limitatore: 10500.0,
    cilindri: 2,
    passo: 1.42,
    raggio_davanti: 0.31,
    raggio_dietro: 0.32,
    carreggiata: 0.0,
    posto_pilota: posto(1.42, 0.32, [0.45, 0.65]),
};
static SPORT1000: Scheda = Scheda {
    id: IdVeicolo::Sport1000,
    sigla: "sport1000",
    nome: "MRW Sport 1000 RR",
    categoria: "Sportiva",
    motore: "Quattro cilindri 1000 cc",
    modello: "SPORT1000",
    tipo: TipoVeicolo::Moto,
    cv: 205.0,
    kg: 200.0,
    vmax: 360.0,
    frenata: 11.5,
    agilita: 1.6,
    piega_max: 1.0,
    fuoristrada: 30.0,
    marce: &[0.33, 0.47, 0.60, 0.72, 0.86, 1.0],
    minimo: 1500.0,
    limitatore: 14000.0,
    cilindri: 4,
    passo: 1.4,
    raggio_davanti: 0.31,
    raggio_dietro: 0.32,
    carreggiata: 0.0,
    posto_pilota: posto(1.4, 0.32, [0.5, 0.67]),
};
static ENDURO450: Scheda = Scheda {
    id: IdVeicolo::Enduro450,
    sigla: "enduro450",
    nome: "MRW Enduro 450",
    categoria: "Enduro",
    motore: "Monocilindrico 450 cc",
    modello: "ENDURO450",
    tipo: TipoVeicolo::Moto,
    cv: 55.0,
    kg: 115.0,
    vmax: 150.0,
    frenata: 8.5,
    agilita: 2.3,
    piega_max: 0.75,
    fuoristrada: 95.0,
    marce: &[0.25, 0.38, 0.52, 0.67, 0.83, 1.0],
    minimo: 1700.0,
    limitatore: 11500.0,
    cilindri: 1,
    passo: 1.48,
    raggio_davanti: 0.37,
    raggio_dietro: 0.35,
    carreggiata: 0.0,
    posto_pilota: posto(1.48, 0.35, [0.55, 0.76]),
};
static SCOOTER125: Scheda = Scheda {
    id: IdVeicolo::Scooter125,
    sigla: "scooter125",
    nome: "MRW Scooter 125",
    categoria: "Scooter",
    motore: "Monocilindrico 125 cc, automatico",
    modello: "SCOOTER125",
    tipo: TipoVeicolo::Moto,
    cv: 15.0,
    kg: 140.0,
    vmax: 105.0,
    frenata: 7.5,
    agilita: 2.5,
    piega_max: 0.65,
    fuoristrada: 30.0,
    marce: &[1.0],
    minimo: 1700.0,
    limitatore: 9000.0,
    cilindri: 1,
    passo: 1.33,
    raggio_davanti: 0.24,
    raggio_dietro: 0.24,
    carreggiata: 0.0,
    posto_pilota: posto(1.33, 0.24, [0.3, 0.69]),
};
static DRIFTGT: Scheda = Scheda {
    id: IdVeicolo::DriftGt,
    sigla: "driftgt",
    nome: "MRW Drift GT",
    categoria: "Macchina da drift (trazione dietro)",
    motore: "Sei cilindri 3.0 turbo",
    modello: "DRIFTGT",
    tipo: TipoVeicolo::Auto,
    cv: 340.0,
    kg: 1280.0,
    vmax: 250.0,
    frenata: 10.0,
    agilita: 1.5,
    piega_max: 0.0,
    fuoristrada: 60.0,
    marce: &[0.22, 0.36, 0.5, 0.66, 0.82, 1.0],
    minimo: 900.0,
    limitatore: 7800.0,
    cilindri: 6,
    passo: 2.55,
    raggio_davanti: 0.32,
    raggio_dietro: 0.32,
    carreggiata: 1.52,
    // il pilota siede a sinistra
    posto_pilota: [-0.38, 0.32 + 0.18, 2.55 / 2.0 - 1.05],
};

impl IdVeicolo {
    pub fn scheda(self) -> &'static Scheda {
        match self {
            Self::Sm450 => &SM450,
            Self::Sm690 => &SM690,
            Self::Strada700 => &STRADA700,
            Self::Naked890 => &NAKED890,
            Self::Sport1000 => &SPORT1000,
            Self::Enduro450 => &ENDURO450,
            Self::Scooter125 => &SCOOTER125,
            Self::DriftGt => &DRIFTGT,
        }
    }
    pub fn da_sigla(sigla: &str) -> Option<Self> {
        ORDINE.into_iter().find(|id| id.scheda().sigla == sigla)
    }
}

impl Scheda {
    /// Accelerazione massima (m/s²): potenza / peso, ma al massimo 11.
    pub fn accelerazione_max(&self) -> f64 {
        (3.0 + 14.0 * (self.cv / self.kg)).min(11.0)
    }
    pub fn auto(&self) -> bool {
        self.tipo == TipoVeicolo::Auto
    }
}
