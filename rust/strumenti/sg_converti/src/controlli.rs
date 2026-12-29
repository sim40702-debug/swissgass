//! `sg_converti verifica`: rilegge un pacchetto e controlla che si possa usare senza sorprese.

use crate::asfalto;
use crate::foto::byte_attesi;
use crate::griglia::{Griglia, IGNOTO, a_interi, nel_cuore, tasselli_in};
use anyhow::{Context, Result};
use rayon::prelude::*;
use sg_dati::coord::IdTassello;
use sg_dati::formato::{
    MASCHERA_LATO, PASSO_QUOTE, QUOTE_LATO, Regione, SCALA_QUOTE, Strada, Tassello,
};
use sg_dati::pacchetto::Pacchetto;
use std::path::Path;

/// Errori trovati (con un esempio per tipo) e numeri da stampare.
#[derive(Default)]
pub struct Rapporto {
    pub errori: Vec<String>,
    pub righe: Vec<String>,
}

impl Rapporto {
    fn conta(&mut self, cosa: &str, quanti: usize, esempio: Option<String>) {
        if quanti > 0 {
            let e = esempio
                .map(|e| format!(" (per esempio {e})"))
                .unwrap_or_default();
            self.errori.push(format!("{cosa}: {quanti}{e}"));
        }
    }
    fn dico(&mut self, testo: String) {
        self.righe.push(testo);
    }
}

