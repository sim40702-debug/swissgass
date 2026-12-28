//! Scaricare una regione: con ripresa dopo un'interruzione, controllo di integrità e scambio solo alla fine.
//!
//! Finché non è completo e controllato il file ha un altro nome (`….scarico`), che il gioco non apre mai. Se la rete cade si
//! riprende da dove si era, anche dopo aver chiuso il gioco. Un file che non torna con il manifesto si butta.
//!
//! Qui non si decide da dove: chi chiama dà l'indirizzo della cartella e la voce del [`Manifesto`].

use crate::formato::VERSIONE_FORMATO;
use crate::pacchetto::{Errore, Pacchetto};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Che cosa si può scaricare.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifesto {
    pub file: Vec<Voce>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Voce {
    pub nome: String,
    pub byte: u64,
    /// Impronta in esadecimale minuscolo.
    pub sha256: String,
    /// [`VERSIONE_FORMATO`] con cui è scritto.
    pub versione_formato: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroreScarico {
    #[error(
        "Non riesco a collegarmi a internet. Controlla la connessione e riprova: riprenderò da dove ero arrivato."
    )]
    Rete(String),
    #[error("Il sito dei dati ha risposto con un errore ({0}). Riprova più tardi.")]
    Sito(u16),
    #[error("Sul disco non c'è abbastanza posto: servono {} MB e ce ne sono {} liberi.", serve / 1_000_000, libero / 1_000_000)]
    Posto { serve: u64, libero: u64 },
    #[error(
        "Il disco si è riempito mentre scaricavo. Libera un po' di spazio e riprova: riprenderò da dove ero arrivato."
    )]
    Pieno,
    #[error("Il file {0} è arrivato rovinato e l'ho buttato. Riprova.")]
    Rovinato(String),
    #[error("Questi dati sono per un'altra versione del gioco: prima bisogna aggiornarlo.")]
    Versione,
    #[error("Scaricamento fermato. La prossima volta riprenderò da qui.")]
    Fermato,
    #[error("Non riesco a scrivere in {0}: {1}")]
    Disco(PathBuf, std::io::Error),
    #[error(
        "Non riesco a mettere al suo posto {0}: forse il gioco lo sta usando. Chiudilo, riaprilo e riprova."
    )]
    InUso(PathBuf),
    #[error("L'elenco dei dati non è valido: {0}")]
    Elenco(String),
}

/// Come si scarica. I valori normali vanno bene per il gioco; le prove li cambiano.
#[derive(Clone)]
pub struct Opzioni {
    /// Byte chiesti in una volta: un pezzo che si blocca si riprova senza perdere gli altri.
    pub pezzo: u64,
    /// Tentativi di fila senza ricevere niente prima di arrendersi.
    pub tentativi: u32,
    /// Attesa dopo il primo tentativo andato male; poi raddoppia.
    pub attesa: Duration,
    /// Tempo massimo per un pezzo.
    pub scadenza: Duration,
    /// Byte liberi nella cartella (`None` = non si sa: si prova).
    pub liberi: fn(&Path) -> Option<u64>,
}

impl Default for Opzioni {
    fn default() -> Self {
        Self {
            pezzo: 8_000_000,
            tentativi: 5,
            attesa: Duration::from_secs(1),
            scadenza: Duration::from_secs(120),
            liberi: |c| fs4::available_space(c).ok(),
        }
    }
}

/// Posto che deve restare libero dopo lo scaricamento.
const RESPIRO: u64 = 50_000_000;

impl Manifesto {
    /// Legge un manifesto. I nomi strani si rifiutano: un file scaricato resta sempre nella sua cartella.
    pub fn leggi(testo: &str) -> Result<Self, ErroreScarico> {
        let m: Self =
            serde_json::from_str(testo).map_err(|e| ErroreScarico::Elenco(e.to_string()))?;
        m.file.iter().try_for_each(Voce::controlla)?;
        Ok(m)
    }

