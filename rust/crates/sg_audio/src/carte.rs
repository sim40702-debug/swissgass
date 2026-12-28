//! Le "carte" dei motori: i numeri che fanno riconoscere un veicolo dall'altro.

use sg_fisica::IdVeicolo;

/// Una risonanza: frequenza (Hz), quanto è stretta, quanto pesa.
pub(crate) type Risonanza = (f32, f32, f32);

#[derive(Debug)]
pub(crate) struct Carta {
    /// Quando scoppia ogni cilindro, in parti del ciclo di due giri (720 gradi).
    pub scoppi: &'static [f32],
    /// In quale tubo scarica ogni cilindro.
    pub tubo_di: &'static [u8],
    /// Andata e ritorno dell'onda in ogni tubo (secondi): lunghezza doppia / circa 550 m/s nei gas caldi.
    pub tubi: &'static [f32],
    /// Quanto torna indietro dalla bocca del tubo (0-1; il segno si inverte da solo).
    pub riflesso: f32,
    /// Oltre questa frequenza la riflessione si perde.
    pub smorza: f32,
    /// Tratto comune dopo il collettore: andata e ritorno e quanto riflette.
    pub linea: (f32, f32),
    /// Salita dell'impulso (secondi): più è corta, più lo scoppio è secco.
    pub attacco: f32,
    /// Durata dell'impulso: secondi fissi + parte del ciclo.
    pub durata: (f32, f32),
    /// Il pistone che spinge fuori i gas dopo lo scoppio: è la parte bassa e tonda.
    pub spinta: f32,
    /// Quanto le onde forti si "impennano" (saturazione).
    pub grinta: f32,
    /// Taglio del silenziatore: Hz a gas chiuso, Hz in più a gas aperto, Hz in più al limitatore.
    pub silenziatore: (f32, f32, f32),
    /// Sotto questa frequenza la bocca dello scarico irradia sempre meno (6 dB per ottava).
    pub bocca: f32,
    /// Risonanze di scarico e telaio.
    pub corpo: [Risonanza; 3],
    /// Due uscite di lunghezza diversa: larghezza stereo e corpo.
    pub uscite: (f32, f32, f32),
    pub turbolenza: f32,
    pub aspirazione: Risonanza,
    /// Valvole e distribuzione.
    pub meccanica: f32,
    /// Sibilo della catena, della cinghia o del differenziale: Hz per ogni m/s, e peso.
    pub trasmissione: (f32, f32),
    /// Ingranaggi del motore: denti, e peso.
    pub ingranaggi: (f32, f32),
    /// Quanto cambiano gli scoppi tra loro: al minimo, a pieno gas.
    pub irregolare: (f32, f32),
    /// Botti piccole in rilascio, oltre agli scoppiettii.
    pub borbottio: f32,
    pub scoppiettio: f32,
    /// Quanto il cambio toglie gas (cambio rapido).
    pub taglio_cambio: f32,
    pub vibrazione: f32,
    pub turbo: bool,
    /// Porta tutti alla stessa forza (misurata: `examples/misura.rs`).
    pub volume: f32,
}

const MONO: &[f32] = &[0.0];
const UNO: &[u8] = &[0];

/// SM 450, solo per la voce "ricca": sta sotto al suono di oggi, quindi è scuro e senza soffio.
static SM450: Carta = Carta {
    scoppi: MONO,
    tubo_di: UNO,
    tubi: &[0.0062],
    riflesso: 0.45,
    smorza: 900.0,
    linea: (0.0035, 0.2),
    attacco: 0.0006,
    durata: (0.0009, 0.05),
    spinta: 0.6,
    grinta: 0.5,
    silenziatore: (650.0, 1100.0, 500.0),
    bocca: 110.0,
    corpo: [(95.0, 1.5, 0.8), (210.0, 2.0, 0.6), (520.0, 1.8, 0.3)],
    uscite: (0.0041, 0.0049, 0.25),
    turbolenza: 0.0,
    aspirazione: (240.0, 1.4, 0.12),
    meccanica: 0.12,
    trasmissione: (23.0, 0.15),
    ingranaggi: (27.0, 0.0),
    irregolare: (0.12, 0.03),
    borbottio: 0.0,
    scoppiettio: 1.0,
    taglio_cambio: 0.35,
    vibrazione: 0.5,
    turbo: false,
    volume: 0.16,
};

