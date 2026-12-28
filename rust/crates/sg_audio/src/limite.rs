//! Limitatore finale: sotto la soglia non tocca niente; sopra abbassa tutto in anticipo, senza tagliare le onde.

use crate::base::{BLOCCO, Pezzo, Tempi};

/// Fin qui il suono passa intatto.
const SOGLIA: f32 = 0.70;
/// Valore che non viene mai superato.
const TETTO: f32 = 0.97;

#[derive(Clone, Debug)]
pub(crate) struct Limite {
    /// Il suono aspetta un blocco, così il guadagno scende prima che arrivi il picco.
    attesa: [Pezzo; 2],
    /// Guadagni chiesti dagli ultimi campioni.
    chiesti: Pezzo,
    /// Guadagni tenuti, la cui media è quello usato.
    tenuti: Pezzo,
    dove: usize,
    tenuto: f32,
    /// Campioni passati dall'ultima richiesta di abbassare.
    quieti: usize,
    risale: f32,
}

impl Limite {
    /// Ritardo aggiunto, in campioni.
    pub const RITARDO: usize = BLOCCO;

    pub fn new(t: &Tempi) -> Self {
        Self {
            attesa: [[0.0; BLOCCO]; 2],
            chiesti: [1.0; BLOCCO],
            tenuti: [1.0; BLOCCO],
            dove: 0,
            tenuto: 1.0,
            quieti: BLOCCO,
            risale: 1.0 - t.spegne(0.12),
        }
    }

    pub fn rendi(&mut self, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let mut somma: f64 = self.tenuti.iter().map(|&x| f64::from(x)).sum();
        for i in 0..BLOCCO {
            // ultima difesa per le orecchie: un numero non valido diventa silenzio
            let [a, b] = [sinistra[i], destra[i]].map(|x| if x.is_finite() { x } else { 0.0 });
            let picco = a.abs().max(b.abs());
            let chiesto = if picco <= SOGLIA {
                self.quieti = (self.quieti + 1).min(BLOCCO);
                1.0
            } else {
                self.quieti = 0;
                let oltre = (picco - SOGLIA) / (TETTO - SOGLIA);
                (SOGLIA + (TETTO - SOGLIA) * oltre.tanh()) / picco
            };
            let d = self.dove;
            self.chiesti[d] = chiesto;
            let minimo = if self.quieti >= BLOCCO {
                1.0
            } else {
                self.chiesti.iter().fold(1.0f32, |m, &x| m.min(x))
            };
            self.tenuto = minimo.min(self.tenuto + (1.0 - self.tenuto) * self.risale);
            if self.tenuto > 0.999_999 {
                self.tenuto = 1.0;
            }
            somma += f64::from(self.tenuto) - f64::from(self.tenuti[d]);
            self.tenuti[d] = self.tenuto;
            let g = (somma / BLOCCO as f64) as f32;
            let (x, y) = (self.attesa[0][d], self.attesa[1][d]);
            self.attesa[0][d] = a;
            self.attesa[1][d] = b;
            sinistra[i] = (x * g).clamp(-1.0, 1.0);
            destra[i] = (y * g).clamp(-1.0, 1.0);
            self.dove = (d + 1) % BLOCCO;
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn piano_passa_intatto_e_forte_resta_sotto_il_tetto() {
        let t = Tempi::new(48_000.0);
        for forza in [0.3f32, 0.69, 1.5, 20.0] {
            let mut l = Limite::new(&t);
            let entra: Vec<f32> = (0..BLOCCO * 200)
                .map(|i| forza * (i as f32 * 0.05).sin())
                .collect();
            let mut esce = Vec::new();
            for pezzo in entra.as_chunks::<BLOCCO>().0 {
                let (mut a, mut b) = (*pezzo, *pezzo);
                l.rendi(&mut a, &mut b);
                esce.extend_from_slice(&a);
            }
            let picco = esce.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(picco <= TETTO + 1e-3, "{forza}: {picco}");
            if forza < SOGLIA {
                assert_eq!(
                    &esce[Limite::RITARDO..],
                    &entra[..entra.len() - Limite::RITARDO]
                );
            }
        }
    }
}
