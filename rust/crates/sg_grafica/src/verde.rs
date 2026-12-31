//! Disegno della vegetazione, tutto guidato dalla scheda video.
//!
//! Il processore mette in un tampone solo dove stanno le piante (16 byte l'una, a blocchi di 64) quando un pezzo di mondo
//! arriva o se ne va. A ogni fotogramma sceglie i blocchi inquadrati; poi un programma (`scarta.wesl`) guarda pianta per
//! pianta: scarta quelle fuori vista, sceglie il livello di dettaglio e riempie i disegni indiretti, uno per forma.
//! I disegni si agganciano alle fasi di Bevy (profondità, ombre, colore), quindi non ci sono passaggi in più.

use crate::ambiente::{Ambiente, AmbienteGpu};
use crate::comune::{Comune, campionatore, immagine_vuota};
use crate::materiale_mondo;
use crate::materiali::{MappeSuolo, Materiali};
use crate::regole::Regole;
use bevy::asset::AssetId;
use bevy::core_pipeline::core_3d::{
    CORE_3D_DEPTH_FORMAT, Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey,
};
use bevy::core_pipeline::prepass::{
    MOTION_VECTOR_PREPASS_FORMAT, MotionVectorPrepass, Opaque3dPrepass,
    OpaqueNoLightmap3dBatchSetKey, OpaqueNoLightmap3dBinKey,
};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::ecs::query::ROQueryItem;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::math::DVec3;
use bevy::mesh::{MeshVertexBufferLayouts, VertexBufferLayout};
use bevy::pbr::{
    LightEntity, MeshPipeline, MeshPipelineKey, PrepassPipeline, SetMeshViewBindGroup,
    SetMeshViewBindingArrayBindGroup, SetPrepassViewBindGroup, SetPrepassViewEmptyBindGroup,
    Shadow, ShadowBatchSetKey, ShadowBinKey, ViewKeyCache,
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::mesh::allocator::MeshSlabs;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{
    AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
    RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{
    RenderContext, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::sync_world::MainEntity;
use bevy::render::texture::{FallbackImage, GpuImage};
use bevy::render::view::{ExtractedView, RetainedViewEntity};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bytemuck::{Pod, Zeroable};
use half::f16;
use rayon::prelude::*;
use sg_dati::formato::FileNatura;
use sg_forme::piante::erba::FILI;
use sg_forme::piante::rametti::Rametto;
use sg_forme::piante::{Specie, VERSIONE_PIANTE, Vertice, costruisci};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use wgpu::{PipelineStatisticsTypes, QuerySet, QuerySetDescriptor, QueryType};

/// Piante per blocco.
pub const PER_BLOCCO: usize = 64;
/// Blocchi in tutto: 28672 x 64 piante x 16 byte = 29 MB. Con 16384 i boschi delle valli, con tutte le regioni, non ci stavano.
const BLOCCHI: usize = 28_672;
/// Pezzi di mondo presenti insieme.
const PEZZI: usize = 4096;
/// Le posizioni di una pianta stanno in 16 + 16 bit su questo lato (m).
pub const LATO_PEZZO: f32 = 512.0;
/// Disegni possibili per famiglia: tre livelli di geometria e l'immagine lontana (nelle ombre: la forma che fa ombra).
const LIVELLI: usize = 4;
/// Forme di una famiglia: tre livelli, ombra vicina (con le foglie), ombra lontana (piena).
const FORME: usize = 5;

// ------------------------------------------------------------------------------------------------ parti pubbliche

/// Quanto verde si vede. Le distanze si moltiplicano, le densità diradano.
#[derive(Resource, Clone, Debug, ExtractResource, PartialEq)]
#[extract_app(RenderApp)]
pub struct QualitaVerde {
    /// Moltiplica le distanze dei livelli di dettaglio degli alberi (1 = Ultra portatile).
    pub dettaglio: f32,
    /// Fin dove si vedono i singoli alberi (m).
    pub alberi: f32,
    /// Fin dove si vedono le macchie di bosco (m).
    pub macchie: f32,
    /// Fin dove cresce l'erba (m) e quanta (0-1).
    pub erba: f32,
    pub densita_erba: f32,
    /// Fin dove gli alberi fanno ombra vera (m).
    pub ombre: f32,
}

impl Default for QualitaVerde {
    fn default() -> Self {
        Self {
            dettaglio: 1.0,
            alberi: 1900.0,
            macchie: 10_500.0,
            erba: 62.0,
            densita_erba: 1.0,
            ombre: 130.0,
        }
    }
}

impl QualitaVerde {
    /// Dalle regole del profilo scelto. Per le prove `SG_VERDE=ombre=0,erba=30` cambia i singoli valori.
    pub fn da_regole(r: &Regole) -> Self {
        let b = Self::default();
        let mut q = Self {
            dettaglio: r.alberi,
            alberi: b.alberi * r.alberi.clamp(0.7, 1.3),
            // i profili alti allungano il raggio e infittiscono, quelli bassi fanno l'opposto
            erba: b.erba * r.erba.sqrt(),
            densita_erba: r.erba.sqrt(),
            ombre: r.ombre_lontane.min(b.ombre * r.alberi.max(1.0)),
            ..b
        };
        let Ok(v) = std::env::var("SG_VERDE") else {
            return q;
        };
        for (chiave, valore) in v.split(',').filter_map(|p| p.split_once('=')) {
            let campo = match chiave {
                "dettaglio" => &mut q.dettaglio,
                "alberi" => &mut q.alberi,
                "macchie" => &mut q.macchie,
                "erba" => &mut q.erba,
                "densita_erba" => &mut q.densita_erba,
                "ombre" => &mut q.ombre,
                _ => continue,
            };
            *campo = valore.parse().unwrap_or(*campo);
        }
        q
    }
}

fn segui_regole(regole: Res<Regole>, mut q: ResMut<QualitaVerde>) {
    if regole.is_changed() {
        // solo se cambia davvero: la modalità foto cambia i campioni, non il verde
        q.set_if_neq(QualitaVerde::da_regole(&regole));
    }
}

/// Una pianta nel tampone: posizione dentro il pezzo, famiglia, misure.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
#[repr(C)]
pub struct Istanza {
    /// x e z in 16 bit su [`LATO_PEZZO`].
    xz: u32,
    y: f32,
    /// pezzo (12 bit) | famiglia (8) | tinta (6) | tono (6). Il pezzo lo mette [`Verde::metti`].
    a: u32,
    /// Piante: giro (8), scala (8), altezza (8), pendenza del tronco (8). Erba: pendenza x, z (8 + 8), altezza (8), giro (8).
    b: u32,
}

fn byte(x: f32) -> u32 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}

impl Istanza {
    fn posto(x: f32, z: f32) -> u32 {
        let q = |v: f32| ((v / LATO_PEZZO).clamp(0.0, 1.0) * 65535.0 + 0.5) as u32;
        q(x) | (q(z) << 16)
    }
    /// `giro` 0-1, `scala` e `alta` 0-2, `tinta` e `tono` 0-1, `pende` 0-1 (a caso).
    #[allow(clippy::too_many_arguments)]
    pub fn pianta(
        famiglia: u8,
        p: Vec3,
        giro: f32,
        scala: f32,
        alta: f32,
        tinta: f32,
        tono: f32,
        pende: f32,
    ) -> Self {
        Self {
            xz: Self::posto(p.x, p.z),
            y: p.y,
            a: ((famiglia as u32) << 12)
                | (((tinta.clamp(0.0, 1.0) * 63.0) as u32) << 20)
                | (((tono.clamp(0.0, 1.0) * 63.0) as u32) << 26),
            b: byte(giro)
                | (byte(scala * 0.5) << 8)
                | (byte(alta * 0.5) << 16)
                | (byte(pende) << 24),
        }
    }
    /// Zolla d'erba: `pendenza` = salita verso x e z (m/m, fino a 2), `alta` 0-2 rispetto alla sua altezza normale.
    pub fn zolla(
        famiglia: u8,
        p: Vec3,
        pendenza: Vec2,
        alta: f32,
        giro: u32,
        tinta: f32,
        tono: f32,
    ) -> Self {
        Self {
            b: byte(pendenza.x * 0.25 + 0.5)
                | (byte(pendenza.y * 0.25 + 0.5) << 8)
                | (byte(alta * 0.5) << 16)
                | ((giro & 7) << 24),
            ..Self::pianta(famiglia, p, 0.0, 0.0, 0.0, tinta, tono, 0.0)
        }
    }
    pub fn famiglia(&self) -> u8 {
        (self.a >> 12) as u8
    }
    /// Posizione (x, z) dentro il pezzo.
    pub fn dove(&self) -> Vec2 {
        let p = self.xyz();
        Vec2::new(p.x, p.z)
    }
    pub fn quota(&self) -> f32 {
        self.y
    }
    fn xyz(&self) -> Vec3 {
        let q = |v: u32| v as f32 / 65535.0 * LATO_PEZZO;
        Vec3::new(q(self.xz & 0xffff), self.y, q(self.xz >> 16))
    }
}

/// Ciò che il processore sa di un blocco: dove sta, quanto è grande, quante piante di ogni famiglia.
#[derive(Clone, Debug)]
struct Blocco {
    inizio: u32,
    quanti: u32,
    centro: Vec3,
    raggio: f32,
    famiglie: Vec<(u8, u16)>,
}

#[derive(Clone, Debug)]
struct Pezzo {
    angolo: DVec3,
    blocchi: Arc<Vec<Blocco>>,
}

/// Il verde presente nel mondo. Lo riempie `sg_mondo::verde`.
#[derive(Resource)]
pub struct Verde {
    pezzi: Vec<Option<Pezzo>>,
    pezzi_liberi: Vec<u16>,
    blocchi_liberi: Vec<u32>,
    scritture: Mutex<Vec<(u32, Vec<Istanza>)>>,
    elenco: Arc<Vec<Option<Pezzo>>>,
    cambiato: bool,
    /// Piante presenti in tutto.
    pub quante: usize,
}

impl Default for Verde {
    fn default() -> Self {
        Self {
            pezzi: vec![None; PEZZI],
            pezzi_liberi: (0..PEZZI as u16).rev().collect(),
            blocchi_liberi: (0..BLOCCHI as u32).rev().collect(),
            scritture: Mutex::new(Vec::new()),
            elenco: Arc::new(Vec::new()),
            cambiato: false,
            quante: 0,
        }
    }
}

/// Piante già divise in blocchi, pronte da consegnare: si prepara in secondo piano.
pub struct Mazzo {
    angolo: DVec3,
    blocchi: Vec<(Blocco, Vec<Istanza>)>,
}

impl Mazzo {
    /// `piante` va in ordine di vicinanza: ogni 64 formano un blocco che si scarta tutto insieme.
    pub fn nuovo(angolo: DVec3, piante: &[Istanza]) -> Self {
        let misure = Famiglia::tutte();
        let blocchi = piante
            .chunks(PER_BLOCCO)
            .map(|c| {
                let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
                let mut famiglie: Vec<(u8, u16)> = Vec::new();
                for i in c {
                    let p = i.xyz();
                    let f = i.famiglia();
                    let m = misure
                        .get(f as usize)
                        .map_or((8.0, 15.0), |f| (f.raggio, f.altezza));
                    let s = if misure.get(f as usize).is_some_and(|f| f.erba) {
                        1.0
                    } else {
                        ((i.b >> 8) & 255) as f32 / 127.5
                    };
                    let (r, h) = (m.0 * s, m.1 * s * 1.35);
                    min = min.min(p - Vec3::new(r, 0.5, r));
                    max = max.max(p + Vec3::new(r, h, r));
                    match famiglie.iter_mut().find(|q| q.0 == f) {
                        Some(q) => q.1 += 1,
                        None => famiglie.push((f, 1)),
                    }
                }
                let b = Blocco {
                    inizio: 0,
                    quanti: c.len() as u32,
                    centro: (min + max) * 0.5,
                    raggio: (max - min).length() * 0.5,
                    famiglie,
                };
                (b, c.to_vec())
            })
            .collect();
        Self { angolo, blocchi }
    }
    /// Famiglia e posizione vera di ogni pianta (per le prove).
    pub fn piante(&self) -> impl Iterator<Item = (u8, DVec3)> + '_ {
        self.blocchi
            .iter()
            .flat_map(|(_, v)| v)
            .map(|i| (i.famiglia(), self.angolo + i.xyz().as_dvec3()))
    }
    /// Come [`Mazzo::piante`], con l'altezza relativa delle zolle.
    pub fn zolle(&self) -> impl Iterator<Item = (u8, DVec3, f32)> + '_ {
        self.blocchi.iter().flat_map(|(_, v)| v).map(|i| {
            let alta = ((i.b >> 16) & 255) as f32 / 127.5;
            (i.famiglia(), self.angolo + i.xyz().as_dvec3(), alta)
        })
    }
    /// Quante piante di ogni famiglia.
    pub fn conta(&self) -> Vec<(u8, usize)> {
        let mut v: std::collections::BTreeMap<u8, usize> = Default::default();
        for (b, _) in &self.blocchi {
            for f in &b.famiglie {
                *v.entry(f.0).or_default() += f.1 as usize;
            }
        }
        v.into_iter().collect()
    }
    pub fn vuoto(&self) -> bool {
        self.blocchi.is_empty()
    }
}

