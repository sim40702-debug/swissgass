//! Edifici e alberi divisi per tassello.

use anyhow::{Context, Result};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Albero, Edificio};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Un edificio come lo scrive `estrai.mjs` (contorno in metri, coordinate del gioco).
#[derive(serde::Deserialize)]
pub struct Casa {
    contorno: Vec<[f64; 2]>,
    base: f32,
    cima: f32,
    alzata: f32,
    colore_tetto: u32,
    tegole: bool,
    genere: u8,
    stile: u8,
    forma_tetto: u8,
    tinta: u8,
    portici: Vec<(u16, f32)>,
    misurato: bool,
    colmo_traverso: bool,
    punta: f32,
    solo_urti: bool,
}

fn centimetri(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

/// Nome stabile: dipende solo dal contorno in coordinate svizzere, quindi la stessa casa ha lo stesso numero in regioni
/// diverse e in conversioni diverse (FNV-1a a 64 bit).
fn nome_stabile(contorno: &[[i64; 2]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in contorno.iter().flatten() {
        for b in v.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// Assegna ogni edificio al tassello del suo baricentro (media dei vertici, come i pezzi da 500 m della 0.18.0).
/// Ritorna i tasselli e quanti edifici sono stati scartati perché non hanno almeno 3 punti diversi.
pub fn edifici(percorso: &Path) -> Result<(BTreeMap<IdTassello, Vec<Edificio>>, usize)> {
    let case: Vec<Casa> = leggi_json(percorso)?;
    let mut tasselli: BTreeMap<IdTassello, Vec<Edificio>> = BTreeMap::new();
    let mut nomi: HashMap<u64, u64> = HashMap::new();
    let mut scartati = 0;
    for casa in case {
        let mut punti: Vec<[i64; 2]> = casa
            .contorno
            .iter()
            .map(|p| [centimetri(p[0]), centimetri(p[1])])
            .collect();
        if casa.portici.is_empty() {
            // i portici contano i lati per numero: lì i punti non si toccano
            punti.dedup();
            if punti.len() > 1 && punti.first() == punti.last() {
                punti.pop();
            }
        }
        if punti.len() < 3 {
            scartati += 1;
            continue;
        }
        let n = punti.len() as f64;
        let cx = punti.iter().map(|p| p[0] as f64).sum::<f64>() / n / 100.0;
        let cz = punti.iter().map(|p| p[1] as f64).sum::<f64>() / n / 100.0;
        let tassello = IdTassello::che_contiene(cx, cz);
        let (ax, az) = tassello.angolo();
        let (ax, az) = (centimetri(ax), centimetri(az));
        // due contorni identici (doppioni nei dati) hanno nomi diversi
        let nome = nome_stabile(&punti);
        let volte = nomi.entry(nome).or_insert(0);
        let id = nome ^ volte.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        *volte += 1;
        tasselli.entry(tassello).or_default().push(Edificio {
            id,
            contorno: punti
                .iter()
                .map(|p| [(p[0] - ax) as i32, (p[1] - az) as i32])
                .collect(),
            base: casa.base,
            cima: casa.cima,
            alzata: casa.alzata,
            colore_tetto: casa.colore_tetto,
            tegole: casa.tegole,
            genere: casa.genere,
            stile: casa.stile,
            forma_tetto: casa.forma_tetto,
            tinta: casa.tinta,
            portico: !casa.portici.is_empty(),
            portici: casa.portici,
            misurato: casa.misurato,
            colmo_traverso: casa.colmo_traverso,
            punta: casa.punta,
            solo_urti: casa.solo_urti,
        });
    }
    Ok((tasselli, scartati))
}

pub fn alberi(percorso: &Path) -> Result<BTreeMap<IdTassello, Vec<Albero>>> {
    let elenco: Vec<(f64, f64, u8)> = leggi_json(percorso)?;
    let mut tasselli: BTreeMap<IdTassello, Vec<Albero>> = BTreeMap::new();
    for (x, z, tipo) in elenco {
        let tassello = IdTassello::che_contiene(x, z);
        let (ax, az) = tassello.angolo();
        tasselli.entry(tassello).or_default().push(Albero {
            x: centimetri(x - ax) as i32,
            z: centimetri(z - az) as i32,
            tipo,
        });
    }
    Ok(tasselli)
}

pub fn leggi_json<T: serde::de::DeserializeOwned>(percorso: &Path) -> Result<T> {
    let byte =
        std::fs::read(percorso).with_context(|| format!("non leggo {}", percorso.display()))?;
    serde_json::from_slice(&byte)
        .with_context(|| format!("contenuto inatteso in {}", percorso.display()))
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn il_nome_non_dipende_dalla_regione_e_i_doppioni_si_distinguono() {
        let casa = r#"{"contorno":[[-3.1,2.0],[6.0,2.0],[6.0,9.0],[6.0,9.0]],"base":200,"cima":207,"alzata":0,"colore_tetto":0,
            "tegole":true,"genere":0,"stile":0,"forma_tetto":0,"tinta":3,"portici":[],"misurato":false,"colmo_traverso":false,
            "punta":0,"solo_urti":false}"#;
        let f = std::env::temp_dir().join(format!("sg_case_{}.json", std::process::id()));
        std::fs::write(&f, format!("[{casa},{casa}]")).unwrap();
        let (t, scartati) = edifici(&f).unwrap();
        std::fs::remove_file(&f).unwrap();
        assert_eq!(scartati, 0);
        let case = &t[&IdTassello::new(0, 0)];
        assert_eq!(case.len(), 2);
        assert_eq!(case[0].contorno, vec![[-310, 200], [600, 200], [600, 900]]);
        assert_ne!(case[0].id, case[1].id);
        assert_eq!(
            case[0].id,
            nome_stabile(&[[-310, 200], [600, 200], [600, 900]])
        );
    }
}
