//! Materiali delle case: muri (`casa.wesl`) e vetri con stanze e insegne (`vetro.wesl`). Usano vertici compatti loro e
//! il livello di dettaglio si decide nello shader, casa per casa (`case.wesl`).

use crate::comune::{Comune, campionatore, immagine_vuota};
use crate::materiale_mondo;
use crate::materiali::Materiali;
use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat, TextureUsages,
    VertexFormat,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use sg_forme::edifici::guscio::Guscio;
use sg_forme::edifici::insegne::{Carattere, INSEGNE};

const fn attributo(nome: &'static str, n: u64, f: VertexFormat) -> MeshVertexAttribute {
    MeshVertexAttribute::new(nome, 7_340_021_600 + n, f)
}
pub const NORMALE: MeshVertexAttribute = attributo("CasaNormale", 0, VertexFormat::Snorm8x4);
pub const UV: MeshVertexAttribute = attributo("CasaUv", 1, VertexFormat::Float32x2);
pub const DATI: MeshVertexAttribute = attributo("CasaDati", 2, VertexFormat::Uint8x4);
pub const EXTRA: MeshVertexAttribute = attributo("CasaExtra", 3, VertexFormat::Uint8x4);
pub const COLORE: MeshVertexAttribute = attributo("CasaColore", 4, VertexFormat::Unorm8x4);
pub const CENTRO: MeshVertexAttribute = attributo("CasaCentro", 5, VertexFormat::Sint16x2);

/// Da un gruppo di case alla geometria per la scheda video.
pub fn a_mesh(g: Guscio) -> Mesh {
    use bevy::mesh::VertexAttributeValues as V;
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.posizioni)
    .with_inserted_attribute(NORMALE, V::Snorm8x4(g.normali))
    .with_inserted_attribute(UV, g.uv)
    .with_inserted_attribute(DATI, V::Uint8x4(g.dati))
    .with_inserted_attribute(EXTRA, V::Uint8x4(g.extra))
    .with_inserted_attribute(COLORE, V::Unorm8x4(g.colori))
    .with_inserted_attribute(CENTRO, V::Sint16x2(g.casa))
    .with_inserted_indices(Indices::U32(g.indici))
}

fn vertici(
    d: &mut RenderPipelineDescriptor,
    forma: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    d.vertex.buffers = vec![forma.0.get_layout(&[
        Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
        NORMALE.at_shader_location(1),
        UV.at_shader_location(2),
        DATI.at_shader_location(3),
        EXTRA.at_shader_location(4),
        COLORE.at_shader_location(5),
        CENTRO.at_shader_location(6),
    ])?];
    Ok(())
}

materiale_mondo! {
    /// Muri, tetti, cornici, ante, balconi, recinzioni.
    MuroCasa {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
    }
}

impl Material for MuroCasa {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/casa.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/casa.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/case_prima.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/case_prima.wesl".into()
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        forma: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        vertici(d, forma)
    }
}

materiale_mondo! {
    /// Finestre, vetrine, insegne, lanterne.
    VetroCasa {
        #[texture(10)]
        tavola: Handle<Image>,
    }
}

impl Material for VetroCasa {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vetro.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vetro.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/case_prima.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vetro_prima.wesl".into()
    }
    fn enable_shadows() -> bool {
        // il muro attorno fa già ombra
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        forma: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        vertici(d, forma)
    }
}

#[derive(Resource, Clone)]
pub struct MaterialiCase {
    pub muri: Handle<MuroCasa>,
    pub vetri: Handle<VetroCasa>,
}

/// Casella della tavola delle insegne: 512 x 64 punti, due per riga (gli stessi numeri di `vetro_tavola.wesl`).
const CASELLA: [usize; 2] = [512, 64];
const COLONNE: usize = 2;
const LIVELLI: u32 = 5;

