//! I materiali del mondo. Tutti usano lo stesso modello di luce (`shaders/luce.wesl`).

use crate::comune::{Comune, immagine_vuota};
use crate::materiale_mondo;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat, TextureUsages,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

materiale_mondo! {
    /// La volta del cielo: sole, luna, stelle, nuvole. Un solo triangolo grande quanto lo schermo, dietro a tutto.
    MaterialeCielo {}
}

impl Material for MaterialeCielo {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/volta.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/volta.wesl".into()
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
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descrizione.primitive.cull_mode = None;
        if let Some(d) = &mut descrizione.depth_stencil {
            d.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

materiale_mondo! {
    /// Superficie generica: case, muri, arredo, marciapiedi.
    /// UV0 = metri; UV1 = (strato, parametro); colore del vertice = tinta (rgb) e occlusione (a).
    Superficie {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
    }
}

impl Material for Superficie {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/superficie.wesl".into()
    }
}

materiale_mondo! {
    /// Il terreno: materiali scelti da uso del suolo, bosco, pendenza e quota; la foto aerea dà solo il colore d'insieme.
    Terreno {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
        #[texture(11)]
        foto: Handle<Image>,
        #[texture(12)]
        suolo: Handle<Image>,
        #[texture(13)]
        lontano: Handle<Image>,
    }
}

impl Material for Terreno {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/terreno.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/terreno.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/terreno_prima.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

materiale_mondo! {
    /// Asfalto con usura, segnaletica, bordi che si sbriciolano nella ghiaia e nel prato, acqua e pozze.
    /// Attributi: vedi `sg_forme::strade`.
    MaterialeStrada {
        #[storage(10, read_only)]
        strati: Handle<ShaderBuffer>,
        #[texture(11)]
        foto: Handle<Image>,
        #[texture(12)]
        suolo: Handle<Image>,
        #[texture(13)]
        lontano: Handle<Image>,
    }
}

impl Material for MaterialeStrada {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/strada.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Velocità della corrente nel piano (x, z), m/s.
pub const CORRENTE: bevy::mesh::MeshVertexAttribute = bevy::mesh::MeshVertexAttribute::new(
    "Corrente",
    7_340_021_553,
    bevy::render::render_resource::VertexFormat::Float32x2,
);

materiale_mondo! {
    /// Acqua di laghi e fiumi. Si disegna dopo il resto e legge ciò che ha dietro.
    MaterialeAcqua {}
}

impl Material for MaterialeAcqua {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/acqua.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/acqua.wesl".into()
    }
    fn reads_view_transmission_texture(&self) -> bool {
        true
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
        let l = forma.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            CORRENTE.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
        ])?;
        descrizione.vertex.buffers = vec![l];
        descrizione.primitive.cull_mode = None;
        Ok(())
    }
}

/// Valori di un materiale di moto, auto o pilota (presi dal modello).
#[derive(Clone, Copy, Debug, Default, bevy::render::render_resource::ShaderType)]
pub struct DatiCarrozzeria {
    pub colore: Vec4,
    /// x ruvidità, y metallo, z vernice trasparente, w quanto conta la normale (0 = niente immagine).
    pub finitura: Vec4,
    /// rgb luce propria in cd/m², w = 1 se c'è l'immagine ruvidità/metallo.
    pub luce: Vec4,
}

materiale_mondo! {
    /// Veicoli e piloti.
    Carrozzeria {
        #[uniform(10)]
        dati: DatiCarrozzeria,
        #[texture(11)]
        #[sampler(12)]
        colore: Option<Handle<Image>>,
        #[texture(13)]
        normale: Option<Handle<Image>>,
        #[texture(14)]
        orm: Option<Handle<Image>>,
    }
}

impl Material for Carrozzeria {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/carrozzeria.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        // i vetri: il riflesso resta pieno anche dove il vetro non copre niente
        if self.dati.colore.w < 0.99 {
            AlphaMode::Premultiplied
        } else {
            AlphaMode::Opaque
        }
    }
}

/// Mappe del suolo attorno alla telecamera: le riempie `sg_mondo` man mano che arrivano i tasselli.
#[derive(Resource, Clone)]
pub struct MappeSuolo {
    /// Colore d'insieme (BC1), 8 x 8 tasselli che si ripetono: il tassello (ix, iz) sta nel riquadro (ix mod 8, iz mod 8).
    pub foto: Handle<Image>,
    /// R bosco, G uso del suolo, B abitato, A libero; 125 celle per tassello, stessi riquadri.
    pub suolo: Handle<Image>,
    /// Colore (rgb) e bosco (a) a 24 m, stessa finestra della mappa lontana.
    pub lontano: Handle<Image>,
}

