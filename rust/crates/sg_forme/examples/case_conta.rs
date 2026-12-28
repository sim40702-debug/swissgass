#![allow(clippy::unwrap_used)]
//! Costruisce tutte le case di una regione a ogni livello: prova che non ci siano errori e misura triangoli e tempi.
//! Uso: cargo run --release -p sg_forme --example case_conta -- dati/R_2696_1106.sgr [x z raggio]

use glam::{DVec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::Tassello;
use sg_dati::pacchetto::Pacchetto;
use sg_forme::edifici::gruppo::{Dettaglio, Fonte, Mondo, costruisci};
use sg_forme::edifici::luoghi::Paesi;
use sg_forme::edifici::tetto::Livello;
use sg_forme::rete::Rete;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = Pacchetto::apri(std::path::Path::new(
        a.first().map_or("dati/R_2696_1106.sgr", |v| v),
    ))?;
    let r = Arc::new(p.regione()?);
    let rete = Rete::nuova(r.clone());
    let paesi = Paesi::nuovi(&r.localita);
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (cx, cz, raggio) = (n(1, 804.0), n(2, -18.0), n(3, 1000.0));
    let mut tasselli: HashMap<IdTassello, Tassello> = HashMap::new();
    for v in p.voci() {
        let (x, z) = v.id.centro();
        if (x - cx).abs() < raggio + 800.0 && (z - cz).abs() < raggio + 800.0 {
            tasselli.insert(v.id, p.tassello(v.id)?);
        }
    }
    let terreno = |x: f64, z: f64| {
        let id = IdTassello::che_contiene(x, z);
        let (a, b) = id.angolo();
        tasselli
            .get(&id)
            .map_or(0.0, |t| t.quote.altezza(x - a, z - b))
    };
    for (nome, lato, det) in [
        ("vicino", 62.5, Dettaglio::Casa(Livello::Vicino)),
        ("medio", 125.0, Dettaglio::Casa(Livello::Medio)),
        ("lontano", 1000.0, Dettaglio::Casa(Livello::Lontano)),
        ("sagoma", 4000.0, Dettaglio::Sagoma),
    ] {
        let (mut muri, mut vetri, mut luci, mut gruppi, mut case) = (0, 0, 0, 0, 0);
        let mut peggio = (0.0f64, DVec2::ZERO);
        let mut per_modo: HashMap<(u8, u8), usize> = HashMap::new();
        let t0 = Instant::now();
        let k = (raggio / lato).ceil() as i32;
        let (ix, iz) = ((cx / lato).floor() as i32, (cz / lato).floor() as i32);
        for gz in iz - k..=iz + k {
            for gx in ix - k..=ix + k {
                let o = DVec2::new(gx as f64 * lato, gz as f64 * lato);
                let c = IdTassello::che_contiene(o.x + 0.1, o.y + 0.1);
                let largo = (lato / 500.0).ceil() as i32;
                let fonti: Vec<Fonte> = (-1..=largo)
                    .flat_map(|dz| {
                        (-1..=largo).map(move |dx| IdTassello::new(c.ix + dx, c.iz + dz))
                    })
                    .filter_map(|id| {
                        tasselli.get(&id).map(|t| Fonte {
                            id,
                            edifici: &t.edifici,
                        })
                    })
                    .collect();
                let m = Mondo {
                    fonti: &fonti,
                    terreno: &terreno,
                    rete: &rete,
                    urbano: &r.urbano,
                    paesi: &paesi,
                };
                let t = Instant::now();
                let u = costruisci(&m, o, lato, det);
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                if ms > peggio.0 {
                    peggio = (ms, o);
                }
                u.muri.controlla().map_err(|e| format!("{nome} {o}: {e}"))?;
                u.vetri
                    .controlla()
                    .map_err(|e| format!("{nome} {o}: {e}"))?;
                // il davanti di ogni triangolo deve accordarsi con la normale
                let g = &u.muri;
                let storti = g
                    .indici
                    .chunks(3)
                    .filter(|t| {
                        let q = [t[0], t[1], t[2]].map(|i| Vec3::from(g.posizioni[i as usize]));
                        let n = g.normali[t[0] as usize];
                        let n = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32) / 127.0;
                        let f = (q[1] - q[0]).cross(q[2] - q[0]);
                        f.length() > 1e-3 && f.normalize().dot(n) < 0.0
                    })
                    .count();
                if std::env::var("STORTI").is_ok() {
                    // storti_modo: di che cosa sono fatti
                    for t in g.indici.chunks(3) {
                        let q = [t[0], t[1], t[2]].map(|i| Vec3::from(g.posizioni[i as usize]));
                        let n = g.normali[t[0] as usize];
                        let n = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32) / 127.0;
                        let f = (q[1] - q[0]).cross(q[2] - q[0]);
                        if f.length() > 1e-3 && f.normalize().dot(n) < 0.0 {
                            let d = g.dati[t[0] as usize];
                            println!(
                                "  strato {} modo {} area {:.2} {:?}",
                                d[0],
                                d[1],
                                f.length() / 2.0,
                                q
                            );
                        }
                    }
                }
                if storti > g.indici.len() / 3000 {
                    println!(
                        "{nome} {o}: {storti} triangoli al contrario su {}",
                        g.indici.len() / 3
                    );
                }
                let mut c: Vec<[i16; 2]> = g.casa.clone();
                c.dedup();
                case += c.len();
                for t in g.indici.chunks(3) {
                    let d = g.dati[t[0] as usize];
                    *per_modo.entry((d[0], d[1])).or_default() += 1;
                }
                gruppi += (!g.vuoto()) as usize;
                muri += g.triangoli();
                vetri += u.vetri.triangoli();
                luci += u.luci.len();
            }
        }
        let mut v: Vec<_> = per_modo.into_iter().collect();
        v.sort_by_key(|q| std::cmp::Reverse(q.1));
        println!("    somma {}", v.iter().map(|q| q.1).sum::<usize>());
        for ((strato, modo), n) in v.iter().take(12) {
            println!(
                "    {:?} modo {modo}: {n}",
                sg_forme::strato::Strato::TUTTI[*strato as usize]
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{nome}: {gruppi} gruppi, {case} case, {muri} triangoli di muri ({} per casa), {vetri} di vetri, {luci} luci, {:.2} ms per casa, peggiore {:.0} ms a {}",
            muri / case.max(1),
            ms / case.max(1) as f64,
            peggio.0,
            peggio.1
        );
    }
    Ok(())
}