/// Mono grosso: colpi lenti, larghi e bassi.
static SM690: Carta = Carta {
    scoppi: MONO,
    tubo_di: UNO,
    tubi: &[0.0088],
    riflesso: 0.45,
    smorza: 1100.0,
    linea: (0.0052, 0.3),
    attacco: 0.00030,
    durata: (0.0009, 0.040),
    spinta: 0.9,
    grinta: 1.4,
    silenziatore: (900.0, 1700.0, 800.0),
    bocca: 300.0,
    corpo: [(95.0, 1.4, 0.70), (270.0, 1.2, 0.90), (720.0, 1.8, 0.90)],
    uscite: (0.0058, 0.0067, 0.25),
    turbolenza: 0.10,
    aspirazione: (170.0, 1.6, 0.35),
    meccanica: 0.35,
    trasmissione: (22.0, 0.25),
    ingranaggi: (29.0, 0.10),
    irregolare: (0.28, 0.06),
    borbottio: 0.35,
    scoppiettio: 0.8,
    taglio_cambio: 0.4,
    vibrazione: 1.0,
    turbo: false,
    volume: 1.35,
};

/// Bicilindrico a 270 gradi con silenziatore da strada: "tu-tum" rotondo.
static STRADA700: Carta = Carta {
    scoppi: &[0.0, 0.375],
    tubo_di: &[0, 1],
    tubi: &[0.0064, 0.0067],
    riflesso: 0.45,
    smorza: 1200.0,
    linea: (0.0078, 0.35),
    attacco: 0.00035,
    durata: (0.0008, 0.032),
    spinta: 0.7,
    grinta: 0.8,
    silenziatore: (700.0, 1000.0, 700.0),
    bocca: 300.0,
    corpo: [(120.0, 1.4, 0.90), (300.0, 1.6, 0.90), (760.0, 1.8, 0.50)],
    uscite: (0.0036, 0.0036, 0.15),
    turbolenza: 0.06,
    aspirazione: (210.0, 1.4, 0.35),
    meccanica: 0.18,
    trasmissione: (24.0, 0.2),
    ingranaggi: (31.0, 0.08),
    irregolare: (0.16, 0.03),
    borbottio: 0.08,
    scoppiettio: 0.35,
    taglio_cambio: 0.35,
    vibrazione: 0.5,
    turbo: false,
    volume: 0.98,
};

/// Bicilindrico a 285 gradi, scarico corto e aperto: ruvido e nervoso.
static NAKED890: Carta = Carta {
    scoppi: &[0.0, 0.3958],
    tubo_di: &[0, 1],
    tubi: &[0.0043, 0.0049],
    riflesso: 0.52,
    smorza: 2600.0,
    linea: (0.0037, 0.4),
    attacco: 0.00022,
    durata: (0.0006, 0.026),
    spinta: 0.45,
    grinta: 2.4,
    silenziatore: (1300.0, 3000.0, 1700.0),
    bocca: 420.0,
    corpo: [(190.0, 1.6, 0.60), (520.0, 2.0, 1.10), (1500.0, 1.8, 1.00)],
    uscite: (0.0022, 0.0027, 0.3),
    turbolenza: 0.16,
    aspirazione: (330.0, 1.8, 0.7),
    meccanica: 0.4,
    trasmissione: (24.0, 0.25),
    ingranaggi: (33.0, 0.2),
    irregolare: (0.22, 0.05),
    borbottio: 0.3,
    scoppiettio: 0.8,
    taglio_cambio: 0.9,
    vibrazione: 0.35,
    turbo: false,
    volume: 1.4,
};

/// Quattro in linea: scoppi pari ogni 180 gradi, quattro tubi in uno. In alto "urla".
static SPORT1000: Carta = Carta {
    scoppi: &[0.0, 0.25, 0.5, 0.75],
    tubo_di: &[0, 1, 3, 2],
    // quasi uguali: la piccola differenza lascia un filo di ruvido sotto la nota
    tubi: &[0.0021, 0.00222, 0.00226, 0.00215],
    riflesso: 0.58,
    smorza: 5200.0,
    linea: (0.0031, 0.45),
    attacco: 0.00009,
    durata: (0.00022, 0.022),
    spinta: 0.35,
    grinta: 2.2,
    silenziatore: (1300.0, 4600.0, 4600.0),
    bocca: 800.0,
    corpo: [(300.0, 1.4, 0.40), (1150.0, 1.8, 0.90), (3100.0, 2.0, 1.10)],
    uscite: (0.0016, 0.0019, 0.25),
    turbolenza: 0.10,
    aspirazione: (520.0, 2.0, 0.9),
    meccanica: 0.35,
    trasmissione: (26.0, 0.2),
    ingranaggi: (37.0, 0.25),
    irregolare: (0.10, 0.02),
    borbottio: 0.15,
    scoppiettio: 0.7,
    taglio_cambio: 1.0,
    vibrazione: 0.15,
    turbo: false,
    volume: 1.5,
};

