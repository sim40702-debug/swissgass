//! Pelo dell'acqua di laghi e stagni.
//!
//! Nella 0.18.0 un lago è terreno piatto alla quota dell'acqua: ci si può finire sopra, e si va pianissimo. I tasselli nuovi
//! hanno invece il fondale scavato: qui si rimette il pelo dell'acqua, così le ruote restano dov'erano.

use super::griglia::{Celle, Griglia};
use sg_dati::formato::Specchio;

/// Altezza delle fasce in cui sono divisi i lati, per non guardarli tutti (il lago ne ha quasi 9000).
const FASCIA: f64 = 40.0;

#[derive(Clone, Debug)]
struct Piatto {
    quota: f64,
    /// x min, x max, z min, z max.
    riquadro: [f64; 4],
    /// Lati del contorno e dei buchi.
    lati: Vec<[[f64; 2]; 2]>,
    fasce: Griglia,
}

#[derive(Clone, Debug, Default)]
pub struct Acque(Vec<Piatto>);

impl Acque {
    /// Solo gli specchi con una quota: gli altri (fiumi larghi) seguono il terreno.
    pub fn new(specchi: &[Specchio]) -> Self {
        let uno = |s: &Specchio| {
            let quota = s.quota?;
            let giro = |c: &Vec<[f64; 2]>| {
                let n = c.len();
                (0..n).map(|i| [c[i], c[(i + 1) % n]]).collect::<Vec<_>>()
            };
            let mut lati = giro(&s.contorno);
            lati.extend(s.buchi.iter().flat_map(giro));
            let riquadro = s.contorno.iter().fold(
                [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ],
                |r, p| {
                    [
                        r[0].min(p[0]),
                        r[1].max(p[0]),
                        r[2].min(p[1]),
                        r[3].max(p[1]),
                    ]
                },
            );
            let celle: Vec<_> = lati
                .iter()
                .enumerate()
                .map(|(n, [a, b])| {
                    let z = (a[1].min(b[1]), a[1].max(b[1]));
                    (n as u32, Celle::di(FASCIA, (0.0, 0.0), z))
                })
                .collect();
            Some(Piatto {
                quota,
                riquadro,
                fasce: Griglia::new(FASCIA, &celle),
                lati,
            })
        };
        Self(specchi.iter().filter_map(uno).collect())
    }

    /// La quota `y` del fondo, o quella dell'acqua che ci sta sopra.
    pub fn sopra(&self, x: f64, z: f64, y: f64) -> f64 {
        let mut quota = y;
        for p in &self.0 {
            let r = p.riquadro;
            if p.quota <= quota || x < r[0] || x > r[1] || z < r[2] || z > r[3] {
                continue;
            }
            // metodo del raggio; i lati dei buchi riportano fuori da soli
            let mut dentro = false;
            for &n in p.fasce.qui(0.0, z) {
                let [i, j] = p.lati[n as usize];
                if (i[1] > z) != (j[1] > z)
                    && x < ((j[0] - i[0]) * (z - i[1])) / (j[1] - i[1]) + i[0]
                {
                    dentro = !dentro;
                }
            }
            if dentro {
                quota = p.quota;
            }
        }
        quota
    }
}
