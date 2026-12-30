//! Ora del giorno, sole e luna, meteo, bagnato e neve: lo stato da cui nasce tutta la luce del gioco.
//!
//! I numeri del meteo e della stagione sono quelli della 0.18.0 (`ambiente.js`: `METEO`, `BRUMA`, `NEVE_*`);
//! le luci invece hanno unità fisiche (lux, cd/m²) e nascono dall'atmosfera di [`crate::cielo`].

use crate::cielo::{self, Aria, Atmosfera, SOLE_LUX};
use bevy::math::{Vec3, Vec4};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

const LATITUDINE: f32 = 46.17 * std::f32::consts::PI / 180.0;
/// Quota del Lago Maggiore: la foschia sta sotto, attaccata al lago e ai fondovalle.
pub const QUOTA_LAGO: f32 = 193.3;

/// Quota della neve permanente e quota a cui nevica, per mese (gennaio = 0).
const NEVE_PERMANENTE: [f32; 12] = [
    1300., 1350., 1550., 1950., 2450., 2850., 3150., 3150., 2850., 2350., 1800., 1400.,
];
const NEVE_CADUTA: [f32; 12] = [
    450., 550., 850., 1400., 1950., 2500., 2900., 2900., 2200., 1600., 1000., 550.,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Meteo {
    #[default]
    Sereno,
    Variabile,
    Nuvoloso,
    Nebbia,
    PioggiaLeggera,
    PioggiaIntensa,
    NeveLeggera,
    NeveIntensa,
    Automatico,
}

/// Cosa vuol dire una condizione del meteo.
#[derive(Clone, Copy, Debug)]
pub struct Condizione {
    /// Copertura del cielo 0-1.
    pub nuvole: f32,
    /// Quanta luce diretta del sole arriva 0-1.
    pub sole: f32,
    /// Cielo spento 0-1.
    pub grigio: f32,
    pub pioggia: f32,
    pub neve: f32,
    /// Velo generale: estinzione (1/m) al livello del lago.
    pub velo: f32,
    /// Bruma bassa: densità (1/m) e altezza (m) in cui si dirada.
    pub bruma: f32,
    pub alta: f32,
}

impl Meteo {
    pub const TUTTI: [Meteo; 9] = [
        Meteo::Sereno,
        Meteo::Variabile,
        Meteo::Nuvoloso,
        Meteo::Nebbia,
        Meteo::PioggiaLeggera,
        Meteo::PioggiaIntensa,
        Meteo::NeveLeggera,
        Meteo::NeveIntensa,
        Meteo::Automatico,
    ];

    /// Il nome usato nei file (inquadrature, impostazioni).
    pub fn chiave(self) -> &'static str {
        match self {
            Meteo::Sereno => "sereno",
            Meteo::Variabile => "variabile",
            Meteo::Nuvoloso => "nuvoloso",
            Meteo::Nebbia => "nebbia",
            Meteo::PioggiaLeggera => "pioggia_leggera",
            Meteo::PioggiaIntensa => "pioggia_intensa",
            Meteo::NeveLeggera => "neve_leggera",
            Meteo::NeveIntensa => "neve_intensa",
            Meteo::Automatico => "auto",
        }
    }

    pub fn da_chiave(chiave: &str) -> Option<Meteo> {
        Self::TUTTI.into_iter().find(|m| m.chiave() == chiave)
    }

    pub fn nome(self) -> &'static str {
        match self {
            Meteo::Sereno => "Sereno",
            Meteo::Variabile => "Parzialmente nuvoloso",
            Meteo::Nuvoloso => "Nuvoloso",
            Meteo::Nebbia => "Nebbia",
            Meteo::PioggiaLeggera => "Pioggia leggera",
            Meteo::PioggiaIntensa => "Pioggia intensa",
            Meteo::NeveLeggera => "Neve leggera",
            Meteo::NeveIntensa => "Neve intensa",
            Meteo::Automatico => "Automatico",
        }
    }

    pub fn condizione(self) -> Condizione {
        let c = |nuvole, sole, grigio, pioggia, neve, velo, bruma, alta| Condizione {
            nuvole,
            sole,
            grigio,
            pioggia,
            neve,
            velo,
            bruma,
            alta,
        };
        match self {
            Meteo::Sereno | Meteo::Automatico => c(0.30, 1.0, 0.0, 0.0, 0.0, 2.2e-5, 0.00006, 90.0),
            Meteo::Variabile => c(0.5, 0.85, 0.1, 0.0, 0.0, 3.0e-5, 0.00012, 90.0),
            Meteo::Nuvoloso => c(0.92, 0.4, 0.55, 0.0, 0.0, 6.0e-5, 0.0003, 110.0),
            Meteo::Nebbia => c(0.75, 0.3, 0.45, 0.0, 0.0, 2.0e-4, 0.0065, 110.0),
            Meteo::PioggiaLeggera => c(0.9, 0.3, 0.65, 0.35, 0.0, 1.4e-4, 0.0006, 150.0),
            Meteo::PioggiaIntensa => c(1.0, 0.12, 0.9, 1.0, 0.0, 3.2e-4, 0.0012, 200.0),
            Meteo::NeveLeggera => c(0.92, 0.28, 0.65, 0.0, 0.35, 2.4e-4, 0.0008, 180.0),
            Meteo::NeveIntensa => c(1.0, 0.1, 0.8, 0.0, 1.0, 9.0e-4, 0.0018, 250.0),
        }
    }
}

