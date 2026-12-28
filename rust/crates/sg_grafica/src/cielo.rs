//! Atmosfera fisica calcolata dal processore (modello di Hillaire 2020: Rayleigh, Mie, ozono, dispersione multipla).
//!
//! Il risultato è una piccola tabella del cielo (direzione → luce) che la scheda video legge con una sola lettura:
//! sul portatile con grafica integrata il cielo, la foschia e la luce indiretta costano così quasi niente.
//! La tabella si rifà in secondo piano quando il sole si è mosso abbastanza.

use bevy::math::Vec3;
use rayon::prelude::*;
use std::f32::consts::PI;

const RAGGIO_TERRA: f32 = 6360.0; // km
const RAGGIO_ARIA: f32 = 6460.0; // km

/// Larghezza e altezza della tabella del cielo.
pub const CIELO_L: usize = 256;
pub const CIELO_A: usize = 128;

/// Luce del sole fuori dall'atmosfera (lux).
pub const SOLE_LUX: f32 = 128_000.0;

/// Aria di oggi: quanta foschia (polvere e umidità) c'è.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aria {
    /// 1 = giornata limpida, 3-5 = afa.
    pub torbida: f32,
    /// Quota dell'osservatore sul mare, km.
    pub quota_km: f32,
}

impl Default for Aria {
    fn default() -> Self {
        Self {
            torbida: 1.3,
            quota_km: 0.25,
        }
    }
}

struct Mezzo {
    rayleigh: Vec3,
    mie: f32,
    estinzione: Vec3,
}

fn mezzo(aria: &Aria, h: f32) -> Mezzo {
    let r = Vec3::new(5.802e-3, 13.558e-3, 33.1e-3) * (-h / 8.0).exp();
    let densita_mie = (-h / 1.2).exp() * aria.torbida;
    let mie = 3.996e-3 * densita_mie;
    let ozono = Vec3::new(0.650e-3, 1.881e-3, 0.085e-3) * (1.0 - (h - 25.0).abs() / 15.0).max(0.0);
    Mezzo {
        rayleigh: r,
        mie,
        estinzione: r + Vec3::splat(4.44e-3 * densita_mie) + ozono,
    }
}

/// Distanza (km) dal punto a quota `r` nella direzione con coseno `mu` fino a terra o al bordo dell'aria.
fn fino_al_bordo(r: f32, mu: f32) -> (f32, bool) {
    let terra = r * r * (mu * mu - 1.0) + RAGGIO_TERRA * RAGGIO_TERRA;
    if mu < 0.0 && terra >= 0.0 {
        return ((-r * mu - terra.sqrt()).max(0.0), true);
    }
    let aria = r * r * (mu * mu - 1.0) + RAGGIO_ARIA * RAGGIO_ARIA;
    ((-r * mu + aria.max(0.0).sqrt()).max(0.0), false)
}

const TRASM_L: usize = 256;
const TRASM_A: usize = 64;

/// Tabelle che dipendono solo dall'aria, non dal sole.
pub struct Atmosfera {
    aria: Aria,
    trasmittanza: Vec<Vec3>,
    multipla: Vec<Vec3>,
}

const MULTI: usize = 32;

impl Atmosfera {
    pub fn nuova(aria: Aria) -> Self {
        let mut a = Self {
            aria,
            trasmittanza: Vec::new(),
            multipla: Vec::new(),
        };
        a.trasmittanza = (0..TRASM_L * TRASM_A)
            .into_par_iter()
            .map(|i| {
                let u = (i % TRASM_L) as f32 / (TRASM_L - 1) as f32;
                let v = (i / TRASM_L) as f32 / (TRASM_A - 1) as f32;
                let r = RAGGIO_TERRA + v * v * (RAGGIO_ARIA - RAGGIO_TERRA);
                let mu = Self::mu_da_u(u);
                let (lunga, _) = fino_al_bordo(r, mu);
                let passi = 40;
                let mut ottica = Vec3::ZERO;
                for k in 0..passi {
                    let t = (k as f32 + 0.5) / passi as f32 * lunga;
                    let h = (r * r + t * t + 2.0 * r * t * mu).sqrt() - RAGGIO_TERRA;
                    ottica += mezzo(&aria, h.max(0.0)).estinzione * (lunga / passi as f32);
                }
                (-ottica).exp()
            })
            .collect();
        a.multipla = (0..MULTI * MULTI)
            .into_par_iter()
            .map(|i| a.dispersione_multipla(i % MULTI, i / MULTI))
            .collect();
        a
    }

