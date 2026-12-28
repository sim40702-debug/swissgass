//! Ombre lontane e visibilità del cielo calcolate dal processore sulle quote del mondo.
//!
//! Da una griglia di quote (terreno, case, chiome) si ricava, con una passata sola nella direzione del sole, la quota
//! sotto la quale ogni punto è in ombra. Due mappe: vicina (2 m, 2 km) e lontana (24 m, 24 km). Lo shader fa una lettura
//! per pixel e così hanno ombra anche i versanti, i quartieri e i boschi fuori dalle ombre a cascata.

use bevy::math::Vec3;
use half::f16;
use rayon::prelude::*;

/// Griglia quadrata di quote (m). Indice (x, z): x verso est, z verso sud.
#[derive(Clone, Default)]
pub struct Griglia {
    pub lato: usize,
    pub passo: f32,
    /// Quota del suolo.
    pub suolo: Vec<f32>,
    /// Quota della cima degli ostacoli (uguale al suolo se non c'è niente).
    pub cima: Vec<f32>,
}

/// Quota sotto la quale ogni punto è coperto dal sole. `ammorbidisci`: gli ostacoli leggeri contano come pieni.
pub fn ombra(cime: &[f32], lato: usize, passo: f32, sole: Vec3) -> Vec<f32> {
    let n = lato;
    if sole.y <= 0.0 {
        return vec![9000.0; n * n];
    }
    let oriz = (sole.x * sole.x + sole.z * sole.z).sqrt();
    if oriz < 1e-4 {
        return vec![-9000.0; n * n];
    }
    let (dx, dz) = (sole.x / oriz, sole.z / oriz);
    let tan = sole.y / oriz;
    let mut out = vec![-9000.0f32; n * n];
    // si procede a file, dalla parte del sole: ogni punto guarda la fila prima, interpolando tra due vicini
    let lungo_x = dx.abs() >= dz.abs();
    let (a, b) = if lungo_x { (dx, dz) } else { (dz, dx) };
    let inclina = b / a.abs();
    let calo = passo / a.abs() * tan;
    let idx = |i: usize, j: usize| if lungo_x { j * n + i } else { i * n + j };
    for k in 1..n {
        let i = if a > 0.0 { n - 1 - k } else { k };
        let ip = if a > 0.0 { i + 1 } else { i - 1 };
        for j in 0..n {
            let y = (j as f32 + inclina).clamp(0.0, (n - 1) as f32);
            let j0 = y as usize;
            let j1 = (j0 + 1).min(n - 1);
            let f = y - j0 as f32;
            let q0 = cime[idx(ip, j0)].max(out[idx(ip, j0)]);
            let q1 = cime[idx(ip, j1)].max(out[idx(ip, j1)]);
            // tra una cima e un vuoto si prende la via di mezzo: bordi morbidi
            out[idx(i, j)] = q0 + (q1 - q0) * f - calo;
        }
    }
    out
}

/// Quanto cielo si vede da ogni punto del suolo (0-1), cercando l'orizzonte in 8 direzioni.
pub fn cielo_visibile(
    suolo: &[f32],
    cime: &[f32],
    lato: usize,
    passo: f32,
    raggio: f32,
) -> Vec<f32> {
    let n = lato as i32;
    const PASSI: usize = 7;
    let mut righe = vec![0.0f32; lato * lato];
    righe
        .par_chunks_mut(lato)
        .enumerate()
        .for_each(|(z, riga)| {
            for (x, v) in riga.iter_mut().enumerate() {
                let h = suolo[z * lato + x];
                let mut somma = 0.0;
                for k in 0..8 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_4 + 0.2;
                    let (s, c) = ang.sin_cos();
                    let mut tan: f32 = 0.0;
                    for p in 1..=PASSI {
                        let d = raggio * (p as f32 / PASSI as f32).powi(2) + passo;
                        let xi = (x as i32 + (c * d / passo).round() as i32).clamp(0, n - 1);
                        let zi = (z as i32 + (s * d / passo).round() as i32).clamp(0, n - 1);
                        tan = tan.max((cime[(zi * n + xi) as usize] - h) / d);
                    }
                    // parte di volta (pesata dal coseno) sopra l'orizzonte di altezza atan(tan)
                    somma += 1.0 / (1.0 + tan * tan);
                }
                *v = somma / 8.0;
            }
        });
    righe
}

/// Media mobile quadrata (raggio in celle), in due passate.
pub fn sfoca(v: &[f32], lato: usize, r: usize) -> Vec<f32> {
    let passata = |da: &[f32]| -> Vec<f32> {
        // risultato trasposto: due passate riportano gli assi al loro posto
        let mut out = vec![0.0; lato * lato];
        out.par_chunks_mut(lato).enumerate().for_each(|(x, col)| {
            let mut somma = 0.0;
            let prendi = |y: i32| da[y.clamp(0, lato as i32 - 1) as usize * lato + x];
            for y in -(r as i32)..=(r as i32) {
                somma += prendi(y);
            }
            let k = 1.0 / (2 * r + 1) as f32;
            for (y, c) in col.iter_mut().enumerate() {
                *c = somma * k;
                let y = y as i32;
                somma += prendi(y + r as i32 + 1) - prendi(y - r as i32);
            }
        });
        out
    };
    passata(&passata(v))
}

