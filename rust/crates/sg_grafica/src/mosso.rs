//! Sfocatura di movimento: ogni punto si allunga nella direzione in cui si muove, come in un fotogramma di pellicola.
//! Usa i movimenti già calcolati per l'upscaling e lavora sull'immagine piena.

use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewTarget;
use bevy::render::{RenderApp, RenderStartup};

/// Sulla telecamera. `forza` 0 = passaggio saltato.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Mosso {
    /// Frazione del fotogramma con l'otturatore aperto (0,5 = mezzo giro, come al cinema).
    pub forza: f32,
    pub campioni: u32,
    /// Secondi dell'ultimo fotogramma: la scia non deve dipendere dagli FPS.
    pub dt: f32,
}

#[derive(Clone, Copy, ShaderType)]
struct Parametri {
    interna: Vec2,
    forza: f32,
    campioni: f32,
}

#[derive(Resource)]
struct Tubo {
    piano: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
    lineare: Sampler,
}

fn prepara(
    mut commands: Commands,
    dispositivo: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    schermo: Res<FullscreenShader>,
    risorse: Res<AssetServer>,
) {
    let piano = BindGroupLayoutDescriptor::new(
        "mosso",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<Parametri>(false),
                texture_depth_2d(),
            ),
        ),
    );
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("mosso".into()),
        layout: vec![piano.clone()],
        vertex: schermo.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: risorse.load("embedded://sg_grafica/shaders/mosso.wesl"),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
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
    vista: ViewQuery<(
        &ViewTarget,
        &Mosso,
        &ViewPrepassTextures,
        &bevy::camera::MainPassResolutionOverride,
    )>,
    tubo: Option<Res<Tubo>>,
    cache: Res<PipelineCache>,
    coda: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (bersaglio, mosso, prepass, interna) = vista.into_inner();
    let Some(tubo) = tubo else { return };
    if mosso.forza <= 0.0 || mosso.dt <= 0.0 {
        return;
    }
    let (Some(t), Some(moto), Some(prof)) = (
        cache.get_render_pipeline(tubo.id),
        &prepass.motion_vectors,
        &prepass.depth,
    ) else {
        return;
    };
    let mut par = UniformBuffer::from(Parametri {
        interna: interna.0.as_vec2(),
        // la scia è quella di un sessantesimo di secondo, a qualunque FPS
        forza: mosso.forza * (1.0 / 60.0 / mosso.dt).min(1.5),
        campioni: mosso.campioni as f32,
    });
    par.write_buffer(ctx.render_device(), &coda);
    let Some(par) = par.binding() else { return };
    let scrittura = bersaglio.post_process_write();
    let gruppo = ctx.render_device().create_bind_group(
        "mosso",
        &cache.get_bind_group_layout(&tubo.piano),
        &BindGroupEntries::sequential((
            scrittura.source,
            &moto.texture.default_view,
            &tubo.lineare,
            par,
            &prof.texture.default_view,
        )),
    );
    let cronometro = ctx.diagnostic_recorder();
    let cronometro = cronometro.as_deref();
    let tempo = cronometro.time_span(ctx.command_encoder(), "mosso");
    let mut passo = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("mosso"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: scrittura.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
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

fn tempo(t: Res<Time>, mut m: Query<&mut Mosso>) {
    for mut m in &mut m {
        m.dt = t.delta_secs();
    }
}

pub struct MossoPlugin;

impl Plugin for MossoPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "mosso.wesl");
        app.add_plugins(ExtractComponentPlugin::<Mosso>::default())
            .add_systems(PostUpdate, tempo);
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(RenderStartup, prepara).add_systems(
                Core3d,
                disegna
                    .in_set(Core3dSystems::PostProcess)
                    .before(bevy::post_process::bloom::bloom),
            );
        }
    }
}
