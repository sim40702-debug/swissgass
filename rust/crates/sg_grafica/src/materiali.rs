//! I materiali del mondo. Tutti usano lo stesso modello di luce (`shaders/luce.wesl`).

use crate::comune::Comune;
use crate::materiale_mondo;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

materiale_mondo! {
    /// La volta del cielo: sole, luna, stelle, nuvole. Un solo triangolo grande quanto lo schermo, dietro a tutto.
    MaterialeCielo {}
}

impl Material for MaterialeCielo {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/volta.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/volta.wesl".into()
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
        }
        Ok(())
    }
}

materiale_mondo! {
    /// Superficie generica: case, muri, arredo, marciapiedi.
    /// UV0 = metri; UV1 = (strato, parametro); colore del vertice = tinta (rgb) e occlusione (a).
    Superficie {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
    }
}

impl Material for Superficie {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/superficie.wesl".into()
    }
}

/// Un esemplare per tipo, condiviso da tutto il mondo.
#[derive(Resource, Clone)]
pub struct Materiali {
    pub superficie: Handle<Superficie>,
    pub strati: Handle<ShaderBuffer>,
}

fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mut cieli: ResMut<Assets<MaterialeCielo>>,
    mut superfici: ResMut<Assets<Superficie>>,
    mut tamponi: ResMut<Assets<ShaderBuffer>>,
    mut forme: ResMut<Assets<Mesh>>,
) {
    let strati = tamponi.add(ShaderBuffer::new(
        crate::libreria::tabella_strati(),
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ));
    commands.spawn((
        Name::new("cielo"),
        Mesh3d(forme.add(Triangle3d::new(
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(3.0, -1.0, 0.0),
            Vec3::new(-1.0, 3.0, 0.0),
        ))),
        MeshMaterial3d(cieli.add(MaterialeCielo::nuovo(&comune))),
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.insert_resource(Materiali {
        superficie: superfici.add(Superficie::nuovo(&comune, strati.clone())),
        strati,
    });
}

pub struct MaterialiPlugin;

impl Plugin for MaterialiPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "strati.wesl");
        crate::shader!(app, "volta.wesl");
        crate::shader!(app, "superficie.wesl");
        app.add_plugins((
            MaterialPlugin::<MaterialeCielo>::default(),
            MaterialPlugin::<Superficie>::default(),
        ))
        .add_systems(Startup, prepara);
    }
}
