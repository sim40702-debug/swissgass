//! Le impostazioni della versione di prima (fino alla 0.18), anche quando il gioco si chiamava «MOTO RACING WORLD».
//!
//! Stavano nella memoria del browser di Electron: una cartella LevelDB. Qui c'è solo quello che serve per leggerla (il registro
//! e le tabelle); non si scrive né si cancella niente. Se qualcosa non si capisce si salta: al massimo si riparte da zero.

use crate::impostazioni::{Effetto, Impostazioni, Profilo};
use std::collections::BTreeMap;
use std::path::Path;

/// Nomi della cartella dei dati, dal più recente.
const NOMI: [&str; 5] = [
    "Swissgass",
    "swissgass",
    "MOTO RACING WORLD - Anteprima Ticino",
    "MRW Anteprima Ticino",
    "moto-racing-world-anteprima-ticino",
];

/// Cerca le impostazioni di prima tra i dati dei programmi (`base`: AppData, Application Support o .config).
pub fn importa(base: &Path) -> Option<Impostazioni> {
    da_pagina(base, "app://gioco")
}

fn da_pagina(base: &Path, pagina: &str) -> Option<Impostazioni> {
    NOMI.iter().find_map(|n| {
        let v = memoria(&base.join(n).join("Local Storage").join("leveldb"), pagina);
        (!v.is_empty()).then(|| traduci(&v))
    })
}

/// Dalle voci della versione di prima a quelle di adesso. Ciò che manca resta com'è di solito.
fn traduci(v: &BTreeMap<String, String>) -> Impostazioni {
    let mut i = Impostazioni::default();
    let di = |k: &str| v.get(k).map(String::as_str);
    let json = |k: &str| -> serde_json::Value {
        di(k)
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or_default()
    };
    i.grafica.profilo = di("mrw-qualita").and_then(|q| match q {
        "bassa" => Some(Profilo::Bassa),
        "media" => Some(Profilo::Media),
        "alta" => Some(Profilo::Alta),
        "ultra" => Some(Profilo::Ultra),
        _ => None,
    });
    if json("mrw-preferenze")["nuvole"] == false {
        i.grafica.imposta(Effetto::Nuvole, false);
    }
    let effetti = json("mrw-effetti");
    for (k, e) in [
        ("riflessi", Effetto::Riflessi),
        ("bagliore", Effetto::Bagliore),
        ("volumetrica", Effetto::Foschia),
        ("ao", Effetto::Occlusione),
        ("grana", Effetto::Grana),
    ] {
        // solo quelli spenti: gli accesi seguono il profilo
        if effetti[k] == false {
            i.grafica.imposta(e, false);
        }
    }
    i.suono.muto = di("mrw-suono") == Some("no");
    let p = &mut i.partita;
    if let Some(m) = di("mrw-moto") {
        p.veicolo = m.into();
    }
    let partenza = json("mrw-partenza");
    if let (Some(e), Some(n)) = (partenza["est"].as_f64(), partenza["nord"].as_f64()) {
        p.partenza = Some([e, n]);
        p.nome_partenza = partenza["nome"].as_str().unwrap_or_default().into();
    }
    if let Some(o) = di("mrw-ora")
        .and_then(|o| o.parse::<f32>().ok())
        .filter(|o| (0.0..24.0).contains(o))
    {
        p.ora = o;
    }
    if let Some(m) = di("mrw-meteo") {
        p.meteo = m.into();
    }
    let si = |t: &str| matches!(t, "1" | "si" | "true");
    if let Some(r) = di("mrw-meteo-realistico") {
        p.realistico = si(r);
    }
    p.ciclo = di("mrw-ciclo").is_some_and(si);
    p.mappa_impennate = di("mrw-mappa-impennate").is_some_and(si);
    let mini = json("mrw-minimappa");
    if let Some(r) = mini["ruota"].as_bool() {
        i.schermata.mappa_ruota = r;
    }
    if let Some(z) = mini["zoom"].as_u64() {
        i.schermata.mappa_zoom = z.min(4) as u8;
    }
    i
}

// ------------------------------------------------------------------------------------------------- LevelDB

/// Chiave → (numero dell'ultima scrittura, valore; `None` = cancellata).
type Voci = BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)>;

