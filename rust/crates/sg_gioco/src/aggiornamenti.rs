//! Versioni nuove: cerca, scarica, controlla, installa e riapre.
//!
//! Si guardano SOLO le pre-release con il nome `swissgass-rs-v…`: le altre pubblicazioni del progetto (la versione di prima,
//! i dati) non c'entrano e non si toccano. Si scarica solo se chi gioca lo chiede, si installa solo se dice di sì un'altra
//! volta, e solo un file con l'impronta SHA-256 giusta.

use bevy::prelude::*;
use bevy::window::RequestRedraw;
use serde::Deserialize;
use sg_dati::scarico;
use sg_ui::{Aggiornamento, Richiesta};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub const PROGETTO: &str = "sim40702-debug/swissgass";
const PREFISSO: &str = "swissgass-rs-v";
/// Si riguarda da soli ogni mezz'ora.
const OGNI: f32 = 30.0 * 60.0;

/// Una pubblicazione come la racconta GitHub: solo i campi che servono.
#[derive(Deserialize, Debug, Clone)]
struct Pubblicazione {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<FilePubblicato>,
}

#[derive(Deserialize, Debug, Clone)]
struct FilePubblicato {
    name: String,
    #[serde(default)]
    size: u64,
    /// "sha256:…", calcolata da GitHub quando il file arriva.
    #[serde(default)]
    digest: Option<String>,
}

/// La versione da installare su questo computer.
#[derive(Debug, Clone, PartialEq)]
struct Trovata {
    versione: String,
    note: String,
    /// Nome, byte, impronta. `None` = non c'è un file che si installa da solo qui.
    file: Option<(String, u64, String)>,
}

/// "0.2.10" → [0, 2, 10]; `None` se non sono tre numeri.
fn numeri(v: &str) -> Option<[u32; 3]> {
    let mut p = v.split('.').map(|n| n.parse().ok());
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}

/// Come finisce il nome del file per questo computer e per come è installato il gioco.
fn fine_del_nome(portatile: bool) -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some(if cfg!(target_arch = "aarch64") {
            "-Mac-arm64.dmg"
        } else {
            "-Mac-x64.dmg"
        })
    } else if cfg!(target_os = "windows") && !portatile {
        Some("-Windows-Installazione.exe")
    } else {
        None
    }
}

/// La versione più alta tra quelle nostre, se è più nuova di `attuale`. `Err(true)` = ne esistono ma nessuna più nuova.
fn piu_nuova(tutte: &[Pubblicazione], attuale: &str, fine: Option<&str>) -> Result<Trovata, bool> {
    let nostre = tutte
        .iter()
        .filter(|p| p.prerelease && !p.draft)
        .filter_map(|p| Some((numeri(p.tag_name.strip_prefix(PREFISSO)?)?, p)));
    let (n, p) = nostre.max_by_key(|p| p.0).ok_or(false)?;
    if Some(n) <= numeri(attuale) {
        return Err(true);
    }
    let versione = format!("{}.{}.{}", n[0], n[1], n[2]);
    let file = fine.and_then(|f| {
        let a = p.assets.iter().find(|a| a.name.ends_with(f))?;
        // senza impronta non si potrebbe controllare: meglio di no
        let sha = a.digest.as_deref()?.strip_prefix("sha256:")?;
        Some((a.name.clone(), a.size, sha.to_lowercase()))
    });
    Ok(Trovata {
        versione,
        note: p.body.as_deref().map(accorcia).unwrap_or_default(),
        file,
    })
}

/// Le note della versione, senza i segni del Markdown e non più lunghe di qualche riga.
fn accorcia(note: &str) -> String {
    let righe = note
        .lines()
        .map(|r| {
            r.trim()
                .trim_start_matches(['#', '*', '-', ' '])
                .replace("**", "")
        })
        .filter(|r| !r.is_empty() && !r.starts_with("http"));
    let mut t = String::new();
    for r in righe.take(12) {
        if t.chars().count() + r.chars().count() > 700 {
            break;
        }
        if !t.is_empty() {
            t.push('\n');
        }
        t.push_str(&r);
    }
    t
}