/// Meteo automatico: ogni 10 minuti una nuova situazione, scelta in modo ripetibile da mese e orologio.
pub fn meteo_automatico(mese: usize, millisecondi: u64) -> Meteo {
    let freddo = (((mese as f32 - 0.5) / 12.0 * std::f32::consts::TAU).cos() + 1.0) / 2.0;
    let pesi = [
        (Meteo::Sereno, 0.34 - 0.1 * freddo),
        (Meteo::Variabile, 0.22),
        (Meteo::Nuvoloso, 0.14),
        (Meteo::Nebbia, 0.03 + 0.07 * freddo),
        (Meteo::PioggiaLeggera, 0.14 * (1.0 - freddo * 0.4)),
        (Meteo::PioggiaIntensa, 0.08 * (1.0 - freddo * 0.5)),
        (Meteo::NeveLeggera, 0.12 * freddo * freddo),
        (Meteo::NeveIntensa, 0.06 * freddo * freddo),
    ];
    let mut h = ((millisecondi / 600_000) as u32 ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    let mut r = h as f32 / 4_294_967_296.0 * pesi.iter().map(|p| p.1).sum::<f32>();
    for (m, p) in pesi {
        r -= p;
        if r <= 0.0 {
            return m;
        }
    }
    Meteo::Sereno
}

/// Direzione del sole (x est, y su, z sud) per ora locale e giorno dell'anno.
pub fn direzione_sole(ora: f32, giorno: f32) -> Vec3 {
    let decl = 23.44f32.to_radians() * ((giorno - 81.0) / 365.0 * std::f32::consts::TAU).sin();
    let h = (ora - 12.0) * 15f32.to_radians();
    let sin_el = LATITUDINE.sin() * decl.sin() + LATITUDINE.cos() * decl.cos() * h.cos();
    let el = sin_el.clamp(-1.0, 1.0).asin();
    let cos_az = (decl.sin() - sin_el * LATITUDINE.sin()) / (el.cos() * LATITUDINE.cos()).max(1e-6);
    let mut az = cos_az.clamp(-1.0, 1.0).acos();
    if h > 0.0 {
        az = std::f32::consts::TAU - az;
    }
    Vec3::new(el.cos() * az.sin(), el.sin(), -el.cos() * az.cos())
}

/// Stato dell'ambiente. Le impostazioni e le prove scrivono i primi campi, il resto si calcola.
#[derive(Resource, Clone)]
pub struct Ambiente {
    /// Ora locale 0-24.
    pub ora: f32,
    /// Giorno dell'anno 1-365 (difetto: 23 agosto, il sole della 0.18.0).
    pub giorno: f32,
    pub meteo: Meteo,
    /// La neve dipende da quota e stagione.
    pub realistico: bool,
    /// Un giorno intero in 8 minuti.
    pub ciclo: bool,
    /// Veicolo in galleria o al coperto 0-1.
    pub al_coperto: f32,
    /// In fondo a una galleria lunga: gli imbocchi sono lontani e di fuori non si vede niente.
    pub sepolto: bool,
    /// Ombra attorno alla telecamera 0-1 (l'occhio si abitua piano).
    pub in_ombra: f32,
    /// Correzione dell'esposizione dell'utente (in diaframmi).
    pub correzione_ev: f32,
    /// Quota dell'osservatore, m.
    pub quota: f32,
    /// Quota del fondovalle attorno (m): da lì parte la nebbia. Senza, nelle valli alte non arriverebbe mai.
    pub fondovalle: f32,

    // --- calcolati ---
    pub meteo_attivo: Meteo,
    pub adesso: Condizione,
    pub sole: Vec3,
    pub luna: Vec3,
    pub notte: f32,
    pub pioggia: f32,
    pub neve: f32,
    pub bagnato: f32,
    pub pozze: f32,
    pub neve_a_terra: f32,
    pub quota_neve_caduta: f32,
    pub quota_neve_fissa: f32,
    pub vento: f32,
    pub ev: f32,
    pub tempo: f32,
    pub spostamento_nuvole: Vec2,
    pronto: bool,
}

impl Default for Ambiente {
    fn default() -> Self {
        let mut a = Self {
            ora: 14.0,
            giorno: 235.0,
            meteo: Meteo::Sereno,
            realistico: true,
            ciclo: false,
            al_coperto: 0.0,
            sepolto: false,
            in_ombra: 0.0,
            correzione_ev: 0.0,
            quota: 200.0,
            fondovalle: QUOTA_LAGO,
            meteo_attivo: Meteo::Sereno,
            adesso: Meteo::Sereno.condizione(),
            sole: Vec3::Y,
            luna: Vec3::Y,
            notte: 0.0,
            pioggia: 0.0,
            neve: 0.0,
            bagnato: 0.0,
            pozze: 0.0,
            neve_a_terra: 0.0,
            quota_neve_caduta: 2900.0,
            quota_neve_fissa: 3150.0,
            vento: 0.3,
            ev: 14.0,
            tempo: 0.0,
            spostamento_nuvole: Vec2::ZERO,
            pronto: false,
        };
        a.avanza(0.0);
        a
    }
}

fn verso(a: &mut f32, b: f32, k: f32) {
    *a += (b - *a) * k;
}

impl Ambiente {
    pub fn mese(&self) -> usize {
        ((self.giorno / 30.44) as usize).min(11)
    }

    /// Porta subito a regime meteo, bagnato e neve (prove, benchmark, scelta dal menu in pausa).
    pub fn a_regime(&mut self) {
        self.pronto = false;
        for _ in 0..600 {
            self.avanza(0.5);
        }
    }

    pub fn elevazione(&self) -> f32 {
        self.sole.y.clamp(-1.0, 1.0).asin().to_degrees()
    }

    /// Da chiamare a ogni fotogramma (secondi veri).
    pub fn avanza(&mut self, dt: f32) {
        if self.ciclo {
            self.ora = (self.ora + dt / 20.0).rem_euclid(24.0);
        }
        self.tempo += dt;
        self.meteo_attivo = match self.meteo {
            Meteo::Automatico => {
                let ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64);
                meteo_automatico(self.mese(), ms)
            }
            m => m,
        };
        let voluta = self.meteo_attivo.condizione();
        let k = if self.pronto {
            (dt * 0.25).min(1.0)
        } else {
            1.0
        };
        let a = &mut self.adesso;
        for (x, y) in [
            (&mut a.nuvole, voluta.nuvole),
            (&mut a.sole, voluta.sole),
            (&mut a.grigio, voluta.grigio),
            (&mut a.pioggia, voluta.pioggia),
            (&mut a.neve, voluta.neve),
            (&mut a.velo, voluta.velo),
            (&mut a.bruma, voluta.bruma),
            (&mut a.alta, voluta.alta),
        ] {
            verso(x, y, k);
        }
        self.sole = direzione_sole(self.ora, self.giorno);
        // luna piena: dalla parte opposta del sole, mai troppo bassa sull'orizzonte
        self.luna = Vec3::new(
            -self.sole.x * 0.8 + 0.25,
            (-self.sole.y).max(0.42),
            -self.sole.z * 0.8 + 0.2,
        )
        .normalize();
        let el = self.elevazione();
        self.notte = ((4.0 - el) / 9.0).clamp(0.0, 1.0);

        // pioggia o neve secondo la quota e la stagione
        let mese = self.mese();
        let caduta = if self.realistico {
            NEVE_CADUTA[mese]
        } else {
            120.0
        };
        let (mut pioggia, mut neve) = (voluta.pioggia, 0.0);
        if voluta.neve > 0.0 {
            if self.quota >= caduta {
                neve = voluta.neve;
            } else {
                pioggia = voluta.neve * 0.7;
            }
        } else if self.realistico && voluta.pioggia > 0.0 && self.quota > NEVE_CADUTA[mese] + 600.0
        {
            neve = voluta.pioggia * 0.8;
            pioggia = 0.0;
        }
        let scoperto = 1.0 - self.al_coperto;
        let kp = if self.pronto {
            (dt * 0.5).min(1.0)
        } else {
            1.0
        };
        verso(&mut self.pioggia, pioggia * scoperto, kp);
        verso(&mut self.neve, neve * scoperto, kp);
        // la strada si bagna in fretta e si asciuga in qualche minuto; le pozze arrivano e se ne vanno dopo
        let bagnato = if pioggia > 0.0 {
            (0.45 + pioggia * 0.7).min(1.0)
        } else {
            0.0
        };
        let kb = |su: f32, giu: f32, ora: f32| {
            if bagnato > ora {
                (dt * su).min(1.0)
            } else {
                (dt * giu).min(1.0)
            }
        };
        let (k1, k2) = (kb(0.12, 0.012, self.bagnato), kb(0.03, 0.006, self.pozze));
        verso(&mut self.bagnato, bagnato, k1);
        verso(&mut self.pozze, bagnato, k2);
        self.quota_neve_fissa = NEVE_PERMANENTE[mese];
        if voluta.pioggia.max(voluta.neve) > 0.0 {
            verso(&mut self.quota_neve_caduta, caduta, (dt * 0.3).min(1.0));
        }
        let accumulo = if voluta.neve > 0.0 {
            0.012 + 0.03 * voluta.neve
        } else if voluta.pioggia > 0.0 && self.realistico {
            0.005 * voluta.pioggia
        } else {
            -0.004
        };
        // con la neve leggera resta uno strato sottile: tracce e pietre si vedono ancora
        let tetto = if voluta.neve > 0.0 {
            0.45 + 0.55 * voluta.neve
        } else {
            1.0f32.min(self.neve_a_terra.max(0.4))
        };
        self.neve_a_terra = (self.neve_a_terra + accumulo * dt).clamp(0.0, tetto);
        verso(
            &mut self.vento,
            0.25 + 0.5 * voluta.grigio + 0.35 * voluta.pioggia,
            (dt * 0.1).min(1.0),
        );
        self.spostamento_nuvole += Vec2::new(9.0, 3.5) * (0.5 + self.vento) * dt;

        // Esposizione: si conosce l'ora e il meteo, quindi non serve misurare lo schermo (e non "pompa" mai).
        let sereno = ev_da_elevazione(el);
        let mut ev = sereno - self.adesso.grigio * 1.35 * (1.0 - self.notte);
        ev -= self.in_ombra * 0.9 * (1.0 - self.notte);
        ev = ev + (EV_GALLERIA - ev) * self.al_coperto * if ev > EV_GALLERIA { 1.0 } else { 0.3 };
        let ke = if self.pronto {
            // verso il buio l'occhio è più lento che verso la luce
            1.0 - (-dt * if ev < self.ev { 0.9 } else { 1.8 }).exp()
        } else {
            1.0
        };
        verso(&mut self.ev, ev, ke);
        self.pronto = true;
    }
}

