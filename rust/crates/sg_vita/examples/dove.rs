//! Che cosa c'è attorno a un punto, e dove passano ferrovie e lago (sviluppo). Uso: dove regione.sgr [x y z]…
#![allow(clippy::unwrap_used)]
use glam::{DVec2, DVec3};
use sg_dati::pacchetto::Pacchetto;
use sg_forme::rete::{Rete, sul_segmento};
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = Pacchetto::apri(std::path::Path::new(&a[0])).unwrap();
    let rete = Rete::nuova(Arc::new(p.regione().unwrap()));
    let r = &rete.regione;
    let lago = r.specchi.iter().max_by_key(|s| s.contorno.len()).unwrap();
    // mappa grossolana del lago: 200 m a carattere
    let dentro = |x: f64, z: f64| {
        let c = &lago.contorno;
        let mut si = false;
        let mut j = c.len() - 1;
        for i in 0..c.len() {
            if (c[i][1] > z) != (c[j][1] > z)
                && x < (c[j][0] - c[i][0]) * (z - c[i][1]) / (c[j][1] - c[i][1]) + c[i][0]
            {
                si = !si;
            }
            j = i;
        }
        si
    };
    if a.len() == 1 {
        for iz in -8..60 {
            let z = iz as f64 * 200.0;
            println!(
                "{z:>6} {}",
                (-30..50)
                    .map(|ix| if dentro(ix as f64 * 200.0, z) {
                        '~'
                    } else {
                        '.'
                    })
                    .collect::<String>()
            );
        }
        println!("colonne da x = -6000, passo 200");
        for l in &r.localita {
            if ["town", "village", "city"].contains(&l.tipo.as_str()) {
                println!("{} {:.0} {:.0}", l.nome, l.x, l.z);
            }
        }
    }
    for c in a[1..].chunks(3) {
        let q = DVec3::new(
            c[0].parse().unwrap(),
            c[1].parse().unwrap(),
            c[2].parse().unwrap(),
        );
        println!("punto {q:?} lago {}", dentro(q.x, q.z));
        let mut v = vec![];
        rete.vicini(q.x, q.z, |s, i| {
            let (a, b) = rete.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(q.x, q.z), a, b);
            let st = &r.strade[s as usize];
            v.push((
                d,
                s,
                i,
                t,
                st.nome.clone(),
                st.tipo,
                st.larghezza,
                st.larghezza_in(i as usize),
                a.y + (b.y - a.y) * t,
            ));
        });
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut visti = vec![];
        for k in v {
            if !visti.contains(&k.1) && k.0 < 25.0 {
                visti.push(k.1);
                println!("  {k:.2?}");
            }
        }
    }
}