impl Verde {
    /// Mette un mazzo nel mondo. `None` se non c'è più posto.
    pub fn metti(&mut self, m: Mazzo) -> Option<u16> {
        if m.blocchi.len() > self.blocchi_liberi.len() {
            return None;
        }
        let n = self.pezzi_liberi.pop()?;
        let mut coda = self
            .scritture
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut blocchi = Vec::with_capacity(m.blocchi.len());
        for (mut b, mut piante) in m.blocchi {
            let Some(posto) = self.blocchi_liberi.pop() else {
                break;
            };
            b.inizio = posto * PER_BLOCCO as u32;
            for i in &mut piante {
                i.a = (i.a & !0xfff) | n as u32;
            }
            self.quante += piante.len();
            coda.push((posto, piante));
            blocchi.push(b);
        }
        drop(coda);
        self.pezzi[n as usize] = Some(Pezzo {
            angolo: m.angolo,
            blocchi: Arc::new(blocchi),
        });
        self.cambiato = true;
        Some(n)
    }

    pub fn togli(&mut self, n: u16) {
        if let Some(p) = self.pezzi[n as usize].take() {
            for b in p.blocchi.iter() {
                self.blocchi_liberi.push(b.inizio / PER_BLOCCO as u32);
                self.quante -= b.quanti as usize;
            }
            self.pezzi_liberi.push(n);
            self.cambiato = true;
        }
    }
}

// ----------------------------------------------------------------------------------------------- famiglie e forme

/// Macchie di bosco lontane: numeri dopo quelli delle piante. Ordine di `strumenti/sg_natura`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Macchia {
    Castagneto = 0,
    Misto = 1,
    Faggeta = 2,
    Abetaia = 3,
    Lariceto = 4,
}
const MACCHIE: usize = 5;

/// Da questa cascata in poi le ombre usano forme piene.
const CASCATA_PIENA: usize = 2;

/// Una forma da disegnare: specie e variante.
#[derive(Clone, Copy, Debug)]
pub struct Famiglia {
    pub raggio: f32,
    pub altezza: f32,
    pub erba: bool,
}