const EV_GALLERIA: f32 = 7.7;

/// Esposizione (EV a ISO 100) secondo l'altezza del sole in gradi, a cielo sereno.
pub fn ev_da_elevazione(el: f32) -> f32 {
    const PUNTI: [(f32, f32); 9] = [
        (-18.0, 2.3),
        (-8.0, 3.0),
        (-4.0, 5.3),
        (-1.0, 8.2),
        (3.0, 10.5),
        (8.0, 11.9),
        (15.0, 12.9),
        (35.0, 13.7),
        (60.0, 13.9),
    ];
    curva(&PUNTI, el)
}

fn curva(punti: &[(f32, f32)], x: f32) -> f32 {
    if x <= punti[0].0 {
        return punti[0].1;
    }
    for p in punti.windows(2) {
        if x <= p[1].0 {
            let t = (x - p[0].0) / (p[1].0 - p[0].0);
            return p[0].1 + (p[1].1 - p[0].1) * t;
        }
    }
    punti[punti.len() - 1].1
}

/// Ciò che gli shader leggono a ogni fotogramma (vedi `Ambiente` in `shaders/mondo.wesl`: stesso ordine!).
/// Tutte le luci sono già moltiplicate per l'esposizione, così i numeri restano piccoli e precisi.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Resource)]
pub struct AmbienteGpu {
    /// xyz verso il sole (o la luna), w = seno dell'altezza del sole vero.
    pub luce_dir: Vec4,
    /// rgb illuminamento a terra della luce diretta, w = notte 0-1.
    pub luce: Vec4,
    /// Armoniche del cielo; nelle w: vento, tempo, esposizione, luci accese, pioggia, neve, fotogramma, qualità, libero.
    pub sh: [Vec4; 9],
    /// xyz = posizione dell'origine del disegno nel mondo (m), w = grigio del meteo.
    pub origine: Vec4,
    /// rgb estinzione dell'aria limpida (1/m), w = altezza in cui si dirada (m).
    pub aria: Vec4,
    /// x densità della bruma, y altezza della bruma, z quota della base, w quanto l'aria è illuminata dal sole.
    pub bruma: Vec4,
    /// x bagnato, y pozze, z neve a terra, w quota della neve caduta.
    pub suolo: Vec4,
    /// x copertura delle nuvole, yz spostamento (m), w quota della neve permanente.
    pub nuvole: Vec4,
    /// Mappa vicina (2 m), strato attuale: angolo (x, z) rispetto all'origine del disegno, 1/lato, quota di base.
    pub vicina: Vec4,
    /// Mappa lontana (24 m): come sopra.
    pub lontana: Vec4,
    /// x strato attuale e y strato di prima delle mappe vicine, z miscela, w libero.
    pub strati: Vec4,
    /// Direzione del sole vero (per disco, stelle, nuvole), w raggio del disco (rad).
    pub sole_vero: Vec4,
    /// rgb moltiplicatore della tabella del cielo, w moltiplicatore delle stelle.
    pub cielo: Vec4,
    /// Faro della moto: posizione rispetto all'origine del disegno, w intensità.
    pub faro_pos: Vec4,
    /// Direzione del faro, w libero.
    pub faro_dir: Vec4,
    /// Come `vicina`, per lo strato di prima (durante il passaggio ce ne sono due con centri diversi).
    pub vicina_prima: Vec4,
    /// Regole di qualità: x campioni dell'occlusione, y passi dell'ombra di contatto, z passi dei riflessi sullo
    /// schermo, w stanze dietro i vetri (0 o 1).
    pub regole: Vec4,
    /// x dentro una galleria 0-1, y ora del giorno 0-24 (orologi), z = 1 senza ombre dei monti e lontane, w quota del fondovalle sopra il lago (m).
    pub luogo: Vec4,
}