/// Massimo locale quadrato (raggio in celle), in due passate.
fn massimo(v: &[f32], lato: usize, r: i32) -> Vec<f32> {
    let passata = |da: &[f32]| -> Vec<f32> {
        let mut out = vec![0.0; lato * lato];
        out.par_chunks_mut(lato).enumerate().for_each(|(x, col)| {
            for (y, c) in col.iter_mut().enumerate() {
                let mut m = f32::MIN;
                for d in -r..=r {
                    let yy = (y as i32 + d).clamp(0, lato as i32 - 1) as usize;
                    m = m.max(da[yy * lato + x]);
                }
                *c = m;
            }
        });
        out
    };
    passata(&passata(v))
}

/// Una mappa pronta per la scheda video (RGBA16F) e la quota di base a cui è riferita.
pub struct MappaPronta {
    pub base: f32,
    pub dati: Vec<u8>,
}

/// Parti che non dipendono dal sole (cambiano solo quando ci si sposta).
#[derive(Clone)]
pub struct Fissa {
    pub griglia: Griglia,
    visibile: Vec<f32>,
    libero: Vec<f32>,
}

/// `vicina`: con case e alberi; altrimenti solo terreno a larga scala.
pub fn prepara_fissa(griglia: Griglia, vicina: bool) -> Fissa {
    let n = griglia.lato;
    let raggio = if vicina { 60.0 } else { 3500.0 };
    let mut visibile = cielo_visibile(&griglia.suolo, &griglia.cima, n, griglia.passo, raggio);
    let libero = if vicina {
        visibile = sfoca(&visibile, n, 1);
        sfoca(&massimo(&griglia.cima, n, 5), n, 3)
    } else {
        griglia.suolo.clone()
    };
    Fissa {
        griglia,
        visibile,
        libero,
    }
}

pub fn componi(fissa: &Fissa, sole: Vec3, vicina: bool) -> MappaPronta {
    let g = &fissa.griglia;
    let n = g.lato;
    let o = ombra(&g.cima, n, g.passo, sole);
    let al_sole: Vec<f32> = o
        .iter()
        .zip(&g.suolo)
        .map(|(o, s)| if *o > s + 0.3 { 0.0 } else { 1.0 })
        .collect();
    let attorno = sfoca(&al_sole, n, if vicina { 6 } else { 2 });
    let base = g.suolo.iter().copied().fold(f32::MAX, f32::min).floor();
    let mut dati = vec![0u8; n * n * 8];
    dati.par_chunks_mut(8).enumerate().for_each(|(i, p)| {
        let v = [
            (o[i] - base).clamp(-500.0, 9000.0),
            fissa.visibile[i],
            fissa.libero[i] - base,
            attorno[i],
        ];
        for (k, x) in v.iter().enumerate() {
            p[k * 2..k * 2 + 2].copy_from_slice(&f16::from_f32(*x).to_le_bytes());
        }
    });
    MappaPronta { base, dati }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn un_muro_fa_ombra_dalla_parte_giusta() {
        let n = 64;
        let mut cime = vec![0.0; n * n];
        for z in 0..n {
            cime[z * n + 32] = 10.0;
        }
        // sole a est a 45 gradi: ombra lunga 10 m verso ovest
        let o = ombra(&cime, n, 1.0, Vec3::new(1.0, 1.0, 0.0).normalize());
        assert!((o[20 * n + 27] - 5.0).abs() < 0.3, "{}", o[20 * n + 27]);
        assert!(o[20 * n + 20] < 0.0, "oltre 10 m è di nuovo sole");
        assert!(o[20 * n + 40] < 0.0, "verso il sole niente ombra");
    }

    #[test]
    fn in_un_vicolo_si_vede_meno_cielo() {
        let n = 64;
        let suolo = vec![0.0; n * n];
        let mut cime = suolo.clone();
        for z in 0..n {
            for x in (0..29).chain(35..n) {
                cime[z * n + x] = 15.0;
            }
        }
        let v = cielo_visibile(&suolo, &cime, n, 1.0, 40.0);
        assert!(
            v[32 * n + 32] < 0.6 && v[32 * n + 32] > 0.05,
            "{}",
            v[32 * n + 32]
        );
        let aperto = cielo_visibile(&suolo, &suolo, n, 1.0, 40.0);
        assert!(aperto[32 * n + 32] > 0.99);
    }

    #[test]
    fn la_sfocatura_conserva_la_media() {
        let mut v = vec![0.0; 32 * 32];
        v[16 * 32 + 10] = 1.0;
        let s = sfoca(&v, 32, 2);
        assert!((s.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(s[16 * 32 + 10] > 0.0 && s[14 * 32 + 12] > 0.0 && s[10 * 32 + 16] == 0.0);
    }
}
