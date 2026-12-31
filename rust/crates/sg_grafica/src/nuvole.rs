//! Nuvole volumetriche in una "cupola" di cielo: si ricalcola un pezzetto per fotogramma, così costano poco anche
//! sulla grafica integrata. Le nuvole sono lontane: che la cupola si rinnovi ogni mezzo secondo non si vede.

use crate::ambiente::AmbienteGpu;
use crate::comune::Comune;
use bevy::core_pipeline::schedule::camera_driver;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only_sized, texture_2d, texture_3d, texture_storage_2d,
    uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue};
use bevy::render::storage::GpuShaderBuffer;
use bevy::render::texture::GpuImage;
use bevy::render::{RenderApp, RenderStartup};

pub const LATO_CUPOLA: u32 = 1024;
pub const LIVELLI_CUPOLA: u32 = 7;
/// La cupola è divisa in riquadri; ogni fotogramma ne rifà alcuni.
const RIQUADRO: u32 = 128;
const RIQUADRI: u32 = (LATO_CUPOLA / RIQUADRO) * (LATO_CUPOLA / RIQUADRO);

/// Quanti riquadri rifare per fotogramma e con quanti passi.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Nuvole {
    pub attive: bool,
    pub riquadri: u32,
    pub passi: u32,
    /// Rifà tutto subito per qualche fotogramma (avvio, cambio d'ora, foto).
    pub subito: u32,
}

impl Default for Nuvole {
    fn default() -> Self {
        Self {
            attive: true,
            riquadri: 1,
            passi: 28,
            subito: 3,
        }
    }
}

#[derive(Clone, Copy, ShaderType)]
struct Parametri {
    origine: UVec2,
    lato: u32,
    passi: u32,
    subito: u32,
    attive: u32,
    seme: u32,
    libero: u32,
}

#[derive(Resource)]
struct Tubi {
    disegna: CachedComputePipelineId,
    riduci: CachedComputePipelineId,
    piano_disegna: BindGroupLayoutDescriptor,
    piano_riduci: BindGroupLayoutDescriptor,
    campionatore: Sampler,
}

fn prepara(
    mut commands: Commands,
    risorse: Res<AssetServer>,
    cache: Res<PipelineCache>,
    dispositivo: Res<RenderDevice>,
) {
    let disegna = BindGroupLayoutDescriptor::new(
        "nuvole",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                storage_buffer_read_only_sized(
                    false,
                    BufferSize::new(size_of::<AmbienteGpu>() as u64),
                ),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
                uniform_buffer::<Parametri>(false),
                texture_3d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    let riduci = BindGroupLayoutDescriptor::new(
        "nuvole_riduci",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
            ),
        ),
    );
    let shader = risorse.load("embedded://sg_grafica/shaders/nuvole.wesl");
    let shader2 = risorse.load("embedded://sg_grafica/shaders/riduci.wesl");
    let tubo = |etichetta: &'static str, piano: &BindGroupLayoutDescriptor, s: &Handle<Shader>| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(etichetta.into()),
            layout: vec![piano.clone()],
            shader: s.clone(),
            entry_point: Some("principale".into()),
            ..default()
        })
    };
    commands.insert_resource(Tubi {
        disegna: tubo("nuvole", &disegna, &shader),
        riduci: tubo("nuvole_riduci", &riduci, &shader2),
        piano_disegna: disegna,
        piano_riduci: riduci,
        campionatore: dispositivo.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..default()
        }),
    });
}

