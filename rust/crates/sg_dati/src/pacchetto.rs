//! Scrittura e lettura di un pacchetto di regione (`.sgr`).
//!
//! ```text
//! "SGR1" | versione u32 | lunghezza indice u32 | sha-256 dell'indice (32 byte)
//! indice (bitcode + zstd): posizione, lunghezza e sha-256 di ogni blocco
//! blocchi (bitcode + zstd), uno dopo l'altro
//! ```
//! Ogni blocco viene controllato quando si legge: un file rovinato o incompleto dà un errore chiaro, mai dati sbagliati.

use crate::coord::IdTassello;
use crate::formato::{QUOTE_LATO, Regione, Tassello, VERSIONE_FORMATO, VoceIndice};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FIRMA: &[u8; 4] = b"SGR1";
const LIVELLO_ZSTD: i32 = 17;

#[derive(Debug, thiserror::Error)]
pub enum Errore {
    #[error("non riesco a leggere {0}: {1}")]
    Disco(PathBuf, std::io::Error),
    #[error("{0} non è un pacchetto di Swissgass")]
    FirmaSbagliata(PathBuf),
    #[error("{file} è della versione {trovata} del formato, serve la {voluta}")]
    Versione {
        file: PathBuf,
        trovata: u32,
        voluta: u32,
    },
    #[error("{0} è rovinato o incompleto: va scaricato di nuovo")]
    Rovinato(PathBuf),
    #[error("in {0} non c'è il tassello richiesto")]
    TasselloMancante(PathBuf),
}

impl Errore {
    /// Nome del file che non va, da dire a chi gioca.
    pub fn file(&self) -> Option<String> {
        let (Self::Disco(f, _)
        | Self::FirmaSbagliata(f)
        | Self::Rovinato(f)
        | Self::TasselloMancante(f)
        | Self::Versione { file: f, .. }) = self;
        f.file_name().map(|n| n.to_string_lossy().into_owned())
    }
}

#[derive(bitcode::Encode, bitcode::Decode)]
struct Indice {
    regione: (u64, u32, [u8; 32]),
    tasselli: Vec<(VoceIndice, [u8; 32])>,
    /// Lunghezza di tutto il file: se non torna, lo scaricamento non è finito.
    lunghezza_file: u64,
}

fn impronta(byte: &[u8]) -> [u8; 32] {
    Sha256::digest(byte).into()
}

fn comprimi<T: bitcode::Encode>(valore: &T) -> std::io::Result<Vec<u8>> {
    zstd::encode_all(bitcode::encode(valore).as_slice(), LIVELLO_ZSTD)
}

fn apri_blocco<T: for<'a> bitcode::Decode<'a>>(byte: &[u8]) -> Option<T> {
    let sciolto = zstd::decode_all(byte).ok()?;
    bitcode::decode(&sciolto).ok()
}

// ---------------------------------------------------------------------------------------- come si riordinano i dati
//
// Terreno, colori e bosco sono quasi lisci: si scrive la differenza dal valore previsto dai tre vicini già letti (il piano
// che passa per sinistra, sopra e sopra-sinistra) e si mettono insieme i byte dello stesso tipo. Non si perde niente, ma
// zstd li stringe molto di più.

/// Valore previsto dai vicini in una tabella larga `largo`.
fn prevista(valori: &[u16], i: usize, largo: usize) -> u16 {
    match (i % largo, i / largo) {
        (0, 0) => 0,
        (0, _) => valori[i - largo],
        (_, 0) => valori[i - 1],
        _ => valori[i - 1]
            .wrapping_add(valori[i - largo])
            .wrapping_sub(valori[i - largo - 1]),
    }
}

