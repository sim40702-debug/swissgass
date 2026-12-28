//! I veicoli del traffico: misure, forza, colori.

use sg_forme::caso::Caso;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Mezzo {
    Utilitaria,
    Berlina,
    Familiare,
    Suv,
    Furgone,
    Camion,
    Bus,
    Scooter,
}

/// Metri, e metri al secondo quadrato.
#[derive(Clone, Copy, Debug)]
pub struct Misure {
    pub lungo: f64,
    pub largo: f64,
    pub alto: f64,
    /// Dal paraurti davanti all'asse davanti.
    pub sbalzo: f64,
    pub passo: f64,
    pub raggio_ruota: f64,
    pub spinta: f64,
    /// Quanto va rispetto al limite di velocità.
    pub fretta: f64,
}

impl Mezzo {
    pub const TUTTI: [Self; 8] = [
        Self::Utilitaria,
        Self::Berlina,
        Self::Familiare,
        Self::Suv,
        Self::Furgone,
        Self::Camion,
        Self::Bus,
        Self::Scooter,
    ];

    /// Le stesse misure di `strumenti/moto/traffico.py`.
    pub fn misure(self) -> Misure {
        let m = |lungo, largo, alto, sbalzo, passo, raggio_ruota, spinta, fretta| Misure {
            lungo,
            largo,
            alto,
            sbalzo,
            passo,
            raggio_ruota,
            spinta,
            fretta,
        };
        match self {
            Self::Utilitaria => m(3.85, 1.70, 1.50, 0.78, 2.48, 0.30, 1.7, 0.98),
            Self::Berlina => m(4.65, 1.82, 1.44, 0.88, 2.80, 0.33, 1.9, 1.03),
            Self::Familiare => m(4.70, 1.83, 1.49, 0.90, 2.80, 0.33, 1.8, 1.0),
            Self::Suv => m(4.50, 1.88, 1.66, 0.88, 2.68, 0.36, 1.8, 1.0),
            Self::Furgone => m(5.60, 2.02, 2.50, 0.95, 3.45, 0.34, 1.4, 0.95),
            Self::Camion => m(8.20, 2.45, 3.40, 1.35, 4.60, 0.48, 0.9, 0.86),
            Self::Bus => m(11.90, 2.54, 3.20, 2.70, 5.90, 0.48, 0.9, 0.9),
            Self::Scooter => m(1.95, 0.72, 1.72, 0.32, 1.33, 0.25, 1.9, 0.95),
        }
    }

    pub fn pesante(self) -> bool {
        matches!(self, Self::Camion | Self::Bus)
    }

    /// Un mezzo a caso; i pesanti solo dove passano.
    pub fn a_caso(c: &mut Caso, pesanti: bool, notte: f32) -> Self {
        let p = if pesanti { 1.0 - 0.6 * notte } else { 0.0 };
        let i = c.pesato(&[24.0, 20.0, 17.0, 19.0, 8.0, 4.5 * p, 4.0 * p, 6.0 * (1.0 - 0.7 * notte)]);
        Self::TUTTI[i]
    }

    /// Colore (sRGB 0xRRGGBB): quelli che si vedono davvero per strada, quasi tutti grigi, bianchi e neri.
    pub fn colore(self, c: &mut Caso) -> u32 {
        const COLORI: [(u32, f32); 14] = [
            (0xe9eaec, 20.0),
            (0x1a1b1e, 18.0),
            (0x4b4f55, 16.0),
            (0xa3a7ab, 14.0),
            (0x6e7378, 8.0),
            (0x1f2f4a, 7.0),
            (0x2f5d8c, 4.0),
            (0x8f1b1e, 5.0),
            (0xb8201f, 2.0),
            (0x3a4438, 2.0),
            (0x8c7a62, 2.0),
            (0x4a2c22, 1.5),
            (0xc9b48a, 1.0),
            (0x5f8f9b, 1.5),
        ];
        const MEZZI: [(u32, f32); 5] =
            [(0xe9eaec, 12.0), (0xa3a7ab, 2.0), (0x2f5d8c, 1.5), (0xb8201f, 1.0), (0x4b4f55, 1.5)];
        let tra = |c: &mut Caso, v: &[(u32, f32)]| {
            let pesi: Vec<f32> = v.iter().map(|q| q.1).collect();
            v[c.pesato(&pesi)].0
        };
        match self {
            Self::Bus => 0xf3b800,
            Self::Furgone | Self::Camion => tra(c, &MEZZI),
            _ => tra(c, &COLORI),
        }
    }
}
