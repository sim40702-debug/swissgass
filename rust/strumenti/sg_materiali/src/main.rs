//! Comprime in BC7 le immagini preparate da `scarica.py` e scrive `risorse/materiali.sgm`.
//!
//! ```text
//! sg_materiali CARTELLA_PRONTI USCITA.sgm
//! sg_materiali leggeri materiali.sgm materiali_base.sgm    senza il livello più grande (512 punti): un quarto del peso
//! ```

use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use sg_dati::formato::FileMateriali;
use sg_forme::strato::Strato;
use std::path::Path;

fn lineare(v: u8) -> f32 {
    let x = v as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb(x: f32) -> u8 {
    let y = if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Livello più piccolo. Il colore si media in luce vera; le normali accorciate dalla media diventano ruvidità.
fn riduci(da: &[u8], lato: usize, colore: bool) -> Vec<u8> {
    let m = lato / 2;
    let mut v = vec![0u8; m * m * 4];
    for y in 0..m {
        for x in 0..m {
            let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| {
                let i = ((y * 2 + b) * lato + x * 2 + a) * 4;
                [da[i], da[i + 1], da[i + 2], da[i + 3]]
            });
            let o = (y * m + x) * 4;
            if colore {
                for k in 0..3 {
                    v[o + k] = srgb(q.iter().map(|p| lineare(p[k])).sum::<f32>() / 4.0);
                }
                v[o + 3] = (q.iter().map(|p| p[3] as u32).sum::<u32>() / 4) as u8;
            } else {
                let mut n = [0.0f32; 3];
                let mut r = 0.0;
                let mut ao = 0.0;
                for p in &q {
                    let (a, b) = (p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0);
                    n[0] += a / 4.0;
                    n[1] += b / 4.0;
                    n[2] += (1.0 - a * a - b * b).max(0.0).sqrt() / 4.0;
                    r += (p[2] as f32 / 255.0).powi(2) / 4.0;
                    ao += p[3] as f32 / 255.0 / 4.0;
                }
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-4);
                let sparse = ((1.0 - l) * 0.9).max(0.0);
                v[o] = ((n[0] / l + 1.0) * 127.5 + 0.5) as u8;
                v[o + 1] = ((n[1] / l + 1.0) * 127.5 + 0.5) as u8;
                v[o + 2] = ((r + sparse).sqrt().min(1.0) * 255.0 + 0.5) as u8;
                v[o + 3] = (ao * 255.0 + 0.5) as u8;
            }
        }
    }
    v
}

fn comprimi(mut dati: Vec<u8>, lato: usize, livelli: u32, colore: bool) -> Vec<u8> {
    let mut v = Vec::new();
    let mut l = lato;
    for k in 0..livelli {
        let s = intel_tex_2::RgbaSurface {
            data: &dati,
            width: l as u32,
            height: l as u32,
            stride: l as u32 * 4,
        };
        v.extend(intel_tex_2::bc7::compress_blocks(
            &intel_tex_2::bc7::alpha_fast_settings(),
            &s,
        ));
        if k + 1 < livelli {
            dati = riduci(&dati, l, colore);
            l /= 2;
        }
    }
    v
}

/// Il file che sta nell'installatore: gli stessi materiali senza il livello da 1024 punti.
fn leggeri(da: &Path, a: &Path) -> Result<()> {
    let mut f: FileMateriali = sg_dati::pacchetto::leggi_valore(da)?;
    ensure!(f.livelli > 1, "{}: un livello solo", da.display());
    // BC7: un byte per punto
    let primo = (f.lato * f.lato) as usize;
    for v in f.colore.iter_mut().chain(&mut f.rilievo) {
        v.drain(..primo);
    }
    f.lato /= 2;
    f.livelli -= 1;
    sg_dati::pacchetto::scrivi_valore(a, &f)?;
    println!(
        "{}: {:.1} MB",
        a.display(),
        std::fs::metadata(a)?.len() as f64 / 1e6
    );
    Ok(())
}

fn main() -> Result<()> {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    if let ["leggeri", da, a] = arg
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        return leggeri(Path::new(da), Path::new(a));
    }
    ensure!(
        arg.len() == 2,
        "uso: sg_materiali CARTELLA_PRONTI USCITA.sgm"
    );
    let dir = Path::new(&arg[0]);
    let lato = 1024usize;
    // fino a 4 x 4: sotto, i blocchi non esistono
    let livelli = 9u32;
    let fatti: Vec<(Vec<u8>, Vec<u8>)> = Strato::TUTTI
        .par_iter()
        .map(|s| {
            let leggi = |suffisso: &str| -> Result<Vec<u8>> {
                let f = dir.join(format!("{}_{suffisso}.png", s.chiave()));
                let i = image::open(&f)
                    .with_context(|| f.display().to_string())?
                    .to_rgba8();
                ensure!(
                    i.width() as usize == lato && i.height() as usize == lato,
                    "{}: misura sbagliata",
                    f.display()
                );
                Ok(i.into_raw())
            };
            Ok((
                comprimi(leggi("a")?, lato, livelli, true),
                comprimi(leggi("b")?, lato, livelli, false),
            ))
        })
        .collect::<Result<_>>()?;
    let (colore, rilievo) = fatti.into_iter().unzip();
    let f = FileMateriali {
        lato: lato as u32,
        livelli,
        colore,
        rilievo,
    };
    sg_dati::pacchetto::scrivi_valore(Path::new(&arg[1]), &f)?;
    println!(
        "{}: {} strati, {:.1} MB",
        arg[1],
        Strato::TUTTI.len(),
        std::fs::metadata(&arg[1])?.len() as f64 / 1e6
    );
    Ok(())
}
