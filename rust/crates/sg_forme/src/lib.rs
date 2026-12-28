//! Geometrie del mondo costruite dai dati di `sg_dati`, senza Bevy: si compilano e si provano in pochi secondi.
//!
//! Ogni generatore riempie una o più [`forma::Forma`] con posizioni relative all'angolo nord-ovest del tassello
//! (x, z in metri da lì; y = quota vera). Stessi dati, stessa geometria: tutto ciò che è "a caso" nasce da un seme.

pub mod acque;
pub mod arredo;
pub mod caso;
pub mod edifici;
pub mod forma;
pub mod piante;
pub mod lampioni;
pub mod piazze;
pub mod rete;
pub mod strade;
pub mod strato;
pub mod terreno;
