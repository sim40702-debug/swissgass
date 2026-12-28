//! Prova la scheda audio vera: qualche secondo di SM 450, poi ogni veicolo. `cargo run -p sg_audio --release --example suona`

use sg_audio::{Audio, StatoSuono, VoceMotore};
use sg_fisica::ORDINE;
use std::time::{Duration, Instant};

fn main() {
    let mut audio = Audio::avvia_o_silenzio();
    if let Some(avviso) = audio.avviso() {
        println!("{avviso}");
    }
    for (n, id) in ORDINE.into_iter().enumerate() {
        audio.imposta_voce(if n % 2 == 0 {
            VoceMotore::Predefinita
        } else {
            VoceMotore::Ricca
        });
        let s = id.scheda();
        println!("{}", s.nome);
        let inizio = Instant::now();
        while inizio.elapsed() < Duration::from_secs(3) {
            let t = inizio.elapsed().as_secs_f32();
            let quota = (t / 2.0).min(1.0) * 0.8;
            audio.imposta(&StatoSuono {
                veicolo: id,
                giri: s.minimo as f32 + (s.limitatore - s.minimo) as f32 * quota,
                gas: if t < 2.0 { 1.0 } else { 0.0 },
                velocita: 30.0 * quota,
                ..StatoSuono::default()
            });
            std::thread::sleep(Duration::from_millis(16));
        }
        println!(
            "  campioni consegnati alla scheda: {}",
            audio.campioni_consegnati()
        );
    }
}
