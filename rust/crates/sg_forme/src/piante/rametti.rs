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
