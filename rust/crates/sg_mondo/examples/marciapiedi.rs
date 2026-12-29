#![allow(clippy::unwrap_used)]
//! Diagnosi: marciapiedi delle strade attorno a un punto (x z raggio), campione per campione, sui due lati.
use sg_dati::coord::IdTassello;
use sg_forme::strade::{Attorno, campiona_a, marciapiede_qui};
use sg_mondo::Magazzino;
fn main() {
    let (m, _) = Magazzino::apri(std::path::Path::new(
        &std::env::var("SG_DATI").unwrap_or_else(|_| "uscite/loc".into()),
    ));
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let (x, z, raggio) = (a[0], a[1], a[2]);
    let r = m.prepara(x, z).unwrap();
    let id = IdTassello::che_contiene(x, z);
    let vic = m.vicinato(id);
    let att = Attorno {
        terreno: &|x, z| vic.quota(x, z),
        edificio: &|x, z, y| vic.dentro_edificio(x, z, y),
        urbano: &|x, z| r.regione.urbano.qui(x, z).0,
    };
    for (i, s) in r.regione.strade.iter().enumerate() {
        if s.punti.len() < 2 {
            continue;
        }
        let cum = &r.rete.progressive[i];
        let mut d = 0.0;
        let mut detto = false;
        while d < cum[cum.len() - 1] {
            let c = campiona_a(s, cum, d);
            if (c.p.x - x).hypot(c.p.z - z) < raggio {
                if !detto {
                    println!(
                        "{i} «{}» {:?} larga {} riemp {} marc {} tagli {:?}",
                        s.nome,
                        s.tipo,
                        s.larghezza,
                        s.riempimento,
                        s.marciapiede,
                        r.rete.tagli.get(&(i as u32)).map(|t| t
                            .iter()
                            .map(|g| (cum[g.punto as usize].round(), g.avanti, g.l, g.r))
                            .collect::<Vec<_>>())
                    );
                    detto = true;
                }
                let q = |l: f64| marciapiede_qui(&r.rete, id, &att, i as u32, d, l);
                let t = |l: f64| vic.quota(c.a(l).x, c.a(l).y) - c.p.y;
                println!(
                    "  {d:6.1} ({:.1} {:.1}) y {:.2} chiusi {:?} sin {} des {}  terreno {:.2} {:.2} {:.2} | {:.2} {:.2} {:.2}",
                    c.p.x,
                    c.p.z,
                    c.p.y,
                    s.lati_chiusi.get(c.seg),
                    q(-1.0),
                    q(1.0),
                    t(-c.mezza - 5.0),
                    t(-c.mezza - 2.0),
                    t(-c.mezza),
                    t(c.mezza),
                    t(c.mezza + 2.0),
                    t(c.mezza + 5.0),
                );
            }
            d += 2.0;
        }
    }
}
