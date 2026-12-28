#![allow(clippy::unwrap_used)]
use sg_dati::coord::IdTassello;
use sg_dati::pacchetto::Pacchetto;
fn main() {
    let f = std::env::args()
        .nth(1)
        .unwrap_or("dati/R_2696_1106.sgr".into());
    let p = Pacchetto::apri(std::path::Path::new(&f)).unwrap();
    let r = p.regione().unwrap();
    println!(
        "portici reg {} barriere {}",
        r.portici.len(),
        r.barriere.len()
    );
    for l in &r.localita {
        if ["city", "town", "village"].contains(&l.tipo.as_str()) {
            print!("{}({:.0},{:.0}) ", l.nome, l.x, l.z)
        }
    }
    println!();
    let mut tot = 0;
    let mut st = [0usize; 40];
    let mut punti = [0usize; 60];
    for v in p.voci() {
        let t = p.tassello(v.id).unwrap();
        for e in &t.edifici {
            tot += 1;
            st[e.genere as usize] += 1;
            st[4 + e.stile as usize] += 1;
            st[7 + e.forma_tetto as usize] += 1;
            st[12] += e.tegole as usize;
            st[13] += e.portico as usize;
            st[14] += (!e.portici.is_empty()) as usize;
            st[15] += e.misurato as usize;
            st[16] += (e.alzata > 0.0) as usize;
            st[17] += (e.colore_tetto != 0) as usize;
            st[18] += e.solo_urti as usize;
            st[19] += (e.punta > 0.0) as usize;
            st[20] += e.colmo_traverso as usize;
            punti[e.contorno.len().min(59)] += 1;
        }
    }
    println!(
        "tot {tot} genere {:?} stile {:?} forma {:?} tegole {} portico {} portici {} misurato {} alzata {} coltetto {} urti {} punta {} trav {}",
        &st[0..4],
        &st[4..7],
        &st[7..12],
        st[12],
        st[13],
        st[14],
        st[15],
        st[16],
        st[17],
        st[18],
        st[19],
        st[20]
    );
    println!("punti {punti:?}");
    let (cx, cz): (f64, f64) = (
        std::env::args()
            .nth(2)
            .map_or(804.0, |v| v.parse().unwrap()),
        std::env::args()
            .nth(3)
            .map_or(-18.0, |v| v.parse().unwrap()),
    );
    let raggio: f64 = std::env::args()
        .nth(4)
        .map_or(110.0, |v| v.parse().unwrap());
    let c = IdTassello::che_contiene(cx, cz);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let id = IdTassello::new(c.ix + dx, c.iz + dz);
            let Ok(t) = p.tassello(id) else { continue };
            let (ax, az) = id.angolo();
            for e in &t.edifici {
                let n = e.contorno.len() as f64;
                let mx = ax + e.contorno.iter().map(|q| q[0] as f64).sum::<f64>() / n / 100.0;
                let mz = az + e.contorno.iter().map(|q| q[1] as f64).sum::<f64>() / n / 100.0;
                let d = (mx - cx).hypot(mz - cz);
                if d < raggio {
                    let mut a = 0.0;
                    let mut per = 0.0;
                    for i in 0..e.contorno.len() {
                        let p = e.contorno[i];
                        let q = e.contorno[(i + 1) % e.contorno.len()];
                        a += (p[0] as f64 * q[1] as f64 - q[0] as f64 * p[1] as f64) / 20000.0;
                        per += ((p[0] - q[0]) as f64).hypot((p[1] - q[1]) as f64) / 100.0;
                    }
                    let z = r.urbano.qui(mx, mz);
                    println!(
                        "{mx:.0},{mz:.0} n{} area {a:.0} per {per:.0} base {:.1} cima {:.1} h {:.1} suolo {:.1} alz {:.1} gen {} st {} ft {} teg {} tinta {} port {:?} mis {} tra {} punta {} urti {} col {:06x} dens {:.2} zona {}",
                        e.contorno.len(),
                        e.base,
                        e.cima,
                        e.cima - e.base,
                        t.quote.altezza(mx - ax, mz - az),
                        e.alzata,
                        e.genere,
                        e.stile,
                        e.forma_tetto,
                        e.tegole as u8,
                        e.tinta,
                        e.portici,
                        e.misurato as u8,
                        e.colmo_traverso as u8,
                        e.punta,
                        e.solo_urti as u8,
                        e.colore_tetto,
                        z.0,
                        z.1
                    );
                }
            }
        }
    }
}
