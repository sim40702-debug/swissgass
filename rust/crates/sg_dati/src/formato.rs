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
use serde::Deserialize;

/// Cambia ogni volta che cambia il contenuto dei blocchi: un pacchetto di un'altra versione non viene aperto.
///
/// 2: campi in più per strade, edifici, ferrovie, zone, stazione di Locarno; quote con passo 1/64 m.
/// 3: quote e foto riordinate dentro il blocco del tassello per comprimerle meglio (vedi `pacchetto.rs`).
/// 4: [`Regione::lontano`], [`Regione::urbano`] e [`Orizzonte::bosco`].
pub const VERSIONE_FORMATO: u32 = 4;

// ------------------------------------------------------------------------------------------------- superfici

/// Fondo su cui poggiano le ruote. Decide aderenza, vibrazione, suono, polvere e materiale disegnato.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Encode, Decode, Deserialize)]
#[serde(rename_all = "lowercase")]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Encode, Decode, Deserialize)]
#[repr(u8)]
pub enum TipoStrada {
    #[serde(rename = "motorway")]
    Autostrada = 0,
    #[serde(rename = "trunk")]
    Semiautostrada = 1,
    #[serde(rename = "motorway_link")]
    RampaAutostrada = 2,
    #[serde(rename = "trunk_link")]
    RampaSemiautostrada = 3,
    #[serde(rename = "primary")]
    Principale = 4,
    #[serde(rename = "primary_link")]
    RaccordoPrincipale = 5,
    #[serde(rename = "secondary")]
    Secondaria = 6,
    #[serde(rename = "secondary_link")]
    RaccordoSecondaria = 7,
    #[serde(rename = "tertiary")]
    Terziaria = 8,
    #[serde(rename = "tertiary_link")]
    RaccordoTerziaria = 9,
    #[default]
    #[serde(rename = "residential")]
    Residenziale = 10,
    /// Anche i riempimenti tra carreggiate (`Strada::riempimento`), che non hanno una classe propria.
    #[serde(rename = "unclassified", alias = "riempimento")]
    NonClassificata = 11,
    #[serde(rename = "living_street")]
    ZonaIncontro = 12,
    /// Via pedonale o passeggiata (dettaglio di Locarno).
    #[serde(rename = "pedonale")]
    Pedonale = 13,
    /// Pontile o molo.
    #[serde(rename = "pontile")]
    Pontile = 14,
}

/// Una strada con quote e larghezze definitive. L'ordine nell'elenco è quello della versione 0.18.0.
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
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
    /// Senza righe sull'asfalto (campo `m` = 0: stradina a una corsia o strada dichiarata senza segnaletica).
    pub senza_righe: bool,
    /// Corsie nel verso dei punti e in quello contrario (campi `lf`, `lb`), 0 = non noto.
    pub corsie_avanti: u8,
    pub corsie_indietro: u8,
    /// Per punto: bit 1 = a destra (dalla parte di `(-dz, dx)`) e bit 2 = a sinistra c'è un'altra carreggiata o un riempimento
    /// (niente cordolo, guardrail o banchina da quel lato). Vuoto = mai.
    pub lati_chiusi: Vec<u8>,
    /// Per punto: riga tra due corsie affiancate agli svincoli. Il segno dice il lato (+ = destra, `(-dz, dx)`), il valore
    /// chi la disegna: 1 = io, tratteggiata; 2 = io, continua (sensi opposti); 3 = la disegna l'altra. Vuoto = mai.
    pub cuciture: Vec<i8>,
    /// La strada sta tutta sopra una piazza pavimentata di Locarno: non si disegna il suo asfalto.
    pub sotto_piazza: bool,
    /// Solo vie pedonali: per punto, 1 = sotto una strada o una piazza (il nastro lì non si disegna). Vuoto = mai.
    pub coperti: Vec<u8>,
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
#[derive(Clone, Copy, Debug, Encode, Decode, Deserialize)]
pub struct Braccio {
    /// Indice in [`Regione::strade`].
    pub strada: u32,
    /// Punto della strada che sta sul nodo.
    pub punto: u32,
    /// 1 = il braccio si allontana nel verso dei punti, -1 = nel verso contrario.
    pub verso: i8,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Incrocio {
    pub centro: [f64; 3],
    pub bracci: Vec<Braccio>,
}

/// Barriera tra carreggiate (New Jersey) o altro elemento lineare.
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Linea {
    /// 0 New Jersey, 1 guardrail, 2 muro, 3 ringhiera, 4 siepe, 5 recinzione.
    pub tipo: u8,
    pub altezza: f32,
    pub punti: Vec<[f64; 3]>,
}

/// Suolo pavimentato fatto di triangoli (piazze, marciapiedi e stazione di Locarno).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Piazza {
    pub nome: String,
    pub superficie: Superficie,
    pub vertici: Vec<[f64; 3]>,
    pub indici: Vec<u32>,
    /// Fa parte della stazione di Locarno.
    pub stazione: bool,
}

