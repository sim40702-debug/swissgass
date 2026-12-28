//! Quanto dura l'apertura dei dati (senza disegno).
use sg_mondo::Magazzino;
fn rss() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ')
        .nth(1)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 4096.0
        / 1e6
}

fn main() {
    println!("{:.0} MB", rss());
    let t = std::time::Instant::now();
    let c = std::env::args().nth(1).unwrap_or_else(|| "dati".into());
    let (m, e) = Magazzino::apri(std::path::Path::new(&c));
    println!(
        "{} regioni in {:.2} s, errori {e:?}",
        m.regioni().len(),
        t.elapsed().as_secs_f32()
    );
    println!("{:.0} MB", rss());
}
