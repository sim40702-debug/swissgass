//! Il mondo vero sotto le ruote, costruito dai blocchi di [`sg_dati::formato`].
//!
//! Le regioni (strade, piazze, vie pedonali) e i tasselli (terreno, edifici) si caricano e si tolgono quando serve.
//! In ogni punto comanda la regione che lo ha nel suo cuore; se non è caricata, una che lo ha nel margine.
//! Le ricerche non allocano memoria.

mod acque;
mod edifici;
mod griglia;
mod strade;
mod terreno;
mod triangoli;

pub use edifici::EdificioSolido;
pub use strade::{StradaSotto, StradaVicina};
pub use terreno::{GrigliaTerreno, LATO_BLOCCO};

use crate::suolo::{Contatto, IdStrada, Limiti, PuntoStrada, Suolo};
use acque::Acque;
use edifici::Edifici;
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{Piazza, Quote, Regione, Superficie, Tassello};
use std::collections::{BTreeMap, HashMap};
use strade::Rete;
use triangoli::Triangoli;

/// Una strada più lontana di così in altezza non è quella su cui si sta (si è sotto un ponte o sopra una galleria).
const DISLIVELLO_MAX: f64 = 6.0;
/// Distanza dal bordo di un tassello non caricato a cui ci si ferma.
const MARGINE_VUOTO: f64 = 1.0;

struct RegioneSuolo {
    cuore: [f64; 4],
    area: [f64; 4],
    livello_lago: f64,
    /// Regione con il dettaglio vero (Locarno): cambia alcune regole di appoggio.
    dettaglio: bool,
    strade: Rete,
    pedonali: Rete,
    piazze: Triangoli,
    dati_piazze: Vec<(String, Superficie)>,
    acque: Acque,
}

struct TasselloSuolo {
    quote: Quote,
    edifici: Edifici,
}

/// Una regione già preparata: prepararla dura decine di millesimi di secondo e si può fare in un altro thread, metterla nel
/// mondo è immediato.
pub struct RegionePronta(Box<RegioneSuolo>);

impl RegionePronta {
    pub fn nuova(r: &Regione) -> Self {
        Self(Box::new(RegioneSuolo::nuova(r)))
    }
}

/// Un tassello già preparato, come [`RegionePronta`].
pub struct TasselloPronto(TasselloSuolo);

/// Implementazione vera di [`Suolo`].
#[derive(Default)]
pub struct SuoloMondo {
    regioni: Vec<Option<RegionePronta>>,
    tasselli: HashMap<IdTassello, TasselloSuolo>,
    griglia: Option<GrigliaTerreno>,
    edifici_liberi: Option<Edifici>,
    /// Ordinati per chiave: a parità di quota il risultato non dipende dall'ordine di caricamento.
    marciapiedi: BTreeMap<u64, Triangoli>,
    limiti: Option<Limiti>,
    appoggio_preciso: bool,
}

fn contiene(r: &[f64; 4], x: f64, z: f64) -> bool {
    x >= r[0] && x < r[1] && z >= r[2] && z < r[3]
}
fn facce<'a>(
    vertici: &'a [[f64; 3]],
    indici: &'a [u32],
    dato: u32,
) -> impl Iterator<Item = ([[f64; 3]; 3], u32)> + 'a {
    indici.as_chunks::<3>().0.iter().filter_map(move |t| {
        let v = |k: usize| vertici.get(t[k] as usize).copied();
        Some(([v(0)?, v(1)?, v(2)?], dato))
    })
}

impl RegioneSuolo {
    fn nuova(r: &Regione) -> Self {
        // pacchetti senza area: vale ovunque
        let area = if r.area[1] > r.area[0] {
            r.area
        } else {
            [
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
            ]
        };
        Self {
            cuore: r.cuore,
            area,
            livello_lago: r.livello_lago,
            dettaglio: r.dettaglio_locarno,
            strade: Rete::new(&r.strade, |_| 0.0),
            pedonali: Rete::new(&r.pedonali, |w| w / 2.0 + 1.0),
            piazze: Triangoli::new(
                r.piazze
                    .iter()
                    .enumerate()
                    .flat_map(|(n, p)| facce(&p.vertici, &p.indici, n as u32)),
            ),
            acque: Acque::new(&r.specchi),
            dati_piazze: r
                .piazze
                .iter()
                .map(|p: &Piazza| (p.nome.clone(), p.superficie))
                .collect(),
        }
    }
}

