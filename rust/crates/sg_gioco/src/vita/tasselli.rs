//! Ciò che la vita prepara tassello per tassello, in secondo piano: auto ferme, sentieri, posti per i piccioni.

use super::mezzi::{Attrezzi, Copia, FormeMezzi, Mostra};
use super::{Densita, Vive};
use crate::guida::Guida;
use crate::occhio::Inquadratura;
use crate::qualita::Prova;
use bevy::math::DVec3;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use big_space::prelude::CellCoord;
use sg_dati::coord::IdTassello;
use sg_forme::arredo::posti;
use sg_grafica::arredo::MaterialiArredo;
use sg_grafica::regole::Regole;
use sg_grafica::vita::{MaterialiVita, Segno};
use sg_mondo::Magazzino;
use sg_mondo::arredo::con_luogo;
use sg_mondo::magazzino::distanza;
use sg_mondo::spazio::{Radice, SeguiOcchio};
use sg_vita::ferme::{Ferma, della_stazione, ferme};
use sg_vita::passanti::{Sentiero, sentieri};
use std::collections::HashMap;
use std::sync::Arc;

/// Fin dove si preparano i tasselli (m).
const RAGGIO: f64 = 380.0;

#[derive(Default)]
pub struct Tassello {
    pub ferme: Vec<Ferma>,
    pub sentieri: Arc<Vec<Sentiero>>,
    /// Punti in mezzo alle piazze, dove stanno i piccioni.
    pub piazze: Vec<glam::DVec3>,
}

enum Stato {
    Lavora(Task<Tassello>),
    Pronto(Tassello),
}

#[derive(Resource, Default)]
pub struct TasselliVivi {
    tutti: HashMap<IdTassello, Stato>,
    /// Cresce quando ne arriva o se ne va uno.
    pub versione: u32,
    pub tolti: Vec<IdTassello>,
    /// Per le fotografie: non manca niente.
    pub completi: bool,
}

impl TasselliVivi {
    pub fn pronti(&self) -> impl Iterator<Item = (IdTassello, &Tassello)> {
        self.tutti.iter().filter_map(|(id, s)| match s {
            Stato::Pronto(t) => Some((*id, t)),
            Stato::Lavora(_) => None,
        })
    }
}

fn prepara(mag: &Magazzino, id: IdTassello) -> Tassello {
    con_luogo(mag, id, |l| {
        let ingombri: Vec<_> = posti::oggetti(l)
            .iter()
            .map(|o| (glam::DVec2::new(o.p.x, o.p.z), o.modello.ingombro()))
            .collect();
        let sentieri = sentieri(l, &ingombri);
        // i sentieri che attraversano una piazza sono i più frequentati: a metà c'è posto
        let piazze = sentieri
            .iter()
            .filter(|s| s.attrae > 2.0)
            .map(|s| s.linea.punto(s.linea.lunga() * 0.5))
            .filter(|p| l.rete.in_piazza(p.x, p.z))
            .collect();
        Tassello {
            ferme: ferme(l, &ingombri),
            sentieri: Arc::new(sentieri),
            piazze,
        }
    })
    .unwrap_or_default()
}

fn aggiorna(
    d: Res<Densita>,
    mag: Option<Res<Magazzino>>,
    guida: Res<Guida>,
    inq: Res<Inquadratura>,
    prova: Res<Prova>,
    mut t: ResMut<TasselliVivi>,
) {
    let Some(mag) = mag else { return };
    if d.0 <= 0.0 {
        if !t.tutti.is_empty() {
            *t = TasselliVivi {
                versione: t.versione + 1,
                ..default()
            };
        }
        t.completi = true;
        return;
    }
    let t = &mut *t;
    let o = if prova.0 {
        inq.occhio
    } else {
        guida.posizione()
    };
    let (mut in_corso, mut cambiato) = (0, false);
    for s in t.tutti.values_mut() {
        if let Stato::Lavora(l) = s {
            match block_on(poll_once(l)) {
                Some(f) => {
                    *s = Stato::Pronto(f);
                    cambiato = true;
                }
                None => in_corso += 1,
            }
        }
    }
    let c = IdTassello::che_contiene(o.x, o.z);
    let mut voglie: Vec<(f64, IdTassello)> = (-1..=1)
        .flat_map(|a| (-1..=1).map(move |b| IdTassello::new(c.ix + a, c.iz + b)))
        .map(|id| (distanza(id, o.x, o.z), id))
        .filter(|(d, id)| *d < RAGGIO && mag.esiste(*id) && !t.tutti.contains_key(id))
        .collect();
    voglie.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mancano = voglie.len();
    // uno alla volta: il mondo che si vede ha la precedenza
    let posti = if prova.0 { 9 } else { 1usize };
    for (_, id) in voglie.into_iter().take(posti.saturating_sub(in_corso)) {
        let m = mag.clone();
        t.tutti.insert(
            id,
            Stato::Lavora(AsyncComputeTaskPool::get().spawn(async move { prepara(&m, id) })),
        );
    }
    t.tolti.clear();
    let tolti = &mut t.tolti;
    t.tutti.retain(|id, _| {
        let resta = distanza(*id, o.x, o.z) < RAGGIO + 160.0;
        if !resta {
            tolti.push(*id);
        }
        resta
    });
    if cambiato || !t.tolti.is_empty() {
        t.versione += 1;
    }
    t.completi = mancano == 0 && in_corso == 0;
}

