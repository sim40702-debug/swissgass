//! Quanto costa il suono: secondi di calcolo per secondo di suono, su un solo core.
//!
//! `cargo run -p sg_audio --release --example misura`

#[path = "../tests/comune/a_caso.rs"]
mod a_caso;

use sg_audio::{Ambiente, FuoriLinea, Sorgente, StatoSuono, TipoTraffico, Vista, VoceMotore};
use sg_dati::formato::Superficie;
use sg_fisica::ORDINE;
use std::time::Instant;

fn misura(nome: &str, durata: f64, voce: VoceMotore, stato: impl Fn(f64) -> StatoSuono) {
    let come = FuoriLinea {
        voce,
        ..FuoriLinea::default()
    };
    // la preparazione (tabelle, memoria) si fa una volta sola e non conta: si toglie misurando anche metà durata
    let cronometra = |d: f64| {
        let inizio = Instant::now();
        let campioni = come.sintetizza(&stato, d);
        assert!(campioni.iter().all(|x| x.is_finite()));
        inizio.elapsed().as_secs_f64()
    };
    let mut giri: Vec<f64> = (0..5)
        .map(|_| (cronometra(durata) - cronometra(durata / 2.0)) / (durata / 2.0) * 100.0)
        .collect();
    giri.sort_by(f64::total_cmp);
    println!(
        "{nome:34} {:5.2} % di un core (tra {:.2} e {:.2})",
        giri[2], giri[0], giri[4]
    );
}

fn main() {
    let marcia = |t: f64| StatoSuono {
        giri: 6000.0 + 2000.0 * (t as f32).sin(),
        gas: 0.9,
        velocita: 30.0,
        ..StatoSuono::default()
    };
    for id in ORDINE {
        misura(id.scheda().nome, 20.0, VoceMotore::Ricca, |t| StatoSuono {
            veicolo: id,
            ..marcia(t)
        });
    }
    misura("SM 450 com'è oggi", 20.0, VoceMotore::Predefinita, marcia);
    misura(
        "tutto insieme (il caso peggiore)",
        20.0,
        VoceMotore::Ricca,
        |t| {
            let auto = |i: u32| Sorgente {
                id: i,
                tipo: TipoTraffico::Auto,
                x: 4.0 * i as f32 - 10.0,
                z: 20.0,
                vx: 0.0,
                vz: -10.0,
                velocita: 20.0,
            };
            StatoSuono {
                veicolo: sg_fisica::IdVeicolo::DriftGt,
                slitta_davanti: 0.7,
                slitta_dietro: 0.9,
                strisciata: 0.5,
                superficie: Superficie::Ciottoli,
                bagnato: 0.5,
                vista: Vista::Casco,
                muri_vicini: 1.0,
                pioggia: 1.0,
                vento: 1.0,
                fiume: 1.0,
                lago: 1.0,
                campane: 1.0,
                treno: 1.0,
                ambiente: Ambiente {
                    citta: 0.5,
                    bosco: 1.0,
                    notte: 0.5,
                },
                traffico: std::array::from_fn(|i| Some(auto(i as u32))),
                ..marcia(t)
            }
        },
    );

    // --- una lunga partita a caso: picco e scatto massimo tra due campioni
    for seme in 0..4 {
        let mut p = a_caso::Partita::new(seme, 0.01);
        let y = FuoriLinea::default().sintetizza(|_| p.prossimo(), 120.0);
        let picco = y.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let mut scatti: Vec<f32> = y.windows(3).map(|w| (w[2] - w[0]).abs()).collect();
        scatti.sort_by(f32::total_cmp);
        let quota = |q: f64| scatti[((scatti.len() - 1) as f64 * q) as usize];
        println!(
            "partita {seme}: picco {picco:.3}, scatto massimo {:.3}, 99,999 % entro {:.3}, 99,9 % entro {:.3}",
            quota(1.0),
            quota(0.99999),
            quota(0.999)
        );
    }
}
