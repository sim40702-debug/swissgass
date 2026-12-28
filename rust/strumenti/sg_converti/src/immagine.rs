//! `sg_converti immagine`: guarda dentro a un pacchetto (un pixel ogni 2 o 4 metri), per controllare a occhio.

use crate::foto::sciogli;
use anyhow::{Result, bail, ensure};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{FOTO_LATO, MASCHERA_LATO, Tassello};
use sg_dati::pacchetto::Pacchetto;
use std::path::Path;

const COLORI_USO: [[u8; 3]; 13] = [
    [90, 90, 80],
    [60, 170, 70],
    [150, 200, 90],
    [40, 210, 160],
    [150, 120, 160],
    [200, 170, 140],
    [220, 110, 90],
    [150, 90, 170],
    [120, 60, 60],
    [220, 200, 90],
    [50, 110, 200],
    [240, 240, 240],
    [140, 140, 150],
];

/// Un tassello come quadrato di pixel: (lato, colori).
fn disegna(t: &Tassello, cosa: &str) -> Result<(usize, Vec<[u8; 3]>)> {
    let celle = MASCHERA_LATO * MASCHERA_LATO;
    Ok(match cosa {
        "foto" if t.foto_bc1.is_empty() => (FOTO_LATO, vec![[255, 0, 255]; FOTO_LATO * FOTO_LATO]),
        "foto" => sciogli(&t.foto_bc1, 0),
        "uso" => {
            let mut p: Vec<_> = t
                .uso
                .iter()
                .map(|&u| COLORI_USO[(u as usize).min(12)])
                .collect();
            for &f in &t.fori {
                p[f as usize] = [255, 0, 0];
            }
            (MASCHERA_LATO, p)
        }
        "bosco" => (MASCHERA_LATO, t.bosco.iter().map(|&b| [b; 3]).collect()),
        // rilievo ombreggiato con la luce da nord-ovest
        "quote" => (
            MASCHERA_LATO,
            (0..celle)
                .map(|i| {
                    let (c, r) = (i % MASCHERA_LATO + 1, i / MASCHERA_LATO + 1);
                    let dx = (t.quote.quota(c + 1, r) - t.quote.quota(c - 1, r)) / 8.0;
                    let dz = (t.quote.quota(c, r + 1) - t.quote.quota(c, r - 1)) / 8.0;
                    let l = (dx * dx + dz * dz + 1.0).sqrt();
                    let luce = (dx * 0.5 + dz * 0.5 + 0.707) / l;
                    [(luce.clamp(0.0, 1.0) * 255.0) as u8; 3]
                })
                .collect(),
        ),
        _ => bail!("non so disegnare «{cosa}»: foto, quote, uso, bosco o lontano"),
    })
}

/// Salva in PPM il quadrato che comincia a (x, z), largo `lato` metri (arrotondato ai tasselli).
pub fn salva(percorso: &Path, cosa: &str, [x, z, lato]: [f64; 3], uscita: &Path) -> Result<()> {
    let p = Pacchetto::apri(percorso)?;
    if cosa == "lontano" {
        // tutta la regione, un pixel per punto: il riquadro non conta
        let l = p.regione()?.lontano;
        let mut ppm = format!("P6\n{} {}\n255\n", l.colonne, l.righe).into_bytes();
        ppm.extend(&l.colori);
        std::fs::write(uscita, ppm)?;
        return Ok(());
    }
    let primo = IdTassello::che_contiene(x, z);
    let n = (lato / 500.0).ceil() as usize;
    ensure!((1..=48).contains(&n), "il lato va da 500 a 24000 metri");
    let pixel = if cosa == "foto" {
        FOTO_LATO
    } else {
        MASCHERA_LATO
    };
    let largo = n * pixel;
    let mut immagine = vec![0u8; largo * largo * 3];
    for q in 0..n * n {
        let id = IdTassello::new(primo.ix + (q % n) as i32, primo.iz + (q / n) as i32);
        if !p.contiene(id) {
            continue;
        }
        let (l, colori) = disegna(&p.tassello(id)?, cosa)?;
        for (i, c) in colori.iter().enumerate() {
            let k = ((q / n * l + i / l) * largo + q % n * l + i % l) * 3;
            immagine[k..k + 3].copy_from_slice(c);
        }
    }
    let mut ppm = format!("P6\n{largo} {largo}\n255\n").into_bytes();
    ppm.extend(immagine);
    std::fs::write(uscita, ppm)?;
    Ok(())
}
