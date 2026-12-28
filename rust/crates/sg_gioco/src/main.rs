//! Swissgass.
//!
//! ```text
//! swissgass                                   gioca
//! swissgass --foto CARTELLA [ID,ID…] [--misura 960x540] [--scala 0.67] [--attesa 24]
//! ```
use anyhow::Context;
use bevy::math::UVec2;
use sg_gioco::{app, scatti::Opzioni};
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let dopo = |nome: &str| {
        arg.iter()
            .position(|a| a == nome)
            .and_then(|i| arg.get(i + 1))
            .cloned()
    };
    if let Some(cartella) = dopo("--foto") {
        let misura = dopo("--misura").unwrap_or_else(|| "960x540".into());
        let (l, a) = misura.split_once('x').context("misura: LARGHEZZAxALTEZZA")?;
        let quali = arg
            .iter()
            .position(|a| a == "--foto")
            .and_then(|i| arg.get(i + 2))
            .filter(|q| !q.starts_with("--"))
            .map(|q| q.split(',').map(str::to_string).collect())
            .unwrap_or_default();
        return app::fotografa(Opzioni {
            inquadrature: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../tools/grafica/inquadrature.json"),
            quali,
            cartella: cartella.into(),
            misura: UVec2::new(l.parse()?, a.parse()?),
            scala: dopo("--scala").map_or(Ok(0.67), |s| s.parse())?,
            attesa: dopo("--attesa").map_or(Ok(24), |s| s.parse())?,
        });
    }
    app::gioca();
    Ok(())
}
