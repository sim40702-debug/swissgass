//! Le file più lunghe di auto ferme attorno a un punto: dove andare a fotografarle. Uso: ferme regione.sgr x z raggio
#![allow(clippy::unwrap_used)] // strumento di sviluppo
use glam::DVec2;
use sg_forme::arredo::posti;
use sg_forme::arredo::zona::Zona;
use sg_vita::ferme::ferme;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let z = Zona::apri(std::path::Path::new(&a[0]), n(1), n(2), n(3)).unwrap();
    let mut v = Vec::new();
    for id in z.tasselli.keys() {
        v.extend(
            z.con(*id, |l| {
                let o: Vec<_> = posti::oggetti(l)
                    .iter()
                    .map(|o| (DVec2::new(o.p.x, o.p.z), o.modello.ingombro()))
                    .collect();
                ferme(l, &o)
            })
            .unwrap(),
        );
    }
    let mut c: Vec<_> = v
        .iter()
        .map(|f| {
            (
                v.iter()
                    .filter(|g| g.posa.p.distance(f.posa.p) < 30.0)
                    .count(),
                f,
            )
        })
        .collect();
    c.sort_by_key(|q| std::cmp::Reverse(q.0));
    println!("{} auto ferme", v.len());
    for (n, f) in c.iter().take(12) {
        println!(
            "{n} vicine a {:.1} angolo {:.2} {:?}",
            f.posa.p, f.posa.angolo, f.mezzo
        );
    }
}
