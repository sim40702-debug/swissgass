#![allow(clippy::unwrap_used)]
//! Diagnosi: capi dei marciapiedi attorno a un punto (x z raggio) che restano liberi, con la loro posizione.
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_forme::strade::{Attorno, capi_liberi};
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
    let (c0, c1) = (
        IdTassello::che_contiene(x - raggio, z - raggio),
        IdTassello::che_contiene(x + raggio, z + raggio),
    );
    let (mut tutti, mut metri, mut sec) = (0, 0.0, 0.0);
    for iz in c0.iz..=c1.iz {
        for ix in c0.ix..=c1.ix {
            let id = IdTassello::new(ix, iz);
            let vic = m.vicinato(id);
            let att = Attorno {
                terreno: &|x, z| vic.quota(x, z),
                edificio: &|x, z, y| vic.dentro_edificio(x, z, y),
                urbano: &|x, z| r.regione.urbano.qui(x, z).0,
            };
            let t = std::time::Instant::now();
            sg_forme::strade::costruisci(&r.rete, id, &att);
            sec += t.elapsed().as_secs_f64();
            let (l, capi) = capi_liberi(&r.rete, id, &att);
            metri += l;
            for (p, perche) in capi {
                tutti += 1;
                println!("{:.1} {:.1} {perche}", p.x, p.y);
            }
        }
    }
    let _ = LATO_TASSELLO;
    println!("{tutti} capi liberi in {metri:.0} m; costruzione {sec:.2} s");
}