impl Default for AmbienteGpu {
    fn default() -> Self {
        Self::zeroed()
    }
}

/// Tabelle del cielo pronte per la scheda video, calcolate per una certa posizione del sole.
#[derive(Clone)]
pub struct CieloPronto {
    pub sole: Vec3,
    pub torbida: f32,
    /// Luce del cielo già in cd/m² (sole + luna + chiarore notturno), `CIELO_L` x `CIELO_A`.
    pub tabella: Vec<Vec3>,
    pub sh: [Vec3; 9],
    pub diretta: Vec3,
    pub diretta_luna: Vec3,
}

/// Luna piena: 0,25 lux veri; di notte l'occhio si abitua più di una macchina fotografica, quindi un po' di più.
const LUNA_LUX: f32 = 3.2;

/// Rifà le tabelle in secondo piano quando il sole si muove.
#[derive(Resource, Default)]
pub struct Volta {
    atmosfera: Option<Arc<Atmosfera>>,
    lavoro: Option<Task<(Arc<Atmosfera>, CieloPronto)>>,
    pub pronto: Option<CieloPronto>,
    /// Cresce a ogni tabella nuova: chi la carica sulla scheda video guarda questo.
    pub versione: u32,
}

fn calcola_volta(atm: Arc<Atmosfera>, sole: Vec3, luna: Vec3) -> (Arc<Atmosfera>, CieloPronto) {
    let mut tab: Vec<Vec3> = cielo::tabella(&atm, sole);
    let tab_luna = cielo::tabella(&atm, luna);
    let quanto_luna = ((-1.0 - sole.y.asin().to_degrees()) / 6.0).clamp(0.0, 1.0);
    for (i, (s, l)) in tab.iter_mut().zip(&tab_luna).enumerate() {
        let d = cielo::direzione_pixel(i % cielo::CIELO_L, i / cielo::CIELO_L);
        // chiarore del cielo notturno (aria che brilla e luci dei paesi verso l'orizzonte)
        let basso = (1.0 - d.y.abs()).powi(4);
        let chiarore = Vec3::new(0.016, 0.022, 0.040) + Vec3::new(0.085, 0.066, 0.050) * basso;
        *s = *s * SOLE_LUX + *l * (LUNA_LUX * quanto_luna) + chiarore;
    }
    let diretta = atm.luce_diretta(sole) * SOLE_LUX;
    let diretta_luna = atm.luce_diretta(luna) * LUNA_LUX * quanto_luna * Vec3::new(0.78, 0.9, 1.15);
    // il suolo restituisce luce verso l'alto: sotto l'orizzonte le armoniche vedono un prato illuminato
    let orizzontale = diretta * sole.y.max(0.0);
    let volta = tab[(cielo::CIELO_A - 8) * cielo::CIELO_L] * std::f32::consts::PI * 0.8;
    let suolo = (orizzontale + volta) * Vec3::new(0.15, 0.16, 0.11) / std::f32::consts::PI;
    let sh = cielo::armoniche(&tab, suolo);
    let torbida = atm.aria().torbida;
    (
        atm,
        CieloPronto {
            sole,
            torbida,
            tabella: tab,
            sh,
            diretta,
            diretta_luna,
        },
    )
}