/// Legge una pagina di testo: codice della risposta e contenuto. Blocca: solo in un thread a parte.
pub fn leggi(indirizzo: &str) -> Result<(u16, String), String> {
    let agente: ureq::Agent = ureq::Agent::config_builder()
        // solo le prove parlano con un sito finto su questo computer
        .https_only(!indirizzo.starts_with("http://127.0.0.1:"))
        .http_status_as_error(false)
        .user_agent(concat!("Swissgass/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut r = agente.get(indirizzo).call().map_err(|e| {
        warn!("{indirizzo}: {e}");
        "Non riesco a collegarmi a internet. Controlla la connessione e riprova.".to_string()
    })?;
    let testo = r
        .body_mut()
        .with_config()
        .limit(20_000_000)
        .read_to_string()
        .map_err(|e| format!("La risposta del sito non è arrivata intera ({e}). Riprova."))?;
    Ok((r.status().as_u16(), testo))
}

/// L'elenco delle impronte messo accanto al programma da chi pubblica: serve quando GitHub non risponde alle domande.
const IMPRONTE: &str = "impronte.json";

/// Le nostre versioni nella pagina delle novità (Atom), senza i loro file.
fn dalle_novita(pagina: &str) -> Vec<Pubblicazione> {
    pagina
        .split("/releases/tag/")
        .skip(1)
        .filter_map(|r| r.split(['"', '<', '&', '?']).next())
        .filter(|t| t.starts_with(PREFISSO))
        .map(|t| Pubblicazione {
            tag_name: t.into(),
            draft: false,
            prerelease: true,
            body: None,
            assets: Vec::new(),
        })
        .collect()
}

/// Strada di riserva: GitHub limita le domande per rete, non le pagine e i file. Ritorna `None` se non basta.
fn chiedi_altrove() -> Option<Vec<Pubblicazione>> {
    let sito = format!("https://github.com/{PROGETTO}/releases");
    let (200, t) = leggi(&format!("{sito}.atom")).ok()? else {
        return None;
    };
    let mut v = dalle_novita(&t);
    let ultima = v
        .iter_mut()
        .max_by_key(|p| p.tag_name.strip_prefix(PREFISSO).and_then(numeri))?;
    if let Ok((200, t)) = leggi(&format!("{sito}/download/{}/{IMPRONTE}", ultima.tag_name)) {
        ultima.assets = serde_json::from_str(&t).ok()?;
    }
    Some(v)
}

fn chiedi() -> Result<Vec<Pubblicazione>, String> {
    let mut tutte = Vec::new();
    // le più recenti stanno davanti; tre pagine bastano per anni
    for pagina in 1..=3 {
        let testo = match leggi(&format!(
            "https://api.github.com/repos/{PROGETTO}/releases?per_page=100&page={pagina}"
        ))? {
            (200, t) => t,
            (403 | 429, _) => {
                if let Some(v) = chiedi_altrove() {
                    return Ok(v);
                }
                return Err("GitHub ha ricevuto troppe domande da questa rete. Riprova tra un'ora, oppure apri la pagina.".into());
            }
            (s, _) => {
                return Err(format!(
                    "Il sito delle versioni ha risposto con un errore ({s}). Riprova più tardi."
                ));
            }
        };
        let v: Vec<Pubblicazione> = serde_json::from_str(&testo).map_err(|e| {
            warn!("aggiornamenti: {e}");
            "Non capisco la risposta del sito delle versioni. Riprova più tardi.".to_string()
        })?;
        let ultima = v.len() < 100;
        tutte.extend(v);
        if ultima {
            break;
        }
    }
    Ok(tutte)
}

/// Dove si scarica: una cartella nostra tra i file temporanei, svuotata a ogni avvio.
fn deposito() -> PathBuf {
    std::env::temp_dir().join("Swissgass-aggiornamento")
}