impl Famiglia {
    /// Numero di famiglia di una variante.
    pub fn di(s: Specie, variante: usize) -> u8 {
        let prima: usize = Specie::TUTTE
            .iter()
            .take_while(|q| **q != s)
            .map(|q| q.varianti())
            .sum();
        (prima + variante.min(s.varianti() - 1)) as u8
    }
    pub fn macchia(m: Macchia) -> u8 {
        let n: usize = Specie::TUTTE.iter().map(|q| q.varianti()).sum();
        (n + m as usize) as u8
    }
    /// Misure di tutte le famiglie (si calcolano una volta sola).
    pub fn tutte() -> &'static [Famiglia] {
        &Piante::pronte().misure
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct VerticeGpu {
    /// x, y, z e quanto flette, in mezza precisione.
    p: [f16; 4],
    /// Normale e cielo visibile.
    n: [i8; 4],
    uv: [f16; 2],
    /// strato, genere, tono, fase.
    dati: [u8; 4],
}

impl VerticeGpu {
    fn da(v: &Vertice) -> Self {
        let h = f16::from_f32;
        let i = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
        Self {
            p: [h(v.p.x), h(v.p.y), h(v.p.z), h(v.flette)],
            n: [i(v.n.x), i(v.n.y), i(v.n.z), i(v.ao)],
            uv: [h(v.uv.x), h(v.uv.y)],
            dati: [v.strato, v.genere as u8, v.tono, v.fase],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Forma {
    primo: u32,
    indici: u32,
    base: i32,
}

/// Tutte le piante costruite: vertici e indici in due soli tamponi.
struct Piante {
    vertici: Vec<VerticeGpu>,
    indici: Vec<u32>,
    /// Per famiglia: i tre livelli e la forma che fa ombra.
    forme: Vec<[Forma; FORME]>,
    misure: Vec<Famiglia>,
    specie: Vec<Option<Specie>>,
    varianti: Vec<usize>,
    quadro: Forma,
}

impl Piante {
    fn pronte() -> &'static Piante {
        static P: std::sync::OnceLock<Piante> = std::sync::OnceLock::new();
        P.get_or_init(Self::costruisci)
    }
    fn costruisci() -> Self {
        let elenco: Vec<(Specie, usize)> = Specie::TUTTE
            .iter()
            .flat_map(|s| (0..s.varianti()).map(|v| (*s, v)))
            .collect();
        let fatte: Vec<_> = elenco.par_iter().map(|(s, v)| costruisci(*s, *v)).collect();
        let mut p = Piante {
            vertici: Vec::new(),
            indici: Vec::new(),
            forme: Vec::new(),
            misure: Vec::new(),
            specie: Vec::new(),
            varianti: Vec::new(),
            quadro: Forma::default(),
        };
        for ((s, v), f) in elenco.iter().zip(&fatte) {
            let mut forme = [Forma::default(); FORME];
            for (l, q) in f.livelli.iter().take(FORME).enumerate() {
                forme[l] = Forma {
                    primo: p.indici.len() as u32,
                    indici: q.indici.len() as u32,
                    base: p.vertici.len() as i32,
                };
                p.vertici.extend(q.vertici.iter().map(VerticeGpu::da));
                p.indici.extend(&q.indici);
            }
            if forme[3].indici == 0 {
                forme[3] = forme[2];
            }
            if forme[4].indici == 0 {
                forme[4] = forme[3];
            }
            p.forme.push(forme);
            p.misure.push(Famiglia {
                raggio: f.raggio,
                altezza: f.altezza,
                erba: s.erba(),
            });
            p.specie.push(Some(*s));
            p.varianti.push(*v);
        }
        for _ in 0..MACCHIE {
            p.forme.push([Forma::default(); FORME]);
            p.misure.push(Famiglia {
                raggio: 20.0,
                altezza: 28.0,
                erba: false,
            });
            p.specie.push(None);
            p.varianti.push(0);
        }
        // il quadro delle immagini lontane: gli angoli stanno in uv
        p.quadro = Forma {
            primo: p.indici.len() as u32,
            indici: 6,
            base: p.vertici.len() as i32,
        };
        for uv in [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
        ] {
            p.vertici.push(VerticeGpu::da(&Vertice {
                uv,
                n: Vec3::Y,
                ao: 1.0,
                genere: sg_forme::piante::Genere::Immagine,
                tono: 128,
                ..default()
            }));
        }
        p.indici.extend([0, 1, 2, 0, 2, 3]);
        p
    }
}

/// Ciò che gli shader sanno di una famiglia.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FamigliaGpu {
    /// Fin dove arrivano i tre livelli e l'immagine lontana (m, per una pianta di scala 1).
    fine: [f32; 4],
    /// raggio, altezza, raggio della sfera che la contiene, da dove comincia a vedersi (macchie).
    forma: [f32; 4],
    /// Immagine lontana: strato (−1 = nessuna), raggio, basso, alto.
    immagine: [f32; 4],
    /// Colore d'autunno (rgb lineare) e tipo: 0 sempreverde, 1 perde le foglie, 2 erba, 3 sasso o legno, 4 macchia.
    autunno: [f32; 4],
}

fn famiglia_gpu(p: &Piante, i: usize, file: Option<&Immagini>, q: &QualitaVerde) -> FamigliaGpu {
    let m = &p.misure[i];
    let d = q.dettaglio;
    let k = (m.altezza.max(m.raggio * 1.5) / 14.0).clamp(0.05, 1.5);
    let mut immagine = [-1.0, 1.0, 0.0, 1.0];
    let trova = |specie: u8, variante: Option<usize>| {
        file.and_then(|f| {
            let quante = f.voci.iter().filter(|v| v.0 == specie).count();
            let vuole = variante.map_or(0, |v| if quante > 1 && v >= 2 { 1 } else { 0 });
            f.voci
                .iter()
                .position(|v| v.0 == specie && v.1 as usize == vuole.min(quante.saturating_sub(1)))
        })
    };
    let Some(s) = p.specie[i] else {
        let n = i - p.specie.iter().flatten().count();
        if let (Some(k), Some(f)) = (trova(200 + n as u8, None), file) {
            immagine = [k as f32, f.voci[k].2, f.voci[k].3, f.voci[k].4];
        }
        return FamigliaGpu {
            fine: [0.0, 0.0, 0.0, q.macchie],
            forma: [20.0, 28.0, 26.0, q.alberi * 0.62],
            immagine,
            autunno: [0.10, 0.062, 0.020, 4.0],
        };
    };
    if let (Some(k), Some(f)) = (trova(s as u8, Some(p.varianti[i])), file) {
        // misure vere della variante, non quelle della pianta fotografata
        let g = m.altezza / (f.voci[k].4).max(0.1);
        immagine = [
            k as f32,
            m.raggio.max(f.voci[k].2 * g * 0.8),
            f.voci[k].3 * g,
            m.altezza,
        ];
    }
    let fine = if s.erba() {
        // i livelli dell'erba cambiano dove i fili in più sono già accorciati a zero (vedi `quanti_fili` nello shader)
        let e = q.erba;
        let cambia = |resto: f32| 4.0 * (q.densita_erba / resto).powf(1.0 / 1.19);
        let resto = |l: usize| FILI[l] as f32 / FILI[0] as f32;
        [
            cambia(resto(1)),
            cambia(resto(2)),
            if s == Specie::ErbaTosata { e * 0.8 } else { e },
            0.0,
        ]
    } else {
        match s {
            Specie::Felce => [7.0 * d, 18.0 * d, 62.0 * d, 0.0],
            Specie::Canna => [14.0 * d, 38.0 * d, 190.0 * d, 0.0],
            Specie::Rovo => [9.0 * d, 26.0 * d, 110.0 * d, 0.0],
            Specie::Oleandro | Specie::Siepe => [14.0 * d, 36.0 * d, 230.0 * d, 0.0],
            Specie::Masso => [12.0 * d, 34.0 * d, 260.0 * d, 0.0],
            Specie::TroncoCaduto | Specie::Ceppo => [10.0 * d, 24.0 * d, 80.0 * d, 0.0],
            _ => {
                // l'immagine lontana arriva più vicina negli alberi piccoli
                [
                    29.0 * d * k.max(0.4),
                    64.0 * d * k.max(0.45),
                    122.0 * d * k.max(0.45),
                    if immagine[0] >= 0.0 {
                        if m.altezza < 6.0 {
                            q.alberi * 0.35
                        } else {
                            q.alberi
                        }
                    } else {
                        0.0
                    },
                ]
            }
        }
    };
    let (autunno, tipo) = match s {
        Specie::Castagno => ([0.150, 0.080, 0.018], 1.0),
        Specie::Faggio => ([0.150, 0.060, 0.014], 1.0),
        Specie::Betulla => ([0.230, 0.150, 0.018], 1.0),
        Specie::Tiglio | Specie::Nocciolo => ([0.200, 0.135, 0.020], 1.0),
        Specie::Platano | Specie::PlatanoAlto => ([0.155, 0.090, 0.022], 1.0),
        Specie::Robinia => ([0.160, 0.125, 0.022], 1.0),
        Specie::Larice => ([0.220, 0.125, 0.016], 1.0),
        Specie::Alberello => ([0.170, 0.040, 0.014], 1.0),
        Specie::Rovo => ([0.085, 0.050, 0.018], 1.0),
        Specie::Felce => ([0.130, 0.070, 0.018], 0.0),
        Specie::Canna => ([0.170, 0.135, 0.062], 0.0),
        q if q.erba() => ([0.130, 0.105, 0.042], 2.0),
        Specie::Masso | Specie::TroncoCaduto | Specie::Ceppo => ([0.0; 3], 3.0),
        _ => ([0.0; 3], 0.0),
    };
    FamigliaGpu {
        fine,
        forma: [
            m.raggio,
            m.altezza,
            (m.raggio * m.raggio + m.altezza * m.altezza * 0.25).sqrt(),
            0.0,
        ],
        immagine,
        autunno: [autunno[0], autunno[1], autunno[2], tipo],
    }
}

// ------------------------------------------------------------------------------------------------------ immagini

/// Le immagini di `natura.sgn`, se chi avvia il gioco le ha già caricate.
#[derive(Resource, Clone)]
pub struct ImmaginiNatura {
    carte: Handle<Image>,
    carte_rilievo: Handle<Image>,
    lontane: Handle<Image>,
    lontane_rilievo: Handle<Image>,
    dati: Arc<Immagini>,
}

#[derive(Default, Debug)]
struct Immagini {
    /// specie, variante, raggio, basso, alto.
    voci: Vec<(u8, u8, f32, f32, f32)>,
}

fn pila(l: u32, a: u32, livelli: u32, strati: Vec<Vec<u8>>, formato: TextureFormat) -> Image {
    let mut i = immagine_vuota(
        l as usize,
        a as usize,
        strati.len(),
        formato,
        false,
        TextureUsages::empty(),
    );
    i.texture_descriptor.mip_level_count = livelli;
    i.sampler = campionatore(false, 1);
    i.data = Some(strati.concat());
    i
}

/// Dal file alle immagini. `None` se il file è di un'altra versione delle piante.
pub fn natura_da_file(f: FileNatura, immagini: &mut Assets<Image>) -> Option<ImmaginiNatura> {
    if f.versione != VERSIONE_PIANTE
        || f.colore.len() != Rametto::TUTTI.len()
        || f.immagini.is_empty()
    {
        return None;
    }
    let voci = f
        .immagini
        .iter()
        .map(|i| (i.specie, i.variante, i.raggio, i.basso, i.alto))
        .collect();
    let (c, r): (Vec<_>, Vec<_>) = f
        .immagini
        .into_iter()
        .map(|i| (i.colore, i.rilievo))
        .unzip();
    let (srgb, lin) = (TextureFormat::Bc7RgbaUnormSrgb, TextureFormat::Bc7RgbaUnorm);
    Some(ImmaginiNatura {
        carte: immagini.add(pila(f.lato, f.lato, f.livelli, f.colore, srgb)),
        carte_rilievo: immagini.add(pila(f.lato / 2, f.lato / 2, f.livelli - 1, f.rilievo, lin)),
        lontane: immagini.add(pila(f.largo_i, f.alto_i, f.livelli_i, c, srgb)),
        lontane_rilievo: immagini.add(pila(f.largo_i / 2, f.alto_i / 2, f.livelli_i - 1, r, lin)),
        dati: Arc::new(Immagini { voci }),
    })
}

materiale_mondo! {
    /// Legami della vegetazione: quelli comuni, quelli del suolo (l'erba continua il suo colore) e le immagini delle piante.
    MaterialeVerde {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
        #[texture(11)]
        foto: Handle<Image>,
        #[texture(12)]
        suolo: Handle<Image>,
        #[texture(13)]
        lontano: Handle<Image>,
        #[texture(20, dimension = "2d_array")]
        #[sampler(24)]
        carte: Handle<Image>,
        #[texture(21, dimension = "2d_array")]
        carte_rilievo: Handle<Image>,
        #[texture(22, dimension = "2d_array")]
        lontane: Handle<Image>,
        #[texture(23, dimension = "2d_array")]
        lontane_rilievo: Handle<Image>,
    }
}

#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
struct Vestito {
    materiale: MaterialeVerde,
    dati: Arc<Immagini>,
}

fn prepara_vestito(
    mut commands: Commands,
    comune: Res<Comune>,
    materiali: Option<Res<Materiali>>,
    mappe: Option<Res<MappeSuolo>>,
    natura: Option<Res<ImmaginiNatura>>,
    gia: Option<Res<Vestito>>,
) {
    if gia.is_some() {
        return;
    }
    let (Some(m), Some(s), Some(n)) = (materiali, mappe, natura) else {
        return;
    };
    commands.insert_resource(Vestito {
        materiale: MaterialeVerde::nuovo(
            &comune,
            m.strati.clone(),
            s.foto.clone(),
            s.suolo.clone(),
            s.lontano.clone(),
            n.carte.clone(),
            n.carte_rilievo.clone(),
            n.lontane.clone(),
            n.lontane_rilievo.clone(),
        ),
        dati: n.dati.clone(),
    });
}

// ------------------------------------------------------------------------------------------------ dalla parte del disegno

/// Valori uguali per tutte le piante in un fotogramma. Ordine di `verde.wesl`.
#[derive(Clone, Copy, Default, ShaderType)]
struct Generali {
    /// Spostamento dell'origine mobile dal fotogramma prima (xyz) e tempo di allora.
    prima: Vec4,
    /// Occhio della telecamera principale (spazio di disegno) e distanza dell'erba.
    occhio: Vec4,
    /// autunno, foglie cadute, primavera, densità dell'erba.
    stagione: Vec4,
    /// alberi: fin dove; metri per punto a 1 m di distanza; fine delle ombre vere; libero.
    misure: Vec4,
}

#[derive(Clone, Copy, ShaderType)]
struct VistaGpu {
    piani: [Vec4; 4],
    /// x = 1 per le ombre, y = livello minimo, z = distanza massima, w = libero.
    opzioni: Vec4,
}

#[derive(Resource, Default)]
struct Estratto {
    elenco: Arc<Vec<Option<Pezzo>>>,
    scritture: Vec<(u32, Vec<Istanza>)>,
    origine: DVec3,
    tempo: f32,
    stagione: Vec3,
    /// In fondo a una galleria: non si disegna nessuna pianta.
    sepolto: bool,
}

/// Quanto è autunno, quante foglie sono cadute e quanto è primavera (0-1) in un giorno dell'anno.
pub fn stagione(giorno: f32) -> Vec3 {
    let s = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let autunno = s(268.0, 308.0, giorno) + (1.0 - s(60.0, 100.0, giorno));
    let cadute = s(300.0, 336.0, giorno) + (1.0 - s(88.0, 116.0, giorno));
    let primavera = s(88.0, 112.0, giorno) * (1.0 - s(125.0, 160.0, giorno));
    Vec3::new(autunno.min(1.0), cadute.min(1.0) * 0.96, primavera)
}

fn estrai(
    mut commands: Commands,
    verde: Extract<Res<Verde>>,
    gpu: Extract<Res<AmbienteGpu>>,
    amb: Extract<Res<Ambiente>>,
    vecchio: Option<ResMut<Estratto>>,
) {
    let mut nuove = std::mem::take(
        &mut *verde
            .scritture
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    );
    let mut e = Estratto {
        elenco: verde.elenco.clone(),
        origine: DVec3::new(
            gpu.origine.x as f64,
            gpu.origine.y as f64,
            gpu.origine.z as f64,
        ),
        tempo: gpu.sh[1].w,
        stagione: stagione(amb.giorno),
        sepolto: amb.sepolto,
        ..default()
    };
    if let Some(mut v) = vecchio {
        // le scritture non ancora copiate restano in testa
        e.scritture = std::mem::take(&mut v.scritture);
    }
    e.scritture.append(&mut nuove);
    commands.insert_resource(e);
}

fn aggiorna_elenco(mut v: ResMut<Verde>) {
    if v.cambiato {
        v.cambiato = false;
        v.elenco = Arc::new(v.pezzi.clone());
    }
}

/// Conteggi dell'ultimo fotogramma (per le prove e per il documento).
#[derive(Resource, Clone, Default)]
pub struct ContiVerde(pub Arc<Mutex<Conti>>);

#[derive(Clone, Copy, Debug, Default)]
pub struct Conti {
    pub blocchi: usize,
    pub candidati: usize,
    pub disegni: usize,
    /// Triangoli e piante davvero disegnati, letti dalla scheda (vista principale, ombre).
    pub triangoli: [usize; 2],
    pub piante: [usize; 2],
    pub per_livello: [usize; LIVELLI],
    /// Punti elaborati (fragment shader): profondità, colore, poi le cascate di ombra. Il primo diviso i punti dello schermo dice quante
    /// volte in media si ridisegna.
    pub punti: [usize; 6],
}

struct Disegno {
    forma: Forma,
    /// Primo posto nella lista dei visibili.
    da: u32,
    livello: u8,
}

#[derive(Default)]
struct VistaViva {
    argomenti: Option<Buffer>,
    visibili: Option<Buffer>,
    blocchi: Option<Buffer>,
    tabella: Option<Buffer>,
    vista: UniformBuffer<VistaGpu>,
    gruppo: Option<BindGroup>,
    quanti_blocchi: u32,
    cascata: u8,
    disegni: Vec<Disegno>,
    usata: bool,
}

impl Default for VistaGpu {
    fn default() -> Self {
        Self {
            piani: [Vec4::ZERO; 4],
            opzioni: Vec4::ZERO,
        }
    }
}

#[derive(Resource, Default)]
struct Viste(HashMap<RetainedViewEntity, VistaViva>);

#[derive(Resource)]
struct Tubi {
    piano_scarta: BindGroupLayoutDescriptor,
    scarta: CachedComputePipelineId,
    piano_piante: BindGroupLayoutDescriptor,
    piano_vestito: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    shader_prima: Handle<Shader>,
    istanze: Buffer,
    pezzi: Buffer,
    vertici: Buffer,
    indici: Buffer,
    famiglie: Option<Buffer>,
    generali: UniformBuffer<Generali>,
    gruppo_piante: Option<BindGroup>,
    gruppo_vestito: Option<PreparedBindGroup>,
    prima: Option<(DVec3, f32)>,
    colore: HashMap<MeshPipelineKey, CachedRenderPipelineId>,
    profondita: Option<CachedRenderPipelineId>,
    /// Ombre con le foglie ritagliate, e piene (senza fragment shader).
    ombra: [Option<CachedRenderPipelineId>; 2],
    /// Vero da quando tutti i programmi della scena sono compilati la prima volta: prima si perderebbe solo tempo.
    avviato: bool,
}

fn prepara_tubi(
    mut commands: Commands,
    risorse: Res<AssetServer>,
    cache: Res<PipelineCache>,
    disp: Res<RenderDevice>,
) {
    let ro = || storage_buffer_read_only_sized(false, None);
    let piano_scarta = BindGroupLayoutDescriptor::new(
        "verde_scarta",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                ro(),
                ro(),
                ro(),
                uniform_buffer::<Generali>(false),
                uniform_buffer::<VistaGpu>(false),
                ro(),
                ro(),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let piano_piante = BindGroupLayoutDescriptor::new(
        "verde_piante",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (ro(), ro(), ro(), uniform_buffer::<Generali>(false)),
        ),
    );
    let p = Piante::pronte();
    let tampone = |label, byte: &[u8], usage| {
        disp.create_buffer_with_data(&BufferInitDescriptor {
            label: Some(label),
            contents: byte,
            usage,
        })
    };
    let vuoto = |label, size: usize, usage| {
        disp.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage,
            mapped_at_creation: false,
        })
    };
    commands.insert_resource(Tubi {
        scarta: cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("verde_scarta".into()),
            layout: vec![piano_scarta.clone()],
            shader: risorse.load("embedded://sg_grafica/shaders/scarta.wesl"),
            entry_point: Some("scarta".into()),
            ..default()
        }),
        piano_scarta,
        piano_piante,
        piano_vestito: MaterialeVerde::bind_group_layout_descriptor(&disp),
        shader: risorse.load("embedded://sg_grafica/shaders/fogliame.wesl"),
        shader_prima: risorse.load("embedded://sg_grafica/shaders/fogliame_prima.wesl"),
        istanze: vuoto(
            "verde_istanze",
            BLOCCHI * PER_BLOCCO * size_of::<Istanza>(),
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        ),
        pezzi: vuoto(
            "verde_pezzi",
            PEZZI * 16,
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        ),
        vertici: tampone(
            "verde_vertici",
            bytemuck::cast_slice(&p.vertici),
            BufferUsages::VERTEX,
        ),
        indici: tampone(
            "verde_indici",
            bytemuck::cast_slice(&p.indici),
            BufferUsages::INDEX,
        ),
        famiglie: None,
        generali: UniformBuffer::default(),
        gruppo_piante: None,
        gruppo_vestito: None,
        prima: None,
        colore: HashMap::default(),
        profondita: None,
        ombra: [None; 2],
        avviato: false,
    });
    commands.init_resource::<Viste>();
}

