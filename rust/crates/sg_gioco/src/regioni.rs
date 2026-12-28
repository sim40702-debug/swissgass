//! Scaricare le regioni che mancano, dalla mappa del Ticino. L'elenco e i file stanno in una pre-release di dati; finché non
//! è pubblicata lo si dice e si gioca con quello che c'è. Tutto in thread a parte: controllare un file vuol dire rileggerlo.

use crate::aggiornamenti::{PROGETTO, leggi};
use bevy::prelude::*;
use sg_dati::formato::VERSIONE_FORMATO;
use sg_dati::scarico::{self, ErroreScarico, Manifesto, Voce};
use sg_mondo::Magazzino;
use sg_ui::{Avvisi, Regioni, Richiesta, StatoRegione};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

/// Cartella dei dati sul sito; il numero è quello del formato: un gioco vecchio non trova dati che non sa leggere.
fn sito() -> String {
    format!("https://github.com/{PROGETTO}/releases/download/swissgass-rs-dati-v{VERSIONE_FORMATO}")
}

/// Le regioni scaricate stanno nella cartella personale, mai nel programma: un aggiornamento non le cancella.
pub fn cartella() -> PathBuf {
    sg_dati::impostazioni::cartella().join("regioni")
}

enum Notizia {
    /// L'elenco, e per ogni regione se è già tutta sul disco o cominciata.
    Elenco(Result<Vec<(Voce, StatoRegione)>, String>),
    Avanza(String, u8),
    Finita(String, Result<(), ErroreScarico>),
}

#[derive(Resource)]
struct Lavori {
    manda: Sender<Notizia>,
    arriva: Mutex<Receiver<Notizia>>,
    chiesto: bool,
    voci: BTreeMap<String, Voce>,
    /// Si scarica una regione alla volta: la bandiera la ferma.
    in_corso: Option<(String, Arc<AtomicBool>)>,
    fila: Vec<String>,
}

impl Default for Lavori {
    fn default() -> Self {
        let (manda, arriva) = channel();
        Self {
            manda,
            arriva: arriva.into(),
            chiesto: false,
            voci: BTreeMap::new(),
            in_corso: None,
            fila: Vec::new(),
        }
    }
}

fn id_di(v: &Voce) -> Option<String> {
    v.nome.strip_suffix(".sgr").map(String::from)
}

fn mega(byte: u64) -> u32 {
    (byte / 1_000_000) as u32
}

/// Com'è messa una regione sul disco.
fn sul_disco(v: &Voce, cartella: &Path) -> StatoRegione {
    if v.c_e(cartella) {
        return StatoRegione::Arrivata;
    }
    let cominciata = std::fs::read_dir(cartella)
        .into_iter()
        .flatten()
        .flatten()
        .any(|f| {
            let n = f.file_name();
            let n = n.to_string_lossy();
            n.starts_with(&format!("{}.", v.nome)) && n.ends_with(".scarico")
        });
    if cominciata {
        StatoRegione::Ferma(mega(v.byte))
    } else {
        StatoRegione::DaScaricare(mega(v.byte))
    }
}

/// Dal testo del manifesto alle regioni; quelle di un altro formato non si propongono.
fn elenco(testo: &str, cartella: &Path) -> Result<Vec<(Voce, StatoRegione)>, String> {
    let m = Manifesto::leggi(testo).map_err(|e| e.to_string())?;
    Ok(m.file
        .into_iter()
        .filter(|v| v.versione_formato == VERSIONE_FORMATO && v.nome.ends_with(".sgr"))
        .map(|v| {
            let s = sul_disco(&v, cartella);
            (v, s)
        })
        .collect())
}

impl Lavori {
    fn cerca(&self, mag: Magazzino) {
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let r = match leggi(&format!("{}/manifesto.json", sito())) {
                Ok((200, t)) => elenco(&t, &cartella()).inspect(|v| {
                    for (voce, _) in v.iter().filter(|v| v.1 == StatoRegione::Arrivata) {
                        if let Err(e) = mag.aggiungi(&cartella().join(&voce.nome)) {
                            warn!("{e}");
                        }
                    }
                }),
                Ok((404, _)) => Err(
                    "Le altre regioni non si possono ancora scaricare: i dati non sono pubblicati."
                        .into(),
                ),
                Ok((s, _)) => Err(format!(
                    "Il sito dei dati ha risposto con un errore ({s}). Riprova più tardi."
                )),
                Err(e) => Err(e),
            };
            let _ = manda.send(Notizia::Elenco(r));
        });
    }

    fn comincia(&mut self, mag: &Magazzino) {
        if self.in_corso.is_some() || self.fila.is_empty() {
            return;
        }
        let id = self.fila.remove(0);
        let Some(voce) = self.voci.get(&id).cloned() else {
            return;
        };
        let ferma = Arc::new(AtomicBool::new(false));
        self.in_corso = Some((id.clone(), ferma.clone()));
        let (manda, mag) = (self.manda.clone(), mag.clone());
        std::thread::spawn(move || {
            let mut prima = u8::MAX;
            let r = scarico::scarica(
                &sito(),
                &voce,
                &cartella(),
                &scarico::Opzioni::default(),
                |fatti, tutti| {
                    let n = (fatti * 100 / tutti.max(1)) as u8;
                    if n != prima {
                        prima = n;
                        let _ = manda.send(Notizia::Avanza(id.clone(), n));
                    }
                    !ferma.load(Ordering::Relaxed)
                },
            );
            // qui, non nel fotogramma: aprire un pacchetto vuol dire leggere il disco
            let r = r.and_then(|f| {
                mag.aggiungi(&f).map(|_| ()).map_err(|e| {
                    warn!("{e}");
                    ErroreScarico::Rovinato(voce.nome.clone())
                })
            });
            let _ = manda.send(Notizia::Finita(id, r));
        });
    }
}

