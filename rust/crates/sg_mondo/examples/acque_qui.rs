#![allow(clippy::unwrap_used)]
//! Diagnosi: specchi d'acqua e fiumi attorno a un punto (x z raggio).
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
    let vicino = |p: &[f64; 2]| (p[0] - a[0]).hypot(p[1] - a[1]) < a[2];
    for (i, s) in r.regione.specchi.iter().enumerate() {
        if let Some(p) = s.contorno.iter().find(|p| vicino(p)) {
            println!(
                "specchio {i}: {} punti, quota {:?}, a {p:?}",
                s.contorno.len(),
                s.quota
            );
        }
    }
    for (i, f) in r.regione.fiumi.iter().enumerate() {
        if let Some(p) = f.punti.iter().find(|p| vicino(p)) {
            println!("fiume {i}: largo {}, a {p:?}", f.larghezza);
        }
    }
}
