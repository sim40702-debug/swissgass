//! Copia della scena opaca per chi deve leggere ciò che ha dietro (acqua, strada bagnata).
//!
//! Bevy la fa da solo con `ScreenSpaceTransmission`, ma nel suo passaggio ignora la risoluzione interna ridotta
//! (`MainPassResolutionOverride`) e disegnerebbe l'acqua fuori posto. Con `steps: 0` disegna giusto ma non copia niente:
//! la copia la facciamo qui, solo della parte usata.

use crate::temporale::Temporale;
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::Core3d;
use bevy::core_pipeline::core_3d::main_opaque_pass_3d;
use bevy::pbr::{ViewTransmissionTexture, main_transmissive_pass_3d};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::TextureCache;
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderSystems};

fn prepara(
    mut commands: Commands,
    mut cache: ResMut<TextureCache>,
    dispositivo: Res<RenderDevice>,
    viste: Query<(Entity, &ExtractedCamera, &ExtractedView), With<Temporale>>,
    mut campionatore: Local<Option<Sampler>>,
) {
    let campionatore = campionatore.get_or_insert_with(|| {
        dispositivo.create_sampler(&SamplerDescriptor {
            label: Some("dietro"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        })
    });
    for (e, cam, vista) in &viste {
        let Some(d) = cam.physical_target_size else {
            continue;
        };
        let t = cache.get(
            &dispositivo,
            TextureDescriptor {
                label: Some("dietro"),
                size: Extent3d {
                    width: d.x,
                    height: d.y,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: vista.target_format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            },
        );
        commands.entity(e).insert(ViewTransmissionTexture {
            texture: t.texture,
            view: t.default_view,
            sampler: campionatore.clone(),
        });
    }
}

fn copia(
    vista: ViewQuery<(
        &ViewTarget,
        &ViewTransmissionTexture,
        &ExtractedCamera,
        Option<&MainPassResolutionOverride>,
    )>,
    mut ctx: RenderContext,
) {
    let (bersaglio, dietro, cam, ridotta) = vista.into_inner();
    let Some(piena) = cam.physical_target_size else {
        return;
    };
    let d = ridotta.map_or(piena, |r| r.0);
    ctx.command_encoder().copy_texture_to_texture(
        bersaglio.main_texture().as_image_copy(),
        dietro.texture.as_image_copy(),
        Extent3d {
            width: d.x,
            height: d.y,
            depth_or_array_layers: 1,
        },
    );
}

pub struct DietroPlugin;

impl Plugin for DietroPlugin {
    fn build(&self, app: &mut App) {
        let Some(r) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        r.add_systems(Render, prepara.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                copia
                    .after(main_opaque_pass_3d)
                    .before(main_transmissive_pass_3d),
            );
    }
}