/// Quante auto ferme si mostrano: seguono la densità del traffico, sempre le stesse a parità di scelta.
fn mostrata(f: &Ferma, densita: f32) -> bool {
    f32::from(f.caso) / 16.0 < 0.35 + densita
}

fn disegna(
    mut commands: Commands,
    d: Res<Densita>,
    t: Res<TasselliVivi>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    (vetro, vita, forme): (
        Option<Res<MaterialiArredo>>,
        Option<Res<MaterialiVita>>,
        Option<Res<FormeMezzi>>,
    ),
    mut mostra: Local<Mostra>,
    mut fatto: Local<Option<(u32, DVec3)>>,
    mut pose: Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
) {
    let (Some(vetro), Some(vita), Some(forme)) = (vetro, vita, forme) else {
        return;
    };
    // stanno ferme: si riguardano solo quando ci si sposta
    if fatto.is_some_and(|(v, p)| v == t.versione && p.distance(inq.occhio) < 1.5) {
        return;
    }
    let _conta = super::tempi::conta();
    *fatto = Some((t.versione, inq.occhio));
    let a = Attrezzi {
        forme: &forme,
        vita: &vita,
        vetro: &vetro,
        radice: radice.0,
        occhio: inq.occhio,
        k: regole.case * 0.75,
    };
    let copie = t.pronti().flat_map(|(id, t)| {
        let base = 1u64 << 63 | u64::from(id.ix as u16) << 40 | u64::from(id.iz as u16) << 24;
        t.ferme
            .iter()
            .enumerate()
            .filter(|(_, f)| mostrata(f, d.0))
            .map(move |(i, f)| Copia {
                id: base | i as u64,
                mezzo: f.mezzo,
                posa: f.posa,
                segno: Segno::mezzo(
                    f.colore,
                    f.caso,
                    false,
                    false,
                    0,
                    f.posa.fatti,
                    0.3,
                    f.posa.sterzo,
                ),
            })
    });
    mostra.disegna(&mut commands, &a, copie, &mut pose);
}

/// Le sagome delle auto ferme vicine a un punto.
pub fn sagome(
    t: &TasselliVivi,
    d: &Densita,
    p: glam::DVec3,
    raggio: f64,
) -> Vec<sg_vita::traffico::Sagoma> {
    t.pronti()
        .filter(|(id, _)| distanza(*id, p.x, p.z) < raggio)
        .flat_map(|(_, t)| &t.ferme)
        .filter(|f| f.posa.p.distance(p) < raggio && mostrata(f, d.0))
        .map(Ferma::sagoma)
        .collect()
}

/// Le auto della stazione: ferme, sempre al loro posto, anche con la vita spenta.
fn stazione(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    (vetro, vita, forme): (
        Option<Res<MaterialiArredo>>,
        Option<Res<MaterialiVita>>,
        Option<Res<FormeMezzi>>,
    ),
    mut mostra: Local<Mostra>,
    mut auto: Local<(Option<u32>, Vec<Ferma>)>,
    mut fatto: Local<Option<DVec3>>,
    mut pose: Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
) {
    let (Some(mag), Some(vetro), Some(vita), Some(forme)) = (mag, vetro, vita, forme) else {
        return;
    };
    // le regioni arrivano e se ne vanno mentre si guida
    let nuove = auto.0 != Some(mag.generazione());
    if !nuove && fatto.is_some_and(|p| p.distance(inq.occhio) < 1.5) {
        return;
    }
    *fatto = Some(inq.occhio);
    if nuove {
        let g = mag.generazione();
        *auto = (
            Some(g),
            mag.regioni()
                .iter()
                .flat_map(|r| della_stazione(&r.rete))
                .collect(),
        );
    }
    let a = Attrezzi {
        forme: &forme,
        vita: &vita,
        vetro: &vetro,
        radice: radice.0,
        occhio: inq.occhio,
        k: regole.case * 0.75,
    };
    let copie = auto.1.iter().enumerate().map(|(i, f)| Copia {
        id: i as u64,
        mezzo: f.mezzo,
        posa: f.posa,
        // i bus aspettano con le luci accese
        segno: Segno::mezzo(f.colore, f.caso, f.mezzo.pesante(), false, 0, 0.0, 0.3, 0.0),
    });
    mostra.disegna(&mut commands, &a, copie, &mut pose);
}

pub struct TasselliPlugin;

impl Plugin for TasselliPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TasselliVivi>().add_systems(
            Update,
            (aggiorna.before(Vive), disegna.after(Vive), stazione).before(SeguiOcchio),
        );
    }
}