/// Mono da cross: scarico corto e aperto, colpo secco, metallico.
static ENDURO450: Carta = Carta {
    scoppi: MONO,
    tubo_di: UNO,
    tubi: &[0.0040],
    riflesso: 0.55,
    smorza: 3200.0,
    linea: (0.0023, 0.3),
    attacco: 0.00012,
    durata: (0.0004, 0.016),
    spinta: 0.35,
    grinta: 3.0,
    silenziatore: (1700.0, 3600.0, 1800.0),
    bocca: 520.0,
    corpo: [(260.0, 1.8, 0.70), (900.0, 1.4, 1.20), (2300.0, 2.0, 1.10)],
    uscite: (0.0019, 0.0019, 0.15),
    turbolenza: 0.16,
    aspirazione: (380.0, 1.6, 0.4),
    meccanica: 0.6,
    trasmissione: (23.0, 0.4),
    ingranaggi: (25.0, 0.2),
    irregolare: (0.30, 0.07),
    borbottio: 0.3,
    scoppiettio: 0.8,
    taglio_cambio: 0.3,
    vibrazione: 0.6,
    turbo: false,
    volume: 2.5,
};

/// Piccolo mono con marmitta chiusa: "purr" stretto, più il fruscio della cinghia.
static SCOOTER125: Carta = Carta {
    scoppi: MONO,
    tubo_di: UNO,
    tubi: &[0.0030],
    riflesso: 0.5,
    smorza: 1000.0,
    linea: (0.0017, 0.5),
    attacco: 0.0005,
    durata: (0.0009, 0.028),
    spinta: 0.12,
    grinta: 0.8,
    silenziatore: (900.0, 700.0, 400.0),
    bocca: 300.0,
    corpo: [(310.0, 3.0, 1.6), (560.0, 3.0, 1.0), (1150.0, 2.5, 0.3)],
    uscite: (0.0012, 0.0012, 0.1),
    turbolenza: 0.05,
    aspirazione: (430.0, 2.5, 0.5),
    meccanica: 0.55,
    trasmissione: (41.0, 1.0),
    ingranaggi: (17.0, 0.25),
    irregolare: (0.18, 0.05),
    borbottio: 0.0,
    scoppiettio: 0.12,
    taglio_cambio: 0.0,
    vibrazione: 0.25,
    turbo: false,
    volume: 1.1,
};

/// Sei in linea turbo: scoppi ogni 120 gradi lisciati dalla turbina, due gruppi da tre, fischio e valvola.
static DRIFTGT: Carta = Carta {
    scoppi: &[0.0, 1.0 / 6.0, 2.0 / 6.0, 0.5, 4.0 / 6.0, 5.0 / 6.0],
    tubo_di: &[0, 1, 0, 1, 0, 1],
    tubi: &[0.0046, 0.0055],
    riflesso: 0.5,
    smorza: 1500.0,
    linea: (0.0112, 0.4),
    attacco: 0.00030,
    durata: (0.0006, 0.026),
    spinta: 0.6,
    grinta: 1.6,
    silenziatore: (650.0, 1500.0, 1300.0),
    bocca: 260.0,
    corpo: [(85.0, 1.3, 1.0), (190.0, 1.6, 0.8), (480.0, 1.8, 0.5)],
    uscite: (0.0044, 0.0051, 0.25),
    turbolenza: 0.14,
    aspirazione: (260.0, 1.4, 0.4),
    meccanica: 0.2,
    trasmissione: (14.0, 0.25),
    ingranaggi: (21.0, 0.05),
    irregolare: (0.10, 0.02),
    borbottio: 0.3,
    scoppiettio: 1.0,
    taglio_cambio: 0.7,
    vibrazione: 0.25,
    turbo: true,
    volume: 1.05,
};

pub(crate) fn carta(id: IdVeicolo) -> &'static Carta {
    match id {
        IdVeicolo::Sm450 => &SM450,
        IdVeicolo::Sm690 => &SM690,
        IdVeicolo::Strada700 => &STRADA700,
        IdVeicolo::Naked890 => &NAKED890,
        IdVeicolo::Sport1000 => &SPORT1000,
        IdVeicolo::Enduro450 => &ENDURO450,
        IdVeicolo::Scooter125 => &SCOOTER125,
        IdVeicolo::DriftGt => &DRIFTGT,
    }
}
