//! Dati del mondo di Swissgass: formati, lettura, scaricamento e cache. Qui non c'è Bevy.
//!
//! - [`coord`]: coordinate svizzere e coordinate del gioco, tasselli.
//! - [`formato`]: cosa contiene un pacchetto di regione (`.sgr`).
//! - [`impostazioni`]: le scelte di chi gioca, salvate in un file.
//! - [`pacchetto`]: come si scrive e si legge un pacchetto (indice, blocchi zstd, controllo di integrità).

pub mod coord;
pub mod formato;
pub mod foto;
pub mod impostazioni;
pub mod pacchetto;
pub mod scarico;
pub mod vecchio;
