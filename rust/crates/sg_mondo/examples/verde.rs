//! Conta le piante attorno a un punto, quanto costa metterle e se qualcuna è fuori posto: `verde CARTELLA_DATI X Z [RAGGIO]`.
use sg_dati::coord::IdTassello;
use sg_forme::piante::Specie;
use sg_grafica::verde::Mazzo;
use sg_mondo::Magazzino;
use sg_mondo::verde_posti as posti;
use std::collections::BTreeMap;
use std::time::Instant;

/// Piante finite su una carreggiata o in piazza, e dentro una casa: devono essere zero.
fn fuori_posto(mag: &Magazzino, m: &Mazzo) -> [usize; 2] {
    let mut n = [0; 2];
    for (f, p) in m.piante() {
        let id = IdTassello::che_contiene(p.x, p.z);
        let Some(r) = mag.regione_di(id) else {
            continue;
        };
        // gli alberi veri che stanno dentro una piazza pavimentata sono al loro posto
        let strada =
            r.rete.coperto(p.x, p.z, p.y, u32::MAX, 0.0, false) && !r.rete.in_piazza(p.x, p.z);
        let casa = mag.vicinato(id).dentro_edificio(p.x, p.z, p.y + 1.0);
        n[0] += strada as usize;
        n[1] += casa as usize;
        if strada || casa {
            println!(
                "   famiglia {f} a {:.1} {:.1} {:.1}: strada {strada} casa {casa}",
                p.x, p.y, p.z
            );
        }
    }
    n
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (mag, errori) = Magazzino::apri(std::path::Path::new(a.first().map_or("dati", |v| v)));
    for e in errori {
        println!("{e}");
    }
    let (x, z) = (n(1, 640.0), n(2, -1420.0));
    let nomi: Vec<String> = Specie::TUTTE
        .iter()
        .flat_map(|s| (0..s.varianti()).map(move |_| s.chiave().to_string()))
        .chain((0..5).map(|i| format!("macchia_{i}")))
        .collect();
    let stampa = |che: &str, pezzi: Vec<Option<Mazzo>>, ms: f64| {
        let q = pezzi.len();
        let mut v: BTreeMap<&str, usize> = BTreeMap::new();
        for m in pezzi.iter().flatten() {
            for (f, k) in m.conta() {
                *v.entry(&nomi[f as usize]).or_default() += k;
            }
        }
        println!(
            "{che}: {} piante in {q} pezzi, {:.1} ms per pezzo",
            v.values().sum::<usize>(),
            ms / q as f64
        );
        let male = pezzi.iter().flatten().fold([0; 2], |s, m| {
            let n = fuori_posto(&mag, m);
            [s[0] + n[0], s[1] + n[1]]
        });
        println!("   in strada {}, in casa {}  {v:?}", male[0], male[1]);
    };
    let id = IdTassello::che_contiene(x, z);
    let _ = mag.vicinato(id);
    // con una quarta cifra: gli alberi entro quel raggio, uno per uno
    let raggio = n(3, 0.0);
    // con una quinta cifra: una mappa di 40 x 24 m dell'erba (lettera = famiglia, cifra = altezza in decimi)
    if n(4, 0.0) > 0.0 {
        let lato = posti::LATO_ERBA;
        let mut m: std::collections::HashMap<(i64, i64), (u8, f32)> =
            std::collections::HashMap::new();
        for iz in -1..=1 {
            for ix in -1..=1 {
                let (cx, cz) = (
                    (x / lato).floor() as i32 + ix,
                    (z / lato).floor() as i32 + iz,
                );
                for (f, p, alta) in posti::erba(&mag, cx, cz).iter().flat_map(|m| m.zolle()) {
                    m.insert((p.x.floor() as i64, p.z.floor() as i64), (f, alta));
                }
            }
        }
        for j in -12..12 {
            let riga: String = (-20..20)
                .map(
                    |i| match m.get(&(x.floor() as i64 + i, z.floor() as i64 + j)) {
                        Some((f, h)) => format!(
                            "{}{:01} ",
                            &nomi[*f as usize][5..6],
                            (h * 10.0).min(19.0) as u8 % 10
                        ),
                        None => " . ".into(),
                    },
                )
                .collect();
            println!("{riga}");
        }
        return;
    }
    if raggio > 0.0 {
        if let Some(r) = mag.regione_di(id)
            && let Some((s, i, t, _)) = r.rete.piu_vicina(x, z, 60.0)
        {
            let (a, b) = r.rete.segmento(s, i);
            println!("strada a {}", a.lerp(b, t));
        }
        for (f, p) in posti::alberi(&mag, id).iter().flat_map(|m| m.piante()) {
            if (p.x - x).hypot(p.z - z) < raggio {
                println!("{} a {:.2} {:.2} {:.2}", nomi[f as usize], p.x, p.y, p.z);
            }
        }
        return;
    }
    let t = Instant::now();
    let v = (0..9)
        .map(|k| posti::alberi(&mag, IdTassello::new(id.ix + k % 3 - 1, id.iz + k / 3 - 1)))
        .collect();
    stampa("alberi", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let c = |v: f64, l: f64| (v / l).floor() as i32;
    let v = (0..9)
        .map(|k| {
            posti::sottobosco(
                &mag,
                c(x, posti::LATO_SOTTO) + k % 3 - 1,
                c(z, posti::LATO_SOTTO) + k / 3 - 1,
            )
        })
        .collect();
    stampa("sottobosco", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let v = (0..9)
        .map(|k| {
            posti::erba(
                &mag,
                c(x, posti::LATO_ERBA) + k % 3 - 1,
                c(z, posti::LATO_ERBA) + k / 3 - 1,
            )
        })
        .collect();
    stampa("erba", v, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let v = (0..9)
        .map(|k| {
            posti::macchie_lontane(
                &mag,
                c(x, posti::LATO_MACCHIE) + k % 3 + 4,
                c(z, posti::LATO_MACCHIE) + k / 3 - 6,
            )
        })
        .collect();
    stampa("macchie", v, t.elapsed().as_secs_f64() * 1e3);
}