impl TasselloPronto {
    pub fn nuovo(id: IdTassello, t: &Tassello) -> Self {
        let (x0, z0) = id.angolo();
        let edifici = t
            .edifici
            .iter()
            .map(|e| EdificioSolido {
                contorno: e
                    .contorno
                    .iter()
                    .map(|p| [x0 + f64::from(p[0]) / 100.0, z0 + f64::from(p[1]) / 100.0])
                    .collect(),
                base: f64::from(e.base),
                cima: f64::from(e.cima),
                portici: e
                    .portici
                    .iter()
                    .map(|&(lato, y)| (usize::from(lato), f64::from(y)))
                    .collect(),
            })
            .collect();
        Self(TasselloSuolo {
            quote: t.quote.clone(),
            edifici: Edifici::new(edifici),
        })
    }
}

impl SuoloMondo {
    pub fn new() -> Self {
        Self::default()
    }

    // --------------------------------------------------------------------------------------- caricamento

    /// Aggiunge una regione e ritorna il suo numero (quello di [`IdStrada`]).
    pub fn carica_regione(&mut self, r: &Regione) -> u16 {
        self.metti_regione(RegionePronta::nuova(r))
    }
    pub fn metti_regione(&mut self, nuova: RegionePronta) -> u16 {
        let libero = self.regioni.iter().position(Option::is_none);
        let n = libero.unwrap_or(self.regioni.len());
        if n == self.regioni.len() {
            self.regioni.push(None);
        }
        self.regioni[n] = Some(nuova);
        n as u16
    }
    /// Toglie una regione e la ritorna: liberarla può durare qualche millesimo di secondo, si può fare altrove.
    pub fn scarica_regione(&mut self, numero: u16) -> Option<RegionePronta> {
        self.regioni.get_mut(usize::from(numero))?.take()
    }

    pub fn carica_tassello(&mut self, id: IdTassello, t: &Tassello) {
        self.metti_tassello(id, TasselloPronto::nuovo(id, t));
    }
    pub fn metti_tassello(&mut self, id: IdTassello, t: TasselloPronto) {
        self.tasselli.insert(id, t.0);
    }
    pub fn scarica_tassello(&mut self, id: IdTassello) {
        self.tasselli.remove(&id);
    }
    pub fn ha_tassello(&self, id: IdTassello) -> bool {
        self.tasselli.contains_key(&id)
    }
    /// Il terreno entro `raggio` metri è tutto caricato? Chi carica il mondo deve tenerlo vero: al bordo di un tassello
    /// che manca il veicolo si ferma.
    pub fn pronto(&self, x: f64, z: f64, raggio: f64) -> bool {
        let a = IdTassello::che_contiene(x - raggio, z - raggio);
        let b = IdTassello::che_contiene(x + raggio, z + raggio);
        (a.iz..=b.iz).all(|iz| (a.ix..=b.ix).all(|ix| self.ha_tassello(IdTassello::new(ix, iz))))
    }

    /// I marciapiedi disegnati diventano un appoggio per le ruote (solo dove c'è il dettaglio vero, come nella 0.18.0).
    /// `chiave` serve a toglierli o sostituirli.
    pub fn aggiungi_marciapiedi(&mut self, chiave: u64, vertici: &[[f64; 3]], indici: &[u32]) {
        self.marciapiedi
            .insert(chiave, Triangoli::new(facce(vertici, indici, 0)));
    }
    pub fn togli_marciapiedi(&mut self, chiave: u64) {
        self.marciapiedi.remove(&chiave);
    }

    /// Usa ovunque le regole di appoggio che la 0.18.0 ha solo nella regione di Locarno: tra i pezzi di una strada vale il
    /// più vicino, e le carreggiate sovrapposte si raccordano. Spento (come nella 0.18.0) nelle altre regioni le ruote in
    /// salita stanno "a scala", fino a mezzo metro fuori dall'asfalto che si vede.
    pub fn imposta_appoggio_preciso(&mut self, acceso: bool) {
        self.appoggio_preciso = acceso;
    }

    /// Limiti fissi del mondo (se non si danno, contano solo i tasselli caricati).
    pub fn imposta_limiti(&mut self, limiti: Limiti) {
        self.limiti = Some(limiti);
    }
    /// Usa una griglia di quote al posto dei tasselli (prove). I limiti sono i suoi bordi meno 5 m, come nella 0.18.0.
    pub fn imposta_griglia(&mut self, griglia: GrigliaTerreno) {
        let (x, z) = (griglia.meta_x - 5.0, griglia.meta_z - 5.0);
        self.limiti = Some(Limiti {
            x_min: -x,
            x_max: x,
            z_min: -z,
            z_max: z,
        });
        self.griglia = Some(griglia);
    }
    /// Edifici che non stanno in un tassello (prove, o solidi aggiunti dal gioco).
    pub fn imposta_edifici(&mut self, lista: Vec<EdificioSolido>) {
        self.edifici_liberi = Some(Edifici::new(lista));
    }

    // ---------------------------------------------------------------------------------------- ricerche

