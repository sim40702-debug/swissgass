//! Con un passo da 1/60 s la fisica in Rust deve ripercorrere le tracce della 0.18.0.

#![allow(clippy::unwrap_used)]

mod comune;

use comune::{Traccia, fotogramma, leggi, mondi, sonde, tracce};
use sg_fisica::{Danni, Suolo, SuoloMondo};
use std::collections::BTreeMap;

/// Differenza ammessa: un milionesimo del valore (o un milionesimo e basta, per i valori sotto 1).
const TOLLERANZA: f64 = 1e-6;

/// Differenza massima della traccia (in rapporto al valore) e dove.
fn confronta(t: &Traccia, suolo: &SuoloMondo) -> (f64, String) {
    let mut m = t.veicolo_iniziale();
    let mut danni = Danni::default();
    let mut cadute = Vec::new();
    let mut peggio = (0.0, String::new());
    for (i, f) in t.fotogrammi().iter().enumerate() {
        fotogramma(&mut m, &mut danni, f, 1, suolo, |m| {
            let motivo = m.motivo_caduta.unwrap().testo().to_string();
            cadute.push((i + 1, motivo, m.velocita_urto));
        });
        if (i + 1) % t.ogni != 0 {
            continue;
        }
        let k = (i + 1) / t.ogni - 1;
        for colonna in t.colonne() {
            // auto.js non segna su quale superficie sta la macchina, qui sì
            if t.veicolo == "driftgt" && colonna == "superficie" {
                continue;
            }
            let (atteso, qui) = (t.valore(colonna, k), leggi(&m, &danni, colonna));
            assert!(qui.is_finite(), "{}: {colonna} non e' un numero", t.nome);
            let d = (qui - atteso).abs() / atteso.abs().max(1.0);
            if d > peggio.0 {
                peggio = (
                    d,
                    format!("{colonna} al passo {}: {qui} invece di {atteso}", i + 1),
                );
            }
        }
    }
    assert_eq!(cadute.len(), t.cadute.len(), "{}: cadute diverse", t.nome);
    for (qui, atteso) in cadute.iter().zip(&t.cadute) {
        assert_eq!((qui.0, &qui.1), (atteso.0, &atteso.1), "{}", t.nome);
        assert!((qui.2 - atteso.2).abs() < 1e-5, "{}: urto diverso", t.nome);
    }
    peggio
}

fn tutte(file: &str, mondi: &BTreeMap<String, SuoloMondo>) {
    let mut sbagliate = Vec::new();
    let mut massima: f64 = 0.0;
    let elenco = tracce(file);
    for t in &elenco {
        let (d, dove) = confronta(t, &mondi[&t.mondo]);
        println!("{:36} {d:9.1e}  {dove}", t.nome);
        massima = massima.max(d);
        if d > TOLLERANZA {
            sbagliate.push(format!("{}: {dove}", t.nome));
        }
    }
    println!("{} tracce, differenza massima {massima:.1e}", elenco.len());
    assert!(sbagliate.is_empty(), "\n{}", sbagliate.join("\n"));
}

#[test]
fn sintetiche() {
    tutte("sintetiche.json.zst", &mondi("mondi_sintetici.json.zst"));
}

#[test]
fn locarno() {
    tutte("locarno.json.zst", &mondi("mondo_locarno.json.zst"));
}

/// Le ricerche del suolo, una per una, in 4000 punti attorno ai percorsi di Locarno e anche a quote sbagliate.
#[test]
fn suolo_di_locarno() {
    let mondi = mondi("mondo_locarno.json.zst");
    let mondo = &mondi["locarno"];
    let sonde = sonde("locarno.json.zst");
    let mut peggio: f64 = 0.0;
    let mut conta = [0; 5];
    for s in &sonde {
        let [
            x,
            z,
            y,
            quota,
            superficie,
            galleria,
            ponte,
            dentro,
            distanza,
            yv,
            larga,
        ] = *s;
        let c = mondo.quota_suolo(x, z, y);
        let su = if c.su_strada {
            f64::from(c.superficie as u8)
        } else {
            -1.0
        };
        assert_eq!(su, superficie, "superficie in {s:?}: {c:?}");
        assert_eq!(
            (c.galleria, c.ponte),
            (galleria > 0.0, ponte > 0.0),
            "{s:?}"
        );
        assert_eq!(mondo.dentro_edificio(x, z, y + 0.5), dentro > 0.0, "{s:?}");
        peggio = peggio.max((c.y - quota).abs());
        let vicina = mondo.strada_vicina(x, z, 30.0);
        assert_eq!(vicina.is_some(), distanza >= 0.0, "{s:?}");
        if let Some((_, v)) = vicina {
            let d = (v.distanza - distanza)
                .abs()
                .max((v.posizione[1] - yv).abs());
            peggio = peggio.max(d).max((v.larghezza - larga).abs());
        }
        for (n, vero) in conta.iter_mut().zip([
            c.su_strada,
            c.galleria,
            c.ponte,
            dentro > 0.0,
            superficie > 0.0,
        ]) {
            *n += usize::from(vero);
        }
    }
    println!(
        "{} sonde (su strada, galleria, ponte, edificio, non asfalto: {conta:?}), differenza massima {peggio:.1e} m",
        sonde.len()
    );
    assert!(
        sonde.len() == 4000 && conta.iter().all(|&n| n > 10),
        "{conta:?}"
    );
    assert!(peggio < TOLLERANZA, "{peggio}");
}
