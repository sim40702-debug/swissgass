//! Laghi, stagni e fiumi delle regioni caricate. Lo stesso lago sta in più regioni: ognuna ne disegna solo la parte che è sua.

use crate::magazzino::{Magazzino, RegioneViva};
use crate::spazio::{PosizioneOcchio, Radice, posto};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use glam::DVec2;
use sg_forme::acque::{Acqua, RUSCELLO, fiume, specchio};
use sg_grafica::materiali::{CORRENTE, Materiali};
use std::collections::HashMap;

/// Lato dei gruppi di fiumi (m): ogni gruppo è una geometria sola.
const GRUPPO: f64 = 2000.0;

struct Pronta {
    origine: DVec2,
    acqua: Acqua,
    lago: bool,
}

/// L'acqua di una regione.
#[derive(Default)]
struct Bacino {
    /// [`Magazzino::confini`] con cui si è tagliata.
    confini: u32,
    lavoro: Option<Task<Vec<Pronta>>>,
    entita: Vec<Entity>,
    /// Fiumi: visibili solo entro qualche chilometro.
    fiumi: Vec<(Entity, DVec2)>,
    /// Pezzi pronti da mettere nel mondo, pochi per fotogramma.
    resto: Vec<Pronta>,
}

#[derive(Resource, Default)]
pub struct Acque {
    regioni: HashMap<usize, Bacino>,
    avviate: bool,
}

/// Pezzi d'acqua messi nel mondo a ogni fotogramma.
const PER_FOTOGRAMMA: usize = 12;

impl Acque {
    pub fn pronte(&self) -> bool {
        self.avviate
            && self
                .regioni
                .values()
                .all(|b| b.lavoro.is_none() && b.resto.is_empty())
    }
}

/// Quanto dura preparare l'acqua di una regione, e quanti triangoli sono (per le prove).
pub fn misura(mag: &Magazzino, r: &RegioneViva) -> (f32, usize) {
    let t = std::time::Instant::now();
    let v = prepara(mag, r);
    (
        t.elapsed().as_secs_f32(),
        v.iter().map(|p| p.acqua.indici.len() / 3).sum(),
    )
}