pub const RIQUADRI: usize = 8;
/// Livelli della foto: da 256 a 4 punti per tassello.
pub const LIVELLI_FOTO: u32 = 7;

/// Un esemplare per tipo, condiviso da tutto il mondo.
#[derive(Resource, Clone)]
pub struct Materiali {
    pub superficie: Handle<Superficie>,
    pub terreno: Handle<Terreno>,
    pub strada: Handle<MaterialeStrada>,
    pub acqua: Handle<MaterialeAcqua>,
    pub strati: Handle<ShaderBuffer>,
}

#[allow(clippy::too_many_arguments)]
fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    mut cieli: ResMut<Assets<MaterialeCielo>>,
    mut superfici: ResMut<Assets<Superficie>>,
    mut tamponi: ResMut<Assets<ShaderBuffer>>,
    mut forme: ResMut<Assets<Mesh>>,
    mut terreni: ResMut<Assets<Terreno>>,
    mut strade: ResMut<Assets<MaterialeStrada>>,
    mut acque: ResMut<Assets<MaterialeAcqua>>,
    mut immagini: ResMut<Assets<Image>>,
) {
    let lato_foto = sg_dati::formato::FOTO_LATO * RIQUADRI;
    let lato_suolo = sg_dati::formato::MASCHERA_LATO * RIQUADRI;
    let nessuno = TextureUsages::empty();
    let mappe = MappeSuolo {
        foto: immagini.add({
            let mut i = immagine_vuota(
                lato_foto,
                lato_foto,
                1,
                TextureFormat::Bc1RgbaUnormSrgb,
                true,
                nessuno,
            );
            i.texture_descriptor.mip_level_count = LIVELLI_FOTO;
            i
        }),
        suolo: immagini.add(immagine_vuota(
            lato_suolo,
            lato_suolo,
            1,
            TextureFormat::Rgba8Unorm,
            true,
            nessuno,
        )),
        lontano: immagini.add(immagine_vuota(
            crate::comune::LATO_MAPPA,
            crate::comune::LATO_MAPPA,
            1,
            TextureFormat::Rgba8UnormSrgb,
            false,
            nessuno,
        )),
    };
    let strati = tamponi.add(ShaderBuffer::new(
        crate::libreria::tabella_strati(),
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ));
    commands.spawn((
        Name::new("cielo"),
        Mesh3d(forme.add(Triangle3d::new(
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(3.0, -1.0, 0.0),
            Vec3::new(-1.0, 3.0, 0.0),
        ))),
        MeshMaterial3d(cieli.add(MaterialeCielo::nuovo(&comune))),
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.insert_resource(Materiali {
        superficie: superfici.add(Superficie::nuovo(&comune, strati.clone())),
        terreno: terreni.add(Terreno::nuovo(
            &comune,
            strati.clone(),
            mappe.foto.clone(),
            mappe.suolo.clone(),
            mappe.lontano.clone(),
        )),
        strada: strade.add(MaterialeStrada::nuovo(
            &comune,
            strati.clone(),
            mappe.foto.clone(),
            mappe.suolo.clone(),
            mappe.lontano.clone(),
        )),
        acqua: acque.add(MaterialeAcqua::nuovo(&comune)),
        strati,
    });
    commands.insert_resource(mappe);
}

pub struct MaterialiPlugin;

impl Plugin for MaterialiPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "strati.wesl");
        crate::shader!(app, "volta.wesl");
        crate::shader!(app, "superficie.wesl");
        crate::shader!(app, libreria "livelli.wesl");
        crate::shader!(app, libreria "suolo.wesl");
        crate::shader!(app, "terreno.wesl");
        crate::shader!(app, "terreno_prima.wesl");
        crate::shader!(app, "strada.wesl");
        crate::shader!(app, "acqua.wesl");
        crate::shader!(app, "carrozzeria.wesl");
        app.add_plugins((
            MaterialPlugin::<MaterialeCielo>::default(),
            MaterialPlugin::<Superficie>::default(),
            MaterialPlugin::<Terreno>::default(),
            MaterialPlugin::<MaterialeStrada>::default(),
            MaterialPlugin::<MaterialeAcqua>::default(),
            MaterialPlugin::<Carrozzeria>::default(),
        ))
        .add_systems(Startup, prepara);
    }
}
