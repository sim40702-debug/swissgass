//! Prepara i dati del mondo per la versione Rust. Vedi `docs/DATI.md`.

mod acque;
mod asfalto;
mod colore;
mod controlli;
mod converti;
mod costruzioni;
mod forme;
mod foto;
mod griglia;
mod immagine;
mod lontano;
mod orizzonte;
mod riduci;
mod suolo;
mod unisci;

use anyhow::Result;
use std::path::Path;
use std::process::ExitCode;

const USO: &str = "\
Uso:
  sg_converti converti <dati regione> <intermedi di estrai.mjs> <uscita.sgr> [svelto]
  sg_converti verifica <file.sgr>...
  sg_converti unisci <cartella con i .sgr>          sfuma le quote ai confini tra regioni vicine
  sg_converti cuciture <cartella con i .sgr>        le controlla soltanto
  sg_converti snello <file.sgr> <uscita.sgr>        solo il cuore e 1 km attorno (installatore)
  sg_converti scarico <file.sgr> <uscita.sgr> <cantone/regioni.json>   senza il margine che portano le vicine
  sg_converti manifesto <cartella con i .sgr> <uscita.json>   elenco per lo scaricamento
  sg_converti orizzonte <cartella cantone> <uscita.sgo> [cartella con i .sgr, per i colori delle foto]
  sg_converti immagine <file.sgr> <foto|quote|uso|bosco|lontano> <x min> <z min> <lato in metri> <uscita.ppm>";

fn esegui(argomenti: &[&str]) -> Result<bool> {
    match argomenti {
        ["converti", dati, intermedi, uscita, opzioni @ ..]
            if matches!(opzioni, [] | ["svelto"]) =>
        {
            let svelto = !opzioni.is_empty();
            converti::converti(
                Path::new(dati),
                Path::new(intermedi),
                Path::new(uscita),
                svelto,
            )?;
            Ok(true)
        }
        ["verifica", file @ ..] if !file.is_empty() => {
            let mut bene = true;
            for f in file {
                bene &= controlli::verifica(Path::new(f))?;
            }
            Ok(bene)
        }
        ["unisci", cartella] => unisci::unisci(Path::new(cartella), false),
        ["cuciture", cartella] => unisci::unisci(Path::new(cartella), true),
        ["snello", entrata, uscita] => {
            riduci::riduci(Path::new(entrata), Path::new(uscita), riduci::BORDO, None)?;
            Ok(true)
        }
        ["scarico", entrata, uscita, elenco] => {
            riduci::riduci(
                Path::new(entrata),
                Path::new(uscita),
                riduci::BORDO,
                Some(Path::new(elenco)),
            )?;
            Ok(true)
        }
        ["manifesto", cartella, uscita] => {
            riduci::manifesto(Path::new(cartella), Path::new(uscita))?;
            Ok(true)
        }
        ["orizzonte", cantone, uscita] => {
            orizzonte::crea(Path::new(cantone), Path::new(uscita), None)?;
            Ok(true)
        }
        ["orizzonte", cantone, uscita, pacchetti] => {
            orizzonte::crea(
                Path::new(cantone),
                Path::new(uscita),
                Some(Path::new(pacchetti)),
            )?;
            Ok(true)
        }
        ["immagine", file, cosa, x, z, lato, uscita] => {
            let riquadro = [x.parse()?, z.parse()?, lato.parse()?];
            immagine::salva(Path::new(file), cosa, riquadro, Path::new(uscita))?;
            Ok(true)
        }
        _ => anyhow::bail!("{USO}"),
    }
}

fn main() -> ExitCode {
    let argomenti: Vec<String> = std::env::args().skip(1).collect();
    let argomenti: Vec<&str> = argomenti.iter().map(String::as_str).collect();
    match esegui(&argomenti) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("Errore: {e:#}");
            ExitCode::from(2)
        }
    }
}