/// Numeri a 16 bit come differenze: prima tutti i byte bassi, poi tutti quelli alti.
fn piega_16(valori: &[u16], largo: usize) -> Vec<u8> {
    let (bassi, alti): (Vec<u8>, Vec<u8>) = (0..valori.len())
        .map(|i| {
            let d = valori[i].wrapping_sub(prevista(valori, i, largo)) as i16;
            // zigzag: 0, -1, 1, -2, 2… diventano 0, 1, 2, 3, 4…
            let d = ((d << 1) ^ (d >> 15)) as u16;
            (d as u8, (d >> 8) as u8)
        })
        .unzip();
    [bassi, alti].concat()
}

fn spiega_16(byte: &[u8], largo: usize) -> Vec<u16> {
    let n = byte.len() / 2;
    let mut valori = Vec::with_capacity(n);
    for i in 0..n {
        let d = u16::from_le_bytes([byte[i], byte[n + i]]);
        let d = (d >> 1) ^ (d & 1).wrapping_neg();
        let v = prevista(&valori, i, largo).wrapping_add(d);
        valori.push(v);
    }
    valori
}

/// Un piano a 8 bit come differenze.
fn piega_8(valori: impl Iterator<Item = u8>, largo: usize) -> Vec<u8> {
    let valori: Vec<u16> = valori.map(u16::from).collect();
    (0..valori.len())
        .map(|i| {
            let d = valori[i].wrapping_sub(prevista(&valori, i, largo)) as u8 as i8;
            ((d << 1) ^ (d >> 7)) as u8
        })
        .collect()
}

fn spiega_8(byte: &[u8], largo: usize) -> Vec<u16> {
    let mut valori: Vec<u16> = Vec::with_capacity(byte.len());
    for (i, d) in byte.iter().enumerate() {
        let d = (d >> 1) ^ (d & 1).wrapping_neg();
        let v = (prevista(&valori, i, largo) as u8).wrapping_add(d);
        valori.push(u16::from(v));
    }
    valori
}

/// Come una regione sta nel file: il terreno lontano a piani separati (quote, verde, rosso - verde, blu - verde, bosco).
#[derive(bitcode::Encode, bitcode::Decode)]
struct RegioneSuDisco {
    quote: Vec<u8>,
    colori: [Vec<u8>; 3],
    bosco: Vec<u8>,
    /// Tutto il resto (`lontano` senza tabelle).
    resto: Regione,
}

impl RegioneSuDisco {
    fn da(regione: &Regione) -> Self {
        let mut resto = regione.clone();
        let l = &mut resto.lontano;
        let largo = l.colonne.max(1) as usize;
        let quote = piega_16(&std::mem::take(&mut l.quote), largo);
        let colori = std::mem::take(&mut l.colori);
        let punti = || colori.as_chunks::<3>().0.iter();
        let colori = [
            piega_8(punti().map(|p| p[1]), largo),
            piega_8(punti().map(|p| p[0].wrapping_sub(p[1])), largo),
            piega_8(punti().map(|p| p[2].wrapping_sub(p[1])), largo),
        ];
        let bosco = piega_8(std::mem::take(&mut l.bosco).into_iter(), largo);
        Self {
            quote,
            colori,
            bosco,
            resto,
        }
    }

    fn apri(self) -> Regione {
        let mut regione = self.resto;
        let l = &mut regione.lontano;
        let largo = l.colonne.max(1) as usize;
        l.quote = spiega_16(&self.quote, largo);
        let [verde, rosso, blu] = self.colori.map(|p| spiega_8(&p, largo));
        l.colori = verde
            .iter()
            .zip(rosso.iter().zip(&blu))
            .flat_map(|(&v, (&r, &b))| {
                let v = v as u8;
                [(r as u8).wrapping_add(v), v, (b as u8).wrapping_add(v)]
            })
            .collect();
        l.bosco = spiega_8(&self.bosco, largo)
            .into_iter()
            .map(|v| v as u8)
            .collect();
        regione
    }
}