// ------------------------------------------------------------------------------------- acque, ferrovie, altro

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Specchio {
    pub contorno: Vec<[f64; 2]>,
    pub buchi: Vec<Vec<[f64; 2]>>,
    /// Quota del pelo dell'acqua; `None` = segue il terreno (fiumi larghi).
    pub quota: Option<f64>,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Fiume {
    pub larghezza: f32,
    pub punti: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Diga {
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
    pub cima: f64,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Ferrovia {
    pub nome: String,
    /// Tipo OSM: `rail`, `narrow_gauge`, `funicular`, `light_rail`…
    pub tipo: String,
    pub ponte: bool,
    pub galleria: bool,
    pub punti: Vec<[f64; 3]>,
    /// Tratto già compreso nei binari veri di [`Stazione`]: non si disegna due volte.
    pub nella_stazione: bool,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Funivia {
    pub nome: String,
    pub tipo: String,
    /// Punti della fune (x, y, z) e se lì c'è un sostegno o una stazione.
    pub punti: Vec<([f64; 3], bool)>,
}

#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Localita {
    pub nome: String,
    /// `city`, `town`, `village`, `hamlet`, `locality`…
    pub tipo: String,
    pub x: f64,
    pub z: f64,
}

/// Area di uso del suolo: tipo come nei dati (`parco`, `prato`, `cimitero`, `sport`, `residenziale`…).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Area {
    pub tipo: String,
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
    pub buchi: Vec<Vec<[f64; 2]>>,
}

/// Grande zona con il suo nome (Locarnese, Valle Verzasca…).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Zona {
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
    /// Dove scrivere il nome sulla mappa, e se va scritto in verticale (valli strette da nord a sud).
    pub etichetta: [f64; 2],
    pub verticale: bool,
}

/// Contorno con un nome (tettoie e volumi della stazione).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Sagoma {
    pub nome: String,
    pub contorno: Vec<[f64; 2]>,
}

/// Binario vero della stazione, da ovest a est.
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Binario {
    pub nome: String,
    pub punti: Vec<[f64; 3]>,
}

/// Un oggetto della stazione con posizione e direzione (vettore unitario `avanti` = asse lungo).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Posato {
    /// `ghisa`, `acciaio`, `galleria` (colonne); `tilo`, `rame` (treni); `fart`, `posta` (bus); vuoto per il resto.
    pub tipo: String,
    /// Centro; `y` = base (0 se nei dati non c'è: si appoggia al suolo).
    pub centro: [f64; 3],
    pub avanti: [f64; 2],
    /// Lunghezza, larghezza, altezza in metri; 0 = quella del modello.
    pub misure: [f32; 3],
    /// Treni: -1 carrozza di testa a ovest, 1 a est, 0 in mezzo. Auto: colore 0-6.
    pub variante: i8,
}

/// Tutto quello che serve a disegnare la stazione di Locarno (le superfici sono in [`Regione::piazze`], gli urti sono
/// edifici con `solo_urti`). Le regole di disegno sono in `anteprima/src/stazione_disegno.js`.
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Stazione {
    pub binari: Vec<Binario>,
    /// Tettoie e corpi: `binario1`, `binario23`, `volta`, `chiosco`, `magazzino`, `scalo`…
    pub tetti: Vec<Sagoma>,
    /// Portali della linea di contatto: (x, z del palo sud, z del palo nord).
    pub portali: Vec<[f64; 3]>,
    pub colonne: Vec<Posato>,
    pub treni: Vec<Posato>,
    pub respingenti: Vec<Posato>,
    pub bus: Vec<Posato>,
    pub auto: Vec<Posato>,
    pub cabine: Vec<Posato>,
    pub ascensori: Vec<[f64; 2]>,
    pub ringhiere: Vec<Vec<[f64; 2]>>,
    /// File di stalli: x0, z0, x1, z1, profondità (verso nord se negativa).
    pub stalli: Vec<[f64; 5]>,
    pub stalli_piazza: [f64; 5],
    pub aiuola: [f64; 2],
    pub palma: [f64; 2],
    pub bandiere: Vec<[f64; 2]>,
    pub fontanelle: Vec<[f64; 2]>,
}

/// Oggetti puntuali: (x, z, angolo in gradi oppure tipo, come nei dati di partenza).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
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