    /// La voce di un file già sul disco (per chi prepara il manifesto).
    pub fn voce_di(percorso: &Path) -> Result<Voce, ErroreScarico> {
        let disco = |e| ErroreScarico::Disco(percorso.to_path_buf(), e);
        let (byte, impronta) = conta(File::open(percorso).map_err(disco)?).map_err(disco)?;
        let v = Voce {
            nome: percorso
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            byte,
            sha256: esadecimale(impronta),
            versione_formato: VERSIONE_FORMATO,
        };
        v.controlla()?;
        Ok(v)
    }
}

impl Voce {
    fn controlla(&self) -> Result<(), ErroreScarico> {
        let n = &self.nome;
        let buono = !n.is_empty()
            && !n.starts_with('.')
            && n.len() < 100
            && n.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if !buono {
            return Err(ErroreScarico::Elenco(format!("nome non ammesso «{n}»")));
        }
        if self.byte == 0
            || self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(ErroreScarico::Elenco(format!(
                "{n}: dimensione o impronta non valide"
            )));
        }
        Ok(())
    }

    /// Il file c'è già, intero e giusto?
    pub fn c_e(&self, cartella: &Path) -> bool {
        let f = cartella.join(&self.nome);
        std::fs::metadata(&f).is_ok_and(|m| m.len() == self.byte)
            && File::open(&f)
                .and_then(conta)
                .is_ok_and(|(_, h)| esadecimale(h) == self.sha256)
    }

    fn provvisorio(&self, cartella: &Path) -> PathBuf {
        // l'impronta nel nome: un pezzo di una versione vecchia non si continua con quella nuova
        cartella.join(format!("{}.{}.scarico", self.nome, &self.sha256[..12]))
    }
}

