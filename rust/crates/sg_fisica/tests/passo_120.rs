//! Il gioco usa passi da 1/120 s, le tracce sono a 1/60: qui si misura quanto ci si allontana.
//!
//! 1. "A finestre": si riparte dallo stato registrato, si guida un secondo a 120 passi al secondo e si confronta con la
//!    traccia. Così si misura la differenza della fisica e non quanto si amplifica nel tempo senza nessuno che corregge.
//! 2. "Tutta la traccia": gli stessi comandi dall'inizio alla fine devono portare alle stesse cadute.

#![allow(clippy::unwrap_used)]

mod comune;

use comune::{Traccia, fotogramma, leggi, mondi, tracce};
use sg_dati::formato::Superficie;
use sg_fisica::{Danni, SuoloMondo, Veicolo};
use std::collections::BTreeMap;

/// Il veicolo com'era al campione `k` (non durante una caduta).
fn riprendi(t: &Traccia, k: usize, mappa: bool) -> Veicolo {
    let v = |c: &str| t.valore(c, k);
    let mut m = t.veicolo_iniziale();
    (m.x, m.y, m.z) = (v("x"), v("y"), v("z"));
    (m.angolo, m.direzione) = (v("angolo"), v("direzione"));
    (m.velocita, m.vy) = (v("velocita"), v("vy"));
    (m.piega, m.beccheggio) = (v("piega"), v("beccheggio"));
    (m.impennata, m.vel_impennata) = (v("impennata"), v("velImpennata"));
    (m.derapata, m.slittamento) = (v("derapata"), v("slittamento"));
    (m.molla, m.affondamento) = (v("molla"), v("affondamento"));
    (m.gas, m.giri, m.marcia) = (v("gas"), v("giri"), v("marcia") as usize);
    (m.sterzo_dolce, m.sterzo_visto) = (v("sterzoDolce"), v("sterzoVisto"));
    (m.giro_auto, m.senza_asfalto) = (v("giroAuto"), v("senzaAsfalto"));
    let stato = t.stato(k);
    m.in_aria = stato & 1 != 0;
    m.su_strada = stato & 2 != 0;
    m.in_galleria = stato & 4 != 0;
    m.superficie = if m.su_strada {
        Superficie::Asfalto
    } else {
        Superficie::Prato
    };
    m.mappa_impennate = mappa;
    m
}

/// Grandezze confrontate dopo un secondo di guida: differenza ammessa nel 99 % delle finestre, e in tutte.
///
/// Un passo di Eulero a 1/60 s sbaglia di suo la posizione di circa `accelerazione * durata / 240`: con le accelerazioni
/// di gioco (fino a 11 m/s²) sono 5 cm al secondo, e lo sterzo entra 4 ms prima. È un'imprecisione della traccia, non del
/// port. Le soglie sono i valori misurati alla prima registrazione, arrotondati in su: servono ad accorgersi di un
/// peggioramento. Quelle larghe riguardano pochi istanti in cui una soglia della fisica scatta un passo prima o dopo:
/// il bordo di una strada rialzata, il freno che stacca quando la ruota si alza, la moto che spinge contro un muro.
const GRANDEZZE: [(&str, f64, f64); 9] = [
    ("x", 0.12, 0.25),
    ("y", 0.02, 0.25),
    ("z", 0.12, 0.25),
    ("velocita", 0.10, 0.25),
    ("angolo", 0.015, 0.05),
    ("piega", 0.01, 0.10),
    ("impennata", 0.015, 0.03),
    ("derapata", 0.005, 0.02),
    ("beccheggio", 0.01, 0.25),
];

#[derive(Default)]
struct Misura {
    finestre: usize,
    /// Per ogni grandezza tutte le differenze.
    differenze: BTreeMap<&'static str, Vec<f64>>,
    /// Finestre oltre la soglia stretta.
    larghe: Vec<String>,
    fuori: Vec<String>,
}

