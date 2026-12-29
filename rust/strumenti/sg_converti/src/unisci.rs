//! Cuciture tra regioni vicine.
//!
//! Ogni regione si converte da sola, ma ha 4 km di margine in comune con le vicine. Il gioco passa dall'una all'altra sul
//! bordo del cuore: lì terreno e strade devono avere le stesse quote. Qui, in una fascia di 248 m per parte attorno a quel
//! bordo, le quote diventano la media delle regioni che si sovrappongono, con pesi che sfumano da una all'altra. Tutte le
//! regioni fanno lo stesso conto con gli stessi numeri, quindi il risultato è identico da una parte e dall'altra; dove le
//! regioni sono già d'accordo non cambia niente, e rifarlo una seconda volta non cambia più nulla.

use crate::asfalto;
use crate::controlli::{apri_tutto, ricomponi};
use crate::griglia::{Griglia, IGNOTO, UNITA, a_interi, nel_cuore};
use crate::lontano;
use anyhow::{Context, Result, ensure};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{PASSO_QUOTE, QUOTE_LATO, Regione, Strada};
use sg_dati::pacchetto::{Pacchetto, scrivi};
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// Mezza larghezza della fascia (metri): 62 passi della griglia, meno di un tassello.
const FASCIA: f64 = 248.0;
/// Celle della griglia dei tasselli per lato, senza il bordo in più.
const PASSI: i64 = 125;
/// Lato delle caselle per cercare le strade.
const CASELLA: f64 = 50.0;

/// Spostamenti più piccoli di mezzo centimetro non si fanno: i punti della stessa strada non cadono negli stessi posti
/// nelle due regioni, quindi un resto c'è sempre.
const UGUALI: f64 = 0.005;

/// Un pezzo di strada della fascia: numero della strada, punto da cui parte.
type Pezzi = HashMap<(i32, i32), Vec<(u32, u32)>>;

struct Vicina {
    percorso: PathBuf,
    regione: Regione,
    /// Quote intere dei tasselli che toccano la fascia.
    quote: HashMap<IdTassello, Vec<i32>>,
    /// Foto, bosco e uso del suolo degli stessi tasselli, ridotti a un numero per confrontarli.
    aspetto: HashMap<IdTassello, u64>,
    pezzi: Pezzi,
}

