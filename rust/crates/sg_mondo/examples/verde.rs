#![allow(clippy::unwrap_used)]
//! Conta le piante attorno a un punto e quanto costa metterle: `verde CARTELLA_DATI X Z`.
use sg_dati::coord::IdTassello;
use sg_forme::piante::Specie;
use sg_mondo::Magazzino;
use sg_mondo::verde_posti as posti;
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (mag, errori) = Magazzino::apri(std::path::Path::new(a.first().map_or("dati", |v| v)));
    for e in errori {
        println!("{e}");
    }
    let (x, z) = (n(1, 640.0), n(2, -1420.0));
    let nomi: Vec<String> = Specie::TUTTE
        .iter()
        .flat_map(|s| (0..s.varianti()).map(move |_| s.chiave().to_string()))
        .chain((0..5).map(|i| format!("macchia_{i}")))
        .collect();
    let stampa = |che: &str, pezzi: Vec<Option<sg_grafica::verde::Mazzo>>, ms: f64| {
        let q = pezzi.len();
        let mut v: BTreeMap<&str, usize> = BTreeMap::new();
        for m in pezzi.iter().flatten() {
            for (f, k) in m.conta() {
                *v.entry(&nomi[f as usize]).or_default() += k;
            }
        }
        println!(
            "{che}: {} piante in {q} pezzi, {:.1} ms per pezzo",
            v.values().sum::<usize>(),
            ms / q as f64
        );
        println!("   {v:?}");
    };
    let id = IdTassello::che_contiene(x, z);
    let _ = mag.vicinato(id);
    let t = Instant::now();
    let v = (0..9)
        .map(|k| posti::alberi(&mag, IdTassello::new(id.ix + k % 3 - 1, id.iz + k / 3 - 1)))
        .collect();
    stampa("alberi", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let c = |v: f64, l: f64| (v / l).floor() as i32;
    let v = (0..9)
        .map(|k| {
            posti::sottobosco(
                &mag,
                c(x, posti::LATO_SOTTO) + k % 3 - 1,
                c(z, posti::LATO_SOTTO) + k / 3 - 1,
            )
        })
        .collect();
    stampa("sottobosco", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let v = (0..9)
        .map(|k| {
            posti::erba(
                &mag,
                c(x, posti::LATO_ERBA) + k % 3 - 1,
                c(z, posti::LATO_ERBA) + k / 3 - 1,
            )
        })
        .collect();
    stampa("erba", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let v = (0..9)
        .map(|k| {
            posti::macchie_lontane(
                &mag,
                c(x, posti::LATO_MACCHIE) + k % 3 + 4,
                c(z, posti::LATO_MACCHIE) + k / 3 - 6,
            )
        })
        .collect();
    stampa("macchie", v, t.elapsed().as_secs_f64() * 1e3);
}
