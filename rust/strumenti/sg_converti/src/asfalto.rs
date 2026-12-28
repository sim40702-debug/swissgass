//! Le carreggiate come superfici: campioni a passo di un metro, e la regola "il terreno non spunta mai dall'asfalto".

use crate::griglia::{Griglia, IGNOTO, UNITA};
use sg_dati::formato::{Regione, Strada};

/// Il terreno deve stare almeno così sotto l'asfalto in ogni punto della carreggiata (metri).
/// Nei punti della griglia che toccano una carreggiata sono 15 cm; tra un punto e l'altro ne bastano 5.
pub const MARGINE: f64 = 0.05;

/// Le strade che devono avere il terreno sotto: non le gallerie nella montagna e non i ponti. I sottopassi corti sì.
pub fn poggiate(regione: &Regione) -> impl Iterator<Item = &Strada> {
    regione
        .strade
        .iter()
        .filter(|s| !s.ponte && (!s.galleria || s.volta > 0.0))
        .chain(
            regione.pedonali.iter().filter(|s| {
                !s.ponte && !s.galleria && s.tipo != sg_dati::formato::TipoStrada::Pontile
            }),
        )
}

/// Chiama `f(x, y, z)` sui punti della carreggiata, circa uno ogni metro in lungo e in largo, sullo stesso nastro che si
/// disegna (bordi perpendicolari alla direzione media in ogni punto, `aggiungiNastro` della 0.18.0).
pub fn campiona(strada: &Strada, mut f: impl FnMut(f64, f64, f64)) {
    let p = &strada.punti;
    let n = p.len();
    if n < 2 {
        return;
    }
    let bordo = |i: usize| {
        let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(n - 1)]);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let l = dx.hypot(dz);
        let l = if l == 0.0 { 1.0 } else { l };
        let meta = strada.larghezza_in(i) as f64 / 2.0;
        (-dz / l * meta, dx / l * meta)
    };
    let mut prima = bordo(0);
    for i in 0..n - 1 {
        let dopo = bordo(i + 1);
        let (a, b) = (p[i], p[i + 1]);
        let lungo = (b[0] - a[0]).hypot(b[2] - a[2]);
        let largo = 2.0 * prima.0.hypot(prima.1).max(dopo.0.hypot(dopo.1));
        let (passi, file) = (
            lungo.ceil().max(1.0) as usize,
            largo.ceil().max(1.0) as usize,
        );
        let ultimo = if i + 2 == n { passi } else { passi - 1 };
        for k in 0..=ultimo {
            let t = k as f64 / passi as f64;
            let c = [0, 1, 2].map(|m| a[m] + (b[m] - a[m]) * t);
            let lato = (
                prima.0 + (dopo.0 - prima.0) * t,
                prima.1 + (dopo.1 - prima.1) * t,
            );
            for m in 0..=file {
                let s = m as f64 / file as f64 * 2.0 - 1.0;
                f(c[0] + lato.0 * s, c[1], c[2] + lato.1 * s);
            }
        }
        prima = dopo;
    }
}

/// Esito del controllo "terreno sotto l'asfalto".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Esito {
    pub campioni: u64,
    /// Punti dove il terreno passa sopra l'asfalto.
    pub sopra: u64,
    /// Punti dove sta sotto, ma di meno di [`MARGINE`].
    pub vicini: u64,
    /// Quanto spunta nel punto peggiore, in metri (0 = mai).
    pub peggio: f64,
}

pub fn controlla(griglia: &Griglia, regione: &Regione) -> Esito {
    let mut e = Esito::default();
    for strada in poggiate(regione) {
        campiona(strada, |x, y, z| {
            if let Some(t) = griglia.altezza(x, z) {
                e.campioni += 1;
                let d = t - y;
                if d > 0.0 {
                    e.sopra += 1;
                    e.peggio = e.peggio.max(d);
                } else if d > -MARGINE {
                    e.vicini += 1;
                }
            }
        });
    }
    e
}

/// Abbassa il terreno dove non rispetta la regola. Ritorna quanti punti della griglia ha toccato.
/// Si abbassano solo i punti del triangolo che copre il campione, di quanto manca.
pub fn correggi(griglia: &mut Griglia, regione: &Regione) -> usize {
    let mut toccati = std::collections::BTreeSet::new();
    for _ in 0..20 {
        let mut cambiati = 0usize;
        for strada in poggiate(regione) {
            campiona(strada, |x, y, z| {
                let Some((c, r, fx, fz)) = griglia.cella(x, z) else {
                    return;
                };
                let Some(t) = griglia.altezza(x, z) else {
                    return;
                };
                let troppo = t - (y - MARGINE);
                if troppo <= 1e-9 {
                    return;
                }
                let giu = (troppo * UNITA).ceil() as i32;
                let i = r * griglia.colonne + c;
                let n = griglia.colonne;
                let angoli = if fx + fz <= 1.0 {
                    [i, i + 1, i + n]
                } else {
                    [i + n + 1, i + n, i + 1]
                };
                for k in angoli {
                    if griglia.quote[k] != IGNOTO {
                        griglia.quote[k] -= giu;
                        toccati.insert(k);
                    }
                }
                cambiati += 1;
            });
        }
        if cambiati == 0 {
            break;
        }
    }
    toccati.len()
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn il_terreno_che_spunta_viene_abbassato() {
        // un piano inclinato e una strada orizzontale che ci entra dentro
        let n = 51;
        let metri: Vec<f32> = (0..n * n).map(|i| 100.0 + (i % n) as f32 * 0.2).collect();
        let mut g = Griglia::da_metri(n, n, 0.0, 0.0, &metri).unwrap();
        let regione = Regione {
            strade: vec![Strada {
                larghezza: 6.0,
                punti: vec![
                    [11.0, 103.0, 33.0],
                    [90.0, 103.0, 41.0],
                    [150.0, 103.0, 90.0],
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let prima = controlla(&g, &regione);
        assert!(prima.sopra > 100 && prima.peggio > 3.0);
        assert!(correggi(&mut g, &regione) > 0);
        let dopo = controlla(&g, &regione);
        assert_eq!(
            (dopo.sopra, dopo.vicini, dopo.campioni),
            (0, 0, prima.campioni)
        );
    }
}
