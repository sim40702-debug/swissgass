//! Grafica di Swissgass: cielo, luce, materiali, nuvole, upscaling e colore finale.

pub mod ambiente;
pub mod cielo;
pub mod comune;
pub mod dietro;
pub mod finale;
pub mod libreria;
pub mod mappe;
pub mod materiali;
pub mod nuvole;
pub mod shader;
pub mod temporale;

use bevy::prelude::*;

/// Tutta la grafica. Va aggiunta dopo `DefaultPlugins`.
pub struct GraficaPlugin;

impl Plugin for GraficaPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            comune::ComunePlugin,
            nuvole::NuvolePlugin,
            materiali::MaterialiPlugin,
            temporale::TemporalePlugin,
            finale::FinalePlugin,
            dietro::DietroPlugin,
        ));
    }
}
