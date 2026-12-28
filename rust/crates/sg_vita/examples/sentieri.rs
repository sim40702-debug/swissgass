//! Quanti sentieri di piazza ci sono attorno a un punto (sviluppo). Uso: sentieri regione.sgr x z raggio
#![allow(clippy::unwrap_used)]
use glam::{DVec2, DVec3};
use sg_forme::arredo::posti;
use sg_forme::arredo::zona::Zona;
use sg_vita::passanti::sentieri;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let z = Zona::apri(std::path::Path::new(&a[0]), n(1), n(2), n(3)).unwrap();
    for id in z.tasselli.keys() {
        let v = z
            .con(*id, |l| {
                let o: Vec<_> = posti::oggetti(l)
                    .iter()
                    .map(|o| (DVec2::new(o.p.x, o.p.z), o.modello.ingombro()))
                    .collect();
                sentieri(l, &o)
            })
            .unwrap();
        let vicino = |p: DVec3| (p.x - n(1)).hypot(p.z - n(2)) < 130.0;
        let mut per: std::collections::BTreeMap<String, (usize, f64)> = Default::default();
        for s in v
            .iter()
            .filter(|s| vicino(s.linea.punto(s.linea.lunga() / 2.0)))
        {
            let e = per.entry(format!("{:.1}", s.attrae)).or_default();
            e.0 += 1;
            e.1 += s.linea.lunga();
        }
        for s in v
            .iter()
            .filter(|s| s.attrae > 2.0 && vicino(s.linea.punto(s.linea.lunga() / 2.0)))
        {
            println!(
                "  piazza da {:.0} a {:.0}",
                s.linea.punto(0.0),
                s.linea.punto(s.linea.lunga())
            );
        }
        if !per.is_empty() {
            println!("{id:?} (attira: quanti, metri) {per:.0?}");
        }
    }
    for p in &z.rete.regione.piazze {
        println!(
            "{} {:?} triangoli {}",
            p.nome,
            p.superficie,
            p.indici.len() / 3
        );
    }
}
