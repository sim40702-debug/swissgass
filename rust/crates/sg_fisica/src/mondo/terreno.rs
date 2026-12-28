//! Quote del terreno su una griglia qualsiasi (quella originale da 3,937 m): serve alle prove per confrontarsi con la
//! 0.18.0 sulle stesse quote. Il gioco usa i tasselli a 4 m ([`super::SuoloMondo::carica_tassello`]).

use std::collections::HashMap;

/// Lato dei blocchi in cui sono divise le quote.
pub const LATO_BLOCCO: usize = 16;

/// Griglia centrata nell'origine, anche solo a pezzi: un blocco che manca non ha terreno.
#[derive(Clone, Debug, Default)]
pub struct GrigliaTerreno {
    pub colonne: usize,
    pub righe: usize,
    pub passo: f64,
    pub meta_x: f64,
    pub meta_z: f64,
    /// (riga, colonna) del blocco -> quote, righe da nord a sud.
    pub blocchi: HashMap<(u32, u32), Vec<f32>>,
}

impl GrigliaTerreno {
    fn punto(&self, r: usize, c: usize) -> Option<f64> {
        let chiave = ((r / LATO_BLOCCO) as u32, (c / LATO_BLOCCO) as u32);
        let blocco = self.blocchi.get(&chiave)?;
        blocco
            .get((r % LATO_BLOCCO) * LATO_BLOCCO + c % LATO_BLOCCO)
            .map(|&q| f64::from(q))
    }

    /// Media tra i quattro punti vicini: port di `quotaTerreno` (terreno.js).
    pub fn quota(&self, x: f64, z: f64) -> Option<f64> {
        let colonna = ((x + self.meta_x) / self.passo)
            .max(0.0)
            .min(self.colonne as f64 - 1.001);
        let riga = ((z + self.meta_z) / self.passo)
            .max(0.0)
            .min(self.righe as f64 - 1.001);
        let (c, r) = (colonna.floor() as usize, riga.floor() as usize);
        let (fx, fy) = (colonna - c as f64, riga - r as f64);
        let sopra = self.punto(r, c)? * (1.0 - fx) + self.punto(r, c + 1)? * fx;
        let sotto = self.punto(r + 1, c)? * (1.0 - fx) + self.punto(r + 1, c + 1)? * fx;
        Some(sopra * (1.0 - fy) + sotto * fy)
    }
}
