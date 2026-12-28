//! Risorse della scheda video condivise da tutti i materiali del mondo e il loro aggiornamento.
//!
//! I materiali tengono solo gli "handle": il contenuto si riscrive sul posto (`write_buffer`, `write_texture`),
//! così cambiare ora o meteo non tocca nessun materiale e non fa ricompilare niente.

use crate::ambiente::{Ambiente, AmbienteGpu, Volta, componi};
use crate::cielo::{CIELO_A, CIELO_L};
use crate::nuvole::LATO_CUPOLA;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::texture::GpuImage;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use half::f16;
use std::sync::Mutex;

/// Lato in punti delle mappe di ombra e visibilità.
pub const LATO_MAPPA: usize = 1024;

/// Gli handle comuni a tutti i materiali.
#[derive(Resource, Clone, bevy::render::extract_resource::ExtractResource)]
#[extract_app(RenderApp)]
pub struct Comune {
    pub ambiente: Handle<ShaderBuffer>,
    pub cielo: Handle<Image>,
    pub nuvole: Handle<Image>,
    pub vicina: Handle<Image>,
    pub lontana: Handle<Image>,
    pub mat_colore: Handle<Image>,
    pub mat_rilievo: Handle<Image>,
    pub rumore: Handle<Image>,
    /// Luce dei lampioni a terra (lux / 40), stessa finestra della mappa vicina: per i lampioni lontani.
    pub luci: Handle<Image>,
    /// Rumore in tre dimensioni, solo per le nuvole.
    pub rumore3: Handle<Image>,
}

