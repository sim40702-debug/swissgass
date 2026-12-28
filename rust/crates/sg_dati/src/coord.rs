//! Coordinate.
//!
//! Il gioco usa un solo sistema per tutto il cantone, in metri:
//! `x` verso est, `y` verso l'alto (quota vera sul mare), `z` verso SUD.
//! L'origine è il centro della regione di Locarno, così le coordinate di Locarno sono le stesse
//! della versione 0.18.0 (e le inquadrature delle prove valgono ancora).

/// Punto LV95 che nel gioco sta a x = 0, z = 0.
pub const ORIGINE_EST: f64 = 2_704_000.0;
pub const ORIGINE_NORD: f64 = 1_114_000.0;

/// Lato di un tassello in metri. Il cuore di una regione (16 km) ne contiene 32 x 32.
pub const LATO_TASSELLO: f64 = 500.0;

/// Da coordinate svizzere LV95 (est, nord) a coordinate del gioco (x, z).
pub fn da_lv95(est: f64, nord: f64) -> (f64, f64) {
    (est - ORIGINE_EST, ORIGINE_NORD - nord)
}

/// Da coordinate del gioco (x, z) a coordinate svizzere LV95 (est, nord).
pub fn a_lv95(x: f64, z: f64) -> (f64, f64) {
    (x + ORIGINE_EST, ORIGINE_NORD - z)
}

/// Un quadrato di mondo di 500 x 500 m. Il suo angolo nord-ovest sta a (ix, iz) * 500 m.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, bitcode::Encode, bitcode::Decode,
)]
pub struct IdTassello {
    pub ix: i32,
    pub iz: i32,
}

impl IdTassello {
    pub fn new(ix: i32, iz: i32) -> Self {
        Self { ix, iz }
    }
    /// Il tassello che contiene il punto (x, z).
    pub fn che_contiene(x: f64, z: f64) -> Self {
        Self {
            ix: (x / LATO_TASSELLO).floor() as i32,
            iz: (z / LATO_TASSELLO).floor() as i32,
        }
    }
    /// Angolo nord-ovest (x e z minimi) in metri.
    pub fn angolo(self) -> (f64, f64) {
        (
            self.ix as f64 * LATO_TASSELLO,
            self.iz as f64 * LATO_TASSELLO,
        )
    }
    pub fn centro(self) -> (f64, f64) {
        let (x, z) = self.angolo();
        (x + LATO_TASSELLO / 2.0, z + LATO_TASSELLO / 2.0)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn andata_e_ritorno() {
        let (x, z) = da_lv95(2_704_804.0, 1_114_018.0);
        assert_eq!((x, z), (804.0, -18.0));
        assert_eq!(a_lv95(x, z), (2_704_804.0, 1_114_018.0));
    }

    #[test]
    fn tasselli_negativi() {
        assert_eq!(
            IdTassello::che_contiene(-0.5, 499.9),
            IdTassello::new(-1, 0)
        );
        assert_eq!(IdTassello::new(-1, 0).angolo(), (-500.0, 0.0));
    }
}
