//! Magazzino del mondo: dei pacchetti sul disco si leggono subito solo gli indici. La parte di ogni regione (strade, acque,
//! piazze…) si carica quando ci si avvicina e si libera quando si è lontani; i tasselli, quando servono.
//!
//! Il mondo è uno solo: di ogni tassello è padrona una regione sola (quella che lo ha nel cuore, altrimenti una che lo ha nel
//! margine), anche quando non è caricata. Ciò che attraversa i tasselli si divide con la stessa regola, dal punto di mezzo di
//! ogni pezzo: così al confine non c'è niente due volte e non manca niente.
//!
//! Si usa da più thread: chi costruisce una geometria chiede i tasselli e, se mancano, li legge lui.

use bevy::prelude::Resource;
use glam::Vec2;
use sg_dati::coord::{IdTassello, LATO_TASSELLO, a_lv95};
use sg_dati::formato::{Orizzonte, Regione, Tassello};
use sg_dati::pacchetto::{Errore, Pacchetto, leggi_valore};
use sg_forme::edifici::luoghi::Paesi;
use sg_forme::rete::Rete;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

/// Una regione si carica quando il suo cuore è più vicino di così (m), e si libera quando è più lontano di [`LONTANA`].
pub const VICINA: f64 = 9000.0;
pub const LONTANA: f64 = 16000.0;

/// La parte di regione caricata.
pub struct RegioneViva {
    /// Posto nel magazzino ([`Magazzino::scaffali`]): non cambia finché il gioco è aperto.
    pub numero: usize,
    pub regione: Arc<Regione>,
    pub rete: Rete,
    pub paesi: Paesi,
}

/// Un pacchetto sul disco: ciò che se ne sa senza caricarlo.
pub struct Scaffale {
    pub id: String,
    /// x min, x max, z min, z max.
    pub cuore: [f64; 4],
    /// Rettangolo coperto dai suoi tasselli.
    pub area: [f64; 4],
    pacchetto: Pacchetto,
    stato: Mutex<Stato>,
    /// Chi carica lo tiene chiuso: gli altri aspettano invece di caricare due volte.
    carico: Mutex<()>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stato {
    Chiusa,
    InArrivo,
    Viva,
    Guasta,
    /// Della stessa regione c'è un pacchetto che vale di più (scaricato o più nuovo). Torna utile se quello è rovinato.
    Riserva,
}

/// Lavoro da fare in secondo piano ([`Magazzino::da_fare`], [`Magazzino::esegui`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lavoro {
    Carica(usize),
    Libera(usize),
}

/// Contorno di un edificio in metri dall'angolo del tassello, con il suo rettangolo.
pub struct Pianta {
    pub contorno: Vec<Vec2>,
    pub min: Vec2,
    pub max: Vec2,
    pub base: f32,
    pub cima: f32,
}

pub struct TasselloVivo {
    pub id: IdTassello,
    pub dati: Tassello,
    pub piante: Vec<Pianta>,
}

impl TasselloVivo {
    fn nuovo(id: IdTassello, mut dati: Tassello) -> Self {
        // da qui passano disegno, ombre e fisica: ciò che si aggiunge vale per tutti
        dati.edifici
            .extend(sg_forme::edifici::monumenti::aggiunti(id));
        let piante = dati
            .edifici
            .iter()
            .map(|e| {
                let contorno: Vec<Vec2> = e
                    .contorno
                    .iter()
                    .map(|p| Vec2::new(p[0] as f32 / 100.0, p[1] as f32 / 100.0))
                    .collect();
                let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for p in &contorno {
                    min = min.min(*p);
                    max = max.max(*p);
                }
                Pianta {
                    contorno,
                    min,
                    max,
                    base: e.base,
                    cima: e.cima,
                }
            })
            .collect();
        Self { id, dati, piante }
    }
}

#[derive(Resource, Clone)]
pub struct Magazzino(Arc<Dentro>);

struct Dentro {
    /// Si aggiungono soltanto: il numero di una regione non cambia mai.
    scaffali: RwLock<Arc<Vec<Arc<Scaffale>>>>,
    /// Cresce quando cambiano i padroni dei tasselli.
    confini: AtomicU32,
    /// [`VICINA`] e [`LONTANA`]; le prove le accorciano con la variabile `SG_REGIONI=vicina,lontana` (metri).
    distanze: (f64, f64),
    /// Quale regione possiede un tassello: prima il cuore, poi il margine.
    padrone: RwLock<HashMap<IdTassello, usize>>,
    vive: RwLock<Arc<Vec<Arc<RegioneViva>>>>,
    /// Regioni tolte che qualcuno sta ancora usando: si liberano in secondo piano, mai nel fotogramma.
    cestino: Mutex<Vec<Arc<RegioneViva>>>,
    /// Regioni che servono dove si è adesso e non ci sono ancora.
    in_arrivo: AtomicUsize,
    generazione: AtomicU32,
    tasselli: Mutex<HashMap<IdTassello, Option<Arc<TasselloVivo>>>>,
    orizzonte: Option<Arc<Orizzonte>>,
}

