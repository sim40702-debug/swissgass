//! Urti con gli edifici: port di `dentroEdificio` (edifici.js) e `sottoPortico` (locarno.js).

use super::griglia::{Celle, Griglia};
use crate::matematica::hypot;

const CELLA: f64 = 40.0;
const PORTICO_PROFONDO: f64 = 3.2;
const PORTICO_ALTO: f64 = 4.0;
const PORTICO_CAMPATA: f64 = 4.2;
const PORTICO_PILASTRO: f64 = 0.7;

/// Quello che serve di un edificio per gli urti.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdificioSolido {
    /// Contorno (x, z) nelle coordinate del gioco.
    pub contorno: Vec<[f64; 2]>,
    pub base: f64,
    pub cima: f64,
    /// Lati con il portico: (lato, quota del pavimento).
    pub portici: Vec<(usize, f64)>,
}

impl EdificioSolido {
    fn contiene(&self, x: f64, z: f64) -> bool {
        let mut dentro = false;
        let Some(mut j) = self.contorno.last() else {
            return false;
        };
        for i in &self.contorno {
            if (i[1] > z) != (j[1] > z) && x < ((j[0] - i[0]) * (z - i[1])) / (j[1] - i[1]) + i[0] {
                dentro = !dentro;
            }
            j = i;
        }
        dentro
    }

    /// Sotto il portico si passa: solo i pilastri fermano la moto.
    fn sotto_portico(&self, x: f64, z: f64, y: f64) -> bool {
        let n = self.contorno.len();
        for &(lato, pavimento) in &self.portici {
            if lato >= n || y > pavimento + PORTICO_ALTO - 0.2 {
                continue;
            }
            let (a, b) = (self.contorno[lato], self.contorno[(lato + 1) % n]);
            let l = hypot(b[0] - a[0], b[1] - a[1]);
            let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let s = (x - a[0]) * u[0] + (z - a[1]) * u[1];
            let d = ((x - a[0]) * u[1] - (z - a[1]) * u[0]).abs();
            if s < -0.4 || s > l + 0.4 || d > PORTICO_PROFONDO {
                continue;
            }
            if d > PORTICO_PILASTRO {
                return true;
            }
            // Math.round di JavaScript: la metà va verso l'alto
            let tondo = |v: f64| (v + 0.5).floor();
            let passo = l / tondo(l / PORTICO_CAMPATA).max(1.0);
            if (s - tondo(s / passo) * passo).abs() > PORTICO_PILASTRO / 2.0 {
                return true;
            }
        }
        false
    }
}

/// Un gruppo di edifici (quelli di un tassello) con la sua griglia.
#[derive(Clone, Debug)]
pub struct Edifici {
    lista: Vec<EdificioSolido>,
    griglia: Griglia,
}

impl Edifici {
    pub fn new(lista: Vec<EdificioSolido>) -> Self {
        let celle: Vec<_> = lista
            .iter()
            .enumerate()
            .filter(|(_, e)| e.contorno.len() >= 3)
            .map(|(n, e)| {
                let estremi = |k: usize| {
                    e.contorno
                        .iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                            (a.min(p[k]), b.max(p[k]))
                        })
                };
                (n as u32, Celle::di(CELLA, estremi(0), estremi(1)))
            })
            .collect();
        Self {
            griglia: Griglia::new(CELLA, &celle),
            lista,
        }
    }

    pub fn dentro(&self, x: f64, z: f64, y: f64) -> bool {
        self.griglia.qui(x, z).iter().any(|&n| {
            let e = &self.lista[n as usize];
            y < e.cima && y > e.base - 2.0 && e.contiene(x, z) && !e.sotto_portico(x, z, y)
        })
    }
}
