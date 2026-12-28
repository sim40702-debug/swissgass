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

/// Millisecondi di processore usati finora dal filo che chiama. A differenza dell'orologio non contano le attese né gli altri
/// programmi. Solo su Linux, per le misure; altrove 0.
pub fn processore_ms() -> f64 {
    // primo numero: nanosecondi passati a lavorare
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split(' ').next()?.parse::<f64>().ok())
        .map_or(0.0, |ns| ns / 1e6)
}

/// Con la variabile `SG_LENTI=ms` scrive i sistemi che in un fotogramma usano più processore. Si tiene vivo fino alla fine
/// del sistema.
pub struct Orologio(Option<(&'static str, f64, f64)>);

impl Orologio {
    pub fn di(nome: &'static str) -> Self {
        static SOGLIA: std::sync::LazyLock<Option<f64>> =
            std::sync::LazyLock::new(|| std::env::var("SG_LENTI").ok()?.parse().ok());
        Self(SOGLIA.map(|s| (nome, processore_ms(), s)))
    }
}

impl Drop for Orologio {
    fn drop(&mut self) {
        if let Some((nome, t, soglia)) = &self.0 {
            let ms = processore_ms() - t;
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
