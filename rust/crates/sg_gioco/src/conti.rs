//! Con la variabile `SG_CONTI`: quanti oggetti e triangoli vanno alla scheda video, per materiale e per passata.
//! È il conto che spiega i tempi su una grafica integrata. Il verde non c'è: lo conta `sg_grafica::verde`.

use bevy::pbr::{Material, RenderMaterialInstances, RenderMeshInstances};
use bevy::prelude::*;
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::RenderAssets;
use bevy::render::view::{
    ExtractedView, RenderExtractedShadowMapVisibleEntities, RenderShadowMapVisibleEntities,
    RenderVisibleEntities,
};
use bevy::render::{Render, RenderApp, RenderSystems};
use std::any::TypeId;
use std::collections::BTreeMap;

/// Nome, e se ha la passata di profondità.
#[derive(Resource)]
struct Nomi(Vec<(TypeId, &'static str)>);

fn nome<M: Material>(n: &'static str) -> (TypeId, &'static str) {
    (TypeId::of::<M>(), n)
}

fn conta(
    nomi: Res<Nomi>,
    camere: Query<(&ExtractedView, &RenderVisibleEntities), With<Camera3d>>,
    ombre: Query<&RenderShadowMapVisibleEntities>,
    grezze: Query<&RenderExtractedShadowMapVisibleEntities>,
    (di_chi, maglie): (Res<RenderMaterialInstances>, Res<RenderMeshInstances>),
    forme: Res<RenderAssets<RenderMesh>>,
    mut n: Local<u32>,
) {
    *n += 1;
    if !n.is_multiple_of(9) {
        return;
    }
    let somma = |v: &RenderVisibleEntities| {
        // oggetti, triangoli, vertici
        let mut m: BTreeMap<&str, (u32, u64, u64)> = BTreeMap::new();
        for c in v.classes.values() {
            for (_, e) in &c.entities_cpu_culling {
                let Some(r) = maglie.mesh_asset_id(*e).and_then(|i| forme.get(i)) else {
                    continue;
                };
                let t = match &r.buffer_info {
                    RenderMeshBufferInfo::Indexed { count, .. } => *count,
                    RenderMeshBufferInfo::NonIndexed => r.vertex_count,
                };
                let che = di_chi
                    .instances
                    .get(e)
                    .and_then(|i| {
                        let t = i.asset_id.type_id();
                        nomi.0.iter().find(|n| n.0 == t)
                    })
                    .map_or("altro", |n| n.1);
                let q = m.entry(che).or_default();
                q.0 += 1;
                q.1 += u64::from(t) / 3;
                q.2 += u64::from(r.vertex_count);
            }
        }
        m
    };
    let scrivi = |chi: String, m: BTreeMap<&str, (u32, u64, u64)>| {
        let tutti = m
            .values()
            .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
        let voci: Vec<String> = m
            .iter()
            .map(|(n, q)| format!("{n} {}/{}k/{}k", q.0, q.1 / 1000, q.2 / 1000))
            .collect();
        println!(
            "CONTI {chi}: oggetti {} triangoli {}k vertici {}k | {}",
            tutti.0,
            tutti.1 / 1000,
            tutti.2 / 1000,
            voci.join("  ")
        );
    };
    for (_, v) in &camere {
        scrivi("vista".into(), somma(v));
    }
    println!(
        "CONTI luci {} con viste {:?}",
        ombre.iter().count(),
        grezze
            .iter()
            .map(|g| g
                .subviews
                .values()
                .map(|v| v.classes.values().map(|c| c.entities.len()).sum::<usize>())
                .collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
    for o in &ombre {
        for (k, (_, v)) in &o.subviews {
            let m = somma(v);
            if !m.is_empty() {
                scrivi(format!("ombra {}", k.subview_index), m);
            }
        }
    }
}

pub struct ContiPlugin;

impl Plugin for ContiPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("SG_CONTI").is_err() {
            return;
        }
        let Some(r) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        use sg_grafica::{arredo as a, case as c, materiali as m, vita as v};
        r.insert_resource(Nomi(vec![
            nome::<c::MuroCasa>("muri"),
            nome::<c::VetroCasa>("vetri"),
            nome::<a::Arredo>("arredo"),
            nome::<a::Lastra>("lastre"),
            nome::<a::Alone>("aloni"),
            nome::<m::MaterialeCielo>("cielo"),
            nome::<m::Superficie>("superfici"),
            nome::<m::Terreno>("terreno"),
            nome::<m::MaterialeStrada>("strade"),
            nome::<m::MaterialeAcqua>("acqua"),
            nome::<m::Carrozzeria>("veicolo"),
            nome::<v::Vita>("vita"),
            nome::<v::Scia>("scie"),
        ]))
        .add_systems(Render, conta.in_set(RenderSystems::Cleanup));
    }
}