/// I quattro piani laterali della vista (normali verso dentro).
fn piani(clip: Mat4) -> [Vec4; 4] {
    let r = |i| clip.row(i);
    [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1)]
        .map(|p| p / p.truncate().length().max(1e-9))
}

/// Tampone grande almeno quanto serve, rifatto solo quando cresce.
fn almeno(
    t: &mut Option<Buffer>,
    disp: &RenderDevice,
    byte: usize,
    usi: BufferUsages,
    nome: &str,
) -> bool {
    if t.as_ref().is_some_and(|b| b.size() >= byte as u64) {
        return false;
    }
    *t = Some(disp.create_buffer(&BufferDescriptor {
        label: Some(nome),
        size: ((byte * 5 / 4).max(1024) as u64).next_multiple_of(256),
        usage: usi | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    }));
    true
}

#[allow(clippy::too_many_arguments)]
fn prepara_viste(
    mut e: ResMut<Estratto>,
    tubi: Option<ResMut<Tubi>>,
    mut viste: ResMut<Viste>,
    vestito: Option<Res<Vestito>>,
    q: Res<QualitaVerde>,
    camere: Query<(
        &ExtractedView,
        Option<&LightEntity>,
        Has<MotionVectorPrepass>,
    )>,
    disp: Res<RenderDevice>,
    coda: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    conti: Res<ContiVerde>,
    mut spostamenti: Local<Vec<Vec4>>,
    param: (
        Res<RenderAssets<GpuImage>>,
        Res<FallbackImage>,
        Res<RenderAssets<GpuShaderBuffer>>,
    ),
) {
    let (Some(mut tubi), Some(vestito)) = (tubi, vestito) else {
        return;
    };
    let tubi = &mut *tubi;
    let _ = &param;
    for (posto, piante) in e.scritture.drain(..) {
        coda.write_buffer(
            &tubi.istanze,
            posto as u64 * (PER_BLOCCO * size_of::<Istanza>()) as u64,
            bytemuck::cast_slice(&piante),
        );
    }
    let piante = Piante::pronte();
    if tubi.famiglie.is_none() || q.is_changed() {
        let v: Vec<FamigliaGpu> = (0..piante.misure.len())
            .map(|i| famiglia_gpu(piante, i, Some(&vestito.dati), &q))
            .collect();
        tubi.famiglie = Some(disp.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("verde_famiglie"),
            contents: bytemuck::cast_slice(&v),
            usage: BufferUsages::STORAGE,
        }));
        tubi.gruppo_piante = None;
        for v in viste.0.values_mut() {
            v.gruppo = None;
        }
    }
    // la telecamera principale decide i livelli anche per le ombre
    let Some((principale, _, _)) = camere.iter().find(|c| c.2) else {
        return;
    };
    let occhio = principale.world_from_view.translation();
    // dove sta ogni pezzo rispetto all'origine mobile
    spostamenti.clear();
    spostamenti.extend(e.elenco.iter().map(|p| {
        p.as_ref()
            .map_or(Vec4::ZERO, |p| (p.angolo - e.origine).as_vec3().extend(0.0))
    }));
    if !spostamenti.is_empty() {
        coda.write_buffer(&tubi.pezzi, 0, bytemuck::cast_slice(&spostamenti));
    }
    let (o_prima, t_prima) = tubi.prima.unwrap_or((e.origine, e.tempo));
    tubi.prima = Some((e.origine, e.tempo));
    let altezza_px = principale.viewport.w.max(1) as f32 * 0.6;
    tubi.generali.set(Generali {
        prima: (e.origine - o_prima).as_vec3().extend(t_prima),
        occhio: occhio.extend(q.erba),
        stagione: e.stagione.extend(q.densita_erba),
        misure: Vec4::new(
            q.alberi,
            2.0 / (principale.clip_from_view.y_axis.y * altezza_px),
            q.ombre,
            0.0,
        ),
    });
    tubi.generali.write_buffer(&disp, &coda);

    let nf = piante.misure.len();
    for v in viste.0.values_mut() {
        v.usata = false;
    }
    for (cam, luce, moto) in &camere {
        let ombra = match luce {
            Some(LightEntity::Directional { cascade_index, .. }) => Some(*cascade_index),
            Some(_) => continue,
            None if moto => None,
            None => continue,
        };
        let clip = cam
            .clip_from_world
            .unwrap_or_else(|| cam.clip_from_view * cam.world_from_view.to_matrix().inverse());
        let pi = piani(clip);
        let massimo = if e.sepolto {
            0.0
        } else if ombra.is_some() {
            q.ombre + 20.0
        } else {
            q.macchie.max(q.alberi)
        };
        // blocchi inquadrati, e quante piante di ogni famiglia al massimo
        let mut scelti: Vec<[u32; 2]> = Vec::new();
        let mut quante = vec![0u32; nf];
        for (p, s) in e.elenco.iter().zip(spostamenti.iter()) {
            let Some(p) = p else { continue };
            for b in p.blocchi.iter() {
                let c = b.centro + s.truncate();
                let d = c.distance(occhio) - b.raggio;
                if d > massimo || pi.iter().any(|f| f.truncate().dot(c) + f.w < -b.raggio) {
                    continue;
                }
                if ombra.is_some() && b.famiglie.iter().all(|f| piante.misure[f.0 as usize].erba) {
                    continue;
                }
                scelti.push([b.inizio, b.quanti]);
                for f in &b.famiglie {
                    quante[f.0 as usize] += f.1 as u32;
                }
            }
        }
        let v = viste.0.entry(cam.retained_view_entity).or_default();
        v.usata = true;
        v.quanti_blocchi = scelti.len() as u32;
        v.cascata = ombra.map_or(0, |c| c.min(3) as u8);
        v.disegni.clear();
        // un disegno per famiglia e livello; tutte le immagini lontane insieme
        let mut tabella = vec![[u32::MAX, 0u32]; nf * LIVELLI];
        let mut da = 0;
        for l in if ombra.is_some() { 3..4u8 } else { 0..3 } {
            for f in 0..nf {
                // dalla terza cascata in poi le ombre sono piene: niente immagini da leggere
                let quale = if ombra.is_some_and(|c| c >= CASCATA_PIENA) {
                    4
                } else {
                    l as usize
                };
                let forma = piante.forme[f][quale];
                if quante[f] == 0 || forma.indici == 0 || (ombra.is_some() && piante.misure[f].erba)
                {
                    continue;
                }
                tabella[f * LIVELLI + l as usize] = [v.disegni.len() as u32, da];
                v.disegni.push(Disegno {
                    forma,
                    da,
                    livello: l,
                });
                da += quante[f];
            }
        }
        if ombra.is_none() {
            let tutte: u32 = (0..nf)
                .filter(|f| !piante.misure[*f].erba)
                .map(|f| quante[f])
                .sum();
            if tutte > 0 {
                for f in 0..nf {
                    tabella[f * LIVELLI + 3] = [v.disegni.len() as u32, da];
                }
                v.disegni.push(Disegno {
                    forma: piante.quadro,
                    da,
                    livello: 3,
                });
                da += tutte;
            }
            if let Ok(mut c) = conti.0.lock() {
                c.blocchi = scelti.len();
                c.candidati = quante.iter().sum::<u32>() as usize;
                c.disegni = v.disegni.len();
            }
        }
        if v.disegni.is_empty() {
            v.quanti_blocchi = 0;
            continue;
        }
        let argomenti: Vec<DrawIndexedIndirectArgs> = v
            .disegni
            .iter()
            .map(|d| DrawIndexedIndirectArgs {
                index_count: d.forma.indici,
                instance_count: 0,
                first_index: d.forma.primo,
                base_vertex: d.forma.base,
                first_instance: 0,
            })
            .collect();
        let mut byte = Vec::with_capacity(argomenti.len() * 20);
        for a in &argomenti {
            byte.extend_from_slice(a.as_bytes());
        }
        let st = BufferUsages::STORAGE;
        let mut nuovo = almeno(
            &mut v.argomenti,
            &disp,
            byte.len(),
            st | BufferUsages::INDIRECT | BufferUsages::COPY_SRC,
            "verde_argomenti",
        );
        nuovo |= almeno(
            &mut v.visibili,
            &disp,
            da as usize * 4,
            st | BufferUsages::VERTEX,
            "verde_visibili",
        );
        nuovo |= almeno(&mut v.blocchi, &disp, scelti.len() * 8, st, "verde_blocchi");
        nuovo |= almeno(
            &mut v.tabella,
            &disp,
            tabella.len() * 8,
            st,
            "verde_tabella",
        );
        v.vista.set(VistaGpu {
            piani: pi,
            opzioni: Vec4::new(
                ombra.is_some() as u32 as f32,
                ombra.map_or(0.0, |c| if c == 0 { 1.0 } else { 2.0 }),
                massimo,
                0.0,
            ),
        });
        nuovo |= v.vista.buffer().is_none();
        v.vista.write_buffer(&disp, &coda);
        let (Some(a), Some(vi), Some(b), Some(t), Some(fam)) = (
            &v.argomenti,
            &v.visibili,
            &v.blocchi,
            &v.tabella,
            &tubi.famiglie,
        ) else {
            continue;
        };
        coda.write_buffer(a, 0, &byte);
        coda.write_buffer(b, 0, bytemuck::cast_slice(&scelti));
        coda.write_buffer(t, 0, bytemuck::cast_slice(&tabella));
        if nuovo || v.gruppo.is_none() {
            let (Some(g), Some(vu)) = (tubi.generali.binding(), v.vista.binding()) else {
                continue;
            };
            v.gruppo = Some(disp.create_bind_group(
                "verde_scarta",
                &cache.get_bind_group_layout(&tubi.piano_scarta),
                &BindGroupEntries::sequential((
                    tubi.istanze.as_entire_binding(),
                    tubi.pezzi.as_entire_binding(),
                    fam.as_entire_binding(),
                    g,
                    vu,
                    b.as_entire_binding(),
                    t.as_entire_binding(),
                    a.as_entire_binding(),
                    vi.as_entire_binding(),
                )),
            ));
        }
    }
    viste.0.retain(|_, v| v.usata);
    if tubi.gruppo_piante.is_none()
        && let (Some(f), Some(g)) = (&tubi.famiglie, tubi.generali.binding())
    {
        tubi.gruppo_piante = Some(disp.create_bind_group(
            "verde_piante",
            &cache.get_bind_group_layout(&tubi.piano_piante),
            &BindGroupEntries::sequential((
                tubi.istanze.as_entire_binding(),
                tubi.pezzi.as_entire_binding(),
                f.as_entire_binding(),
                g,
            )),
        ));
    }
}