fn chiave<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Distanza in pianta di un punto da un rettangolo.
fn fuori(r: &[f64; 4], x: f64, z: f64) -> f64 {
    let d = |v: f64, a: f64, b: f64| (a - v).max(v - b).max(0.0);
    d(x, r[0], r[1]).hypot(d(z, r[2], r[3]))
}

fn dentro(r: &[f64; 4], x: f64, z: f64) -> bool {
    x >= r[0] && x < r[1] && z >= r[2] && z < r[3]
}

/// Il rettangolo che contiene tutti questi tasselli.
fn rettangolo(ids: impl Iterator<Item = IdTassello>) -> Option<[f64; 4]> {
    ids.fold(None, |r: Option<[f64; 4]>, id| {
        let (x, z) = id.angolo();
        let q = [x, x + LATO_TASSELLO, z, z + LATO_TASSELLO];
        Some(r.map_or(q, |r| {
            [
                r[0].min(q[0]),
                r[1].max(q[1]),
                r[2].min(q[2]),
                r[3].max(q[3]),
            ]
        }))
    })
}

fn distanze() -> Option<(f64, f64)> {
    let v = std::env::var("SG_REGIONI").ok()?;
    let (a, b) = v.split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn padroni(scaffali: &[Arc<Scaffale>]) -> HashMap<IdTassello, usize> {
    let mut p: HashMap<IdTassello, (usize, bool)> = HashMap::new();
    for (i, s) in scaffali.iter().enumerate() {
        if matches!(*chiave(&s.stato), Stato::Guasta | Stato::Riserva) {
            continue;
        }
        for v in s.pacchetto.voci() {
            p.entry(v.id)
                .and_modify(|k| {
                    if v.cuore && !k.1 {
                        *k = (i, true);
                    }
                })
                .or_insert((i, v.cuore));
        }
    }
    p.into_iter().map(|(id, (i, _))| (id, i)).collect()
}

impl Scaffale {
    fn apri(percorso: &Path) -> Result<Self, Errore> {
        let pacchetto = Pacchetto::apri(percorso)?;
        let area = rettangolo(pacchetto.voci().map(|v| v.id))
            .ok_or_else(|| Errore::Rovinato(percorso.to_path_buf()))?;
        let cuore = rettangolo(pacchetto.voci().filter(|v| v.cuore).map(|v| v.id)).unwrap_or(area);
        let (est, nord) = a_lv95(cuore[0], cuore[3]);
        Ok(Self {
            id: format!("R_{:.0}_{:.0}", est / 1000.0, nord / 1000.0),
            cuore,
            area,
            pacchetto,
            stato: Mutex::new(Stato::Chiusa),
            carico: Mutex::new(()),
        })
    }
}

impl Magazzino {
    /// Apre tutti i pacchetti `.sgr` di una cartella (solo gli indici) e l'orizzonte del cantone.
    /// I pacchetti rovinati si saltano: si ritornano gli errori da mostrare.
    pub fn apri(cartella: &Path) -> (Self, Vec<Errore>) {
        Self::apri_da(&[cartella])
    }

    /// Come [`Self::apri`], da più cartelle. Se una regione sta in più di una vale l'ultima: prima la cartella installata, poi
    /// quella delle regioni scaricate ([`sg_dati::impostazioni::cartella_scaricate`]). Un pacchetto rovinato o di un'altra
    /// versione non conta, e se il guasto si scopre solo caricandolo torna buono quello di prima. Le cartelle che mancano si
    /// saltano.
    pub fn apri_da<P: AsRef<Path>>(cartelle: &[P]) -> (Self, Vec<Errore>) {
        let mut errori = Vec::new();
        let mut scaffali: Vec<Arc<Scaffale>> = Vec::new();
        let mut orizzonte = None;
        for (n, cartella) in cartelle.iter().enumerate() {
            let cartella = cartella.as_ref();
            let mut file: Vec<_> = std::fs::read_dir(cartella)
                .map(|d| {
                    d.flatten()
                        .map(|f| f.path())
                        .filter(|p| p.extension().is_some_and(|e| e == "sgr"))
                        .collect()
                })
                .unwrap_or_default();
            file.sort();
            for f in file {
                match Scaffale::apri(&f) {
                    Ok(s) => {
                        for v in scaffali.iter().filter(|v| v.id == s.id) {
                            *chiave(&v.stato) = Stato::Riserva;
                        }
                        scaffali.push(Arc::new(s));
                    }
                    Err(e) => errori.push(e),
                }
            }
            let f = cartella.join("orizzonte.sgo");
            // nella cartella delle regioni scaricate di solito non c'è
            if n == 0 || f.is_file() {
                match leggi_valore::<Orizzonte>(&f) {
                    Ok(o) => orizzonte = Some(Arc::new(o)),
                    Err(e) => errori.push(e),
                }
            }
        }
        (
            Self(Arc::new(Dentro {
                padrone: RwLock::new(padroni(&scaffali)),
                distanze: distanze().unwrap_or((VICINA, LONTANA)),
                scaffali: RwLock::new(Arc::new(scaffali)),
                confini: AtomicU32::new(0),
                vive: RwLock::default(),
                cestino: Mutex::default(),
                in_arrivo: AtomicUsize::new(0),
                generazione: AtomicU32::new(0),
                tasselli: Mutex::default(),
                orizzonte,
            })),
            errori,
        )
    }

    /// Tutti i pacchetti sul disco, caricati o no.
    pub fn scaffali(&self) -> Arc<Vec<Arc<Scaffale>>> {
        self.0
            .scaffali
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    fn scaffale(&self, i: usize) -> Option<Arc<Scaffale>> {
        self.scaffali().get(i).cloned()
    }

    /// Aggiunge un pacchetto appena scaricato, a gioco aperto. Si legge solo l'indice; la regione si carica quando serve, come
    /// le altre. Se c'era già un pacchetto della stessa regione questo prende il suo posto. Ritorna il numero della regione.
    /// Legge il disco: meglio non nel fotogramma.
    pub fn aggiungi(&self, percorso: &Path) -> Result<usize, Errore> {
        let nuovo = Arc::new(Scaffale::apri(percorso)?);
        let (numero, vecchi) = {
            let mut posto = self
                .0
                .scaffali
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            let vecchi: Vec<usize> = (0..posto.len())
                .filter(|i| posto[*i].id == nuovo.id && *chiave(&posto[*i].stato) != Stato::Riserva)
                .collect();
            for i in &vecchi {
                *chiave(&posto[*i].stato) = Stato::Riserva;
            }
            let mut tutti = (**posto).clone();
            tutti.push(nuovo);
            let numero = tutti.len() - 1;
            *posto = Arc::new(tutti);
            (numero, vecchi)
        };
        if !vecchi.is_empty() {
            // chi c'era resta finché non è pronto il nuovo: si carica subito
            self.carica(numero);
        }
        self.rifai_padroni();
        let mut tolte = Vec::new();
        self.cambia_vive(|v| {
            tolte.extend(v.extract_if(.., |r| vecchi.contains(&r.numero)));
        });
        chiave(&self.0.cestino).extend(tolte);
        Ok(numero)
    }

    /// Cresce quando un tassello cambia padrone: chi ha diviso qualcosa con [`Self::proprieta`] lo deve rifare.
    pub fn confini(&self) -> u32 {
        self.0.confini.load(Ordering::Acquire)
    }

    fn rifai_padroni(&self) {
        let nuovi = padroni(&self.scaffali());
        *self
            .0
            .padrone
            .write()
            .unwrap_or_else(PoisonError::into_inner) = nuovi;
        // un tassello che non si leggeva, o che non c'era, adesso può esserci
        chiave(&self.0.tasselli).retain(|_, t| t.is_some());
        self.0.confini.fetch_add(1, Ordering::AcqRel);
        self.0.generazione.fetch_add(1, Ordering::AcqRel);
    }
    pub fn vuoto(&self) -> bool {
        self.scaffali().is_empty()
    }

    /// Le regioni caricate adesso.
    pub fn regioni(&self) -> Arc<Vec<Arc<RegioneViva>>> {
        self.0
            .vive
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    /// Cresce ogni volta che una regione arriva o se ne va.
    pub fn generazione(&self) -> u32 {
        self.0.generazione.load(Ordering::Acquire)
    }
    /// Quante regioni servono qui e non sono ancora pronte.
    pub fn in_arrivo(&self) -> usize {
        self.0.in_arrivo.load(Ordering::Acquire)
    }

    /// Che cosa c'è da caricare e da liberare con chi gioca in (x, z). Costa pochissimo: si chiama a ogni fotogramma.
    /// Ogni lavoro ritornato va passato a [`Self::esegui`], in secondo piano. Una regione alla volta, la più vicina.
    pub fn da_fare(&self, x: f64, z: f64) -> Vec<Lavoro> {
        let mut v = Vec::new();
        let (mut mancano, mut occupato) = (0, false);
        let mut prossima: Option<(f64, usize)> = None;
        let scaffali = self.scaffali();
        for (i, s) in scaffali.iter().enumerate() {
            let d = fuori(&s.cuore, x, z);
            let mut stato = chiave(&s.stato);
            match *stato {
                Stato::InArrivo => {
                    mancano += 1;
                    occupato = true;
                }
                Stato::Chiusa if d < self.0.distanze.0 => {
                    mancano += 1;
                    if prossima.is_none_or(|p| d < p.0) {
                        prossima = Some((d, i));
                    }
                }
                Stato::Viva if d > self.0.distanze.1 => {
                    *stato = Stato::Chiusa;
                    v.push(Lavoro::Libera(i));
                }
                _ => {}
            }
        }
        if let (Some((_, i)), false) = (prossima, occupato) {
            *chiave(&scaffali[i].stato) = Stato::InArrivo;
            v.push(Lavoro::Carica(i));
        }
        self.0.in_arrivo.store(mancano, Ordering::Release);
        v
    }

    /// Fa un lavoro di [`Self::da_fare`]. Fuori dal thread principale: caricare dura qualche decimo di secondo.
    pub fn esegui(&self, l: Lavoro) {
        match l {
            Lavoro::Carica(i) => {
                self.carica(i);
            }
            Lavoro::Libera(i) => self.libera(i),
        }
        // chi non è più usato da nessuno se ne va qui
        let morte: Vec<_> = {
            let mut c = chiave(&self.0.cestino);
            let (via, resta) = std::mem::take(&mut *c)
                .into_iter()
                .partition(|r| Arc::strong_count(r) == 1);
            *c = resta;
            via
        };
        drop(morte);
    }

    /// Una regione dal suo numero, se è caricata. Il numero resta lo stesso; il posto in [`Self::regioni`] no.
    pub fn viva_numero(&self, i: usize) -> Option<Arc<RegioneViva>> {
        self.regioni().iter().find(|r| r.numero == i).cloned()
    }

    fn cambia_vive(&self, f: impl FnOnce(&mut Vec<Arc<RegioneViva>>)) {
        let mut v = self.0.vive.write().unwrap_or_else(PoisonError::into_inner);
        let mut nuove = (**v).clone();
        f(&mut nuove);
        nuove.sort_by_key(|r| r.numero);
        *v = Arc::new(nuove);
        self.0.generazione.fetch_add(1, Ordering::AcqRel);
    }

    /// Carica una regione adesso (o aspetta chi la sta caricando). `None` se il pacchetto è rovinato: da quel momento i
    /// suoi tasselli passano alle vicine che li hanno nel margine.
    pub fn carica(&self, i: usize) -> Option<Arc<RegioneViva>> {
        let s = self.scaffale(i)?;
        let _chiuso = chiave(&s.carico);
        if let Some(r) = self.viva_numero(i) {
            *chiave(&s.stato) = Stato::Viva;
            return Some(r);
        }
        match s.pacchetto.regione() {
            Ok(r) => {
                let regione = Arc::new(r);
                let viva = Arc::new(RegioneViva {
                    numero: i,
                    rete: Rete::nuova(regione.clone()),
                    paesi: Paesi::nuovi(&regione.localita),
                    regione,
                });
                self.cambia_vive(|v| v.push(viva.clone()));
                let mut stato = chiave(&s.stato);
                if *stato != Stato::Riserva {
                    *stato = Stato::Viva;
                }
                drop(stato);
                Some(viva)
            }
            Err(e) => {
                bevy::log::error!("{e}");
                *chiave(&s.stato) = Stato::Guasta;
                // l'ultimo pacchetto messo da parte della stessa regione torna a valere
                if let Some(v) = self
                    .scaffali()
                    .iter()
                    .rev()
                    .find(|v| v.id == s.id && *chiave(&v.stato) == Stato::Riserva)
                {
                    *chiave(&v.stato) = Stato::Chiusa;
                }
                self.rifai_padroni();
                None
            }
        }
    }

    fn libera(&self, i: usize) {
        let Some(s) = self.scaffale(i) else {
            return;
        };
        let _chiuso = chiave(&s.carico);
        // nel frattempo qualcuno può averla chiesta di nuovo
        if *chiave(&s.stato) != Stato::Chiusa {
            return;
        }
        let mut tolta = None;
        self.cambia_vive(|v| {
            if let Some(k) = v.iter().position(|r| r.numero == i) {
                tolta = Some(v.remove(k));
            }
        });
        chiave(&self.0.cestino).extend(tolta);
    }

    /// Carica subito la regione di un punto: all'avvio e dopo uno spostamento, non mentre si guida.
    pub fn prepara(&self, x: f64, z: f64) -> Option<Arc<RegioneViva>> {
        self.carica(self.padrone(IdTassello::che_contiene(x, z))?)
    }
    /// Carica tutto ciò che c'è sul disco (strumenti e prove).
    pub fn carica_tutte(&self) {
        for (i, s) in self.scaffali().iter().enumerate() {
            if *chiave(&s.stato) != Stato::Riserva {
                self.carica(i);
            }
        }
    }
    /// La parte di regione letta senza tenerla: per chi le guarda tutte una volta sola.
    pub fn di_passaggio(&self, i: usize) -> Option<Arc<Regione>> {
        if let Some(r) = self.viva_numero(i) {
            return Some(r.regione.clone());
        }
        self.scaffale(i)?.pacchetto.regione().ok().map(Arc::new)
    }

    pub fn orizzonte(&self) -> Option<Arc<Orizzonte>> {
        self.0.orizzonte.clone()
    }

    /// Numero della regione padrona di un tassello, caricata o no.
    pub fn padrone(&self, id: IdTassello) -> Option<usize> {
        self.0
            .padrone
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .copied()
    }
    /// Un pezzo con il punto di mezzo in (x, z) è di questa regione?
    pub fn e_di(&self, numero: usize, x: f64, z: f64) -> bool {
        self.padrone(IdTassello::che_contiene(x, z)) == Some(numero)
    }

    /// Il tassello c'è sul disco.
    pub fn esiste(&self, id: IdTassello) -> bool {
        self.padrone(id).is_some()
    }

    /// Il tassello c'è e la sua regione è caricata: si può costruire ciò che dipende da strade, acque e quartieri.
    pub fn viva(&self, id: IdTassello) -> bool {
        self.regione_di(id).is_some()
    }

    /// Il tassello non è sul disco (pacchetto ridotto), ma una regione caricata ne ha il terreno a maglia larga.
    pub fn solo_largo(&self, id: IdTassello) -> bool {
        let (x, z) = id.centro();
        !self.esiste(id) && self.larga().regione(x, z).is_some()
    }

    /// La regione padrona di un tassello, se è caricata.
    pub fn regione_di(&self, id: IdTassello) -> Option<Arc<RegioneViva>> {
        self.viva_numero(self.padrone(id)?)
    }

    /// Regione che contiene il punto (nel cuore, se possibile), se è caricata.
    pub fn regione_qui(&self, x: f64, z: f64) -> Option<Arc<RegioneViva>> {
        self.regione_di(IdTassello::che_contiene(x, z))
    }

    /// I rettangoli di cui è padrona una regione, uniti il più possibile: di solito uno solo, il cuore.
    pub fn proprieta(&self, numero: usize) -> Vec<[f64; 4]> {
        let Some(s) = self.scaffale(numero) else {
            return Vec::new();
        };
        let mut miei: std::collections::BTreeSet<(i32, i32)> = s
            .pacchetto
            .voci()
            .filter(|v| self.padrone(v.id) == Some(numero))
            .map(|v| (v.id.iz, v.id.ix))
            .collect();
        let mut v = Vec::new();
        while let Some(&(z0, x0)) = miei.first() {
            let mut x1 = x0 + 1;
            while miei.contains(&(z0, x1)) {
                x1 += 1;
            }
            let mut z1 = z0 + 1;
            while (x0..x1).all(|x| miei.contains(&(z1, x))) {
                z1 += 1;
            }
            for z in z0..z1 {
                for x in x0..x1 {
                    miei.remove(&(z, x));
                }
            }
            v.push([x0, x1, z0, z1].map(|n| f64::from(n) * LATO_TASSELLO));
        }
        v
    }

    /// Legge un tassello dalla sua regione; se lì è rovinato, da un altro pacchetto che ce l'ha.
    fn leggi(&self, i: usize, id: IdTassello) -> Option<Tassello> {
        match self.scaffale(i)?.pacchetto.tassello(id) {
            Ok(t) => Some(t),
            Err(e) => {
                bevy::log::error!("tassello {id:?}: {e}");
                self.scaffali()
                    .iter()
                    .enumerate()
                    .filter(|(k, s)| *k != i && s.pacchetto.contiene(id))
                    .find_map(|(_, s)| s.pacchetto.tassello(id).ok())
            }
        }
    }

    /// Il tassello, letto dal disco se serve. Da chiamare fuori dal thread principale.
    pub fn tassello(&self, id: IdTassello) -> Option<Arc<TasselloVivo>> {
        if let Some(t) = chiave(&self.0.tasselli).get(&id) {
            return t.clone();
        }
        let i = self.padrone(id)?;
        let letto = self
            .leggi(i, id)
            .map(|t| Arc::new(TasselloVivo::nuovo(id, t)));
        chiave(&self.0.tasselli).entry(id).or_insert(letto).clone()
    }

    /// Il tassello senza tenerlo in memoria: per le mappe, che ne guardano molti e lontani una volta sola.
    pub fn tassello_di_passaggio(&self, id: IdTassello) -> Option<Arc<TasselloVivo>> {
        if let Some(t) = self.in_memoria(id) {
            return Some(t);
        }
        let i = self.padrone(id)?;
        let t = self.leggi(i, id)?;
        Some(Arc::new(TasselloVivo::nuovo(id, t)))
    }

    /// Solo se è già in memoria (thread principale).
    pub fn in_memoria(&self, id: IdTassello) -> Option<Arc<TasselloVivo>> {
        chiave(&self.0.tasselli).get(&id).cloned().flatten()
    }

    /// Dimentica i tasselli più lontani di `raggio` dal punto.
    pub fn sfoltisci(&self, x: f64, z: f64, raggio: f64) {
        chiave(&self.0.tasselli).retain(|id, _| distanza(*id, x, z) < raggio);
    }

    pub fn quanti(&self) -> usize {
        chiave(&self.0.tasselli).len()
    }

    /// Un tassello e i suoi otto vicini.
    pub fn vicinato(&self, id: IdTassello) -> Vicinato {
        let mut t = Vec::with_capacity(9);
        for dz in -1..=1 {
            for dx in -1..=1 {
                t.push(self.tassello(IdTassello::new(id.ix + dx, id.iz + dz)));
            }
        }
        Vicinato { id, t }
    }

    /// Le maglie larghe che ci sono adesso. Chi chiede molte quote la prende una volta sola.
    pub fn larga(&self) -> Larga {
        Larga {
            vive: self.regioni(),
            orizzonte: self.orizzonte(),
        }
    }

    /// Quota del terreno a maglia larga (20 m) della regione, o dell'orizzonte.
    pub fn quota_larga(&self, x: f64, z: f64) -> f32 {
        self.larga().quota(x, z)
    }
}

/// Terreno a maglia larga: quello delle regioni caricate (20 m), altrimenti l'orizzonte del cantone (63 m).
pub struct Larga {
    vive: Arc<Vec<Arc<RegioneViva>>>,
    orizzonte: Option<Arc<Orizzonte>>,
}

impl Larga {
    /// La regione caricata che copre il punto con la sua maglia. Dove due si sovrappongono i dati sono gli stessi.
    pub fn regione(&self, x: f64, z: f64) -> Option<&Arc<RegioneViva>> {
        self.vive.iter().find(|r| dentro(&r.regione.area, x, z))
    }
    pub fn maglia(&self, x: f64, z: f64) -> Option<&Orizzonte> {
        self.regione(x, z)
            .map(|r| &r.regione.lontano)
            .or(self.orizzonte.as_deref())
    }
    pub fn quota(&self, x: f64, z: f64) -> f32 {
        self.maglia(x, z).map_or(0.0, |o| su_maglia(o, x, z))
    }
}

/// Distanza (massimo tra le due direzioni, come negli shader) dal punto al tassello.
pub fn distanza(id: IdTassello, x: f64, z: f64) -> f64 {
    let (a, b) = id.angolo();
    let d = |v: f64, m: f64| (m - v).max(v - m - LATO_TASSELLO).max(0.0);
    d(x, a).max(d(z, b))
}

/// Quota bilineare su un [`Orizzonte`]; 0 dove non ci sono dati.
pub fn su_maglia(o: &Orizzonte, x: f64, z: f64) -> f32 {
    let (c, r) = (o.colonne as usize, o.righe as usize);
    if c < 2 || r < 2 {
        return 0.0;
    }
    let u = ((x - o.x0) / o.passo as f64).clamp(0.0, (c - 1) as f64 - 1e-6);
    let v = ((z - o.z0) / o.passo as f64).clamp(0.0, (r - 1) as f64 - 1e-6);
    let (i, j) = (u as usize, v as usize);
    let (fx, fz) = ((u - i as f64) as f32, (v - j as f64) as f32);
    let q = |i: usize, j: usize| {
        let n = o.quote[j * c + i];
        if n == 0 {
            f32::NAN
        } else {
            o.base + n as f32 * o.scala
        }
    };
    let (a, b, d, e) = (q(i, j), q(i + 1, j), q(i, j + 1), q(i + 1, j + 1));
    let s = a * (1.0 - fx) * (1.0 - fz) + b * fx * (1.0 - fz) + d * (1.0 - fx) * fz + e * fx * fz;
    if s.is_finite() { s } else { 0.0 }
}

/// Tasselli caricati attorno a uno, per leggere quote ed edifici anche oltre il bordo.
pub struct Vicinato {
    pub id: IdTassello,
    t: Vec<Option<Arc<TasselloVivo>>>,
}

impl Vicinato {
    pub fn centro(&self) -> Option<&Arc<TasselloVivo>> {
        self.t[4].as_ref()
    }
    pub fn tasselli(&self) -> impl Iterator<Item = &Arc<TasselloVivo>> {
        self.t.iter().flatten()
    }
    fn che_contiene(&self, x: f64, z: f64) -> Option<(&TasselloVivo, f64, f64)> {
        let q = IdTassello::che_contiene(x, z);
        let (dx, dz) = (q.ix - self.id.ix, q.iz - self.id.iz);
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dz) {
            return None;
        }
        let t = self.t[((dz + 1) * 3 + dx + 1) as usize].as_ref()?;
        let (a, b) = q.angolo();
        Some((t, x - a, z - b))
    }
    /// Quota del terreno (sui due triangoli della cella da 4 m, gli stessi che si disegnano).
    pub fn quota(&self, x: f64, z: f64) -> f64 {
        match self.che_contiene(x, z) {
            Some((t, dx, dz)) => t.dati.quote.altezza(dx, dz),
            // fuori dai dati: il bordo del tassello di mezzo
            None => self.t[4].as_ref().map_or(0.0, |t| {
                let (a, b) = self.id.angolo();
                t.dati
                    .quote
                    .altezza((x - a).clamp(-4.0, 504.0), (z - b).clamp(-4.0, 504.0))
            }),
        }
    }
    pub fn dentro_edificio(&self, x: f64, z: f64, y: f64) -> bool {
        self.t.iter().flatten().any(|t| {
            let (a, b) = t.id.angolo();
            let p = Vec2::new((x - a) as f32, (z - b) as f32);
            t.piante.iter().any(|e| {
                p.x >= e.min.x
                    && p.x <= e.max.x
                    && p.y >= e.min.y
                    && p.y <= e.max.y
                    && y < e.cima as f64
                    && y > e.base as f64 - 2.0
                    && sg_forme::forma::dentro(&e.contorno, p)
            })
        })
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_dati::pacchetto::scrivi;
    use std::path::PathBuf;

    /// Due regioni finte da 2 x 2 km affiancate, con 1 km di margine: A a ovest, B a est.
    fn cartella(nome: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("sg_magazzino_{nome}_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        for (n, x) in [("a", 0), ("b", 4)] {
            let tasselli: Vec<_> = (0..8 * 8)
                .map(|k| {
                    let (dx, dz) = (k % 8 - 2, k / 8 - 2);
                    let cuore = (0..4).contains(&dx) && (0..4).contains(&dz);
                    (IdTassello::new(x + dx, dz), cuore, Tassello::default())
                })
                .collect();
            let r = Regione {
                id: n.into(),
                ..Default::default()
            };
            scrivi(&c.join(format!("{n}.sgr")), &r, &tasselli).unwrap();
        }
        c
    }

    #[test]
    fn ogni_tassello_ha_un_padrone_solo() {
        let c = cartella("padroni");
        let (m, errori) = Magazzino::apri(&c);
        // manca solo l'orizzonte
        assert_eq!((m.scaffali().len(), errori.len()), (2, 1));
        assert!(
            m.regioni().is_empty(),
            "all'apertura si leggono solo gli indici"
        );
        assert_eq!(m.scaffali()[1].cuore, [2000.0, 4000.0, 0.0, 2000.0]);
        assert_eq!(m.scaffali()[1].area, [1000.0, 5000.0, -1000.0, 3000.0]);
        // il cuore di B è di B anche dove A ha il margine, e viceversa
        assert_eq!(m.padrone(IdTassello::new(3, 1)), Some(0));
        assert_eq!(m.padrone(IdTassello::new(4, 1)), Some(1));
        assert_eq!(m.padrone(IdTassello::new(-2, 1)), Some(0));
        assert_eq!(m.padrone(IdTassello::new(30, 1)), None);
        let area = |v: &[[f64; 4]]| v.iter().map(|r| (r[1] - r[0]) * (r[3] - r[2])).sum::<f64>();
        let (a, b) = (m.proprieta(0), m.proprieta(1));
        // insieme coprono tutto una volta sola: 6 x 4 km
        assert_eq!(area(&a) + area(&b), 24e6);
        for r in &a {
            for q in &b {
                assert!(
                    r[1] <= q[0] || r[0] >= q[1] || r[3] <= q[2] || r[2] >= q[3],
                    "{r:?} {q:?}"
                );
            }
        }
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn le_regioni_vanno_e_vengono() {
        let c = cartella("vita");
        let (m, _) = Magazzino::apri(&c);
        let segui = |x: f64| {
            for l in m.da_fare(x, 1000.0) {
                m.esegui(l);
            }
        };
        // da lontano niente, poi la più vicina per prima, una alla volta
        segui(-20_000.0);
        assert_eq!((m.regioni().len(), m.in_arrivo()), (0, 0));
        assert_eq!(m.da_fare(-8000.0, 1000.0), [Lavoro::Carica(0)]);
        assert_eq!(m.in_arrivo(), 1);
        assert!(
            m.da_fare(-8000.0, 1000.0).is_empty(),
            "una regione in arrivo non si chiede due volte"
        );
        m.esegui(Lavoro::Carica(0));
        segui(-6000.0);
        segui(-6000.0);
        assert_eq!((m.regioni().len(), m.in_arrivo()), (2, 0));
        let prima = m.generazione();
        // tra le due distanze non cambia niente, oltre si libera
        segui(-12_000.0);
        assert_eq!((m.regioni().len(), m.generazione()), (2, prima));
        let tenuta = m.regioni()[1].clone();
        segui(-15_000.0);
        assert_eq!(m.regioni().len(), 1);
        assert_eq!(
            Arc::strong_count(&tenuta),
            2,
            "chi la usa ancora non se la vede togliere"
        );
        assert!(!m.viva(IdTassello::new(5, 1)) && m.esiste(IdTassello::new(5, 1)));
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn un_pacchetto_rovinato_lascia_il_posto_alla_vicina() {
        let c = cartella("guasto");
        let f = c.join("b.sgr");
        let mut byte = std::fs::read(&f).unwrap();
        // il blocco della regione è il primo dopo l'indice
        let indice = u32::from_le_bytes([byte[8], byte[9], byte[10], byte[11]]) as usize;
        byte[44 + indice + 3] ^= 0xff;
        std::fs::write(&f, byte).unwrap();
        let (m, _) = Magazzino::apri(&c);
        assert!(m.carica(1).is_none());
        assert_eq!(m.padrone(IdTassello::new(4, 1)), Some(0));
        assert_eq!(m.padrone(IdTassello::new(8, 1)), None);
        assert!(
            m.da_fare(5000.0, 1000.0)
                .iter()
                .all(|l| *l == Lavoro::Carica(0))
        );
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn una_regione_scaricata_si_aggiunge_a_gioco_aperto() {
        let c = cartella("aggiungi");
        let arrivo = c.join("arrivo");
        std::fs::create_dir_all(&arrivo).unwrap();
        std::fs::rename(c.join("b.sgr"), arrivo.join("b.sgr")).unwrap();
        let (m, _) = Magazzino::apri(&c);
        m.carica_tutte();
        // il margine di A sta sul cuore di B: finché B non c'è è suo
        assert_eq!(m.padrone(IdTassello::new(4, 1)), Some(0));
        assert!(!m.esiste(IdTassello::new(7, 1)));
        let confini = m.confini();
        assert_eq!(m.aggiungi(&arrivo.join("b.sgr")).unwrap(), 1);
        assert_eq!(m.padrone(IdTassello::new(4, 1)), Some(1));
        assert!(m.esiste(IdTassello::new(7, 1)) && m.confini() > confini);
        assert_eq!(m.regioni().len(), 1, "si carica quando serve");
        assert_eq!(m.da_fare(3000.0, 1000.0), [Lavoro::Carica(1)]);
        m.esegui(Lavoro::Carica(1));
        // un pacchetto più nuovo della stessa regione prende il posto di quello caricato
        assert_eq!(m.aggiungi(&arrivo.join("b.sgr")).unwrap(), 2);
        let vive: Vec<usize> = m.regioni().iter().map(|r| r.numero).collect();
        assert_eq!(vive, [0, 2]);
        assert_eq!(m.padrone(IdTassello::new(7, 1)), Some(2));
        assert!(m.da_fare(3000.0, 1000.0).is_empty());
        // un file che non va non cambia niente
        std::fs::write(c.join("rotto.sgr"), b"SGR1 a meta").unwrap();
        assert!(m.aggiungi(&c.join("rotto.sgr")).is_err());
        assert_eq!(m.scaffali().len(), 3);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn la_regione_scaricata_vince_se_e_buona() {
        let c = cartella("due");
        let (qui, su) = (c.join("installata"), c.join("scaricate"));
        std::fs::create_dir_all(&qui).unwrap();
        std::fs::create_dir_all(&su).unwrap();
        for f in ["a.sgr", "b.sgr"] {
            std::fs::rename(c.join(f), qui.join(f)).unwrap();
        }
        let buono = std::fs::read(qui.join("b.sgr")).unwrap();
        let f = su.join("b.sgr");
        let apri = || Magazzino::apri_da(&[&qui, &su]).0;
        let id = IdTassello::new(5, 1);
        // integra: vale quella scaricata (la terza), senza doppioni
        std::fs::write(&f, &buono).unwrap();
        let m = apri();
        assert_eq!(m.padrone(id), Some(2));
        m.carica_tutte();
        assert_eq!(
            m.regioni().iter().map(|r| r.numero).collect::<Vec<_>>(),
            [0, 2]
        );
        // a metà, o di un'altra versione: si scopre subito e vale quella installata
        std::fs::write(&f, &buono[..buono.len() / 2]).unwrap();
        assert_eq!(apri().padrone(id), Some(1));
        let mut futura = buono.clone();
        futura[4] = futura[4].wrapping_add(1);
        std::fs::write(&f, &futura).unwrap();
        let (m, errori) = Magazzino::apri_da(&[&qui, &su]);
        // un errore è l'orizzonte, che qui manca
        assert_eq!((m.padrone(id), errori.len()), (Some(1), 2));
        // rovinata dentro: si scopre caricandola, e torna quella installata
        let mut storta = buono.clone();
        let indice = u32::from_le_bytes([buono[8], buono[9], buono[10], buono[11]]) as usize;
        storta[44 + indice + 3] ^= 0xff;
        std::fs::write(&f, &storta).unwrap();
        let m = apri();
        assert!(m.carica(2).is_none());
        assert_eq!(m.padrone(id), Some(1));
        assert!(m.carica(1).is_some() && m.viva(id));
        // un solo tassello rovinato si prende dall'altra
        let mut storta = buono.clone();
        let fine = storta.len() - 3;
        storta[fine] ^= 0xff;
        std::fs::write(&f, &storta).unwrap();
        let m = apri();
        assert_eq!(m.padrone(id), Some(2));
        for v in 2..6 {
            assert!(m.tassello(IdTassello::new(v + 2, 5)).is_some());
        }
        // la cartella delle scaricate può non esserci
        assert!(
            !Magazzino::apri_da(&[qui.clone(), c.join("manca")])
                .0
                .vuoto()
        );
        std::fs::remove_dir_all(&c).unwrap();
    }
}
