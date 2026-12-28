//! Comandi di guida, uguali per tastiera e gamepad.

/// Comandi analogici. Con valori 0 / 1 (e sterzo -1 / 0 / 1) la guida è esattamente quella della tastiera di oggi.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comandi {
    /// 0-1 (W / freccia su).
    pub gas: f64,
    /// 0-1 (S / freccia giù). Da fermi, premuto oltre metà, va in retromarcia.
    pub freno_davanti: f64,
    /// 0-1 (Spazio). Sulla macchina è il freno a mano.
    pub freno_dietro: f64,
    /// Da -1 (tutto a sinistra) a 1 (tutto a destra), come la levetta di un gamepad.
    pub sterzo: f64,
    /// 0-1 (Maiusc): peso indietro, impenna prima.
    pub peso_dietro: f64,
    /// 0-1 (E): peso avanti, stoppie prima.
    pub peso_avanti: f64,
}

impl Comandi {
    /// Gli stessi comandi dentro i limiti; un valore non valido (NaN) diventa zero.
    pub(crate) fn puliti(&self) -> Self {
        let tra = |v: f64, min: f64| if v.is_nan() { 0.0 } else { v.clamp(min, 1.0) };
        Self {
            gas: tra(self.gas, 0.0),
            freno_davanti: tra(self.freno_davanti, 0.0),
            freno_dietro: tra(self.freno_dietro, 0.0),
            sterzo: tra(self.sterzo, -1.0),
            peso_dietro: tra(self.peso_dietro, 0.0),
            peso_avanti: tra(self.peso_avanti, 0.0),
        }
    }
}

/// Tasti premuti sulla tastiera, come l'oggetto `tasti` di gioco.js.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tasti {
    pub su: bool,
    pub giu: bool,
    pub sinistra: bool,
    pub destra: bool,
    pub freno_dietro: bool,
    pub peso_dietro: bool,
    pub peso_avanti: bool,
}

impl From<Tasti> for Comandi {
    fn from(t: Tasti) -> Self {
        let n = |b: bool| if b { 1.0 } else { 0.0 };
        Self {
            gas: n(t.su),
            freno_davanti: n(t.giu),
            freno_dietro: n(t.freno_dietro),
            sterzo: n(t.destra) - n(t.sinistra),
            peso_dietro: n(t.peso_dietro),
            peso_avanti: n(t.peso_avanti),
        }
    }
}
