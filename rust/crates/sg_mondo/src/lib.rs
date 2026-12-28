//! Il mondo attorno a chi gioca: legge i tasselli, costruisce le geometrie in secondo piano e tiene il giusto livello
//! di dettaglio a ogni distanza. Il mondo è uno solo: le regioni sono solo file diversi da cui arrivano i tasselli.

pub mod acque;
pub mod arredo;
pub mod case;
pub mod luci;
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

/// Con la variabile `SG_LENTI=ms` scrive i sistemi che in un fotogramma durano di più. Si tiene vivo fino alla fine del sistema.
pub struct Orologio(Option<(&'static str, std::time::Instant, f32)>);

impl Orologio {
    pub fn di(nome: &'static str) -> Self {
        static SOGLIA: std::sync::LazyLock<Option<f32>> =
            std::sync::LazyLock::new(|| std::env::var("SG_LENTI").ok()?.parse().ok());
        Self(SOGLIA.map(|s| (nome, std::time::Instant::now(), s)))
    }
}

impl Drop for Orologio {
    fn drop(&mut self) {
        if let Some((nome, t, soglia)) = &self.0 {
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            if ms > *soglia {
                println!("lento: {nome} {ms:.1} ms");
            }
        }
    }
}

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
