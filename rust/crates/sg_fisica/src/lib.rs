//! Fisica di Swissgass: moto, macchina da drift, cadute e contatto con il suolo.
//!
//! È il port di `moto.js`, `auto.js`, `danni.js` e della parte di `strade.js`/`terreno.js`/`edifici.js` che la fisica
//! interroga (versione 0.18.0). Non conosce Bevy e a parità di comandi dà sempre lo stesso risultato.
//!
//! Chi disegna usa [`Simulatore`]: gli si dà il tempo passato e i [`Comandi`], lui fa passi fissi da 1/120 s e
//! restituisce la [`Posa`] interpolata. Il mondo si guarda attraverso il tratto [`Suolo`]; quello vero è [`SuoloMondo`].
//! Cosa è stato convertito e con quali differenze: `rust/docs/FISICA.md`.

mod auto;
mod comandi;
mod danni;
mod matematica;
pub mod mondo;
mod moto;
mod motore;
mod posa;
mod scheda;
mod segni;
mod simulatore;
mod suolo;
mod veicolo;
mod volo;

pub use comandi::{Comandi, Tasti};
pub use danni::{Danni, Gravita};
pub use mondo::SuoloMondo;
pub use posa::{Posa, quaternione_xyz, quaternione_yxz};
pub use scheda::{IdVeicolo, ORDINE, Scheda, TipoVeicolo};
pub use segni::{SegniGomme, Segno};
pub use simulatore::{Evento, PASSO, Simulatore, TEMPO_MASSIMO};
pub use suolo::{Contatto, IdStrada, Limiti, PuntoStrada, Suolo, aderenza, vibrazione};
pub use veicolo::{Motivo, Veicolo};
pub use volo::Volo;
