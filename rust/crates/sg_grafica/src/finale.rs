//! Ultimo passaggio: dalla luce vera ai colori dello schermo (curva da pellicola, nitidezza, vignettatura, grana).

use bevy::core_pipeline::Core3dSystems;
use bevy::core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin};
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::BoxedSystem;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::shader::ShaderRef;

/// Impostazioni del passaggio finale (una per telecamera).
#[derive(Component, Clone, Copy, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Finale {
    pub nitidezza: f32,
    pub vignettatura: f32,
    pub grana: f32,
    pub contrasto: f32,
    pub saturazione: f32,
    pub libero2: f32,
    pub fotogramma: f32,
    /// Vista annebbiata dopo una caduta 0-1; oltre 1 = schermo nero.
    pub danno: f32,
    /// Gocce sulla visiera 0-1.
    pub gocce: f32,
    pub tempo: f32,
    pub proporzione: f32,
    pub libero: f32,
    /// I tre colori del [`crate::look::Look`].
    pub bianco: Vec4,
    pub scure: Vec4,
    pub chiare: Vec4,
}

impl Default for Finale {
    fn default() -> Self {
        Self {
            nitidezza: 0.35,
            vignettatura: 0.22,
            grana: 0.5,
            contrasto: 1.0,
            saturazione: 1.0,
            libero2: 0.0,
            fotogramma: 0.0,
            danno: 0.0,
            gocce: 0.0,
            tempo: 0.0,
            proporzione: 16.0 / 9.0,
            libero: 0.0,
            bianco: crate::look::GIORNO.bianco,
            scure: crate::look::GIORNO.scure,
            chiare: crate::look::GIORNO.chiare,
        }
    }
}

impl FullscreenMaterial for Finale {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/finale.wesl".into()
    }
    fn schedule_configs(s: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        s.in_set(Core3dSystems::PostProcess).after(tonemapping)
    }
}

fn aggiorna(tempo: Res<Time>, mut finali: Query<(&mut Finale, &Camera)>, mut n: Local<u32>) {
    *n = (*n + 1) % 1024;
    for (mut f, cam) in &mut finali {
        f.fotogramma = *n as f32;
        f.tempo = tempo.elapsed_secs_wrapped();
        if let Some(d) = cam.physical_viewport_size() {
            f.proporzione = d.x as f32 / d.y.max(1) as f32;
        }
    }
}

pub struct FinalePlugin;

impl Plugin for FinalePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "finale.wesl");
        app.add_plugins(FullscreenMaterialPlugin::<Finale>::default())
            .add_systems(PostUpdate, aggiorna)
            .add_systems(
                PostUpdate,
                crate::look::applica.after(crate::comune::AggiornaAmbiente),
            );
    }
}
