//! I nodi WebAudio che `audio.js` usa, rifatti uguali: oscillatori "sawtooth" e "square" con le tabelle a banda
//! limitata di Chromium, `BiquadFilter` con le formule della specifica, `setTargetAtTime`.
//!
//! Il suono di oggi non passa da altri nodi (niente `WaveShaper`, `Convolver` o compressori).

use std::f64::consts::PI;

/// Forma d'onda di un `OscillatorNode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Onda {
    DenteDiSega,
    Quadra,
}

/// Tabelle a banda limitata, tre per ottava, come `PeriodicWave` di Chromium: più la nota è alta, meno armoniche
/// contiene la tabella, così niente supera metà della frequenza di campionamento.
#[derive(Clone, Debug)]
pub(crate) struct Tabelle {
    misura: usize,
    strati: usize,
    dati: Vec<f32>,
    nota_minima: f64,
}

impl Tabelle {
    pub fn new(onda: Onda, fc: f64) -> Self {
        let misura: usize = if fc <= 24_000.0 {
            2048
        } else if fc <= 88_200.0 {
            4096
        } else {
            16_384
        };
        let meta = misura / 2;
        let strati = (0.5 + 3.0 * (misura as f64).log2()) as usize;
        let mut dati = vec![0.0f32; misura * strati];
        let mut scala = 1.0;
        let mut re = vec![0.0f64; misura];
        let mut im = vec![0.0f64; misura];
        for strato in 0..strati {
            let armoniche =
                ((2f64.powf(-(strato as f64) / 3.0) * meta as f64) as usize).min(meta - 1);
            re.fill(0.0);
            im.fill(0.0);
            for n in 1..=armoniche {
                let peso = 2.0 / (n as f64 * PI);
                let b = match onda {
                    Onda::DenteDiSega => {
                        if n % 2 == 1 {
                            peso
                        } else {
                            -peso
                        }
                    }
                    Onda::Quadra => {
                        if n % 2 == 1 {
                            2.0 * peso
                        } else {
                            0.0
                        }
                    }
                };
                // b·sen(nx) come coppia di frequenze opposte
                im[n] = -b / 2.0;
                im[misura - n] = b / 2.0;
            }
            trasformata_inversa(&mut re, &mut im);
            if strato == 0 {
                let massimo = re.iter().fold(0.0f64, |m, x| m.max(x.abs()));
                scala = 1.0 / massimo.max(1e-9);
            }
            for (d, x) in dati[strato * misura..].iter_mut().zip(&re) {
                *d = (x * scala) as f32;
            }
        }
        Self {
            misura,
            strati,
            dati,
            nota_minima: fc / 2.0 / meta as f64,
        }
    }

    /// Valore alla fase `fase` (0-1) per una nota di `hz`.
    #[inline]
    fn leggi(&self, fase: f64, strato: usize, quota: f32) -> f32 {
        let posto = fase * self.misura as f64;
        let i = posto as usize & (self.misura - 1);
        let f = (posto - posto.floor()) as f32;
        let j = (i + 1) & (self.misura - 1);
        let a = &self.dati[strato * self.misura..][..self.misura];
        let sopra = (strato + 1).min(self.strati - 1);
        let b = &self.dati[sopra * self.misura..][..self.misura];
        let ya = a[i] + (a[j] - a[i]) * f;
        let yb = b[i] + (b[j] - b[i]) * f;
        ya + (yb - ya) * quota
    }

    fn strato(&self, hz: f64) -> (usize, f32) {
        let rapporto = if hz > 0.0 { hz / self.nota_minima } else { 0.5 };
        let posto = (1.0 + rapporto.log2() * 3.0).clamp(0.0, (self.strati - 1) as f64);
        (posto as usize, (posto - posto.floor()) as f32)
    }
}

/// Trasformata di Fourier inversa sul posto (senza dividere per la misura).
fn trasformata_inversa(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut lato = 2;
    while lato <= n {
        let passo = 2.0 * PI / lato as f64;
        for k in 0..lato / 2 {
            let (s, c) = (passo * k as f64).sin_cos();
            for i in (k..n).step_by(lato) {
                let o = i + lato / 2;
                let (xr, xi) = (re[o] * c - im[o] * s, re[o] * s + im[o] * c);
                (re[o], im[o]) = (re[i] - xr, im[i] - xi);
                re[i] += xr;
                im[i] += xi;
            }
        }
        lato *= 2;
    }
}

