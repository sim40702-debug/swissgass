//! Da dati della regione + file intermedi di `estrai.mjs` a un pacchetto `.sgr`.

use crate::acque::{lago_grande, scava_fondali};
use crate::asfalto;
use crate::colore::pulisci_mosaico;
use crate::costruzioni::{alberi, edifici, leggi_json};
use crate::foto::Mosaico;
use crate::griglia::{Griglia, leggi_f32, nel_cuore, tasselli_in};
use crate::lontano;
use crate::suolo::{Bosco, Suolo};
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use sg_dati::formato::{PASSO_QUOTE, Regione, Tassello};
use sg_dati::pacchetto::scrivi;
use std::path::Path;
use std::time::Instant;

fn leggi_bosco(dati: &Path, area: [f64; 4]) -> Result<Option<Bosco>> {
    let info: serde_json::Value = leggi_json(&dati.join("terreno.json"))?;
    let numero = |nome: &str| {
        info.get(nome)
            .and_then(serde_json::Value::as_f64)
            .with_context(|| format!("in terreno.json manca {nome}"))
    };
    let (colonne, righe) = (numero("colonne")? as usize, numero("righe")? as usize);
    let percorso = dati.join("bosco.bin");
    if !percorso.exists() {
        return Ok(None);
    }
    let valori = std::fs::read(&percorso)?;
    ensure!(
        valori.len() == colonne * righe,
        "bosco.bin non ha la forma del terreno"
    );
    Ok(Some(Bosco {
        colonne,
        righe,
        passo: numero("passo_m")?,
        x0: area[0],
        z0: area[2],
        valori,
    }))
}

pub fn converti(dati: &Path, intermedi: &Path, uscita: &Path, svelto: bool) -> Result<()> {
    let inizio = Instant::now();
    let dico = |testo: String| println!("{:6.1} s  {testo}", inizio.elapsed().as_secs_f64());

    let mut regione: Regione = leggi_json(&intermedi.join("regione.json"))?;
    let area = regione.area;
    let colonne = ((area[1] - area[0]) / PASSO_QUOTE).round() as usize + 1;
    let righe = ((area[3] - area[2]) / PASSO_QUOTE).round() as usize + 1;
    let griglia = |nome: &str| {
        Griglia::da_metri(
            colonne,
            righe,
            area[0],
            area[2],
            &leggi_f32(&intermedi.join(nome))?,
        )
    };
    let vere = griglia("quote_vere.bin")?;
    let mut terreno = griglia("quote.bin")?;
    dico(format!(
        "{}: terreno di {colonne} x {righe} punti",
        regione.id
    ));

    // --- acque ---
    let laghi = lago_grande(&vere, regione.livello_lago);
    dico(format!("lago principale: {} contorni", laghi.len()));
    regione.specchi.splice(0..0, laghi);
    let (acqua, scavati) = scava_fondali(&mut terreno, &regione);
    dico(format!("fondali: {scavati} punti abbassati"));

    // --- il terreno non deve mai coprire l'asfalto ---
    let prima = asfalto::controlla(&terreno, &regione);
    let toccati = asfalto::correggi(&mut terreno, &regione);
    let dopo = asfalto::controlla(&terreno, &regione);
    dico(format!(
        "terreno sotto l'asfalto: su {} campioni {} spuntavano (al massimo {:.2} m), corretti {toccati} punti, ora {}",
        prima.campioni, prima.sopra, prima.peggio, dopo.sopra
    ));

    let (coperti, tutti) = asfalto::binari_coperti(&terreno, &regione);
    let toccati = asfalto::libera_binari(&mut terreno, &vere, &regione);
    dico(format!(
        "binari: {coperti} campioni su {tutti} erano sotto terra, corretti {toccati} punti, ora {}",
        asfalto::binari_coperti(&terreno, &regione).0
    ));

    // --- maschere, edifici, alberi, foto ---
    let suolo = Suolo::calcola(&vere, &terreno, &regione, leggi_bosco(dati, area)?.as_ref());
    drop(vere);
    let (mut case, scartate) = edifici(&intermedi.join("edifici.json"))?;
    let mut piante = alberi(&intermedi.join("alberi.json"))?;
    dico(format!(
        "{} edifici ({scartate} scartati perché senza forma), {} alberi singoli",
        case.values().map(Vec::len).sum::<usize>(),
        piante.values().map(Vec::len).sum::<usize>()
    ));
    let mut foto = Mosaico::leggi(&dati.join("foto"), area)?;
    if let Some(f) = &mut foto {
        pulisci_mosaico(f, &suolo, &acqua);
    }
    dico("foto aeree lette e ripulite dalle ombre".into());
    regione.lontano = lontano::calcola(&terreno, &acqua, &suolo, foto.as_ref());
    drop(acqua);

    let elenco = tasselli_in(area);
    let pezzi: Vec<_> = elenco
        .into_iter()
        .map(|id| {
            (
                id,
                case.remove(&id).unwrap_or_default(),
                piante.remove(&id).unwrap_or_default(),
            )
        })
        .collect();
    let fuori: usize =
        case.values().map(Vec::len).sum::<usize>() + piante.values().map(Vec::len).sum::<usize>();
    if fuori > 0 {
        dico(format!(
            "{fuori} tra edifici e alberi stanno oltre il bordo della regione: tolti"
        ));
    }
    let tasselli = pezzi
        .into_par_iter()
        .map(|(id, edifici, alberi)| {
            let (bosco, uso, fori) = suolo.tassello(id);
            let t = Tassello {
                quote: terreno
                    .tassello(id)
                    .with_context(|| format!("tassello {id:?}"))?,
                foto_bc1: foto
                    .as_ref()
                    .map(|f| f.tassello(id, svelto))
                    .unwrap_or_default(),
                bosco,
                uso,
                edifici,
                alberi,
                fori,
            };
            Ok((id, nel_cuore(id, regione.cuore), t))
        })
        .collect::<Result<Vec<_>>>()?;
    dico(format!("{} tasselli pronti", tasselli.len()));
    let byte = scrivi(uscita, &regione, &tasselli)?;
    dico(format!(
        "scritto {} ({:.1} MB)",
        uscita.display(),
        byte as f64 / 1e6
    ));
    Ok(())
}