enum Notizia {
    Cercato(Result<Trovata, String>),
    Avanza(u8),
    Scaricato(Result<PathBuf, String>),
    /// Il nuovo è partito: qui ci si chiude.
    Chiudi,
    NonInstallato(String),
}

#[derive(Resource)]
struct Lavori {
    manda: Sender<Notizia>,
    arriva: std::sync::Mutex<Receiver<Notizia>>,
    trovata: Option<Trovata>,
    scaricato: Option<PathBuf>,
    /// Chi gioca ha aperto la pagina e premuto il pulsante: gli errori si dicono solo a chi ha chiesto.
    chiesto: bool,
    tra: f32,
}

impl Default for Lavori {
    fn default() -> Self {
        let (manda, arriva) = channel();
        Self {
            manda,
            arriva: arriva.into(),
            trovata: None,
            scaricato: None,
            chiesto: false,
            tra: 20.0,
        }
    }
}

const NESSUNA: &str = "Non ci sono ancora versioni pubblicate di questo gioco.";
const RECENTE: &str = "Hai già la versione più recente.";

impl Lavori {
    fn cerca(&mut self) {
        self.tra = OGNI;
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let r = chiedi().and_then(|t| {
                piu_nuova(&t, env!("CARGO_PKG_VERSION"), fine_del_nome(portatile()))
                    .map_err(|altre| if altre { RECENTE } else { NESSUNA }.to_string())
            });
            let _ = manda.send(Notizia::Cercato(r));
        });
    }

    fn scarica(&self) -> bool {
        let Some(Trovata {
            versione,
            file: Some((nome, byte, sha256)),
            ..
        }) = self.trovata.clone()
        else {
            return false;
        };
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let base =
                format!("https://github.com/{PROGETTO}/releases/download/{PREFISSO}{versione}");
            let voce = scarico::Voce {
                nome,
                byte,
                sha256,
                versione_formato: sg_dati::formato::VERSIONE_FORMATO,
            };
            let mut prima = u8::MAX;
            let r = scarico::scarica(
                &base,
                &voce,
                &deposito(),
                &scarico::Opzioni::default(),
                |fatti, tutti| {
                    let n = (fatti * 100 / tutti.max(1)) as u8;
                    if n != prima {
                        prima = n;
                        let _ = manda.send(Notizia::Avanza(n));
                    }
                    true
                },
            );
            let _ = manda.send(Notizia::Scaricato(r.map_err(|e| e.to_string())));
        });
        true
    }

    fn installa(&self) -> bool {
        let Some(f) = self.scaricato.clone() else {
            return false;
        };
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let _ = manda.send(match installa(&f) {
                Ok(()) => Notizia::Chiudi,
                Err(e) => Notizia::NonInstallato(e),
            });
        });
        true
    }
}

/// Versione portatile: la cartella ha `portatile.txt` accanto al programma.
fn portatile() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|c| c.join("portatile.txt").is_file()))
        .unwrap_or(false)
}

/// Lancia un comando e aspetta; `Err` con quello che ha detto se va male.
fn esegui(programma: &str, argomenti: &[&std::ffi::OsStr]) -> Result<(), String> {
    let r = Command::new(programma)
        .args(argomenti)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{programma}: {e}"))?;
    if r.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{programma}: {}",
            String::from_utf8_lossy(&r.stderr).trim()
        ))
    }
}

/// Fa partire l'installazione. Se torna `Ok` il gioco si deve chiudere: la versione nuova si apre da sola.
fn installa(file: &Path) -> Result<(), String> {
    if cfg!(target_os = "windows") {
        let casa = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf))
            .ok_or("Non trovo la cartella del gioco.")?;
        // l'installatore di Swissgass.iss: senza domande, nella stessa cartella, e alla fine riapre il gioco
        let mut dir = std::ffi::OsString::from("/DIR=");
        dir.push(casa);
        Command::new(file)
            .args([
                "/SILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
            ])
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("L'installatore non parte: {e}"))
    } else if cfg!(target_os = "macos") {
        installa_mac(file)
    } else {
        Err("Su questo sistema il gioco non si aggiorna da solo: scaricalo dalla pagina.".into())
    }
}

