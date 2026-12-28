//! I veicoli del traffico che si vedono.

use super::{TrafficoVivo, Vive};
use crate::occhio::Inquadratura;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_forme::arredo::{Modello, Oggetto};
use sg_grafica::arredo::MaterialiArredo;
use sg_grafica::regole::Regole;
use sg_mondo::pezzi::a_mesh;
use sg_mondo::spazio::{Radice, posto};
use sg_vita::mezzi::Mezzo;
use std::collections::HashMap;

/// Fin dove (m) si usa ogni livello.
const VISTA: [f32; 3] = [20.0, 65.0, 520.0];

struct Disegno {
    e: Entity,
    livello: u8,
}

#[derive(Resource, Default)]
struct Disegni {
    forme: HashMap<(Modello, u8), Handle<Mesh>>,
    vivi: HashMap<u32, Disegno>,
}

/// Finché non ci sono i modelli nuovi si usano quelli fermi della stazione.
fn modello(m: Mezzo) -> Modello {
    match m {
        Mezzo::Utilitaria | Mezzo::Scooter => Modello::AutoCompatta,
        Mezzo::Berlina | Mezzo::Familiare | Mezzo::Suv => Modello::AutoFamiliare,
        Mezzo::Furgone | Mezzo::Camion => Modello::AutoFurgone,
        Mezzo::Bus => Modello::BusPosta,
    }
}

fn disegna(
    mut commands: Commands,
    vivo: Res<TrafficoVivo>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    mat: Option<Res<MaterialiArredo>>,
    mut forme: ResMut<Assets<Mesh>>,
    mut d: ResMut<Disegni>,
    mut pose: Query<(&mut Transform, &mut CellCoord)>,
) {
    let Some(mat) = mat else { return };
    let d = &mut *d;
    let Some(t) = &vivo.traffico else {
        for (_, q) in d.vivi.drain() {
            commands.entity(q.e).despawn();
        }
        return;
    };
    let mut visti = Vec::with_capacity(t.veicoli.len());
    for v in &t.veicoli {
        let p = t.posa(v, vivo.tra);
        let p_vera = DVec3::from_array(p.p.to_array());
        let dist = p_vera.distance(inq.occhio) as f32 / regole.case;
        let vecchio = d.vivi.get(&v.id).map(|q| q.livello);
        let l = VISTA
            .iter()
            .enumerate()
            .find(|(l, fine)| dist < **fine * if vecchio.is_some_and(|q| q as usize <= *l) { 1.1 } else { 1.0 })
            .map(|(l, _)| l as u8);
        let Some(l) = l else { continue };
        visti.push(v.id);
        let (cella, scarto) = posto(p_vera);
        let tr = Transform::from_translation(scarto)
            .with_rotation(Quat::from_rotation_y(p.angolo as f32) * Quat::from_rotation_x(p.pende as f32));
        if let Some(q) = d.vivi.get(&v.id)
            && q.livello == l
        {
            if let Ok((mut a, mut c)) = pose.get_mut(q.e) {
                *a = tr;
                c.set_if_neq(cella);
            }
            continue;
        }
        if let Some(q) = d.vivi.remove(&v.id) {
            commands.entity(q.e).despawn();
        }
        let m = modello(v.mezzo);
        let forma = d.forme.entry((m, l)).or_insert_with(|| forme.add(a_mesh(m.costruisci(l).solido))).clone();
        let tag = Oggetto::nuovo(m, p.p, 0.0).tinto(v.colore).tag();
        let mut e = commands.spawn((
            Mesh3d(forma),
            MeshMaterial3d(mat.arredo.clone()),
            tr,
            cella,
            ChildOf(radice.0),
            MeshTag::new(tag),
        ));
        if l == 2 {
            e.insert(NotShadowCaster);
        }
        d.vivi.insert(v.id, Disegno { e: e.id(), livello: l });
    }
    d.vivi.retain(|id, q| {
        let resta = visti.contains(id);
        if !resta {
            commands.entity(q.e).despawn();
        }
        resta
    });
}

pub struct MezziPlugin;

impl Plugin for MezziPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Disegni>().add_systems(Update, disegna.after(Vive).before(sg_mondo::spazio::SeguiOcchio));
    }
}
