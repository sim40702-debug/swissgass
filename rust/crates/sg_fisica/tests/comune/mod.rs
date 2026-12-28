//! Legge le tracce registrate con `strumenti/tracce/registra.mjs` e i mondi in cui sono state guidate.
#![allow(dead_code, clippy::unwrap_used)]

use serde::Deserialize;
use sg_dati::formato::{Piazza, Regione, Strada, Superficie, TipoStrada};
use sg_fisica::mondo::{EdificioSolido, GrigliaTerreno, LATO_BLOCCO};
use sg_fisica::{Comandi, Danni, IdVeicolo, PuntoStrada, Suolo, SuoloMondo, Tasti, Veicolo};
use std::collections::BTreeMap;
use std::path::Path;

pub const FOTOGRAMMA: f64 = 1.0 / 60.0;

#[derive(Deserialize)]
pub struct Avvio {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dx: f64,
    pub dz: f64,
    pub v: f64,
    pub traverso: f64,
    pub mappa: bool,
}

#[derive(Deserialize)]
pub struct Traccia {
    pub nome: String,
    pub mondo: String,
    pub veicolo: String,
    pub seme: u32,
    pub avvio: Avvio,
    pub passi: usize,
    pub ogni: usize,
    comandi: Vec<u32>,
    pub cadute: Vec<(usize, String, f64)>,
    colonne: BTreeMap<String, Vec<f64>>,
}

/// I tasti di un fotogramma.
#[derive(Clone, Copy)]
pub struct Fotogramma {
    pub comandi: Comandi,
    pub riparti: bool,
    pub mappa: bool,
}

impl Traccia {
    pub fn fotogrammi(&self) -> Vec<Fotogramma> {
        let uno = |bit: u32| {
            let t = |k: u32| bit & (1 << k) != 0;
            Fotogramma {
                comandi: Tasti {
                    su: t(0),
                    giu: t(1),
                    sinistra: t(2),
                    destra: t(3),
                    freno_dietro: t(4),
                    peso_dietro: t(5),
                    peso_avanti: t(6),
                }
                .into(),
                riparti: t(7),
                mappa: t(8),
            }
        };
        self.comandi
            .chunks(2)
            .flat_map(|c| std::iter::repeat_n(uno(c[0]), c[1] as usize))
            .collect()
    }
    /// Valore registrato al campione `k`.
    pub fn valore(&self, colonna: &str, k: usize) -> f64 {
        let c = &self.colonne[colonna];
        if c.len() == 1 { c[0] } else { c[k] }
    }
    pub fn colonne(&self) -> impl Iterator<Item = &str> {
        self.colonne.keys().map(String::as_str)
    }
    pub fn campioni(&self) -> usize {
        self.passi / self.ogni
    }
    pub fn stato(&self, k: usize) -> u32 {
        self.valore("stato", k) as u32
    }
    /// Il veicolo com'era all'inizio della registrazione.
    pub fn veicolo_iniziale(&self) -> Veicolo {
        let id = IdVeicolo::da_sigla(&self.veicolo).unwrap();
        let mut m = Veicolo::new(id, self.seme);
        let a = &self.avvio;
        m.posiziona(PuntoStrada {
            posizione: [a.x, a.y, a.z],
            direzione: [a.dx, a.dz],
        });
        m.velocita = a.v;
        m.direzione = m.angolo - a.traverso;
        m.mappa_impennate = a.mappa;
        m
    }
}

/// Quello che fa gioco.js in un fotogramma, con `parti` passi di fisica al posto di uno.
pub fn fotogramma(
    m: &mut Veicolo,
    danni: &mut Danni,
    f: &Fotogramma,
    parti: usize,
    suolo: &impl Suolo,
    mut caduta: impl FnMut(&Veicolo),
) {
    if f.mappa && m.ha_mappa_impennate() {
        m.mappa_impennate = !m.mappa_impennate;
    }
    for parte in 0..parti {
        if (f.riparti && parte == 0) || m.riparti {
            m.posiziona(suolo.punto_strada_vicino(m.x, m.z).unwrap());
        }
        let dt = FOTOGRAMMA / parti as f64;
        m.passo(&f.comandi, dt, suolo);
        if m.nuova_caduta {
            caduta(m);
        }
        danni.aggiorna(m, dt);
    }
}

