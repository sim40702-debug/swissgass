#![allow(clippy::unwrap_used)]
use glam::{DVec2, DVec3};
use sg_dati::pacchetto::Pacchetto;
use sg_forme::rete::{Rete, sul_segmento};
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = Pacchetto::apri(std::path::Path::new(&a[0])).unwrap();
    let rete = Rete::nuova(Arc::new(p.regione().unwrap()));
    for c in a[1..].chunks(3) {
        let q = DVec3::new(c[0].parse().unwrap(), c[1].parse().unwrap(), c[2].parse().unwrap());
        println!("punto {q:?}");
        let mut v = vec![];
        rete.vicini(q.x, q.z, |s, i| {
            let (a, b) = rete.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(q.x, q.z), a, b);
            let st = &rete.regione.strade[s as usize];
            v.push((d, s, i, t, st.nome.clone(), st.tipo, st.larghezza, st.larghezza_in(i as usize), st.riempimento, st.rotonda, st.senso_unico, a.y + (b.y - a.y) * t));
        });
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut visti = vec![];
        for k in v { if !visti.contains(&k.1) && k.0 < 25.0 { visti.push(k.1); println!("  {k:.2?}"); } }
    }
}
