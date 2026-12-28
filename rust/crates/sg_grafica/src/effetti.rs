//! Pioggia, neve, fumo, spruzzi, scintille e segni di gomma.
//!
//! Tre disegni in tutto, uno per genere: le forme sono sempre le stesse e chi le muove è lo shader. La pioggia non passa
//! mai dal processore; le particelle (512 al massimo) e i segni si scrivono in un tampone solo quando cambiano.

use crate::ambiente::Ambiente;
use crate::comune::{AggiornaAmbiente, Comune};
use crate::materiale_mondo;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::DVec3;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    BlendComponent, BlendFactor, BlendOperation, RenderPipelineDescriptor,
    SpecializedMeshPipelineError,
};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::shader::ShaderRef;
use bytemuck::{Pod, Zeroable};

/// Particelle vive al massimo.
pub const PARTICELLE: usize = 512;
/// Segni di gomma ricordati: a 30 cm l'uno sono circa 900 m di riga.
pub const SEGNI: usize = 3000;
/// Gocce o fiocchi disegnati al massimo.
const GOCCE: usize = 9000;

macro_rules! senza_ombra {
    ($nome:ident, $file:literal, $spinta:expr) => {
        impl Material for $nome {
            fn vertex_shader() -> ShaderRef {
                concat!("embedded://sg_grafica/shaders/", $file).into()
            }
            fn fragment_shader() -> ShaderRef {
                concat!("embedded://sg_grafica/shaders/", $file).into()
            }
            fn alpha_mode(&self) -> AlphaMode {
                AlphaMode::Blend
            }
            fn depth_bias(&self) -> f32 {
                $spinta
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
                forma: &MeshVertexBufferLayoutRef,
                _: MaterialPipelineKey<Self>,
            ) -> Result<(), SpecializedMeshPipelineError> {
                descrizione.vertex.buffers = vec![
                    forma
                        .0
                        .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
                ];
                descrizione.primitive.cull_mode = None;
                // nell'alfa dell'immagine resta scritto quanto si è coperto il fondo: l'upscaling temporale lì si fida
                // meno dei fotogrammi passati, se no gocce e fumo sparirebbero nella media
                if let Some(Some(t)) = descrizione
                    .fragment
                    .as_mut()
                    .and_then(|f| f.targets.first_mut())
                    && let Some(b) = &mut t.blend
                {
                    b.alpha = BlendComponent {
                        src_factor: BlendFactor::Zero,
                        dst_factor: BlendFactor::OneMinusSrcAlpha,
                        operation: BlendOperation::Add,
                    };
                }
                Ok(())
            }
        }
    };
}

materiale_mondo! {
    /// Gocce e fiocchi attorno alla telecamera.
    MaterialeCaduta {
        #[storage(10, read_only)]
        effetti: Handle<ShaderBuffer>,
    }
}
senza_ombra!(MaterialeCaduta, "caduta.wesl", 0.0);

materiale_mondo! {
    /// Fumo, polvere, spruzzi, scintille, fiamme.
    MaterialeParticelle {
        #[storage(10, read_only)]
        effetti: Handle<ShaderBuffer>,
    }
}
senza_ombra!(MaterialeParticelle, "particelle.wesl", 0.0);

materiale_mondo! {
    /// Strisce nere lasciate dalle gomme (solchi, se c'è la neve).
    MaterialeSegni {
        #[storage(10, read_only)]
        segni: Handle<ShaderBuffer>,
    }
}
senza_ombra!(MaterialeSegni, "segni.wesl", 40.0);

/// Che cos'è una particella: cambia forma e modo di prendere la luce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genere {
    /// Sbuffo morbido (fumo, polvere, neve sollevata).
    Sbuffo = 0,
    /// Goccioline d'acqua sollevate dalle ruote.
    Spruzzo = 1,
    /// Punto luminoso allungato dal movimento.
    Scintilla = 2,
    /// Lingua di fuoco allo scarico.
    Fiamma = 3,
    /// Zolla, sasso, scheggia: un puntino opaco che cade.
    Scheggia = 4,
}

