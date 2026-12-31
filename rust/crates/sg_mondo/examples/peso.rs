#![allow(clippy::unwrap_used)]
//! Quanti triangoli hanno strade, marciapiedi, piazze e lampioni dei tasselli attorno a un punto (x z raggio), per materiale.
use sg_dati::coord::IdTassello;
use sg_forme::forma::Forma;
use sg_forme::strade::Attorno;
use sg_mondo::Magazzino;
use std::collections::BTreeMap;

fn main() {
    let dati = std::env::var("SG_DATI").unwrap_or_else(|_| "dati".into());
    let (m, _) = Magazzino::apri(std::path::Path::new(&dati));
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let (x, z, raggio) = (a[0], a[1], a[2]);
    m.prepara(x, z).unwrap();
    let (c0, c1) = (
        IdTassello::che_contiene(x - raggio, z - raggio),
        IdTassello::che_contiene(x + raggio, z + raggio),
    );
    let mut tutti: BTreeMap<String, usize> = BTreeMap::new();
    for iz in c0.iz..=c1.iz {
        for ix in c0.ix..=c1.ix {
            let id = IdTassello::new(ix, iz);
            let Some(reg) = m.regione_di(id) else {
                continue;
            };
            let vic = m.vicinato(id);
            let att = Attorno {
                terreno: &|x, z| vic.quota(x, z),
                edificio: &|x, z, y| vic.dentro_edificio(x, z, y),
                urbano: &|x, z| reg.regione.urbano.qui(x, z).0,
            };
            let s = sg_forme::strade::costruisci(&reg.rete, id, &att);
            let l = sg_forme::lampioni::posti(&reg.rete, id, &att);
            let mut lam = Forma::default();
            sg_forme::lampioni::forma(&l, id, &mut lam);
            let q = |x: f64, z: f64| vic.quota(x, z);
            for (n, f) in [
                ("strada", s.strada),
                ("superfici", s.superfici),
                ("piazze", sg_forme::piazze::piazze(&reg.rete, id, &q)),
                ("pedonali", sg_forme::piazze::pedonali(&reg.rete, id, &q)),
                ("lampioni", lam),
            ] {
                *tutti.entry(n.into()).or_default() += f.indici.len() / 3;
                for t in f.indici.chunks(3) {
                    let c = f.uv1[t[0] as usize][0].round();
                    if n != "strada" {
                        *tutti.entry(format!("{n} strato {c}")).or_default() += 1;
                    }
                }
            }
        }
    }
    for (n, t) in tutti {
        println!("{n}: {t}");
    }
}