/// Definisce un materiale del mondo: i legami 0-9 e 15 sono quelli comuni (vedi `shaders/mondo.wesl`), poi i suoi.
#[macro_export]
macro_rules! materiale_mondo {
    ($(#[$m:meta])* $nome:ident { $($(#[$a:meta])* $campo:ident : $tipo:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(bevy::asset::Asset, bevy::reflect::TypePath, bevy::render::render_resource::AsBindGroup, Clone)]
        pub struct $nome {
            #[storage(0, read_only)]
            pub ambiente: Handle<bevy::render::storage::ShaderBuffer>,
            #[texture(1)]
            pub cielo: Handle<Image>,
            #[texture(2)]
            pub nuvole: Handle<Image>,
            #[texture(3, dimension = "2d_array")]
            pub vicina: Handle<Image>,
            #[texture(4)]
            #[sampler(9)]
            pub lontana: Handle<Image>,
            #[texture(5, dimension = "2d_array")]
            #[sampler(8)]
            pub mat_colore: Handle<Image>,
            #[texture(6, dimension = "2d_array")]
            pub mat_rilievo: Handle<Image>,
            #[texture(7)]
            pub rumore: Handle<Image>,
            #[texture(15, dimension = "2d_array")]
            pub luci: Handle<Image>,
            $($(#[$a])* pub $campo: $tipo),*
        }
        impl $nome {
            #[allow(clippy::new_without_default)]
            pub fn nuovo(c: &$crate::comune::Comune $(, $campo: $tipo)*) -> Self {
                Self {
                    ambiente: c.ambiente.clone(),
                    cielo: c.cielo.clone(),
                    nuvole: c.nuvole.clone(),
                    vicina: c.vicina.clone(),
                    lontana: c.lontana.clone(),
                    mat_colore: c.mat_colore.clone(),
                    mat_rilievo: c.mat_rilievo.clone(),
                    rumore: c.rumore.clone(),
                    luci: c.luci.clone(),
                    $($campo),*
                }
            }
        }
    };
}

/// Un pezzo di immagine da scrivere sulla scheda video al prossimo fotogramma.
pub struct Scrittura {
    pub immagine: AssetId<Image>,
    pub strato: u32,
    pub livello: u32,
    pub colonna: u32,
    pub riga: u32,
    pub larghezza: u32,
    pub righe: u32,
    /// Byte per riga (di blocchi, se il formato è compresso).
    pub byte_per_riga: u32,
    /// Lato di un blocco: 1 per i formati normali, 4 per quelli compressi.
    pub blocco: u32,
    pub dati: Vec<u8>,
}

/// Scritture in attesa. Grandi aggiornamenti si dividono in fette, così nessun fotogramma ne paga troppi.
#[derive(Resource, Default)]
pub struct CodaScritture(pub Mutex<std::collections::VecDeque<Scrittura>>);

impl CodaScritture {
    pub fn metti(&self, s: Scrittura) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_back(s);
    }
    /// Passa davanti a tutte (il cielo: deve arrivare insieme alla sua esposizione) e sostituisce quella uguale non ancora
    /// partita.
    pub fn metti_davanti(&self, s: Scrittura) {
        let mut c = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        c.retain(|v| (v.immagine, v.strato, v.livello) != (s.immagine, s.strato, s.livello));
        c.push_front(s);
    }
    pub fn vuota(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
    }
}

/// Byte al massimo per fotogramma verso la scheda video (la guida non deve sentirlo).
#[derive(Resource, Clone, Copy)]
pub struct BytePerFotogramma(pub usize);

impl Default for BytePerFotogramma {
    fn default() -> Self {
        Self(1_500_000)
    }
}

pub fn immagine_vuota(
    l: usize,
    a: usize,
    strati: usize,
    formato: TextureFormat,
    ripeti: bool,
    usi: TextureUsages,
) -> Image {
    let mut i = Image::new_uninit(
        Extent3d {
            width: l as u32,
            height: a as u32,
            depth_or_array_layers: strati as u32,
        },
        TextureDimension::D2,
        formato,
        RenderAssetUsages::RENDER_WORLD,
    );
    i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | usi;
    i.sampler = campionatore(ripeti, 1);
    if strati > 1 {
        i.texture_view_descriptor = Some(bevy::render::render_resource::TextureViewDescriptor {
            dimension: Some(bevy::render::render_resource::TextureViewDimension::D2Array),
            ..default()
        });
    }
    i
}

pub fn campionatore(ripeti: bool, anisotropia: u16) -> ImageSampler {
    let m = if ripeti {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: m,
        address_mode_v: m,
        address_mode_w: m,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: anisotropia,
        ..default()
    })
}

/// Rumore liscio e ripetibile a 4 canali (R largo, G medio, B fine, A celle), 256 x 256 con livelli.
fn crea_rumore() -> Image {
    const N: usize = 256;
    let caso = |x: usize, y: usize, s: u32| -> f32 {
        let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ s;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let valore = |x: f32, y: f32, p: usize, s: u32| -> f32 {
        let (fx, fy) = (x * p as f32 / N as f32, y * p as f32 / N as f32);
        let (ix, iy) = (fx as usize, fy as usize);
        let sm = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (tx, ty) = (sm(fx.fract()), sm(fy.fract()));
        let c = |a: usize, b: usize| caso((ix + a) % p, (iy + b) % p, s);
        let a = c(0, 0) + (c(1, 0) - c(0, 0)) * tx;
        let b = c(0, 1) + (c(1, 1) - c(0, 1)) * tx;
        a + (b - a) * ty
    };
    let frattale = |x: f32, y: f32, p0: usize, giri: usize, s: u32| -> f32 {
        let (mut somma, mut peso, mut a) = (0.0, 0.0, 1.0);
        for g in 0..giri {
            somma += valore(x, y, p0 << g, s + g as u32 * 77) * a;
            peso += a;
            a *= 0.55;
        }
        // più contrasto: il frattale si addensa a metà
        ((somma / peso - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0)
    };
    let celle = |x: f32, y: f32| -> f32 {
        let p = 16i32;
        let (fx, fy) = (x * p as f32 / N as f32, y * p as f32 / N as f32);
        let mut d: f32 = 9.0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (cx, cy) = (fx.floor() as i32 + dx, fy.floor() as i32 + dy);
                let (ux, uy) = (cx.rem_euclid(p) as usize, cy.rem_euclid(p) as usize);
                let px = cx as f32 + caso(ux, uy, 9);
                let py = cy as f32 + caso(ux, uy, 10);
                d = d.min(((px - fx).powi(2) + (py - fy).powi(2)).sqrt());
            }
        }
        d.min(1.0)
    };
    let mut base: Vec<[f32; 4]> = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            let (x, y) = (x as f32, y as f32);
            base.push([
                frattale(x, y, 4, 5, 1),
                frattale(x, y, 16, 4, 2),
                frattale(x, y, 64, 2, 3),
                celle(x, y),
            ]);
        }
    }
    let mut dati = Vec::new();
    let mut lato = N;
    while lato >= 1 {
        for p in &base {
            for c in p {
                dati.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        if lato == 1 {
            break;
        }
        let meta = lato / 2;
        let mut giu = Vec::with_capacity(meta * meta);
        for y in 0..meta {
            for x in 0..meta {
                let mut m = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let q = base[(y * 2 + dy) * lato + x * 2 + dx];
                    for k in 0..4 {
                        m[k] += q[k] / 4.0;
                    }
                }
                giu.push(m);
            }
        }
        base = giu;
        lato = meta;
    }
    let mut i = immagine_vuota(
        N,
        N,
        1,
        TextureFormat::Rgba8Unorm,
        true,
        TextureUsages::empty(),
    );
    i.texture_descriptor.mip_level_count = 9;
    i.data = Some(dati);
    i
}