    pub fn aria(&self) -> Aria {
        self.aria
    }

    // più precisione attorno all'orizzonte
    fn mu_da_u(u: f32) -> f32 {
        let x = u * 2.0 - 1.0;
        x.signum() * x * x
    }
    fn u_da_mu(mu: f32) -> f32 {
        0.5 + 0.5 * mu.signum() * mu.abs().sqrt()
    }

    /// Quanta luce passa da `r` (km dal centro della Terra) verso il cielo nella direzione `mu`; 0 se c'è la Terra.
    pub fn trasmittanza(&self, r: f32, mu: f32) -> Vec3 {
        // la Terra copre il sole: sfuma su mezzo grado, come il disco vero
        let orizzonte = -(1.0 - (RAGGIO_TERRA / r).powi(2)).max(0.0).sqrt();
        let visibile = ((mu - orizzonte) / 0.0093 + 0.5).clamp(0.0, 1.0);
        if visibile <= 0.0 {
            return Vec3::ZERO;
        }
        let x = Self::u_da_mu(mu.max(orizzonte + 1e-4)) * (TRASM_L - 1) as f32;
        let v = ((r - RAGGIO_TERRA) / (RAGGIO_ARIA - RAGGIO_TERRA))
            .clamp(0.0, 1.0)
            .sqrt()
            * (TRASM_A - 1) as f32;
        bilineare(&self.trasmittanza, TRASM_L, TRASM_A, x, v) * visibile
    }

    fn dispersione_multipla(&self, ix: usize, iy: usize) -> Vec3 {
        let mu_sole = Self::mu_da_u((ix as f32 + 0.5) / MULTI as f32);
        let r = RAGGIO_TERRA
            + 0.01
            + ((iy as f32 + 0.5) / MULTI as f32).powi(2) * (RAGGIO_ARIA - RAGGIO_TERRA - 0.02);
        let sole = Vec3::new((1.0 - mu_sole * mu_sole).max(0.0).sqrt(), mu_sole, 0.0);
        let (mut secondo, mut fattore) = (Vec3::ZERO, Vec3::ZERO);
        let lati = 8;
        for i in 0..lati * lati {
            let teta = PI * (i / lati) as f32 / lati as f32 + PI / lati as f32 * 0.5;
            let phi = 2.0 * PI * ((i % lati) as f32 + 0.5) / lati as f32;
            let dir = Vec3::new(teta.sin() * phi.cos(), teta.cos(), teta.sin() * phi.sin());
            let peso = teta.sin() * PI / lati as f32 * 2.0 * PI / lati as f32;
            let (lunga, terra) = fino_al_bordo(r, dir.y);
            let passi = 16;
            let dt = lunga / passi as f32;
            let (mut passa, mut l2, mut lf) = (Vec3::ONE, Vec3::ZERO, Vec3::ZERO);
            for k in 0..passi {
                let p = Vec3::new(0.0, r, 0.0) + dir * ((k as f32 + 0.5) * dt);
                let rp = p.length();
                let m = mezzo(&self.aria, (rp - RAGGIO_TERRA).max(0.0));
                let sparsa = m.rayleigh + Vec3::splat(m.mie);
                let att = (-m.estinzione * dt).exp();
                let int = (Vec3::ONE - att) / m.estinzione.max(Vec3::splat(1e-7));
                let ts = self.trasmittanza(rp, p.dot(sole) / rp);
                l2 += passa * sparsa * ts * int / (4.0 * PI);
                lf += passa * sparsa * int;
                passa *= att;
            }
            if terra {
                let p = (Vec3::new(0.0, r, 0.0) + dir * lunga).normalize();
                l2 += passa
                    * self.trasmittanza(RAGGIO_TERRA + 0.001, p.dot(sole))
                    * p.dot(sole).max(0.0)
                    * 0.2
                    / PI;
            }
            secondo += l2 * peso;
            fattore += lf * peso / (4.0 * PI);
        }
        secondo / (4.0 * PI) / (Vec3::ONE - fattore / (1.0)).max(Vec3::splat(0.05))
    }