fn gira(
    mut l: ResMut<Lavori>,
    mag: Option<Res<Magazzino>>,
    mut regioni: ResMut<Regioni>,
    mut richieste: MessageReader<Richiesta>,
    mut avvisi: ResMut<Avvisi>,
) {
    let Some(mag) = mag else { return };
    for r in richieste.read() {
        match r {
            Richiesta::ElencoRegioni if !l.chiesto => {
                l.chiesto = true;
                regioni.nota = "Guardo quali regioni si possono scaricare…".into();
                l.cerca(mag.clone());
            }
            Richiesta::ScaricaRegione(id) if l.voci.contains_key(id) => {
                let gia = l.fila.contains(id) || l.in_corso.as_ref().is_some_and(|c| c.0 == *id);
                if !gia {
                    l.fila.push(id.clone());
                    regioni.stati.insert(id.clone(), StatoRegione::InFila);
                }
            }
            Richiesta::FermaRegione(id) => {
                if let Some((_, ferma)) = l.in_corso.as_ref().filter(|c| c.0 == *id) {
                    ferma.store(true, Ordering::Relaxed);
                } else if l.fila.contains(id) {
                    l.fila.retain(|x| x != id);
                    let m = l.voci.get(id).map_or(0, |v| mega(v.byte));
                    regioni
                        .stati
                        .insert(id.clone(), StatoRegione::DaScaricare(m));
                }
            }
            _ => {}
        }
    }
    let notizie: Vec<_> = l
        .arriva
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .try_iter()
        .collect();
    for n in notizie {
        match n {
            Notizia::Elenco(Ok(v)) => {
                regioni.nota.clear();
                for (voce, stato) in v {
                    if let Some(id) = id_di(&voce) {
                        regioni.stati.insert(id.clone(), stato);
                        l.voci.insert(id, voce);
                    }
                }
            }
            Notizia::Elenco(Err(e)) => {
                info!("regioni: {e}");
                // riaprendo la mappa si riprova
                l.chiesto = false;
                regioni.nota = e;
            }
            Notizia::Avanza(id, n) => {
                regioni.stati.insert(id, StatoRegione::Scarico(n));
            }
            Notizia::Finita(id, r) => {
                l.in_corso = None;
                let m = l.voci.get(&id).map_or(0, |v| mega(v.byte));
                let stato = match r {
                    Ok(()) => {
                        info!("regione scaricata: {id}");
                        avvisi.di("Regione scaricata: puoi partire da lì");
                        StatoRegione::Arrivata
                    }
                    Err(ErroreScarico::Fermato) => StatoRegione::Ferma(m),
                    Err(e) => {
                        warn!("regione {id}: {e}");
                        StatoRegione::Errore(e.to_string())
                    }
                };
                regioni.stati.insert(id, stato);
            }
        }
    }
    l.comincia(&mag);
}

pub struct RegioniPlugin;

impl Plugin for RegioniPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lavori>()
            .init_resource::<Regioni>()
            .add_systems(Update, gira.in_set(crate::interfaccia::Ponte));
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn elenco_e_stato_sul_disco() {
        let c = std::env::temp_dir().join(format!("sg_regioni_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let fai = |n: &str| {
            let f = c.join(n);
            std::fs::write(&f, n).unwrap();
            let v = Manifesto::voce_di(&f).unwrap();
            (f, v)
        };
        let (_, qui) = fai("R_1.sgr");
        let (f, manca) = fai("R_2.sgr");
        std::fs::remove_file(f).unwrap();
        let (f, meta) = fai("R_3.sgr");
        std::fs::rename(f, c.join("R_3.sgr.0123456789ab.scarico")).unwrap();
        let altro_formato = Voce {
            versione_formato: VERSIONE_FORMATO + 1,
            ..manca.clone()
        };
        let m = Manifesto {
            file: vec![qui, manca, meta, altro_formato],
        };
        let v = elenco(&serde_json::to_string(&m).unwrap(), &c).unwrap();
        let v: Vec<_> = v
            .into_iter()
            .map(|(v, s)| (id_di(&v).unwrap(), s))
            .collect();
        assert_eq!(
            v,
            [
                ("R_1".into(), StatoRegione::Arrivata),
                ("R_2".into(), StatoRegione::DaScaricare(0)),
                ("R_3".into(), StatoRegione::Ferma(0)),
            ]
        );
        assert!(elenco("non è un elenco", &c).is_err());
        std::fs::remove_dir_all(c).unwrap();
    }
}