/// Lo stesso rumore degli shader (`rumore4_livello(uv, 0)`) dalla parte del processore: chi mette l'erba deve sapere dove
/// il terreno mostra terra nuda.
pub fn rumore_qui(u: f64, v: f64) -> [f32; 4] {
    static TABELLA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    const N: i64 = 256;
    let t = TABELLA.get_or_init(|| crea_rumore().data.unwrap_or_default());
    let (x, y) = (u * N as f64 - 0.5, v * N as f64 - 0.5);
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
    let q = |a: i64, b: i64, k: usize| {
        let p = (b.rem_euclid(N) * N + a.rem_euclid(N)) as usize * 4 + k;
        t.get(p).copied().unwrap_or(128) as f32 / 255.0
    };
    std::array::from_fn(|k| {
        let a = q(i, j, k) * (1.0 - fx) + q(i + 1, j, k) * fx;
        let b = q(i, j + 1, k) * (1.0 - fx) + q(i + 1, j + 1, k) * fx;
        a * (1.0 - fy) + b * fy
    })
}

/// Rumore a celle e liscio in tre dimensioni (64 punti per lato, si ripete): R cavolfiore largo, G fine.
fn crea_rumore3() -> Image {
    const N: usize = 64;
    let caso = |x: i32, y: i32, z: i32, p: i32, s: u32| -> f32 {
        let q = |v: i32| v.rem_euclid(p) as u32;
        let mut h = q(x).wrapping_mul(374_761_393)
            ^ q(y).wrapping_mul(668_265_263)
            ^ q(z).wrapping_mul(2_147_483_647)
            ^ s.wrapping_mul(1_013_904_223);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let celle = |v: Vec3, p: i32, s: u32| -> f32 {
        let q = v * p as f32;
        let b = q.floor();
        let mut d: f32 = 9.0;
        for k in 0..27 {
            let c = b + Vec3::new(
                (k % 3 - 1) as f32,
                (k / 3 % 3 - 1) as f32,
                (k / 9 - 1) as f32,
            );
            let (x, y, z) = (c.x as i32, c.y as i32, c.z as i32);
            let punto = c + Vec3::new(
                caso(x, y, z, p, s),
                caso(x, y, z, p, s + 1),
                caso(x, y, z, p, s + 2),
            );
            d = d.min(punto.distance_squared(q));
        }
        1.0 - d.sqrt().min(1.0)
    };
    use rayon::prelude::*;
    let mut dati = vec![0u8; N * N * N * 2];
    dati.par_chunks_mut(2).enumerate().for_each(|(i, o)| {
        let v = Vec3::new((i % N) as f32, (i / N % N) as f32, (i / N / N) as f32) / N as f32;
        let a = celle(v, 4, 1) * 0.55 + celle(v, 8, 11) * 0.3 + celle(v, 16, 21) * 0.15;
        let b = celle(v, 8, 31) * 0.6 + celle(v, 16, 41) * 0.4;
        o[0] = (a.clamp(0.0, 1.0) * 255.0) as u8;
        o[1] = (b.clamp(0.0, 1.0) * 255.0) as u8;
    });
    let mut i = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: N as u32,
        },
        TextureDimension::D3,
        dati,
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    i.sampler = campionatore(true, 1);
    i
}

