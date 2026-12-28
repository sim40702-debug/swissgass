use sg_mondo::Magazzino;
use sg_grafica::{ambiente::direzione_sole, mappe::ombra};
fn main() {
    let (m, e) = Magazzino::apri(std::path::Path::new("dati"));
    println!("{e:?}");
    let n = 1024;
    let (x0, z0) = (551.0 - 12288.0, -1102.0 - 12288.0);
    let h: Vec<f32> = (0..n * n).map(|i| m.quota_larga(x0 + ((i % n) as f64 + 0.5) * 24.0, z0 + ((i / n) as f64 + 0.5) * 24.0)).collect();
    println!("min {} max {}", h.iter().copied().fold(f32::MAX, f32::min), h.iter().copied().fold(f32::MIN, f32::max));
    for ora in [10.0, 14.0, 16.5] {
        let s = direzione_sole(ora, 235.0);
        let o = ombra(&h, n, 24.0, s);
        let al_sole = o.iter().zip(&h).filter(|(o, h)| **o < **h + 1.0).count();
        println!("{ora} {s:?} al sole {:.2} centro {} {}", al_sole as f32 / (n * n) as f32, o[512 * n + 512], h[512 * n + 512]);
    }
}