pub fn apri_tutto(percorso: &Path) -> Result<(Regione, Vec<(IdTassello, bool, Tassello)>)> {
    let p = Pacchetto::apri(percorso)?;
    let regione = p.regione()?;
    let mut voci: Vec<_> = p.voci().copied().collect();
    voci.sort_by_key(|v| (v.id.iz, v.id.ix));
    let tasselli = voci
        .into_par_iter()
        .map(|v| Ok((v.id, v.cuore, p.tassello(v.id)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok((regione, tasselli))
}

/// Ricompone il terreno dai tasselli. Il secondo valore conta i punti in comune con quote diverse.
pub fn ricomponi(
    area: [f64; 4],
    tasselli: &[(IdTassello, bool, Tassello)],
) -> (Griglia, usize, Option<String>) {
    let colonne = ((area[1] - area[0]) / PASSO_QUOTE).round() as usize + 1;
    let righe = ((area[3] - area[2]) / PASSO_QUOTE).round() as usize + 1;
    let mut g = Griglia {
        colonne,
        righe,
        x0: area[0],
        z0: area[2],
        quote: vec![IGNOTO; colonne * righe],
    };
    let (mut diversi, mut esempio) = (0, None);
    for (id, _, t) in tasselli {
        if t.quote.valori.len() != QUOTE_LATO * QUOTE_LATO {
            continue;
        }
        let interi = a_interi(&t.quote);
        let (x, z) = id.angolo();
        let c0 = ((x - area[0]) / PASSO_QUOTE).round() as i64 - 1;
        let r0 = ((z - area[2]) / PASSO_QUOTE).round() as i64 - 1;
        for (i, v) in interi.into_iter().enumerate() {
            let (c, r) = (c0 + (i % QUOTE_LATO) as i64, r0 + (i / QUOTE_LATO) as i64);
            if c < 0 || r < 0 || c >= colonne as i64 || r >= righe as i64 {
                continue;
            }
            let posto = &mut g.quote[r as usize * colonne + c as usize];
            if *posto == IGNOTO {
                *posto = v;
            } else if *posto != v {
                diversi += 1;
                esempio.get_or_insert_with(|| format!("tassello {},{}", id.ix, id.iz));
            }
        }
    }
    (g, diversi, esempio)
}

fn controlla_strade(r: &mut Rapporto, nome: &str, strade: &[Strada]) {
    let mut brutte = [(0, None), (0, None), (0, None), (0, None)];
    for (i, s) in strade.iter().enumerate() {
        let n = s.punti.len();
        let segna = |v: &mut (usize, Option<String>)| {
            v.0 += 1;
            v.1.get_or_insert_with(|| format!("la numero {i} «{}»", s.nome));
        };
        if s.punti.iter().flatten().any(|v| !v.is_finite()) {
            segna(&mut brutte[0]);
        }
        if n < 2 {
            segna(&mut brutte[1]);
        }
        let larga = |w: f32| w.is_finite() && (1.0..=30.0).contains(&w);
        // un riempimento tra due carreggiate può essere una fessura di pochi decimetri
        let ok = |w: f32| larga(w) || (s.riempimento && w > 0.0 && w < 30.0);
        if !ok(s.larghezza) || !s.larghezze.iter().all(|&w| ok(w)) {
            segna(&mut brutte[2]);
        }
        let per_punto = [
            s.larghezze.len(),
            s.lati_chiusi.len(),
            s.cuciture.len(),
            s.coperti.len(),
        ];
        if per_punto.iter().any(|&l| l != 0 && l != n) {
            segna(&mut brutte[3]);
        }
    }
    for (cosa, (quanti, esempio)) in [
        "con numeri impossibili",
        "con meno di 2 punti",
        "con larghezza impossibile",
        "con elenchi di lunghezza sbagliata",
    ]
    .iter()
    .zip(brutte)
    {
        r.conta(&format!("{nome} {cosa}"), quanti, esempio);
    }
}

/// Tratti che nessuna strada vera ha: più di 60 cm di dislivello in un passo, oltre il 35 %. Non è un errore del pacchetto
/// (qualcuno viene dai dati di partenza), ma se il numero cresce la conversione è peggiorata.
fn scalini(strade: &[Strada]) -> Vec<String> {
    let mut v = Vec::new();
    for (i, s) in strade.iter().enumerate() {
        if s.riempimento || s.galleria {
            continue;
        }
        for c in s.punti.windows(2) {
            let (a, b) = (c[0], c[1]);
            let lungo = (b[0] - a[0]).hypot(b[2] - a[2]);
            let salto = (b[1] - a[1]).abs();
            if lungo > 0.3 && salto > 0.6 && salto / lungo > 0.35 {
                v.push(format!(
                    "strada {i} «{}» {:?} a ({:.0}, {:.0}): {salto:.1} m in {lungo:.1} m",
                    s.nome, s.tipo, a[0], a[2]
                ));
            }
        }
    }
    v
}

fn controlla_regione(r: &mut Rapporto, g: &Regione) {
    controlla_strade(r, "strade", &g.strade);
    let ripidi = scalini(&g.strade);
    r.dico(format!("scalini nelle strade: {}", ripidi.len()));
    for s in ripidi.iter().take(8) {
        r.dico(format!("  {s}"));
    }
    controlla_strade(r, "vie pedonali", &g.pedonali);
    let rotti = g
        .incroci
        .iter()
        .filter(|i| {
            i.bracci.len() < 3
                || i.bracci.iter().any(|b| {
                    g.strade
                        .get(b.strada as usize)
                        .is_none_or(|s| b.punto as usize >= s.punti.len())
                })
        })
        .count();
    r.conta("incroci con bracci sbagliati", rotti, None);
    let staccati = g
        .incroci
        .iter()
        .filter(|i| {
            i.bracci.iter().any(|b| {
                g.strade
                    .get(b.strada as usize)
                    .and_then(|s| s.punti.get(b.punto as usize))
                    .is_some_and(|p| (p[0] - i.centro[0]).hypot(p[2] - i.centro[2]) > 1.0)
            })
        })
        .count();
    r.conta("incroci lontani dalle loro strade", staccati, None);
    let piazze = g
        .piazze
        .iter()
        .filter(|p| {
            p.indici.len() % 3 != 0
                || p.indici.iter().any(|&i| i as usize >= p.vertici.len())
                || p.vertici.iter().flatten().any(|v| !v.is_finite())
        })
        .count();
    r.conta("piazze con triangoli sbagliati", piazze, None);
    let contorni = g
        .specchi
        .iter()
        .map(|s| &s.contorno)
        .chain(g.aree.iter().map(|a| &a.contorno))
        .chain(g.zone.iter().map(|z| &z.contorno))
        .chain(g.dighe.iter().map(|d| &d.contorno))
        .filter(|c| c.len() < 3 || c.iter().flatten().any(|v| !v.is_finite()))
        .count();
    r.conta(
        "contorni di acque, aree, zone o dighe non validi",
        contorni,
        None,
    );
    let binari = g
        .ferrovie
        .iter()
        .filter(|f| f.punti.len() < 2 || f.punti.iter().flatten().any(|v| !v.is_finite()))
        .count();
    r.conta("ferrovie non valide", binari, None);
    let u = &g.urbano;
    let celle = u.colonne as usize * u.righe as usize;
    r.conta(
        "griglia dei quartieri sbagliata",
        usize::from(
            celle == 0
                || u.densita.len() != celle
                || u.genere.len() != celle
                || u.genere.iter().any(|&q| q > 4),
        ),
        None,
    );
    let quante = |k: u8| {
        (0..u.densita.len())
            .filter(|&i| u.genere[i] == k && u.densita[i] > 0)
            .count()
    };
    r.dico(format!(
        "quartieri (celle da 80 m): {} radi, {} residenziali, {} storici, {} commerciali, {} industriali",
        quante(0),
        quante(1),
        quante(2),
        quante(3),
        quante(4)
    ));
    let l = &g.lontano;
    let punti = l.colonne as usize * l.righe as usize;
    let lontano_ok = punti > 0
        && l.quote.len() == punti
        && l.colori.len() == punti * 3
        && l.bosco.len() == punti
        && l.quote.iter().all(|&q| q > 0 && q < u16::MAX)
        && (l.x0, l.z0) == (g.area[0], g.area[2]);
    r.conta("terreno lontano incompleto", usize::from(!lontano_ok), None);
    r.dico(format!(
        "terreno lontano: {} x {} punti ogni {} m",
        l.colonne, l.righe, l.passo
    ));
    let km = |filtro: &dyn Fn(&Strada) -> bool| {
        g.strade
            .iter()
            .filter(|s| filtro(s))
            .flat_map(|s| s.punti.windows(2))
            .map(|p| (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2]))
            .sum::<f64>()
            / 1000.0
    };
    r.dico(format!(
        "{} strade ({:.0} km, di cui {:.1} su ponti e {:.1} in galleria), {} vie pedonali e pontili, {} incroci",
        g.strade.iter().filter(|s| !s.riempimento).count(),
        km(&|s| !s.riempimento),
        km(&|s| s.ponte && !s.riempimento),
        km(&|s| s.galleria),
        g.pedonali.len(),
        g.incroci.len()
    ));
    r.dico(format!(
        "{} piazze, {} barriere, {} specchi d'acqua, {} corsi d'acqua, {} ferrovie, {} funivie, {} località, {} aree, {} zone",
        g.piazze.len(), g.barriere.len(), g.specchi.len(), g.fiumi.len(), g.ferrovie.len(), g.funivie.len(),
        g.localita.len(), g.aree.len(), g.zone.len()
    ));
}

fn controlla_tasselli(r: &mut Rapporto, g: &Regione, tasselli: &[(IdTassello, bool, Tassello)]) {
    let attesi = tasselli_in(g.area);
    let presenti: std::collections::HashSet<_> = tasselli.iter().map(|t| t.0).collect();
    r.conta(
        "tasselli del cuore mancanti",
        attesi
            .iter()
            .filter(|id| nel_cuore(**id, g.cuore) && !presenti.contains(id))
            .count(),
        None,
    );
    let senza = attesi.iter().filter(|id| !presenti.contains(id)).count();
    if senza > 0 {
        r.dico(format!(
            "pacchetto ridotto: {senza} tasselli di margine non ci sono (li portano le regioni vicine)"
        ));
    }
    r.conta(
        "tasselli in più",
        presenti.len().saturating_sub(attesi.len()),
        None,
    );
    let mut conti = [0usize; 8];
    let (mut edifici, mut alberi, mut con_foto, mut fori) = (0, 0, 0, 0);
    let mut nomi = std::collections::HashSet::new();
    for (id, cuore, t) in tasselli {
        let q = &t.quote;
        if q.valori.len() != QUOTE_LATO * QUOTE_LATO
            || q.scala != SCALA_QUOTE
            || !q.base.is_finite()
        {
            conti[0] += 1;
        }
        let celle = MASCHERA_LATO * MASCHERA_LATO;
        if t.bosco.len() != celle || t.uso.len() != celle || t.uso.iter().any(|&u| u > 12) {
            conti[1] += 1;
        }
        if !t.foto_bc1.is_empty() && t.foto_bc1.len() != byte_attesi() {
            conti[2] += 1;
        }
        if *cuore != nel_cuore(*id, g.cuore) {
            conti[3] += 1;
        }
        for e in &t.edifici {
            let mut diversi = e.contorno.clone();
            diversi.sort_unstable();
            diversi.dedup();
            if diversi.len() < 3
                || ![e.base, e.cima, e.alzata, e.punta]
                    .iter()
                    .all(|v| v.is_finite())
            {
                conti[4] += 1;
            }
            if e.cima <= e.base {
                conti[5] += 1;
            }
            if !nomi.insert(e.id) {
                conti[6] += 1;
            }
        }
        conti[7] += t
            .alberi
            .iter()
            .filter(|a| !(0..50_000).contains(&a.x) || !(0..50_000).contains(&a.z))
            .count();
        edifici += t.edifici.len();
        alberi += t.alberi.len();
        con_foto += usize::from(!t.foto_bc1.is_empty());
        fori += t.fori.len();
    }
    for (cosa, quanti) in [
        "tasselli con quote sbagliate",
        "tasselli con maschere sbagliate",
        "foto di dimensione sbagliata",
        "tasselli con il segno del cuore sbagliato",
        "edifici senza una forma valida",
        "edifici con la cima sotto la base",
        "edifici con lo stesso nome",
        "alberi fuori dal loro tassello",
    ]
    .iter()
    .zip(conti)
    {
        r.conta(cosa, quanti, None);
    }
    r.dico(format!(
        "{} tasselli ({} nel cuore, {con_foto} con la foto), {edifici} edifici, {alberi} alberi singoli, {fori} celle di imbocco",
        tasselli.len(),
        tasselli.iter().filter(|t| t.1).count()
    ));
}

/// Tutti i controlli su un pacchetto. Il risultato dice se va bene.
pub fn verifica(percorso: &Path) -> Result<bool> {
    let (regione, tasselli) =
        apri_tutto(percorso).with_context(|| format!("controllo di {}", percorso.display()))?;
    let mut r = Rapporto::default();
    let byte = std::fs::metadata(percorso)?.len();
    r.dico(format!(
        "{}: {:.1} MB, in media {:.0} kB per tassello",
        regione.id,
        byte as f64 / 1e6,
        byte as f64 / 1e3 / tasselli.len().max(1) as f64
    ));
    controlla_regione(&mut r, &regione);
    controlla_tasselli(&mut r, &regione, &tasselli);
    let (terreno, diversi, esempio) = ricomponi(regione.area, &tasselli);
    r.conta(
        "punti di bordo diversi tra tasselli vicini",
        diversi,
        esempio,
    );
    let buchi = terreno.quote.iter().filter(|&&q| q == IGNOTO).count();
    // in un pacchetto ridotto il margine lontano manca apposta
    if tasselli.len() == tasselli_in(regione.area).len() {
        r.conta("punti del terreno senza quota", buchi, None);
    }
    let (min, max) = terreno
        .quote
        .iter()
        .filter(|&&q| q != IGNOTO)
        .fold((i32::MAX, i32::MIN), |(a, b), &q| (a.min(q), b.max(q)));
    r.dico(format!(
        "quote da {:.1} a {:.1} m",
        min as f64 / 64.0,
        max as f64 / 64.0
    ));
    let e = asfalto::controlla(&terreno, &regione);
    r.conta(
        "punti dove il terreno copre l'asfalto",
        e.sopra as usize,
        Some(format!("di {:.2} m", e.peggio)),
    );
    r.dico(format!(
        "terreno sotto l'asfalto in {} campioni su {} ({} con meno di 5 cm di margine)",
        e.campioni - e.sopra,
        e.campioni,
        e.vicini
    ));
    let (coperti, tutti) = asfalto::binari_coperti(&terreno, &regione);
    r.dico(format!(
        "binari all'aperto: {coperti} campioni su {tutti} sotto terra (gallerie non segnate nei dati)"
    ));
    for riga in &r.righe {
        println!("   {riga}");
    }
    for errore in &r.errori {
        println!("   ERRORE  {errore}");
    }
    println!(
        "{}",
        if r.errori.is_empty() {
            "VERIFICA SUPERATA"
        } else {
            "VERIFICA FALLITA"
        }
    );
    Ok(r.errori.is_empty())
}