/// L'app (.app) che sta girando; `None` se si gioca dal .dmg o da una copia di passaggio del Mac.
fn app_di(programma: &Path) -> Option<PathBuf> {
    let app = programma.ancestors().nth(3)?;
    let di_passaggio = app.starts_with("/Volumes")
        || app
            .components()
            .any(|c| c.as_os_str() == "AppTranslocation");
    (app.extension().is_some_and(|e| e == "app") && !di_passaggio).then(|| app.to_path_buf())
}

/// La nuova si copia ACCANTO alla vecchia e si controlla; solo allora si scambiano. Se qualcosa va male resta la vecchia.
fn installa_mac(dmg: &Path) -> Result<(), String> {
    let qui = std::env::current_exe().map_err(|e| e.to_string())?;
    let destinazione = app_di(&qui).unwrap_or_else(|| "/Applications/Swissgass.app".into());
    let accanto = |fine: &str| {
        let mut n = destinazione.clone().into_os_string();
        n.push(fine);
        PathBuf::from(n)
    };
    let (nuova, vecchia) = (accanto(".nuova"), accanto(".vecchia"));
    let monte = deposito().join("monte");
    std::fs::create_dir_all(&monte).map_err(|e| e.to_string())?;
    esegui(
        "hdiutil",
        &[
            "attach".as_ref(),
            dmg.as_os_str(),
            "-nobrowse".as_ref(),
            "-noautoopen".as_ref(),
            "-mountpoint".as_ref(),
            monte.as_os_str(),
        ],
    )?;
    let _ = std::fs::remove_dir_all(&nuova);
    let copiata = esegui(
        "ditto",
        &[monte.join("Swissgass.app").as_os_str(), nuova.as_os_str()],
    );
    let _ = esegui(
        "hdiutil",
        &["detach".as_ref(), monte.as_os_str(), "-force".as_ref()],
    );
    let intera = copiata.and_then(|()| {
        let c = nuova.join("Contents");
        if c.join("MacOS/Swissgass").is_file() && c.join("Resources/dati/orizzonte.sgo").is_file() {
            Ok(())
        } else {
            Err("la copia non è completa".into())
        }
    });
    if let Err(e) = intera {
        let _ = std::fs::remove_dir_all(&nuova);
        return Err(format!(
            "Non riesco a copiare la versione nuova ({e}). Quella che hai non è cambiata."
        ));
    }
    scambia(&destinazione, &nuova, &vecchia)
        .map_err(|e| format!("Non riesco a mettere al suo posto la versione nuova ({e}). Quella che hai non è cambiata."))?;
    let _ = esegui("xattr", &["-cr".as_ref(), destinazione.as_os_str()]);
    Command::new("open")
        .arg("-n")
        .arg(&destinazione)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("La versione nuova è installata ma non si apre da sola ({e}): chiudi il gioco e riaprilo."))
}

/// `nuova` prende il posto di `quella`; se non riesce tutto torna com'era.
fn scambia(quella: &Path, nuova: &Path, vecchia: &Path) -> std::io::Result<()> {
    let c_era = quella.exists();
    if c_era {
        if vecchia.exists() {
            std::fs::remove_dir_all(vecchia)?;
        }
        std::fs::rename(quella, vecchia)?;
    }
    if let Err(e) = std::fs::rename(nuova, quella) {
        if c_era {
            std::fs::rename(vecchia, quella)?;
        }
        return Err(e);
    }
    if c_era {
        let _ = std::fs::remove_dir_all(vecchia);
    }
    Ok(())
}

