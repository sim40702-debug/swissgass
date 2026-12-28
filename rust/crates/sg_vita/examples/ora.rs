//! Un'ora di traffico attorno a dei punti: tocchi, blocchi, uscite di strada, tempi. Uso: ora regione.sgr [minuti] [x z]…
#![allow(clippy::unwrap_used)] // strumento di sviluppo
use glam::DVec3;
use sg_dati::pacchetto::Pacchetto;
use sg_forme::rete::Rete;
use sg_vita::corsie::{Corsie, sulla_strada};
use sg_vita::traffico::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = Pacchetto::apri(std::path::Path::new(&a[0])).unwrap();
    let rete = Rete::nuova(Arc::new(p.regione().unwrap()));
    let t = Instant::now();
    let c = Arc::new(Corsie::nuove(&rete));
    let punti: usize = c.elementi.iter().map(|e| e.punti.len()).sum();
    println!(
        "rete in {:.0} ms: {} elementi ({} corsie, {} strette), {} punti, {} conflitti, {} semafori",
        t.elapsed().as_secs_f64() * 1e3,
        c.elementi.len(),
        c.elementi.iter().filter(|e| e.corsia).count(),
        c.elementi.iter().filter(|e| e.stretta).count(),
        punti,
        c.elementi.iter().map(|e| e.conflitti.len()).sum::<usize>(),
        c.elementi.iter().filter(|e| e.semaforo.is_some()).count()
    );
    if let Ok(v) = std::env::var("ELEM") {
        for i in v.split(',').map(|v| v.parse::<usize>().unwrap()) {
            let e = &c.elementi[i];
            println!(
                "{i}: {:?} strada {} lungo {:.1} corsia {} stretta {} rot {} tornante {} pesanti {} semaforo {:?} passaggi {:?} dopo {:?} conflitti {:?} da {:.0?} a {:.0?}",
                e.tipo,
                e.strada,
                e.lungo,
                e.corsia,
                e.stretta,
                e.rotonda,
                e.tornante(),
                e.pesanti,
                e.semaforo,
                e.passaggi,
                e.dopo,
                e.conflitti
                    .iter()
                    .map(|c| (c.altro, c.solo_pesanti))
                    .collect::<Vec<_>>(),
                e.punto(0.0),
                e.punto(e.lungo)
            );
        }
    }
    let minuti: f64 = a.get(1).map_or(10.0, |v| v.parse().unwrap());
    let mut posti: Vec<(f64, f64)> = a[2..]
        .chunks(2)
        .map(|c| (c[0].parse().unwrap(), c[1].parse().unwrap()))
        .collect();
    if posti.is_empty() {
        posti = vec![
            (1000.0, 100.0),
            (1000.0, -400.0),
            (4600.0, -700.0),
            (-1500.0, 800.0),
            (7000.0, 1200.0),
        ];
    }
    let parla = std::env::var("PARLA").is_ok();
    for (x, z) in posti {
        let mut tr = Traffico::nuovo(
            c.clone(),
            std::env::var("SEME")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(7),
        );
        let q = |t: f64| Situazione {
            giocatore: None,
            centro: DVec3::new(x, 205.0, z),
            sguardo: None,
            tempo: t as f32,
            densita: std::env::var("DENS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0),
            ora: 17.5,
        };
        let (mut tocchi, mut fuori, mut fermi, mut somma_v, mut n_v, mut max_n) =
            (HashMap::new(), HashMap::new(), HashMap::new(), 0.0, 0.0, 0);
        let n = (minuti * 60.0 / PASSO) as usize;
        let mut durata = 0.0;
        let mut cause: std::collections::BTreeMap<String, usize> = Default::default();
        let mut massima = 0.0f64;
        for k in 0..n {
            let t = k as f64 * PASSO;
            let i = Instant::now();
            tr.passo(&q(t));
            durata += i.elapsed().as_secs_f64();
            if k % 5 != 0 {
                continue;
            }
            let s: Vec<_> = tr
                .sagome()
                .map(|(v, s)| (v.id, v.stato(), v.velocita, s.stretta(0.12)))
                .collect();
            max_n = max_n.max(s.len());
            for a in 0..s.len() {
                somma_v += s[a].2;
                n_v += 1.0;
                for b in a + 1..s.len() {
                    if s[a].3.centro.distance(s[b].3.centro) < 14.0 && s[a].3.tocca(&s[b].3) {
                        let e = tocchi.entry((s[a].0, s[b].0)).or_insert((
                            t,
                            s[a].1.clone(),
                            s[b].1.clone(),
                            s[a].3.centro,
                            s[a].2,
                            s[b].2,
                            0,
                        ));
                        e.6 += 1;
                    }
                }
                if k % 30 == 0 {
                    for g in s[a].3.angoli() {
                        if !sulla_strada(&rete, DVec3::new(g.x, s[a].3.centro.y, g.y), 0.5) {
                            fuori
                                .entry((s[a].3.centro.x as i64 / 6, s[a].3.centro.z as i64 / 6))
                                .or_insert((s[a].1.clone(), s[a].3.centro, 0))
                                .2 += 1;
                            break;
                        }
                    }
                }
            }
            if k as f64 * PASSO
                == std::env::var("MOMENTO")
                    .ok()
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(-1.0)
            {
                for v in tr.veicoli.iter() {
                    println!(
                        "  {} {:.0?} v {:.1} {}",
                        v.id,
                        v.muso(&c),
                        v.velocita,
                        v.stato()
                    );
                }
                for v in tr.veicoli.iter().filter(|v| v.da_quanto_fermo() > 8.0) {
                    for l in v.spiega(&c) {
                        println!("     {}: {l}", v.id);
                    }
                }
            }
            for v in tr.veicoli.iter() {
                massima = massima.max(v.da_quanto_fermo());
                if v.velocita < 0.5 {
                    let c = format!("{:?}", v.perche);
                    *cause
                        .entry(c.split('(').next().unwrap().to_string())
                        .or_default() += 1;
                } else {
                    *cause.entry("in moto".into()).or_default() += 1;
                }
                let f = v.da_quanto_fermo();
                if f > 80.0 {
                    let e = fermi.entry(v.id).or_insert((f, v.muso(&c), t, v.stato()));
                    if f > e.0 {
                        *e = (f, v.muso(&c), t, v.stato());
                    }
                }
            }
        }
        println!(
            "({x}, {z}): {max_n} veicoli, media {:.1} km/h, tocchi {}, posti fuori strada {}, fermi oltre 80 s {}, {:.1} us a passo",
            somma_v / n_v * 3.6,
            tocchi.len(),
            fuori.len(),
            fermi.len(),
            durata / n as f64 * 1e6
        );
        println!("   {cause:?} attesa massima {massima:.0}");
        if parla {
            for (k, v) in tocchi.iter().take(12) {
                println!(
                    "  tocco {k:?} {:.1} {:.1?} v {:.1} {:.1} per {}\n    {}\n    {}",
                    v.0, v.3, v.4, v.5, v.6, v.1, v.2
                );
            }
            for v in fuori.values().take(12) {
                println!("  fuori {v:?}");
            }
            for (k, v) in fermi.iter().take(12) {
                println!("  fermo {k} {v:?}");
            }
        }
    }
}
