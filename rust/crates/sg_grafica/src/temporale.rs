//! Upscaling temporale: si disegna a risoluzione ridotta spostando ogni volta l'immagine di una frazione di pixel e si
//! ricompone l'immagine piena con i fotogrammi precedenti. Funziona su tutte le schede, anche integrate.
//!
//! Si aggancia dove Bevy aggancia il DLSS: `MainPassResolutionOverride` decide la risoluzione interna.

use bevy::camera::{Hdr, MainPassResolutionOverride};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, ViewPrepassTextures};
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, MipBias, TemporalJitter};
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, ViewTarget, prepare_view_targets};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

/// Upscaling temporale di una telecamera 3D.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
#[require(
    TemporalJitter,
    MipBias,
    DepthPrepass,
    MotionVectorPrepass,
    Hdr,
    Msaa::Off
)]
pub struct Temporale {
    /// Risoluzione interna in rapporto a quella dello schermo (0.45 - 1).
    pub scala: f32,
    /// Cresce a ogni taglio di inquadratura: la storia si butta.
    pub taglio: u32,
    /// Modalità foto: da quanti fotogrammi scena e telecamera sono immobili. 0 = gioco normale. Se è di più i fotogrammi
    /// si sommano in una media vera, senza dimenticare quelli vecchi.
    pub fermo: u32,
}

impl Default for Temporale {
    fn default() -> Self {
        Self {
            scala: 1.0,
            taglio: 0,
            fermo: 0,
        }
    }
}

#[derive(Clone, Copy, ShaderType)]
struct Parametri {
    /// Da coordinate di schermo di adesso a quelle del fotogramma prima, per il cielo (senza movimento degli oggetti).
    prima_da_adesso: Mat4,
    interna: Vec2,
    piena: Vec2,
    scarto: Vec2,
    nuova: f32,
    fermo: f32,
}

#[derive(Component)]
struct Storia {
    scrivi: CachedTexture,
    leggi: CachedTexture,
    taglio: u32,
    prima: Mat4,
    parametri: UniformBuffer<Parametri>,
}

#[derive(Component)]
struct Prima {
    clip: Mat4,
    taglio: u32,
    misura: UVec2,
    /// Dove stava la telecamera.
    occhio: Vec3,
}

fn halton(mut i: u32, base: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

fn misura_interna(piena: UVec2, scala: f32) -> UVec2 {
    // multipli di 8: i passaggi a metà e un quarto di risoluzione combaciano
    let m = (piena.as_vec2() * scala.clamp(0.05, 1.0) / 8.0).round() * 8.0;
    m.as_uvec2().max(UVec2::splat(32)).min(piena)
}

fn prepara_vista(
    mut commands: Commands,
    fotogramma: Res<FrameCount>,
    mut viste: Query<(
        Entity,
        &ExtractedCamera,
        &Temporale,
        &mut TemporalJitter,
        &mut MipBias,
    )>,
) {
    for (e, cam, t, mut scarto, mut mip) in &mut viste {
        let Some(piena) = cam.physical_viewport_size else {
            continue;
        };
        let interna = misura_interna(piena, t.scala);
        // più si ingrandisce, più punti diversi servono per ricostruire il pixel
        let giri = if t.fermo > 0 {
            64
        } else {
            (8.0 / (t.scala * t.scala)).round().clamp(8.0, 32.0) as u32
        };
        let i = fotogramma.0 % giri + 1;
        scarto.offset = Vec2::new(halton(i, 2) - 0.5, halton(i, 3) - 0.5);
        mip.0 = (interna.y as f32 / piena.y as f32).log2() - 0.35;
        commands
            .entity(e)
            .insert(MainPassResolutionOverride(interna));
    }
}

#[allow(clippy::too_many_arguments)]
fn prepara_storia(
    mut commands: Commands,
    mut cache: ResMut<TextureCache>,
    dispositivo: Res<RenderDevice>,
    coda: Res<RenderQueue>,
    fotogramma: Res<FrameCount>,
    viste: Query<(
        Entity,
        &ExtractedView,
        &ExtractedCamera,
        &Temporale,
        &TemporalJitter,
        Option<&Prima>,
    )>,
) {
    for (e, vista, cam, t, scarto, prima) in &viste {
        let Some(piena) = cam.physical_viewport_size else {
            continue;
        };
        let mut descr = TextureDescriptor {
            label: None,
            size: Extent3d {
                width: piena.x,
                height: piena.y,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        };
        descr.label = Some("storia_a");
        let a = cache.get(&dispositivo, descr.clone());
        descr.label = Some("storia_b");
        let b = cache.get(&dispositivo, descr);
        let (scrivi, leggi) = if fotogramma.0.is_multiple_of(2) {
            (a, b)
        } else {
            (b, a)
        };
        // solo rotazione: serve per il cielo, che è all'infinito
        let mut da_vista = vista.world_from_view.to_matrix();
        da_vista.w_axis = Vec4::W;
        let occhio = vista.world_from_view.translation();
        let clip = vista.clip_from_view * da_vista.inverse();
        let nuova = prima.is_none_or(|p| p.taglio != t.taglio || p.misura != piena);
        let clip_prima = prima.map_or(clip, |p| p.clip);
        let mut parametri = UniformBuffer::from(Parametri {
            prima_da_adesso: clip_prima * clip.inverse(),
            interna: misura_interna(piena, t.scala).as_vec2(),
            piena: piena.as_vec2(),
            scarto: scarto.offset,
            nuova: if nuova { 1.0 } else { 0.0 },
            // sotto zero = si gioca ma la telecamera non si sposta
            fermo: if t.fermo > 0 {
                t.fermo as f32
            } else if prima.is_some_and(|p| p.occhio.distance(occhio) < 0.002) {
                -1.0
            } else {
                0.0
            },
        });
        parametri.write_buffer(&dispositivo, &coda);
        commands.entity(e).insert((
            Storia {
                scrivi,
                leggi,
                taglio: t.taglio,
                prima: clip,
                parametri,
            },
            Prima {
                clip,
                taglio: t.taglio,
                misura: piena,
                occhio,
            },
        ));
    }
}

#[derive(Resource)]
struct Tubo {
    piano: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
    lineare: Sampler,
}

fn prepara_tubo(
    mut commands: Commands,
    dispositivo: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    schermo: Res<FullscreenShader>,
    risorse: Res<AssetServer>,
) {
    let piano = BindGroupLayoutDescriptor::new(
        "temporale",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_depth_2d(),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<Parametri>(false),
            ),
        ),
    );
    let bersaglio = Some(ColorTargetState {
        format: TextureFormat::Rgba16Float,
        blend: None,
        write_mask: ColorWrites::ALL,
    });
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("temporale".into()),
        layout: vec![piano.clone()],
        vertex: schermo.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: risorse.load("embedded://sg_grafica/shaders/temporale.wesl"),
            targets: vec![bersaglio.clone(), bersaglio],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Tubo {
        piano,
        id,
        lineare: dispositivo.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
    });
}