/// Apre un indirizzo nel browser.
fn apri_pagina() {
    let pagina = format!("https://github.com/{PROGETTO}/releases");
    let r = if cfg!(target_os = "windows") {
        Command::new("explorer").arg(pagina).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(pagina).spawn()
    } else {
        Command::new("xdg-open").arg(pagina).spawn()
    };
    if let Err(e) = r {
        warn!("non riesco ad aprire il browser: {e}");
    }
}

/// Perché qui non si installa da soli; vuoto = si può.
fn a_mano(t: &Trovata) -> String {
    match (&t.file, portatile()) {
        (Some(_), _) => String::new(),
        (None, true) => {
            "Questa è la versione portatile: scarica quella nuova dalla pagina e copia dentro la cartella «Dati personali» di questa."
                .into()
        }
        (None, false) => {
            "Il file per questo computer non c'è ancora, o non si può controllare. Guarda sulla pagina.".into()
        }
    }
}

fn gira(
    tempo: Res<Time<Real>>,
    bench: Res<crate::benchmark::Benchmark>,
    mut l: ResMut<Lavori>,
    mut stato: ResMut<Aggiornamento>,
    mut richieste: MessageReader<Richiesta>,
    mut esci: MessageWriter<AppExit>,
    mut disegna: MessageWriter<RequestRedraw>,
) {
    use Aggiornamento as A;
    let occupato = matches!(*stato, A::Cerco | A::Scarico(_) | A::Installo);
    for r in richieste.read() {
        match r {
            Richiesta::CercaAggiornamenti if !occupato => {
                l.chiesto = true;
                *stato = A::Cerco;
                l.cerca();
            }
            Richiesta::ScaricaAggiornamento if !occupato => {
                if l.scarica() {
                    *stato = A::Scarico(0);
                }
            }
            Richiesta::InstallaAggiornamento if !occupato => {
                if l.installa() {
                    *stato = A::Installo;
                }
            }
            Richiesta::PaginaVersioni => apri_pagina(),
            _ => {}
        }
    }
    // da soli si cerca soltanto, e mai durante una misura
    l.tra -= tempo.delta_secs();
    if l.tra <= 0.0 && !bench.in_corso() {
        if matches!(*stato, A::Fermo | A::Niente(_) | A::Errore(_)) {
            l.chiesto = false;
            l.cerca();
        }
        l.tra = OGNI;
    }
    let notizie: Vec<_> = l
        .arriva
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .try_iter()
        .collect();
    for n in notizie {
        disegna.write(RequestRedraw);
        *stato = match n {
            Notizia::Cercato(Ok(t)) => {
                info!("aggiornamenti: c'è la {}", t.versione);
                let s = A::Nuova {
                    versione: t.versione.clone(),
                    note: t.note.clone(),
                    megabyte: t.file.as_ref().map_or(0, |f| (f.1 / 1_000_000) as u32),
                    a_mano: a_mano(&t),
                };
                l.trovata = Some(t);
                s
            }
            Notizia::Cercato(Err(e)) => {
                info!("aggiornamenti: {e}");
                if e == RECENTE || e == NESSUNA {
                    A::Niente(e)
                } else if l.chiesto {
                    A::Errore(e)
                } else {
                    A::Fermo
                }
            }
            Notizia::Avanza(n) => A::Scarico(n),
            Notizia::Scaricato(Ok(f)) => {
                l.scaricato = Some(f);
                A::Pronta(
                    l.trovata
                        .as_ref()
                        .map(|t| t.versione.clone())
                        .unwrap_or_default(),
                )
            }
            Notizia::Scaricato(Err(e)) | Notizia::NonInstallato(e) => {
                warn!("aggiornamenti: {e}");
                A::Errore(e)
            }
            Notizia::Chiudi => {
                esci.write(AppExit::Success);
                A::Installo
            }
        };
    }
}

