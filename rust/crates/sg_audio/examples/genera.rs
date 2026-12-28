//! Scrive in `rust/uscite/audio/` i WAV da ascoltare: la SM 450 com'è oggi e ricca, ogni veicolo, i suoni del mondo.
//!
//! `cargo run -p sg_audio --profile prova --example genera [solo_questo]`

#[path = "../tests/comune/giro.rs"]
mod giro;

use sg_audio::{
    Ambiente, EventoSuono, FuoriLinea, Sorgente, StatoSuono, TipoClic, TipoTraffico, Vista,
    VoceMotore, Volumi, scrivi_wav,
};
use sg_dati::formato::Superficie;
use sg_fisica::{IdVeicolo, ORDINE};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Sei blocchi da 128 campioni: WebAudio può cambiare i parametri solo a inizio blocco, così il confronto è esatto.
const FOTOGRAMMA: f64 = 768.0 / 48_000.0;

struct Scrive {
    cartella: PathBuf,
    solo: Option<String>,
}

impl Scrive {
    fn wav(
        &self,
        nome: &str,
        come: FuoriLinea,
        durata: f64,
        stato: impl FnMut(f64) -> StatoSuono,
    ) -> std::io::Result<()> {
        if self
            .solo
            .as_ref()
            .is_some_and(|s| !nome.contains(s.as_str()))
        {
            return Ok(());
        }
        let campioni = come.sintetizza(stato, durata);
        let picco = campioni.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        println!("{nome}.wav: {durata:.0} s, picco {picco:.2}");
        scrivi_wav(
            &self.cartella.join(format!("{nome}.wav")),
            &campioni,
            come.frequenza,
        )
    }
}

/// Gli stessi stati per `strumenti/originale.mjs`.
fn stati_json(stati: &[StatoSuono]) -> String {
    let mut testo = String::from("[\n");
    for (i, s) in stati.iter().enumerate() {
        let virgola = if i + 1 == stati.len() { "" } else { "," };
        let _ = writeln!(
            testo,
            "{{\"giri\":{},\"gas\":{},\"impennata\":{},\"velocita\":{}}}{virgola}",
            f64::from(s.giri),
            f64::from(s.gas),
            f64::from(s.impennata),
            f64::from(s.velocita)
        );
    }
    testo + "]\n"
}

