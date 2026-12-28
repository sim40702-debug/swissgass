//! Pulizia delle foto aeree: toglie le ombre dei monti e la foschia azzurra, lascia il disegno del suolo.
//!
//! Le foto sono scattate con il sole: i versanti in ombra sono quasi neri e bluastri, e nel gioco il sole gira. Qui si
//! separa l'immagine in "luce" (una media locale che rispetta i bordi: filtro guidato) e "disegno" (il resto). La luce si
//! avvicina a un valore tipico del tipo di suolo (bosco oppure aperto), il disegno non si tocca. Dove l'ombra viene schiarita
//! anche la tinta torna quella che lo stesso suolo ha al sole. È una stima plausibile, non una misura.
//!
//! Ogni blocco di 1000 pixel guarda solo 64 pixel attorno a sé e i numeri sono costanti: due regioni vicine danno lo stesso
//! colore nello stesso punto.

use crate::foto::{Mosaico, lineare, srgb};
use crate::suolo::Suolo;
use rayon::prelude::*;
use sg_dati::formato::Uso;

const BLOCCO: usize = 1000;
/// Pixel attorno al blocco: più della somma dei raggi dei filtri (1 + 14 + 14, 8).
pub const ORLO: usize = 64;
const LUMINANZA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Luce tipica (lineare) del bosco e del suolo aperto visti al sole.
const LUCE_BOSCO: f32 = 0.075;
const LUCE_APERTO: f32 = 0.13;
/// Quanto resta della differenza di luce: poco nel bosco (tutto uguale, la differenza è ombra), di più dove il suolo
/// cambia davvero colore (rocce chiare, campi, tetti).
const RESTA_BOSCO: f32 = 0.25;
const RESTA_APERTO_SCURO: f32 = 0.35;
const RESTA_APERTO_CHIARO: f32 = 0.8;
/// Rosso e blu rispetto al verde, al sole.
const TINTA_BOSCO: [f32; 2] = [0.72, 0.52];
const TINTA_APERTO: [f32; 2] = [0.85, 0.60];
/// Velo azzurro dell'aria tra l'aereo e il suolo (si vede nelle ombre: il blu non scende mai a zero).
const VELO: f32 = 0.003;

/// Media su un quadrato di lato 2 r + 1; ai bordi solo i punti che ci sono.
fn media(dati: &[f32], lato: usize, r: usize) -> Vec<f32> {
    let passata = |da: &[f32]| -> Vec<f32> {
        // somma lungo le righe e scrive trasposto: due volte = tutte e due le direzioni
        let mut a = vec![0f32; lato * lato];
        let mut somme = vec![0f64; lato + 1];
        for y in 0..lato {
            for x in 0..lato {
                somme[x + 1] = somme[x] + f64::from(da[y * lato + x]);
            }
            for x in 0..lato {
                let (i, f) = (x.saturating_sub(r), (x + r + 1).min(lato));
                a[x * lato + y] = ((somme[f] - somme[i]) / (f - i) as f64) as f32;
            }
        }
        a
    };
    passata(&passata(dati))
}

/// Filtro guidato da se stesso: liscia le variazioni piccole e tiene i bordi netti (quelli delle ombre).
fn guidato(dati: &[f32], lato: usize, r: usize, eps: f32) -> Vec<f32> {
    let m = media(dati, lato, r);
    let quadrati: Vec<f32> = dati.iter().map(|v| v * v).collect();
    let q = media(&quadrati, lato, r);
    let a: Vec<f32> = m
        .iter()
        .zip(&q)
        .map(|(m, q)| {
            let v = (q - m * m).max(0.0);
            v / (v + eps)
        })
        .collect();
    let b: Vec<f32> = m.iter().zip(&a).map(|(m, a)| m * (1.0 - a)).collect();
    let (a, b) = (media(&a, lato, r), media(&b, lato, r));
    dati.iter()
        .zip(a.iter().zip(&b))
        .map(|(v, (a, b))| a * v + b)
        .collect()
}

fn luminanza(p: [f32; 3]) -> f32 {
    p[0] * LUMINANZA[0] + p[1] * LUMINANZA[1] + p[2] * LUMINANZA[2]
}

/// Logaritmo dei tre colori divisi per la luminanza, da rosso/verde e blu/verde.
fn tinta(rapporti: [f32; 2]) -> [f32; 3] {
    let v = [rapporti[0], 1.0, rapporti[1]];
    let l = luminanza(v);
    v.map(|c| (c / l).ln())
}