fn a_finestre(t: &Traccia, suolo: &SuoloMondo, misura: &mut Misura) {
    let fotogrammi = t.fotogrammi();
    let campioni_al_secondo = 60 / t.ogni;
    let mut mappa = t.avvio.mappa;
    let mut mappe = Vec::new();
    for f in &fotogrammi {
        mappa ^= f.mappa;
        mappe.push(mappa);
    }
    let mut k = 0;
    while k + campioni_al_secondo < t.campioni() {
        let (da, a) = ((k + 1) * t.ogni, (k + 1 + campioni_al_secondo) * t.ogni);
        // (anche il campione prima: appena finita una caduta si deve ancora ripartire dalla strada)
        let caduta = (k.saturating_sub(1)..=k + campioni_al_secondo)
            .any(|q| t.valore("caduta", q) > 0.0)
            || t.cadute.iter().any(|c| c.0 > da && c.0 <= a);
        let tasto_r = fotogrammi[da..a].iter().any(|f| f.riparti);
        if !caduta && !tasto_r {
            let mut m = riprendi(t, k, mappe[da - 1]);
            let mut danni = Danni::default();
            for f in &fotogrammi[da..a] {
                fotogramma(&mut m, &mut danni, f, 2, suolo, |_| {});
            }
            misura.finestre += 1;
            for (nome, stretta, massima) in GRANDEZZE {
                let d = (leggi(&m, &danni, nome) - t.valore(nome, k + campioni_al_secondo)).abs();
                misura.differenze.entry(nome).or_default().push(d);
                if d > stretta {
                    let dove = format!(
                        "{} al secondo {:.1}: {nome} differisce di {d:.3}",
                        t.nome,
                        da as f64 / 60.0
                    );
                    if d > massima {
                        misura.fuori.push(dove.clone());
                    }
                    misura.larghe.push(dove);
                }
            }
        }
        k += campioni_al_secondo;
    }
}

fn stampa(titolo: &str, m: &mut Misura) {
    println!("{titolo}: {} finestre da 1 s", m.finestre);
    for (nome, d) in &mut m.differenze {
        d.sort_by(f64::total_cmp);
        let p = |q: f64| d[((d.len() - 1) as f64 * q) as usize];
        println!(
            "  {nome:12} mediana {:.4}  95 % {:.4}  99 % {:.4}  massima {:.4}",
            p(0.5),
            p(0.95),
            p(0.99),
            p(1.0)
        );
        let (_, stretta, _) = GRANDEZZE.into_iter().find(|g| g.0 == *nome).unwrap();
        if p(0.99) > stretta {
            m.fuori
                .push(format!("{nome}: il 99 % arriva a {:.4}", p(0.99)));
        }
    }
    println!("  oltre la soglia stretta:");
    for f in &m.larghe {
        println!("    {f}");
    }
}

fn prova_finestre(file: &str, file_mondi: &str) {
    let mondi = mondi(file_mondi);
    let mut misura = Misura::default();
    for t in tracce(file) {
        a_finestre(&t, &mondi[&t.mondo], &mut misura);
    }
    stampa(file, &mut misura);
    assert!(misura.fuori.is_empty(), "\n{}", misura.fuori.join("\n"));
}

#[test]
fn finestre_sintetiche() {
    prova_finestre("sintetiche.json.zst", "mondi_sintetici.json.zst");
}

#[test]
fn finestre_locarno() {
    prova_finestre("locarno.json.zst", "mondo_locarno.json.zst");
}

/// Stessi comandi dall'inizio alla fine: stesse cadute, quasi allo stesso momento e alla stessa velocità.
#[test]
fn stesse_cadute() {
    let mondi = mondi("mondi_sintetici.json.zst");
    let mut diverse = Vec::new();
    for t in tracce("sintetiche.json.zst") {
        let suolo = &mondi[&t.mondo];
        let mut m = t.veicolo_iniziale();
        let mut danni = Danni::default();
        let mut cadute: Vec<(usize, &str, f64)> = Vec::new();
        for (i, f) in t.fotogrammi().iter().enumerate() {
            fotogramma(&mut m, &mut danni, f, 2, suolo, |m| {
                cadute.push((i + 1, m.motivo_caduta.unwrap().testo(), m.velocita_urto));
            });
        }
        let uguali = cadute.len() == t.cadute.len()
            && cadute.iter().zip(&t.cadute).all(|(a, b)| {
                a.1 == b.1 && a.0.abs_diff(b.0) <= 12 && (a.2 - b.2).abs() <= 0.05 * b.2.max(20.0)
            });
        if !cadute.is_empty() || !t.cadute.is_empty() {
            println!("{:36} {cadute:?} / {:?}", t.nome, t.cadute);
        }
        if !uguali {
            diverse.push(format!("{}: {cadute:?} invece di {:?}", t.nome, t.cadute));
        }
    }
    assert!(diverse.is_empty(), "\n{}", diverse.join("\n"));
}
