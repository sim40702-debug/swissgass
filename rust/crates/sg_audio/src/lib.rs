//! Suono di Swissgass: tutto calcolato al momento, nessun file audio. Non conosce Bevy.
//!
//! ```no_run
//! use sg_audio::{Audio, StatoSuono};
//! let mut audio = Audio::avvia_o_silenzio();
//! if let Some(avviso) = audio.avviso() {
//!     eprintln!("{avviso}");
//! }
//! // a ogni fotogramma:
//! let stato = StatoSuono { giri: 6000.0, gas: 0.8, ..StatoSuono::default() };
//! audio.imposta(&stato);
//! let _fiammata = audio.scoppio_in_corso();
//! ```
//!
//! Il gioco descrive cosa succede con [`StatoSuono`]; [`Audio`] lo passa al filo della scheda audio. Per generare suono
//! senza scheda (prove, confronti) c'è [`FuoriLinea`]. Com'è fatto e come si regola: `rust/docs/AUDIO.md`.

mod base;
mod carte;
mod colpi;
mod gomme;
mod limite;
mod motore;
mod motori;
mod natura;
mod nodi;
mod oggi;
mod regia;
mod riverbero;
mod sintesi;
mod stato;
mod traffico;
mod uscita;
mod wav;

pub use sintesi::{FuoriLinea, sintetizza};
pub use stato::{
    Ambiente, Eventi, EventoSuono, Sorgente, StatoSuono, TipoClic, TipoTraffico, Vista, VoceMotore,
    Volumi,
};
pub use uscita::{Audio, ErroreAudio};
pub use wav::scrivi_wav;
