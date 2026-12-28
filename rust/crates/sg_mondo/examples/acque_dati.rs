//! Quanto dura preparare l'acqua di ogni regione.
fn main() {
    let c = std::env::args().nth(1).unwrap_or_else(|| "dati".into());
    let (m, _) = sg_mondo::Magazzino::apri(std::path::Path::new(&c));
    m.carica_tutte();
    for r in m.regioni().iter() {
        let (s, n) = sg_mondo::acque::misura(&m, r);
        println!(
            "{}: {s:.2} s, {n} triangoli, proprietà {:?}",
            r.regione.id,
            m.proprieta(r.numero)
        );
    }
}