/// `OscillatorNode`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Oscillatore {
    pub fase: f64,
    strato: usize,
    quota: f32,
    nota: f64,
}

impl Oscillatore {
    #[inline]
    pub fn avanti(&mut self, t: &Tabelle, hz: f64, dt: f64) -> f32 {
        // la scelta della tabella cambia piano: si rifà quando la nota si è spostata di un decimillesimo
        if (hz - self.nota).abs() > self.nota * 1e-4 {
            self.nota = hz;
            (self.strato, self.quota) = t.strato(hz);
        }
        let y = t.leggi(self.fase, self.strato, self.quota);
        self.fase += hz * dt;
        self.fase -= self.fase.floor();
        y
    }
}

/// `AudioParam` guidato da `setTargetAtTime(valore, adesso, costante)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parametro {
    pub ora: f64,
    pub meta: f64,
    k: f64,
}

impl Parametro {
    pub fn new(ora: f64, costante: f64, dt: f64) -> Self {
        Self {
            ora,
            meta: ora,
            k: 1.0 - (-dt / costante).exp(),
        }
    }
    #[inline]
    pub fn avanti(&mut self) -> f64 {
        let v = self.ora;
        self.ora += (self.meta - self.ora) * self.k;
        v
    }
}

/// `BiquadFilterNode` (specifica WebAudio, "Filters Characteristics").
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    /// `lowpass`: qui Q è in decibel.
    pub fn passa_basso(&mut self, hz: f64, q: f64, dt: f64) {
        let w = 2.0 * PI * (hz * dt).clamp(1e-6, 0.4999);
        let (s, c) = w.sin_cos();
        let alfa = s / (2.0 * 10f64.powf(q / 20.0));
        let a0 = 1.0 + alfa;
        self.b1 = (1.0 - c) / a0;
        self.b0 = self.b1 / 2.0;
        self.b2 = self.b0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - alfa) / a0;
    }
    /// `bandpass` con guadagno 1 al centro: qui Q è un numero puro.
    pub fn passa_banda(&mut self, hz: f64, q: f64, dt: f64) {
        let w = 2.0 * PI * (hz * dt).clamp(1e-6, 0.4999);
        let (s, c) = w.sin_cos();
        let alfa = s / (2.0 * q);
        let a0 = 1.0 + alfa;
        self.b0 = alfa / a0;
        self.b1 = 0.0;
        self.b2 = -self.b0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - alfa) / a0;
    }
    #[inline]
    pub fn passa(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y + 1e-30;
        y
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    /// Risposta a una frequenza: ampiezza dell'uscita con un seno in entrata.
    fn risposta(mut f: Biquad, hz: f64) -> f64 {
        let dt = 1.0 / 48_000.0;
        let mut massimo = 0.0f64;
        for i in 0..48_000 {
            let y = f.passa((2.0 * PI * hz * i as f64 * dt).sin());
            if i > 24_000 {
                massimo = massimo.max(y.abs());
            }
        }
        massimo
    }

    #[test]
    fn passa_basso_come_la_specifica() {
        let mut f = Biquad::default();
        f.passa_basso(1000.0, 1.0, 1.0 / 48_000.0);
        assert!((risposta(f, 50.0) - 1.0).abs() < 0.01);
        // alla frequenza di taglio il guadagno è proprio Q, in decibel
        assert!((20.0 * risposta(f, 1000.0).log10() - 1.0).abs() < 0.02);
        assert!(risposta(f, 8000.0) < 0.02);
    }

    #[test]
    fn passa_banda_come_la_specifica() {
        let mut f = Biquad::default();
        f.passa_banda(1000.0, 1.2, 1.0 / 48_000.0);
        assert!((risposta(f, 1000.0) - 1.0).abs() < 0.01);
        assert!(risposta(f, 100.0) < 0.1);
    }

    #[test]
    fn dente_di_sega_senza_ripiegamenti() {
        let t = Tabelle::new(Onda::DenteDiSega, 48_000.0);
        let mut o = Oscillatore::default();
        let y: Vec<f32> = (0..4096)
            .map(|_| o.avanti(&t, 93.75, 1.0 / 48_000.0))
            .collect();
        let massimo = y.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((0.8..=1.001).contains(&massimo), "{massimo}");
        assert!(y[1] > 0.0 && y[1] < 0.1, "parte da zero e sale: {}", y[1]);
    }
}