/// Come un tassello sta nel file: le quote come differenze, la foto con i colori prima e gli indici dopo.
#[derive(bitcode::Encode, bitcode::Decode)]
struct TasselloSuDisco {
    quote: Vec<u8>,
    foto: Vec<u8>,
    /// Tutto il resto (`quote.valori` e `foto_bc1` vuoti).
    resto: Tassello,
}

impl TasselloSuDisco {
    fn da(tassello: &Tassello) -> Self {
        let mut resto = tassello.clone();
        let valori = std::mem::take(&mut resto.quote.valori);
        let foto = std::mem::take(&mut resto.foto_bc1);
        let (blocchi, coda) = foto.as_chunks::<8>();
        let mut riordinata: Vec<u8> = blocchi.iter().flat_map(|b| &b[..4]).copied().collect();
        riordinata.extend(blocchi.iter().flat_map(|b| &b[4..]));
        riordinata.extend(coda);
        Self {
            quote: piega_16(&valori, QUOTE_LATO),
            foto: riordinata,
            resto,
        }
    }

    fn apri(self) -> Tassello {
        let Self { quote, foto, resto } = self;
        let mut tassello = resto;
        tassello.quote.valori = spiega_16(&quote, QUOTE_LATO);
        let blocchi = foto.len() / 8;
        let mut bc1 = Vec::with_capacity(foto.len());
        for b in 0..blocchi {
            bc1.extend_from_slice(&foto[b * 4..b * 4 + 4]);
            bc1.extend_from_slice(&foto[(blocchi + b) * 4..(blocchi + b) * 4 + 4]);
        }
        bc1.extend_from_slice(&foto[blocchi * 8..]);
        crate::foto::completa(&mut bc1);
        tassello.foto_bc1 = bc1;
        tassello
    }
}

/// Comprime i tasselli su tutti i processori; il risultato è nello stesso ordine e non dipende da quanti sono.
fn comprimi_tasselli(tasselli: &[&(IdTassello, bool, Tassello)]) -> std::io::Result<Vec<Vec<u8>>> {
    let quanti = std::thread::available_parallelism().map_or(1, |n| n.get());
    let pezzo = tasselli.len().div_ceil(quanti).max(1);
    std::thread::scope(|s| {
        let lavori: Vec<_> = tasselli
            .chunks(pezzo)
            .map(|t| {
                s.spawn(move || {
                    t.iter()
                        .map(|(_, _, t)| comprimi(&TasselloSuDisco::da(t)))
                        .collect::<std::io::Result<Vec<_>>>()
                })
            })
            .collect();
        let mut tutti = Vec::with_capacity(tasselli.len());
        for l in lavori {
            let pezzi = l
                .join()
                .map_err(|_| std::io::Error::other("compressione interrotta"))??;
            tutti.extend(pezzi);
        }
        Ok(tutti)
    })
}

/// Scrive un pacchetto. Gli stessi dati danno sempre lo stesso file, byte per byte.
/// Si scrive in un file provvisorio e si rinomina alla fine: un'interruzione non lascia mai un pacchetto a metà.
pub fn scrivi(
    percorso: &Path,
    regione: &Regione,
    tasselli: &[(IdTassello, bool, Tassello)],
) -> Result<u64, Errore> {
    let disco = |e| Errore::Disco(percorso.to_path_buf(), e);
    let blocco_regione = comprimi(&RegioneSuDisco::da(regione)).map_err(disco)?;
    let mut ordinati: Vec<_> = tasselli.iter().collect();
    ordinati.sort_by_key(|t| (t.0.iz, t.0.ix));

    let mut corpo = blocco_regione.clone();
    let mut voci = Vec::with_capacity(ordinati.len());
    let blocchi = comprimi_tasselli(&ordinati).map_err(disco)?;
    for ((id, cuore, _), blocco) in ordinati.into_iter().zip(blocchi) {
        voci.push((
            VoceIndice {
                id: *id,
                inizio: corpo.len() as u64,
                lunghezza: blocco.len() as u32,
                cuore: *cuore,
            },
            impronta(&blocco),
        ));
        corpo.extend_from_slice(&blocco);
    }
    let mut indice = Indice {
        regione: (0, blocco_regione.len() as u32, impronta(&blocco_regione)),
        tasselli: voci,
        lunghezza_file: 0,
    };
    scrivi_file(percorso, &mut indice, &corpo)
}

