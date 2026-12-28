//! Terreno lontano di tutto il cantone (`orizzonte.sgo`), da `cantone/rilievo.bin` e `cantone.json`.

use crate::costruzioni::leggi_json;
use crate::forme::{Maglia, riempi};
use crate::foto::sciogli;
use anyhow::{Context, Result, ensure};
use sg_dati::coord::{IdTassello, LATO_TASSELLO, da_lv95};
use sg_dati::formato::{FOTO_LATO, MASCHERA_LATO, Orizzonte};
use sg_dati::pacchetto::{Pacchetto, leggi_valore, scrivi_valore};
use std::path::Path;

#[derive(serde::Deserialize)]
struct Rilievo {
    colonne: u32,
    righe: u32,
    passo_m: f64,
    est_min: f64,
    nord_max: f64,
    quota_base: f32,
    scala_quota: f32,
}
#[derive(serde::Deserialize)]
struct Stato {
    rilievo: Rilievo,
}
#[derive(serde::Deserialize)]
struct Lago {
    p: Vec<f64>,
}
#[derive(serde::Deserialize)]
struct Cantone {
    laghi: Vec<Lago>,
}

/// Un lago visto da lontano.
pub const ACQUA: [f64; 3] = [44.0, 74.0, 92.0];
// medie misurate sulle foto ripulite di Locarno, così dove finiscono le foto non si vede un salto
const BOSCO: [f64; 3] = [76.0, 86.0, 64.0];
const FONDOVALLE: [f64; 3] = [114.0, 128.0, 88.0];
const PASCOLO: [f64; 3] = [128.0, 133.0, 98.0];
const ROCCIA: [f64; 3] = [136.0, 134.0, 126.0];

