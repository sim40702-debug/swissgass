#![allow(clippy::unwrap_used)]
//! Diagnosi: dove sono le isole delle rotonde e gli ingressi, vicino a un punto (x z raggio).
use sg_mondo::Magazzino;
fn main() {
    let (m, _) = Magazzino::apri(std::path::Path::new(
        &std::env::var("SG_DATI").unwrap_or_else(|_| "uscite/loc".into()),
    ));
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let r = m.prepara(a[0], a[1]).unwrap();
    let archi = r.regione.strade.iter().filter(|s| s.rotonda).count();
    println!(
        "{archi} archi di rotonda, {} isole, {} ingressi",
        r.rete.isole.len(),
        r.rete.rami.len()
    );
    for i in &r.rete.isole {
        if (i.centro.x - a[0]).hypot(i.centro.z - a[1]) < a[2] {
            println!("{:.1} {:.1}  archi {:?}", i.centro.x, i.centro.z, i.anello);
        }
    }
}
