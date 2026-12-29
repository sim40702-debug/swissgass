#![allow(clippy::unwrap_used)]
//! Diagnosi: strade e piazze attorno a un punto.
use sg_forme::rete::sul_segmento;
use sg_mondo::Magazzino;
fn main() {
    let (m, _) = Magazzino::apri(std::path::Path::new(
        &std::env::var("SG_DATI").unwrap_or_else(|_| "uscite/loc".into()),
    ));
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let (x, z) = (a[0], a[1]);
    let r = m.prepara(x, z).unwrap();
    let mut v = Vec::new();
    r.rete.vicini(x, z, |s, i| {
        let (p, q) = r.rete.segmento(s, i);
        let (t, d) = sul_segmento(glam::DVec2::new(x, z), p, q);
        v.push((d, s, i, p.y + (q.y - p.y) * t));
    });
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut visti = Vec::new();
    for (d, s, i, y) in v {
        if visti.contains(&s) {
            continue;
        }
        visti.push(s);
        let k = &r.regione.strade[s as usize];
        let (p, q) = r.rete.segmento(s, i);
        let t = sul_segmento(glam::DVec2::new(x, z), p, q).0;
        let v = p + (q - p) * t;
        println!(
            "   punto {:.1} {:.1} (senso unico {}, sopra altra {:?}, piazza {:?})",
            v.x,
            v.z,
            k.senso_unico,
            r.rete.quota_su_altra(s, x, z, y),
            r.rete.quota_piazza(v.x, v.z, v.y)
        );
        println!(
            "d {d:.1} strada {s} seg {i} y {y:.2} {} {:?} w {} grado {} ponte {} gall {} piazza {} riemp {}",
            k.nome,
            k.tipo,
            k.larghezza,
            k.grado,
            k.ponte,
            k.galleria,
            k.sotto_piazza,
            k.riempimento
        );
        if visti.len() > 8 {
            break;
        }
    }
    println!(
        "piazza {:?}  terreno {:.2}",
        r.rete.quota_piazza(x, z, 204.0),
        m.vicinato(sg_dati::coord::IdTassello::che_contiene(x, z))
            .quota(x, z)
    );
    for (k, p) in r.regione.piazze.iter().enumerate() {
        for t in p.indici.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| p.vertici[i as usize]);
            let lato =
                |p: [f64; 3], q: [f64; 3]| (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]);
            let l = [lato(a, b), lato(b, c), lato(c, a)];
            if l.iter().all(|v| *v >= 0.0) || l.iter().all(|v| *v <= 0.0) {
                println!(
                    "piazza {k} «{}» {:?} triangoli {} quote {:.2} {:.2} {:.2}",
                    p.nome,
                    p.superficie,
                    p.indici.len() / 3,
                    a[1],
                    b[1],
                    c[1]
                );
            }
        }
    }
}
