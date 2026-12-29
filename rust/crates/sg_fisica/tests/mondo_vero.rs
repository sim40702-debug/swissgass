//! Il pacchetto vero di Locarno (`rust/dati/R_2696_1106.sgr`, fatto da `sg_converti`) contro la 0.18.0.
//!
//! Il pacchetto non sta nel repository (100 MB): senza il file la prova lo dice e non controlla niente.
//! Si può indicarne un altro con `SGR_LOCARNO=/percorso/file.sgr`.

#![allow(clippy::unwrap_used)]

mod comune;

use comune::{fotogramma, leggi, sonde, tracce};
use sg_dati::coord::IdTassello;
use sg_dati::pacchetto::Pacchetto;
use sg_fisica::{Danni, Suolo, SuoloMondo};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Carica i tasselli attorno ai punti dati.
fn mondo(punti: impl Iterator<Item = (f64, f64)>) -> Option<SuoloMondo> {
    let file = std::env::var_os("SGR_LOCARNO").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../dati/R_2696_1106.sgr"
            ))
        },
        PathBuf::from,
    );
    let pacchetto = match Pacchetto::apri(&file) {
        Ok(p) => p,
        Err(e) => {
            println!("PROVA SALTATA: {} non si apre ({e})", file.display());
            return None;
        }
    };
    let mut mondo = SuoloMondo::new();
    mondo.carica_regione(&pacchetto.regione().unwrap());
    let servono: BTreeSet<IdTassello> = punti
        .flat_map(|(x, z)| {
            [(-60.0, -60.0), (60.0, -60.0), (-60.0, 60.0), (60.0, 60.0)]
                .map(|(a, b)| IdTassello::che_contiene(x + a, z + b))
        })
        .collect();
    for id in servono {
        mondo.carica_tassello(id, &pacchetto.tassello(id).unwrap());
    }
    Some(mondo)
}

fn percentile(d: &mut [f64], q: f64) -> f64 {
    d.sort_by(f64::total_cmp);
    d[((d.len() - 1) as f64 * q) as usize]
}

#[test]
fn stesse_risposte_del_suolo() {
    let sonde = sonde("locarno.json.zst");
    let Some(mondo) = mondo(sonde.iter().map(|s| (s[0], s[1]))) else {
        return;
    };
    let (mut strada, mut terreno) = (Vec::new(), Vec::new());
    // 240 m di A13 dove la conversione corregge apposta il calcolo dei ponti (`strumenti/estrai/correzioni.mjs`):
    // lì la quota non è più quella della 0.18.0, ma cambia di meno di un millimetro
    let mut corretta = Vec::new();
    let (mut marciapiedi, mut fondo_diverso, mut case_diverse) = (0, 0, 0);
    for s in &sonde {
        let [x, z, y, quota, superficie, _, _, dentro, ..] = *s;
        let c = mondo.quota_suolo(x, z, y);
        let su = if c.su_strada {
            f64::from(c.superficie as u8)
        } else {
            -1.0
        };
        if superficie == 1.0 && su != 1.0 {
            // i marciapiedi non stanno nel pacchetto: li aggiunge chi li costruisce (`aggiungi_marciapiedi`)
            marciapiedi += 1;
        } else if su != superficie {
            fondo_diverso += 1;
        } else if c.su_strada {
            if (5650.0..5950.0).contains(&x) && (-460.0..-240.0).contains(&z) {
                corretta.push((c.y - quota).abs());
            } else {
                strada.push((c.y - quota).abs());
            }
        } else {
            terreno.push((c.y - quota).abs());
        }
        case_diverse += usize::from(mondo.dentro_edificio(x, z, y + 0.5) != (dentro > 0.0));
    }
    println!(
        "{} sonde: marciapiedi mancanti {marciapiedi}, fondo diverso {fondo_diverso}, edificio diverso {case_diverse}",
        sonde.len()
    );
    for (nome, d) in [("strada", &mut strada), ("terreno", &mut terreno)] {
        println!(
            "  {nome}: {} punti, mediana {:.4} m, 95 % {:.4}, 99 % {:.4}, massima {:.4}",
            d.len(),
            percentile(d, 0.5),
            percentile(d, 0.95),
            percentile(d, 0.99),
            percentile(d, 1.0)
        );
    }
    assert_eq!((fondo_diverso, case_diverse), (0, 0));
    assert!(percentile(&mut strada, 1.0) < 1e-4);
    assert!(percentile(&mut corretta, 1.0) < 1e-3);
    // il terreno è un'altra griglia (4 m invece di 3,94, a triangoli): sulle pareti di roccia cambia anche di metri
    assert!(percentile(&mut terreno, 0.5) < 0.1);
}

#[test]
fn stessi_percorsi() {
    let tracce = tracce("locarno.json.zst");
    let punti = tracce.iter().flat_map(|t| {
        (0..t.campioni())
            .step_by(5)
            .map(|k| (t.valore("x", k), t.valore("z", k)))
            .collect::<Vec<_>>()
    });
    let Some(mondo) = mondo(punti) else {
        return;
    };
    for t in &tracce {
        let mut m = t.veicolo_iniziale();
        let mut danni = Danni::default();
        let mut fino = 0;
        let mut peggio: f64 = 0.0;
        for (i, f) in t.fotogrammi().iter().enumerate() {
            fotogramma(&mut m, &mut danni, f, 1, &mondo, |_| {});
            if (i + 1) % t.ogni != 0 {
                continue;
            }
            let k = (i + 1) / t.ogni - 1;
            let d = ["x", "y", "z"]
                .map(|c| (leggi(&m, &danni, c) - t.valore(c, k)).abs())
                .into_iter()
                .fold(0.0, f64::max);
            if d > 0.5 {
                break;
            }
            peggio = peggio.max(d);
            fino = i + 1;
        }
        println!(
            "{:36} entro 50 cm per {:.1} s su {:.1} (fin lì al più {peggio:.3} m)",
            t.nome,
            fino as f64 / 60.0,
            t.passi as f64 / 60.0
        );
        // sulla piazza si passa sui marciapiedi, che nel pacchetto non ci sono
        if t.nome != "sulla piazza e contro le case" {
            assert_eq!(fino, t.passi, "{}", t.nome);
        }
    }
}
