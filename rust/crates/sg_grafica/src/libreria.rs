//! Libreria dei materiali: due pile di immagini (colore + altezza, normale + ruvidità + occlusione) con uno strato
//! per materiale. Tutto il mondo usa le stesse due pile, così la scheda video non deve cambiare immagini tra un oggetto e l'altro.
//!
//! Le immagini nascono da foto CC0 di Poly Haven e ambientCG (vedi `rust/ASSET_LICENZE.md`) e le prepara
//! `strumenti/sg_materiali`. Se il file manca, il gioco parte lo stesso con tinte piatte.

use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bitcode::{Decode, Encode};

pub use sg_forme::strato::Strato;

/// Contenuto del file `materiali.sgm` preparato da `sg_materiali`.
#[derive(Encode, Decode)]
pub struct FileMateriali {
    pub lato: u32,
    pub livelli: u32,
    /// Per ogni strato (ordine di [`Strato::TUTTI`]) i livelli uno dopo l'altro, BC7.
    pub colore: Vec<Vec<u8>>,
    pub rilievo: Vec<Vec<u8>>,
}

/// Le due pile, se chi avvia il gioco le ha già caricate.
#[derive(Resource, Clone)]
pub struct ImmaginiMateriali {
    pub colore: Handle<Image>,
    pub rilievo: Handle<Image>,
}

fn pila(lato: u32, livelli: u32, dati: Vec<u8>, formato: TextureFormat) -> Image {
    let n = Strato::TUTTI.len();
    let mut i = crate::comune::immagine_vuota(
        lato as usize,
        lato as usize,
        n,
        formato,
        true,
        TextureUsages::empty(),
    );
    i.texture_descriptor.mip_level_count = livelli;
    i.sampler = crate::comune::campionatore(true, 8);
    i.data = Some(dati);
    i
}

/// Dal file preparato alle immagini.
pub fn materiali_da_file(f: FileMateriali) -> Option<(Image, Image)> {
    let n = Strato::TUTTI.len();
    if f.colore.len() != n || f.rilievo.len() != n {
        return None;
    }
    Some((
        pila(f.lato, f.livelli, f.colore.concat(), TextureFormat::Bc7RgbaUnormSrgb),
        pila(f.lato, f.livelli, f.rilievo.concat(), TextureFormat::Bc7RgbaUnorm),
    ))
}

/// Tinte piatte di riserva.
pub fn materiali_grezzi() -> (Image, Image) {
    let (mut c, mut r) = (Vec::new(), Vec::new());
    for s in Strato::TUTTI {
        let t = s.tinta();
        for _ in 0..16 {
            c.extend_from_slice(&[t[0], t[1], t[2], 128]);
            r.extend_from_slice(&[128, 128, 200, 255]);
        }
    }
    (
        pila(4, 1, c, TextureFormat::Rgba8UnormSrgb),
        pila(4, 1, r, TextureFormat::Rgba8Unorm),
    )
}

/// Tabella per gli shader: x = ripetizioni per metro, y = porosità, z e w liberi.
pub fn tabella_strati() -> Vec<[f32; 4]> {
    Strato::TUTTI
        .iter()
        .map(|s| [1.0 / s.misura(), s.porosa(), 0.0, 0.0])
        .collect()
}