fn mescola(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn rampa(v: f64, da: f64, a: f64) -> f64 {
    let t = ((v - da) / (a - da)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Colore plausibile dove non c'è una foto: prati nel fondovalle piatto, bosco sui versanti fino a 1700-1900 m, pascoli,
/// poi roccia. `variazione` (da -1 a 1) sposta i limiti, così non sono linee di livello.
pub fn colore_calcolato(quota: f64, pendenza: f64, variazione: f64) -> [f64; 3] {
    let versante = rampa(pendenza, 0.06, 0.22);
    let verde = mescola(FONDOVALLE, BOSCO, versante);
    let limite = 1800.0 + variazione * 130.0 - pendenza * 150.0;
    let alto = mescola(verde, PASCOLO, rampa(quota, limite - 90.0, limite + 90.0));
    let roccia = rampa(quota, 2150.0, 2650.0)
        .max(rampa(pendenza, 0.85, 1.35) * (0.45 + 0.55 * rampa(quota, 1300.0, 2000.0)));
    mescola(alto, ROCCIA, roccia).map(|v| v * (1.0 + variazione * 0.05))
}

/// Quanto bosco c'è (0-255) dove non lo dice nessuno: stessi limiti di [`colore_calcolato`], così colore e alberi vanno insieme.
pub fn bosco_calcolato(quota: f64, pendenza: f64, variazione: f64) -> u8 {
    let limite = 1800.0 + variazione * 130.0 - pendenza * 150.0;
    let b = rampa(pendenza, 0.06, 0.22)
        * (1.0 - rampa(quota, limite - 90.0, limite + 90.0))
        * (1.0 - rampa(pendenza, 0.85, 1.35));
    (b * 225.0) as u8
}

/// Onde lente e sempre uguali: niente numeri a caso, così il file non cambia da una volta all'altra.
pub fn onde(x: f64, z: f64) -> f64 {
    ((x * 0.0021 + z * 0.0013).sin()
        + (z * 0.0031 - x * 0.0011).sin()
        + (x * 0.0057 + (z * 0.0023).sin() * 2.0).sin())
        / 3.0
}

/// Bosco medio in 8 x 8 riquadri di un tassello.
fn boschi(fine: &[u8]) -> [u8; 64] {
    let lato = MASCHERA_LATO;
    std::array::from_fn(|q| {
        let (r, c) = (q / 8, q % 8);
        let (r0, r1) = (r * lato / 8, (r + 1) * lato / 8);
        let (c0, c1) = (c * lato / 8, (c + 1) * lato / 8);
        let (mut somma, mut n) = (0u32, 0u32);
        for y in r0..r1 {
            for x in c0..c1 {
                somma += u32::from(fine.get(y * lato + x).copied().unwrap_or(0));
                n += 1;
            }
        }
        (somma / n.max(1)) as u8
    })
}

/// Colori medi dai pacchetti già convertiti (tasselli del cuore): 8 x 8 pixel da 62,5 m, quasi il passo del rilievo.
fn dalle_foto(
    cartella: &Path,
    o: &Orizzonte,
    colori: &mut [[f64; 3]],
    bosco: &mut [u8],
) -> Result<usize> {
    let mut elenco: Vec<_> = std::fs::read_dir(cartella)
        .with_context(|| format!("non leggo {}", cartella.display()))?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sgr"))
        .collect();
    elenco.sort();
    let livello = (FOTO_LATO / 8).trailing_zeros() as usize;
    let mut presi = 0;
    for percorso in elenco {
        let p = Pacchetto::apri(&percorso)?;
        let mut foto = std::collections::HashMap::new();
        for v in p.voci().filter(|v| v.cuore) {
            let t = p.tassello(v.id)?;
            if !t.foto_bc1.is_empty() {
                foto.insert(v.id, (sciogli(&t.foto_bc1, livello).1, boschi(&t.bosco)));
            }
        }
        for (i, colore) in colori.iter_mut().enumerate() {
            if o.quote[i] == 0 {
                continue;
            }
            let x = o.x0 + (i % o.colonne as usize) as f64 * o.passo as f64;
            let z = o.z0 + (i / o.colonne as usize) as f64 * o.passo as f64;
            let id = IdTassello::che_contiene(x, z);
            if let Some((f, b)) = foto.get(&id) {
                let (ax, az) = id.angolo();
                let k = |v: f64| ((v / LATO_TASSELLO * 8.0) as usize).min(7);
                *colore = f[k(z - az) * 8 + k(x - ax)].map(f64::from);
                bosco[i] = b[k(z - az) * 8 + k(x - ax)];
                presi += 1;
            }
        }
    }
    Ok(presi)
}

/// Crea il file. Con `pacchetti` i colori vengono dalle foto delle regioni già convertite, dove ci sono.
pub fn crea(cantone: &Path, uscita: &Path, pacchetti: Option<&Path>) -> Result<()> {
    let Stato { rilievo: r } = leggi_json(&cantone.join("stato.json"))?;
    let byte = std::fs::read(cantone.join("rilievo.bin")).context("non leggo rilievo.bin")?;
    let quote: Vec<u16> = byte
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    let n = r.colonne as usize * r.righe as usize;
    ensure!(
        quote.len() == n,
        "rilievo.bin non ha la forma scritta in stato.json"
    );
    let (x0, z0) = da_lv95(r.est_min, r.nord_max);
    let mut o = Orizzonte {
        colonne: r.colonne,
        righe: r.righe,
        passo: r.passo_m as f32,
        x0,
        z0,
        base: r.quota_base,
        scala: r.scala_quota,
        quote,
        colori: Vec::new(),
        bosco: Vec::new(),
    };
    let w = r.colonne as usize;
    let metri = |i: usize| o.base as f64 + o.quote[i] as f64 * o.scala as f64;
    let maglia = Maglia {
        colonne: w,
        righe: r.righe as usize,
        x0,
        z0,
        passo: r.passo_m,
    };
    let (mut colori, mut bosco): (Vec<[f64; 3]>, Vec<u8>) = (0..n)
        .map(|i| {
            if o.quote[i] == 0 {
                return (BOSCO, 0);
            }
            let (c, riga) = (i % w, i / w);
            let vicino = |j: usize| if o.quote[j] == 0 { metri(i) } else { metri(j) };
            let gx = vicino(i + usize::from(c + 1 < w)) - vicino(i - usize::from(c > 0));
            let gz = vicino(if riga + 1 < maglia.righe { i + w } else { i })
                - vicino(if riga > 0 { i - w } else { i });
            let (x, z) = maglia.dove(i);
            let (h, pendenza, v) = (metri(i), gx.hypot(gz) / (2.0 * r.passo_m), onde(x, z));
            (
                colore_calcolato(h, pendenza, v),
                bosco_calcolato(h, pendenza, v),
            )
        })
        .unzip();
    let Cantone { laghi } = leggi_json(&cantone.join("cantone.json"))?;
    for l in &laghi {
        let contorno: Vec<[f64; 2]> =
            l.p.as_chunks::<2>()
                .0
                .iter()
                .map(|p| {
                    let (x, z) = da_lv95(p[0], p[1]);
                    [x, z]
                })
                .collect();
        riempi(&maglia, &contorno, &[], |i| {
            colori[i] = ACQUA;
            bosco[i] = 0;
        });
    }
    let presi = match pacchetti {
        Some(cartella) => dalle_foto(cartella, &o, &mut colori, &mut bosco)?,
        None => 0,
    };
    o.bosco = bosco;
    o.colori = colori
        .iter()
        .flat_map(|c| c.map(|v| v.round().clamp(0.0, 255.0) as u8))
        .collect();
    scrivi_valore(uscita, &o)?;
    let riletto: Orizzonte = leggi_valore(uscita)?;
    ensure!(
        riletto.quote.len() == n && riletto.colori.len() == n * 3,
        "orizzonte riletto diverso da quello scritto"
    );
    let vuoti = o.quote.iter().filter(|&&q| q == 0).count();
    println!(
        "scritto {} ({:.1} MB): {} x {} punti ogni {:.1} m, {:.0} % senza dati, {} punti colorati dalle foto",
        uscita.display(),
        std::fs::metadata(uscita)?.len() as f64 / 1e6,
        o.colonne,
        o.righe,
        o.passo,
        vuoti as f64 / n as f64 * 100.0,
        presi
    );
    Ok(())
}