/// Il gruppo delle immagini si prepara una volta, quando sono tutte sulla scheda.
fn prepara_vestito_gpu(
    tubi: Option<ResMut<Tubi>>,
    vestito: Option<Res<Vestito>>,
    disp: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    riserva: Res<bevy::render::material_bind_groups::FallbackBuffer>,
    tamponi: Res<RenderAssets<GpuShaderBuffer>>,
    mut param: bevy::ecs::system::StaticSystemParam<<MaterialeVerde as AsBindGroup>::Param>,
) {
    let (Some(mut t), Some(v)) = (tubi, vestito) else {
        return;
    };
    if t.gruppo_vestito.is_some() {
        return;
    }
    if let Ok(g) = v.materiale.as_bind_group(
        &t.piano_vestito,
        &disp,
        &cache,
        &riserva,
        &tamponi,
        &mut param,
    ) {
        t.gruppo_vestito = Some(g);
    }
}

fn scarta(
    tubi: Option<Res<Tubi>>,
    viste: Option<Res<Viste>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (Some(tubi), Some(viste)) = (tubi, viste) else {
        return;
    };
    let Some(t) = cache.get_compute_pipeline(tubi.scarta) else {
        return;
    };
    let cronometro = ctx.diagnostic_recorder();
    let cronometro = cronometro.as_deref();
    let tempo = cronometro.time_span(ctx.command_encoder(), "verde_scarta");
    let mut passo = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("verde_scarta"),
            ..default()
        });
    passo.set_pipeline(t);
    for v in viste.0.values() {
        if let (Some(g), true) = (&v.gruppo, v.quanti_blocchi > 0) {
            passo.set_bind_group(0, g, &[]);
            passo.dispatch_workgroups(v.quanti_blocchi.min(65_535), 1, 1);
        }
    }
    drop(passo);
    tempo.end(ctx.command_encoder());
}

