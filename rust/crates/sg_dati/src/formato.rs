//! Contenuto di un pacchetto di regione (`.sgr`).
//!
//! Un pacchetto ha due tipi di blocchi:
//! - [`Regione`]: una volta sola, con ciò che attraversa i tasselli (strade, incroci, ferrovie, acque, località…);
//! - [`Tassello`]: uno per ogni quadrato di 500 m, con ciò che è locale (quote, foto, edifici, alberi).
//!
//! Tutte le posizioni sono in metri nelle coordinate del gioco ([`crate::coord`]), con le quote vere.
//! Le quote e le larghezze delle strade sono già quelle definitive: il convertitore ha già sistemato incroci,
//! ponti, svincoli e appoggiato il terreno alle strade. Il gioco non deve ricalcolare niente.

use crate::coord::IdTassello;
use bitcode::{Decode, Encode};

/// Cambia ogni volta che cambia il contenuto dei blocchi: un pacchetto di un'altra versione non viene aperto.
pub const VERSIONE_FORMATO: u32 = 1;

// ------------------------------------------------------------------------------------------------- superfici

/// Fondo su cui poggiano le ruote. Decide aderenza, vibrazione, suono, polvere e materiale disegnato.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Encode, Decode)]
#[repr(u8)]
pub enum Superficie {
    #[default]
    Asfalto = 0,
    Marciapiede = 1,
    Lastre = 2,
    Porfido = 3,
    Legno = 4,
    Ciottoli = 5,
    Ghiaia = 6,
    Massicciata = 7,
    Prato = 8,
}

// ---------------------------------------------------------------------------------------------------- strade

/// Classe OSM della strada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Encode, Decode)]
#[repr(u8)]
pub enum TipoStrada {
    Autostrada = 0,
    Semiautostrada = 1,
    RampaAutostrada = 2,
    RampaSemiautostrada = 3,
    Principale = 4,
    RaccordoPrincipale = 5,
    Secondaria = 6,
    RaccordoSecondaria = 7,
    Terziaria = 8,
    RaccordoTerziaria = 9,
    #[default]
    Residenziale = 10,
    NonClassificata = 11,
    ZonaIncontro = 12,
    /// Via pedonale o passeggiata (dettaglio di Locarno).
    Pedonale = 13,
    /// Pontile o molo.
    Pontile = 14,
}

/// Una strada con quote e larghezze definitive. L'ordine nell'elenco è quello della versione 0.18.0.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Strada {
    pub nome: String,
    pub tipo: TipoStrada,
    /// Punti (x, y, z).
    pub punti: Vec<[f64; 3]>,
    /// Larghezza della carreggiata; se `larghezze` non è vuoto comanda quello (un valore per punto).
    pub larghezza: f32,
    pub larghezze: Vec<f32>,
    pub ponte: bool,
    pub galleria: bool,
    pub rotonda: bool,
    /// Volta più bassa del normale (sottopassi corti): altezza in metri, 0 = galleria normale da 5 m.
    pub volta: f32,
    /// Numero di corsie, 0 = non noto.
    pub corsie: u8,
    /// 1 = senso unico nel verso dei punti, -1 = nel verso contrario, 0 = doppio senso.
    pub senso_unico: i8,
    /// Frecce per corsia nel verso dei punti e in quello contrario (testo OSM `turn:lanes`).
    pub frecce_avanti: String,
    pub frecce_indietro: String,
    pub superficie: Superficie,
    /// Campo `sf` dei dati: fondo particolare anche fuori Locarno.
    pub sterrata: bool,
    pub acciottolata: bool,
    /// 0 = non noto, 1 = senza, 2 = con marciapiede.
    pub marciapiede: u8,
    pub paravalanghe: bool,
    pub strada_di_valle: bool,
    /// Riempimento asfaltato tra due carreggiate: si guida ma non ha segnaletica né nome.
    pub riempimento: bool,
    /// Importanza dove due strade si sovrappongono: 0 = la più importante.
    pub grado: i32,
}

impl Strada {
    /// Larghezza nel punto `i` (uguale a `larghezzaIn` della versione JavaScript).
    pub fn larghezza_in(&self, i: usize) -> f32 {
        match self.larghezze.len() {
            0 => self.larghezza,
            n => self.larghezze[i.min(n - 1)],
        }
    }
}

