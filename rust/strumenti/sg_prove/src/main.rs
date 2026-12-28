//! Prove automatiche.
//!
//! ```text
//! sg_prove confronta CARTELLA_NUOVE CARTELLA_USCITA   affianca ogni foto nuova a quella della 0.18.0 in Alta
//! ```
//! Le foto nuove le fa il gioco: `swissgass --foto CARTELLA`.

use anyhow::{Context, Result, bail};
use image::{RgbImage, imageops};
use std::path::{Path, PathBuf};

fn vecchia(id: &str) -> Option<PathBuf> {
    let radice = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/grafica/dopo");
    // le due con la neve non esistevano in Alta: rifatte con `misura.mjs` e messe qui accanto
    let rifatte = Path::new(env!("CARGO_MANIFEST_DIR")).join("vecchie");
    [rifatte, radice.join("alta")]
        .iter()
        .map(|c| c.join(format!("{id}.jpg")))
        .find(|p| p.is_file())
}

fn confronta(nuove: &Path, uscita: &Path) -> Result<()> {
    std::fs::create_dir_all(uscita)?;
    let mut file: Vec<PathBuf> = std::fs::read_dir(nuove)
        .with_context(|| nuove.display().to_string())?
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    file.sort();
    for f in file {
        let id = f
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let n = image::open(&f)?.to_rgb8();
        let (l, a) = n.dimensions();
        let mut foglio = RgbImage::new(l * 2 + 8, a);
        if let Some(v) = vecchia(&id) {
            let v = image::open(v)?.to_rgb8();
            imageops::overlay(
                &mut foglio,
                &imageops::resize(&v, l, a, imageops::FilterType::Lanczos3),
                0,
                0,
            );
        }
        imageops::overlay(&mut foglio, &n, l as i64 + 8, 0);
        let o = uscita.join(format!("{id}.jpg"));
        foglio.save(&o)?;
        println!("{}", o.display());
    }
    Ok(())
}

fn main() -> Result<()> {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    match arg
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["confronta", nuove, uscita] => confronta(Path::new(nuove), Path::new(uscita)),
        _ => bail!("uso: sg_prove confronta CARTELLA_NUOVE CARTELLA_USCITA"),
    }
}
