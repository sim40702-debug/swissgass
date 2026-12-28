//! Quote del terreno di tutta la regione su una griglia da 4 m, in numeri interi (1/64 di metro).
//!
//! Con i numeri interi i punti in comune tra due tasselli (o tra due regioni) sono uguali per costruzione.

use anyhow::{Result, ensure};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{PASSO_QUOTE, QUOTE_LATO, Quote, SCALA_QUOTE, su_triangoli};
use std::path::Path;

/// Unità intere per metro.
pub const UNITA: f64 = 64.0;

/// Valore dei punti che non si conoscono (solo quando si rilegge un pacchetto incompleto).
pub const IGNOTO: i32 = i32::MIN;

pub struct Griglia {
    pub colonne: usize,
    pub righe: usize,
    /// Coordinate del gioco del primo punto (nord-ovest).
    pub x0: f64,
    pub z0: f64,
    pub quote: Vec<i32>,
}

/// Da metri a unità intere, arrotondando in giù: così un limite "sotto l'asfalto" resta rispettato.
pub fn intero(metri: f64) -> i32 {
    (metri * UNITA + 1e-6).floor() as i32
}

pub fn leggi_f32(percorso: &Path) -> Result<Vec<f32>> {
    let byte = std::fs::read(percorso)
        .map_err(|e| anyhow::anyhow!("non leggo {}: {e}", percorso.display()))?;
    Ok(byte
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect())
}

impl Griglia {
    pub fn da_metri(colonne: usize, righe: usize, x0: f64, z0: f64, metri: &[f32]) -> Result<Self> {
        ensure!(
            metri.len() == colonne * righe,
            "la griglia delle quote ha {} punti invece di {}",
            metri.len(),
            colonne * righe
        );
        if let Some(i) = metri
            .iter()
            .position(|v| !v.is_finite() || !(-500.0..9000.0).contains(v))
        {
            anyhow::bail!("quota impossibile ({}) nel punto {i}", metri[i]);
        }
        Ok(Self {
            colonne,
            righe,
            x0,
            z0,
            quote: metri.iter().map(|&v| intero(v as f64)).collect(),
        })
    }

    /// Cella che contiene il punto e posizione dentro la cella; `None` fuori dalla griglia.
    pub fn cella(&self, x: f64, z: f64) -> Option<(usize, usize, f64, f64)> {
        let u = (x - self.x0) / PASSO_QUOTE;
        let v = (z - self.z0) / PASSO_QUOTE;
        if u < 0.0 || v < 0.0 || u > (self.colonne - 1) as f64 || v > (self.righe - 1) as f64 {
            return None;
        }
        let c = (u as usize).min(self.colonne - 2);
        let r = (v as usize).min(self.righe - 2);
        Some((c, r, u - c as f64, v - r as f64))
    }

    /// Quota in metri sui due triangoli della cella, come la disegna il gioco. `None` fuori o dove mancano i dati.
    pub fn altezza(&self, x: f64, z: f64) -> Option<f64> {
        let (c, r, fx, fz) = self.cella(x, z)?;
        let i = r * self.colonne + c;
        let angoli = [i, i + 1, i + self.colonne, i + self.colonne + 1].map(|k| self.quote[k]);
        if angoli.contains(&IGNOTO) {
            return None;
        }
        let [no, ne, so, se] = angoli.map(|v| v as f64 / UNITA);
        Some(su_triangoli(no, ne, so, se, fx, fz))
    }

    /// Le quote di un tassello, con il bordo di un punto. Fuori dalla regione il bordo ripete l'ultimo punto.
    pub fn tassello(&self, id: IdTassello) -> Result<Quote> {
        let (x, z) = id.angolo();
        let c0 = ((x - self.x0) / PASSO_QUOTE).round() as i64 - 1;
        let r0 = ((z - self.z0) / PASSO_QUOTE).round() as i64 - 1;
        let mut interi = Vec::with_capacity(QUOTE_LATO * QUOTE_LATO);
        for r in 0..QUOTE_LATO as i64 {
            let riga = (r0 + r).clamp(0, self.righe as i64 - 1) as usize;
            for c in 0..QUOTE_LATO as i64 {
                let colonna = (c0 + c).clamp(0, self.colonne as i64 - 1) as usize;
                interi.push(self.quote[riga * self.colonne + colonna]);
            }
        }
        da_interi(&interi)
    }
}

/// Da quote intere al blocco del formato.
pub fn da_interi(interi: &[i32]) -> Result<Quote> {
    let base = interi.iter().copied().min().unwrap_or(0);
    let valori = interi
        .iter()
        .map(|&v| u16::try_from(v - base))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| anyhow::anyhow!("in un tassello il dislivello supera 1024 m"))?;
    Ok(Quote {
        base: base as f32 * SCALA_QUOTE,
        scala: SCALA_QUOTE,
        valori,
    })
}

/// Dal blocco del formato a quote intere (l'inverso esatto di [`da_interi`]).
pub fn a_interi(quote: &Quote) -> Vec<i32> {
    let base = (quote.base as f64 * UNITA).round() as i32;
    quote.valori.iter().map(|&v| base + v as i32).collect()
}

/// Tutti i tasselli che coprono un riquadro (x min, x max, z min, z max), da ovest a est e da nord a sud.
pub fn tasselli_in(area: [f64; 4]) -> Vec<IdTassello> {
    let n = |v: f64| (v / LATO_TASSELLO).round() as i32;
    let mut elenco = Vec::new();
    for iz in n(area[2])..n(area[3]) {
        for ix in n(area[0])..n(area[1]) {
            elenco.push(IdTassello::new(ix, iz));
        }
    }
    elenco
}

/// Il tassello sta nel cuore della regione?
pub fn nel_cuore(id: IdTassello, cuore: [f64; 4]) -> bool {
    let (x, z) = id.centro();
    x > cuore[0] && x < cuore[1] && z > cuore[2] && z < cuore[3]
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn i_bordi_dei_tasselli_vicini_sono_identici() {
        let (n, x0) = (251usize, -500.0);
        let metri: Vec<f32> = (0..n * n)
            .map(|i| {
                let (c, r) = ((i % n) as f32, (i / n) as f32);
                300.0 + c * 1.37 + (r * 0.31).sin() * 41.7 + c * r * 0.003
            })
            .collect();
        let g = Griglia::da_metri(n, n, x0, x0, &metri).unwrap();
        let a = g.tassello(IdTassello::new(-1, 0)).unwrap();
        let b = g.tassello(IdTassello::new(0, 0)).unwrap();
        assert_ne!(a.base, b.base);
        for r in 0..QUOTE_LATO {
            // l'ultima colonna vera di A (126) è la prima di B (1); e i bordi si scambiano una colonna
            for (ca, cb) in [(125, 0), (126, 1), (127, 2)] {
                assert_eq!(a.quota(ca, r).to_bits(), b.quota(cb, r).to_bits());
            }
        }
        assert_eq!(da_interi(&a_interi(&a)).unwrap().valori, a.valori);
        // la stessa quota si legge dal tassello e dalla griglia intera
        let (x, z) = (133.7, 251.9);
        assert!((g.altezza(x, z).unwrap() - b.altezza(x, z)).abs() < 1e-9);
    }
}
