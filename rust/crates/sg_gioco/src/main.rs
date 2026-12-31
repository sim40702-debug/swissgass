//! Swissgass.
//!
//! ```text
//! swissgass                                   gioca
//! swissgass --benchmark                       giro di Locarno misurato, poi si chiude
//! swissgass --misura                          quanto costa ogni effetto su questa scheda video, poi si chiude
//! swissgass --foto CARTELLA [ID,ID…] [--misura 960x540] [--scala 0.67] [--attesa 24]
//!                 [--profilo bassa|media|ultra_portatile|alta|ultra] [--senza effetto,effetto] [--veicolo driftgt]
//!                 [--strumenti] [--obiettivo FOCALE,F,DISTANZA]   (per esempio 85,1.8,0: fuoco automatico)
//!                 [--pagina garage|foto] [--tinte telaio=blu,cerchi=oro]
//!                 [--vita 0-1]
//! swissgass --schermate CARTELLA [NOME,NOME…] [--misura 1920x1080] [--sfondo FILE.png]
//!                                             fotografa menu, mappe e strumenti senza caricare il mondo 3D
//! swissgass --interfaccia                     menu e mappe in una finestra, senza il mondo 3D (sviluppo)
//! ```
// su Windows niente finestra nera del terminale accanto al gioco
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use anyhow::Context;
use bevy::math::UVec2;
use sg_dati::impostazioni::{Effetto, Impostazioni, Profilo};
use sg_gioco::{app, benchmark::Tipo, scatti::Opzioni};
use std::path::PathBuf;

/// Il mondo si costruisce e si libera di continuo, in tanti fili: quello di serie di Windows e di Linux si tiene la memoria
/// liberata (più di un gigabyte dopo pochi minuti), questo la restituisce ed è più svelto.
#[global_allocator]
static MEMORIA: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> anyhow::Result<()> {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let dopo = |nome: &str| {
        arg.iter()
            .position(|a| a == nome)
            .and_then(|i| arg.get(i + 1))
            .cloned()
    };
    let misura = |normale: &str| -> anyhow::Result<UVec2> {
        let m = dopo("--misura").unwrap_or_else(|| normale.into());
        let (l, a) = m.split_once('x').context("misura: LARGHEZZAxALTEZZA")?;
        Ok(UVec2::new(l.parse()?, a.parse()?))
    };
    // nomi separati da virgole dopo la cartella; niente = tutti
    let quali = |opzione: &str| -> Vec<String> {
        arg.iter()
            .position(|a| a == opzione)
            .and_then(|i| arg.get(i + 2))
            .filter(|q| !q.starts_with("--"))
            .map(|q| q.split(',').map(str::to_string).collect())
            .unwrap_or_default()
    };
    if let Some(cartella) = dopo("--schermate") {
        return sg_gioco::schermate::fotografa(sg_gioco::schermate::Opzioni {
            cartella: cartella.into(),
            quali: quali("--schermate"),
            misura: misura("1920x1080")?,
            sfondo: dopo("--sfondo").map(PathBuf::from),
        });
    }
    if let Some(cartella) = dopo("--foto") {
        let mut scelte = Impostazioni::default();
        scelte.grafica.profilo = match dopo("--profilo") {
            Some(p) => {
                Some(Profilo::da_chiave(&p).with_context(|| format!("profilo sconosciuto: {p}"))?)
            }
            None => Some(Profilo::Alta),
        };
        if let Some(v) = dopo("--veicolo") {
            scelte.partita.veicolo = v;
        }
        for t in dopo("--tinte").iter().flat_map(|e| e.split(',')) {
            let (parte, tinta) = t
                .split_once('=')
                .context("tinte: PARTE=TINTA,PARTE=TINTA")?;
            let v = scelte.partita.veicolo.clone();
            sg_ui::colori::scegli(&mut scelte, &v, parte, tinta);
        }
        for nome in dopo("--senza").iter().flat_map(|e| e.split(',')) {
            let e: Effetto = serde_json::from_value(nome.into())
                .with_context(|| format!("effetto sconosciuto: {nome}"))?;
            scelte.grafica.imposta(e, false);
        }
        return app::fotografa(Opzioni {
            inquadrature: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../tools/grafica/inquadrature.json"),
            quali: quali("--foto"),
            cartella: cartella.into(),
            misura: misura("960x540")?,
            scala: dopo("--scala").map_or(Ok(0.67), |s| s.parse())?,
            attesa: dopo("--attesa").map_or(Ok(24), |s| s.parse())?,
            scelte,
            vita: dopo("--vita").map(|v| v.parse()).transpose()?,
            obiettivo: dopo("--obiettivo")
                .map(|o| -> anyhow::Result<[f32; 3]> {
                    let v = o
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<Vec<f32>, _>>()?;
                    v.try_into()
                        .map_err(|_| anyhow::anyhow!("obiettivo: FOCALE,F,DISTANZA"))
                })
                .transpose()?,
            pagina: match dopo("--pagina").as_deref() {
                Some("garage") => Some(sg_ui::Pagina::Garage),
                Some("foto") => Some(sg_ui::Pagina::Foto),
                Some(p) => anyhow::bail!("pagina: garage o foto, non {p}"),
                None => None,
            },
            strumenti: arg.iter().any(|a| a == "--strumenti"),
        });
    }
    if arg.iter().any(|a| a == "--interfaccia") {
        sg_gioco::schermate::a_mano();
        return Ok(());
    }
    let prova = if arg.iter().any(|a| a == "--benchmark") {
        Some(Tipo::Percorso)
    } else {
        arg.iter().any(|a| a == "--misura").then_some(Tipo::Misura)
    };
    app::gioca(prova);
    Ok(())
}
