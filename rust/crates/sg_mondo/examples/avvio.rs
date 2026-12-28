//! Quanto dura l'apertura dei dati (senza disegno).
use sg_mondo::Magazzino;
fn main() {
    let t = std::time::Instant::now();
    let c = std::env::args().nth(1).unwrap_or_else(|| "dati".into());
    let (m, e) = Magazzino::apri(std::path::Path::new(&c));
    println!("{} regioni in {:.2} s, errori {e:?}", m.regioni().len(), t.elapsed().as_secs_f32());
}