/// Un braccio di un incrocio: la strada che ci arriva.
#[derive(Clone, Copy, Debug, Encode, Decode)]
pub struct Braccio {
    /// Indice in [`Regione::strade`].
    pub strada: u32,
    /// Punto della strada che sta sul nodo.
    pub punto: u32,
    /// 1 = il braccio si allontana nel verso dei punti, -1 = nel verso contrario.
    pub verso: i8,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Incrocio {
    pub centro: [f64; 3],
    pub bracci: Vec<Braccio>,
}

/// Barriera tra carreggiate (New Jersey) o altro elemento lineare.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Linea {
    /// 0 New Jersey, 1 guardrail, 2 muro, 3 ringhiera, 4 siepe, 5 recinzione.
    pub tipo: u8,
    pub altezza: f32,
    pub punti: Vec<[f64; 3]>,
}

/// Suolo pavimentato fatto di triangoli (piazze, marciapiedi e stazione di Locarno).
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Piazza {
    pub nome: String,
    pub superficie: Superficie,
    pub vertici: Vec<[f64; 3]>,
    pub indici: Vec<u32>,
}

// ------------------------------------------------------------------------------------- acque, ferrovie, altro

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Specchio {
    pub contorno: Vec<[f64; 2]>,
    pub buchi: Vec<Vec<[f64; 2]>>,
    /// Quota del pelo dell'acqua; `None` = segue il terreno (fiumi larghi).
    pub quota: Option<f64>,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Fiume {
    pub larghezza: f32,
    pub punti: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Diga {
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
    pub cima: f64,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Ferrovia {
    pub nome: String,
    /// Tipo OSM: `rail`, `narrow_gauge`, `funicular`, `light_rail`…
    pub tipo: String,
    pub ponte: bool,
    pub galleria: bool,
    pub punti: Vec<[f64; 3]>,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Funivia {
    pub nome: String,
    pub tipo: String,
    /// Punti della fune (x, y, z) e se lì c'è un sostegno o una stazione.
    pub punti: Vec<([f64; 3], bool)>,
}

#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Localita {
    pub nome: String,
    /// `city`, `town`, `village`, `hamlet`, `locality`…
    pub tipo: String,
    pub x: f64,
    pub z: f64,
}

/// Area di uso del suolo: tipo come nei dati (`parco`, `prato`, `cimitero`, `sport`, `residenziale`…).
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Area {
    pub tipo: String,
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
    pub buchi: Vec<Vec<[f64; 2]>>,
}

/// Grande zona con il suo nome (Locarnese, Valle Verzasca…).
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Zona {
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
}

/// Oggetti puntuali: (x, z, angolo in gradi oppure tipo, come nei dati di partenza).
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Arredo {
    pub semafori: Vec<[f64; 2]>,
    pub stop: Vec<[f64; 2]>,
    pub precedenze: Vec<[f64; 2]>,
    pub lampioni: Vec<[f64; 2]>,
    pub strisce: Vec<[f64; 2]>,
    pub panchine: Vec<[f64; 3]>,
    pub cestini: Vec<[f64; 3]>,
    pub fontane: Vec<[f64; 3]>,
    pub dissuasori: Vec<[f64; 3]>,
}

/// Blocco unico della regione.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Regione {
    pub id: String,
    /// Cuore della regione nelle coordinate del gioco: x min, x max, z min, z max.
    pub cuore: [f64; 4],
    pub livello_lago: f64,
    pub strade: Vec<Strada>,
    /// Vie pedonali e pontili di Locarno (si guidano, ma hanno regole proprie).
    pub pedonali: Vec<Strada>,
    pub incroci: Vec<Incrocio>,
    pub barriere: Vec<Linea>,
    pub piazze: Vec<Piazza>,
    /// Il dettaglio vero di Locarno c'è (cambia alcune regole di appoggio: vedi `sg_fisica`).
    pub dettaglio_locarno: bool,
    pub specchi: Vec<Specchio>,
    pub fiumi: Vec<Fiume>,
    pub dighe: Vec<Diga>,
    pub ferrovie: Vec<Ferrovia>,
    pub funivie: Vec<Funivia>,
    pub localita: Vec<Localita>,
    pub aree: Vec<Area>,
    pub zone: Vec<Zona>,
    pub arredo: Arredo,
    /// Portici di Locarno: segmenti di facciata (ax, az, bx, bz).
    pub portici: Vec<[f64; 4]>,
}

// ------------------------------------------------------------------------------------------------- tasselli

/// Punti di quota per lato di un tassello: passo 4 m su 500 m = 126, più un bordo di 1 punto per le pendenze.
pub const QUOTE_LATO: usize = 128;
/// Passo delle quote in metri.
pub const PASSO_QUOTE: f64 = 4.0;
/// Lato in pixel del colore d'insieme (circa 2 m per pixel).
pub const FOTO_LATO: usize = 256;
/// Celle per lato delle maschere di suolo (4 m).
pub const MASCHERA_LATO: usize = 125;

/// Quote del terreno, già appoggiate alle strade.
/// Il punto (c, r) sta a x = angolo.x + (c - 1) * 4, z = angolo.z + (r - 1) * 4.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Quote {
    pub base: f32,
    /// Metri per unità.
    pub scala: f32,
    /// `QUOTE_LATO` x `QUOTE_LATO`, righe da nord a sud.
    pub valori: Vec<u16>,
}

impl Quote {
    pub fn quota(&self, c: usize, r: usize) -> f32 {
        self.base + self.valori[r * QUOTE_LATO + c] as f32 * self.scala
    }
}

/// Uso del suolo di una cella (un numero per cella in [`Tassello::uso`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Uso {
    #[default]
    Naturale = 0,
    Parco = 1,
    Prato = 2,
    Sport = 3,
    Cimitero = 4,
    Residenziale = 5,
    Commerciale = 6,
    Industriale = 7,
    Vigna = 8,
    Campo = 9,
    Acqua = 10,
    Piazza = 11,
    Roccia = 12,
}