impl Volta {
    fn voluta(amb: &Ambiente) -> f32 {
        1.2 + amb.adesso.grigio * 3.0 + amb.adesso.velo * 4000.0
    }

    fn da_rifare(&self, amb: &Ambiente) -> bool {
        match &self.pronto {
            None => true,
            Some(p) => {
                p.sole.dot(amb.sole) < (0.12f32).to_radians().cos()
                    || (p.torbida - Self::voluta(amb)).abs() > 0.25
            }
        }
    }

    /// Il cielo che si vede è quello di adesso: niente di nuovo in arrivo.
    pub fn a_posto(&self, amb: &Ambiente) -> bool {
        self.lavoro.is_none() && !self.da_rifare(amb)
    }

    fn atmosfera(&self, torbida: f32) -> Arc<Atmosfera> {
        match &self.atmosfera {
            Some(a) if (a.aria().torbida - torbida).abs() < 0.2 => a.clone(),
            _ => Arc::new(Atmosfera::nuova(Aria {
                torbida,
                ..Default::default()
            })),
        }
    }

    /// Calcola subito (avvio, prove).
    pub fn calcola_ora(&mut self, amb: &Ambiente) {
        let (atm, p) = calcola_volta(self.atmosfera(Self::voluta(amb)), amb.sole, amb.luna);
        self.atmosfera = Some(atm);
        self.pronto = Some(p);
        self.lavoro = None;
        self.versione += 1;
    }