    fn multipla_in(&self, r: f32, mu_sole: f32) -> Vec3 {
        let x = Self::u_da_mu(mu_sole) * MULTI as f32 - 0.5;
        let y = ((r - RAGGIO_TERRA) / (RAGGIO_ARIA - RAGGIO_TERRA))
            .clamp(0.0, 1.0)
            .sqrt()
            * MULTI as f32
            - 0.5;
        bilineare(&self.multipla, MULTI, MULTI, x, y)
    }

    /// Colore e forza della luce diretta (per 1 lux fuori dall'atmosfera) a terra.
    pub fn luce_diretta(&self, dir_sole: Vec3) -> Vec3 {
        self.trasmittanza(RAGGIO_TERRA + self.aria.quota_km, dir_sole.y)
    }

    /// Luce del cielo nella direzione `dir` per 1 lux di sole (cd/m² per lux).
    pub fn radianza(&self, dir: Vec3, sole: Vec3, passi: usize) -> Vec3 {
        let r0 = RAGGIO_TERRA + self.aria.quota_km;
        let (lunga, terra) = fino_al_bordo(r0, dir.y);
        let cos = dir.dot(sole);
        let fase_r = 3.0 / (16.0 * PI) * (1.0 + cos * cos);
        // Mie di Cornette-Shanks, più un alone largo: attorno al sole basso l'aria di valle brilla
        let cs = |g: f32| {
            3.0 / (8.0 * PI) * (1.0 - g * g) * (1.0 + cos * cos)
                / ((2.0 + g * g) * (1.0 + g * g - 2.0 * g * cos).max(1e-4).powf(1.5))
        };
        let fase_m = 0.75 * cs(0.8) + 0.25 * cs(0.5);
        let (mut passa, mut luce) = (Vec3::ONE, Vec3::ZERO);
        let mut prima = 0.0;
        for k in 0..passi {
            // passi più fitti vicino
            let x = (k + 1) as f32 / passi as f32;
            let dopo = lunga * x * x;
            let (dt, t) = (dopo - prima, (dopo + prima) * 0.5);
            prima = dopo;
            let p = Vec3::new(0.0, r0, 0.0) + dir * t;
            let rp = p.length();
            let m = mezzo(&self.aria, (rp - RAGGIO_TERRA).max(0.0));
            let mu_s = p.dot(sole) / rp;
            let ts = self.trasmittanza(rp, mu_s);
            let multi = self.multipla_in(rp, mu_s);
            let s = m.rayleigh * (ts * fase_r + multi) + Vec3::splat(m.mie) * (ts * fase_m + multi);
            let att = (-m.estinzione * dt).exp();
            luce += passa * s * (Vec3::ONE - att) / m.estinzione.max(Vec3::splat(1e-7));
            passa *= att;
        }
        if terra {
            let p = (Vec3::new(0.0, r0, 0.0) + dir * lunga).normalize();
            let mu = p.dot(sole);
            luce += passa
                * self.trasmittanza(RAGGIO_TERRA + 0.01, mu)
                * mu.max(0.0)
                * Vec3::new(0.10, 0.12, 0.09)
                / PI;
        }
        luce
    }
}

