//! Marcia e giri del motore dalla velocità (cambio automatico).

use crate::matematica::per_fotogramma;
use crate::veicolo::Veicolo;

pub(crate) fn calcola_marcia(m: &mut Veicolo, dt: f64) {
    let s = m.scheda;
    let v = m.velocita.abs() * 3.6;
    // si cambia al 92 % della velocità massima di quella marcia
    let mut marcia = s
        .marce
        .iter()
        .position(|parte| v < s.vmax * parte * 0.92)
        .map_or(s.marce.len(), |i| i + 1);
    // per non cambiare su e giù di continuo: si scala solo sotto il 60 %
    let sopra = s.marce.get(marcia).copied().unwrap_or(1.0);
    if marcia < m.marcia && v > s.vmax * sopra * 0.6 {
        // (cambiando veicolo si può arrivare con una marcia che questo non ha: lo scooter ne ha una sola)
        marcia = m.marcia.min(s.marce.len());
    }
    m.marcia = marcia;
    let massima = s.vmax * s.marce[marcia - 1];
    let giri = s.minimo + (s.limitatore - s.minimo) * (v / massima).min(1.0);
    // a moto ferma con il gas il motore sale lo stesso
    let voluti = giri.max(s.minimo + m.gas * if v < 5.0 { 2500.0 } else { 0.0 });
    m.giri += (voluti - m.giri) * per_fotogramma(0.25, dt);
}