// ---------------------------------------------------------------------------------------------------- programmi

fn tamponi_vertici() -> Vec<VertexBufferLayout> {
    let a = |format, offset, shader_location| VertexAttribute {
        format,
        offset,
        shader_location,
    };
    vec![
        VertexBufferLayout {
            array_stride: size_of::<VerticeGpu>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: vec![
                a(VertexFormat::Float16x4, 0, 0),
                a(VertexFormat::Snorm8x4, 8, 1),
                a(VertexFormat::Float16x2, 12, 2),
                a(VertexFormat::Uint8x4, 16, 3),
            ],
        },
        VertexBufferLayout {
            array_stride: 4,
            step_mode: VertexStepMode::Instance,
            attributes: vec![a(VertexFormat::Uint32, 0, 4)],
        },
    ]
}

fn profondita(
    confronto: CompareFunction,
    scrive: bool,
    bias: DepthBiasState,
) -> Option<DepthStencilState> {
    Some(DepthStencilState {
        format: CORE_3D_DEPTH_FORMAT,
        depth_write_enabled: Some(scrive),
        depth_compare: Some(confronto),
        stencil: default(),
        bias,
    })
}

#[allow(clippy::too_many_arguments)]
fn accoda(
    tubi: Option<ResMut<Tubi>>,
    viste: Option<Res<Viste>>,
    cache: Res<PipelineCache>,
    piano_base: Option<Res<MeshPipeline>>,
    piano_prima: Option<Res<PrepassPipeline>>,
    chiavi: Res<ViewKeyCache>,
    mut fasi_colore: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    mut fasi_prima: ResMut<ViewBinnedRenderPhases<Opaque3dPrepass>>,
    mut fasi_ombra: ResMut<ViewBinnedRenderPhases<Shadow>>,
    funzioni: (
        Res<DrawFunctions<Opaque3d>>,
        Res<DrawFunctions<Opaque3dPrepass>>,
        Res<DrawFunctions<Shadow>>,
    ),
    camere: Query<(
        &ExtractedView,
        Option<&LightEntity>,
        Has<MotionVectorPrepass>,
    )>,
    mut disposizioni: Local<MeshVertexBufferLayouts>,
) {
    let (Some(mut tubi), Some(viste), Some(base), Some(prima)) =
        (tubi, viste, piano_base, piano_prima)
    else {
        return;
    };
    let tubi = &mut *tubi;
    tubi.avviato |= tubi.profondita.is_some() && cache.waiting_pipelines().next().is_none();
    // una pianta non è un'entità di Bevy: tutte le voci portano lo stesso segnaposto
    let chi = (Entity::PLACEHOLDER, MainEntity::from(Entity::PLACEHOLDER));
    let asset_id = AssetId::<Mesh>::default().untyped();
    for (cam, luce, moto) in &camere {
        let viva = viste
            .0
            .get(&cam.retained_view_entity)
            .is_some_and(|v| v.quanti_blocchi > 0)
            && tubi.gruppo_piante.is_some()
            && tubi.gruppo_vestito.is_some();
        if let Some(luce) = luce {
            let Some(fase) = fasi_ombra.get_mut(&cam.retained_view_entity) else {
                continue;
            };
            fase.remove(chi.1);
            let LightEntity::Directional { cascade_index, .. } = luce else {
                continue;
            };
            if !viva {
                continue;
            }
            let piena = *cascade_index >= CASCATA_PIENA;
            let pipeline = *tubi.ombra[piena as usize].get_or_insert_with(|| {
                cache.queue_render_pipeline(RenderPipelineDescriptor {
                    label: Some("verde_ombra".into()),
                    layout: vec![
                        prima.view_layout_no_motion_vectors.clone(),
                        prima.empty_layout.clone(),
                        tubi.piano_piante.clone(),
                        tubi.piano_vestito.clone(),
                    ],
                    vertex: VertexState {
                        shader: tubi.shader_prima.clone(),
                        shader_defs: vec!["OMBRA".into()],
                        entry_point: Some("vertex".into()),
                        buffers: tamponi_vertici(),
                        ..default()
                    },
                    fragment: (!piena).then(|| FragmentState {
                        shader: tubi.shader_prima.clone(),
                        shader_defs: vec!["OMBRA".into()],
                        entry_point: Some("fragment".into()),
                        ..default()
                    }),
                    primitive: PrimitiveState {
                        cull_mode: None,
                        unclipped_depth: prima.depth_clip_control_supported,
                        ..default()
                    },
                    depth_stencil: profondita(CompareFunction::GreaterEqual, true, default()),
                    ..default()
                })
            });
            fase.add(
                ShadowBatchSetKey {
                    pipeline,
                    draw_function: funzioni.2.read().id::<Ombre>(),
                    material_bind_group_index: None,
                    slabs: MeshSlabs::default(),
                },
                ShadowBinKey { asset_id },
                chi,
                InputUniformIndex::default(),
                BinnedRenderPhaseType::NonMesh,
            );
            continue;
        }
        if !moto {
            continue;
        }
        let (Some(fc), Some(fp), Some(chiave)) = (
            fasi_colore.get_mut(&cam.retained_view_entity),
            fasi_prima.get_mut(&cam.retained_view_entity),
            chiavi.get(&cam.retained_view_entity),
        ) else {
            continue;
        };
        fc.remove(chi.1);
        fp.remove(chi.1);
        if !viva {
            continue;
        }
        let pipeline = *tubi.profondita.get_or_insert_with(|| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("verde_profondita".into()),
                layout: vec![
                    prima.view_layout_motion_vectors.clone(),
                    prima.empty_layout.clone(),
                    tubi.piano_piante.clone(),
                    tubi.piano_vestito.clone(),
                ],
                vertex: VertexState {
                    shader: tubi.shader_prima.clone(),
                    entry_point: Some("vertex".into()),
                    buffers: tamponi_vertici(),
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: tubi.shader_prima.clone(),
                    entry_point: Some("fragment".into()),
                    targets: vec![
                        None,
                        Some(ColorTargetState {
                            format: MOTION_VECTOR_PREPASS_FORMAT,
                            blend: None,
                            write_mask: ColorWrites::ALL,
                        }),
                        None,
                        None,
                    ],
                    ..default()
                }),
                primitive: PrimitiveState {
                    cull_mode: None,
                    ..default()
                },
                depth_stencil: profondita(CompareFunction::GreaterEqual, true, default()),
                ..default()
            })
        });
        fp.add(
            OpaqueNoLightmap3dBatchSetKey {
                pipeline,
                draw_function: funzioni.1.read().id::<Prima>(),
                material_bind_group_index: None,
                slabs: MeshSlabs::default(),
            },
            OpaqueNoLightmap3dBinKey { asset_id },
            chi,
            InputUniformIndex::default(),
            BinnedRenderPhaseType::NonMesh,
        );
        let chiave = *chiave
            | MeshPipelineKey::from_primitive_topology_and_strip_index(
                PrimitiveTopology::TriangleList,
                None,
            );
        let pipeline = match tubi.colore.get(&chiave) {
            Some(p) => *p,
            None => {
                // si parte dal programma normale di Bevy, che conosce i legami della vista, e si cambiano le parti nostre
                let forma = Mesh::new(
                    PrimitiveTopology::TriangleList,
                    bevy::asset::RenderAssetUsages::RENDER_WORLD,
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]]);
                let Ok(mut d) = base.specialize(
                    chiave,
                    &forma.get_mesh_vertex_buffer_layout(&mut disposizioni),
                ) else {
                    continue;
                };
                d.label = Some("verde_colore".into());
                d.layout[2] = tubi.piano_piante.clone();
                d.layout.push(tubi.piano_vestito.clone());
                d.vertex.shader = tubi.shader.clone();
                d.vertex.entry_point = Some("vertex".into());
                d.vertex.buffers = tamponi_vertici();
                if let Some(f) = &mut d.fragment {
                    f.shader = tubi.shader.clone();
                    f.entry_point = Some("fragment".into());
                }
                d.primitive.cull_mode = None;
                // la profondità c'è già: si colora ogni punto una volta sola e senza provare la trasparenza
                d.depth_stencil = profondita(CompareFunction::Equal, false, default());
                let id = cache.queue_render_pipeline(d);
                tubi.colore.insert(chiave, id);
                id
            }
        };
        fc.add(
            Opaque3dBatchSetKey {
                pipeline,
                draw_function: funzioni.0.read().id::<Colore>(),
                material_bind_group_index: None,
                lightmap_slab: None,
                slabs: MeshSlabs::default(),
            },
            Opaque3dBinKey { asset_id },
            chi,
            InputUniformIndex::default(),
            BinnedRenderPhaseType::NonMesh,
        );
    }
}

