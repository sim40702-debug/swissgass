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
    /// Seconda cassa dell'autobus snodato, con il soffietto: solo ferma alla stazione.
    Coda,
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
    pub const TUTTI: [Self; 9] = [
        Self::Utilitaria,
        Self::Berlina,
        Self::Familiare,
        Self::Suv,
        Self::Furgone,
        Self::Camion,
        Self::Bus,
        Self::Scooter,
        Self::Coda,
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
            Self::Coda => m(5.90, 2.54, 3.20, 3.00, 0.0, 0.48, 0.9, 0.9),
        }
    }

    pub fn pesante(self) -> bool {
        matches!(self, Self::Camion | Self::Bus | Self::Coda)
    }

    /// Un mezzo a caso; i pesanti solo dove passano.
    pub fn a_caso(c: &mut Caso, pesanti: bool, notte: f32) -> Self {
        let p = if pesanti { 1.0 - 0.6 * notte } else { 0.0 };
        let i = c.pesato(&[
            24.0,
            20.0,
            17.0,
            19.0,
            8.0,
            4.5 * p,
            4.0 * p,
            6.0 * (1.0 - 0.7 * notte),
        ]);
        Self::TUTTI[i]
    }

    /// Colore (numero in [`CARROZZERIE`]): quelli che si vedono davvero per strada, quasi tutti grigi, bianchi e neri.
    pub fn colore(self, c: &mut Caso) -> u8 {
        let tra = |c: &mut Caso, da: usize, a: usize| (da + c.pesato(&PESI[da..a])) as u8;
        match self {
            Self::Bus | Self::Coda => 23,
            Self::Furgone | Self::Camion => tra(c, 14, 19),
            Self::Scooter => tra(c, 19, 23),
            _ => tra(c, 0, 14),
        }
    }
}

/// Le vernici (sRGB 0xRRGGBB): 0-13 auto, 14-18 furgoni e camion, 19-22 scooter, 23 il giallo di AuraPostale.
pub const CARROZZERIE: [u32; 32] = [
    0xe9eaec, 0x1a1b1e, 0x4b4f55, 0xa3a7ab, 0x6e7378, 0x1f2f4a, 0x2f5d8c, 0x8f1b1e, 0xb8201f,
    0x3a4438, 0x8c7a62, 0x4a2c22, 0xc9b48a, 0x5f8f9b, 0xe9eaec, 0xa3a7ab, 0x2f5d8c, 0xb8201f,
    0x4b4f55, 0xffffff, 0xc8d0d4, 0xe0b8a8, 0xb8c8e0, 0xf3b800, 0xffffff, 0xffffff, 0xffffff,
    0xffffff, 0xffffff, 0xffffff, 0xffffff, 0xffffff,
];
/// Quanto è comune ogni vernice nel suo gruppo.
const PESI: [f32; 23] = [
    20.0, 18.0, 16.0, 14.0, 8.0, 7.0, 4.0, 5.0, 2.0, 2.0, 2.0, 1.5, 1.0, 1.5, 12.0, 2.0, 1.5, 1.0,
    1.5, 3.0, 2.0, 1.0, 1.0,
];

/// I vestiti (sRGB): colori scuri e spenti con qualche macchia viva.
pub const VESTITI: [u32; 32] = [
    0x22252b, 0x2f3f5c, 0xd8d5cc, 0x6b2a2a, 0x4a4d50, 0x8b7355, 0x1c1c1e, 0x3d5a45, 0xb7bcc0,
    0x9c3b2e, 0x274d7a, 0xe8e6e0, 0x5a4636, 0xc99a3d, 0x34343a, 0x7d8a94, 0x2b3a2f, 0xa85a6a,
    0x1f2a40, 0xefeae0, 0x6d5d7a, 0x45505c, 0xc4b8a4, 0x2e2622, 0x7a2d3f, 0x3f6f8c, 0x8e9a86,
    0xd9c8b0, 0x15171b, 0x5c6672, 0xb0573a, 0x37505a,
];

impl Mezzo {
    /// I perni delle quattro ruote (davanti a sinistra e destra, dietro a sinistra e destra), negli assi del gioco: x destra,
    /// y su, z indietro, origine a metà tra gli assi.
    pub fn ruote(self) -> [[f64; 3]; 4] {
        let m = self.misure();
        let x = match self {
            Self::Scooter => 0.0,
            Self::Bus | Self::Camion | Self::Coda => m.largo / 2.0 - 0.17,
            _ => m.largo / 2.0 - 0.12,
        };
        let z = m.passo / 2.0;
        [
            [-x, m.raggio_ruota, -z],
            [x, m.raggio_ruota, -z],
            [-x, m.raggio_ruota, z],
            [x, m.raggio_ruota, z],
        ]
    }
}
