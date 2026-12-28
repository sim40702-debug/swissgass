#[path = "../tests/comune/mod.rs"]
mod comune;
use sg_fisica::Danni;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (nome, parti, da, fino) = (
        &a[1],
        a[2].parse::<usize>().unwrap(),
        a[3].parse::<usize>().unwrap(),
        a[4].parse::<usize>().unwrap(),
    );
    let mondi = comune::mondi("mondi_sintetici.json.zst");
    let t = comune::tracce("sintetiche.json.zst")
        .into_iter()
        .find(|t| t.nome == *nome)
        .unwrap();
    let mut m = t.veicolo_iniziale();
    let mut d = Danni::default();
    for (i, f) in t.fotogrammi().iter().enumerate().take(fino) {
        comune::fotogramma(&mut m, &mut d, f, parti, &mondi[&t.mondo], |_| {});
        if i >= da {
            println!(
                "{} z={:.3} x={:.3} y={:.3} vy={:.3} aria={} v={:.3} becc={:.4} imp={:.4} piega={:.4} ang={:.4} strada={}",
                i + 1,
                m.z,
                m.x,
                m.y,
                m.vy,
                m.in_aria,
                m.velocita,
                m.beccheggio,
                m.impennata,
                m.piega,
                m.angolo,
                m.su_strada
            );
        }
    }
}
