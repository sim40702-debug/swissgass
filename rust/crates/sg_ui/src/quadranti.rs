//! I due strumenti disegnati dalla scheda video: contagiri e minimappa. Restano netti a ogni risoluzione.

use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{UiMaterial, UiMaterialPlugin};

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct DatiQuadrante {
    /// Giri 0-1, inizio della zona rossa, opacità, luce del limitatore.
    pub a: Vec4,
    pub chiaro: Vec4,
    pub rosso: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct Quadrante {
    #[uniform(0)]
    pub dati: DatiQuadrante,
}

impl UiMaterial for Quadrante {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/ui_quadrante.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct DatiMini {
    /// Centro del veicolo nell'immagine, raggio visibile, giro della mappa.
    pub a: Vec4,
    /// Giro della freccia, opacità, 1 se l'immagine c'è.
    pub b: Vec4,
    pub fondo: Vec4,
    pub freccia: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct Mini {
    #[uniform(0)]
    pub dati: DatiMini,
    #[texture(1)]
    #[sampler(2)]
    pub mappa: Handle<Image>,
}

impl UiMaterial for Mini {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/ui_mini.wesl".into()
    }
}

pub(crate) struct QuadrantiPlugin;

impl Plugin for QuadrantiPlugin {
    fn build(&self, app: &mut App) {
        use sg_grafica::shader::registra;
        registra(
            app,
            "ui_quadrante.wesl",
            include_bytes!("shaders/ui_quadrante.wesl"),
        );
        registra(app, "ui_mini.wesl", include_bytes!("shaders/ui_mini.wesl"));
        app.add_plugins((
            UiMaterialPlugin::<Quadrante>::default(),
            UiMaterialPlugin::<Mini>::default(),
        ));
    }
}