/// Le voci `mrw-…` salvate dal gioco.
fn memoria(cartella: &Path, pagina: &str) -> BTreeMap<String, String> {
    // "_", la pagina, zero, uno, nome della voce
    let inizio = format!("_{pagina}\0\x01");
    let mut tutte = Voci::new();
    for f in std::fs::read_dir(cartella).into_iter().flatten().flatten() {
        let p = f.path();
        let Ok(dati) = std::fs::read(&p) else {
            continue;
        };
        match p.extension().and_then(|e| e.to_str()) {
            Some("log") => registro(&dati, &mut tutte),
            Some("ldb" | "sst") => {
                tabella(&dati, &mut tutte);
            }
            _ => {}
        }
    }
    tutte
        .into_iter()
        .filter_map(|(k, (_, v))| {
            let k = k.strip_prefix(inizio.as_bytes())?;
            Some((String::from_utf8(k.to_vec()).ok()?, testo(&v?)?))
        })
        .filter(|(k, _)| k.starts_with("mrw-"))
        .collect()
}

/// Il primo byte dice come sono scritte le lettere: 1 = un byte l'una, 0 = due.
fn testo(v: &[u8]) -> Option<String> {
    match v.split_first()? {
        (1, r) => Some(r.iter().map(|b| char::from(*b)).collect()),
        (0, r) => {
            let due: Vec<u16> = r
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&due).ok()
        }
        _ => None,
    }
}

fn segna(tutte: &mut Voci, chiave: &[u8], numero: u64, valore: Option<&[u8]>) {
    if tutte.get(chiave).is_none_or(|v| v.0 <= numero) {
        tutte.insert(chiave.to_vec(), (numero, valore.map(<[u8]>::to_vec)));
    }
}

/// Numero a lunghezza variabile, togliendolo dall'inizio.
fn numero(d: &mut &[u8]) -> Option<usize> {
    let mut n = 0u64;
    for k in 0..10 {
        let (b, resto) = d.split_first()?;
        *d = resto;
        n |= u64::from(b & 127).checked_shl(7 * k)?;
        if b & 128 == 0 {
            return usize::try_from(n).ok();
        }
    }
    None
}

fn prendi<'a>(d: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, b) = d.split_at_checked(n)?;
    *d = b;
    Some(a)
}

