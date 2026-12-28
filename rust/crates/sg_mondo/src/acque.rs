//! Laghi, stagni e fiumi delle regioni aperte.

use crate::magazzino::Magazzino;
use crate::spazio::{PosizioneOcchio, Radice, posto};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use glam::DVec2;
use sg_forme::acque::{Acqua, fiume, specchio};
use sg_grafica::materiali::{CORRENTE, Materiali};
use std::collections::HashMap;

/// Lato dei gruppi di fiumi (m): ogni gruppo è una geometria sola.
const GRUPPO: f64 = 2000.0;

struct Pronta {
    origine: DVec2,
    acqua: Acqua,
    lago: bool,
}

#[derive(Resource, Default)]
pub struct Acque {
    lavori: Vec<Task<Vec<Pronta>>>,
    avviate: bool,
    /// Fiumi: visibili solo entro qualche chilometro.
    fiumi: Vec<(Entity, DVec2)>,
}

impl Acque {
    pub fn pronte(&self) -> bool {
        self.avviate && self.lavori.is_empty()
    }
}

fn prepara(mag: &Magazzino, r: usize) -> Vec<Pronta> {
    let reg = &mag.regioni()[r].regione;
    let quota = |x: f64, z: f64| mag.quota_larga(x, z) as f64;
    let mut v = Vec::new();
    for s in &reg.specchi {
        let Some(c) = s.contorno.first() else { continue };
        let o = DVec2::from(*c);
        let a = specchio(s, o, &quota);
        if !a.indici.is_empty() {
            v.push(Pronta { origine: o, acqua: a, lago: true });
        }
    }
    let mut gruppi: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, f) in reg.fiumi.iter().enumerate() {
        if let Some(p) = f.punti.get(f.punti.len() / 2) {
            gruppi
                .entry(((p[0] / GRUPPO).floor() as i64, (p[1] / GRUPPO).floor() as i64))
                .or_default()
                .push(i);
        }
    }
    let mut chiavi: Vec<_> = gruppi.keys().copied().collect();
    chiavi.sort_unstable();
    for k in chiavi {
        let o = DVec2::new(k.0 as f64 * GRUPPO, k.1 as f64 * GRUPPO);
        // i letti sono stretti: servono le quote fini dove ci sono
        let fine = |x: f64, z: f64| {
            let id = sg_dati::coord::IdTassello::che_contiene(x, z);
            mag.in_memoria(id)
                .map_or_else(|| quota(x, z), |t| {
                    let (a, b) = id.angolo();
                    t.dati.quote.altezza(x - a, z - b)
                })
        };
        let mut a = Acqua::default();
        for i in &gruppi[&k] {
            a.unisci(fiume(&reg.fiumi[*i], o, &fine));
        }
        if !a.indici.is_empty() {
            v.push(Pronta { origine: o, acqua: a, lago: false });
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
    mut acque: ResMut<Acque>,
    mut forme: ResMut<Assets<Mesh>>,
    mut visibili: Query<&mut Visibility>,
) {
    let (Some(mag), Some(mat)) = (mag, mat) else { return };
    let acque = &mut *acque;
    if !acque.avviate {
        acque.avviate = true;
        for r in 0..mag.regioni().len() {
            let m = mag.clone();
            acque
                .lavori
                .push(AsyncComputeTaskPool::get().spawn(async move { prepara(&m, r) }));
        }
    }
    let mut pronte = Vec::new();
    acque.lavori.retain_mut(|t| match block_on(poll_once(t)) {
        Some(v) => {
            pronte.extend(v);
            false
        }
        None => true,
    });
    for p in pronte {
        let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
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
        if !p.lago {
            acque.fiumi.push((e, p.origine));
        }
    }
    for (e, o) in &acque.fiumi {
        let c = DVec2::new(occhio.0.x, occhio.0.z) - (*o + DVec2::splat(GRUPPO / 2.0));
        let vicino = c.abs().max_element() < 4500.0;
        if let Ok(mut v) = visibili.get_mut(*e) {
            v.set_if_neq(if vicino { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

pub struct AcquePlugin;

impl Plugin for AcquePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Acque>().add_systems(Update, aggiorna);
    }
}
