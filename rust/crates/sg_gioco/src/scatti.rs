//! Fotografie automatiche senza finestra: le usano le prove (`sg_prove`) e lo sviluppo.

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::path::PathBuf;

/// Una fotografia da scattare.
#[derive(Clone, Debug)]
pub struct Scatto {
    pub nome: String,
    pub ora: f32,
    pub meteo: String,
    pub occhio: Vec3,
    pub guarda: Vec3,
}

#[derive(Resource)]
pub struct Rullino {
    pub cartella: PathBuf,
    pub misura: UVec2,
    /// Fotogrammi da aspettare prima di scattare (l'upscaling temporale deve riempirsi).
    pub attesa: u32,
    pub scatti: Vec<Scatto>,
    pub attuale: usize,
    pub contati: u32,
    pub in_corso: bool,
}

#[derive(Resource)]
pub struct Pellicola(pub Handle<Image>);

pub fn crea_pellicola(immagini: &mut Assets<Image>, misura: UVec2) -> Handle<Image> {
    let i = Image::new_target_texture(misura.x, misura.y, TextureFormat::Rgba8UnormSrgb, None);
    debug_assert_eq!(
        i.texture_descriptor.size,
        Extent3d {
            width: misura.x,
            height: misura.y,
            depth_or_array_layers: 1
        }
    );
    immagini.add(i)
}

pub fn bersaglio(p: &Pellicola) -> RenderTarget {
    RenderTarget::Image(p.0.clone().into())
}

/// Chiede la fotografia e la salva in PNG.
pub fn scatta(commands: &mut Commands, pellicola: &Pellicola, percorso: PathBuf) {
    commands
        .spawn(Screenshot::image(pellicola.0.clone()))
        .observe(
            move |foto: On<ScreenshotCaptured>, mut rullino: ResMut<Rullino>| {
                match foto.image.clone().try_into_dynamic() {
                    Ok(img) => {
                        if let Err(e) = img.to_rgb8().save(&percorso) {
                            error!("non riesco a salvare {}: {e}", percorso.display());
                        }
                    }
                    Err(e) => error!("fotografia non leggibile: {e}"),
                }
                rullino.in_corso = false;
                rullino.attuale += 1;
                rullino.contati = 0;
            },
        );
}
