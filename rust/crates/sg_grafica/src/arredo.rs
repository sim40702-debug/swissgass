//! Materiali dell'arredo: oggetti e opere (`arredo.wesl`), vetri trasparenti (`lastra.wesl`), chiarore nell'aria
//! (`alone.wesl`), e la tavola delle figure disegnata in secondo piano all'avvio.

use crate::comune::{CodaScritture, Comune, Scrittura, campionatore, immagine_vuota};
use crate::materiale_mondo;
use crate::materiali::Materiali;
use crate::tavola;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat, TextureUsages,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_forme::arredo::tavola::LATO;

materiale_mondo! {
    /// Oggetti, stazione, mezzi fermi, gallerie. Attributi come `Superficie`; `uv1.y` = modo della superficie.
    Arredo {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
        #[texture(11)]
        #[sampler(12)]
        tavola: Handle<Image>,
    }
}

impl Material for Arredo {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/arredo.wesl".into()
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // teli, foglie e lamiere sono una faccia sola vista dalle due parti; la passata di profondità già non scarta
        d.primitive.cull_mode = None;
        Ok(())
    }
}

materiale_mondo! {
    /// Vetri veri: si vede dietro.
    Lastra {}
}

impl Material for Lastra {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/lastra.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

materiale_mondo! {
    /// Chiarore delle lampade nella nebbia.
    Alone {}
}

impl Material for Alone {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/alone.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/alone.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Resource, Clone)]
pub struct MaterialiArredo {
    pub arredo: Handle<Arredo>,
    pub vetro: Handle<Lastra>,
    pub alone: Handle<Alone>,
    tavola: Handle<Image>,
}

type Livelli = Vec<Vec<u8>>;

/// Il disegno della tavola, in secondo piano.
#[derive(Resource)]
pub struct TavolaInCorso(Option<Task<Livelli>>);

impl TavolaInCorso {
    pub fn pronta(&self) -> bool {
        self.0.is_none()
    }
}

#[allow(clippy::too_many_arguments)]
fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mat: Res<Materiali>,
    mut arredi: ResMut<Assets<Arredo>>,
    mut vetri: ResMut<Assets<Lastra>>,
    mut aloni: ResMut<Assets<Alone>>,
    mut immagini: ResMut<Assets<Image>>,
) {
    let mut i = immagine_vuota(
        LATO,
        LATO,
        1,
        TextureFormat::Bc1RgbaUnormSrgb,
        false,
        TextureUsages::empty(),
    );
    i.texture_descriptor.mip_level_count = tavola::LIVELLI;
    i.sampler = campionatore(false, 4);
    let tavola = immagini.add(i);
    commands.insert_resource(MaterialiArredo {
        arredo: arredi.add(Arredo::nuovo(&comune, mat.strati.clone(), tavola.clone())),
        vetro: vetri.add(Lastra::nuovo(&comune)),
        alone: aloni.add(Alone::nuovo(&comune)),
        tavola,
    });
    let lavoro = AsyncComputeTaskPool::get().spawn(async move {
        tavola::livelli(tavola::tavola())
            .iter()
            .enumerate()
            .map(|(l, p)| tavola::bc1(p, LATO >> l))
            .collect()
    });
    commands.insert_resource(TavolaInCorso(Some(lavoro)));
}

/// Appena la tavola è disegnata va in coda verso la scheda video.
fn consegna(
    mat: Option<Res<MaterialiArredo>>,
    corso: Option<ResMut<TavolaInCorso>>,
    coda: Res<CodaScritture>,
) {
    let (Some(mat), Some(mut corso)) = (mat, corso) else {
        return;
    };
    let Some(t) = &mut corso.bypass_change_detection().0 else {
        return;
    };
    let Some(livelli) = block_on(poll_once(t)) else {
        return;
    };
    for (l, dati) in livelli.into_iter().enumerate() {
        let lato = (LATO >> l) as u32;
        coda.metti(Scrittura {
            immagine: mat.tavola.id(),
            strato: 0,
            livello: l as u32,
            colonna: 0,
            riga: 0,
            larghezza: lato,
            righe: lato,
            byte_per_riga: lato * 2,
            blocco: 4,
            dati,
        });
    }
    corso.0 = None;
}

pub struct ArredoPlugin;

impl Plugin for ArredoPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "arredo_ciclo.wesl");
        crate::shader!(app, "arredo.wesl");
        crate::shader!(app, "lastra.wesl");
        crate::shader!(app, "alone.wesl");
        app.add_plugins((
            MaterialPlugin::<Arredo>::default(),
            MaterialPlugin::<Lastra>::default(),
            MaterialPlugin::<Alone>::default(),
        ))
        .add_systems(PostStartup, prepara)
        .add_systems(Update, consegna);
    }
}

#[cfg(test)]
mod prove {
    use sg_forme::arredo::{self as a, opere};

    /// I numeri scritti sia in Rust sia negli shader sono gli stessi.
    #[test]
    fn shader_e_geometria_d_accordo() {
        let ciclo = include_str!("shaders/arredo_ciclo.wesl");
        for (nome, v) in [
            ("CICLO", a::CICLO),
            ("VERDE", a::VERDE),
            ("GIALLO", a::GIALLO),
            ("ROSSO_GIALLO", a::ROSSO_GIALLO),
        ] {
            let riga = format!("const {nome}: f32 = {v:?};");
            assert!(ciclo.contains(&riga), "manca `{riga}`");
        }
        let strada = include_str!("shaders/strada.wesl");
        for riga in [
            format!("var e = {:?};", opere::FONDO),
            format!("e += {:?} *", opere::CANDELE),
            format!("round(lungo / {:?})", opere::PASSO_LAMPADE),
            format!("lat, {:?})", opere::ALTA - 0.3),
        ] {
            assert!(strada.contains(&riga), "in strada.wesl manca `{riga}`");
        }
    }
}