#[allow(clippy::too_many_arguments)]
fn disegna(
    tubi: Option<Res<Tubi>>,
    cache: Res<PipelineCache>,
    nuvole: Option<Res<Nuvole>>,
    comune: Option<Res<Comune>>,
    immagini: Res<RenderAssets<GpuImage>>,
    tamponi: Res<RenderAssets<GpuShaderBuffer>>,
    dispositivo: Res<RenderDevice>,
    coda: Res<RenderQueue>,
    mut ctx: RenderContext,
    mut prossimo: Local<u32>,
    mut giri: Local<u32>,
) {
    let (Some(tubi), Some(nuvole), Some(comune)) = (tubi, nuvole, comune) else {
        return;
    };
    let (Some(t1), Some(t2)) = (
        cache.get_compute_pipeline(tubi.disegna),
        cache.get_compute_pipeline(tubi.riduci),
    ) else {
        return;
    };
    let (Some(amb), Some(cupola), Some(rumore), Some(cielo), Some(rumore3)) = (
        tamponi.get(&comune.ambiente),
        immagini.get(&comune.nuvole),
        immagini.get(&comune.rumore),
        immagini.get(&comune.cielo),
        immagini.get(&comune.rumore3),
    ) else {
        return;
    };
    let subito = nuvole.subito > 0 || *giri == 0;
    let quanti = if subito { RIQUADRI } else { nuvole.riquadri };
    let livello = |l: u32| {
        cupola.texture.create_view(&TextureViewDescriptor {
            base_mip_level: l,
            mip_level_count: Some(1),
            ..default()
        })
    };
    let base = livello(0);
    let mut gruppi = Vec::new();
    for _ in 0..quanti {
        // ordine sparso: i pezzi appena rifatti non stanno mai tutti vicini
        let r = (*prossimo * 37 + 11) % RIQUADRI;
        *prossimo = (*prossimo + 1) % RIQUADRI;
        if *prossimo == 0 {
            *giri += 1;
        }
        let per_lato = LATO_CUPOLA / RIQUADRO;
        let mut u = UniformBuffer::from(Parametri {
            origine: UVec2::new(r % per_lato, r / per_lato) * RIQUADRO,
            lato: LATO_CUPOLA,
            passi: if subito { 44 } else { nuvole.passi },
            subito: subito as u32,
            attive: nuvole.attive as u32,
            seme: *giri,
            libero: 0,
        });
        u.write_buffer(&dispositivo, &coda);
        gruppi.push(dispositivo.create_bind_group(
            "nuvole",
            &cache.get_bind_group_layout(&tubi.piano_disegna),
            &BindGroupEntries::sequential((
                amb.buffer.as_entire_binding(),
                &rumore.texture_view,
                &cielo.texture_view,
                &tubi.campionatore,
                &base,
                &u,
                &rumore3.texture_view,
            )),
        ));
    }
    let rifai_livelli = subito || (*prossimo).is_multiple_of(RIQUADRI / 2);
    let mut riduzioni = Vec::new();
    if rifai_livelli {
        for l in 1..LIVELLI_CUPOLA {
            riduzioni.push((
                LATO_CUPOLA >> l,
                dispositivo.create_bind_group(
                    "nuvole_riduci",
                    &cache.get_bind_group_layout(&tubi.piano_riduci),
                    &BindGroupEntries::sequential((&livello(l - 1), &livello(l))),
                ),
            ));
        }
    }
    let cronometro = ctx.diagnostic_recorder();
    let cronometro = cronometro.as_deref();
    let tempo = cronometro.time_span(ctx.command_encoder(), "nuvole");
    let mut passo = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("nuvole"),
            ..default()
        });
    passo.set_pipeline(t1);
    for g in &gruppi {
        passo.set_bind_group(0, g, &[]);
        passo.dispatch_workgroups(RIQUADRO / 8, RIQUADRO / 8, 1);
    }
    passo.set_pipeline(t2);
    for (lato, g) in &riduzioni {
        passo.set_bind_group(0, g, &[]);
        let n = lato.div_ceil(8);
        passo.dispatch_workgroups(n, n, 1);
    }
    drop(passo);
    tempo.end(ctx.command_encoder());
}

/// Ora o meteo cambiati di colpo: la cupola del cielo tiene luci assolute, e rifarla a pezzi lascerebbe per qualche
/// fotogramma il cielo di giorno guardato con l'occhio della notte (tutto bianco).
fn cambiato_di_colpo(
    volta: Res<crate::ambiente::Volta>,
    amb: Res<crate::ambiente::Ambiente>,
    mut nuvole: ResMut<Nuvole>,
    mut prima: Local<Option<(u32, Vec3, f32)>>,
) {
    let adesso = (
        volta.versione,
        amb.sole,
        amb.adesso.nuvole + amb.adesso.grigio,
    );
    let salto =
        |p: &(u32, Vec3, f32)| p.1.angle_between(adesso.1) > 0.02 || (p.2 - adesso.2).abs() > 0.08;
    match &*prima {
        None => *prima = Some(adesso),
        Some(p) if p.0 != adesso.0 || p.2 != adesso.2 => {
            if salto(p) {
                nuvole.subito = nuvole.subito.max(2);
            }
            *prima = Some(adesso);
        }
        _ => {}
    }
}

fn conta(mut n: ResMut<Nuvole>) {
    if n.subito > 0 {
        n.subito -= 1;
    }
}

pub struct NuvolePlugin;

impl Plugin for NuvolePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "nuvole.wesl");
        crate::shader!(app, "riduci.wesl");
        app.init_resource::<Nuvole>()
            .add_plugins((
                ExtractResourcePlugin::<Nuvole>::default(),
                ExtractResourcePlugin::<Comune>::default(),
            ))
            .add_systems(Last, (conta, cambiato_di_colpo).chain());
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(RenderStartup, prepara)
                .add_systems(RenderGraph, disegna.before(camera_driver));
        }
    }
}
