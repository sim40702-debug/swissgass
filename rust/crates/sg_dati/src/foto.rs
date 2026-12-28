//! I livelli piccoli della foto di un tassello, rifatti dal più grande.
//!
//! Nei pacchetti ridotti (installatore, scaricamento) c'è solo il livello pieno: gli altri pesano un quarto della foto e si
//! ricavano in circa due millesimi di secondo quando si apre il tassello.

use crate::formato::FOTO_LATO;

/// Byte del solo livello pieno in BC1.
pub const BYTE_PIENO: usize = FOTO_LATO * FOTO_LATO / 2;

fn lineare(v: u8) -> f32 {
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
    TAVOLA[usize::from(v)]
}

fn srgb(v: f32) -> u8 {
    // la radice esatta per milioni di punti costa: una tavola fitta basta (l'errore è sotto mezzo livello)
    static TAVOLA: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
        (0..=8192)
            .map(|i| {
                let v = i as f32 / 8192.0;
                let s = if v <= 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                };
                (s * 255.0 + 0.5) as u8
            })
            .collect()
    });
    TAVOLA[(v.clamp(0.0, 1.0) * 8192.0 + 0.5) as usize]
}

/// Aggiunge al livello pieno tutti gli altri, fino a 4 x 4 (medie fatte in lineare). Se ci sono già non fa niente.
pub fn completa(foto: &mut Vec<u8>) {
    if foto.len() != BYTE_PIENO {
        return;
    }
    let mut lato = FOTO_LATO;
    let mut rgba = vec![0u8; lato * lato * 4];
    texpresso::Format::Bc1.decompress(foto, lato, lato, &mut rgba);
    let mut livello: Vec<[f32; 3]> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [lineare(p[0]), lineare(p[1]), lineare(p[2])])
        .collect();
    while lato > 4 {
        let meta = lato / 2;
        livello = (0..meta * meta)
            .map(|i| {
                let k = i / meta * 2 * lato + i % meta * 2;
                let q = [
                    livello[k],
                    livello[k + 1],
                    livello[k + lato],
                    livello[k + lato + 1],
                ];
                [0, 1, 2].map(|m| (q[0][m] + q[1][m] + q[2][m] + q[3][m]) * 0.25)
            })
            .collect();
        lato = meta;
        let rgba: Vec<u8> = livello
            .iter()
            .flat_map(|p| [srgb(p[0]), srgb(p[1]), srgb(p[2]), 255])
            .collect();
        let inizio = foto.len();
        foto.resize(inizio + lato * lato / 2, 0);
        let parametri = texpresso::Params {
            algorithm: texpresso::Algorithm::RangeFit,
            weights: [0.299, 0.587, 0.114],
            weigh_colour_by_alpha: false,
        };
        texpresso::Format::Bc1.compress(&rgba, lato, lato, parametri, &mut foto[inizio..]);
    }
}
