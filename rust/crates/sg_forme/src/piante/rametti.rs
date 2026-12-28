//! Le carte con le foglie: ogni strato è l'immagine di un rametto (o di una fronda intera, per i livelli lontani)
//! con le foglie della misura vera. Le disegna `strumenti/sg_natura`.

macro_rules! rametti {
    ($($(#[$d:meta])* $nome:ident = $chiave:literal, $largo:expr, $alto:expr, $colore:expr, $passa:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Rametto { $($(#[$d])* $nome),* }
        impl Rametto {
            pub const TUTTI: &'static [Rametto] = &[$(Rametto::$nome),*];
            pub fn chiave(self) -> &'static str { match self { $(Rametto::$nome => $chiave),* } }
            /// Larghezza e altezza vere della carta (m). Il gambo parte dal centro del lato basso.
            pub fn misura(self) -> (f32, f32) { match self { $(Rametto::$nome => ($largo, $alto)),* } }
            /// Colore medio della foglia, lineare (albedo vera di una foglia: bassa).
            pub fn colore(self) -> [f32; 3] { match self { $(Rametto::$nome => $colore),* } }
            /// Quanta luce attraversa la foglia (0-1).
            pub fn passa(self) -> f32 { match self { $(Rametto::$nome => $passa),* } }
        }
    };
}

rametti! {
    Castagno = "castagno", 0.80, 0.80, [0.043, 0.065, 0.023], 0.75;
    CastagnoFronda = "castagno_fronda", 1.70, 1.70, [0.043, 0.065, 0.023], 0.75;
    Faggio = "faggio", 0.62, 0.62, [0.041, 0.066, 0.024], 0.85;
    FaggioFronda = "faggio_fronda", 1.50, 1.50, [0.041, 0.066, 0.024], 0.85;
    Betulla = "betulla", 0.60, 0.60, [0.052, 0.075, 0.028], 0.85;
    BetullaFronda = "betulla_fronda", 1.40, 1.40, [0.052, 0.075, 0.028], 0.85;
    Platano = "platano", 0.85, 0.85, [0.051, 0.072, 0.029], 0.75;
    PlatanoFronda = "platano_fronda", 1.80, 1.80, [0.051, 0.072, 0.029], 0.75;
    Tiglio = "tiglio", 0.65, 0.65, [0.040, 0.062, 0.025], 0.8;
    TiglioFronda = "tiglio_fronda", 1.55, 1.55, [0.040, 0.062, 0.025], 0.8;
    Robinia = "robinia", 0.70, 0.70, [0.049, 0.072, 0.031], 0.85;
    RobiniaFronda = "robinia_fronda", 1.50, 1.50, [0.049, 0.072, 0.031], 0.85;
    Abete = "abete", 0.60, 0.80, [0.022, 0.035, 0.019], 0.25;
    AbeteRamo = "abete_ramo", 1.50, 2.60, [0.022, 0.035, 0.019], 0.25;
    Larice = "larice", 0.60, 0.80, [0.051, 0.075, 0.034], 0.5;
    LariceRamo = "larice_ramo", 1.50, 2.40, [0.051, 0.075, 0.034], 0.5;
    Cipresso = "cipresso", 0.50, 0.90, [0.023, 0.034, 0.018], 0.15;
    PalmaVentaglio = "palma_ventaglio", 1.10, 1.10, [0.035, 0.053, 0.022], 0.5;
    PalmaPenna = "palma_penna", 0.95, 3.60, [0.038, 0.055, 0.026], 0.45;
    Alloro = "alloro", 0.50, 0.50, [0.026, 0.043, 0.019], 0.35;
    Oleandro = "oleandro", 0.55, 0.70, [0.040, 0.057, 0.029], 0.35;
    Siepe = "siepe", 0.40, 0.40, [0.029, 0.046, 0.019], 0.4;
    Alberello = "alberello", 0.55, 0.55, [0.045, 0.064, 0.025], 0.8;
    Rovo = "rovo", 0.70, 0.60, [0.037, 0.056, 0.023], 0.6;
    Felce = "felce", 0.36, 0.95, [0.049, 0.075, 0.027], 0.8;
    Spiga = "spiga", 0.10, 0.80, [0.115, 0.102, 0.055], 0.5;
    FioreBianco = "fiore_bianco", 0.22, 0.55, [0.060, 0.080, 0.030], 0.6;
    FioreGiallo = "fiore_giallo", 0.22, 0.50, [0.060, 0.080, 0.030], 0.6;
}

impl Rametto {
    /// Il trapezio che contiene il disegno della carta: v basso e alto (dal piede), bordo sinistro in basso e in alto, bordo
    /// destro in basso e in alto. La geometria taglia qui: i punti vuoti attorno alle foglie costano come quelli pieni.
    /// I numeri li stampa `sg_natura carte`.
    pub fn sagoma(self) -> [f32; 6] {
        match self {
            Rametto::Abete => [0.000, 0.867, -0.090, 0.255, 1.030, 0.964],
            Rametto::AbeteRamo => [0.000, 0.912, -0.050, 0.058, 1.000, 1.000],
            Rametto::Alberello => [0.000, 0.998, 0.000, 0.000, 1.110, 0.714],
            Rametto::Alloro => [0.000, 0.936, 0.470, -0.046, 0.820, 0.867],
            Rametto::Betulla => [0.000, 0.891, 0.300, 0.245, 0.840, 1.035],
            Rametto::BetullaFronda => [0.000, 0.994, 0.060, 0.139, 0.890, 1.107],
            Rametto::Castagno => [0.000, 0.924, 0.160, 0.091, 0.890, 1.057],
            Rametto::CastagnoFronda => [0.000, 0.920, -0.100, 0.120, 0.800, 1.155],
            Rametto::Cipresso => [0.000, 1.000, 0.050, -0.025, 1.000, 1.000],
            Rametto::Faggio => [0.000, 0.834, 0.170, -0.039, 0.710, 0.884],
            Rametto::FaggioFronda => [0.000, 1.000, -0.040, 0.055, 1.030, 0.905],
            Rametto::Larice => [0.000, 0.889, -0.200, 0.308, 1.200, 0.749],
            Rametto::LariceRamo => [0.000, 0.908, -0.200, 0.257, 1.000, 1.000],
            Rametto::Oleandro => [0.000, 0.961, 0.000, 0.123, 1.000, 1.000],
            Rametto::Platano => [0.000, 0.896, 0.180, 0.146, 0.650, 1.284],
            Rametto::PlatanoFronda => [0.000, 0.992, -0.140, 0.226, 1.080, 0.804],
            Rametto::Robinia => [0.000, 0.982, 0.000, 0.000, 1.020, 0.979],
            Rametto::RobiniaFronda => [0.000, 1.000, -0.160, 0.179, 1.100, 0.876],
            Rametto::Rovo => [0.000, 0.873, -0.060, 0.152, 0.970, 0.952],
            Rametto::Siepe => [0.000, 0.922, 0.390, -0.153, 1.000, 0.974],
            Rametto::Tiglio => [0.000, 1.000, 0.150, 0.031, 1.160, 0.822],
            Rametto::TiglioFronda => [0.000, 1.000, -0.010, 0.118, 0.830, 0.992],
            _ => [0.0, 1.0, 0.0, 0.0, 1.0, 1.0],
        }
    }
    /// La fronda grande della stessa pianta, per i livelli lontani.
    pub fn fronda(self) -> Rametto {
        match self {
            Rametto::Castagno => Rametto::CastagnoFronda,
            Rametto::Faggio => Rametto::FaggioFronda,
            Rametto::Betulla => Rametto::BetullaFronda,
            Rametto::Platano => Rametto::PlatanoFronda,
            Rametto::Tiglio => Rametto::TiglioFronda,
            Rametto::Robinia => Rametto::RobiniaFronda,
            Rametto::Abete => Rametto::AbeteRamo,
            Rametto::Larice => Rametto::LariceRamo,
            altro => altro,
        }
    }
}
