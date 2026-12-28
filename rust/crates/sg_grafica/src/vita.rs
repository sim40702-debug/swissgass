//! Il materiale di tutto ciò che vive: veicoli, persone, uccelli, barche. Uno solo per tutti: la scheda video disegna
//! insieme le copie della stessa geometria, e ogni copia ha colori, luci e movimento nel suo [`Segno`] (`MeshTag`).

use crate::comune::Comune;
use crate::materiale_mondo;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

materiale_mondo! {
    /// Attributi: posizione, normale, uv, uv1 = (perno, parte), colore (radice del lineare) con l'ombra in alfa.
    Vita {
        #[storage(10, read_only)]
        tavola: Handle<ShaderBuffer>,
    }
}

impl Material for Vita {
    fn vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vita.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vita.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/vita_prima.wesl".into()
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // la profondità non scarta le facce di dietro: qui si fa lo stesso, se no resterebbero buchi
        d.primitive.cull_mode = None;
        Ok(())
    }
}

materiale_mondo! {
    /// La schiuma dietro alle barche.
    Scia {}
}

impl Material for Scia {
    fn fragment_shader() -> ShaderRef {
        "embedded://sg_grafica/shaders/scia.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// Primo perno delle persone: prima ci sono le ruote degli otto mezzi, quattro ciascuno.
pub const PERNO_GENTE: usize = 33;
const PERNI: usize = PERNO_GENTE + 16;

/// Il numero di una copia. I bit sono spiegati in `shaders/vita_posa.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Segno(pub u32);

impl Segno {
    /// `fatti` = metri percorsi, per far girare le ruote; `sterzo` in radianti, positivo a sinistra.
    pub fn mezzo(
        colore: u8,
        caso: u8,
        fari: bool,
        stop: bool,
        freccia: i8,
        fatti: f64,
        raggio: f64,
        sterzo: f64,
    ) -> Self {
        let quinto = std::f64::consts::TAU / 5.0;
        let giro = (fatti / raggio).rem_euclid(quinto) / quinto;
        let gira = ((sterzo.clamp(-0.6, 0.6) + 0.6) / 1.2 * 127.0).round() as u32;
        Self(
            u32::from(colore & 31)
                | u32::from(fari) << 5
                | u32::from(stop) << 6
                | u32::from(freccia > 0) << 7
                | u32::from(freccia < 0) << 8
                | ((giro * 255.0) as u32 & 255) << 9
                | gira << 17
                | u32::from(caso & 15) << 24,
        )
    }
    /// `fase` 0-1 del passo, `passo` 0-1 = quanto è lungo (0 = fermo), `ombrello` = colore 0-7 se è aperto.
    pub fn persona(
        sopra: u8,
        sotto: u8,
        testa: u8,
        fase: f32,
        passo: f32,
        ombrello: Option<u8>,
    ) -> Self {
        Self(
            1 << 31
                | u32::from(sopra & 31)
                | u32::from(sotto & 31) << 5
                | u32::from(testa & 7) << 10
                | ((fase.rem_euclid(1.0) * 255.0) as u32 & 255) << 13
                | ((passo.clamp(0.0, 1.0) * 15.0).round() as u32) << 21
                | ombrello.map_or(0, |c| 1 << 25 | u32::from(c & 7) << 26),
        )
    }
    /// `apre` 0 = ali chiuse.
    pub fn uccello(fase: f32, apre: f32) -> Self {
        Self(
            1 << 31
                | 1 << 29
                | ((fase.rem_euclid(1.0) * 255.0) as u32 & 255) << 13
                | ((apre.clamp(0.0, 1.0) * 15.0).round() as u32) << 21,
        )
    }
}

#[derive(Resource, Clone)]
pub struct MaterialiVita {
    pub vita: Handle<Vita>,
    pub scia: Handle<Scia>,
}

/// Colori e perni, dati da chi conosce i modelli prima dell'avvio.
#[derive(Resource, Clone, Default)]
pub struct TavolaVita {
    /// sRGB 0xRRGGBB.
    pub carrozzerie: [u32; 32],
    pub vestiti: [u32; 32],
    /// Numero del perno e posizione nel modello (metri, assi del gioco).
    pub perni: Vec<(usize, Vec3)>,
}

fn prepara(
    mut commands: Commands,
    comune: Res<Comune>,
    tavola: Option<Res<TavolaVita>>,
    mut tamponi: ResMut<Assets<ShaderBuffer>>,
    mut materiali: ResMut<Assets<Vita>>,
    mut scie: ResMut<Assets<Scia>>,
) {
    let t = tavola.map(|t| t.clone()).unwrap_or_default();
    let mut dati = vec![Vec4::ZERO; 64 + PERNI];
    for (d, c) in dati.iter_mut().zip(t.carrozzerie.iter().chain(&t.vestiti)) {
        let c = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, *c as u8).to_linear();
        *d = Vec4::new(c.red, c.green, c.blue, 1.0);
    }
    for (i, p) in t.perni {
        if i < PERNI {
            dati[64 + i] = p.extend(0.0);
        }
    }
    let tampone = tamponi.add(ShaderBuffer::new(dati, RenderAssetUsages::RENDER_WORLD));
    commands.insert_resource(MaterialiVita {
        vita: materiali.add(Vita::nuovo(&comune, tampone)),
        scia: scie.add(Scia::nuovo(&comune)),
    });
}

pub struct VitaPlugin;

impl Plugin for VitaPlugin {
    fn build(&self, app: &mut App) {
        crate::shader!(app, libreria "vita_posa.wesl");
        crate::shader!(app, "vita.wesl");
        crate::shader!(app, "vita_prima.wesl");
        crate::shader!(app, "scia.wesl");
        app.add_plugins((
            MaterialPlugin::<Vita>::default(),
            MaterialPlugin::<Scia>::default(),
        ))
        .add_systems(Startup, prepara);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn i_bit_non_si_pestano() {
        let tutto = Segno::mezzo(31, 15, true, true, 1, 0.3749, 0.3, 0.6).0;
        assert_eq!(tutto >> 28, 0, "un mezzo non è una persona");
        assert_eq!((tutto >> 17) & 127, 127);
        assert_eq!(
            (Segno::mezzo(0, 0, false, false, 0, 0.0, 0.3, 0.0).0 >> 17) & 127,
            64
        );
        let p = Segno::persona(31, 31, 7, 0.999, 1.0, Some(7)).0;
        assert_eq!((p >> 29) & 3, 0, "una persona non è un uccello");
        assert_eq!((p >> 26) & 7, 7);
        assert_eq!((Segno::uccello(0.5, 1.0).0 >> 29) & 3, 1);
    }
}
