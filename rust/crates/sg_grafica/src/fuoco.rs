//! Profondità di campo della modalità foto: una lente vera, con focale, apertura e distanza di fuoco. I punti fuori fuoco
//! diventano dischi tondi. Costa molte letture: si accende solo a gioco fermo.

use crate::temporale::Ricomponi;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::binding_types::{texture_2d, texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewTarget;
use bevy::render::{RenderApp, RenderStartup};

/// Altezza in millimetri del fotogramma di pellicola da 35 mm: le focali "equivalenti" si riferiscono a questa.
pub const PELLICOLA: f32 = 24.0;

/// Sulla telecamera. Senza questo componente (o con `apertura` 0) il passaggio non c'è.
#[derive(Component, Clone, Copy, Debug, PartialEq, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Fuoco {
    /// Millimetri equivalenti.
    pub focale: f32,
    /// Numero f; 0 = tutto a fuoco.
    pub apertura: f32,
    /// Metri; 0 = quello che c'è al centro dell'immagine.
    pub distanza: f32,
    /// Al massimo per punto e per fotogramma.
    pub campioni: u32,
    /// Immagine ferma: 64 fotogrammi si sommano in dischi lisci.
    pub fermo: bool,
    /// Distanza del piano vicino della telecamera.
    pub vicino: f32,
}

/// Angolo di campo verticale (gradi) di una focale equivalente.
pub fn campo(focale: f32) -> f32 {
    (2.0 * (PELLICOLA / 2.0 / focale).atan()).to_degrees()
}

/// Focale equivalente (mm) di un angolo di campo verticale in gradi.
pub fn focale_di(campo: f32) -> f32 {
    PELLICOLA / 2.0 / (campo.to_radians() / 2.0).tan()
}

/// Il disco più grande, in parti dell'altezza dell'immagine: oltre servirebbero troppi campioni.
const DISCO_MASSIMO: f32 = 0.045;

impl Fuoco {
    /// Raggio della sfocatura in altezze di immagine per un oggetto a `d` metri con il fuoco a `s`.
    pub fn raggio(&self, d: f32, s: f32) -> f32 {
        if self.apertura <= 0.0 {
            return 0.0;
        }
        (self.forza() * (d - s).abs() / (d * (s - self.focale / 1000.0).max(0.02)))
            .min(DISCO_MASSIMO)
    }
    /// f² / N in metri, diviso l'altezza della pellicola e a metà: dal diametro al raggio.
    fn forza(&self) -> f32 {
        let f = self.focale / 1000.0;
        f * f / self.apertura / (PELLICOLA / 1000.0) / 2.0
    }
}

#[derive(Clone, Copy, ShaderType)]
struct Parametri {
    interna: Vec2,
    distanza: f32,
    focale: f32,
    forza: f32,
    massimo: f32,
    campioni: f32,
    fotogramma: f32,
    vicino: f32,
    fermo: f32,
}

#[derive(Resource)]
struct Tubo {
    piano: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
}

fn prepara(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    schermo: Res<FullscreenShader>,
    risorse: Res<AssetServer>,
) {
    let piano = BindGroupLayoutDescriptor::new(
        "fuoco",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_depth_2d(),
                uniform_buffer::<Parametri>(false),
            ),
        ),
    );
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("fuoco".into()),
        layout: vec![piano.clone()],
        vertex: schermo.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: risorse.load("embedded://sg_grafica/shaders/fuoco.wesl"),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Tubo { piano, id });
}

fn disegna(
    vista: ViewQuery<(
        &ViewTarget,
        &Fuoco,
        &ViewPrepassTextures,
        &bevy::camera::MainPassResolutionOverride,
    )>,
    tubo: Option<Res<Tubo>>,
    cache: Res<PipelineCache>,
    fotogramma: Res<FrameCount>,
    (dispositivo, coda): (Res<RenderDevice>, Res<RenderQueue>),
    mut ctx: RenderContext,
) {
    let (bersaglio, fuoco, prepass, interna) = vista.into_inner();
    let Some(tubo) = tubo else { return };
    if fuoco.apertura <= 0.0 {
        return;
    }
    let (Some(t), Some(prof)) = (cache.get_render_pipeline(tubo.id), &prepass.depth) else {
        return;
    };
    let righe = interna.0.y as f32;
    let mut par = UniformBuffer::from(Parametri {
        interna: interna.0.as_vec2(),
        distanza: fuoco.distanza,
        focale: fuoco.focale / 1000.0,
        forza: fuoco.forza() * righe,
        massimo: DISCO_MASSIMO * righe,
        campioni: fuoco.campioni as f32,
        fotogramma: (fotogramma.0 % 64) as f32,
        vicino: fuoco.vicino,
        fermo: f32::from(u8::from(fuoco.fermo)),
    });
    par.write_buffer(&dispositivo, &coda);
    let Some(par) = par.binding() else { return };
    let scrittura = bersaglio.post_process_write();
    let gruppo = ctx.render_device().create_bind_group(
        "fuoco",
        &cache.get_bind_group_layout(&tubo.piano),
        &BindGroupEntries::sequential((scrittura.source, &prof.texture.default_view, par)),
    );
    let cronometro = ctx.diagnostic_recorder();
    let cronometro = cronometro.as_deref();
    let tempo = cronometro.time_span(ctx.command_encoder(), "fuoco");
    let mut passo = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("fuoco"),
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

pub struct FuocoPlugin;

impl Plugin for FuocoPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "fuoco.wesl");
        app.add_plugins(ExtractComponentPlugin::<Fuoco>::default());
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(RenderStartup, prepara).add_systems(
                Core3d,
                disegna
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .before(Ricomponi),
            );
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn focali_note() {
        // un 50 mm vede circa 27 gradi in verticale, un 24 mm 53
        assert!((campo(50.0) - 26.99).abs() < 0.05);
        assert!((campo(24.0) - 53.13).abs() < 0.05);
        for f in [14.0, 35.0, 200.0] {
            assert!((focale_di(campo(f)) - f).abs() < 0.01);
        }
    }

    #[test]
    fn la_sfocatura_segue_l_ottica() {
        let l = |focale, apertura| Fuoco {
            focale,
            apertura,
            distanza: 0.0,
            campioni: 32,
            fermo: false,
            vicino: 0.08,
        };
        assert_eq!(l(50.0, 1.8).raggio(4.0, 4.0), 0.0);
        // 50 mm f/1,8 a fuoco a 4 m: all'infinito un disco di 0,35 mm sulla pellicola, raggio 0,73 % dell'altezza
        let r = l(50.0, 1.8).raggio(1e6, 4.0);
        assert!((r - 0.00733).abs() < 0.0001, "{r}");
        // chiudendo di due diaframmi il disco si dimezza
        assert!((l(50.0, 3.6).raggio(1e6, 4.0) * 2.0 - r).abs() < 1e-6);
        assert_eq!(l(50.0, 0.0).raggio(1e6, 4.0), 0.0);
    }
}
