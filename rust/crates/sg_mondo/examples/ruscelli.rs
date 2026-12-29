#![allow(clippy::unwrap_used)]
//! Quanto costano i ruscelli attorno a un punto (x z raggio), e dove ne passa uno vicino a una strada.
use sg_dati::coord::IdTassello;
use sg_mondo::{Magazzino, pezzi::ruscelli_di};
fn main() {
    let dati = std::env::var("SG_DATI").unwrap_or_else(|_| "uscite/loc".into());
    let (m, _) = Magazzino::apri(std::path::Path::new(&dati));
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let (x, z, raggio) = (a[0], a[1], a[2]);
    let r = m.prepara(x, z).unwrap();
    let (c0, c1) = (
        IdTassello::che_contiene(x - raggio, z - raggio),
        IdTassello::che_contiene(x + raggio, z + raggio),
    );
    let mut conti: Vec<(usize, f64)> = Vec::new();
    let mut posti = Vec::new();
    for iz in c0.iz..=c1.iz {
        for ix in c0.ix..=c1.ix {
            let id = IdTassello::new(ix, iz);
            // il tassello si legge prima: qui interessa solo il conto
            m.vicinato(id);
            let t = std::time::Instant::now();
            let q = ruscelli_di(&m, id);
            conti.push((q.indici.len() / 3, t.elapsed().as_secs_f64() * 1000.0));
            let (ax, az) = id.angolo();
            for p in q.posizioni.iter().step_by(40) {
                let (px, pz) = (ax + f64::from(p[0]), az + f64::from(p[2]));
                if let Some((_, _, _, d)) = r.rete.piu_vicina(px, pz, 30.0)
                    && d > 7.0
                {
                    posti.push((d, px, pz));
                }
            }
        }
    }
    conti.sort_by_key(|c| c.0);
    let n = conti.len();
    println!(
        "{n} tasselli: triangoli mediana {}, massimo {}, in tutto {}; tempo medio {:.1} ms, massimo {:.1} ms",
        conti[n / 2].0,
        conti[n - 1].0,
        conti.iter().map(|c| c.0).sum::<usize>(),
        conti.iter().map(|c| c.1).sum::<f64>() / n as f64,
        conti.iter().map(|c| c.1).fold(0.0, f64::max)
    );
    posti.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, x, z) in posti.iter().step_by((posti.len() / 14).max(1)) {
        println!("a {d:.0} m da una strada: {x:.0} {z:.0}");
    }
}