/// Mette insieme testa, indice e corpo in un file provvisorio, poi lo scambia con quello vero.
fn scrivi_file(percorso: &Path, indice: &mut Indice, corpo: &[u8]) -> Result<u64, Errore> {
    let disco = |e| Errore::Disco(percorso.to_path_buf(), e);
    // le posizioni nel file dipendono dalla lunghezza dell'indice: si contano dall'inizio del corpo
    indice.lunghezza_file = corpo.len() as u64;
    let byte_indice = comprimi(indice).map_err(disco)?;

    let provvisorio = percorso.with_extension("sgr.parziale");
    let mut file = File::create(&provvisorio).map_err(disco)?;
    file.write_all(FIRMA).map_err(disco)?;
    file.write_all(&VERSIONE_FORMATO.to_le_bytes())
        .map_err(disco)?;
    file.write_all(&(byte_indice.len() as u32).to_le_bytes())
        .map_err(disco)?;
    file.write_all(&impronta(&byte_indice)).map_err(disco)?;
    file.write_all(&byte_indice).map_err(disco)?;
    file.write_all(corpo).map_err(disco)?;
    file.sync_all().map_err(disco)?;
    drop(file);
    std::fs::rename(&provvisorio, percorso).map_err(disco)?;
    Ok(44 + byte_indice.len() as u64 + corpo.len() as u64)
}

/// Un pacchetto aperto. Si può usare da più thread: ogni lettura prende il suo pezzo di file.
pub struct Pacchetto {
    percorso: PathBuf,
    file: Mutex<File>,
    corpo: u64,
    regione: (u64, u32, [u8; 32]),
    voci: HashMap<IdTassello, (VoceIndice, [u8; 32])>,
}

impl Pacchetto {
    /// Apre un pacchetto e ne controlla firma, versione, indice e lunghezza.
    pub fn apri(percorso: &Path) -> Result<Self, Errore> {
        let disco = |e| Errore::Disco(percorso.to_path_buf(), e);
        let rovinato = || Errore::Rovinato(percorso.to_path_buf());
        let mut file = File::open(percorso).map_err(disco)?;
        let lunghezza = file.metadata().map_err(disco)?.len();
        let mut testa = [0u8; 44];
        file.read_exact(&mut testa).map_err(|_| rovinato())?;
        if &testa[0..4] != FIRMA {
            return Err(Errore::FirmaSbagliata(percorso.to_path_buf()));
        }
        let numero =
            |i: usize| u32::from_le_bytes([testa[i], testa[i + 1], testa[i + 2], testa[i + 3]]);
        if numero(4) != VERSIONE_FORMATO {
            return Err(Errore::Versione {
                file: percorso.to_path_buf(),
                trovata: numero(4),
                voluta: VERSIONE_FORMATO,
            });
        }
        let lunghezza_indice = numero(8) as u64;
        if 44 + lunghezza_indice > lunghezza {
            return Err(rovinato());
        }
        let mut byte_indice = vec![0u8; lunghezza_indice as usize];
        file.read_exact(&mut byte_indice).map_err(|_| rovinato())?;
        if impronta(&byte_indice) != testa[12..44] {
            return Err(rovinato());
        }
        let indice: Indice = apri_blocco(&byte_indice).ok_or_else(rovinato)?;
        let corpo = 44 + lunghezza_indice;
        if corpo + indice.lunghezza_file != lunghezza {
            return Err(rovinato());
        }
        Ok(Self {
            percorso: percorso.to_path_buf(),
            file: Mutex::new(file),
            corpo,
            regione: indice.regione,
            voci: indice.tasselli.into_iter().map(|v| (v.0.id, v)).collect(),
        })
    }