/// Lato delle celle di [`Griglia80`] in metri.
pub const LATO_QUARTIERE: f64 = 80.0;

/// Quanto è fitta la città, in celle da 80 m (`analizzaZone` di `edifici.js`: ogni valore è la media di 3 x 3 celle).
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
pub struct Griglia80 {
    /// Angolo nord-ovest della prima cella.
    pub x0: f64,
    pub z0: f64,
    pub colonne: u32,
    pub righe: u32,
    /// Parte di suolo coperta da edifici, 0-255 = 0-1. Righe da nord a sud. Nella 0.18.0 i marciapiedi cominciano da
    /// 0,07 (18), un quartiere residenziale da 0,085 (22), il centro da 0,24 (61).
    pub densita: Vec<u8>,
    /// 0 periferia o campagna, 1 residenziale, 2 centro storico, 3 commerciale, 4 industriale.
    pub genere: Vec<u8>,
}

impl Griglia80 {
    /// Densità (0-1) e genere della cella che contiene il punto; fuori dalla griglia è campagna.
    pub fn qui(&self, x: f64, z: f64) -> (f32, u8) {
        let c = ((x - self.x0) / LATO_QUARTIERE).floor();
        let r = ((z - self.z0) / LATO_QUARTIERE).floor();
        if c < 0.0 || r < 0.0 || c >= self.colonne as f64 || r >= self.righe as f64 {
            return (0.0, 0);
        }
        let i = r as usize * self.colonne as usize + c as usize;
        (self.densita[i] as f32 / 255.0, self.genere[i])
    }
}

/// Blocco unico della regione.
#[derive(Clone, Debug, Default, Encode, Decode, Deserialize)]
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
    /// Tutta l'area della regione, margine compreso: x min, x max, z min, z max.
    pub area: [f64; 4],
    /// Nodi in comune tra strade (incroci) in mezzi metri: `[round(x * 2), round(z * 2)]` nelle coordinate della regione
    /// 0.18.0 riportate a quelle del gioco. Servono per interrompere le righe prima degli incroci.
    pub nodi_incrocio: Vec<[i32; 2]>,
    /// Perimetro del dettaglio di Locarno e larghezza della fascia in cui sfuma a zero (vuoto fuori da Locarno).
    pub perimetro_locarno: Vec<[f64; 2]>,
    pub sfuma_locarno: f64,
    pub stazione: Option<Stazione>,
    /// Attribuzioni da mostrare nel gioco.
    pub fonti: Vec<String>,
    /// Tutta l'area a passo 20 m, per disegnare i monti lontani senza aprire i tasselli. Sui laghi la quota è quella del
    /// pelo dell'acqua (non il fondale) e il colore quello dell'acqua. Un punto ogni 5 delle quote dei tasselli.
    #[serde(skip)]
    pub lontano: Orizzonte,
    /// Zone abitate: per marciapiedi, banchine e arredo senza aprire i tasselli.
    pub urbano: Griglia80,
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

/// Metri per unità delle quote. È una potenza di due e la base è un suo multiplo: così `base + valore * scala` è esatto in
/// `f32` e i punti in comune tra tasselli vicini hanno la stessa quota bit per bit.
pub const SCALA_QUOTE: f32 = 1.0 / 64.0;

impl Quote {
    pub fn quota(&self, c: usize, r: usize) -> f32 {
        self.base + self.valori[r * QUOTE_LATO + c] as f32 * self.scala
    }

    /// Quota nel punto a `dx`, `dz` metri dall'angolo nord-ovest del tassello (da 0 a 500), sui due triangoli della cella.
    ///
    /// La diagonale va dall'angolo nord-EST all'angolo sud-OVEST della cella, come nella mesh della 0.18.0: chi disegna
    /// deve usare la stessa (triangoli NO-SO-NE e NE-SO-SE), perché il convertitore garantisce su questi due triangoli che
    /// il terreno stia sotto l'asfalto.
    pub fn altezza(&self, dx: f64, dz: f64) -> f64 {
        let massimo = (QUOTE_LATO - 1) as f64 - 1e-9;
        let u = (dx / PASSO_QUOTE + 1.0).clamp(0.0, massimo);
        let v = (dz / PASSO_QUOTE + 1.0).clamp(0.0, massimo);
        let (c, r) = (u as usize, v as usize);
        let q = |c, r| self.quota(c, r) as f64;
        su_triangoli(
            q(c, r),
            q(c + 1, r),
            q(c, r + 1),
            q(c + 1, r + 1),
            u - c as f64,
            v - r as f64,
        )
    }
}