/// Lo stesso valore della colonna registrata, letto dal veicolo.
pub fn leggi(m: &Veicolo, d: &Danni, colonna: &str) -> f64 {
    let pilota = m.volo.map(|v| (v.posizione, v.rotazione));
    let (pp, pr) = pilota.unwrap_or_default();
    match colonna {
        "x" => m.x,
        "y" => m.y,
        "z" => m.z,
        "angolo" => m.angolo,
        "velocita" => m.velocita,
        "piega" => m.piega,
        "beccheggio" => m.beccheggio,
        "impennata" => m.impennata,
        "velImpennata" => m.vel_impennata,
        "derapata" => m.derapata,
        "slittamento" => m.slittamento,
        "molla" => m.molla,
        "affondamento" => m.affondamento,
        "vy" => m.vy,
        "gas" => m.gas,
        "sterzoDolce" => m.sterzo_dolce,
        "sterzoVisto" => m.sterzo_visto,
        "giri" => m.giri,
        "marcia" => m.marcia as f64,
        "direzione" => m.direzione,
        "giroAuto" => m.giro_auto,
        "senzaAsfalto" => m.senza_asfalto,
        "caduta" => m.caduta,
        "velocitaUrto" => m.velocita_urto,
        "superficie" => f64::from(m.superficie as u8),
        "stato" => {
            let bit = [
                m.in_aria,
                m.su_strada,
                m.in_galleria,
                m.volo.is_some(),
                m.volo.is_some_and(|v| v.fermo),
                d.morto,
                m.sgomma(),
            ];
            bit.iter()
                .enumerate()
                .fold(0.0, |s, (k, &b)| if b { s + f64::from(1 << k) } else { s })
        }
        "annebbiamento" => d.annebbiamento,
        "tempoMorte" => d.tempo_morte,
        "telaioX" => m.posa.posizione[0],
        "telaioY" => m.posa.posizione[1],
        "telaioZ" => m.posa.posizione[2],
        "telaioRx" => m.posa.rotazione[0],
        "telaioRy" => m.posa.rotazione[1],
        "telaioRz" => m.posa.rotazione[2],
        "ruota" => m.posa.ruota_dietro,
        "sterzoModello" => m.posa.sterzo,
        "pilotaX" => pp[0],
        "pilotaY" => pp[1],
        "pilotaZ" => pp[2],
        "pilotaRx" => pr[0],
        "pilotaRy" => pr[1],
        "pilotaRz" => pr[2],
        altro => panic!("colonna sconosciuta: {altro}"),
    }
}

// ------------------------------------------------------------------------------------------------- lettura