#[derive(Clone, Copy, Debug)]
pub struct Particella {
    pub genere: Genere,
    pub posto: DVec3,
    pub velocita: Vec3,
    /// Raggio alla nascita e alla fine, m.
    pub raggio: [f32; 2],
    /// Secondi di vita.
    pub vita: f32,
    pub colore: Vec3,
    pub alfa: f32,
    /// Quanto cade (1 = come un sasso, negativo = sale).
    pub peso: f32,
    /// Quanto la ferma l'aria, 1/s.
    pub freno: f32,
    /// Luce propria, cd/m².
    pub luce: f32,
}

#[derive(Clone, Copy)]
struct Viva {
    p: Particella,
    eta: f32,
    giro: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ParticellaGpu {
    posto: Vec4,
    colore: Vec4,
    /// Genere, giro, età 0-1, luce propria.
    altro: Vec4,
    velocita: Vec4,
}

/// Le particelle vive. `nasci` si può chiamare da qualunque sistema prima di `PostUpdate`.
#[derive(Resource, Default)]
pub struct Particelle {
    vive: Vec<Viva>,
    seme: u32,
    /// Velocità della telecamera (m/s): la pioggia si inclina guidando.
    pub velocita_occhio: Vec3,
    prima: Option<DVec3>,
}

impl Particelle {
    pub fn nasci(&mut self, p: Particella) {
        self.seme = self
            .seme
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let giro = (self.seme >> 8) as f32 / 16_777_216.0 * std::f32::consts::TAU;
        let v = Viva { p, eta: 0.0, giro };
        if self.vive.len() < PARTICELLE {
            self.vive.push(v);
        } else if let Some(i) = (0..self.vive.len()).max_by(|a, b| {
            (self.vive[*a].eta / self.vive[*a].p.vita)
                .total_cmp(&(self.vive[*b].eta / self.vive[*b].p.vita))
        }) {
            // tutto pieno: se ne va la più vecchia, che si vede meno
            self.vive[i] = v;
        }
    }
    pub fn quante(&self) -> usize {
        self.vive.len()
    }
    pub fn svuota(&mut self) {
        self.vive.clear();
    }