    pub fn aggiorna(&mut self, amb: &Ambiente) {
        if self.pronto.is_none() {
            self.calcola_ora(amb);
            return;
        }
        if let Some(lavoro) = &mut self.lavoro {
            if let Some((atm, p)) = block_on(poll_once(lavoro)) {
                self.atmosfera = Some(atm);
                self.pronto = Some(p);
                self.lavoro = None;
                self.versione += 1;
            }
        } else if self.da_rifare(amb) {
            let (sole, luna) = (amb.sole, amb.luna);
            let torbida = Self::voluta(amb);
            let vecchia = self.atmosfera.clone();
            self.lavoro = Some(AsyncComputeTaskPool::get().spawn(async move {
                let atm = match vecchia {
                    Some(a) if (a.aria().torbida - torbida).abs() < 0.2 => a,
                    _ => Arc::new(Atmosfera::nuova(Aria {
                        torbida,
                        ..Default::default()
                    })),
                };
                calcola_volta(atm, sole, luna)
            }));
        }
    }
}

/// Prepara i numeri per gli shader.
pub fn componi(amb: &Ambiente, volta: &CieloPronto, gpu: &mut AmbienteGpu) {
    // Il cielo si calcola in secondo piano: finché non arriva quello nuovo (ora cambiata di colpo) si espone per quello che
    // si vede ancora, se no per un attimo è tutto bianco o tutto nero.
    let altezza = |sole: Vec3| ev_da_elevazione(sole.y.clamp(-1.0, 1.0).asin().to_degrees());
    let ev = amb.ev + altezza(volta.sole) - altezza(amb.sole);
    let espo = 1.0 / (1.2 * 2f32.powf(ev - amb.correzione_ev));
    let c = &amb.adesso;
    // Le nuvole coprono il sole: la media sta qui, la forma delle singole ombre la fa lo shader
    let sole_giorno = volta.diretta * c.sole;
    let di_giorno = volta.diretta.max_element() > volta.diretta_luna.max_element();
    let (dir, luce) = if di_giorno {
        (amb.sole, sole_giorno)
    } else {
        (amb.luna, volta.diretta_luna * c.sole)
    };
    gpu.luce_dir = dir.extend(amb.sole.y);

    // cielo coperto: la luce persa dal sole torna diffusa e grigia dalle nuvole
    let sopra = volta.diretta * amb.sole.y.max(0.02);
    let coperto = sopra * (0.33 * c.grigio) + volta.sh[0] * 0.28 * c.grigio * 0.3;
    let grigio =
        Vec3::splat(coperto.dot(Vec3::new(0.2126, 0.7152, 0.0722))) * Vec3::new(0.97, 1.0, 1.05);
    let spento = 1.0 - 0.62 * c.grigio;
    // Bilanciamento del bianco come in una macchina fotografica: toglie una parte della dominante della luce,
    // così all'alba e al crepuscolo i colori delle cose restano riconoscibili.
    let su: Vec3 = crate::cielo::base_sh(Vec3::Y)
        .iter()
        .zip(&volta.sh)
        .map(|(b, c)| *c * *b)
        .sum::<Vec3>()
        * std::f32::consts::PI
        + luce * dir.y.max(0.15);
    let media = su.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(1e-6);
    let bianco = Vec3::ONE.lerp(
        Vec3::splat(media) / su.max(Vec3::splat(media * 0.2)),
        0.26 + 0.12 * (amb.elevazione() / 12.0).clamp(0.0, 1.0),
    );
    // Da dentro una galleria l'occhio vede fuori molto chiaro, non una macchia bianca: la luce del giorno si abbassa mentre
    // l'esposizione sale. Le lampade dentro non cambiano.
    let fuori = 0.035f32.powf(amb.al_coperto);
    let espo3 = bianco * espo * fuori;
    let altri = [
        amb.vento,
        amb.tempo,
        espo,
        luci_accese(amb),
        amb.pioggia,
        amb.neve,
        gpu.sh[6].w,
        gpu.sh[7].w,
        // giro del cielo stellato: ora e giorno dell'anno
        ((amb.ora - 12.0) / 24.0 + amb.giorno / 365.25) * std::f32::consts::TAU,
    ];
    gpu.luce = (luce * espo3).extend(amb.notte);
    gpu.luogo = Vec4::new(
        amb.al_coperto,
        amb.ora,
        0.0,
        (amb.fondovalle - QUOTA_LAGO).max(0.0),
    );
    for k in 0..9 {
        let mut v = volta.sh[k] * spento;
        if k == 0 {
            v += grigio / 0.282095 / std::f32::consts::PI;
        }
        if k == 1 {
            // la volta coperta è più chiara in alto
            v += grigio / 0.488603 * 0.35 / std::f32::consts::PI;
        }
        // La luce che arriva dal cielo rimbalza su case, strade e monti prima di finire nelle ombre: lì il blu è molto meno
        // forte che nel cielo stesso (che si disegna da un'altra tabella).
        let grigia = Vec3::splat(v.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
        // (al tramonto ancora meno: tutto attorno è caldo)
        let v = grigia.lerp(
            v,
            0.30 + 0.12 * (amb.elevazione() / 14.0).clamp(0.0, 1.0) + 0.46 * amb.notte,
        );
        gpu.sh[k] = (v * espo3).extend(altri[k]);
    }
    gpu.origine.w = c.grigio;
    // aria limpida: azzurra (Rayleigh) più il velo del meteo
    let rayleigh = Vec3::new(5.8e-6, 13.6e-6, 33.1e-6) * 1.25;
    gpu.aria = (rayleigh + Vec3::splat(c.velo)).extend(1100.0);
    let el = amb.elevazione();
    let liscio = |x: f32| x * x * (3.0 - 2.0 * x);
    let mattina = liscio(((el + 8.0) / 13.0).clamp(0.0, 1.0))
        * liscio(((34.0 - el) / 26.0).clamp(0.0, 1.0))
        * if amb.ora < 12.0 { 1.0 } else { 0.4 };
    let bruma = c.bruma + 0.00045 * mattina * (1.0 - c.grigio) + 0.00008 * amb.notte;
    gpu.bruma = Vec4::new(bruma, c.alta + 25.0 * mattina, QUOTA_LAGO, c.sole);
    gpu.suolo = Vec4::new(
        amb.bagnato,
        amb.pozze,
        amb.neve_a_terra,
        amb.quota_neve_caduta,
    );
    gpu.nuvole = Vec4::new(
        c.nuvole,
        amb.spostamento_nuvole.x,
        amb.spostamento_nuvole.y,
        amb.quota_neve_fissa,
    );
    gpu.sole_vero = amb.sole.extend(0.00465);
    let stelle = ((amb.notte - 0.55) / 0.45).clamp(0.0, 1.0) * (1.0 - c.grigio);
    gpu.cielo = (espo3 * spento).extend(stelle * espo);
}

/// Quando si accendono lampioni e finestre: appena dopo il tramonto, un po' prima col brutto tempo.
pub fn luci_accese(amb: &Ambiente) -> f32 {
    ((1.5 + amb.adesso.grigio * 5.0 - amb.elevazione()) / 3.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn sole_vero_di_locarno() {
        let mezzogiorno = direzione_sole(12.0, 235.0);
        assert!(mezzogiorno.z > 0.4, "a mezzogiorno il sole sta a sud");
        assert!((mezzogiorno.y.asin().to_degrees() - 55.5).abs() < 2.5);
        assert!(direzione_sole(7.0, 235.0).x > 0.8, "la mattina sta a est");
        assert!(direzione_sole(23.0, 235.0).y < -0.3);
        // il 21 giugno è più alto che il 21 dicembre
        assert!(direzione_sole(12.0, 172.0).y > direzione_sole(12.0, 355.0).y + 0.5);
    }

    #[test]
    fn la_strada_si_bagna_e_si_asciuga_piano() {
        let mut a = Ambiente {
            meteo: Meteo::PioggiaIntensa,
            ..Default::default()
        };
        a.avanza(0.1);
        for _ in 0..600 {
            a.avanza(0.1);
        }
        assert!(a.bagnato > 0.95, "{}", a.bagnato);
        a.meteo = Meteo::Sereno;
        for _ in 0..300 {
            a.avanza(0.1);
        }
        assert!(
            a.bagnato > 0.5 && a.bagnato < 0.8,
            "dopo 30 s è ancora umida: {}",
            a.bagnato
        );
        assert!(a.pozze > a.bagnato, "le pozze restano di più");
    }

    #[test]
    fn a_locarno_in_agosto_non_nevica() {
        let mut a = Ambiente {
            meteo: Meteo::NeveIntensa,
            ..Default::default()
        };
        a.a_regime();
        assert!(a.neve < 0.01 && a.pioggia > 0.5);
        a.realistico = false;
        a.a_regime();
        assert!(a.neve > 0.9 && a.neve_a_terra > 0.9);
    }
}
