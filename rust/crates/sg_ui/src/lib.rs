//! Interfaccia di Swissgass: strumenti di guida, menu, impostazioni, mappe, garage.
//!
//! Non conosce il gioco: legge [`stato::Strumenti`] e [`stato::Avanzamento`], scrive [`stato::Scelte`], manda
//! [`stato::Richiesta`]. Chi monta il gioco collega le due parti (`sg_gioco::interfaccia`).

pub mod colori;
pub mod elementi;
pub mod foto;
pub mod hud;
pub mod mappa;
pub mod pagine;
pub mod quadranti;
pub mod stato;
pub mod tasti;
pub mod tema;
pub mod tocco;
pub mod voci;

mod regia;

pub use regia::{Interfaccia, InterfacciaPlugin};
pub use stato::*;
pub use tasti::{Azione, Tastiera};