type Colore = (
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    DisegnaVerde<1>,
);
type Prima = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    DisegnaVerde<0>,
);
type Ombre = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    DisegnaVerde<2>,
);

/// Tutti i disegni di una vista, uno dopo l'altro, senza cambiare programma né immagini.
struct DisegnaVerde<const CHE: u8>;

impl<P: PhaseItem, const CHE: u8> RenderCommand<P> for DisegnaVerde<CHE> {
    type Param = (SRes<Tubi>, SRes<Viste>, Option<SRes<Contapunti>>);
    type ViewQuery = Read<ExtractedView>;
    type ItemQuery = ();

    fn render<'w>(
        _: &P,
        vista: ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<()>,
        (tubi, viste, contapunti): SystemParamItem<'w, '_, Self::Param>,
        passo: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let (tubi, viste) = (tubi.into_inner(), viste.into_inner());
        let (Some(v), Some(gp), Some(gv)) = (
            viste.0.get(&vista.retained_view_entity),
            &tubi.gruppo_piante,
            &tubi.gruppo_vestito,
        ) else {
            return RenderCommandResult::Skip;
        };
        let (Some(a), Some(vi), true) = (&v.argomenti, &v.visibili, tubi.avviato) else {
            return RenderCommandResult::Skip;
        };
        passo.set_bind_group(2, gp, &[]);
        passo.set_bind_group(3, &gv.bind_group, &[]);
        passo.set_vertex_buffer(0, tubi.vertici.slice(..));
        passo.set_index_buffer(tubi.indici.slice(..), IndexFormat::Uint32);
        let domanda = contapunti.map(|c| c.into_inner()).and_then(|c| {
            let mut q = c.quali.lock().unwrap_or_else(PoisonError::into_inner);
            let n = q.len() as u32;
            (n < DOMANDE)
                .then(|| q.push(CHE + v.cascata))
                .map(|()| (&c.domande, n))
        });
        if let Some((d, n)) = domanda {
            passo.wgpu_pass().begin_pipeline_statistics_query(d, n);
        }
        for (i, d) in v.disegni.iter().enumerate() {
            passo.set_vertex_buffer(1, vi.slice(d.da as u64 * 4..));
            passo.draw_indexed_indirect(a, i as u64 * 20);
        }
        if domanda.is_some() {
            passo.wgpu_pass().end_pipeline_statistics_query();
        }
        RenderCommandResult::Success
    }
}

// --------------------------------------------------------------------------------------------- conteggi per le prove

/// Contatori della scheda video attorno a ogni nostro disegno: quanti punti passano davvero dal fragment shader.
#[derive(Resource)]
struct Contapunti {
    domande: QuerySet,
    /// Che cosa misura ogni domanda di questo fotogramma: 0 profondità, 1 colore, 2 ombra.
    quali: Mutex<Vec<u8>>,
}
const DOMANDE: u32 = 16;

fn prepara_contapunti(mut commands: Commands, disp: Res<RenderDevice>) {
    if disp
        .features()
        .contains(WgpuFeatures::PIPELINE_STATISTICS_QUERY)
    {
        commands.insert_resource(Contapunti {
            domande: disp.wgpu_device().create_query_set(&QuerySetDescriptor {
                label: Some("verde_punti"),
                ty: QueryType::PipelineStatistics(
                    PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS,
                ),
                count: DOMANDE,
            }),
            quali: default(),
        });
    }
}