/// Un edificio. Il contorno è in centimetri rispetto all'angolo del tassello.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Edificio {
    /// Identificativo stabile: da qui nasce il seme, quindi la casa è sempre uguale.
    pub id: u64,
    pub contorno: Vec<[i32; 2]>,
    /// Quota della base (sotto il punto più basso del terreno) e della gronda/cima, in metri.
    pub base: f32,
    pub cima: f32,
    /// Altezza vera del colmo sopra la gronda, 0 = non nota.
    pub alzata: f32,
    /// Colore vero del tetto (0xRRGGBB) se noto, altrimenti 0.
    pub colore_tetto: u32,
    pub tegole: bool,
    /// 0 edificio normale, 1 chiesa, 2 campanile, 3 altro (campo `k`).
    pub genere: u8,
    /// Campo `s`: 0 normale, 1 rustico in sasso, 2 rudere.
    pub stile: u8,
    /// Campo `r`: 0 non nota, 1 due falde, 2 padiglione, 3 piatto, 4 altra.
    pub forma_tetto: u8,
    /// Colore 0-5 scelto dai dati.
    pub tinta: u8,
    /// Con portico al piano terra.
    pub portico: bool,
}

#[derive(Clone, Copy, Debug, Default, Encode, Decode)]
pub struct Albero {
    /// Posizione in centimetri rispetto all'angolo del tassello.
    pub x: i32,
    pub z: i32,
    /// Tipo come nei dati: 0 latifoglia, 1 palma, 2 conifera…
    pub tipo: u8,
}

/// Blocco di un tassello.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Tassello {
    pub quote: Quote,
    /// Colore d'insieme in BC1 (sRGB), con tutti i livelli fino a 4 x 4; vuoto se la foto manca.
    pub foto_bc1: Vec<u8>,
    /// Bosco 0-255 per cella, `MASCHERA_LATO` x `MASCHERA_LATO`.
    pub bosco: Vec<u8>,
    /// [`Uso`] per cella.
    pub uso: Vec<u8>,
    pub edifici: Vec<Edificio>,
    pub alberi: Vec<Albero>,
}

/// Terreno lontano di tutto il cantone, a maglia larga: montagne all'orizzonte e ombre dei monti.
#[derive(Clone, Debug, Default, Encode, Decode)]
pub struct Orizzonte {
    pub colonne: u32,
    pub righe: u32,
    pub passo: f32,
    /// Coordinate del gioco del primo punto (nord-ovest).
    pub x0: f64,
    pub z0: f64,
    pub base: f32,
    pub scala: f32,
    pub quote: Vec<u16>,
    /// Colore medio per punto (sRGB, 3 byte), vuoto se manca.
    pub colori: Vec<u8>,
}

/// Voce dell'indice di un pacchetto.
#[derive(Clone, Copy, Debug, Encode, Decode)]
pub struct VoceIndice {
    pub id: IdTassello,
    pub inizio: u64,
    pub lunghezza: u32,
    /// Vero se il tassello sta nel cuore della regione (se no è margine: vale solo se nessun'altra regione lo ha nel cuore).
    pub cuore: bool,
}
