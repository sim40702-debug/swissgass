//! Laghi: contorno del Lago Maggiore dal terreno e fondali sotto la superficie.
//!
//! Nel modello del terreno di swisstopo un lago è una tavola piatta alla quota dell'acqua: senza un fondale l'acqua e il
//! terreno sarebbero alla stessa altezza. La profondità vera non è nei dati: qui è STIMATA dalla distanza dalla riva.

use crate::asfalto::poggiate;
use crate::forme::{
    Maglia, area, contorni, dentro, distanza_dal_bordo, riempi, semplifica, togli_piccoli,
};
use crate::griglia::{Griglia, UNITA, intero};
use sg_dati::formato::{PASSO_QUOTE, Regione, Specchio};

/// Il lago nel terreno sta 10 cm sopra il livello dichiarato: sotto questa soglia è acqua (come nella mappa della 0.18.0).
const SOGLIA: f64 = 0.25;
/// Sotto i 20 000 m² una conca bassa non è il lago (un sottopasso, un porto prosciugato).
const LAGO_MINIMO_M2: f64 = 20_000.0;
/// Vicino a una strada (metri dal bordo dell'asfalto) il terreno non si tocca: è l'argine che la regge.
const ARGINE: f64 = 8.0;

/// Profondità stimata a `d` metri dalla riva: riva bassa, poi scende, al massimo 30 m (di più non si vede).
fn profondita(d: f64) -> f64 {
    (0.25 + d * 0.16 + (d / 60.0).powi(2)).min(30.0)
}

fn maglia(g: &Griglia) -> Maglia {
    Maglia {
        colonne: g.colonne,
        righe: g.righe,
        x0: g.x0,
        z0: g.z0,
        passo: PASSO_QUOTE,
    }
}

/// Contorni del Lago Maggiore (tutto ciò che sta al suo livello), con le isole come buchi.
pub fn lago_grande(vere: &Griglia, livello: f64) -> Vec<Specchio> {
    let m = maglia(vere);
    let soglia = intero(livello + SOGLIA);
    let mut acqua: Vec<bool> = vere.quote.iter().map(|&q| q < soglia).collect();
    togli_piccoli(&mut acqua, m.colonne, (LAGO_MINIMO_M2 / 16.0) as usize);
    if !acqua.contains(&true) {
        return Vec::new();
    }
    // a terra il campo cresce con la quota (al massimo un metro): la riva cade nel punto giusto tra due punti della griglia
    let anelli = contorni(&m, |i| {
        let d = (vere.quote[i] - soglia) as f64 / UNITA;
        if acqua[i] {
            d.min(-0.05)
        } else {
            d.clamp(0.05, 1.0)
        }
    });
    let (mut laghi, mut isole) = (Vec::new(), Vec::new());
    // il verso dice chi è chi: il contorno più grande è di sicuro un lago
    let verso = anelli
        .iter()
        .map(|a| area(a))
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(1.0)
        .signum();
    for a in anelli {
        let s = area(&a) * verso;
        let a = semplifica(&a, 0.6);
        if a.len() < 3 {
            continue;
        }
        if s > 0.0 {
            laghi.push(Specchio {
                contorno: a,
                buchi: Vec::new(),
                quota: Some(livello),
            });
        } else if s < -40.0 {
            isole.push(a);
        }
    }
    laghi.sort_by(|a, b| area(&b.contorno).abs().total_cmp(&area(&a.contorno).abs()));
    for isola in isole {
        let p = isola[0];
        if let Some(l) = laghi
            .iter_mut()
            .rev()
            .find(|l| dentro(&l.contorno, p[0], p[1]))
        {
            l.buchi.push(isola);
        }
    }
    laghi
}