fn azzera_contapunti(c: Option<Res<Contapunti>>) {
    if let Some(c) = c {
        c.quali
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Un tampone di argomenti in viaggio verso il processore: è un'ombra?, tampone, (livello, indici) dei disegni, arrivato?
struct InViaggio {
    ombra: bool,
    tampone: Buffer,
    disegni: Vec<(u8, u32)>,
    chiesto: bool,
    arrivato: Arc<AtomicBool>,
}

/// Con `SG_CONTI` si rileggono dalla scheda i disegni davvero fatti.
fn conta(
    viste: Option<Res<Viste>>,
    camere: Query<(&ExtractedView, Option<&LightEntity>)>,
    disp: Res<RenderDevice>,
    mut ctx: RenderContext,
    conti: Res<ContiVerde>,
    contapunti: Option<Res<Contapunti>>,
    mut viaggio: Local<Vec<InViaggio>>,
    mut punti: Local<Option<(Buffer, Vec<u8>)>>,
) {
    let Some(viste) = viste else { return };
    if viaggio.is_empty() {
        for (cam, luce) in &camere {
            let Some(v) = viste.0.get(&cam.retained_view_entity) else {
                continue;
            };
            let (Some(a), true) = (&v.argomenti, v.quanti_blocchi > 0) else {
                continue;
            };
            let n = v.disegni.len() as u64 * 20;
            let tampone = disp.create_buffer(&BufferDescriptor {
                label: Some("verde_conti"),
                size: n,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            ctx.command_encoder()
                .copy_buffer_to_buffer(a, 0, &tampone, 0, n);
            viaggio.push(InViaggio {
                ombra: luce.is_some(),
                tampone,
                disegni: v
                    .disegni
                    .iter()
                    .map(|d| (d.livello, d.forma.indici))
                    .collect(),
                chiesto: false,
                arrivato: default(),
            });
        }
        let quali = contapunti.as_ref().map_or_else(Vec::new, |c| {
            c.quali
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        });
        if let (Some(c), false, false) = (&contapunti, quali.is_empty(), viaggio.is_empty()) {
            let n = quali.len() as u64 * 8;
            let crea = |usage| {
                disp.create_buffer(&BufferDescriptor {
                    label: Some("verde_punti"),
                    size: n,
                    usage,
                    mapped_at_creation: false,
                })
            };
            let mezzo = crea(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC);
            let tampone = crea(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
            let e = ctx.command_encoder();
            e.resolve_query_set(&c.domande, 0..quali.len() as u32, &mezzo, 0);
            e.copy_buffer_to_buffer(&mezzo, 0, &tampone, 0, n);
            *punti = Some((tampone.clone(), quali));
            viaggio.push(InViaggio {
                ombra: false,
                tampone,
                disegni: Vec::new(),
                chiesto: false,
                arrivato: default(),
            });
        }
        return;
    }
    for q in viaggio.iter_mut().filter(|q| !q.chiesto) {
        q.chiesto = true;
        let a = q.arrivato.clone();
        q.tampone.slice(..).map_async(MapMode::Read, move |r| {
            a.store(r.is_ok(), Ordering::Release)
        });
    }
    let _ = disp.poll(PollType::Poll);
    if !viaggio.iter().all(|q| q.arrivato.load(Ordering::Acquire)) {
        return;
    }
    if let Ok(mut c) = conti.0.lock() {
        (c.triangoli, c.piante, c.per_livello, c.punti) = default();
        if let Some((t, quali)) = punti.take()
            && let Ok(dati) = t.slice(..).get_mapped_range()
        {
            for (che, d) in quali.iter().zip(dati.chunks_exact(8)) {
                c.punti[*che as usize] +=
                    d.iter().rev().fold(0u64, |s, b| (s << 8) | *b as u64) as usize;
            }
        }
        for q in viaggio.iter() {
            let Ok(dati) = q.tampone.slice(..).get_mapped_range() else {
                continue;
            };
            for ((livello, indici), d) in q.disegni.iter().zip(dati.chunks_exact(20)) {
                let n = u32::from_le_bytes([d[4], d[5], d[6], d[7]]);
                let t = n as usize * *indici as usize / 3;
                c.triangoli[q.ombra as usize] += t;
                c.piante[q.ombra as usize] += n as usize;
                if !q.ombra {
                    c.per_livello[*livello as usize] += t;
                }
            }
        }
    }
    viaggio.clear();
}

pub struct VerdePlugin;

impl Plugin for VerdePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "verde.wesl");
        crate::shader!(app, "scarta.wesl");
        crate::shader!(app, "fogliame.wesl");
        crate::shader!(app, "fogliame_prima.wesl");
        let conti = ContiVerde::default();
        app.init_resource::<Verde>()
            .insert_resource(QualitaVerde::da_regole(&Regole::default()))
            .insert_resource(conti.clone())
            .add_plugins((
                ExtractResourcePlugin::<QualitaVerde>::default(),
                ExtractResourcePlugin::<Vestito>::default(),
            ))
            .add_systems(Update, (prepara_vestito, segui_regole))
            .add_systems(Last, aggiorna_elenco);
        let Some(r) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        r.insert_resource(conti)
            .add_render_command::<Opaque3d, Colore>()
            .add_render_command::<Opaque3dPrepass, Prima>()
            .add_render_command::<Shadow, Ombre>()
            .add_systems(RenderStartup, prepara_tubi)
            .add_systems(ExtractSchedule, estrai)
            .add_systems(
                Render,
                (
                    prepara_viste.in_set(RenderSystems::PrepareViews),
                    accoda
                        .in_set(RenderSystems::Queue)
                        .after(RenderSystems::QueueSweep),
                    prepara_vestito_gpu.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(RenderGraph, scarta.before(camera_driver));
        if std::env::var("SG_CONTI").is_ok() {
            r.add_systems(RenderStartup, prepara_contapunti)
                .add_systems(Render, azzera_contapunti.in_set(RenderSystems::Prepare));
            r.add_systems(
                RenderGraph,
                conta
                    .after(camera_driver)
                    .in_set(RenderGraphSystems::Render),
            );
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn istanza_va_e_torna() {
        let p = Vec3::new(123.4, 456.7, 499.9);
        let i = Istanza::pianta(77, p, 0.25, 1.0, 1.2, 0.5, 0.5, 0.3);
        assert_eq!(i.famiglia(), 77);
        assert!((i.xyz() - p).length() < 0.02);
        let z = Istanza::zolla(5, p, Vec2::new(-0.5, 1.5), 1.0, 7, 0.2, 0.9);
        let salita = |b: u32| (b as f32 / 255.0 - 0.50196) * 4.0;
        assert!((salita(z.b & 255) + 0.5).abs() < 0.02);
        assert!((salita((z.b >> 8) & 255) - 1.5).abs() < 0.02);
    }

    #[test]
    fn i_blocchi_si_prendono_e_si_restituiscono() {
        let mut v = Verde::default();
        let liberi = v.blocchi_liberi.len();
        let piante: Vec<Istanza> = (0..200)
            .map(|i| {
                Istanza::pianta(
                    0,
                    Vec3::new(i as f32, 300.0, 5.0),
                    0.0,
                    1.0,
                    1.0,
                    0.0,
                    0.0,
                    0.0,
                )
            })
            .collect();
        let n = v
            .metti(Mazzo::nuovo(DVec3::ZERO, &piante))
            .expect("c'è posto");
        assert_eq!((v.quante, liberi - v.blocchi_liberi.len()), (200, 4));
        v.togli(n);
        assert_eq!((v.quante, v.blocchi_liberi.len()), (0, liberi));
    }

    #[test]
    fn stagioni() {
        // 23 agosto: estate piena
        assert_eq!(stagione(235.0), Vec3::ZERO);
        // gennaio: spogli; fine ottobre: colori ma foglie ancora sui rami
        assert!(stagione(15.0).y > 0.9);
        let ottobre = stagione(300.0);
        assert!(ottobre.x > 0.8 && ottobre.y < 0.05);
        assert!(stagione(120.0).z > 0.9);
    }

    #[test]
    fn le_famiglie_stanno_nel_byte_e_hanno_una_forma() {
        let p = Piante::pronte();
        assert!(p.misure.len() < 256);
        for s in Specie::TUTTE {
            for v in 0..s.varianti() {
                let f = Famiglia::di(*s, v) as usize;
                assert_eq!(p.specie[f], Some(*s));
                assert!(p.forme[f].iter().all(|q| q.indici > 0), "{s:?}");
            }
        }
        // tutta la vegetazione in memoria sta larga nei 250 MB
        let byte = p.vertici.len() * size_of::<VerticeGpu>() + p.indici.len() * 4;
        println!(
            "forme: {} vertici, {:.1} MB",
            p.vertici.len(),
            byte as f64 / 1e6
        );
        assert!(byte < 40_000_000);
    }
}
