//! Suolo pavimentato fatto di triangoli: piazze, stazione e marciapiedi di Locarno.

use super::griglia::{Celle, Griglia};

const CELLA: f64 = 4.0;

#[derive(Clone, Debug)]
struct Triangolo {
    v: [[f64; 3]; 3],
    den: f64,
    dato: u32,
}

#[derive(Clone, Debug)]
pub struct Triangoli {
    lista: Vec<Triangolo>,
    griglia: Griglia,
}

impl Triangoli {
    /// `facce` = (tre vertici, numero da ricordare). Le facce verticali (cordoli) e piatte si saltano.
    pub fn new(facce: impl Iterator<Item = ([[f64; 3]; 3], u32)>) -> Self {
        let lista: Vec<Triangolo> = facce
            .filter_map(|(v, dato)| {
                let [a, b, c] = v;
                let den = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
                (den.abs() >= 1e-5).then_some(Triangolo { v, den, dato })
            })
            .collect();
        let celle: Vec<_> = lista
            .iter()
            .enumerate()
            .map(|(n, t)| {
                let estremi = |k: usize| {
                    let [a, b, c] = [t.v[0][k], t.v[1][k], t.v[2][k]];
                    (a.min(b).min(c), a.max(b).max(c))
                };
                (n as u32, Celle::di(CELLA, estremi(0), estremi(2)))
            })
            .collect();
        Self {
            griglia: Griglia::new(CELLA, &celle),
            lista,
        }
    }

    /// Il triangolo sopra o sotto il punto con la quota più vicina a `y_vicino`: (quota, dato).
    pub fn qui(&self, x: f64, z: f64, y_vicino: f64) -> Option<(f64, u32)> {
        let mut migliore = None;
        let mut scarto = f64::INFINITY;
        for &n in self.griglia.qui(x, z) {
            let t = &self.lista[n as usize];
            let [p, q, r] = t.v;
            let a = ((q[2] - r[2]) * (x - r[0]) + (r[0] - q[0]) * (z - r[2])) / t.den;
            let b = ((r[2] - p[2]) * (x - r[0]) + (p[0] - r[0]) * (z - r[2])) / t.den;
            let c = 1.0 - a - b;
            if a < -1e-4 || b < -1e-4 || c < -1e-4 {
                continue;
            }
            let y = a * p[1] + b * q[1] + c * r[1];
            let d = (y - y_vicino).abs();
            if d < scarto {
                scarto = d;
                migliore = Some((y, t.dato));
            }
        }
        migliore
    }
}
