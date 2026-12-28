//! `Regione::lontano`: tutta l'area a passo 20 m, per i monti tra 2 e 16 km.

use crate::foto::{METRI, Mosaico, lineare, srgb};
use crate::griglia::{Griglia, UNITA};
use crate::orizzonte::{ACQUA, colore_calcolato, onde};
use crate::suolo::Suolo;
use rayon::prelude::*;
use sg_dati::formato::{Orizzonte, PASSO_QUOTE};

/// Un punto ogni 5 della griglia da 4 m.
pub const SALTO: usize = 5;
/// Unità intere della griglia per ogni unità delle quote lontane: 1/16 di metro, quindi fino a 4096 m di dislivello.
const GROSSO: i32 = 4;
/// Oltre questa profondità (metri) si vede l'acqua e non la riva.
const ACQUA_VERA: f32 = 0.5;

pub fn calcola(
    terreno: &Griglia,
    profondita: &[f32],
    suolo: &Suolo,
    foto: Option<&Mosaico>,
) -> Orizzonte {
    let (colonne, righe) = (
        (terreno.colonne - 1) / SALTO + 1,
        (terreno.righe - 1) / SALTO + 1,
    );
    let n = colonne * righe;
    let indice = |i: usize| (i / colonne * SALTO) * terreno.colonne + i % colonne * SALTO;
    // sui laghi si torna al pelo dell'acqua
    let interi: Vec<i32> = (0..n)
        .map(|i| {
            let k = indice(i);
            (terreno.quote[k] + (profondita[k] as f64 * UNITA).round() as i32).div_euclid(GROSSO)
        })
        .collect();
    // il valore 0 vuol dire "nessun dato": il punto più basso vale 1
    let base = interi.iter().copied().min().unwrap_or(0) - 1;
    let passo = PASSO_QUOTE * SALTO as f64;
    let mut o = Orizzonte {
        colonne: colonne as u32,
        righe: righe as u32,
        passo: passo as f32,
        x0: terreno.x0,
        z0: terreno.z0,
        base: base as f32 * GROSSO as f32 / UNITA as f32,
        scala: GROSSO as f32 / UNITA as f32,
        quote: interi
            .iter()
            .map(|&q| u16::try_from(q - base).unwrap_or(u16::MAX))
            .collect(),
        ..Default::default()
    };
    o.bosco = (0..n)
        .into_par_iter()
        .map(|i| media_bosco(suolo, i % colonne * SALTO, i / colonne * SALTO))
        .collect();
    o.colori = (0..n)
        .into_par_iter()
        .flat_map_iter(|i| {
            if profondita[indice(i)] > ACQUA_VERA {
                return ACQUA.map(|v| v as u8);
            }
            let (c, r) = (i % colonne, i / colonne);
            let (x, z) = (o.x0 + c as f64 * passo, o.z0 + r as f64 * passo);
            foto.and_then(|f| media_foto(f, x, z, passo))
                .unwrap_or_else(|| {
                    let q = |c: usize, r: usize| {
                        interi[r.min(righe - 1) * colonne + c.min(colonne - 1)] as f64
                            * GROSSO as f64
                            / UNITA
                    };
                    let gx = q(c + 1, r) - q(c.saturating_sub(1), r);
                    let gz = q(c, r + 1) - q(c, r.saturating_sub(1));
                    colore_calcolato(q(c, r), gx.hypot(gz) / (2.0 * passo), onde(x, z))
                        .map(|v| v.round().clamp(0.0, 255.0) as u8)
                })
        })
        .collect();
    o
}

/// Bosco medio delle 16 celle attorno al punto (colonna, riga) della griglia da 4 m.
fn media_bosco(suolo: &Suolo, c: usize, r: usize) -> u8 {
    let m = &suolo.maglia;
    let (mut somma, mut quante) = (0u32, 0u32);
    for y in r.saturating_sub(2)..(r + 2).min(m.righe) {
        for x in c.saturating_sub(2)..(c + 2).min(m.colonne) {
            somma += u32::from(suolo.bosco[y * m.colonne + x]);
            quante += 1;
        }
    }
    (somma / quante.max(1)) as u8
}

