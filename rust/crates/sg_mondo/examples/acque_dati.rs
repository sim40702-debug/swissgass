#![allow(clippy::unwrap_used)]
fn main() {
    let (m, _) = sg_mondo::Magazzino::apri(std::path::Path::new("uscite/loc"));
    let r = &m.regioni()[0].regione;
    for (i, s) in r.specchi.iter().enumerate() {
        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &s.contorno { for k in 0..2 { a[k] = a[k].min(p[k]); b[k] = b[k].max(p[k]); } }
        if (b[0]-a[0]).max(b[1]-a[1]) > 900.0 { println!("specchio {i} quota {:?} punti {} da {:?} a {:?}", s.quota, s.contorno.len(), a, b); }
    }
    for f in r.fiumi.iter().filter(|f| f.larghezza > 8.0) { println!("fiume largo {} punti {} da {:?} a {:?}", f.larghezza, f.punti.len(), f.punti[0], f.punti.last()); }
}