fn mescola(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Colore del fondale sotto `d` metri d'acqua: ghiaia chiara a riva, limo scuro al largo (stimato).
fn fondale(d: f32) -> [f32; 3] {
    let t = (d / 12.0).clamp(0.0, 1.0);
    [0.20, 0.19, 0.14]
        .into_iter()
        .zip([0.035, 0.05, 0.045])
        .map(|(a, b)| mescola(a, b, t))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or([0.05; 3])
}

/// Pulisce un quadrato di pixel lineari. `bosco` e `acqua` vanno da 0 a 1.
fn pulisci(rgb: &mut [[f32; 3]], lato: usize, bosco: &[f32], acqua: &[f32]) {
    for p in rgb.iter_mut() {
        p[2] -= VELO;
        *p = p.map(|v| v.max(0.0008));
    }
    let luce: Vec<f32> = rgb.iter().map(|p| luminanza(*p).ln()).collect();
    let base = guidato(&media(&luce, lato, 1), lato, 14, 0.12);
    let bosco = media(bosco, lato, 6);
    let acqua = media(acqua, lato, 4);
    let croma: Vec<Vec<f32>> = (0..3)
        .map(|m| {
            let c: Vec<f32> = rgb.iter().zip(&luce).map(|(p, l)| p[m].ln() - l).collect();
            media(&c, lato, 8)
        })
        .collect();
    let (tb, ta) = (tinta(TINTA_BOSCO), tinta(TINTA_APERTO));
    for (i, p) in rgb.iter_mut().enumerate() {
        let f = bosco[i];
        let voluta = mescola(LUCE_APERTO.ln(), LUCE_BOSCO.ln(), f);
        let d = base[i] - voluta;
        let aperto = if d < 0.0 {
            RESTA_APERTO_SCURO
        } else {
            RESTA_APERTO_CHIARO
        };
        let resta = mescola(aperto, RESTA_BOSCO, f);
        let alza = (d * (resta - 1.0) * (1.0 - acqua[i])).clamp(-1.2, 2.0);
        let quanto = ((alza - 0.1) / 1.1).clamp(0.0, 1.0) * mescola(0.75, 0.9, f);
        for m in 0..3 {
            let verso = mescola(ta[m], tb[m], f) - croma[m][i];
            p[m] *= (alza + verso * quanto).exp() * [1.02, 1.0, 0.92][m];
        }
        // verdi e terre un poco più vivi: la foschia li aveva ingrigiti
        let y = luminanza(*p);
        *p = p.map(|v| (y + (v - y) * 1.1).max(0.0));
    }
}

/// Pulisce tutto il mosaico. `profondita` = metri d'acqua nei punti della griglia da 4 m (0 a terra).
pub fn pulisci_mosaico(m: &mut Mosaico, suolo: &Suolo, profondita: &[f32]) {
    let lato = m.lato;
    let blocchi = lato / BLOCCO;
    let largo = BLOCCO + 2 * ORLO;
    // due pixel di foto per cella del suolo
    let cella = |x: usize, y: usize| y / 2 * suolo.maglia.colonne + x / 2;
    let punto = |x: usize, y: usize| y.div_ceil(2) * (suolo.maglia.colonne + 1) + x.div_ceil(2);
    let sorgente = std::mem::take(&mut m.rgb);
    let mut uscita = vec![[0u8; 3]; lato * lato];
    uscita
        .par_chunks_mut(BLOCCO * lato)
        .enumerate()
        .for_each(|(by, righe)| {
            for bx in 0..blocchi {
                let dove = |i: usize| {
                    let x = (bx * BLOCCO + i % largo).saturating_sub(ORLO).min(lato - 1);
                    let y = (by * BLOCCO + i / largo).saturating_sub(ORLO).min(lato - 1);
                    (x, y)
                };
                let n = largo * largo;
                let mut rgb = Vec::with_capacity(n);
                let (mut bosco, mut acqua) = (Vec::with_capacity(n), Vec::with_capacity(n));
                for i in 0..n {
                    let (x, y) = dove(i);
                    rgb.push(sorgente[y * lato + x].map(lineare));
                    let k = cella(x, y);
                    bosco.push(f32::from(suolo.bosco[k]) / 255.0);
                    acqua.push(f32::from(u8::from(suolo.uso[k] == Uso::Acqua as u8)));
                }
                pulisci(&mut rgb, largo, &bosco, &acqua);
                for y in 0..BLOCCO {
                    for x in 0..BLOCCO {
                        let mut p = rgb[(y + ORLO) * largo + x + ORLO];
                        let d = profondita[punto(bx * BLOCCO + x, by * BLOCCO + y)];
                        if d > 0.0 {
                            let t = ((d - 0.5) / 2.5).clamp(0.0, 1.0);
                            let f = fondale(d);
                            p = [0, 1, 2].map(|k| mescola(p[k], f[k], t));
                        }
                        righe[y * lato + bx * BLOCCO + x] = p.map(srgb);
                    }
                }
            }
        });
    m.rgb = uscita;
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn l_ombra_sul_bosco_quasi_sparisce_e_il_disegno_resta() {
        let lato = 160;
        // bosco uniforme con un disegno a scacchi; la metà destra è in ombra (un quinto della luce, più blu)
        let mut rgb: Vec<[f32; 3]> = (0..lato * lato)
            .map(|i| {
                let (x, y) = (i % lato, i / lato);
                let s = if (x / 2 + y / 2) % 2 == 0 { 1.15 } else { 0.85 };
                let v = [0.06 * s, 0.085 * s, 0.05 * s];
                if x >= 80 {
                    [v[0] * 0.18, v[1] * 0.2, v[2] * 0.27]
                } else {
                    v
                }
            })
            .collect();
        pulisci(
            &mut rgb,
            lato,
            &vec![1.0; lato * lato],
            &vec![0.0; lato * lato],
        );
        let zona = |x0: usize| {
            let punti: Vec<[f32; 3]> = (40 * 40..80 * 40)
                .map(|i| rgb[(40 + i / 40) * lato + x0 + i % 40])
                .collect();
            let n = punti.len() as f32;
            let m = [0, 1, 2].map(|k| punti.iter().map(|p| p[k]).sum::<f32>() / n);
            let (basso, alto) = punti
                .iter()
                .map(|p| luminanza(*p))
                .fold((f32::MAX, 0f32), |(a, b), v| (a.min(v), b.max(v)));
            (m, alto / basso)
        };
        let ((sole, s1), (ombra, s2)) = (zona(20), zona(110));
        let rapporto = luminanza(ombra) / luminanza(sole);
        assert!(rapporto > 0.6 && rapporto < 1.1, "{rapporto}");
        assert!(ombra[2] / ombra[1] < 0.62, "l'ombra non è più blu");
        assert!(s1 > 1.25 && s2 > 1.25, "gli scacchi si vedono ancora");
    }
}
