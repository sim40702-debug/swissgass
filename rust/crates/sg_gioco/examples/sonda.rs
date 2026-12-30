//! Che cosa c'è sotto le ruote in un punto: le strade vicine con le loro quote, il terreno e il suolo che vede la fisica.
//!
//! `cargo run -p sg_gioco --profile prova --example sonda -- CARTELLA_DATI X Z [X Z ...]`, oppure `CARTELLA_DATI gallerie`
#![allow(clippy::unwrap_used)]

use sg_fisica::Suolo;
use sg_gioco::guida::SuoloVivo;
use sg_mondo::Magazzino;

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let (mag, _) = Magazzino::apri(std::path::Path::new(&arg[0]));
    if arg.get(1).is_some_and(|a| a == "gallerie") {
        return gallerie(&mag);
    }
    let n: Vec<f64> = arg[1..].iter().map(|s| s.parse().unwrap()).collect();
    let mut suolo = SuoloVivo::default();
    for c in n.chunks_exact(2) {
        let (x, z) = (c[0], c[1]);
        suolo.prepara(&mag, x, z, 300.0);
        let t = suolo.suolo.quota_terreno(x, z);
        println!("\n=== {x} {z}: terreno {t:.2?}");
        for r in mag.regioni().iter() {
            for (i, s) in r.regione.strade.iter().enumerate() {
                let mut meglio: Option<(f64, f64, f64, usize)> = None;
                for (k, w) in s.punti.windows(2).enumerate() {
                    let v = [w[1][0] - w[0][0], w[1][2] - w[0][2]];
                    let l = v[0] * v[0] + v[1] * v[1];
                    let t = (((x - w[0][0]) * v[0] + (z - w[0][2]) * v[1]) / l.max(1e-9))
                        .clamp(0.0, 1.0);
                    let d = (x - w[0][0] - v[0] * t).hypot(z - w[0][2] - v[1] * t);
                    let pende = (w[1][1] - w[0][1]) / l.sqrt().max(1e-3);
                    if meglio.is_none_or(|m| d < m.0) {
                        meglio = Some((d, w[0][1] + (w[1][1] - w[0][1]) * t, pende, k));
                    }
                }
                if let Some((d, y, pende, k)) = meglio
                    && d < 12.0
                {
                    println!(
                        "  reg {} strada {i} «{}» {:?} largh {:.1} grado {} ponte {} gall {} riemp {} dist {d:.2} y {y:.2} pend {:.0}% pezzo {k}/{}",
                        r.numero,
                        s.nome,
                        s.tipo,
                        s.larghezza_in(k),
                        s.grado,
                        s.ponte,
                        s.galleria,
                        s.riempimento,
                        pende * 100.0,
                        s.punti.len() - 1
                    );
                }
            }
        }
        // profilo nelle quattro direzioni
        for (nome, dx, dz) in [("x", 1.0, 0.0), ("z", 0.0, 1.0)] {
            print!("  suolo lungo {nome}:");
            let y0 = suolo.suolo.quota_suolo(x, z, t.unwrap_or(0.0)).y;
            for k in -8..=8 {
                let q = suolo
                    .suolo
                    .quota_suolo(x + dx * f64::from(k), z + dz * f64::from(k), y0);
                print!(" {:.2}{}", q.y, if q.su_strada { "" } else { "p" });
            }
            println!();
        }
    }
}

/// Quanta strada in galleria sta oltre [`SEPOLTO`] da tutti gli imbocchi, e il punto più in fondo di ogni regione.
fn gallerie(mag: &Magazzino) {
    use sg_mondo::arredo::{SEPOLTO, imbocchi_di};
    for numero in 0..mag.scaffali().len() {
        let Some(r) = mag.carica(numero) else {
            continue;
        };
        let strade = &r.regione.strade;
        let capi = imbocchi_di(strade);
        let (mut tutti, mut sepolti, mut fondo) = (0.0, 0.0, (0.0, [0.0; 3]));
        for w in strade
            .iter()
            .filter(|s| s.galleria)
            .flat_map(|s| s.punti.windows(2))
        {
            let l = (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]);
            let p = bevy::math::DVec3::from_array(w[0]);
            let d = capi.iter().map(|c| c.distance(p)).fold(f64::MAX, f64::min);
            tutti += l;
            if d > SEPOLTO {
                sepolti += l;
            }
            if d > fondo.0 {
                fondo = (d, w[0]);
            }
        }
        println!(
            "regione {numero}: {:.1} km di gallerie, {:.1} in fondo; il punto più lontano a {:.0} m in {:.0?}",
            tutti / 1000.0,
            sepolti / 1000.0,
            fondo.0,
            fondo.1
        );
    }
}
