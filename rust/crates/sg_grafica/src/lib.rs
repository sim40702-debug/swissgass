//! Grafica di Swissgass: cielo, luce, materiali, nuvole, upscaling e colore finale.

pub mod ambiente;
pub mod arredo;
pub mod case;
pub mod cielo;
pub mod comune;
pub mod dietro;
pub mod effetti;
pub mod finale;
pub mod look;
pub mod foschia;
pub mod fuoco;
pub mod libreria;
pub mod mappe;
pub mod materiali;
pub mod mosso;
pub mod nuvole;
pub mod regole;
pub mod shader;
pub mod tavola;
pub mod temporale;
pub mod verde;
pub mod vita;

use bevy::prelude::*;

/// Tutta la grafica. Va aggiunta dopo `DefaultPlugins`.
pub struct GraficaPlugin;

impl Plugin for GraficaPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            comune::ComunePlugin,
            nuvole::NuvolePlugin,
            materiali::MaterialiPlugin,
            verde::VerdePlugin,
            case::CasePlugin,
            arredo::ArredoPlugin,
            vita::VitaPlugin,
            temporale::TemporalePlugin,
            finale::FinalePlugin,
            dietro::DietroPlugin,
            effetti::EffettiPlugin,
            foschia::FoschiaPlugin,
            mosso::MossoPlugin,
            fuoco::FuocoPlugin,
        ));
    }
}