/// Interpolazione sui due triangoli di una cella (diagonale nord-est / sud-ovest). `fx` verso est e `fz` verso sud, 0-1.
pub fn su_triangoli(no: f64, ne: f64, so: f64, se: f64, fx: f64, fz: f64) -> f64 {
    if fx + fz <= 1.0 {
        no + (ne - no) * fx + (so - no) * fz
    } else {
        se + (so - se) * (1.0 - fx) + (ne - se) * (1.0 - fz)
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
    /// 0 edificio normale, 1 chiesa, 2 campanile o torre, 3 rudere: muri bassi senza tetto (campo `k`).
    pub genere: u8,
    /// Campo `s`: 0 normale, 1 rustico in sasso, 2 rustico intonacato.
    pub stile: u8,
    /// Campo `r`: 0 non nota, 1 due falde, 2 padiglione, 3 piatto, 4 una falda sola.
    pub forma_tetto: u8,
    /// Colore 0-5 scelto dai dati.
    pub tinta: u8,
    /// Con portico al piano terra.
    pub portico: bool,
    /// Lati con il portico: (lato k = dal punto k al k + 1, quota del pavimento).
    pub portici: Vec<(u16, f32)>,
    /// Altezze e tetto misurati (Locarno): `alzata` = 0 vuol dire davvero tetto piatto.
    pub misurato: bool,
    /// Colmo di traverso rispetto al lato lungo (campo `o`).
    pub colmo_traverso: bool,
    /// Altezza della punta di una torre, 0 = niente punta.
    pub punta: f32,
    /// Non si disegna: serve solo per gli urti (colonne, treni e corpi della stazione di Locarno).
    pub solo_urti: bool,
}

#[derive(Clone, Copy, Debug, Default, Encode, Decode)]
pub struct Albero {
    /// Posizione in centimetri rispetto all'angolo del tassello.
    pub x: i32,
    pub z: i32,
    /// 0 latifoglia, 1 palma, 2 conifera, 255 = non nota (la sceglie il gioco dal carattere del luogo).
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
    /// Celle (r * `MASCHERA_LATO` + c) dove il tubo di una galleria attraversa la superficie, cioè gli imbocchi: lì il
    /// terreno va forato, se no chiude l'ingresso.
    pub fori: Vec<u16>,
}

/// Terreno a maglia larga: tutto il cantone (`orizzonte.sgo`) o l'area di una regione ([`Regione::lontano`]).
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
    /// 0 = nessun dato (fuori dalle regioni preparate); se no quota = base + valore * scala. Righe da nord a sud.
    pub quote: Vec<u16>,
    /// Colore medio per punto (sRGB, 3 byte), vuoto se manca.
    pub colori: Vec<u8>,
    /// Bosco 0-255 per punto, vuoto se manca (come in `orizzonte.sgo`).
    pub bosco: Vec<u8>,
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

/// Contenuto del file `materiali.sgm` preparato da `sg_materiali`.
#[derive(Encode, Decode)]
pub struct FileMateriali {
    pub lato: u32,
    pub livelli: u32,
    /// Per ogni strato (ordine di `sg_forme::strato::Strato::TUTTI`) i livelli uno dopo l'altro, BC7.
    pub colore: Vec<Vec<u8>>,
    pub rilievo: Vec<Vec<u8>>,
}

/// Un albero (o una macchia di bosco) visto da lontano: 8 giri x 4 altezze in un'immagine sola.
#[derive(Encode, Decode)]
pub struct ImmagineLontana {
    /// Numero di `sg_forme::piante::Specie`; da 200 in su sono macchie di bosco.
    pub specie: u8,
    pub variante: u8,
    /// Misure inquadrate (m).
    pub raggio: f32,
    pub basso: f32,
    pub alto: f32,
    /// Colore e copertura; normale (x, y), luce che passa, buio (a metà risoluzione). BC7, tutti i livelli in fila.
    pub colore: Vec<u8>,
    pub rilievo: Vec<u8>,
}

/// Contenuto del file `natura.sgn` preparato da `sg_natura`.
#[derive(Encode, Decode)]
pub struct FileNatura {
    /// `sg_forme::piante::VERSIONE_PIANTE` con cui sono state fatte le immagini lontane.
    pub versione: u32,
    /// Carte (ordine di `sg_forme::piante::rametti::Rametto::TUTTI`): lato del colore, il rilievo è la metà.
    pub lato: u32,
    pub livelli: u32,
    pub colore: Vec<Vec<u8>>,
    pub rilievo: Vec<Vec<u8>>,
    pub largo_i: u32,
    pub alto_i: u32,
    pub livelli_i: u32,
    pub immagini: Vec<ImmagineLontana>,
}