    /// Un blocco compresso, controllato.
    fn byte_blocco(
        &self,
        inizio: u64,
        lunghezza: u32,
        attesa: &[u8; 32],
    ) -> Result<Vec<u8>, Errore> {
        let mut byte = vec![0u8; lunghezza as usize];
        {
            let mut file = self
                .file
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            file.seek(SeekFrom::Start(self.corpo + inizio))
                .and_then(|_| file.read_exact(&mut byte))
                .map_err(|e| Errore::Disco(self.percorso.clone(), e))?;
        }
        if &impronta(&byte) != attesa {
            return Err(Errore::Rovinato(self.percorso.clone()));
        }
        Ok(byte)
    }

    fn leggi_blocco<T: for<'a> bitcode::Decode<'a>>(
        &self,
        inizio: u64,
        lunghezza: u32,
        attesa: &[u8; 32],
    ) -> Result<T, Errore> {
        let byte = self.byte_blocco(inizio, lunghezza, attesa)?;
        apri_blocco(&byte).ok_or_else(|| Errore::Rovinato(self.percorso.clone()))
    }

    pub fn regione(&self) -> Result<Regione, Errore> {
        let r: RegioneSuDisco =
            self.leggi_blocco(self.regione.0, self.regione.1, &self.regione.2)?;
        Ok(r.apri())
    }

    pub fn voci(&self) -> impl Iterator<Item = &VoceIndice> {
        self.voci.values().map(|v| &v.0)
    }

    pub fn contiene(&self, id: IdTassello) -> bool {
        self.voci.contains_key(&id)
    }

    pub fn tassello(&self, id: IdTassello) -> Result<Tassello, Errore> {
        let (voce, attesa) = self
            .voci
            .get(&id)
            .ok_or_else(|| Errore::TasselloMancante(self.percorso.clone()))?;
        let t: TasselloSuDisco = self.leggi_blocco(voce.inizio, voce.lunghezza, attesa)?;
        Ok(t.apri())
    }

    /// Scrive un altro pacchetto con solo una parte dei tasselli. Delle foto resta solo il livello pieno: gli
    /// altri si rifanno aprendo ([`crate::foto`]). Il blocco della regione resta intero.
    pub fn riduci(
        &self,
        uscita: &Path,
        tieni: impl Fn(&VoceIndice) -> bool,
    ) -> Result<u64, Errore> {
        let disco = |e| Errore::Disco(uscita.to_path_buf(), e);
        let mut corpo = self.byte_blocco(self.regione.0, self.regione.1, &self.regione.2)?;
        let mut voci: Vec<_> = self
            .voci
            .values()
            .filter(|v| tieni(&v.0))
            .copied()
            .collect();
        voci.sort_by_key(|v| (v.0.id.iz, v.0.id.ix));
        let mut tasselli = Vec::with_capacity(voci.len());
        for (v, _) in &voci {
            let mut t = self.tassello(v.id)?;
            t.foto_bc1.truncate(crate::foto::BYTE_PIENO);
            tasselli.push((v.id, v.cuore, t));
        }
        let ordinati: Vec<_> = tasselli.iter().collect();
        for ((v, impronta_nuova), blocco) in voci
            .iter_mut()
            .zip(comprimi_tasselli(&ordinati).map_err(disco)?)
        {
            v.inizio = corpo.len() as u64;
            v.lunghezza = blocco.len() as u32;
            *impronta_nuova = impronta(&blocco);
            corpo.extend_from_slice(&blocco);
        }
        let mut indice = Indice {
            regione: (0, self.regione.1, self.regione.2),
            tasselli: voci,
            lunghezza_file: 0,
        };
        scrivi_file(uscita, &mut indice, &corpo)
    }

