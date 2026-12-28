//! I treni in linea, con le carrozze della stazione (`TiloTesta`, `TiloMezzo`: livrea inventata).

use super::{TrafficoVivo, Vive};
use crate::occhio::Inquadratura;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use big_space::prelude::CellCoord;
use sg_forme::arredo::{Modello, Oggetto};
use sg_grafica::ambiente::Ambiente;
use sg_grafica::arredo::MaterialiArredo;
use sg_grafica::regole::Regole;
use sg_mondo::pezzi::a_mesh;
use sg_mondo::spazio::{Radice, SeguiOcchio, posto};

const VISTA: f32 = 1600.0;

#[derive(Default)]
pub enum FormeTreni {
    #[default]
    Niente,
    Lavora(Task<Vec<Mesh>>),
    /// Testa a tre livelli, poi mezzo a tre livelli.
    Pronte(Vec<Handle<Mesh>>),
}

struct Carrozza {
    e: Entity,
    mesh: usize,
}

fn disegna(
    mut commands: Commands,
    vivo: Res<TrafficoVivo>,
    amb: Res<Ambiente>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    mat: Option<Res<MaterialiArredo>>,
    mut mesh: ResMut<Assets<Mesh>>,
    mut forme: Local<FormeTreni>,
    mut vive: Local<Vec<Option<Carrozza>>>,
    mut pose: Query<(&mut Transform, &mut CellCoord)>,
) {
    let Some(mat) = mat else { return };
    let _conta = super::tempi::conta();
    let vicini = vivo.treni.iter().any(|t| {
        t.distanza_da(glam::DVec3::from_array(inq.occhio.to_array()))
            < f64::from(VISTA * regole.case)
    });
    if !vicini {
        for c in vive.drain(..).flatten() {
            commands.entity(c.e).despawn();
        }
        return;
    }
    let pronte = match &mut *forme {
        FormeTreni::Niente => {
            *forme = FormeTreni::Lavora(AsyncComputeTaskPool::get().spawn(async {
                [Modello::TiloTesta, Modello::TiloMezzo]
                    .iter()
                    .flat_map(|m| (0..3).map(|l| a_mesh(m.costruisci(l).solido)))
                    .collect()
            }));
            return;
        }
        FormeTreni::Lavora(t) => {
            let Some(v) = block_on(poll_once(t)) else {
                return;
            };
            *forme = FormeTreni::Pronte(v.into_iter().map(|m| mesh.add(m)).collect());
            return;
        }
        FormeTreni::Pronte(v) => v,
    };
    let t = f64::from(amb.tempo);
    let vetture: Vec<_> = vivo.treni.iter().flat_map(|q| q.vetture(t)).collect();
    vive.resize_with(vetture.len(), || None);
    for (v, c) in vetture.iter().zip(vive.iter_mut()) {
        let p = DVec3::from_array(v.p.to_array());
        let d = p.distance(inq.occhio) as f32 / regole.case;
        // in galleria c'è il monte sopra: da fuori non si vede
        let livello = if v.galleria && d > 60.0 {
            None
        } else {
            [24.0, 85.0, VISTA].iter().position(|f| d < *f)
        };
        let voluta = livello.map(|l| if v.testa { l } else { 3 + l });
        let (cella, scarto) = posto(p);
        let tr = Transform::from_translation(scarto).with_rotation(
            Quat::from_rotation_y(v.angolo as f32) * Quat::from_rotation_x(v.pende as f32),
        );
        if let Some(q) = c {
            if voluta == Some(q.mesh) {
                if let Ok((mut a, mut b)) = pose.get_mut(q.e) {
                    a.set_if_neq(tr);
                    b.set_if_neq(cella);
                }
                continue;
            }
            commands.entity(q.e).despawn();
            *c = None;
        }
        if let Some(m) = voluta {
            let modello = if v.testa {
                Modello::TiloTesta
            } else {
                Modello::TiloMezzo
            };
            let mut e = commands.spawn((
                Mesh3d(pronte[m].clone()),
                MeshMaterial3d(mat.arredo.clone()),
                MeshTag::new(Oggetto::nuovo(modello, v.p, 0.0).tag()),
                tr,
                cella,
                ChildOf(radice.0),
            ));
            if m % 3 == 2 {
                e.insert(NotShadowCaster);
            }
            *c = Some(Carrozza { e: e.id(), mesh: m });
        }
    }
}

pub struct TreniPlugin;

impl Plugin for TreniPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, disegna.after(Vive).before(SeguiOcchio));
    }
}