fn esadecimale(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Accorcia il file e continua a scrivere da lì.
fn taglia(file: &mut File, lungo: u64) -> std::io::Result<()> {
    file.set_len(lungo)?;
    file.seek(SeekFrom::Start(lungo)).map(|_| ())
}

/// Lunghezza e impronta di tutto quello che si legge.
fn conta(mut da: impl Read) -> std::io::Result<(u64, Sha256)> {
    let (mut h, mut n) = (Sha256::new(), 0);
    let mut byte = vec![0u8; 1 << 18];
    loop {
        match da.read(&mut byte) {
            Ok(0) => return Ok((n, h)),
            Ok(k) => {
                h.update(&byte[..k]);
                n += k as u64;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Com'è andato un pezzo.
enum Pezzo {
    Arrivato,
    /// La rete è caduta; `true` se qualcosa era arrivato.
    Caduto(bool, String),
}

/// Scarica `voce` da `base` (indirizzo https della cartella) in `cartella`. Ritorna il percorso del file pronto da usare.
///
/// `avanza(fatti, tutti)` si chiama spesso; se ritorna falso ci si ferma e la volta dopo si riprende.
/// Blocca chi chiama: va fatto in un altro thread.
pub fn scarica(
    base: &str,
    voce: &Voce,
    cartella: &Path,
    opzioni: &Opzioni,
    mut avanza: impl FnMut(u64, u64) -> bool,
) -> Result<PathBuf, ErroreScarico> {
    voce.controlla()?;
    if voce.versione_formato != VERSIONE_FORMATO {
        return Err(ErroreScarico::Versione);
    }
    let in_casa = base.starts_with("http://127.0.0.1:");
    if !base.starts_with("https://") && !in_casa {
        return Err(ErroreScarico::Elenco("l'indirizzo non è https".into()));
    }
    let finale = cartella.join(&voce.nome);
    if voce.c_e(cartella) {
        avanza(voce.byte, voce.byte);
        return Ok(finale);
    }
    std::fs::create_dir_all(cartella).map_err(|e| disco(cartella, e))?;
    let parte = voce.provvisorio(cartella);
    butta_vecchi(cartella, voce, &parte);

    // quello che c'è già dalla volta prima
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        // non `append`: su Windows un file aperto così non si può accorciare
        .write(true)
        .truncate(false)
        .open(&parte)
        .map_err(|e| disco(&parte, e))?;
    let (mut fatti, mut impronta) = conta(&mut file).map_err(|e| disco(&parte, e))?;
    if fatti > voce.byte {
        taglia(&mut file, 0).map_err(|e| disco(&parte, e))?;
        (fatti, impronta) = (0, Sha256::new());
    }
    let serve = voce.byte - fatti + RESPIRO;
    if let Some(libero) = (opzioni.liberi)(cartella)
        && libero < serve
    {
        return Err(ErroreScarico::Posto { serve, libero });
    }

    let agente: ureq::Agent = ureq::Agent::config_builder()
        .https_only(!in_casa)
        .http_status_as_error(false)
        .user_agent(concat!("Swissgass/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(opzioni.scadenza))
        .build()
        .into();
    let indirizzo = format!("{}/{}", base.trim_end_matches('/'), voce.nome);
    let mut a_vuoto = 0;
    while fatti < voce.byte {
        if !avanza(fatti, voce.byte) {
            return Err(ErroreScarico::Fermato);
        }
        let esito = pezzo(
            &agente,
            &indirizzo,
            voce,
            opzioni,
            &mut file,
            &parte,
            &mut fatti,
            &mut impronta,
            &mut avanza,
        )?;
        match esito {
            Pezzo::Arrivato => a_vuoto = 0,
            Pezzo::Caduto(qualcosa, perche) => {
                a_vuoto = if qualcosa { 1 } else { a_vuoto + 1 };
                if a_vuoto >= opzioni.tentativi {
                    return Err(ErroreScarico::Rete(perche));
                }
                std::thread::sleep(opzioni.attesa * 2u32.pow(a_vuoto.min(5) - 1));
            }
        }
    }
    avanza(fatti, voce.byte);

    // tutto controllato prima di dargli il nome vero
    let intero = esadecimale(impronta) == voce.sha256;
    file.sync_all().map_err(|e| disco(&parte, e))?;
    drop(file);
    let butta = || {
        let _ = std::fs::remove_file(&parte);
    };
    if !intero {
        butta();
        return Err(ErroreScarico::Rovinato(voce.nome.clone()));
    }
    if voce.nome.ends_with(".sgr") {
        match Pacchetto::apri(&parte) {
            Ok(_) => {}
            Err(Errore::Versione { .. }) => {
                butta();
                return Err(ErroreScarico::Versione);
            }
            Err(_) => {
                butta();
                return Err(ErroreScarico::Rovinato(voce.nome.clone()));
            }
        }
    }
    std::fs::rename(&parte, &finale).map_err(|_| ErroreScarico::InUso(finale.clone()))?;
    Ok(finale)
}

fn disco(dove: &Path, e: std::io::Error) -> ErroreScarico {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => ErroreScarico::Pieno,
        _ => ErroreScarico::Disco(dove.to_path_buf(), e),
    }
}

/// Pezzi lasciati a metà di altre versioni dello stesso file.
fn butta_vecchi(cartella: &Path, voce: &Voce, tieni: &Path) {
    let inizio = format!("{}.", voce.nome);
    for f in std::fs::read_dir(cartella).into_iter().flatten().flatten() {
        let n = f.file_name();
        let n = n.to_string_lossy();
        if n.starts_with(&inizio) && n.ends_with(".scarico") && f.path() != tieni {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Chiede il pezzo successivo e lo aggiunge al file. Errori definitivi in `Err`, quelli da riprovare in [`Pezzo::Caduto`].
#[allow(clippy::too_many_arguments)]
fn pezzo(
    agente: &ureq::Agent,
    indirizzo: &str,
    voce: &Voce,
    opzioni: &Opzioni,
    file: &mut File,
    parte: &Path,
    fatti: &mut u64,
    impronta: &mut Sha256,
    avanza: &mut impl FnMut(u64, u64) -> bool,
) -> Result<Pezzo, ErroreScarico> {
    let fino = (*fatti + opzioni.pezzo.max(1)).min(voce.byte);
    let risposta = agente
        .get(indirizzo)
        .header("Range", format!("bytes={}-{}", *fatti, fino - 1))
        .call();
    let mut risposta = match risposta {
        Ok(r) => r,
        Err(e) => return Ok(Pezzo::Caduto(false, e.to_string())),
    };
    let mut massimo = fino - *fatti;
    match risposta.status().as_u16() {
        206 => {
            let da = format!("bytes {}-", *fatti);
            let giusto = risposta
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&da));
            if !giusto {
                return Ok(Pezzo::Caduto(
                    false,
                    "il sito ha mandato un altro pezzo".into(),
                ));
            }
        }
        // un sito che non sa mandare pezzi: arriva tutto dall'inizio
        200 => {
            taglia(file, 0).map_err(|e| disco(parte, e))?;
            (*fatti, *impronta) = (0, Sha256::new());
            massimo = voce.byte;
        }
        s @ (408 | 429 | 500..=599) => return Ok(Pezzo::Caduto(false, format!("risposta {s}"))),
        s => return Err(ErroreScarico::Sito(s)),
    }
    let mut corpo = risposta.body_mut().as_reader();
    let mut byte = vec![0u8; 1 << 16];
    let mut arrivati = 0;
    while arrivati < massimo {
        let quanti = (massimo - arrivati).min(byte.len() as u64) as usize;
        match corpo.read(&mut byte[..quanti]) {
            Ok(0) => {
                return Ok(Pezzo::Caduto(
                    arrivati > 0,
                    "la connessione si è chiusa".into(),
                ));
            }
            Ok(k) => {
                file.write_all(&byte[..k]).map_err(|e| {
                    // una scrittura a metà si taglia: il file resta uguale a ciò che è stato contato
                    let _ = taglia(file, *fatti);
                    disco(parte, e)
                })?;
                impronta.update(&byte[..k]);
                *fatti += k as u64;
                arrivati += k as u64;
                if !avanza(*fatti, voce.byte) {
                    return Err(ErroreScarico::Fermato);
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Ok(Pezzo::Caduto(arrivati > 0, e.to_string())),
        }
    }
    Ok(Pezzo::Arrivato)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::coord::IdTassello;
    use crate::formato::{Regione, Tassello};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// Come si comporta il sito finto.
    #[derive(Clone, Copy, Default)]
    struct Modi {
        /// Dopo tanti byte di ogni risposta la connessione cade.
        cade_dopo: Option<usize>,
        senza_pezzi: bool,
        rovina: bool,
        /// Risponde sempre con questo codice.
        codice: Option<u16>,
    }

    struct Sito {
        base: String,
        modi: Arc<Mutex<Modi>>,
        richieste: Arc<AtomicUsize>,
        mandati: Arc<AtomicUsize>,
    }

    fn sito(dati: Vec<u8>, modi: Modi) -> Sito {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Sito {
            base: format!("http://127.0.0.1:{}", l.local_addr().unwrap().port()),
            modi: Arc::new(Mutex::new(modi)),
            richieste: Arc::default(),
            mandati: Arc::default(),
        };
        let (modi, richieste, mandati) = (s.modi.clone(), s.richieste.clone(), s.mandati.clone());
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let m = *modi.lock().unwrap();
                richieste.fetch_add(1, Ordering::SeqCst);
                let (mut da, mut a) = (0, dati.len() - 1);
                for riga in BufReader::new(c.try_clone().unwrap()).lines() {
                    let riga = riga.unwrap_or_default().to_lowercase();
                    if riga.is_empty() {
                        break;
                    }
                    if let Some(r) = riga.strip_prefix("range: bytes=") {
                        let (x, y) = r.split_once('-').unwrap();
                        (da, a) = (x.parse().unwrap(), y.parse().unwrap());
                    }
                }
                if let Some(k) = m.codice {
                    let _ = write!(
                        c,
                        "HTTP/1.1 {k} No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    continue;
                }
                let testa = if m.senza_pezzi {
                    (da, a) = (0, dati.len() - 1);
                    "200 OK\r\n".to_string()
                } else {
                    format!(
                        "206 Partial\r\nContent-Range: bytes {da}-{a}/{}\r\n",
                        dati.len()
                    )
                };
                let mut corpo = dati[da..=a].to_vec();
                if m.rovina {
                    corpo[0] ^= 0x55;
                }
                let _ = write!(
                    c,
                    "HTTP/1.1 {testa}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    corpo.len()
                );
                corpo.truncate(m.cade_dopo.unwrap_or(usize::MAX));
                mandati.fetch_add(corpo.len(), Ordering::SeqCst);
                let _ = c.write_all(&corpo);
            }
        });
        s
    }

    fn prova(nome: &str) -> (PathBuf, Vec<u8>, Voce) {
        let c = std::env::temp_dir().join(format!("sg_scarico_{nome}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(c.join("origine")).unwrap();
        let f = c.join("origine/R_PROVA.sgr");
        let tasselli: Vec<_> = (0..9)
            .map(|i| {
                // dati che non si comprimono
                let caso = |k: u32| {
                    (k.wrapping_mul(2_654_435_761).wrapping_add(i as u32 * 77) >> 11) as u8
                };
                let t = Tassello {
                    bosco: (0..20_000).map(caso).collect(),
                    ..Default::default()
                };
                (IdTassello::new(i, 0), true, t)
            })
            .collect();
        crate::pacchetto::scrivi(&f, &Regione::default(), &tasselli).unwrap();
        let voce = Manifesto::voce_di(&f).unwrap();
        (c.clone(), std::fs::read(&f).unwrap(), voce)
    }

    fn in_fretta() -> Opzioni {
        Opzioni {
            pezzo: 40_000,
            tentativi: 3,
            attesa: Duration::from_millis(1),
            liberi: |_| Some(u64::MAX),
            ..Default::default()
        }
    }

    fn provvisori(c: &Path) -> usize {
        std::fs::read_dir(c)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().ends_with(".scarico"))
            .count()
    }

    #[test]
    fn arriva_intero_anche_se_la_rete_cade_di_continuo() {
        let (c, dati, voce) = prova("cade");
        let s = sito(
            dati.clone(),
            Modi {
                cade_dopo: Some(15_000),
                ..Default::default()
            },
        );
        let mut ultimo = 0;
        let f = scarica(&s.base, &voce, &c, &in_fretta(), |n, _| {
            assert!(n >= ultimo, "non si torna indietro");
            ultimo = n;
            true
        })
        .unwrap();
        assert_eq!(
            (std::fs::read(&f).unwrap(), ultimo),
            (dati.clone(), voce.byte)
        );
        assert_eq!(
            s.mandati.load(Ordering::SeqCst),
            dati.len(),
            "nessun byte due volte"
        );
        assert_eq!(provvisori(&c), 0);
        // c'è già: non si chiede più niente
        let n = s.richieste.load(Ordering::SeqCst);
        scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap();
        assert_eq!(s.richieste.load(Ordering::SeqCst), n);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn si_ferma_e_riprende() {
        let (c, dati, voce) = prova("riprende");
        let s = sito(dati.clone(), Modi::default());
        let meta = voce.byte / 2;
        let e = scarica(&s.base, &voce, &c, &in_fretta(), |n, _| n < meta).unwrap_err();
        assert!(matches!(e, ErroreScarico::Fermato));
        assert!(
            !c.join(&voce.nome).exists(),
            "un file a metà non ha mai il nome vero"
        );
        assert_eq!(provvisori(&c), 1);
        scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap();
        assert!(voce.c_e(&c));
        // al massimo si richiede il pezzo che era in viaggio
        assert!(s.mandati.load(Ordering::SeqCst) <= dati.len() + 40_000);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn un_file_rovinato_si_butta_e_quello_vecchio_resta() {
        let (c, dati, voce) = prova("rovinato");
        std::fs::write(c.join(&voce.nome), b"quello di prima").unwrap();
        let s = sito(
            dati.clone(),
            Modi {
                rovina: true,
                ..Default::default()
            },
        );
        let e = scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap_err();
        assert!(matches!(e, ErroreScarico::Rovinato(_)), "{e}");
        assert_eq!(
            std::fs::read(c.join(&voce.nome)).unwrap(),
            b"quello di prima"
        );
        assert_eq!(provvisori(&c), 0);
        // la volta dopo il sito è a posto: si sostituisce
        s.modi.lock().unwrap().rovina = false;
        scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap();
        assert_eq!(std::fs::read(c.join(&voce.nome)).unwrap(), dati);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn senza_posto_non_si_comincia() {
        let (c, dati, voce) = prova("pieno");
        let s = sito(dati, Modi::default());
        let o = Opzioni {
            liberi: |_| Some(40_000_000),
            ..in_fretta()
        };
        let e = scarica(&s.base, &voce, &c, &o, |_, _| true).unwrap_err();
        assert!(matches!(e, ErroreScarico::Posto { .. }));
        assert!(
            e.to_string().contains("servono 50 MB e ce ne sono 40"),
            "{e}"
        );
        assert_eq!(s.richieste.load(Ordering::SeqCst), 0);
        // e se si riempie a metà strada
        let e = disco(&c, std::io::Error::from(ErrorKind::StorageFull));
        assert!(matches!(e, ErroreScarico::Pieno));
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn siti_difficili() {
        let (c, dati, voce) = prova("siti");
        // non sa mandare pezzi
        let s = sito(
            dati.clone(),
            Modi {
                senza_pezzi: true,
                ..Default::default()
            },
        );
        scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap();
        std::fs::remove_file(c.join(&voce.nome)).unwrap();
        // il file non c'è: inutile insistere. Occupato: si riprova, poi ci si arrende
        for (codice, richieste) in [(404, 1), (503, 3)] {
            let s = sito(
                dati.clone(),
                Modi {
                    codice: Some(codice),
                    ..Default::default()
                },
            );
            let e = scarica(&s.base, &voce, &c, &in_fretta(), |_, _| true).unwrap_err();
            assert_eq!(matches!(e, ErroreScarico::Sito(404)), codice == 404, "{e}");
            assert_eq!(s.richieste.load(Ordering::SeqCst), richieste);
        }
        // nessuno risponde
        let e = scarica("http://127.0.0.1:1", &voce, &c, &in_fretta(), |_, _| true).unwrap_err();
        assert!(matches!(e, ErroreScarico::Rete(_)), "{e}");
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn manifesti_e_indirizzi_strani() {
        let (c, dati, voce) = prova("manifesto");
        let m = Manifesto {
            file: vec![voce.clone()],
        };
        assert_eq!(
            Manifesto::leggi(&serde_json::to_string(&m).unwrap()).unwrap(),
            m
        );
        for nome in ["../fuori.sgr", "a/b.sgr", ".nascosto", "", "C:x"] {
            let v = Voce {
                nome: nome.into(),
                ..voce.clone()
            };
            let testo = serde_json::to_string(&Manifesto { file: vec![v] }).unwrap();
            assert!(Manifesto::leggi(&testo).is_err(), "{nome}");
        }
        let s = sito(dati, Modi::default());
        let futura = Voce {
            versione_formato: VERSIONE_FORMATO + 1,
            ..voce.clone()
        };
        let e = scarica(&s.base, &futura, &c, &in_fretta(), |_, _| true).unwrap_err();
        assert!(matches!(e, ErroreScarico::Versione));
        assert!(
            scarica("http://esempio.ch", &voce, &c, &in_fretta(), |_, _| true).is_err(),
            "solo https"
        );
        std::fs::remove_dir_all(&c).unwrap();
    }
}