    /// Controlla tutti i blocchi (dopo uno scaricamento, prima di usare il pacchetto).
    pub fn verifica(&self) -> Result<(), Errore> {
        self.regione()?;
        for id in self.voci.keys() {
            self.tassello(*id)?;
        }
        Ok(())
    }
}

/// Scrive un valore qualsiasi compresso (per file piccoli come l'orizzonte del cantone).
pub fn scrivi_valore<T: bitcode::Encode>(percorso: &Path, valore: &T) -> Result<(), Errore> {
    let disco = |e| Errore::Disco(percorso.to_path_buf(), e);
    let byte = comprimi(valore).map_err(disco)?;
    let mut tutto = impronta(&byte).to_vec();
    tutto.extend_from_slice(&byte);
    std::fs::write(percorso, tutto).map_err(disco)
}

/// Legge un valore scritto con [`scrivi_valore`].
pub fn leggi_valore<T: for<'a> bitcode::Decode<'a>>(percorso: &Path) -> Result<T, Errore> {
    let tutto = std::fs::read(percorso).map_err(|e| Errore::Disco(percorso.to_path_buf(), e))?;
    let rovinato = || Errore::Rovinato(percorso.to_path_buf());
    if tutto.len() < 32 || impronta(&tutto[32..]) != tutto[..32] {
        return Err(rovinato());
    }
    apri_blocco(&tutto[32..]).ok_or_else(rovinato)
}

#[cfg(test)]
mod prove {
    use super::*;

