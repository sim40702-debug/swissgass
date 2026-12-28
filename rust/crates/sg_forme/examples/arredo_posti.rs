//! Tutti gli oggetti attorno a un punto, in JSON, con i conti per modello e il tempo per tassello.
//! Uso: arredo_posti regione.sgr uscita.json x z raggio
#![allow(clippy::unwrap_used, clippy::expect_used)] // strumento di sviluppo: se manca un file si ferma lì
use sg_forme::arredo::posti;
use sg_forme::arredo::zona::Zona;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let z = Zona::apri(std::path::Path::new(&a[0]), n(2), n(3), n(4) + 500.0).expect("pacchetto");
    let mut tutti = Vec::new();
    let mut tempi = Vec::new();
    for id in z.tasselli.keys() {
        let (x, y) = id.centro();
        if (x - n(2)).abs() > n(4) + 250.0 || (y - n(3)).abs() > n(4) + 250.0 {
            continue;
        }
        let inizio = std::time::Instant::now();
        tutti.extend(
            z.con(*id, |l| {
                let mut o = posti::oggetti(l);
                o.extend(posti::linee(l).0);
                o
            })
            .unwrap(),
        );
        tempi.push(inizio.elapsed().as_secs_f64() * 1000.0);
    }
    let mut conti: BTreeMap<String, usize> = BTreeMap::new();
    for o in &tutti {
        *conti.entry(format!("{:?}", o.modello)).or_default() += 1;
    }
    println!(
        "{} tasselli, media {:.1} ms, massimo {:.1} ms, {} oggetti: {conti:?}",
        tempi.len(),
        tempi.iter().sum::<f64>() / tempi.len() as f64,
        tempi.iter().fold(0.0, |a, b| f64::max(a, *b)),
        tutti.len()
    );
    // con un sesto argomento: i lampioni di strada entro tanti metri dal punto
    if a.len() > 5 {
        for id in z.tasselli.keys() {
            z.con(*id, |l| {
                for q in l.lampioni {
                    let d = (q.piede.x - n(2)).hypot(q.piede.z - n(3));
                    if d < n(5) {
                        println!(
                            "lampione a {d:.1} m: piede {:.1?} lampada {:.1?} antico {}",
                            q.piede, q.lampada, q.antico
                        );
                    }
                }
            });
        }
    }
    let v: Vec<String> = tutti
        .iter()
        .map(|o| {
            format!(
                "[\"{:?}\",{:.2},{:.2},{:.2},{:.3},{:.2}]",
                o.modello,
                o.p.x,
                o.p.y,
                o.p.z,
                o.angolo,
                o.modello.ingombro()
            )
        })
        .collect();
    std::fs::write(&a[1], format!("[{}]", v.join(","))).unwrap();
}