    fn regione_in(&self, x: f64, z: f64) -> Option<(u16, &RegioneSuolo)> {
        let presenti = || {
            self.regioni
                .iter()
                .enumerate()
                .filter_map(|(n, r)| r.as_ref().map(|r| (n as u16, &*r.0)))
        };
        presenti()
            .find(|(_, r)| contiene(&r.cuore, x, z))
            .or_else(|| presenti().find(|(_, r)| contiene(&r.area, x, z)))
    }

    /// Nome della strada, piazza o via ("" se non ne ha).
    pub fn nome(&self, id: IdStrada) -> &str {
        let regione = |n: u16| {
            self.regioni
                .get(usize::from(n))
                .and_then(Option::as_ref)
                .map(|r| &r.0)
        };
        match id {
            IdStrada::Nessuna | IdStrada::Marciapiede => "",
            IdStrada::Strada { regione: n, indice } => {
                regione(n).map_or("", |r| r.strade.nome(indice))
            }
            IdStrada::Pedonale { regione: n, indice } => {
                regione(n).map_or("", |r| r.pedonali.nome(indice))
            }
            IdStrada::Piazza { regione: n, indice } => regione(n)
                .and_then(|r| r.dati_piazze.get(indice as usize))
                .map_or("", |p| p.0.as_str()),
        }
    }

    /// La strada, piazza, via o marciapiede sotto il punto: port di `stradaSotto`.
    pub fn strada_sotto(&self, x: f64, z: f64, y: f64) -> Option<(IdStrada, StradaSotto)> {
        let (n, r) = self.regione_in(x, z)?;
        self.sotto_in(n, r, x, z, y)
    }

    fn sotto_in(
        &self,
        regione: u16,
        r: &RegioneSuolo,
        x: f64,
        z: f64,
        y: f64,
    ) -> Option<(IdStrada, StradaSotto)> {
        let carreggiata = |m: StradaSotto| {
            let indice = m.numero.unwrap_or_default();
            (IdStrada::Strada { regione, indice }, m)
        };
        if !r.dettaglio {
            return r
                .strade
                .sotto(x, z, y, self.appoggio_preciso, self.appoggio_preciso)
                .map(carreggiata);
        }
        let pavimento = |y: f64, differenza: f64, grado: i32, superficie: Superficie| StradaSotto {
            numero: None,
            distanza: 0.0,
            larghezza: 0.0,
            grado,
            y,
            galleria: false,
            ponte: false,
            differenza,
            direzione: [1.0, 0.0],
            superficie,
        };
        if let Some((quota, indice)) = r.piazze.qui(x, z, y) {
            let differenza = (quota - y).abs();
            if differenza < 3.0 {
                let superficie = r.dati_piazze[indice as usize].1;
                let id = IdStrada::Piazza { regione, indice };
                return Some((id, pavimento(quota, differenza, -1, superficie)));
            }
        }
        let pedonale = || {
            r.pedonali
                .pedonale_sotto(x, z, y)
                .map(|(indice, m)| (IdStrada::Pedonale { regione, indice }, m))
        };
        let mut migliore = r.strade.sotto(x, z, y, true, false).map(carreggiata);
        // una via pedonale sopra una galleria (o sotto un ponte)
        if migliore.as_ref().is_some_and(|m| m.1.differenza > 2.0)
            && let Some(via) = pedonale()
            && via.1.differenza < 1.5
        {
            return Some(via);
        }
        if migliore
            .as_ref()
            .is_none_or(|m| !m.1.galleria && !m.1.ponte)
        {
            if let Some(quota) = self.marciapiede_sotto(x, z, y) {
                let differenza = (quota - y).abs();
                match &mut migliore {
                    // il marciapiede sta sopra la strada (il margine di mezzo metro della carreggiata non lo copre)
                    Some((_, m)) if quota > m.y => {
                        m.y = quota;
                        m.superficie = Superficie::Marciapiede;
                        m.differenza = differenza;
                    }
                    Some(_) => {}
                    None => {
                        let m = pavimento(quota, differenza, i32::MAX, Superficie::Marciapiede);
                        migliore = Some((IdStrada::Marciapiede, m));
                    }
                }
            }
            if migliore.is_none() {
                migliore = pedonale();
            }
        }
        migliore
    }

    fn marciapiede_sotto(&self, x: f64, z: f64, y: f64) -> Option<f64> {
        let mut migliore: Option<f64> = None;
        for blocco in self.marciapiedi.values() {
            if let Some((quota, _)) = blocco.qui(x, z, y)
                && migliore.is_none_or(|m| (quota - y).abs() < (m - y).abs())
            {
                migliore = Some(quota);
            }
        }
        migliore.filter(|q| (q - y).abs() < 1.5)
    }