fn prepara_comune(
    mut commands: Commands,
    mut immagini: ResMut<Assets<Image>>,
    mut tamponi: ResMut<Assets<ShaderBuffer>>,
    materiali: Option<Res<crate::libreria::ImmaginiMateriali>>,
) {
    let mezzo = TextureFormat::Rgba16Float;
    let usi = TextureUsages::empty();
    let (mat_colore, mat_rilievo) = match materiali {
        Some(m) => (m.colore.clone(), m.rilievo.clone()),
        None => {
            let (c, r) = crate::libreria::materiali_grezzi();
            (immagini.add(c), immagini.add(r))
        }
    };
    commands.insert_resource(Comune {
        ambiente: tamponi.add(ShaderBuffer::new(
            vec![AmbienteGpu::default()],
            RenderAssetUsages::RENDER_WORLD,
        )),
        cielo: immagini.add(immagine_vuota(CIELO_L, CIELO_A, 1, mezzo, true, usi)),
        nuvole: immagini.add({
            let mut i = immagine_vuota(
                LATO_CUPOLA as usize,
                LATO_CUPOLA as usize,
                1,
                mezzo,
                false,
                TextureUsages::STORAGE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            );
            i.texture_descriptor.mip_level_count = crate::nuvole::LIVELLI_CUPOLA;
            i
        }),
        vicina: immagini.add(immagine_vuota(LATO_MAPPA, LATO_MAPPA, 2, mezzo, false, usi)),
        lontana: immagini.add(immagine_vuota(LATO_MAPPA, LATO_MAPPA, 1, mezzo, false, usi)),
        mat_colore,
        mat_rilievo,
        rumore: immagini.add(crea_rumore()),
        rumore3: immagini.add(crea_rumore3()),
        luci: immagini.add(immagine_vuota(
            LATO_MAPPA,
            LATO_MAPPA,
            2,
            TextureFormat::Rgba8Unorm,
            false,
            usi,
        )),
    });
    commands.insert_resource(AmbienteGpu::default());
}

/// Tabelle nuove del cielo → coda di scrittura.
fn aggiorna_ambiente(
    tempo: Res<Time>,
    mut amb: ResMut<Ambiente>,
    mut volta: ResMut<Volta>,
    mut gpu: ResMut<AmbienteGpu>,
    comune: Res<Comune>,
    coda: Res<CodaScritture>,
    regole: Res<crate::regole::Regole>,
    mut ultima: Local<u32>,
    mut fotogramma: Local<u32>,
) {
    amb.avanza(tempo.delta_secs().min(0.1));
    volta.aggiorna(&amb);
    let Some(pronto) = &volta.pronto else { return };
    if *ultima != volta.versione {
        *ultima = volta.versione;
        let mut dati = Vec::with_capacity(CIELO_L * CIELO_A * 8);
        for c in &pronto.tabella {
            for v in [c.x, c.y, c.z, 1.0] {
                dati.extend_from_slice(&f16::from_f32(v.min(60000.0)).to_le_bytes());
            }
        }
        coda.metti_davanti(Scrittura {
            immagine: comune.cielo.id(),
            strato: 0,
            livello: 0,
            colonna: 0,
            riga: 0,
            larghezza: CIELO_L as u32,
            righe: CIELO_A as u32,
            byte_per_riga: CIELO_L as u32 * 8,
            blocco: 1,
            dati,
        });
    }
    *fotogramma = (*fotogramma + 1) % 4096;
    gpu.sh[6].w = *fotogramma as f32;
    gpu.regole = regole.per_shader();
    componi(&amb, pronto, &mut gpu);
    gpu.luogo.z = if regole.ombre_monti { 0.0 } else { 1.0 };
}

#[derive(Resource)]
struct PerRender {
    gpu: AmbienteGpu,
    tampone: AssetId<ShaderBuffer>,
    scritture: Mutex<Vec<Scrittura>>,
}

