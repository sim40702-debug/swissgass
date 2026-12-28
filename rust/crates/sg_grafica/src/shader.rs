//! Registrazione degli shader. In sviluppo, con la variabile `SG_SHADER=cartella`, si leggono dal disco: si prova una
//! modifica senza ricompilare il gioco.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

/// Mette uno shader tra le risorse incorporate con il percorso `embedded://sg_grafica/shaders/<nome>`.
pub fn registra(app: &mut App, nome: &str, incorporato: &'static [u8]) {
    let da_disco = std::env::var("SG_SHADER")
        .ok()
        .and_then(|c| std::fs::read(Path::new(&c).join(nome)).ok());
    let dentro = PathBuf::from("sg_grafica/shaders").join(nome);
    let registro = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
    match da_disco {
        Some(d) => registro.insert_asset(dentro.clone(), &dentro, d),
        None => registro.insert_asset(dentro.clone(), &dentro, incorporato),
    }
}

/// Come [`registra`], e lo carica subito per sempre: serve ai moduli importati da altri shader.
pub fn libreria(app: &mut App, nome: &str, incorporato: &'static [u8]) {
    registra(app, nome, incorporato);
    let h: Handle<Shader> = app
        .world()
        .resource::<AssetServer>()
        .load(format!("embedded://sg_grafica/shaders/{nome}"));
    std::mem::forget(h);
}

/// `shader!(app, "nome.wesl")` registra, `shader!(app, libreria "nome.wesl")` registra e carica.
#[macro_export]
macro_rules! shader {
    ($app:expr, libreria $n:literal) => {
        $crate::shader::libreria($app, $n, include_bytes!(concat!("shaders/", $n)))
    };
    ($app:expr, $n:literal) => {
        $crate::shader::registra($app, $n, include_bytes!(concat!("shaders/", $n)))
    };
}
