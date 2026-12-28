//! Dove stanno i dati e le risorse.

use std::path::PathBuf;

fn cerca(variabile: &str, nome: &str) -> PathBuf {
    if let Ok(v) = std::env::var(variabile) {
        return PathBuf::from(v);
    }
    let accanto = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join(nome)));
    // app di macOS: Contents/MacOS/Swissgass e Contents/Resources/dati
    let nel_mac = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.parent()?.join("Resources").join(nome)));
    // accanto al programma (gioco installato), poi nella cartella di lavoro, poi nella repository
    let prove = [
        accanto,
        nel_mac,
        Some(PathBuf::from(nome)),
        Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(nome),
        ),
    ];
    prove
        .into_iter()
        .flatten()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(nome))
}

/// Pacchetti delle regioni (`.sgr`) e orizzonte.
pub fn dati() -> PathBuf {
    cerca("SG_DATI", "dati")
}

/// Materiali, modelli, suoni.
pub fn risorse() -> PathBuf {
    cerca("SG_RISORSE", "risorse")
}