fn u32_a(d: &[u8], i: usize) -> Option<usize> {
    let b = d.get(i..i + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn u64_di(b: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(b.try_into().ok()?))
}

/// Il registro delle ultime scritture: blocchi da 32 kB con pezzi interi (1) o spezzati (2, 3, 4).
fn registro(dati: &[u8], tutte: &mut Voci) {
    let mut intero = Vec::new();
    for blocco in dati.chunks(32 * 1024) {
        let mut d = blocco;
        while d.len() >= 7 {
            let lungo = usize::from(u16::from_le_bytes([d[4], d[5]]));
            let genere = d[6];
            d = &d[7..];
            let Some(pezzo) = prendi(&mut d, lungo) else {
                break;
            };
            match genere {
                1 | 2 => intero = pezzo.to_vec(),
                3 | 4 => intero.extend_from_slice(pezzo),
                _ => break,
            }
            if matches!(genere, 1 | 4) {
                scritture(&intero, tutte);
            }
        }
    }
}

/// Un gruppo di scritture: numero della prima, quante sono, poi chiavi e valori.
fn scritture(d: &[u8], tutte: &mut Voci) -> Option<()> {
    let mut n = u64_di(d.get(..8)?)?;
    let mut d = d.get(12..)?;
    while let Some((genere, resto)) = d.split_first() {
        d = resto;
        let l = numero(&mut d)?;
        let chiave = prendi(&mut d, l)?;
        let valore = if *genere == 1 {
            let l = numero(&mut d)?;
            Some(prendi(&mut d, l)?)
        } else {
            None
        };
        segna(tutte, chiave, n, valore);
        n += 1;
    }
    Some(())
}

/// Una tabella: in fondo c'è dove sta l'indice, l'indice dice dove stanno i blocchi.
fn tabella(dati: &[u8], tutte: &mut Voci) -> Option<()> {
    let mut piede = dati.get(dati.len().checked_sub(48)?..)?;
    if u64_di(&piede[40..])? != 0xdb47_7524_8b80_fb57 {
        return None;
    }
    let _ = (numero(&mut piede)?, numero(&mut piede)?);
    let indice = blocco(dati, numero(&mut piede)?, numero(&mut piede)?)?;
    for (_, dove) in voci_di(&indice)? {
        let mut d = &dove[..];
        let b = blocco(dati, numero(&mut d)?, numero(&mut d)?)?;
        for (k, v) in voci_di(&b)? {
            // in coda alla chiave: genere (1 byte) e numero (7)
            let (chiave, coda) = k.split_at_checked(k.len().checked_sub(8)?)?;
            let coda = u64_di(coda)?;
            segna(
                tutte,
                chiave,
                coda >> 8,
                (coda & 255 == 1).then_some(&v[..]),
            );
        }
    }
    Some(())
}

fn blocco(dati: &[u8], da: usize, lungo: usize) -> Option<Vec<u8>> {
    let fine = da.checked_add(lungo)?;
    let b = dati.get(da..fine)?;
    match dati.get(fine)? {
        0 => Some(b.to_vec()),
        1 => snappy(b),
        _ => None,
    }
}

/// Le voci di un blocco: ogni chiave dice quante lettere ha in comune con quella prima.
fn voci_di(b: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let salti = u32_a(b, b.len().checked_sub(4)?)?;
    let mut d = b.get(..b.len().checked_sub(4 * (salti + 1))?)?;
    let mut prima: Vec<u8> = Vec::new();
    let mut v = Vec::new();
    while !d.is_empty() {
        let (uguali, nuove, valore) = (numero(&mut d)?, numero(&mut d)?, numero(&mut d)?);
        prima.truncate(uguali);
        prima.extend_from_slice(prendi(&mut d, nuove)?);
        v.push((prima.clone(), prendi(&mut d, valore)?.to_vec()));
    }
    Some(v)
}

/// Il formato compresso di LevelDB: pezzi nuovi e copie di quello che c'è già.
fn snappy(mut d: &[u8]) -> Option<Vec<u8>> {
    let tutto = numero(&mut d)?;
    if tutto > 64_000_000 {
        return None;
    }
    let mut v: Vec<u8> = Vec::with_capacity(tutto);
    while v.len() < tutto {
        let (t, resto) = d.split_first()?;
        d = resto;
        let t = usize::from(*t);
        let piccolo = |b: &[u8]| b.iter().rev().fold(0usize, |n, x| n << 8 | usize::from(*x));
        let (lungo, indietro) = match t & 3 {
            0 => {
                let mut l = t >> 2;
                if l >= 60 {
                    l = piccolo(prendi(&mut d, l - 59)?);
                }
                v.extend_from_slice(prendi(&mut d, l + 1)?);
                continue;
            }
            1 => (
                (t >> 2 & 7) + 4,
                (t >> 5) << 8 | piccolo(prendi(&mut d, 1)?),
            ),
            2 => ((t >> 2) + 1, piccolo(prendi(&mut d, 2)?)),
            _ => ((t >> 2) + 1, piccolo(prendi(&mut d, 4)?)),
        };
        let da = v.len().checked_sub(indietro).filter(|_| indietro > 0)?;
        for k in 0..lungo {
            v.push(v[da + k]);
        }
    }
    Some(v)
}

#[cfg(test)]
mod prove {
    use super::*;

    /// Una memoria vera, scritta da Chromium (vedi `prove/vecchia/LEGGIMI.txt`).
    fn vera() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("prove/vecchia")
    }

    #[test]
    fn legge_una_memoria_vera() {
        let i = da_pagina(&vera(), "http://localhost:8123").expect("le impostazioni di prima");
        assert_eq!(
            i.grafica.profilo,
            Some(Profilo::Alta),
            "l'ultima scelta, non la prima"
        );
        assert!(!i.grafica.acceso(Effetto::Nuvole) && !i.grafica.acceso(Effetto::Riflessi));
        assert!(i.grafica.acceso(Effetto::Bagliore));
        assert!(i.suono.muto);
        let p = &i.partita;
        assert_eq!(p.veicolo, "naked890");
        assert_eq!(p.partenza, Some([2_704_804.0, 1_114_018.0]));
        assert_eq!(p.nome_partenza, "Città Vecchia → Castello");
        assert_eq!((p.ora, p.meteo.as_str()), (18.4, "nebbia"));
        assert!(p.ciclo && p.mappa_impennate && !p.realistico);
        assert_eq!(
            (i.schermata.mappa_zoom, i.schermata.mappa_ruota),
            (3, false)
        );
    }

    #[test]
    fn dati_rotti_o_mancanti_non_fanno_danni() {
        assert!(importa(Path::new("/questa/non/esiste")).is_none());
        let c = std::env::temp_dir().join(format!("sg_vecchio_{}", std::process::id()));
        let dentro = |n: &str| c.join(n).join("Local Storage/leveldb");
        std::fs::create_dir_all(dentro("Swissgass")).unwrap();
        assert!(importa(&c).is_none(), "cartella vuota");
        // ogni taglio di file veri: mai un errore fatale
        for f in std::fs::read_dir(vera().join(NOMI[2]).join("Local Storage/leveldb")).unwrap() {
            let f = f.unwrap();
            let d = std::fs::read(f.path()).unwrap();
            for n in (0..d.len()).step_by(13) {
                let mut t = Voci::new();
                registro(&d[..n], &mut t);
                tabella(&d[..n], &mut t);
                let mut storto = d.clone();
                storto[n] ^= 0x5a;
                registro(&storto, &mut t);
                tabella(&storto, &mut t);
            }
        }
        std::fs::remove_dir_all(c).unwrap();
    }
}