/// Toglie quello che è rimasto dall'aggiornamento di prima (non i pezzi a metà di oggi: si riprendono).
fn pulisci() {
    std::thread::spawn(|| {
        for f in std::fs::read_dir(deposito())
            .into_iter()
            .flatten()
            .flatten()
        {
            let intero = !f.file_name().to_string_lossy().ends_with(".scarico");
            if intero && f.path().is_file() {
                let _ = std::fs::remove_file(f.path());
            }
        }
    });
}

pub struct AggiornamentiPlugin;

impl Plugin for AggiornamentiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lavori>()
            .init_resource::<Aggiornamento>()
            .add_systems(Startup, pulisci)
            .add_systems(Update, gira.in_set(crate::interfaccia::Ponte));
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn elenco(v: &str) -> Vec<Pubblicazione> {
        serde_json::from_str(v).unwrap()
    }

    const SHA: &str = "e9ff5b6d4c69d40c64b38265549aed387a6cc8efe47ceddeb21b4176d10cc30f";

    #[test]
    fn solo_le_pre_release_di_questo_gioco() {
        // la versione di prima e i dati non sono aggiornamenti, qualunque numero abbiano
        let v = elenco(
            r#"[{"tag_name":"anteprima-v9.0.0","prerelease":false,"assets":[{"name":"Swissgass-9.0.0-Mac-arm64.dmg","size":5}]},
                {"tag_name":"anteprima-v9.0.1","prerelease":true},
                {"tag_name":"ticino-completo-dati","prerelease":true},
                {"tag_name":"swissgass-rs-v8.0.0","prerelease":false},
                {"tag_name":"swissgass-rs-v8.0.1","prerelease":true,"draft":true},
                {"tag_name":"swissgass-rs-v8.x","prerelease":true}]"#,
        );
        assert_eq!(
            piu_nuova(&v, "0.19.0", Some(".dmg")),
            Err(false),
            "nessuna pubblicata"
        );
        assert_eq!(piu_nuova(&[], "0.19.0", None), Err(false));
    }

    #[test]
    fn si_prende_la_piu_alta_con_il_suo_file() {
        let v = elenco(&format!(
            r###"[{{"tag_name":"swissgass-rs-v0.19.9","prerelease":true}},
                {{"tag_name":"swissgass-rs-v0.19.10","prerelease":true,"body":"## Novità\n- **Treni** più veri\n\nhttps://x.y",
                 "assets":[{{"name":"Swissgass-rs-0.19.10-Mac-x64.dmg","size":7,"digest":"sha256:{SHA}"}},
                           {{"name":"Swissgass-rs-0.19.10-Windows-Installazione.exe","size":9}}]}}]"###
        ));
        let t = piu_nuova(&v, "0.19.0", Some("-Mac-x64.dmg")).unwrap();
        assert_eq!(
            (t.versione.as_str(), t.note.as_str()),
            ("0.19.10", "Novità\nTreni più veri")
        );
        assert_eq!(
            t.file,
            Some(("Swissgass-rs-0.19.10-Mac-x64.dmg".into(), 7, SHA.into()))
        );
        // senza impronta non si installa niente
        let t = piu_nuova(&v, "0.19.0", Some("-Windows-Installazione.exe")).unwrap();
        assert_eq!(t.file, None);
        assert_eq!(piu_nuova(&v, "0.19.10", None), Err(true), "è già questa");
        assert_eq!(piu_nuova(&v, "0.20.0", None), Err(true), "mai indietro");
    }

    #[test]
    fn app_del_mac() {
        let d = |p: &str| app_di(Path::new(p));
        assert_eq!(
            d("/Applications/Swissgass.app/Contents/MacOS/Swissgass"),
            Some("/Applications/Swissgass.app".into())
        );
        assert_eq!(
            d("/Volumes/Swissgass/Swissgass.app/Contents/MacOS/Swissgass"),
            None
        );
        assert_eq!(
            d("/private/var/AppTranslocation/X/d/Swissgass.app/Contents/MacOS/Swissgass"),
            None
        );
        assert_eq!(d("/usr/bin/swissgass"), None);
    }

    #[test]
    fn scambio_e_ritorno() {
        let c = std::env::temp_dir().join(format!("sg_scambio_{}", std::process::id()));
        let (q, n, v) = (
            c.join("a.app"),
            c.join("a.app.nuova"),
            c.join("a.app.vecchia"),
        );
        for (d, t) in [(&q, "prima"), (&n, "dopo")] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("x"), t).unwrap();
        }
        scambia(&q, &n, &v).unwrap();
        assert_eq!(std::fs::read_to_string(q.join("x")).unwrap(), "dopo");
        assert!(!n.exists() && !v.exists());
        // la nuova non c'è: resta quella di prima
        assert!(scambia(&q, &n, &v).is_err());
        assert_eq!(std::fs::read_to_string(q.join("x")).unwrap(), "dopo");
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn novita_senza_domande() {
        let v = dalle_novita(
            r#"<link href="https://github.com/a/b/releases/tag/swissgass-rs-v0.19.2"/><title>x</title>
               <link href="https://github.com/a/b/releases/tag/swissgass-rs-dati-v4"/>
               <link href="https://github.com/a/b/releases/tag/anteprima-v0.18.0"/>"#,
        );
        assert_eq!(v.len(), 1);
        let t = piu_nuova(&v, "0.19.0", Some("-Mac-x64.dmg")).unwrap();
        // senza impronte si sa che c'è, ma non si installa da soli
        assert_eq!((t.versione.as_str(), t.file), ("0.19.2", None));
        let f: Vec<FilePubblicato> = serde_json::from_str(&format!(
            r#"[{{"name":"Swissgass-rs-0.19.2-Mac-x64.dmg","size":7,"digest":"sha256:{SHA}"}}]"#
        ))
        .unwrap();
        assert_eq!(f[0].size, 7);
    }

    /// Con il sito vero, da lanciare a mano: `cargo test -p sg_gioco sito_vero -- --ignored --nocapture`.
    #[test]
    #[ignore = "serve internet"]
    fn sito_vero() {
        // strada di riserva: la versione si trova comunque
        let riserva = chiedi_altrove().unwrap();
        assert!(piu_nuova(&riserva, "0.18.9", None).is_ok());
        let tutte = chiedi().unwrap();
        for fine in [
            "-Mac-arm64.dmg",
            "-Mac-x64.dmg",
            "-Windows-Installazione.exe",
        ] {
            let t = piu_nuova(&tutte, "0.18.9", Some(fine)).unwrap();
            println!("{} {:?}\n{}", t.versione, t.file, t.note);
        }
    }

    /// Su un Mac o un Windows vero: cerca, scarica, controlla, installa e apre la versione pubblicata, come dal menu.
    /// Il file e l'impronta arrivano da `SG_FILE` ("nome byte sha256") se GitHub limita le domande.
    #[test]
    #[ignore = "installa davvero"]
    fn aggiorna_davvero() {
        let fine = fine_del_nome(false).unwrap();
        let t = chiedi()
            .and_then(|t| piu_nuova(&t, "0.18.9", Some(fine)).map_err(|e| e.to_string()))
            .unwrap();
        let (nome, byte, sha256) = t.file.unwrap_or_else(|| {
            let v = std::env::var("SG_FILE").unwrap();
            let v: Vec<&str> = v.split_whitespace().collect();
            (v[0].into(), v[1].parse().unwrap(), v[2].into())
        });
        println!("trovata {} {nome}", t.versione);
        let voce = scarico::Voce {
            nome,
            byte,
            sha256,
            versione_formato: sg_dati::formato::VERSIONE_FORMATO,
        };
        let base = format!(
            "https://github.com/{PROGETTO}/releases/download/{PREFISSO}{}",
            t.versione
        );
        let f = scarico::scarica(
            &base,
            &voce,
            &deposito(),
            &scarico::Opzioni::default(),
            |_, _| true,
        )
        .unwrap();
        println!("scaricata {}", f.display());
        installa(&f).unwrap();
        println!("installazione partita");
    }
}
