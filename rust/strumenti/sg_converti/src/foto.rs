//! Foto aeree: da JPEG di 2 x 2 km al colore d'insieme di ogni tassello (BC1 sRGB con tutti i livelli).

use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::FOTO_LATO;
use std::path::Path;

/// Lato di una foto dei dati: 1000 pixel da 2 m.
const LATO_FOTO: usize = 1000;
/// Metri per pixel delle foto di partenza.
pub const METRI: f64 = 2.0;
/// Sotto questa luminosità un pixel è "senza dati" (nero pieno, a parte il rumore del JPEG).
const NERO: u8 = 8;

/// Le foto di tutta la regione in un'immagine sola, un pixel ogni 2 m.
pub struct Mosaico {
    pub lato: usize,
    pub x0: f64,
    pub z0: f64,
    pub rgb: Vec<[u8; 3]>,
    /// Per quadrato di 500 m: c'è la foto?
    pub quadrati: Vec<bool>,
}

/// Pixel per lato di un quadrato da 500 m.
pub const QUADRATO: usize = 250;

impl Mosaico {
    /// Legge `foto_x*_y*.jpg`. `None` se la regione non ha foto.
    pub fn leggi(cartella: &Path, area: [f64; 4]) -> Result<Option<Self>> {
        let per_lato = ((area[1] - area[0]) / (LATO_FOTO as f64 * METRI)).round() as usize;
        let lato = per_lato * LATO_FOTO;
        let mut rgb = vec![[0u8; 3]; lato * lato];
        let mut quante = 0;
        for y in 0..per_lato {
            let righe: Vec<Option<Vec<u8>>> = (0..per_lato)
                .into_par_iter()
                .map(|x| {
                    let f = cartella.join(format!("foto_x{x}_y{y}.jpg"));
                    if !f.exists() {
                        return Ok(None);
                    }
                    let foto = image::open(&f)
                        .with_context(|| format!("la foto {} è rovinata", f.display()))?
                        .into_rgb8();
                    ensure!(
                        foto.dimensions() == (LATO_FOTO as u32, LATO_FOTO as u32),
                        "la foto {} non è 1000 x 1000",
                        f.display()
                    );
                    Ok(Some(foto.into_raw()))
                })
                .collect::<Result<_>>()?;
            for (x, foto) in righe.into_iter().enumerate() {
                let Some(foto) = foto else { continue };
                quante += 1;
                for (r, riga) in foto.as_chunks::<{ LATO_FOTO * 3 }>().0.iter().enumerate() {
                    let i = (y * LATO_FOTO + r) * lato + x * LATO_FOTO;
                    for (c, p) in riga.as_chunks::<3>().0.iter().enumerate() {
                        rgb[i + c] = [p[0], p[1], p[2]];
                    }
                }
            }
        }
        if quante == 0 {
            return Ok(None);
        }
        let n = lato / QUADRATO;
        let quadrati: Vec<bool> = (0..n * n)
            .into_par_iter()
            .map(|q| {
                let (qx, qy) = (q % n * QUADRATO, q / n * QUADRATO);
                let neri = (0..QUADRATO * QUADRATO)
                    .filter(|k| {
                        let p = rgb[(qy + k / QUADRATO) * lato + qx + k % QUADRATO];
                        p.iter().all(|&v| v < NERO)
                    })
                    .count();
                neri * 2 < QUADRATO * QUADRATO
            })
            .collect();
        let mut m = Self {
            lato,
            x0: area[0],
            z0: area[2],
            rgb,
            quadrati,
        };
        m.allarga();
        Ok(Some(m))
    }

    pub fn c_e(&self, c: usize, r: usize) -> bool {
        self.quadrati[r / QUADRATO * (self.lato / QUADRATO) + c / QUADRATO]
    }

    /// Attorno ai quadrati senza foto specchia i pixel validi: ai bordi (e nei filtri di `colore.rs`) non entra il nero.
    fn allarga(&mut self) {
        const ORLO: usize = crate::colore::ORLO;
        let n = self.lato / QUADRATO;
        // verso e distanza del quadrato accanto, se il pixel è vicino a quel bordo
        let vicino = |v: usize, q: usize| -> Option<i64> {
            if v < ORLO && q > 0 {
                Some(-(2 * v as i64 + 1))
            } else if v >= QUADRATO - ORLO && q + 1 < n {
                Some(2 * (QUADRATO - v) as i64 - 1)
            } else {
                None
            }
        };
        for q in (0..n * n)
            .filter(|&q| !self.quadrati[q])
            .collect::<Vec<_>>()
        {
            let (qc, qr) = (q % n, q / n);
            for i in 0..QUADRATO * QUADRATO {
                let (c, r) = (i % QUADRATO, i / QUADRATO);
                let (x, y) = (qc * QUADRATO + c, qr * QUADRATO + r);
                let (dx, dy) = (vicino(c, qc), vicino(r, qr));
                let prove = [dx.map(|d| (d, 0)), dy.map(|d| (0, d)), dx.zip(dy)];
                for (dx, dy) in prove.into_iter().flatten() {
                    let (a, b) = ((x as i64 + dx) as usize, (y as i64 + dy) as usize);
                    if self.c_e(a, b) {
                        self.rgb[y * self.lato + x] = self.rgb[b * self.lato + a];
                        break;
                    }
                }
            }
        }
    }