#[derive(Deserialize)]
struct FileTracce {
    versione: u32,
    tracce: Vec<Traccia>,
    #[serde(default)]
    sonde: Vec<[f64; 11]>,
}
#[derive(Deserialize)]
struct FileMondi {
    versione: u32,
    mondi: BTreeMap<String, Mondo>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Terreno {
    colonne: usize,
    righe: usize,
    passo: f64,
    meta_x: f64,
    meta_z: f64,
    livello_lago: f64,
    lato: usize,
    blocchi: Vec<(u32, u32, Blocco)>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Blocco {
    Piatto(f32),
    /// Quote `f32` in base64.
    Quote(String),
}
#[derive(Deserialize)]
struct StradaProva {
    n: String,
    p: Vec<f64>,
    w: f64,
    ww: Vec<f64>,
    g: u8,
    b: u8,
    riemp: u8,
    superficie: Superficie,
    grado: i32,
    pontile: u8,
}
#[derive(Deserialize)]
struct PiazzaProva {
    nome: String,
    superficie: Superficie,
    v: Vec<f64>,
}
#[derive(Deserialize)]
struct EdificioProva {
    p: Vec<f64>,
    b: f64,
    h: f64,
    portici: Vec<(usize, f64)>,
}
#[derive(Deserialize)]
struct Mondo {
    dettaglio: u8,
    terreno: Terreno,
    strade: Vec<StradaProva>,
    pedonali: Vec<StradaProva>,
    piazze: Vec<PiazzaProva>,
    marciapiedi: Vec<f64>,
    edifici: Vec<EdificioProva>,
}

fn apri<T: serde::de::DeserializeOwned>(nome: &str) -> T {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/tracce")
        .join(nome);
    let testo = zstd::decode_all(std::fs::File::open(file).unwrap()).unwrap();
    serde_json::from_slice(&testo).unwrap()
}

pub fn tracce(nome: &str) -> Vec<Traccia> {
    let f: FileTracce = apri(nome);
    assert_eq!(f.versione, 1);
    f.tracce
}
/// Cosa rispondeva il suolo della 0.18.0 in punti a caso (vedi `sonde` in registra.mjs).
pub fn sonde(nome: &str) -> Vec<[f64; 11]> {
    apri::<FileTracce>(nome).sonde
}
pub fn mondi(nome: &str) -> BTreeMap<String, SuoloMondo> {
    let f: FileMondi = apri(nome);
    assert_eq!(f.versione, 1);
    f.mondi.into_iter().map(|(n, m)| (n, prepara(m))).collect()
}

fn da_base64(testo: &str) -> Vec<f32> {
    let valore = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("base64 non valido"),
    };
    let mut byte = Vec::new();
    for quattro in testo.trim_end_matches('=').as_bytes().chunks(4) {
        let n = quattro
            .iter()
            .fold(0u32, |n, &c| n << 6 | u32::from(valore(c)))
            << (6 * (4 - quattro.len()));
        byte.extend_from_slice(&n.to_be_bytes()[1..quattro.len()]);
    }
    byte.chunks(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}
fn terne(v: &[f64]) -> Vec<[f64; 3]> {
    v.chunks(3).map(|t| [t[0], t[1], t[2]]).collect()
}
fn strade(lista: Vec<StradaProva>) -> Vec<Strada> {
    lista
        .into_iter()
        .map(|s| Strada {
            nome: s.n,
            tipo: if s.pontile == 1 {
                TipoStrada::Pontile
            } else {
                TipoStrada::Terziaria
            },
            punti: terne(&s.p),
            larghezza: s.w as f32,
            larghezze: s.ww.iter().map(|&w| w as f32).collect(),
            galleria: s.g == 1,
            ponte: s.b == 1,
            riempimento: s.riemp == 1,
            superficie: s.superficie,
            grado: s.grado,
            ..Strada::default()
        })
        .collect()
}

fn prepara(m: Mondo) -> SuoloMondo {
    assert_eq!(m.terreno.lato, LATO_BLOCCO);
    let mut mondo = SuoloMondo::new();
    mondo.imposta_griglia(GrigliaTerreno {
        colonne: m.terreno.colonne,
        righe: m.terreno.righe,
        passo: m.terreno.passo,
        meta_x: m.terreno.meta_x,
        meta_z: m.terreno.meta_z,
        blocchi: m
            .terreno
            .blocchi
            .into_iter()
            .map(|(r, c, b)| {
                let quote = match b {
                    Blocco::Piatto(q) => vec![q; LATO_BLOCCO * LATO_BLOCCO],
                    Blocco::Quote(t) => da_base64(&t),
                };
                ((r, c), quote)
            })
            .collect(),
    });
    mondo.carica_regione(&Regione {
        livello_lago: m.terreno.livello_lago,
        strade: strade(m.strade),
        pedonali: strade(m.pedonali),
        piazze: m
            .piazze
            .into_iter()
            .map(|p| Piazza {
                nome: p.nome,
                superficie: p.superficie,
                indici: (0..p.v.len() as u32 / 3).collect(),
                vertici: terne(&p.v),
                ..Piazza::default()
            })
            .collect(),
        dettaglio_locarno: m.dettaglio == 1,
        ..Regione::default()
    });
    let vertici = terne(&m.marciapiedi);
    let indici: Vec<u32> = (0..vertici.len() as u32).collect();
    mondo.aggiungi_marciapiedi(0, &vertici, &indici);
    mondo.imposta_edifici(
        m.edifici
            .into_iter()
            .map(|e| EdificioSolido {
                contorno: e.p.chunks(2).map(|p| [p[0], p[1]]).collect(),
                base: e.b,
                cima: e.h,
                portici: e.portici,
            })
            .collect(),
    );
    mondo
}
