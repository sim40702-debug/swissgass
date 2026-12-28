//! Pacchetti più leggeri: meno tasselli di margine, stessi blocchi.
//!
//! - `snello`: il cuore e un bordo attorno. Per l'installatore.
//! - `scarico`: in più, il margine che non è nel cuore di nessun'altra regione (oltre il confine del cantone nessuno lo
//!   avrebbe). Il resto del margine lo portano le vicine: non si scarica due volte.
//!
//! Il bordo da 1 km resta sempre: con una sola regione sul disco il cuore non finisce sull'orlo di un buco, e oltre c'è il
//! terreno a maglia larga (`Regione::lontano`), che copre comunque tutta l'area.

use crate::costruzioni::leggi_json;
use anyhow::{Context, Result, ensure};
use sg_dati::coord::{IdTassello, LATO_TASSELLO, da_lv95};
use sg_dati::pacchetto::Pacchetto;
use sg_dati::scarico::Manifesto;
use std::path::Path;

/// Bordo attorno al cuore, in metri.
pub const BORDO: f64 = 1000.0;

#[derive(serde::Deserialize)]
struct Voce {
    cuore: [f64; 4],
}
#[derive(serde::Deserialize)]
struct Elenco {
    regioni: Vec<Voce>,
}

/// I cuori di tutte le regioni del cantone (`cantone/regioni.json`), nelle coordinate del gioco.
fn cuori(elenco: &Path) -> Result<Vec<[f64; 4]>> {
    let e: Elenco = leggi_json(elenco)?;
    ensure!(!e.regioni.is_empty(), "{} non ha regioni", elenco.display());
    Ok(e.regioni
        .iter()
        .map(|r| {
            let ((x0, z1), (x1, z0)) = (
                da_lv95(r.cuore[0], r.cuore[2]),
                da_lv95(r.cuore[1], r.cuore[3]),
            );
            [x0, x1, z0, z1]
        })
        .collect())
}

/// Quanto un tassello sta fuori da un rettangolo (0 = dentro).
fn fuori(id: IdTassello, r: &[f64; 4]) -> f64 {
    let (x, z) = id.angolo();
    let d = |v: f64, a: f64, b: f64| (a - v).max(v + LATO_TASSELLO - b).max(0.0);
    d(x, r[0], r[1]).max(d(z, r[2], r[3]))
}

/// `elenco`: se c'è, si tiene anche il margine che non è di nessuno.
pub fn riduci(entrata: &Path, uscita: &Path, bordo: f64, elenco: Option<&Path>) -> Result<()> {
    ensure!(
        entrata != uscita,
        "il pacchetto ridotto va scritto in un altro file"
    );
    let p = Pacchetto::apri(entrata)?;
    let cuore = p.regione()?.cuore;
    let altri = elenco.map(cuori).transpose()?;
    let prima = p.voci().count();
    let byte = p
        .riduci(uscita, |v| {
            v.cuore
                || fuori(v.id, &cuore) <= bordo
                || altri
                    .as_ref()
                    .is_some_and(|c| c.iter().all(|c| fuori(v.id, c) > 0.0))
        })
        .with_context(|| format!("scrivo {}", uscita.display()))?;
    let dopo = Pacchetto::apri(uscita)?;
    println!(
        "{}: {} tasselli su {prima}, {:.1} MB invece di {:.1}",
        uscita.display(),
        dopo.voci().count(),
        byte as f64 / 1e6,
        std::fs::metadata(entrata)?.len() as f64 / 1e6
    );
    Ok(())
}

/// Scrive l'elenco dei file da scaricare: nome, dimensione, impronta, versione del formato.
pub fn manifesto(cartella: &Path, uscita: &Path) -> Result<()> {
    let mut file: Vec<_> = std::fs::read_dir(cartella)?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sgr" || e == "sgo"))
        .collect();
    file.sort();
    let file = file
        .iter()
        .map(|f| Manifesto::voce_di(f))
        .collect::<Result<_, _>>()?;
    std::fs::write(uscita, serde_json::to_string_pretty(&Manifesto { file })?)?;
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn quanto_sta_fuori_un_tassello() {
        let r = [0.0, 1000.0, 0.0, 1000.0];
        assert_eq!(fuori(IdTassello::new(1, 1), &r), 0.0);
        assert_eq!(fuori(IdTassello::new(2, 0), &r), 500.0);
        assert_eq!(fuori(IdTassello::new(-2, 0), &r), 1000.0);
        assert_eq!(fuori(IdTassello::new(-1, 4), &r), 1500.0);
    }
}