    /// Colore (lineare) nel punto, con Catmull-Rom: la foto a 2 m passa a 1,95 m senza ammorbidirsi.
    fn colore(&self, x: f64, z: f64) -> [f32; 3] {
        let u = (x - self.x0) / METRI - 0.5;
        let v = (z - self.z0) / METRI - 0.5;
        let (c, r) = (u.floor(), v.floor());
        let pesi = |f: f64| {
            let (f2, f3) = (f * f, f * f * f);
            [
                -0.5 * f + f2 - 0.5 * f3,
                1.0 - 2.5 * f2 + 1.5 * f3,
                0.5 * f + 2.0 * f2 - 1.5 * f3,
                -0.5 * f2 + 0.5 * f3,
            ]
        };
        let (wx, wz) = (pesi(u - c), pesi(v - r));
        let limite = |k: i64| k.clamp(0, self.lato as i64 - 1) as usize;
        let mut somma = [0f64; 3];
        for (j, wj) in wz.iter().enumerate() {
            let riga = limite(r as i64 + j as i64 - 1) * self.lato;
            for (i, wi) in wx.iter().enumerate() {
                let p = self.rgb[riga + limite(c as i64 + i as i64 - 1)];
                for m in 0..3 {
                    somma[m] += f64::from(lineare(p[m])) * wi * wj;
                }
            }
        }
        somma.map(|s| s.clamp(0.0, 1.0) as f32)
    }

    /// Colore d'insieme di un tassello in BC1, con tutti i livelli; vuoto se manca la foto.
    pub fn tassello(&self, id: IdTassello, svelto: bool) -> Vec<u8> {
        let (x0, z0) = id.angolo();
        let c = ((x0 - self.x0) / METRI) as usize;
        let r = ((z0 - self.z0) / METRI) as usize;
        if !self.c_e(c, r) {
            return Vec::new();
        }
        let passo = LATO_TASSELLO / FOTO_LATO as f64;
        let livello: Vec<[f32; 3]> = (0..FOTO_LATO * FOTO_LATO)
            .map(|i| {
                self.colore(
                    x0 + ((i % FOTO_LATO) as f64 + 0.5) * passo,
                    z0 + ((i / FOTO_LATO) as f64 + 0.5) * passo,
                )
            })
            .collect();
        comprimi(livello, svelto)
    }
}

/// Da colori lineari a BC1 sRGB con tutti i livelli fino a 4 x 4 (medie fatte in lineare).
/// `svelto`: compressione dieci volte più rapida e un poco meno fedele, per le prove.
pub fn comprimi(mut livello: Vec<[f32; 3]>, svelto: bool) -> Vec<u8> {
    let mut lato = FOTO_LATO;
    let mut uscita = Vec::with_capacity(FOTO_LATO * FOTO_LATO / 2 * 4 / 3);
    let parametri = texpresso::Params {
        algorithm: if svelto {
            texpresso::Algorithm::RangeFit
        } else {
            texpresso::Algorithm::ClusterFit
        },
        weights: [0.299, 0.587, 0.114],
        weigh_colour_by_alpha: false,
    };
    loop {
        let rgba: Vec<u8> = livello
            .iter()
            .flat_map(|p| [srgb(p[0]), srgb(p[1]), srgb(p[2]), 255])
            .collect();
        let inizio = uscita.len();
        uscita.resize(
            inizio + texpresso::Format::Bc1.compressed_size(lato, lato),
            0,
        );
        texpresso::Format::Bc1.compress(&rgba, lato, lato, parametri, &mut uscita[inizio..]);
        if lato == 4 {
            return uscita;
        }
        let meta = lato / 2;
        livello = (0..meta * meta)
            .map(|i| {
                let (c, r) = (i % meta * 2, i / meta * 2);
                let quattro = [
                    livello[r * lato + c],
                    livello[r * lato + c + 1],
                    livello[(r + 1) * lato + c],
                    livello[(r + 1) * lato + c + 1],
                ];
                [0, 1, 2].map(|m| quattro.iter().map(|p| p[m]).sum::<f32>() / 4.0)
            })
            .collect();
        lato = meta;
    }
}

/// Byte occupati dal colore d'insieme di un tassello, con tutti i livelli.
pub fn byte_attesi() -> usize {
    let mut lato = FOTO_LATO;
    let mut somma = 0;
    while lato >= 4 {
        somma += lato * lato / 2;
        lato /= 2;
    }
    somma
}

/// Scioglie un livello del colore d'insieme (0 = il più grande) in RGB sRGB. Ritorna anche il lato in pixel.
pub fn sciogli(foto: &[u8], quale: usize) -> (usize, Vec<[u8; 3]>) {
    let (mut lato, mut inizio) = (FOTO_LATO, 0);
    for _ in 0..quale {
        inizio += lato * lato / 2;
        lato /= 2;
    }
    let mut rgba = vec![0u8; lato * lato * 4];
    texpresso::Format::Bc1.decompress(
        &foto[inizio..inizio + lato * lato / 2],
        lato,
        lato,
        &mut rgba,
    );
    (
        lato,
        rgba.as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2]])
            .collect(),
    )
}

/// Da sRGB (0-255) a lineare (0-1).
pub fn lineare(v: u8) -> f32 {
    static TAVOLA: std::sync::LazyLock<[f32; 256]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| {
            let s = i as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    TAVOLA[v as usize]
}

pub fn srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn bc1_ha_tutti_i_livelli_e_conserva_il_colore() {
        let verde = [80u8, 120, 60].map(lineare);
        let byte = comprimi(vec![verde; FOTO_LATO * FOTO_LATO], false);
        assert_eq!(byte.len(), byte_attesi());
        assert_eq!(byte.len(), 43_688);
        for livello in 0..7 {
            let (lato, rgb) = sciogli(&byte, livello);
            assert_eq!(lato, FOTO_LATO >> livello);
            for p in rgb {
                assert!((p[0] as i32 - 80).abs() < 6 && (p[1] as i32 - 120).abs() < 6);
            }
        }
        for v in 0..=255u8 {
            assert_eq!(srgb(lineare(v)), v);
        }
    }
}
