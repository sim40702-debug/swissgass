//! Una linea nello spazio da percorrere: punti e metri.

use glam::DVec3;

#[derive(Clone, Debug, Default)]
pub struct Percorso {
    pub punti: Vec<DVec3>,
    pub cum: Vec<f64>,
}

impl Percorso {
    pub fn nuovo(punti: Vec<DVec3>) -> Self {
        let mut cum = Vec::with_capacity(punti.len());
        let mut l = 0.0;
        for (i, p) in punti.iter().enumerate() {
            if i > 0 {
                l += p.distance(punti[i - 1]);
            }
            cum.push(l);
        }
        Self { punti, cum }
    }

    /// Curva dolce che passa per i punti dati (Catmull-Rom), con un punto ogni `passo` metri circa.
    pub fn dolce(punti: &[DVec3], passo: f64, chiusa: bool) -> Self {
        let n = punti.len();
        if n < 3 {
            return Self::nuovo(punti.to_vec());
        }
        let a = |i: isize| {
            if chiusa {
                punti[i.rem_euclid(n as isize) as usize]
            } else {
                punti[i.clamp(0, n as isize - 1) as usize]
            }
        };
        let tratti = if chiusa { n } else { n - 1 };
        let mut v = Vec::new();
        for i in 0..tratti as isize {
            let (p0, p1, p2, p3) = (a(i - 1), a(i), a(i + 1), a(i + 2));
            let k = (p1.distance(p2) / passo).ceil().max(1.0) as usize;
            for j in 0..k {
                let t = j as f64 / k as f64;
                let (t2, t3) = (t * t, t * t * t);
                v.push(
                    ((p1 * 2.0)
                        + (p2 - p0) * t
                        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                        + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                        * 0.5,
                );
            }
        }
        v.push(if chiusa { punti[0] } else { punti[n - 1] });
        Self::nuovo(v)
    }

    pub fn lunga(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0)
    }

    pub fn punto(&self, s: f64) -> DVec3 {
        let n = self.punti.len();
        if n < 2 {
            return self.punti.first().copied().unwrap_or_default();
        }
        let i = self
            .cum
            .partition_point(|c| *c <= s)
            .saturating_sub(1)
            .min(n - 2);
        let l = self.cum[i + 1] - self.cum[i];
        let t = if l > 0.0 {
            ((s - self.cum[i]) / l).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.punti[i].lerp(self.punti[i + 1], t)
    }
}

/// Angolo di chi guarda nella direzione `d`: 0 = nord, come nella fisica.
pub fn angolo(d: DVec3) -> f64 {
    (-d.x).atan2(-d.z)
}

/// Metri fatti dopo `t` secondi partendo e arrivando da fermi su `l` metri, e quanto dura tutto il viaggio.
pub fn viaggio(t: f64, l: f64, massima: f64, accelera: f64) -> (f64, f64) {
    let v = massima.min((l * accelera).sqrt());
    let ta = v / accelera;
    let da = 0.5 * v * ta;
    let durata = 2.0 * ta + (l - 2.0 * da) / v;
    let s = if t <= 0.0 {
        0.0
    } else if t < ta {
        0.5 * accelera * t * t
    } else if t < durata - ta {
        da + v * (t - ta)
    } else if t < durata {
        l - 0.5 * accelera * (durata - t) * (durata - t)
    } else {
        l
    };
    (s, durata)
}

/// Avanti e indietro con una sosta ai capi: metri dall'inizio e verso (1 andata, -1 ritorno, 0 fermo).
pub fn va_e_vieni(t: f64, l: f64, massima: f64, accelera: f64, sosta: f64) -> (f64, f64) {
    let (_, durata) = viaggio(0.0, l, massima, accelera);
    let q = t.rem_euclid(2.0 * (durata + sosta));
    if q < durata {
        (viaggio(q, l, massima, accelera).0, 1.0)
    } else if q < durata + sosta {
        (l, 0.0)
    } else if q < 2.0 * durata + sosta {
        (
            l - viaggio(q - durata - sosta, l, massima, accelera).0,
            -1.0,
        )
    } else {
        (0.0, 0.0)
    }
}