fn main() -> std::io::Result<()> {
    let cartella = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../uscite/audio");
    std::fs::create_dir_all(&cartella)?;
    let scrive = Scrive {
        cartella: cartella.clone(),
        solo: std::env::args().nth(1),
    };
    let base = FuoriLinea {
        fotogramma: FOTOGRAMMA,
        ..FuoriLinea::default()
    };
    let preso = |stati: Vec<StatoSuono>| {
        move |t: f64| stati[((t / FOTOGRAMMA).round() as usize).min(stati.len() - 1)]
    };

    // --- SM 450: solo motore (per il confronto) e con tutto il resto
    let sm450 = giro::giro(IdVeicolo::Sm450, FOTOGRAMMA);
    std::fs::write(cartella.join("sm450_stati.json"), stati_json(&sm450))?;
    let solo_motore = Volumi {
        ambiente: 0.0,
        ..Volumi::default()
    };
    for (nome, voce) in [
        ("oggi", VoceMotore::Predefinita),
        ("ricca", VoceMotore::Ricca),
    ] {
        let come = FuoriLinea {
            volumi: solo_motore,
            voce,
            ..base
        };
        scrive.wav(
            &format!("sm450_{nome}"),
            come,
            giro::DURATA,
            preso(sm450.clone()),
        )?;
        let come = FuoriLinea { voce, ..base };
        scrive.wav(
            &format!("sm450_{nome}_con_gomme_e_vento"),
            come,
            giro::DURATA,
            preso(sm450.clone()),
        )?;
    }

    // --- ogni veicolo sullo stesso giro
    for id in ORDINE {
        let stati = giro::giro(id, FOTOGRAMMA);
        let come = FuoriLinea {
            volumi: solo_motore,
            voce: VoceMotore::Ricca,
            ..base
        };
        scrive.wav(
            &format!("motore_{}", id.scheda().sigla),
            come,
            giro::DURATA,
            preso(stati),
        )?;
    }
    scrive.wav("avviamento_sm690", base, 6.0, |t| StatoSuono {
        veicolo: IdVeicolo::Sm690,
        motore_acceso: (0.5..5.0).contains(&t),
        giri: 1600.0,
        ..StatoSuono::default()
    })?;

    // --- il mondo, a motore spento
    let fermo = StatoSuono {
        motore_acceso: false,
        giri: 0.0,
        ..StatoSuono::default()
    };
    let fondi = [
        Superficie::Asfalto,
        Superficie::Lastre,
        Superficie::Porfido,
        Superficie::Ciottoli,
        Superficie::Legno,
        Superficie::Ghiaia,
        Superficie::Massicciata,
        Superficie::Prato,
    ];
    scrive.wav("fondi_a_50_all_ora", base, 24.0, |t| StatoSuono {
        velocita: 14.0,
        superficie: fondi[((t / 3.0) as usize).min(7)],
        ..fermo
    })?;
    scrive.wav("stridio_e_ghiaia", base, 9.0, |t| StatoSuono {
        velocita: 16.0,
        slitta_dietro: if t % 3.0 > 0.6 && t % 3.0 < 2.4 {
            0.8
        } else {
            0.0
        },
        slitta_davanti: if (1.4..2.2).contains(&t) { 0.7 } else { 0.0 },
        superficie: if t < 6.0 {
            Superficie::Asfalto
        } else {
            Superficie::Ghiaia
        },
        bagnato: if (3.0..6.0).contains(&t) { 1.0 } else { 0.0 },
        ..fermo
    })?;
    scrive.wav("vento_esterna_poi_casco", base, 16.0, |t| StatoSuono {
        velocita: (t % 8.0) as f32 * 6.0,
        vista: if t < 8.0 {
            Vista::Esterna
        } else {
            Vista::Casco
        },
        ..fermo
    })?;
    let mut fatti = 0;
    scrive.wav("urti_caduta_clic", base, 12.0, |t| {
        let mut s = fermo;
        let eventi = [
            (0.5, EventoSuono::Atterraggio { forza: 0.6 }),
            (2.0, EventoSuono::Urto { forza: 0.8 }),
            (4.0, EventoSuono::Caduta { forza: 0.8 }),
            (8.0, EventoSuono::Clic(TipoClic::Passa)),
            (8.8, EventoSuono::Clic(TipoClic::Conferma)),
            (9.6, EventoSuono::Clic(TipoClic::Indietro)),
            (10.4, EventoSuono::Clic(TipoClic::Errore)),
        ];
        if let Some(&(quando, e)) = eventi.get(fatti)
            && t >= quando
        {
            s.eventi.aggiungi(e);
            fatti += 1;
        }
        if (4.1..6.5).contains(&t) {
            s.caduto = true;
            s.strisciata = 1.0 - (t as f32 - 4.1) / 2.4;
        }
        s
    })?;
    scrive.wav("bosco_giorno_fiume_campane", base, 24.0, |t| StatoSuono {
        ambiente: Ambiente {
            bosco: 0.8,
            ..Ambiente::default()
        },
        vento: 0.3,
        fiume: if (8.0..16.0).contains(&t) { 0.8 } else { 0.0 },
        campane: if t >= 14.0 { 0.7 } else { 0.0 },
        ..fermo
    })?;
    scrive.wav("lago_notte_grilli_treno", base, 20.0, |t| StatoSuono {
        ambiente: Ambiente {
            bosco: 0.5,
            citta: 0.2,
            notte: 1.0,
        },
        lago: 0.8,
        treno: if t > 10.0 { 0.8 } else { 0.0 },
        ..fermo
    })?;
    scrive.wav("pioggia_esterna_poi_casco", base, 12.0, |t| StatoSuono {
        pioggia: 0.8,
        vista: if t < 6.0 {
            Vista::Esterna
        } else {
            Vista::Casco
        },
        ..fermo
    })?;
    scrive.wav("traffico_che_passa", base, 16.0, |t| {
        let mut s = StatoSuono {
            ambiente: Ambiente {
                citta: 1.0,
                ..Ambiente::default()
            },
            ..fermo
        };
        let tipi = [
            TipoTraffico::Auto,
            TipoTraffico::Moto,
            TipoTraffico::Pesante,
            TipoTraffico::Auto,
        ];
        for (i, tipo) in tipi.into_iter().enumerate() {
            let vz = -18.0;
            let z = 60.0 - 18.0 * (t as f32 - 3.8 * i as f32);
            if z.abs() < 90.0 {
                s.traffico[i] = Some(Sorgente {
                    id: i as u32,
                    tipo,
                    x: 3.0,
                    z,
                    vx: 0.0,
                    vz,
                    velocita: 18.0,
                });
            }
        }
        s
    })?;
    let galleria = giro::giro(IdVeicolo::Sport1000, FOTOGRAMMA);
    scrive.wav("sport1000_aperto_case_galleria", base, 14.0, |t| {
        let mut s = galleria[((t / FOTOGRAMMA).round() as usize).min(galleria.len() - 1)];
        s.muri_vicini = if (3.0..6.0).contains(&t) { 1.0 } else { 0.0 };
        s.in_galleria = (6.0..12.0).contains(&t);
        s
    })?;
    Ok(())
}