    /// Quota del terreno; `None` dove non è caricato. Sui tasselli è la stessa superficie che si disegna, e sui laghi il
    /// pelo dell'acqua invece del fondale.
    pub fn quota_terreno(&self, x: f64, z: f64) -> Option<f64> {
        let acque = self.regione_in(x, z).map(|(_, r)| &r.acque);
        self.fondo(x, z)
            .map(|y| acque.map_or(y, |a| a.sopra(x, z, y)))
    }

    fn fondo(&self, x: f64, z: f64) -> Option<f64> {
        if let Some(g) = &self.griglia {
            return g.quota(x, z);
        }
        let id = IdTassello::che_contiene(x, z);
        let nel = |id: IdTassello| {
            let (x0, z0) = id.angolo();
            self.tasselli
                .get(&id)
                .map(|t| t.quote.altezza(x - x0, z - z0))
        };
        nel(id).or_else(|| {
            // appena oltre il bordo di un tassello caricato: ogni tassello ha un punto (4 m) in più per lato
            const OLTRE: f64 = 4.0;
            [(-OLTRE, 0.0), (OLTRE, 0.0), (0.0, -OLTRE), (0.0, OLTRE)]
                .into_iter()
                .map(|(dx, dz)| IdTassello::che_contiene(x + dx, z + dz))
                .find_map(|vicino| (vicino != id).then(|| nel(vicino)).flatten())
        })
    }

    /// Strada più vicina entro `raggio` metri (cartelli, strisce, mappa).
    pub fn strada_vicina(&self, x: f64, z: f64, raggio: f64) -> Option<(IdStrada, StradaVicina)> {
        let (regione, r) = self.regione_in(x, z)?;
        r.strade.vicina(x, z, raggio).map(|s| {
            let indice = s.indice;
            (IdStrada::Strada { regione, indice }, s)
        })
    }
}

impl Suolo for SuoloMondo {
    fn quota_suolo(&self, x: f64, z: f64, y_attuale: f64) -> Contatto {
        let regione = self.regione_in(x, z);
        let dettaglio = regione.is_some_and(|(_, r)| r.dettaglio);
        let sotto = regione.and_then(|(n, r)| self.sotto_in(n, r, x, z, y_attuale));
        if let Some((strada, s)) = sotto
            && s.differenza < DISLIVELLO_MAX
        {
            return Contatto {
                y: s.y,
                superficie: s.superficie,
                su_strada: true,
                strada,
                galleria: s.galleria,
                ponte: s.ponte,
                dettaglio,
            };
        }
        // senza terreno caricato si resta alla quota dov'è: mai un buco sotto le ruote
        let y = self.fondo(x, z).unwrap_or(y_attuale);
        let y = regione.map_or(y, |(_, r)| r.acque.sopra(x, z, y));
        Contatto {
            dettaglio,
            ..Contatto::terreno(y)
        }
    }

    fn dentro_edificio(&self, x: f64, z: f64, y: f64) -> bool {
        if self
            .edifici_liberi
            .as_ref()
            .is_some_and(|e| e.dentro(x, z, y))
        {
            return true;
        }
        if self.tasselli.is_empty() {
            return false;
        }
        // un edificio sta nel tassello del suo centro ma può sporgere in quello accanto
        let qui = IdTassello::che_contiene(x, z);
        (-1..=1).any(|a| {
            (-1..=1).any(|b| {
                self.tasselli
                    .get(&IdTassello::new(qui.ix + a, qui.iz + b))
                    .is_some_and(|t| t.edifici.dentro(x, z, y))
            })
        })
    }

    fn livello_lago(&self, x: f64, z: f64) -> f64 {
        self.regione_in(x, z)
            .map_or(f64::NEG_INFINITY, |(_, r)| r.livello_lago)
    }

    fn limiti(&self, x: f64, z: f64) -> Limiti {
        let mut l = self.limiti.unwrap_or(Limiti::NESSUNO);
        let qui = IdTassello::che_contiene(x, z);
        if self.griglia.is_some() || !self.ha_tassello(qui) {
            return l;
        }
        // non si esce verso un tassello non caricato
        let (x0, z0) = qui.angolo();
        let manca = |a: i32, b: i32| !self.ha_tassello(IdTassello::new(qui.ix + a, qui.iz + b));
        if manca(-1, 0) {
            l.x_min = l.x_min.max(x0 + MARGINE_VUOTO);
        }
        if manca(1, 0) {
            l.x_max = l.x_max.min(x0 + LATO_TASSELLO - MARGINE_VUOTO);
        }
        if manca(0, -1) {
            l.z_min = l.z_min.max(z0 + MARGINE_VUOTO);
        }
        if manca(0, 1) {
            l.z_max = l.z_max.min(z0 + LATO_TASSELLO - MARGINE_VUOTO);
        }
        l
    }

    fn punto_strada_vicino(&self, x: f64, z: f64) -> Option<PuntoStrada> {
        self.regione_in(x, z)?.1.strade.punto_vicino(x, z)
    }
}