fn prepara(mag: &Magazzino, r: &RegioneViva) -> Vec<Pronta> {
    let reg = &r.regione;
    let larga = mag.larga();
    let quota = |x: f64, z: f64| larga.quota(x, z) as f64;
    let mie = mag.proprieta(r.numero);
    let mio = |a: Acqua, o: DVec2| {
        let q: Vec<[f32; 4]> = mie
            .iter()
            .map(|m| {
                [
                    (m[0] - o.x) as f32,
                    (m[1] - o.x) as f32,
                    (m[2] - o.y) as f32,
                    (m[3] - o.y) as f32,
                ]
            })
            .collect();
        a.ritaglia(&q)
    };
    let tocca = |p: &[[f64; 2]]| {
        let m = p
            .iter()
            .fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |r, q| {
                [
                    r[0].min(q[0]),
                    r[1].max(q[0]),
                    r[2].min(q[1]),
                    r[3].max(q[1]),
                ]
            });
        // un fiume è largo: qualche metro in più
        mie.iter().any(|r| {
            m[0] < r[1] + 20.0 && m[1] > r[0] - 20.0 && m[2] < r[3] + 20.0 && m[3] > r[2] - 20.0
        })
    };
    let mut v = Vec::new();
    for s in reg.specchi.iter().filter(|s| tocca(&s.contorno)) {
        let Some(c) = s.contorno.first() else {
            continue;
        };
        let o = DVec2::from(*c);
        let a = mio(specchio(s, o, &quota), o);
        if !a.indici.is_empty() {
            v.push(Pronta {
                origine: o,
                acqua: a,
                lago: true,
            });
        }
    }
    let mut gruppi: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, f) in reg
        .fiumi
        .iter()
        .enumerate()
        .filter(|(_, f)| f.larghezza >= RUSCELLO && tocca(&f.punti))
    {
        if let Some(p) = f.punti.get(f.punti.len() / 2) {
            gruppi
                .entry((
                    (p[0] / GRUPPO).floor() as i64,
                    (p[1] / GRUPPO).floor() as i64,
                ))
                .or_default()
                .push(i);
        }
    }
    let mut chiavi: Vec<_> = gruppi.keys().copied().collect();
    chiavi.sort_unstable();
    for k in chiavi {
        let o = DVec2::new(k.0 as f64 * GRUPPO, k.1 as f64 * GRUPPO);
        // i letti sono stretti: servono le quote fini. Si leggono di passaggio, un gruppo alla volta
        let letti = std::cell::RefCell::new(HashMap::new());
        let fine = |x: f64, z: f64| {
            let id = sg_dati::coord::IdTassello::che_contiene(x, z);
            letti
                .borrow_mut()
                .entry(id)
                .or_insert_with(|| mag.tassello_di_passaggio(id))
                .as_ref()
                .map_or_else(
                    || quota(x, z),
                    |t| {
                        let (a, b) = id.angolo();
                        t.dati.quote.altezza(x - a, z - b)
                    },
                )
        };
        let mut a = Acqua::default();
        for i in &gruppi[&k] {
            a.unisci(fiume(&reg.fiumi[*i], o, &fine, &|x, z, y| {
                r.rete.sotto_strada(x, z, y)
            }));
        }
        let a = mio(a, o);
        if !a.indici.is_empty() {
            v.push(Pronta {
                origine: o,
                acqua: a,
                lago: false,
            });
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn aggiorna(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    mat: Option<Res<Materiali>>,
    radice: Res<Radice>,
    occhio: Res<PosizioneOcchio>,
    raggi: Res<crate::pezzi::Raggi>,
    mut acque: ResMut<Acque>,
    mut forme: ResMut<Assets<Mesh>>,
    mut visibili: Query<&mut Visibility>,
) {
    let _orologio = crate::Orologio::di("acque");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let acque = &mut *acque;
    let vive = mag.regioni();
    // finché le regioni di qui non ci sono non si può dire che l'acqua è pronta
    acque.avviate = mag.vuoto() || !vive.is_empty();
    acque.regioni.retain(|n, b| {
        let resta = vive.iter().any(|r| r.numero == *n);
        if !resta {
            for e in b.entita.drain(..) {
                commands.entity(e).despawn();
            }
        }
        resta
    });
    let confini = mag.confini();
    for r in vive.iter() {
        let b = acque.regioni.entry(r.numero).or_insert_with(|| Bacino {
            confini: confini.wrapping_sub(1),
            ..default()
        });
        // regione nuova, o una vicina appena aggiunta si prende una parte: l'acqua di prima resta finché non c'è l'altra
        if b.confini != confini && b.lavoro.is_none() && b.resto.is_empty() {
            b.confini = confini;
            let (m, r) = (mag.clone(), r.clone());
            b.lavoro = Some(AsyncComputeTaskPool::get().spawn(async move { prepara(&m, &r) }));
        }
    }
    // al caricamento iniziale e nelle fotografie se ne possono mettere di più
    let mut posti = PER_FOTOGRAMMA.max(raggi.per_fotogramma);
    for b in acque.regioni.values_mut() {
        if let Some(t) = &mut b.lavoro
            && let Some(v) = block_on(poll_once(t))
        {
            b.resto = v;
            b.lavoro = None;
            if !b.entita.is_empty() {
                // si scambia tutta insieme: metà vecchia e metà nuova si vedrebbero una sull'altra
                b.fiumi.clear();
                for e in b.entita.drain(..) {
                    commands.entity(e).despawn();
                }
                posti = usize::MAX;
            }
        }
        let quanti = posti.min(b.resto.len());
        posti -= quanti;
        for p in b.resto.split_off(b.resto.len() - quanti) {
            let m = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.acqua.posizioni)
            .with_inserted_attribute(CORRENTE, p.acqua.corrente)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, p.acqua.uv)
            .with_inserted_indices(Indices::U32(p.acqua.indici));
            let (cella, scarto) = posto(DVec3::new(p.origine.x, 0.0, p.origine.y));
            let e = commands
                .spawn((
                    Mesh3d(forme.add(m)),
                    MeshMaterial3d(mat.acqua.clone()),
                    Transform::from_translation(scarto),
                    cella,
                    ChildOf(radice.0),
                    NotShadowCaster,
                    Visibility::default(),
                ))
                .id();
            b.entita.push(e);
            if !p.lago {
                b.fiumi.push((e, p.origine));
            }
        }
        for (e, o) in &b.fiumi {
            let c = DVec2::new(occhio.0.x, occhio.0.z) - (*o + DVec2::splat(GRUPPO / 2.0));
            let vicino = c.abs().max_element() < 4500.0;
            if let Ok(mut v) = visibili.get_mut(*e) {
                v.set_if_neq(if vicino {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

pub struct AcquePlugin;

impl Plugin for AcquePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Acque>().add_systems(Update, aggiorna);
    }
}