    fn avanza(&mut self, dt: f32, vento: Vec3) {
        for v in &mut self.vive {
            v.eta += dt;
            let p = &mut v.p;
            let k = (-p.freno * dt).exp();
            // l'aria trascina la particella verso la velocità del vento
            p.velocita = vento + (p.velocita - vento) * k;
            p.velocita.y -= 9.81 * p.peso * dt;
            p.posto += (p.velocita * dt).as_dvec3();
        }
        self.vive.retain(|v| v.eta < v.p.vita);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SegnoGpu {
    /// Centro rispetto alla base, angolo.
    posto: Vec4,
    /// Normale del suolo, forza 0-1.
    normale: Vec4,
}

/// Anello dei segni di gomma.
#[derive(Resource)]
pub struct Segni {
    lista: Vec<SegnoGpu>,
    prossimo: usize,
    base: DVec3,
    versione: u32,
}

impl Default for Segni {
    fn default() -> Self {
        Self {
            lista: vec![SegnoGpu::zeroed(); SEGNI],
            prossimo: 0,
            base: DVec3::ZERO,
            versione: 1,
        }
    }
}

impl Segni {
    pub fn aggiungi(&mut self, posto: DVec3, angolo: f32, normale: Vec3, forza: f32) {
        if posto.distance(self.base) > 6000.0 {
            // si è andati lontano: si riparte da una base vicina, i segni vecchi non si vedono più comunque
            self.svuota();
            self.base = posto.round();
        }
        self.lista[self.prossimo] = SegnoGpu {
            posto: (posto - self.base).as_vec3().extend(angolo),
            normale: normale.extend(forza),
        };
        self.prossimo = (self.prossimo + 1) % SEGNI;
        self.versione += 1;
    }
    pub fn svuota(&mut self) {
        self.lista.fill(SegnoGpu::zeroed());
        self.prossimo = 0;
        self.versione += 1;
    }
}

/// Cosa disegnare (profili di qualità).
#[derive(Resource, Clone, Copy, Debug)]
pub struct EffettiAccesi {
    pub particelle: bool,
    /// Frazione delle gocce e dei fiocchi (0-1).
    pub caduta: f32,
    pub segni: bool,
}

impl Default for EffettiAccesi {
    fn default() -> Self {
        Self {
            particelle: true,
            caduta: 1.0,
            segni: true,
        }
    }
}

#[derive(Resource, Clone)]
struct Tamponi {
    effetti: Handle<ShaderBuffer>,
    segni: Handle<ShaderBuffer>,
}

#[derive(Component)]
enum Disegno {
    Caduta,
    Particelle,
    Segni,
}

/// `n` quadratini: nella posizione del vertice ci sono il numero del quadratino e quello dell'angolo.
fn quadratini(n: usize) -> Mesh {
    let mut p = Vec::with_capacity(n * 4);
    let mut i = Vec::with_capacity(n * 6);
    for k in 0..n as u32 {
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            p.push([k as f32, a, b]);
        }
        let b = k * 4;
        i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_indices(Indices::U32(i))
}

const TESTATA: usize = 32;

fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mut forme: ResMut<Assets<Mesh>>,
    mut tamponi: ResMut<Assets<ShaderBuffer>>,
    mut cadute: ResMut<Assets<MaterialeCaduta>>,
    mut particelle: ResMut<Assets<MaterialeParticelle>>,
    mut segni: ResMut<Assets<MaterialeSegni>>,
) {
    let vuoto = |n: usize| ShaderBuffer::new(vec![0f32; n / 4], RenderAssetUsages::RENDER_WORLD);
    let t = Tamponi {
        effetti: tamponi.add(vuoto(TESTATA + PARTICELLE * size_of::<ParticellaGpu>())),
        segni: tamponi.add(vuoto(TESTATA + SEGNI * size_of::<SegnoGpu>())),
    };
    let comuni = || {
        (
            Visibility::Hidden,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        )
    };
    commands.spawn((
        Name::new("pioggia e neve"),
        Disegno::Caduta,
        Mesh3d(forme.add(quadratini(GOCCE))),
        MeshMaterial3d(cadute.add(MaterialeCaduta::nuovo(&comune, t.effetti.clone()))),
        comuni(),
    ));
    commands.spawn((
        Name::new("particelle"),
        Disegno::Particelle,
        Mesh3d(forme.add(quadratini(PARTICELLE))),
        MeshMaterial3d(particelle.add(MaterialeParticelle::nuovo(&comune, t.effetti.clone()))),
        comuni(),
    ));
    commands.spawn((
        Name::new("segni di gomma"),
        Disegno::Segni,
        Mesh3d(forme.add(quadratini(SEGNI))),
        MeshMaterial3d(segni.add(MaterialeSegni::nuovo(&comune, t.segni.clone()))),
        comuni(),
    ));
    commands.insert_resource(t);
}

/// Posizione vera della telecamera: la scrive chi la muove.
#[derive(Resource, Default, Clone, Copy)]
pub struct OcchioVero(pub DVec3);

#[derive(Resource, Default)]
struct DaScrivere {
    effetti: Vec<u8>,
    segni: Vec<u8>,
    segni_fatti: u32,
}

fn avanza(
    tempo: Res<Time>,
    amb: Res<Ambiente>,
    gpu: Res<crate::ambiente::AmbienteGpu>,
    occhio: Res<OcchioVero>,
    accesi: Res<EffettiAccesi>,
    mut part: ResMut<Particelle>,
    segni: Res<Segni>,
    mut esce: ResMut<DaScrivere>,
    mut disegni: Query<(&Disegno, &mut Visibility)>,
    mut cera_qualcosa: Local<bool>,
) {
    let dt = tempo.delta_secs().min(0.05);
    let vento = Vec3::new(1.6, 0.0, 0.7) * amb.vento;
    part.avanza(dt, vento);
    if let (Some(prima), true) = (part.prima, dt > 1e-4) {
        let v = (occhio.0 - prima).as_vec3() / dt;
        // un salto della telecamera non è velocità
        let v = if v.length() > 120.0 { Vec3::ZERO } else { v };
        let k = 1.0 - (-dt * 12.0).exp();
        let vecchia = part.velocita_occhio;
        part.velocita_occhio = vecchia + (v - vecchia) * k;
    }
    part.prima = Some(occhio.0);
    let cade = amb.pioggia.max(amb.neve) > 0.01 && accesi.caduta > 0.0;
    let vive = accesi.particelle && !part.vive.is_empty();
    for (d, mut v) in &mut disegni {
        let si = match d {
            Disegno::Caduta => cade,
            Disegno::Particelle => vive,
            Disegno::Segni => accesi.segni && segni.versione > 1,
        };
        v.set_if_neq(if si {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    let origine = gpu.origine.truncate().as_dvec3();
    let t = |a: Vec4, b: Vec4| [a, b].map(|v| v.to_array());
    if cade || vive || *cera_qualcosa {
        *cera_qualcosa = cade || vive;
        esce.effetti.clear();
        let testa = t(
            part.velocita_occhio.extend(accesi.caduta),
            Vec4::new(part.vive.len() as f32, vento.x, vento.z, GOCCE as f32),
        );
        esce.effetti.extend_from_slice(bytemuck::cast_slice(&testa));
        // dal fondo verso la telecamera: si coprono nell'ordine giusto
        let mut ordine: Vec<(f32, usize)> = part
            .vive
            .iter()
            .enumerate()
            .map(|(i, v)| (v.p.posto.distance_squared(occhio.0) as f32, i))
            .collect();
        ordine.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i) in ordine {
            let v = &part.vive[i];
            let e = v.eta / v.p.vita;
            let raggio =
                v.p.raggio[0] + (v.p.raggio[1] - v.p.raggio[0]) * (1.0 - (1.0 - e) * (1.0 - e));
            let g = ParticellaGpu {
                posto: (v.p.posto - origine).as_vec3().extend(raggio),
                colore: v.p.colore.extend(v.p.alfa),
                altro: Vec4::new(v.p.genere as u32 as f32, v.giro, e, v.p.luce),
                velocita: v.p.velocita.extend(0.0),
            };
            esce.effetti.extend_from_slice(bytemuck::bytes_of(&g));
        }
    }
    // la testata dei segni cambia quando l'origine del disegno salta: si riscrive sempre, i segni solo se nuovi
    let testa = t(
        (segni.base - origine)
            .as_vec3()
            .extend(segni.prossimo as f32),
        Vec4::ZERO,
    );
    esce.segni.clear();
    esce.segni.extend_from_slice(bytemuck::cast_slice(&testa));
    if esce.segni_fatti != segni.versione {
        esce.segni_fatti = segni.versione;
        esce.segni
            .extend_from_slice(bytemuck::cast_slice(&segni.lista));
    }
}

#[derive(Resource)]
struct PerRender {
    tamponi: [(AssetId<ShaderBuffer>, Vec<u8>); 2],
}

fn estrai(
    mut commands: Commands,
    tamponi: Extract<Option<Res<Tamponi>>>,
    dati: Extract<Res<DaScrivere>>,
) {
    let Some(t) = tamponi.as_ref() else { return };
    commands.insert_resource(PerRender {
        tamponi: [
            (t.effetti.id(), dati.effetti.clone()),
            (t.segni.id(), dati.segni.clone()),
        ],
    });
}

fn scrivi(
    per: Option<Res<PerRender>>,
    coda: Res<RenderQueue>,
    tamponi: Res<RenderAssets<GpuShaderBuffer>>,
) {
    let Some(per) = per else { return };
    for (id, dati) in &per.tamponi {
        if let (Some(t), false) = (tamponi.get(*id), dati.is_empty()) {
            coda.write_buffer(&t.buffer, 0, dati);
        }
    }
}

pub struct EffettiPlugin;

impl Plugin for EffettiPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, "caduta.wesl");
        crate::shader!(app, "particelle.wesl");
        crate::shader!(app, "segni.wesl");
        app.add_plugins((
            MaterialPlugin::<MaterialeCaduta>::default(),
            MaterialPlugin::<MaterialeParticelle>::default(),
            MaterialPlugin::<MaterialeSegni>::default(),
        ))
        .init_resource::<Particelle>()
        .init_resource::<Segni>()
        .init_resource::<EffettiAccesi>()
        .init_resource::<OcchioVero>()
        .init_resource::<DaScrivere>()
        .add_systems(Startup, prepara)
        .add_systems(PostUpdate, avanza.after(AggiornaAmbiente));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(ExtractSchedule, estrai)
                .add_systems(Render, scrivi.in_set(RenderSystems::PrepareResources));
        }
    }
}
