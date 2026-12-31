//! Maglie del terreno con livelli di dettaglio che si trasformano l'uno nell'altro senza salti né fessure.
//!
//! Ogni vertice porta la quota che avrebbe nel livello più grossolano: lo shader passa dall'una all'altra con la distanza.
//! Dove due livelli si toccano, i vertici fini sono già arrivati alla forma grossolana e i bordi combaciano.

use sg_dati::coord::LATO_TASSELLO;

/// Una maglia quadrata: posizioni relative all'angolo del riquadro, y = quota.
#[derive(Clone, Debug, Default)]
pub struct Maglia {
    pub posizioni: Vec<[f32; 3]>,
    pub normali: Vec<[f32; 3]>,
    /// x = differenza di quota verso il livello più grossolano, y = 1 per i vertici della gonna.
    pub uv: Vec<[f32; 2]>,
    pub indici: Vec<u32>,
}

/// Quota interpolata su una griglia di passo `passo` (partendo da 0), sui due triangoli con diagonale NE-SO.
pub fn su_griglia(quota: &dyn Fn(f64, f64) -> f32, passo: f64, x: f64, z: f64) -> f32 {
    let (x0, z0) = ((x / passo).floor() * passo, (z / passo).floor() * passo);
    let (fx, fz) = (((x - x0) / passo) as f32, ((z - z0) / passo) as f32);
    let ne = quota(x0 + passo, z0);
    let so = quota(x0, z0 + passo);
    if fx + fz <= 1.0 {
        let no = quota(x0, z0);
        no + (ne - no) * fx + (so - no) * fz
    } else {
        let se = quota(x0 + passo, z0 + passo);
        se + (so - se) * (1.0 - fx) + (ne - se) * (1.0 - fz)
    }
}

/// Il livello più grossolano in cui un riquadro si trasforma.
#[derive(Clone, Copy)]
pub struct Prossimo<'a> {
    pub passo: f64,
    /// Dove cade l'angolo di questo riquadro nella griglia grossolana (m dal nodo prima, in x e in z).
    pub fase: [f64; 2],
    /// Quota nello stesso sistema del riquadro.
    pub quota: &'a dyn Fn(f64, f64) -> f32,
}

/// Costruisce un riquadro di lato `lato` metri con `celle` x `celle` quadrati.
///
/// - `quota(x, z)`: quota nel punto (metri dall'angolo; può uscire un po' dal riquadro);
/// - `prossimo`: il livello più grossolano, se c'è;
/// - `foro(x, z)`: vero se lì il terreno è tagliato (imbocchi delle gallerie).
pub fn maglia(
    lato: f64,
    celle: usize,
    quota: &dyn Fn(f64, f64) -> f32,
    prossimo: Option<Prossimo>,
    foro: &dyn Fn(f64, f64) -> bool,
) -> Maglia {
    let passo = lato / celle as f64;
    let n = celle + 1;
    let mut m = Maglia::default();
    m.posizioni.reserve(n * n + 4 * n);
    for r in 0..n {
        for c in 0..n {
            let (x, z) = (c as f64 * passo, r as f64 * passo);
            let y = quota(x, z);
            let dx = quota(x + passo, z) - quota(x - passo, z);
            let dz = quota(x, z + passo) - quota(x, z - passo);
            let v = glam::Vec3::new(-dx, 2.0 * passo as f32, -dz).normalize();
            let larga = match &prossimo {
                Some(p) => {
                    let [fx, fz] = p.fase;
                    let q = |x: f64, z: f64| (p.quota)(x - fx, z - fz);
                    su_griglia(&q, p.passo, x + fx, z + fz) - y
                }
                None => 0.0,
            };
            m.posizioni.push([x as f32, y, z as f32]);
            m.normali.push(v.to_array());
            m.uv.push([larga, 0.0]);
        }
    }
    let i = |c: usize, r: usize| (r * n + c) as u32;
    for r in 0..celle {
        for c in 0..celle {
            if foro((c as f64 + 0.5) * passo, (r as f64 + 0.5) * passo) {
                continue;
            }
            let (no, ne, so, se) = (i(c, r), i(c + 1, r), i(c, r + 1), i(c + 1, r + 1));
            m.indici.extend_from_slice(&[no, so, ne, ne, so, se]);
        }
    }
    // gonna: chiude le fessure di mezzo pixel che restano tra riquadri di livello diverso
    let giu = (passo as f32 * 0.35).clamp(0.6, 30.0);
    let mut lato_gonna = |fila: Vec<u32>, gira: bool| {
        let base = m.posizioni.len() as u32;
        for v in &fila {
            let mut p = m.posizioni[*v as usize];
            p[1] -= giu;
            m.posizioni.push(p);
            m.normali.push(m.normali[*v as usize]);
            let u = m.uv[*v as usize];
            m.uv.push([u[0], 1.0]);
        }
        for k in 0..fila.len() - 1 {
            let (a, b) = (fila[k], fila[k + 1]);
            let (c, d) = (base + k as u32, base + k as u32 + 1);
            if gira {
                m.indici.extend_from_slice(&[a, b, c, b, d, c]);
            } else {
                m.indici.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    };
    lato_gonna((0..n).map(|c| i(c, 0)).collect(), true);
    lato_gonna((0..n).map(|c| i(c, n - 1)).collect(), false);
    lato_gonna((0..n).map(|r| i(0, r)).collect(), false);
    lato_gonna((0..n).map(|r| i(n - 1, r)).collect(), true);
    m
}

/// Lato di un tassello, per comodità di chi usa questo modulo.
pub const LATO: f64 = LATO_TASSELLO;

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn guarda_in_su_e_i_livelli_combaciano() {
        let q = |x: f64, z: f64| (200.0 + 10.0 * (x * 0.05).sin() + z * 0.1) as f32;
        let fine = maglia(
            100.0,
            20,
            &q,
            Some(Prossimo {
                passo: 20.0,
                fase: [0.0; 2],
                quota: &q,
            }),
            &|_, _| false,
        );
        for t in fine.indici[..20 * 20 * 6].chunks(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| glam::Vec3::from(fine.posizioni[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
        // un vertice fine, trasformato, sta esattamente sulla maglia grossolana
        let grossa = maglia(100.0, 5, &q, None, &|_, _| false);
        let v = 10 * 21 + 4; // (20, 50): sulla griglia grossa solo in x
        let y = fine.posizioni[v][1] + fine.uv[v][0];
        let (a, b) = (
            grossa.posizioni[2 * 6 + 1][1],
            grossa.posizioni[3 * 6 + 1][1],
        );
        assert!((y - (a + b) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn i_fori_tolgono_celle() {
        let q = |_: f64, _: f64| 0.0;
        let piena = maglia(40.0, 10, &q, None, &|_, _| false).indici.len();
        let forata = maglia(40.0, 10, &q, None, &|x, z| x < 8.0 && z < 4.0)
            .indici
            .len();
        assert_eq!(piena - forata, 2 * 6);
    }
}