fn estrai(
    mut commands: Commands,
    gpu: Extract<Res<AmbienteGpu>>,
    comune: Extract<Option<Res<Comune>>>,
    coda: Extract<Res<CodaScritture>>,
    limite: Extract<Res<BytePerFotogramma>>,
    in_attesa: Option<Res<PerRender>>,
) {
    let Some(comune) = comune.as_ref() else {
        return;
    };
    // le scritture non ancora riuscite (texture non pronta) restano in testa
    let mut scritture = in_attesa
        .map(|p| {
            std::mem::take(
                &mut *p
                    .scritture
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            )
        })
        .unwrap_or_default();
    let mut byte: usize = scritture.iter().map(|s| s.dati.len()).sum();
    let mut c = coda
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while byte < limite.0 {
        let Some(s) = c.pop_front() else { break };
        byte += s.dati.len();
        scritture.push(s);
    }
    commands.insert_resource(PerRender {
        gpu: **gpu,
        tampone: comune.ambiente.id(),
        scritture: Mutex::new(scritture),
    });
}

fn scrivi(
    per: Option<Res<PerRender>>,
    coda: Res<RenderQueue>,
    tamponi: Res<RenderAssets<GpuShaderBuffer>>,
    immagini: Res<RenderAssets<GpuImage>>,
) {
    let Some(per) = per else { return };
    if let Some(t) = tamponi.get(per.tampone) {
        coda.write_buffer(&t.buffer, 0, bytemuck::bytes_of(&per.gpu));
    }
    let mut lista = per
        .scritture
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    lista.retain(|s| {
        let Some(img) = immagini.get(s.immagine) else {
            return true;
        };
        coda.write_texture(
            TexelCopyTextureInfo {
                texture: &img.texture,
                mip_level: s.livello,
                origin: Origin3d {
                    x: s.colonna,
                    y: s.riga,
                    z: s.strato,
                },
                aspect: TextureAspect::All,
            },
            &s.dati,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(s.byte_per_riga),
                rows_per_image: Some(s.righe / s.blocco),
            },
            Extent3d {
                width: s.larghezza,
                height: s.righe,
                depth_or_array_layers: 1,
            },
        );
        false
    });
}

/// Quanti programmi della scheda video si stanno ancora compilando (caricamento e fotografie aspettano che sia 0).
#[derive(Resource, Clone, Default)]
pub struct InCompilazione(
    std::sync::Arc<(
        std::sync::atomic::AtomicUsize,
        std::sync::atomic::AtomicBool,
    )>,
);

impl InCompilazione {
    pub fn quanti(&self) -> usize {
        self.0.0.load(std::sync::atomic::Ordering::Relaxed)
    }
    /// Qualche programma non si può compilare: aspettare sarebbe inutile.
    pub fn rotti(&self) -> bool {
        self.0.1.load(std::sync::atomic::Ordering::Relaxed)
    }
}

fn conta_compilazioni(
    cache: Res<bevy::render::render_resource::PipelineCache>,
    n: Res<InCompilazione>,
) {
    use bevy::render::render_resource::CachedPipelineState;
    use bevy::shader::ShaderCacheError;
    let ordine = std::sync::atomic::Ordering::Relaxed;
    n.0.0.store(cache.waiting_pipelines().count(), ordine);
    let rotto = cache.pipelines().any(|p| {
        matches!(&p.state, CachedPipelineState::Err(e) if !matches!(e, ShaderCacheError::ShaderNotLoaded(_) | ShaderCacheError::ShaderImportNotYetAvailable))
    });
    n.0.1.store(rotto, ordine);
}

/// L'insieme dei sistemi che calcolano l'ambiente: chi sposta la telecamera sta prima, chi disegna dopo.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct AggiornaAmbiente;

pub struct ComunePlugin;

impl Plugin for ComunePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "mondo.wesl");
        crate::shader!(app, libreria "luce.wesl");
        let compilazione = InCompilazione::default();
        app.insert_resource(compilazione.clone())
            .init_resource::<Ambiente>()
            .init_resource::<Volta>()
            .init_resource::<crate::regole::Regole>()
            .init_resource::<CodaScritture>()
            .init_resource::<BytePerFotogramma>()
            .init_resource::<AmbienteGpu>()
            .add_systems(PreStartup, prepara_comune)
            .add_systems(PostUpdate, aggiorna_ambiente.in_set(AggiornaAmbiente));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(compilazione)
                .add_systems(Render, conta_compilazioni.in_set(RenderSystems::Cleanup))
                .add_systems(ExtractSchedule, estrai)
                .add_systems(Render, scrivi.in_set(RenderSystems::PrepareResources));
        }
    }
}
