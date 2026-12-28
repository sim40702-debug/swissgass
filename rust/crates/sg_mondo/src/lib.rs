//! Il mondo attorno a chi gioca: legge i tasselli, costruisce le geometrie in secondo piano e tiene il giusto livello
//! di dettaglio a ogni distanza. Il mondo è uno solo: le regioni sono solo file diversi da cui arrivano i tasselli.

pub mod acque;
pub mod arredo;
pub mod luci;
pub mod case;
pub mod magazzino;
pub mod mappe;
pub mod orizzonte;
pub mod percorso;
pub mod pezzi;
pub mod regioni;
pub mod spazio;
pub mod verde;
pub mod verde_posti;

use bevy::prelude::*;

pub use magazzino::Magazzino;
pub use pezzi::Mondo;

pub struct MondoPlugin;

impl Plugin for MondoPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            spazio::SpazioPlugin,
            regioni::RegioniPlugin,
            pezzi::PezziPlugin,
            mappe::MappePlugin,
            orizzonte::OrizzontePlugin,
            acque::AcquePlugin,
            verde::VerdePlugin,
            luci::LuciPlugin,
            case::CasePlugin,
            arredo::ArredoPlugin,
        ));
    }
}