fn disegna(
    vista: ViewQuery<(&ViewTarget, &Storia, &ViewPrepassTextures)>,
    tubo: Option<Res<Tubo>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (bersaglio, storia, prepass) = vista.into_inner();
    let Some(tubo) = tubo else { return };
    let (Some(t), Some(moto), Some(prof)) = (
        cache.get_render_pipeline(tubo.id),
        &prepass.motion_vectors,
        &prepass.depth,
    ) else {
        return;
    };
    let _ = (storia.taglio, storia.prima);
    let Some(parametri) = storia.parametri.binding() else {
        return;
    };
    let scrittura = bersaglio.post_process_write();
    let gruppo = ctx.render_device().create_bind_group(
        "temporale",
        &cache.get_bind_group_layout(&tubo.piano),
        &BindGroupEntries::sequential((
            scrittura.source,
            &storia.leggi.default_view,
            &moto.texture.default_view,
            &prof.texture.default_view,
            &tubo.lineare,
            parametri,
        )),
    );
    let attacco = |v| {
        Some(RenderPassColorAttachment {
            view: v,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })
    };
    let cronometro = ctx.diagnostic_recorder();
    let cronometro = cronometro.as_deref();
    let tempo = cronometro.time_span(ctx.command_encoder(), "temporale");
    let mut passo = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("temporale"),
        color_attachments: &[
            attacco(scrittura.destination),
            attacco(&storia.scrivi.default_view),
        ],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    passo.set_render_pipeline(t);
    passo.set_bind_group(0, &gruppo, &[]);
    passo.draw(0..3, 0..1);
    drop(passo);
    tempo.end(ctx.command_encoder());
}

/// Il passaggio che ricompone l'immagine: chi lavora su quella ridotta sta prima.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ricomponi;

pub struct TemporalePlugin;

impl Plugin for TemporalePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "temporale.wesl");
        app.add_plugins(ExtractComponentPlugin::<Temporale>::default());
        let Some(r) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        r.add_systems(RenderStartup, prepara_tubo)
            .add_systems(
                Render,
                (
                    prepara_vista
                        .in_set(RenderSystems::PrepareViews)
                        .before(prepare_view_targets),
                    prepara_storia.in_set(RenderSystems::PrepareResources),
                ),
            )
            .add_systems(
                Core3d,
                disegna
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .in_set(Ricomponi),
            );
    }
}