fn bilineare(t: &[Vec3], l: usize, a: usize, x: f32, y: f32) -> Vec3 {
    let (x, y) = (x.clamp(0.0, (l - 1) as f32), y.clamp(0.0, (a - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(l - 1), (y0 + 1).min(a - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    t[y0 * l + x0]
        .lerp(t[y0 * l + x1], fx)
        .lerp(t[y1 * l + x0].lerp(t[y1 * l + x1], fx), fy)
}

/// Direzione del centro del pixel (x, y) della tabella del cielo.
/// u = azimut (0 = nord −z, cresce verso est), v = altezza con più pixel all'orizzonte (0 = nadir, 1 = zenit).
pub fn direzione_pixel(x: usize, y: usize) -> Vec3 {
    let u = (x as f32 + 0.5) / CIELO_L as f32;
    let v = (y as f32 + 0.5) / CIELO_A as f32 * 2.0 - 1.0;
    let el = v.signum() * v * v * PI * 0.5;
    let az = u * 2.0 * PI;
    Vec3::new(el.cos() * az.sin(), el.sin(), -el.cos() * az.cos())
}

/// Tabella del cielo per un astro (sole o luna), per 1 lux: `CIELO_L` x `CIELO_A`.
pub fn tabella(atm: &Atmosfera, astro: Vec3) -> Vec<Vec3> {
    (0..CIELO_L * CIELO_A)
        .into_par_iter()
        .map(|i| atm.radianza(direzione_pixel(i % CIELO_L, i / CIELO_L), astro, 28))
        .collect()
}

/// Nove coefficienti di armoniche sferiche dell'illuminamento (già convoluti con il coseno e divisi per pi greco:
/// moltiplicati per l'albedo danno la luce riflessa).
pub fn armoniche(tabella: &[Vec3], suolo: Vec3) -> [Vec3; 9] {
    let mut c = [Vec3::ZERO; 9];
    for (i, l) in tabella.iter().enumerate() {
        let (x, y) = (i % CIELO_L, i / CIELO_L);
        let d = direzione_pixel(x, y);
        // sotto l'orizzonte non c'è cielo ma il suolo illuminato
        let l = if d.y < 0.0 { suolo } else { *l };
        let v0 = y as f32 / CIELO_A as f32 * 2.0 - 1.0;
        let v1 = (y + 1) as f32 / CIELO_A as f32 * 2.0 - 1.0;
        let alt = |v: f32| (v.signum() * v * v * PI * 0.5).sin();
        let peso = (alt(v1) - alt(v0)) * 2.0 * PI / CIELO_L as f32;
        for (k, b) in base_sh(d).iter().enumerate() {
            c[k] += l * *b * peso;
        }
    }
    const A: [f32; 9] = [
        1.0,
        2.0 / 3.0,
        2.0 / 3.0,
        2.0 / 3.0,
        0.25,
        0.25,
        0.25,
        0.25,
        0.25,
    ];
    for k in 0..9 {
        c[k] *= A[k];
    }
    c
}

pub fn base_sh(d: Vec3) -> [f32; 9] {
    [
        0.282095,
        0.488603 * d.y,
        0.488603 * d.z,
        0.488603 * d.x,
        1.092548 * d.x * d.y,
        1.092548 * d.y * d.z,
        0.315392 * (3.0 * d.z * d.z - 1.0),
        1.092548 * d.x * d.z,
        0.546274 * (d.x * d.x - d.y * d.y),
    ]
}

#[cfg(test)]
mod prove {
    use super::*;

    fn atm() -> Atmosfera {
        Atmosfera::nuova(Aria::default())
    }

    #[test]
    fn mezzogiorno_azzurro_e_tramonto_arancio() {
        let a = atm();
        let alto = Vec3::new(0.0, 0.8, 0.6);
        let zenit = a.radianza(Vec3::new(0.0, 0.95, -0.3).normalize(), alto, 32) * SOLE_LUX;
        assert!(
            zenit.z > zenit.x * 1.8,
            "il cielo di giorno è azzurro: {zenit}"
        );
        assert!(
            zenit.y > 1000.0 && zenit.y < 12000.0,
            "luminanza vera del cielo: {zenit}"
        );
        let basso = Vec3::new(1.0, 0.035, 0.0).normalize();
        let sole = a.luce_diretta(basso);
        assert!(sole.x > sole.z * 3.0, "il sole basso è arancio: {sole}");
        let giorno = a.luce_diretta(alto) * SOLE_LUX;
        assert!(
            giorno.y > 80_000.0 && giorno.y < 115_000.0,
            "sole a terra {giorno}"
        );
    }

    #[test]
    fn di_notte_il_sole_non_illumina() {
        assert_eq!(
            atm().luce_diretta(Vec3::new(1.0, -0.2, 0.0).normalize()),
            Vec3::ZERO
        );
    }

    #[test]
    fn armoniche_di_un_cielo_uniforme() {
        let t = vec![Vec3::ONE; CIELO_L * CIELO_A];
        let c = armoniche(&t, Vec3::ONE);
        // un cielo uniforme di luminanza 1 dà irradianza pi: divisa per pi fa 1 in ogni direzione
        for d in [Vec3::Y, Vec3::X, Vec3::NEG_Z] {
            let e: f32 = base_sh(d).iter().zip(c).map(|(b, c)| b * c.x).sum();
            assert!((e - 1.0).abs() < 0.02, "{e}");
        }
    }
}
