//! Come la fisica vede il mondo.

use sg_dati::formato::Superficie;

/// Quale strada (o piazza, via pedonale…) sta sotto le ruote. Il nome si chiede al mondo: [`crate::SuoloMondo::nome`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IdStrada {
    #[default]
    Nessuna,
    /// `regione` è il numero dato da [`crate::SuoloMondo::carica_regione`], `indice` il posto nell'elenco dei dati.
    Strada {
        regione: u16,
        indice: u32,
    },
    Pedonale {
        regione: u16,
        indice: u32,
    },
    Piazza {
        regione: u16,
        indice: u32,
    },
    Marciapiede,
}

/// Il suolo in un punto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contatto {
    pub y: f64,
    pub superficie: Superficie,
    /// Pavimentato: strada, piazza, marciapiede, via pedonale. Se è falso si è sul terreno.
    pub su_strada: bool,
    pub strada: IdStrada,
    pub galleria: bool,
    pub ponte: bool,
    /// Qui c'è il dettaglio vero (Locarno): i cordoli si sentono sulle sospensioni.
    pub dettaglio: bool,
}

impl Contatto {
    /// Terreno senza strada.
    pub fn terreno(y: f64) -> Self {
        Self {
            y,
            superficie: Superficie::Prato,
            su_strada: false,
            strada: IdStrada::Nessuna,
            galleria: false,
            ponte: false,
            dettaglio: false,
        }
    }
}

/// Fin dove si può andare (coordinate del gioco).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limiti {
    pub x_min: f64,
    pub x_max: f64,
    pub z_min: f64,
    pub z_max: f64,
}

impl Limiti {
    pub const NESSUNO: Self = Self {
        x_min: f64::NEG_INFINITY,
        x_max: f64::INFINITY,
        z_min: f64::NEG_INFINITY,
        z_max: f64::INFINITY,
    };
    /// Il punto riportato dentro, e se era fuori.
    pub fn dentro(&self, x: f64, z: f64) -> (f64, f64, bool) {
        let (a, b) = (
            x.max(self.x_min).min(self.x_max),
            z.max(self.z_min).min(self.z_max),
        );
        (a, b, a != x || b != z)
    }
}

/// Punto da cui si riparte: posizione e direzione della strada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PuntoStrada {
    pub posizione: [f64; 3],
    pub direzione: [f64; 2],
}

/// Il mondo sotto le ruote.
pub trait Suolo {
    /// Il suolo nel punto; dove ce n'è più di uno (ponti) quello più vicino a `y_attuale`.
    fn quota_suolo(&self, x: f64, z: f64, y_attuale: f64) -> Contatto;
    /// Il punto, alla quota `y`, è dentro un edificio?
    fn dentro_edificio(&self, x: f64, z: f64, y: f64) -> bool;
    /// Quota del lago in questa zona (-∞ se non c'è).
    fn livello_lago(&self, x: f64, z: f64) -> f64;
    /// Limiti validi attorno al punto.
    fn limiti(&self, x: f64, z: f64) -> Limiti;
    /// Punto di strada più vicino (partenza e tasto R).
    fn punto_strada_vicino(&self, x: f64, z: f64) -> Option<PuntoStrada>;
}

/// Aderenza delle gomme (1,05 = asfalto asciutto).
pub fn aderenza(superficie: Superficie) -> f64 {
    match superficie {
        Superficie::Asfalto => 1.05,
        Superficie::Marciapiede => 0.95,
        Superficie::Lastre => 0.92,
        Superficie::Porfido => 0.88,
        Superficie::Legno => 0.8,
        Superficie::Ciottoli => 0.78,
        Superficie::Ghiaia => 0.62,
        Superficie::Massicciata => 0.55,
        Superficie::Prato => 0.75,
    }
}

/// Vibrazione sulle sospensioni in metri, a 50 km/h.
pub fn vibrazione(superficie: Superficie) -> f64 {
    match superficie {
        Superficie::Ciottoli => 0.008,
        Superficie::Ghiaia => 0.005,
        Superficie::Porfido | Superficie::Legno => 0.003,
        Superficie::Massicciata => 0.012,
        _ => 0.0,
    }
}