/// Colore medio (fatto in lineare) del quadrato largo `lato` metri attorno al punto. `None` dove la foto manca.
fn media_foto(foto: &Mosaico, x: f64, z: f64, lato: f64) -> Option<[u8; 3]> {
    let pixel = |v: f64, inizio: f64| ((v - inizio) / METRI).clamp(0.0, foto.lato as f64) as usize;
    let (c0, c1) = (
        pixel(x - lato / 2.0, foto.x0),
        pixel(x + lato / 2.0, foto.x0),
    );
    let (r0, r1) = (
        pixel(z - lato / 2.0, foto.z0),
        pixel(z + lato / 2.0, foto.z0),
    );
    let (mut somma, mut quanti) = ([0f32; 3], 0f32);
    for r in r0..r1 {
        for c in c0..c1 {
            if foto.c_e(c, r) {
                let p = foto.rgb[r * foto.lato + c].map(lineare);
                somma = [0, 1, 2].map(|m| somma[m] + p[m]);
                quanti += 1.0;
            }
        }
    }
    (quanti > 0.0).then(|| somma.map(|s| srgb(s / quanti)))
}

/// Dopo una cucitura: riporta una quota nuova (colonna e riga della griglia da 4 m della regione). I laghi non si toccano.
pub fn aggiorna(o: &mut Orizzonte, c: usize, r: usize, prima: i32, quota: i32) {
    if !c.is_multiple_of(SALTO) || !r.is_multiple_of(SALTO) {
        return;
    }
    let base = (o.base as f64 * UNITA).round() as i32 / GROSSO;
    if let Some(v) = o.quote.get_mut(r / SALTO * o.colonne as usize + c / SALTO) {
        // se la quota lontana non era quella del terreno, lì c'è un lago
        if i32::from(*v) + base == prima.div_euclid(GROSSO) {
            *v = u16::try_from(quota.div_euclid(GROSSO) - base)
                .unwrap_or(1)
                .max(1);
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::acque::scava_fondali;
    use sg_dati::formato::{Regione, Specchio};

    #[test]
    fn i_laghi_lontani_stanno_al_pelo_dell_acqua() {
        let n = 251;
        let metri: Vec<f32> = (0..n * n)
            .map(|i| 200.0 + ((i % n) as f32 * 4.0 - 600.0).max(0.0))
            .collect();
        let mut g = Griglia::da_metri(n, n, 0.0, 0.0, &metri).unwrap();
        let regione = Regione {
            specchi: vec![Specchio {
                contorno: vec![[50.0, 50.0], [450.0, 50.0], [450.0, 450.0], [50.0, 450.0]],
                quota: Some(200.0),
                ..Default::default()
            }],
            ..Default::default()
        };
        let (acqua, _) = scava_fondali(&mut g, &regione);
        let suolo = Suolo::calcola(&g, &g, &regione, None);
        let mut o = calcola(&g, &acqua, &suolo, None);
        assert_eq!((o.colonne, o.righe, o.passo), (51, 51, 20.0));
        let q = |o: &Orizzonte, c: usize, r: usize| o.base + o.quote[r * 51 + c] as f32 * o.scala;
        assert!(g.altezza(240.0, 240.0).unwrap() < 180.0, "il fondale c'è");
        assert_eq!(q(&o, 12, 12), 200.0);
        assert_eq!(
            &o.colori[(12 * 51 + 12) * 3..][..3],
            &ACQUA.map(|v| v as u8)
        );
        assert_eq!(q(&o, 40, 12), 400.0);
        assert!(o.quote.iter().all(|&v| v > 0));
        aggiorna(&mut o, 200, 60, 400 * 64, 401 * 64);
        assert_eq!(q(&o, 40, 12), 401.0);
    }
}
