//! Le strade attorno a un punto, con quote e genere: per capire un salto trovato da `viaggio`.
use sg_mondo::Magazzino;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let (x, z, raggio) = (n(1), n(2), n(3).max(5.0));
    let (m, _) = Magazzino::apri(std::path::Path::new(a.first().map_or("dati", |s| s)));
    let Some(r) = m.prepara(x, z) else { return };
    println!("terreno largo {:.1}", m.quota_larga(x, z));
    for (i, s) in r.regione.strade.iter().enumerate() {
        let vicini: Vec<_> = s
            .punti
            .iter()
            .enumerate()
            .filter(|(_, p)| (p[0] - x).hypot(p[2] - z) < raggio)
            .collect();
        if vicini.is_empty() {
            continue;
        }
        println!(
            "{i} «{}» {:?} larga {} ponte {} galleria {} volta {} riempimento {} di {} punti",
            s.nome,
            s.tipo,
            s.larghezza,
            s.ponte,
            s.galleria,
            s.volta,
            s.riempimento,
            s.punti.len()
        );
        for (k, p) in vicini {
            println!("    {k}: {:.1} {:.2} {:.1}", p[0], p[1], p[2]);
        }
    }
}
