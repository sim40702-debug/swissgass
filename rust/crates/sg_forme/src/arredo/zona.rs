//! Un pezzo di regione aperto dal pacchetto, per le prove e gli esempi (nel gioco lo fa il magazzino di `sg_mondo`).

use super::posti::{Luogo, facciate};
use crate::lampioni::Lampione;
use crate::rete::Rete;
use crate::strade::Attorno;
use glam::DVec2;
use sg_dati::coord::IdTassello;
use sg_dati::formato::Tassello;
use sg_dati::pacchetto::Pacchetto;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub struct Zona {
    pub rete: Rete,
    pub tasselli: HashMap<IdTassello, (Tassello, Vec<Vec<DVec2>>)>,
}

fn dentro(c: &[DVec2], q: DVec2) -> bool {
    let mut si = false;
    let mut j = c.len().wrapping_sub(1);
    for i in 0..c.len() {
        if (c[i].y > q.y) != (c[j].y > q.y)
            && q.x < (c[j].x - c[i].x) * (q.y - c[i].y) / (c[j].y - c[i].y) + c[i].x
        {
            si = !si;
        }
        j = i;
    }
    si
}

impl Zona {
    /// I tasselli entro `raggio` metri dal punto. `None` se il pacchetto non c'è o non si legge.
    pub fn apri(file: &Path, x: f64, z: f64, raggio: f64) -> Option<Self> {
        let p = Pacchetto::apri(file).ok()?;
        let rete = Rete::nuova(Arc::new(p.regione().ok()?));
        let mut tasselli = HashMap::new();
        for v in p.voci() {
            let (cx, cz) = v.id.centro();
            if (cx - x).abs() < raggio + 250.0 && (cz - z).abs() < raggio + 250.0 {
                let t = p.tassello(v.id).ok()?;
                let (ax, az) = v.id.angolo();
                let c = t
                    .edifici
                    .iter()
                    .map(|e| {
                        e.contorno
                            .iter()
                            .map(|k| {
                                DVec2::new(
                                    ax + f64::from(k[0]) / 100.0,
                                    az + f64::from(k[1]) / 100.0,
                                )
                            })
                            .collect()
                    })
                    .collect();
                tasselli.insert(v.id, (t, c));
            }
        }
        Some(Self { rete, tasselli })
    }
    pub fn terreno(&self, x: f64, z: f64) -> f64 {
        let id = IdTassello::che_contiene(x, z);
        let (a, b) = id.angolo();
        self.tasselli
            .get(&id)
            .map_or(0.0, |q| q.0.quote.altezza(x - a, z - b))
    }
    pub fn edificio(&self, x: f64, z: f64, y: f64) -> bool {
        let id = IdTassello::che_contiene(x, z);
        (-1..=1).any(|i| {
            (-1..=1).any(|j| {
                self.tasselli
                    .get(&IdTassello::new(id.ix + i, id.iz + j))
                    .is_some_and(|q| {
                        q.0.edifici.iter().zip(&q.1).any(|(e, c)| {
                            y < f64::from(e.cima)
                                && y > f64::from(e.base) - 2.0
                                && dentro(c, DVec2::new(x, z))
                        })
                    })
            })
        })
    }
    pub fn urbano(&self, x: f64, z: f64) -> f32 {
        self.rete.regione.urbano.qui(x, z).0
    }
    /// Chiama `f` con il luogo pronto per il tassello.
    pub fn con<R>(&self, id: IdTassello, f: impl FnOnce(&Luogo) -> R) -> Option<R> {
        let (t, c) = self.tasselli.get(&id)?;
        let (ax, az) = id.angolo();
        let terreno = |x: f64, z: f64| self.terreno(x, z);
        let edificio = |x: f64, z: f64, y: f64| self.edificio(x, z, y);
        let urbano = |x: f64, z: f64| self.urbano(x, z);
        let att = Attorno {
            terreno: &terreno,
            edificio: &edificio,
            urbano: &urbano,
        };
        let alberi: Vec<DVec2> = t
            .alberi
            .iter()
            .map(|k| DVec2::new(ax + f64::from(k.x) / 100.0, az + f64::from(k.z) / 100.0))
            .collect();
        let lampioni: Vec<Lampione> = crate::lampioni::posti(&self.rete, id, &att);
        let lati: Vec<_> = t
            .edifici
            .iter()
            .zip(c)
            .filter(|(e, _)| !e.solo_urti)
            .flat_map(|(_, k)| facciate(k))
            .collect();
        Some(f(&Luogo {
            rete: &self.rete,
            id,
            att: &att,
            alberi: &alberi,
            lampioni: &lampioni,
            facciate: &lati,
        }))
    }
}