    fn cartella(nome: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("sg_dati_{nome}_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    fn esempio() -> (Regione, Vec<(IdTassello, bool, Tassello)>) {
        let regione = Regione {
            id: "R_PROVA".into(),
            livello_lago: 193.3,
            ..Default::default()
        };
        let tasselli = (0..4)
            .map(|i| {
                let t = Tassello {
                    bosco: vec![i as u8; 100],
                    ..Default::default()
                };
                (IdTassello::new(i, -i), true, t)
            })
            .collect();
        (regione, tasselli)
    }

    #[test]
    fn scrive_e_rilegge_uguale() {
        let c = cartella("giro");
        let (r, t) = esempio();
        let (a, b) = (c.join("a.sgr"), c.join("b.sgr"));
        scrivi(&a, &r, &t).unwrap();
        let mut al_contrario = t.clone();
        al_contrario.reverse();
        scrivi(&b, &r, &al_contrario).unwrap();
        assert_eq!(
            std::fs::read(&a).unwrap(),
            std::fs::read(&b).unwrap(),
            "stessi dati, stesso file"
        );
        let p = Pacchetto::apri(&a).unwrap();
        assert_eq!(p.regione().unwrap().id, "R_PROVA");
        assert_eq!(p.tassello(IdTassello::new(2, -2)).unwrap().bosco[0], 2);
        assert!(p.verifica().is_ok());
        assert!(matches!(
            p.tassello(IdTassello::new(9, 9)),
            Err(Errore::TasselloMancante(_))
        ));
    }

    #[test]
    fn un_pacchetto_ridotto_ha_gli_stessi_blocchi() {
        let c = cartella("ridotto");
        let (r, t) = esempio();
        let (a, b, d) = (c.join("a.sgr"), c.join("b.sgr"), c.join("d.sgr"));
        scrivi(&a, &r, &t).unwrap();
        let p = Pacchetto::apri(&a).unwrap();
        p.riduci(&b, |v| v.id.ix < 2).unwrap();
        // come se si fosse scritto solo quello
        scrivi(&d, &r, &t[..2]).unwrap();
        assert_eq!(std::fs::read(&b).unwrap(), std::fs::read(&d).unwrap());
        let q = Pacchetto::apri(&b).unwrap();
        assert!(q.verifica().is_ok() && q.voci().count() == 2);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn i_livelli_della_foto_si_rifanno_aprendo() {
        let c = cartella("livelli");
        // una sfumatura: colori veri, non blocchi a caso
        let rgba: Vec<u8> = (0..256 * 256u32)
            .flat_map(|i| [(i % 256) as u8, 120, 90, 255])
            .collect();
        let mut foto = vec![0; crate::foto::BYTE_PIENO];
        let parametri = texpresso::Params::default();
        texpresso::Format::Bc1.compress(&rgba, 256, 256, parametri, &mut foto);
        let t = Tassello {
            foto_bc1: foto.clone(),
            ..Default::default()
        };
        let id = IdTassello::new(0, 0);
        let (a, b) = (c.join("a.sgr"), c.join("b.sgr"));
        scrivi(&a, &Regione::default(), &[(id, true, t)]).unwrap();
        Pacchetto::apri(&a).unwrap().riduci(&b, |_| true).unwrap();
        let f = Pacchetto::apri(&b).unwrap().tassello(id).unwrap().foto_bc1;
        assert_eq!(f.len(), 43_688);
        assert_eq!(f[..foto.len()], foto);
        // l'ultimo livello, 4 x 4: a sinistra scuro di rosso, a destra chiaro
        let mut punti = vec![0; 64];
        texpresso::Format::Bc1.decompress(&f[43_680..], 4, 4, &mut punti);
        assert!(punti[0] < 60 && punti[12] > 190, "{punti:?}");
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn quote_e_foto_tornano_identiche() {
        let c = cartella("quote");
        let valori: Vec<u16> = (0..QUOTE_LATO * QUOTE_LATO)
            .map(|i| (i as u16).wrapping_mul(40_503) ^ (i as u16 >> 3))
            .collect();
        let t = Tassello {
            quote: crate::formato::Quote {
                base: 193.25,
                scala: 1.0 / 64.0,
                valori: valori.clone(),
            },
            foto_bc1: (0..43_691u32).map(|i| (i * 7 + i / 5) as u8).collect(),
            ..Default::default()
        };
        let f = c.join("q.sgr");
        let id = IdTassello::new(3, 4);
        let caso = |k: usize| (k as u32).wrapping_mul(2_654_435_761) >> 13;
        let regione = Regione {
            lontano: crate::formato::Orizzonte {
                colonne: 31,
                righe: 17,
                quote: (0..31 * 17).map(|k| caso(k) as u16).collect(),
                colori: (0..31 * 17 * 3).map(|k| caso(k) as u8).collect(),
                bosco: (0..31 * 17).map(|k| caso(k + 9) as u8).collect(),
                ..Default::default()
            },
            ..Default::default()
        };
        scrivi(&f, &regione, &[(id, false, t.clone())]).unwrap();
        let p = Pacchetto::apri(&f).unwrap();
        let l = p.regione().unwrap().lontano;
        assert_eq!(l.quote, regione.lontano.quote);
        assert_eq!(l.colori, regione.lontano.colori);
        assert_eq!(l.bosco, regione.lontano.bosco);
        let r = p.tassello(id).unwrap();
        assert_eq!(r.quote.valori, valori);
        assert_eq!(r.foto_bc1, t.foto_bc1);
        assert_eq!((r.quote.base, r.quote.scala), (193.25, 1.0 / 64.0));
    }

    #[test]
    fn un_file_a_meta_o_rovinato_non_si_apre() {
        let c = cartella("rotto");
        let (r, t) = esempio();
        let a = c.join("a.sgr");
        scrivi(&a, &r, &t).unwrap();
        let buono = std::fs::read(&a).unwrap();
        std::fs::write(&a, &buono[..buono.len() - 5]).unwrap();
        assert!(matches!(Pacchetto::apri(&a), Err(Errore::Rovinato(_))));
        let mut storto = buono.clone();
        let ultimo = storto.len() - 3;
        storto[ultimo] ^= 0xff;
        std::fs::write(&a, &storto).unwrap();
        assert!(matches!(
            Pacchetto::apri(&a).unwrap().verifica(),
            Err(Errore::Rovinato(_))
        ));
    }
}
