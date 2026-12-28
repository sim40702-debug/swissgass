//! I materiali del mondo: ogni superficie dice solo quale strato della libreria usare.

macro_rules! strati {
    ($($(#[$d:meta])* $nome:ident = $chiave:literal, $misura:expr, $porosa:expr, $tinta:expr;)*) => {
        /// Uno strato della libreria dei materiali.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Strato { $($(#[$d])* $nome),* }
        impl Strato {
            pub const TUTTI: &'static [Strato] = &[$(Strato::$nome),*];
            /// Nome del materiale nei file.
            pub fn chiave(self) -> &'static str { match self { $(Strato::$nome => $chiave),* } }
            /// Lato vero dell'immagine in metri.
            pub fn misura(self) -> f32 { match self { $(Strato::$nome => $misura),* } }
            /// Quanto beve l'acqua 0-1 (scurisce col bagnato).
            pub fn porosa(self) -> f32 { match self { $(Strato::$nome => $porosa),* } }
            /// Colore medio (sRGB) usato quando le immagini non ci sono.
            pub fn tinta(self) -> [u8; 3] { match self { $(Strato::$nome => $tinta),* } }
        }
    };
}

strati! {
    Asfalto = "asfalto", 4.0, 0.7, [92, 92, 94];
    AsfaltoVecchio = "asfalto_vecchio", 4.0, 0.7, [120, 118, 114];
    Cemento = "cemento", 4.0, 0.8, [150, 148, 142];
    Lastre = "lastre", 4.0, 0.6, [160, 157, 150];
    Porfido = "porfido", 2.0, 0.5, [112, 98, 92];
    Ciottoli = "ciottoli", 2.0, 0.5, [140, 134, 124];
    Granito = "granito", 2.0, 0.4, [165, 163, 160];
    IntonacoLiscio = "intonaco_liscio", 4.0, 0.8, [225, 222, 215];
    IntonacoRuvido = "intonaco_ruvido", 2.0, 0.8, [222, 218, 208];
    IntonacoVecchio = "intonaco_vecchio", 4.0, 0.9, [205, 196, 178];
    MuroSasso = "muro_sasso", 2.0, 0.6, [128, 122, 112];
    MuroRustico = "muro_rustico", 2.0, 0.6, [118, 112, 102];
    Mattoni = "mattoni", 2.0, 0.8, [150, 96, 74];
    Coppi = "coppi", 2.0, 0.8, [160, 96, 70];
    TegolePiane = "tegole_piane", 2.0, 0.7, [120, 70, 55];
    Piode = "piode", 2.0, 0.6, [112, 110, 106];
    TettoPiatto = "tetto_piatto", 4.0, 0.7, [130, 126, 120];
    Lamiera = "lamiera", 2.0, 0.1, [150, 153, 156];
    Legno = "legno", 2.0, 0.8, [120, 88, 60];
    LegnoVerniciato = "legno_verniciato", 2.0, 0.4, [200, 200, 200];
    Metallo = "metallo", 1.0, 0.0, [170, 172, 175];
    Ghiaia = "ghiaia", 2.0, 0.6, [140, 134, 124];
    Massicciata = "massicciata", 2.0, 0.6, [122, 114, 106];
    Terra = "terra", 2.0, 0.9, [104, 84, 62];
    Prato = "prato", 2.0, 0.6, [78, 92, 46];
    PratoAlto = "prato_alto", 2.0, 0.6, [96, 100, 54];
    Sottobosco = "sottobosco", 2.0, 0.8, [92, 74, 50];
    Muschio = "muschio", 2.0, 0.7, [70, 82, 42];
    Roccia = "roccia", 6.0, 0.4, [124, 120, 114];
    Falesia = "falesia", 12.0, 0.4, [128, 124, 118];
    Ghiaione = "ghiaione", 4.0, 0.5, [134, 128, 120];
    Riva = "riva", 2.0, 0.7, [138, 130, 116];
    Neve = "neve", 4.0, 0.0, [238, 241, 246];
    CortecciaScura = "corteccia_scura", 1.0, 0.9, [82, 70, 58];
    CortecciaPlatano = "corteccia_platano", 1.0, 0.7, [150, 144, 122];
    CortecciaBetulla = "corteccia_betulla", 1.0, 0.7, [204, 200, 190];
    CortecciaConifera = "corteccia_conifera", 1.0, 0.9, [96, 74, 60];
    TroncoPalma = "tronco_palma", 1.0, 0.9, [110, 92, 70];
    Tessuto = "tessuto", 1.0, 0.8, [200, 200, 200];
    Bianco = "bianco", 1.0, 0.3, [230, 230, 230];
}