/// Peso di una regione in un punto: 1 dentro il cuore, 0 fuori, sfumato nella fascia. La somma su un mosaico di cuori è 1.
fn peso(cuore: [f64; 4], x: f64, z: f64) -> f64 {
    let s = |d: f64| {
        let t = ((d + FASCIA) / (2.0 * FASCIA)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    s((x - cuore[0]).min(cuore[1] - x)) * s((z - cuore[2]).min(cuore[3] - z))
}

/// Distanza dal bordo del cuore (positiva dentro e fuori), per scegliere cosa sta nella fascia.
fn dal_bordo(cuore: [f64; 4], x: f64, z: f64) -> f64 {
    let fuori = |v: f64, a: f64, b: f64| (a - v).max(v - b);
    let (dx, dz) = (fuori(x, cuore[0], cuore[1]), fuori(z, cuore[2], cuore[3]));
    dx.max(dz).abs()
}

fn casella(x: f64, z: f64) -> (i32, i32) {
    ((x / CASELLA).floor() as i32, (z / CASELLA).floor() as i32)
}

impl Vicina {
    fn apri(percorso: &Path) -> Result<Self> {
        let p = Pacchetto::apri(percorso)?;
        let regione = p.regione()?;
        ensure!(
            p.voci().count() == crate::griglia::tasselli_in(regione.area).len(),
            "{} è un pacchetto ridotto: le cuciture si fanno prima di ridurre",
            percorso.display()
        );
        let (mut quote, mut aspetto) = (HashMap::new(), HashMap::new());
        for v in p.voci() {
            let (x, z) = v.id.centro();
            if dal_bordo(regione.cuore, x, z) < LATO_TASSELLO {
                let t = p.tassello(v.id)?;
                quote.insert(v.id, a_interi(&t.quote));
                let mut h = DefaultHasher::new();
                (&t.foto_bc1, &t.bosco, &t.uso).hash(&mut h);
                aspetto.insert(v.id, h.finish());
            }
        }
        let mut pezzi: Pezzi = HashMap::new();
        for (s, strada) in regione.strade.iter().enumerate() {
            for (i, w) in strada.punti.windows(2).enumerate() {
                if dal_bordo(regione.cuore, w[0][0], w[0][2]) > FASCIA + CASELLA {
                    continue;
                }
                let (a, b) = (casella(w[0][0], w[0][2]), casella(w[1][0], w[1][2]));
                for cx in a.0.min(b.0)..=a.0.max(b.0) {
                    for cz in a.1.min(b.1)..=a.1.max(b.1) {
                        pezzi
                            .entry((cx, cz))
                            .or_default()
                            .push((s as u32, i as u32));
                    }
                }
            }
        }
        Ok(Self {
            percorso: percorso.to_path_buf(),
            regione,
            quote,
            aspetto,
            pezzi,
        })
    }

    /// Quota intera nel punto (colonna, riga) della griglia da 4 m di tutto il cantone.
    fn quota(&self, c: i64, r: i64) -> Option<i32> {
        let id = IdTassello::new(c.div_euclid(PASSI) as i32, r.div_euclid(PASSI) as i32);
        let i = (r.rem_euclid(PASSI) as usize + 1) * QUOTE_LATO + c.rem_euclid(PASSI) as usize + 1;
        self.quote.get(&id).map(|q| q[i])
    }

    /// Quota e larghezza della stessa strada in questa regione, cercata nel punto `p` dove è larga `larga`.
    ///
    /// Una via è fatta di più tratti con lo stesso nome e larghezze diverse, che nei nodi si toccano: tra i pezzi entro
    /// mezzo metro vale quello più simile per posizione, quota e larghezza insieme, non il primo che si trova.
    fn strada_in(&self, altra: &Strada, p: [f64; 3], larga: f64) -> Option<(f64, f64)> {
        let mut migliore: Option<(f64, f64, f64)> = None;
        let (cx, cz) = casella(p[0], p[2]);
        for k in 0..9 {
            let Some(pezzi) = self.pezzi.get(&(cx + k % 3 - 1, cz + k / 3 - 1)) else {
                continue;
            };
            for &(s, i) in pezzi {
                let strada = &self.regione.strade[s as usize];
                if (
                    strada.tipo,
                    strada.ponte,
                    strada.galleria,
                    strada.riempimento,
                ) != (altra.tipo, altra.ponte, altra.galleria, altra.riempimento)
                    || strada.nome != altra.nome
                {
                    continue;
                }
                let i = i as usize;
                let (a, b) = (strada.punti[i], strada.punti[i + 1]);
                let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                let l = dx * dx + dz * dz;
                let t = if l > 0.0 {
                    (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let d = (p[0] - a[0] - dx * t).hypot(p[2] - a[2] - dz * t);
                let y = a[1] + (b[1] - a[1]) * t;
                if d > 0.5 || (y - p[1]).abs() > 3.0 {
                    continue;
                }
                let (w0, w1) = (
                    strada.larghezza_in(i) as f64,
                    strada.larghezza_in(i + 1) as f64,
                );
                let w = w0 + (w1 - w0) * t;
                let diversa = d + (y - p[1]).abs() + (w - larga).abs();
                if migliore.is_none_or(|m| diversa < m.0) {
                    migliore = Some((diversa, y, w));
                }
            }
        }
        migliore.map(|m| (m.1, m.2))
    }
}

/// Punti della griglia nella fascia tra la regione `io` e almeno un'altra.
fn punti_della_fascia(regioni: &[Vicina], io: usize) -> Vec<(i64, i64)> {
    let qui = &regioni[io];
    let mut punti = Vec::new();
    let mut tasselli: Vec<_> = qui.quote.keys().copied().collect();
    tasselli.sort();
    for id in tasselli {
        // anche l'ultima riga e colonna: al bordo della regione non c'è un tassello dopo che le tenga
        for r in 0..=PASSI {
            for c in 0..=PASSI {
                let (c, r) = (id.ix as i64 * PASSI + c, id.iz as i64 * PASSI + r);
                if qui.quota(c, r).is_none() {
                    continue;
                }
                let (x, z) = (c as f64 * PASSO_QUOTE, r as f64 * PASSO_QUOTE);
                let altri = regioni.iter().enumerate().any(|(k, v)| {
                    k != io && peso(v.regione.cuore, x, z) > 0.0 && v.quota(c, r).is_some()
                });
                if altri && peso(qui.regione.cuore, x, z) > 0.0 {
                    punti.push((c, r));
                }
            }
        }
    }
    punti.sort_unstable();
    punti.dedup();
    punti
}

/// Le strade della regione `io` con quote e larghezze sfumate nella fascia. `None` se non cambia niente.
fn strade_unite(regioni: &[Vicina], io: usize) -> Option<Vec<Strada>> {
    let mut strade = regioni[io].regione.strade.clone();
    let mut cambiati = 0;
    for strada in &mut strade {
        let originale = strada.clone();
        for (i, p) in originale.punti.iter().enumerate() {
            if dal_bordo(regioni[io].regione.cuore, p[0], p[2]) > FASCIA {
                continue;
            }
            let mia = (p[1], originale.larghezza_in(i) as f64);
            let (mut somma, mut y, mut w) = (0.0, 0.0, 0.0);
            for (k, v) in regioni.iter().enumerate() {
                let f = peso(v.regione.cuore, p[0], p[2]);
                if f <= 0.0 {
                    continue;
                }
                let Some(sua) = (if k == io {
                    Some(mia)
                } else {
                    v.strada_in(&originale, *p, mia.1)
                }) else {
                    continue;
                };
                somma += f;
                y += f * sua.0;
                w += f * sua.1;
            }
            if somma <= 0.0 {
                continue;
            }
            let (y, w) = (y / somma, w / somma);
            if (y - mia.0).abs() < UGUALI && (w - mia.1).abs() < UGUALI {
                continue;
            }
            strada.punti[i][1] = y;
            if (w - mia.1).abs() > UGUALI / 10.0 {
                if strada.larghezze.is_empty() {
                    strada.larghezze = vec![strada.larghezza; strada.punti.len()];
                }
                strada.larghezze[i] = w as f32;
            }
            cambiati += 1;
        }
    }
    (cambiati > 0).then_some(strade)
}

/// Quanto due regioni sono diverse nella fascia comune.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Differenze {
    pub punti: usize,
    pub diversi: usize,
    pub peggio_terreno: f64,
    pub punti_strada: usize,
    /// Punti di strada proprio sul confine (entro 10 m) che nell'altra regione non ci sono.
    pub senza_compagna: usize,
    pub peggio_strada: f64,
    /// Tasselli ai due lati del confine presenti in due regioni, e quanti hanno foto, bosco o uso del suolo diversi.
    pub tasselli: usize,
    pub aspetto_diverso: usize,
}

fn confronta(regioni: &[Vicina]) -> Differenze {
    let mut d = Differenze::default();
    for io in 0..regioni.len() {
        for (c, r) in punti_della_fascia(regioni, io) {
            let mia = regioni[io].quota(c, r);
            let (x, z) = (c as f64 * PASSO_QUOTE, r as f64 * PASSO_QUOTE);
            for v in &regioni[io + 1..] {
                let (Some(a), Some(b)) = (mia, v.quota(c, r)) else {
                    continue;
                };
                if peso(v.regione.cuore, x, z) <= 0.0 {
                    continue;
                }
                d.punti += 1;
                d.diversi += usize::from(a != b);
                d.peggio_terreno = d.peggio_terreno.max((a - b).abs() as f64 / UNITA);
            }
        }
        for (id, mio) in &regioni[io].aspetto {
            let (x, z) = id.centro();
            for v in &regioni[io + 1..] {
                let confine = [&regioni[io], v].iter().all(|v| {
                    let c = v.regione.cuore;
                    let fuori = |v: f64, a: f64, b: f64| (a - v).max(v - b);
                    fuori(x, c[0], c[1]).max(fuori(z, c[2], c[3])) < LATO_TASSELLO
                });
                if let (true, Some(suo)) = (confine, v.aspetto.get(id)) {
                    d.tasselli += 1;
                    d.aspetto_diverso += usize::from(mio != suo);
                }
            }
        }
        for strada in &regioni[io].regione.strade {
            for (i, p) in strada.punti.iter().enumerate() {
                for (k, v) in regioni.iter().enumerate() {
                    // il confine è vero solo dove si passa da un cuore all'altro
                    let passaggio = [io, k]
                        .iter()
                        .all(|&q| peso(regioni[q].regione.cuore, p[0], p[2]) > 0.0);
                    if k == io || !passaggio || dal_bordo(v.regione.cuore, p[0], p[2]) > 10.0 {
                        continue;
                    }
                    d.punti_strada += 1;
                    match v.strada_in(strada, *p, strada.larghezza_in(i) as f64) {
                        Some((y, _)) => d.peggio_strada = d.peggio_strada.max((y - p[1]).abs()),
                        None => d.senza_compagna += 1,
                    }
                }
            }
        }
    }
    d
}

fn stampa(quando: &str, d: &Differenze) {
    println!(
        "   {quando}: terreno diverso in {} punti su {} (al massimo {:.2} m); strade sul confine: {} punti, {} senza \
         compagna, scalino massimo {:.3} m; foto e suolo diversi in {} tasselli su {}",
        d.diversi,
        d.punti,
        d.peggio_terreno,
        d.punti_strada,
        d.senza_compagna,
        d.peggio_strada,
        d.aspetto_diverso,
        d.tasselli
    );
}

/// Unisce tutte le regioni `.sgr` di una cartella. Ritorna vero se alla fine le cuciture combaciano.
/// Con `solo_controllo` non scrive niente.
pub fn unisci(cartella: &Path, solo_controllo: bool) -> Result<bool> {
    let mut elenco: Vec<_> = std::fs::read_dir(cartella)
        .with_context(|| format!("non leggo {}", cartella.display()))?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sgr"))
        .collect();
    // l'ordine è quello dei nomi: le somme si fanno sempre nello stesso ordine e danno sempre lo stesso risultato
    elenco.sort();
    let mut regioni = elenco
        .iter()
        .map(|p| Vicina::apri(p).with_context(|| format!("apro {}", p.display())))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        regioni.len() > 1,
        "servono almeno due regioni nella cartella"
    );
    println!("{} regioni", regioni.len());
    let prima = confronta(&regioni);
    stampa("prima", &prima);
    if !solo_controllo {
        for (k, scritta) in applica(&mut regioni)? {
            println!("   {}: {scritta}", regioni[k].regione.id);
        }
        regioni = elenco
            .iter()
            .map(|p| Vicina::apri(p))
            .collect::<Result<_>>()?;
        stampa("dopo", &confronta(&regioni));
    }
    let d = confronta(&regioni);
    let bene = d.diversi == 0 && d.peggio_strada < 0.02;
    println!(
        "{}",
        if bene {
            "CUCITURE A POSTO"
        } else {
            "CUCITURE DA RIFARE"
        }
    );
    Ok(bene)
}

/// Calcola le quote comuni e riscrive i pacchetti che cambiano.
fn applica(regioni: &mut [Vicina]) -> Result<Vec<(usize, String)>> {
    // 1) strade, tutte calcolate dai dati di partenza
    let nuove: Vec<_> = (0..regioni.len())
        .map(|i| strade_unite(regioni, i))
        .collect();
    // 2) terreno: media pesata, poi la regola "sotto l'asfalto" con le strade nuove di ogni regione
    let mut proposte: Vec<BTreeMap<(i64, i64), i32>> = Vec::new();
    for io in 0..regioni.len() {
        let mut quote = BTreeMap::new();
        for (c, r) in punti_della_fascia(regioni, io) {
            let (x, z) = (c as f64 * PASSO_QUOTE, r as f64 * PASSO_QUOTE);
            let (mut somma, mut totale) = (0.0, 0.0);
            for v in regioni.iter() {
                let f = peso(v.regione.cuore, x, z);
                if let (true, Some(q)) = (f > 0.0, v.quota(c, r)) {
                    somma += f * q as f64;
                    totale += f;
                }
            }
            if totale > 0.0 {
                // un soffio in più: dove le regioni sono d'accordo la media non deve scendere di un'unità per arrotondamento
                quote.insert((c, r), (somma / totale + 1e-6).floor() as i32);
            }
        }
        proposte.push(quote);
    }
    for (v, strade) in regioni.iter_mut().zip(nuove.iter()) {
        if let Some(s) = strade {
            v.regione.strade.clone_from(s);
        }
    }
    for (io, quote) in proposte.iter_mut().enumerate() {
        let cambia = nuove[io].is_some()
            || quote
                .iter()
                .any(|(&(c, r), &q)| regioni[io].quota(c, r) != Some(q));
        if !cambia {
            continue;
        }
        let (mut g, sposta) = griglia_della_fascia(&regioni[io], quote);
        asfalto::correggi(&mut g, &regioni[io].regione);
        for (&(c, r), q) in quote.iter_mut() {
            let i = (r - sposta.1) as usize * g.colonne + (c - sposta.0) as usize;
            *q = (*q).min(g.quote[i]);
        }
    }
    // 3) la correzione può essere diversa da una regione all'altra: vale la più bassa, per tutte
    let mut comune: HashMap<(i64, i64), i32> = HashMap::new();
    for quote in &proposte {
        for (&k, &q) in quote {
            comune
                .entry(k)
                .and_modify(|v| *v = (*v).min(q))
                .or_insert(q);
        }
    }
    // 4) riscrittura
    let mut scritte = Vec::new();
    for (io, v) in regioni.iter().enumerate() {
        let cambi: Vec<_> = proposte[io]
            .keys()
            .filter_map(|&(c, r)| {
                let q = comune[&(c, r)];
                (v.quota(c, r) != Some(q)).then_some((c, r, q))
            })
            .collect();
        if cambi.is_empty() && nuove[io].is_none() {
            scritte.push((io, "già a posto, non toccata".to_string()));
            continue;
        }
        riscrivi(v, &cambi)?;
        scritte.push((
            io,
            format!("riscritta, {} punti del terreno cambiati", cambi.len()),
        ));
    }
    Ok(scritte)
}

/// Una griglia che copre la regione, con le quote dei tasselli della fascia e quelle nuove (il resto è ignoto).
fn griglia_della_fascia(v: &Vicina, nuove: &BTreeMap<(i64, i64), i32>) -> (Griglia, (i64, i64)) {
    let a = v.regione.area;
    let n = |m: f64| (m / PASSO_QUOTE).round() as i64;
    let sposta = (n(a[0]), n(a[2]));
    let (colonne, righe) = (
        (n(a[1]) - sposta.0 + 1) as usize,
        (n(a[3]) - sposta.1 + 1) as usize,
    );
    let mut g = Griglia {
        colonne,
        righe,
        x0: a[0],
        z0: a[2],
        quote: vec![IGNOTO; colonne * righe],
    };
    for (id, quote) in &v.quote {
        for r in 0..=PASSI {
            for c in 0..=PASSI {
                let (gc, gr) = (
                    id.ix as i64 * PASSI + c - sposta.0,
                    id.iz as i64 * PASSI + r - sposta.1,
                );
                if (0..colonne as i64).contains(&gc) && (0..righe as i64).contains(&gr) {
                    g.quote[gr as usize * colonne + gc as usize] =
                        quote[(r as usize + 1) * QUOTE_LATO + c as usize + 1];
                }
            }
        }
    }
    for (&(c, r), &q) in nuove {
        g.quote[(r - sposta.1) as usize * colonne + (c - sposta.0) as usize] = q;
    }
    (g, sposta)
}

fn riscrivi(v: &Vicina, cambi: &[(i64, i64, i32)]) -> Result<()> {
    let (_, mut tasselli) = apri_tutto(&v.percorso)?;
    let mut regione = v.regione.clone();
    // gli incroci stanno sulla quota della loro strada
    for i in &mut regione.incroci {
        if let Some(p) = i.bracci.first().and_then(|b| {
            regione
                .strade
                .get(b.strada as usize)?
                .punti
                .get(b.punto as usize)
        }) {
            i.centro[1] = p[1];
        }
    }
    let (mut g, diversi, _) = ricomponi(regione.area, &tasselli);
    ensure!(
        diversi == 0,
        "{} ha tasselli che non combaciano",
        v.percorso.display()
    );
    let n = |m: f64| (m / PASSO_QUOTE).round() as i64;
    for &(c, r, q) in cambi {
        let i = (r - n(regione.area[2])) as usize * g.colonne + (c - n(regione.area[0])) as usize;
        let colonna = (c - n(regione.area[0])) as usize;
        lontano::aggiorna(&mut regione.lontano, colonna, i / g.colonne, g.quote[i], q);
        g.quote[i] = q;
    }
    // il minimo tra le regioni può scendere appena sotto: la regola dell'asfalto vale ancora perché si è solo abbassato
    for (id, cuore, t) in &mut tasselli {
        t.quote = g.tassello(*id)?;
        *cuore = nel_cuore(*id, regione.cuore);
    }
    scrivi(&v.percorso, &regione, &tasselli)?;
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::griglia::tasselli_in;
    use sg_dati::formato::{MASCHERA_LATO, Tassello};

    /// Regione finta di 1 km di cuore e 1 km di margine; `sopra` alza terreno e strade, come farebbe una rete stradale diversa.
    fn regione(
        cartella: &Path,
        ix: i32,
        iz: i32,
        sopra: f64,
        strade: Option<Vec<Strada>>,
    ) -> PathBuf {
        let (x, z) = (ix as f64 * 1000.0, iz as f64 * 1000.0);
        let area = [x - 1000.0, x + 2000.0, z - 1000.0, z + 2000.0];
        let suolo = |x: f64, z: f64| 400.0 + x * 0.05 + (z * 0.01).sin() * 8.0 + sopra;
        let n = 751;
        let metri: Vec<f32> = (0..n * n)
            .map(|i| {
                suolo(
                    area[0] + (i % n) as f64 * 4.0,
                    area[2] + (i / n) as f64 * 4.0,
                ) as f32
            })
            .collect();
        let mut g = Griglia::da_metri(n, n, area[0], area[2], &metri).unwrap();
        // una strada da ovest a est e una da nord a sud, che attraversano tutti i confini
        let strada = |nome: &str, f: &dyn Fn(f64) -> [f64; 2]| Strada {
            nome: nome.into(),
            larghezza: 6.0,
            punti: (0..=6000)
                .map(|k| f(-1000.0 + k as f64 * 0.5 * 1.0 + if nome == "a" { x } else { z }))
                .map(|p| [p[0], suolo(p[0], p[1]) + 0.3, p[1]])
                .step_by(9)
                .collect(),
            ..Default::default()
        };
        let mut r = Regione {
            id: format!("R_{ix}_{iz}"),
            cuore: [x, x + 1000.0, z, z + 1000.0],
            area,
            strade: vec![
                strada("a", &|x| [x, 480.0 + (x * 0.01).sin() * 30.0]),
                strada("b", &|z| [510.0 + z * 0.02, z]),
            ],
            ..Default::default()
        };
        if let Some(s) = strade {
            r.strade = s;
        }
        asfalto::correggi(&mut g, &r);
        let suolo = crate::suolo::Suolo::calcola(&g, &g, &r, None);
        r.urbano = sg_dati::formato::Griglia80 {
            colonne: 1,
            righe: 1,
            densita: vec![0],
            genere: vec![0],
            ..Default::default()
        };
        r.lontano = lontano::calcola(&g, &vec![0.0; n * n], &suolo, None);
        let tasselli: Vec<_> = tasselli_in(area)
            .into_iter()
            .map(|id| {
                let t = Tassello {
                    quote: g.tassello(id).unwrap(),
                    bosco: vec![0; MASCHERA_LATO * MASCHERA_LATO],
                    uso: vec![0; MASCHERA_LATO * MASCHERA_LATO],
                    ..Default::default()
                };
                (id, nel_cuore(id, r.cuore), t)
            })
            .collect();
        let f = cartella.join(format!("{}.sgr", r.id));
        scrivi(&f, &r, &tasselli).unwrap();
        f
    }

    #[test]
    fn i_pesi_sommano_a_uno() {
        for (x, z) in [
            (1000.0, 500.0),
            (900.0, 1100.0),
            (1000.0, 1000.0),
            (760.0, 1240.0),
        ] {
            let somma: f64 = (0..4)
                .map(|k| {
                    let (a, b) = ((k % 2) as f64 * 1000.0, (k / 2) as f64 * 1000.0);
                    peso([a, a + 1000.0, b, b + 1000.0], x, z)
                })
                .sum();
            assert!((somma - 1.0).abs() < 1e-12, "{somma} in {x}, {z}");
        }
    }

    #[test]
    fn quattro_regioni_diverse_si_cuciono_e_la_seconda_volta_non_cambia_niente() {
        let c = std::env::temp_dir().join(format!("sg_unisci_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let file: Vec<PathBuf> = [(0, 0, 0.0), (1, 0, 0.6), (0, 1, -0.4), (1, 1, 0.25)]
            .into_iter()
            .map(|(x, z, s)| regione(&c, x, z, s, None))
            .collect();
        assert!(!unisci(&c, true).unwrap(), "prima ci sono scalini");
        let lontano = |f: &Path| {
            let p = Pacchetto::apri(f).unwrap();
            p.tassello(IdTassello::new(0, 0))
                .unwrap()
                .quote
                .altezza(60.0, 100.0)
        };
        let prima = lontano(&file[0]);
        assert!(unisci(&c, false).unwrap());
        assert_eq!(
            prima,
            lontano(&file[0]),
            "a più di 248 m dal confine non cambia"
        );
        for f in &file {
            assert!(crate::controlli::verifica(f).unwrap(), "{}", f.display());
        }
        // sul confine la quota sta a metà tra le due regioni
        let p = Pacchetto::apri(&file[0]).unwrap();
        let q = p
            .tassello(IdTassello::new(2, 0))
            .unwrap()
            .quote
            .altezza(0.0, 252.0);
        let atteso = 400.0 + 50.0 + (2.52f64).sin() * 8.0 + 0.3;
        assert!((q - atteso).abs() < 0.05, "{q} invece di {atteso}");
        let byte: Vec<_> = file.iter().map(|f| std::fs::read(f).unwrap()).collect();
        assert!(unisci(&c, false).unwrap());
        for (f, b) in file.iter().zip(byte) {
            assert!(
                std::fs::read(f).unwrap() == b,
                "la seconda volta {} è cambiato",
                f.display()
            );
        }
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn regioni_gia_uguali_non_si_toccano() {
        // la stessa via in tre tratti di larghezza diversa: nei nodi non bisogna confondere un tratto con l'altro
        let c = std::env::temp_dir().join(format!("sg_uguali_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let tratto = |da: f64, a: f64, larghezza: f32| Strada {
            nome: "Via Lunga".into(),
            larghezza,
            punti: (0..=40)
                .map(|k| da + (a - da) * k as f64 / 40.0)
                .map(|x| [x, 480.0 + x * 0.01, 500.0])
                .collect(),
            ..Default::default()
        };
        let strade = vec![
            tratto(700.0, 960.0, 5.0),
            tratto(960.0, 1040.0, 8.0),
            tratto(1040.0, 1300.0, 6.0),
        ];
        let file = [0, 1].map(|x| regione(&c, x, 0, 0.0, Some(strade.clone())));
        let prima = file.each_ref().map(|f| std::fs::read(f).unwrap());
        assert!(unisci(&c, false).unwrap());
        for (f, p) in file.iter().zip(prima) {
            assert!(std::fs::read(f).unwrap() == p, "{} è cambiato", f.display());
        }
        std::fs::remove_dir_all(&c).unwrap();
    }
}