/// Disegna tutte le insegne in una tavola a un canale, con i livelli più piccoli.
fn tavola() -> Image {
    let righe = INSEGNE.len().div_ceil(COLONNE);
    let (l, a) = (CASELLA[0] * COLONNE, CASELLA[1] * righe);
    let mut p = vec![0u8; l * a];
    let bastone = FontRef::try_from_slice(include_bytes!("../caratteri/InterDisplay-Bold.otf"));
    let graziato = FontRef::try_from_slice(include_bytes!("../caratteri/LiberationSerif-Bold.ttf"));
    if let (Ok(b), Ok(g)) = (bastone, graziato) {
        for (i, v) in INSEGNE.iter().enumerate() {
            let f = match v.carattere {
                Carattere::Bastone => &b,
                Carattere::Graziato => &g,
            };
            let (x0, y0) = ((i % COLONNE) * CASELLA[0], (i / COLONNE) * CASELLA[1]);
            // alto quanto la casella, stretto o largo quanto la parte che la geometria gli riserva
            let alto = CASELLA[1] as f32 * 0.86;
            let largo = |s: PxScale| -> f32 {
                let s = f.as_scaled(s);
                let mut x = 0.0;
                let mut prima = None;
                for c in v.testo.chars() {
                    let id = f.glyph_id(c);
                    if let Some(p) = prima {
                        x += s.kern(p, id);
                    }
                    x += s.h_advance(id);
                    prima = Some(id);
                }
                x
            };
            let naturale = largo(PxScale::from(alto));
            let voluto = v.larghezza() * CASELLA[0] as f32;
            let scala = PxScale {
                x: alto * voluto / naturale.max(1.0),
                y: alto,
            };
            let s = f.as_scaled(scala);
            let mut x = (CASELLA[0] as f32 - voluto) / 2.0;
            let base = (CASELLA[1] as f32 + s.ascent() * 0.72) / 2.0;
            let mut prima = None;
            for c in v.testo.chars() {
                let id = f.glyph_id(c);
                if let Some(p) = prima {
                    x += s.kern(p, id);
                }
                let segno: Glyph = id.with_scale_and_position(scala, point(x, base));
                x += s.h_advance(id);
                prima = Some(id);
                let Some(o) = f.outline_glyph(segno) else {
                    continue;
                };
                let q = o.px_bounds();
                o.draw(|gx, gy, copre| {
                    let (px, py) = (q.min.x as i32 + gx as i32, q.min.y as i32 + gy as i32);
                    if (0..CASELLA[0] as i32).contains(&px) && (0..CASELLA[1] as i32).contains(&py)
                    {
                        let k = (y0 + py as usize) * l + x0 + px as usize;
                        p[k] = p[k].max((copre * 255.0) as u8);
                    }
                });
            }
        }
    }
    let mut dati = p.clone();
    let (mut w, mut h) = (l, a);
    for _ in 1..LIVELLI {
        let (w2, h2) = (w / 2, h / 2);
        let mut q = vec![0u8; w2 * h2];
        for y in 0..h2 {
            for x in 0..w2 {
                let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(i, j)| p[(y * 2 + j) * w + x * 2 + i] as u32)
                    .sum();
                q[y * w2 + x] = (s / 4) as u8;
            }
        }
        dati.extend_from_slice(&q);
        p = q;
        (w, h) = (w2, h2);
    }
    let mut i = immagine_vuota(
        l,
        a,
        1,
        TextureFormat::R8Unorm,
        false,
        TextureUsages::empty(),
    );
    i.texture_descriptor.mip_level_count = LIVELLI;
    i.sampler = campionatore(false, 1);
    i.data = Some(dati);
    i
}

fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mat: Res<Materiali>,
    mut muri: ResMut<Assets<MuroCasa>>,
    mut vetri: ResMut<Assets<VetroCasa>>,
    mut immagini: ResMut<Assets<Image>>,
) {
    commands.insert_resource(MaterialiCase {
        muri: muri.add(MuroCasa::nuovo(&comune, mat.strati.clone())),
        vetri: vetri.add(VetroCasa::nuovo(&comune, immagini.add(tavola()))),
    });
}

pub struct CasePlugin;

impl Plugin for CasePlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "case.wesl");
        crate::shader!(app, libreria "vetro_tavola.wesl");
        crate::shader!(app, libreria "negozi.wesl");
        crate::shader!(app, libreria "case_prima.wesl");
        crate::shader!(app, "casa.wesl");
        crate::shader!(app, "vetro.wesl");
        crate::shader!(app, "vetro_prima.wesl");
        app.add_plugins((
            MaterialPlugin::<MuroCasa>::default(),
            MaterialPlugin::<VetroCasa>::default(),
        ))
        .add_systems(PostStartup, prepara);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn la_tavola_ha_tutte_le_scritte() {
        let i = tavola();
        let l = CASELLA[0] * COLONNE;
        assert_eq!(INSEGNE.len(), 60, "vetro_tavola.wesl conta 30 righe da 2");
        let d = i.data.unwrap();
        #[allow(clippy::needless_range_loop)]
        for k in 0..INSEGNE.len() {
            let (x0, y0) = ((k % COLONNE) * CASELLA[0], (k / COLONNE) * CASELLA[1]);
            let pieni = (0..CASELLA[1])
                .flat_map(|y| (0..CASELLA[0]).map(move |x| (y0 + y) * l + x0 + x))
                .filter(|q| d[*q] > 128)
                .count();
            assert!(pieni > 800, "{}: {pieni}", INSEGNE[k].testo);
        }
    }
}
