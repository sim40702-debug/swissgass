//! Gli edifici: dalla pianta e dalle quote vere a case ticinesi complete, senza Bevy.
//!
//! [`casa::Casa::progetta`] sceglie famiglia, stile, piani, facciate e tetto (sempre gli stessi per la stessa casa),
//! [`casa::Casa::disegna`] li trasforma in triangoli al livello di dettaglio voluto. Vedi `docs/EDIFICI.md`.

pub mod attacco;
pub mod casa;
pub mod facciata;
pub mod gruppo;
pub mod guscio;
pub mod insegne;
pub mod luoghi;
pub mod monumenti;
pub mod muri;
pub mod pianta;
pub mod sagoma;
pub mod scheletro;
pub mod sopra;
pub mod stile;
pub mod tetto;
pub mod vita;
