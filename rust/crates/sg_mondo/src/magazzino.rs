//! Magazzino dei tasselli: li legge dal disco quando servono e li tiene in memoria finché sono vicini.
//! Si usa da più thread: chi costruisce una geometria chiede i tasselli e, se mancano, li legge lui.

use bevy::prelude::Resource;
use glam::Vec2;
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{Orizzonte, Regione, Tassello};
use sg_dati::pacchetto::{Errore, Pacchetto, leggi_valore};
use sg_forme::rete::Rete;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct RegioneViva {
    pub regione: Arc<Regione>,
    pub rete: Rete,
    pacchetto: Pacchetto,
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
    /// Regione da cui viene (indice nel magazzino).
    pub regione: usize,
}

impl TasselloVivo {
    fn nuovo(id: IdTassello, mut dati: Tassello, regione: usize) -> Self {
        // da qui passano disegno, ombre e fisica: ciò che si aggiunge vale per tutti
        dati.edifici.extend(sg_forme::edifici::monumenti::aggiunti(id));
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
        Self {
            id,
            dati,
            piante,
            regione,
        }
    }
}

#[derive(Resource, Clone)]
pub struct Magazzino(Arc<Dentro>);

struct Dentro {
    regioni: Vec<Arc<RegioneViva>>,
    /// Quale regione possiede un tassello: prima il cuore, poi il margine.
    padrone: HashMap<IdTassello, usize>,
    tasselli: Mutex<HashMap<IdTassello, Option<Arc<TasselloVivo>>>>,
    pub orizzonte: Option<Arc<Orizzonte>>,
}

fn chiave<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Magazzino {
    /// Apre tutti i pacchetti `.sgr` di una cartella e l'orizzonte del cantone.
    /// I pacchetti rovinati si saltano: si ritornano gli errori da mostrare.
    pub fn apri(cartella: &Path) -> (Self, Vec<Errore>) {
        let mut errori = Vec::new();
        let mut file: Vec<_> = std::fs::read_dir(cartella)
            .map(|d| {
                d.flatten()
                    .map(|f| f.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "sgr"))
                    .collect()
            })
            .unwrap_or_default();
        file.sort();
        let mut regioni = Vec::new();
        let mut padrone: HashMap<IdTassello, usize> = HashMap::new();
        let mut nel_cuore: HashMap<IdTassello, bool> = HashMap::new();
        for f in file {
            let aperto = Pacchetto::apri(&f).and_then(|p| p.regione().map(|r| (p, r)));
            match aperto {
                Ok((pacchetto, r)) => {
                    let i = regioni.len();
                    for v in pacchetto.voci() {
                        let gia = nel_cuore.get(&v.id).copied();
                        if gia.is_none() || (v.cuore && gia == Some(false)) {
                            nel_cuore.insert(v.id, v.cuore);
                            padrone.insert(v.id, i);
                        }
                    }
                    let regione = Arc::new(r);
                    regioni.push(Arc::new(RegioneViva {
                        rete: Rete::nuova(regione.clone()),
                        regione,
                        pacchetto,
                    }));
                }
                Err(e) => errori.push(e),
            }
        }
        let orizzonte = match leggi_valore::<Orizzonte>(&cartella.join("orizzonte.sgo")) {
            Ok(o) => Some(Arc::new(o)),
            Err(e) => {
                errori.push(e);
                None
            }
        };
        (
            Self(Arc::new(Dentro {
                regioni,
                padrone,
                tasselli: Mutex::new(HashMap::new()),
                orizzonte,
            })),
            errori,
        )
    }

    pub fn regioni(&self) -> &[Arc<RegioneViva>] {
        &self.0.regioni
    }

    pub fn orizzonte(&self) -> Option<Arc<Orizzonte>> {
        self.0.orizzonte.clone()
    }

    pub fn esiste(&self, id: IdTassello) -> bool {
        self.0.padrone.contains_key(&id)
    }

    pub fn regione_di(&self, id: IdTassello) -> Option<Arc<RegioneViva>> {
        self.0.padrone.get(&id).map(|i| self.0.regioni[*i].clone())
    }

    /// Regione che contiene il punto (nel cuore, se possibile).
    pub fn regione_qui(&self, x: f64, z: f64) -> Option<Arc<RegioneViva>> {
        self.regione_di(IdTassello::che_contiene(x, z))
    }

    /// Il tassello, letto dal disco se serve. Da chiamare fuori dal thread principale.
    pub fn tassello(&self, id: IdTassello) -> Option<Arc<TasselloVivo>> {
        if let Some(t) = chiave(&self.0.tasselli).get(&id) {
            return t.clone();
        }
        let i = *self.0.padrone.get(&id)?;
        let letto = match self.0.regioni[i].pacchetto.tassello(id) {
            Ok(t) => Some(Arc::new(TasselloVivo::nuovo(id, t, i))),
            Err(e) => {
                bevy::log::error!("tassello {id:?}: {e}");
                None
            }
        };
        chiave(&self.0.tasselli).entry(id).or_insert(letto).clone()
    }

    /// Il tassello senza tenerlo in memoria: per le mappe, che ne guardano molti e lontani una volta sola.
    pub fn tassello_di_passaggio(&self, id: IdTassello) -> Option<Arc<TasselloVivo>> {
        if let Some(t) = self.in_memoria(id) {
            return Some(t);
        }
        let i = *self.0.padrone.get(&id)?;
        let t = self.0.regioni[i].pacchetto.tassello(id).ok()?;
        Some(Arc::new(TasselloVivo::nuovo(id, t, i)))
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

    /// Quota del terreno a maglia larga (20 m) della regione, o dell'orizzonte.
    pub fn quota_larga(&self, x: f64, z: f64) -> f32 {
        if let Some(r) = self.regione_qui(x, z) {
            return su_maglia(&r.regione.lontano, x, z);
        }
        self.0.orizzonte.as_ref().map_or(0.0, |o| su_maglia(o, x, z))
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
        if n == 0 { f32::NAN } else { o.base + n as f32 * o.scala }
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
