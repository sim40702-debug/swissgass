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

#[cfg(test)]
mod prove {
    use super::*;
    use std::path::PathBuf;

    /// Una regione finta di 2 x 2 km con una strada, un binario, una casa, un albero, un lago e una foto.
    fn ingressi(nome: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("sg_converti_{nome}_{}", std::process::id()));
        let (dati, foto) = (c.join("dati"), c.join("dati/foto"));
        std::fs::create_dir_all(&foto).unwrap();
        std::fs::create_dir_all(c.join("int")).unwrap();
        let n = 501;
        let quote: Vec<u8> = (0..n * n)
            .flat_map(|i| {
                let (x, z) = ((i % n) as f32 * 4.0, (i / n) as f32 * 4.0);
                let y = (190.0 + z * 0.1 + (x * 0.01).sin() * 3.0).max(193.4);
                y.to_le_bytes()
            })
            .collect();
        std::fs::write(c.join("int/quote.bin"), &quote).unwrap();
        std::fs::write(c.join("int/quote_vere.bin"), &quote).unwrap();
        std::fs::write(
            dati.join("terreno.json"),
            r#"{"colonne":101,"righe":101,"passo_m":20.0}"#,
        )
        .unwrap();
        let bosco: Vec<u8> = (0..101 * 101).map(|i| u8::from(i % 101 > 60)).collect();
        std::fs::write(dati.join("bosco.bin"), bosco).unwrap();
        image::RgbImage::from_fn(1000, 1000, |x, y| {
            image::Rgb([
                60 + (x % 37) as u8,
                90 + (y % 23) as u8,
                50 + ((x * y) % 19) as u8,
            ])
        })
        .save(foto.join("foto_x0_y0.jpg"))
        .unwrap();
        let strada = r#"{"nome":"Via di prova","tipo":"residential","punti":[[100.5,290.0,1000.0],[900.0,290.0,1004.0]],
            "larghezza":6.0,"larghezze":[],"ponte":false,"galleria":false,"rotonda":false,"volta":0,"corsie":2,"senso_unico":0,
            "frecce_avanti":"","frecce_indietro":"","superficie":"asfalto","sterrata":false,"acciottolata":false,"marciapiede":0,
            "paravalanghe":false,"strada_di_valle":false,"riempimento":false,"grado":0,"senza_righe":false,"corsie_avanti":0,
            "corsie_indietro":0,"lati_chiusi":[],"cuciture":[],"sotto_piazza":false,"coperti":[]}"#;
        let regione = format!(
            r#"{{"id":"R_PROVA","cuore":[500,1500,500,1500],"area":[0,2000,0,2000],"livello_lago":193.3,"strade":[{strada}],
            "pedonali":[],"incroci":[],"barriere":[],"piazze":[],"dettaglio_locarno":false,"specchi":[],"fiumi":[],"dighe":[],
            "ferrovie":[{{"nome":"","tipo":"rail","ponte":false,"galleria":false,"punti":[[50,291,1050],[800,291,1050]],
            "nella_stazione":false}}],"funivie":[],"localita":[],"aree":[],"zone":[],"arredo":{{"semafori":[],"stop":[],
            "precedenze":[],"lampioni":[],"strisce":[],"panchine":[],"cestini":[],"fontane":[],"dissuasori":[]}},"portici":[],
            "nodi_incrocio":[],"perimetro_locarno":[],"sfuma_locarno":0,"stazione":null,"fonti":[],
            "urbano":{{"x0":0,"z0":0,"colonne":1,"righe":1,"densita":[0],"genere":[0]}}}}"#
        );
        std::fs::write(c.join("int/regione.json"), regione).unwrap();
        std::fs::write(
            c.join("int/edifici.json"),
            r#"[{"contorno":[[700,1200],[712,1200],[712,1210],[700,1210]],"base":300,"cima":309,"alzata":0,"colore_tetto":0,
            "tegole":true,"genere":0,"stile":0,"forma_tetto":1,"tinta":2,"portici":[],"misurato":false,"colmo_traverso":false,
            "punta":0,"solo_urti":false}]"#,
        )
        .unwrap();
        std::fs::write(c.join("int/alberi.json"), "[[1203.4,1300.2,1]]").unwrap();
        c
    }

    #[test]
    fn stessi_ingressi_stesso_file_e_la_verifica_passa() {
        let c = ingressi("uguale");
        let (a, b) = (c.join("a.sgr"), c.join("b.sgr"));
        for uscita in [&a, &b] {
            converti(&c.join("dati"), &c.join("int"), uscita, true).unwrap();
        }
        assert!(std::fs::read(&a).unwrap() == std::fs::read(&b).unwrap());
        assert!(crate::controlli::verifica(&a).unwrap());
        let (regione, tasselli) = crate::controlli::apri_tutto(&a).unwrap();
        assert_eq!(tasselli.len(), 16);
        assert_eq!(regione.specchi.len(), 1, "il lago si trova da solo");
        assert_eq!(tasselli.iter().map(|t| t.2.edifici.len()).sum::<usize>(), 1);
        assert!(tasselli.iter().all(|t| !t.2.foto_bc1.is_empty()));
        // un pacchetto con una strada sotto terra non passa
        let mut rotta = regione.clone();
        for p in &mut rotta.strade[0].punti {
            p[1] -= 30.0;
        }
        scrivi(&b, &rotta, &tasselli).unwrap();
        assert!(!crate::controlli::verifica(&b).unwrap());
        std::fs::remove_dir_all(&c).unwrap();
    }
}