/// Scava il fondale di tutti gli specchi piani. Ritorna i metri d'acqua in ogni punto (0 a terra) e quanti punti
/// ha abbassato.
pub fn scava_fondali(griglia: &mut Griglia, regione: &Regione) -> (Vec<f32>, usize) {
    let m = maglia(griglia);
    let mut quota = vec![f32::NAN; m.punti()];
    for s in &regione.specchi {
        if let Some(q) = s.quota {
            riempi(&m, &s.contorno, &s.buchi, |i| quota[i] = q as f32);
        }
    }
    let acqua: Vec<bool> = quota.iter().map(|q| !q.is_nan()).collect();
    let mut argine = vec![false; m.punti()];
    for strada in poggiate(regione) {
        for (i, p) in strada.punti.windows(2).enumerate() {
            let raggio =
                strada.larghezza_in(i).max(strada.larghezza_in(i + 1)) as f64 / 2.0 + ARGINE;
            segna_vicini(&m, [p[0][0], p[0][2]], [p[1][0], p[1][2]], raggio, |k| {
                argine[k] = true
            });
        }
    }
    let distanza = distanza_dal_bordo(&acqua, m.colonne);
    let mut scavati = 0;
    let mut metri = vec![0f32; m.punti()];
    for i in 0..m.punti() {
        if !acqua[i] || argine[i] {
            continue;
        }
        let fondo = intero(quota[i] as f64 - profondita(distanza[i] as f64 * PASSO_QUOTE - 2.0));
        if griglia.quote[i] > fondo {
            griglia.quote[i] = fondo;
            scavati += 1;
        }
        metri[i] = (quota[i] - griglia.quote[i] as f32 / UNITA as f32).max(0.0);
    }
    (metri, scavati)
}

/// Chiama `segna(indice)` per i punti della maglia entro `raggio` metri dal segmento.
pub fn segna_vicini(
    m: &Maglia,
    a: [f64; 2],
    b: [f64; 2],
    raggio: f64,
    mut segna: impl FnMut(usize),
) {
    let limite = |v: f64, massimo: usize| v.clamp(0.0, massimo as f64 - 1.0) as usize;
    let c0 = limite(
        ((a[0].min(b[0]) - raggio - m.x0) / m.passo).ceil(),
        m.colonne,
    );
    let c1 = limite(
        ((a[0].max(b[0]) + raggio - m.x0) / m.passo).floor(),
        m.colonne,
    );
    let r0 = limite(((a[1].min(b[1]) - raggio - m.z0) / m.passo).ceil(), m.righe);
    let r1 = limite(
        ((a[1].max(b[1]) + raggio - m.z0) / m.passo).floor(),
        m.righe,
    );
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dz * dz;
    for r in r0..=r1 {
        for c in c0..=c1 {
            let i = r * m.colonne + c;
            let (x, z) = m.dove(i);
            let t = if l > 0.0 {
                (((x - a[0]) * dx + (z - a[1]) * dz) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if (x - a[0] - dx * t).hypot(z - a[1] - dz * t) <= raggio {
                segna(i);
            }
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_dati::formato::Strada;

    #[test]
    fn un_lago_ha_contorno_fondale_e_argine() {
        // conca piatta a 193,4 di raggio 150 m, attorno il terreno sale
        let n = 101;
        let metri: Vec<f32> = (0..n * n)
            .map(|i| {
                let d = ((i % n) as f32 * 4.0 - 200.0).hypot((i / n) as f32 * 4.0 - 200.0);
                193.4 + (d - 150.0).max(0.0) * 0.1
            })
            .collect();
        let vere = Griglia::da_metri(n, n, 0.0, 0.0, &metri).unwrap();
        let laghi = lago_grande(&vere, 193.3);
        assert_eq!(laghi.len(), 1);
        let r = (area(&laghi[0].contorno).abs() / std::f64::consts::PI).sqrt();
        assert!((r - 151.5).abs() < 2.0, "raggio {r}");
        let strada = Strada {
            larghezza: 6.0,
            punti: vec![[60.0, 194.0, 200.0], [160.0, 194.0, 200.0]],
            ..Default::default()
        };
        let regione = Regione {
            specchi: laghi,
            strade: vec![strada],
            ..Default::default()
        };
        let mut g = Griglia::da_metri(n, n, 0.0, 0.0, &metri).unwrap();
        let (acqua, scavati) = scava_fondali(&mut g, &regione);
        assert!(scavati > 3000 && acqua[50 * n + 50] > 5.0 && acqua[0] == 0.0);
        assert!(
            g.altezza(260.0, 200.0).unwrap() < 185.0,
            "al largo è profondo"
        );
        assert!(
            (g.altezza(100.0, 200.0).unwrap() - 193.4).abs() < 0.02,
            "sotto la strada no"
        );
        assert!(
            (g.altezza(20.0, 200.0).unwrap() - 196.4).abs() < 0.02,
            "a terra non cambia"
        );
    }
}
