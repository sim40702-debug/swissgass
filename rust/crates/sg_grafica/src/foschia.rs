//! Foschia con la luce dentro: raggi del sole tra gli alberi, alone dei lampioni, fascio del faro.
//!
//! La nebbia media è già in `aria()` e non costa quasi niente. Questo passaggio aggiunge solo la luce che si vede
//! *dentro* l'aria e si accende soltanto quando c'è qualcosa da vedere: foschia, pioggia, notte.

use crate::ambiente::{Ambiente, AmbienteGpu, luci_accese};
use crate::comune::{AggiornaAmbiente, Comune};
use crate::materiale_mondo;
use crate::regole::Regole;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

materiale_mondo! {
    MaterialeFoschia {}
}

impl Material for MaterialeFoschia {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/foschia.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/foschia.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn depth_bias(&self) -> f32 {
        // dopo tutte le altre cose trasparenti
        1e9
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descrizione: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descrizione.primitive.cull_mode = None;
        if let Some(d) = &mut descrizione.depth_stencil {
            d.depth_write_enabled = Some(false);
            d.depth_compare = Some(CompareFunction::Always);
            d.bias = default();
        }
        Ok(())
    }
}

#[derive(Component)]
struct Foschia;

fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mut forme: ResMut<Assets<Mesh>>,
    mut materiali: ResMut<Assets<MaterialeFoschia>>,
) {
    commands.spawn((
        Name::new("foschia"),
        Foschia,
        Mesh3d(forme.add(Triangle3d::new(
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(3.0, -1.0, 0.0),
            Vec3::new(-1.0, 3.0, 0.0),
        ))),
        MeshMaterial3d(materiali.add(MaterialeFoschia::nuovo(&comune))),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
}

fn decidi(
    amb: Res<Ambiente>,
    regole: Res<Regole>,
    mut gpu: ResMut<AmbienteGpu>,
    mut f: Query<&mut Visibility, (With<Foschia>, Without<PointLight>, Without<SpotLight>)>,
    luci: Query<(), Or<(With<PointLight>, With<SpotLight>)>>,
) {
    let buio = luci_accese(&amb);
    // di giorno servono foschia e sole basso; di notte bastano le luci
    let giorno = gpu.bruma.x > 0.00028 && amb.elevazione() > 0.0 && amb.adesso.sole > 0.2;
    let si = regole.foschia > 0.0 && (giorno || buio > 0.05 || amb.al_coperto > 0.1);
    for mut v in &mut f {
        v.set_if_neq(if si {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    gpu.strati.w = regole.foschia;
    gpu.faro_dir.w = if si { luci.iter().count() as f32 } else { 0.0 };
}

pub struct FoschiaPlugin;

impl Plugin for FoschiaPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "foschia.wesl");
        app.add_plugins(MaterialPlugin::<MaterialeFoschia>::default())
            .add_systems(Startup, prepara)
            .add_systems(PostUpdate, decidi.after(AggiornaAmbiente));
    }
}
