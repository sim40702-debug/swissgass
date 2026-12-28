//! Treni regionali: una linea lunga unita dai pezzi dei dati, percorsa avanti e indietro con le soste ai capi.
//!
//! Niente stato: la posizione dipende solo dall'orologio.

use crate::linea::{Percorso, angolo, va_e_vieni};
use crate::traffico::Sagoma;
use glam::{DVec2, DVec3};
use sg_dati::formato::Regione;

/// Lunghezza di una carrozza e distanza tra i centri.
pub const CARROZZA: f64 = 18.2;
const PASSO: f64 = CARROZZA + 0.55;
/// Dal centro ai perni dei carrelli.
const CARRELLO: f64 = 6.3;
const CARROZZE: usize = 4;
/// 86 km/h: linea di pianura con tante fermate.
const MASSIMA: f64 = 24.0;
const ACCELERA: f64 = 0.55;
const SOSTA: f64 = 45.0;

/// Le carrozze di un treno in un momento.
#[derive(Clone, Copy, Debug)]
pub struct Vettura {
    pub p: DVec3,
    pub angolo: f64,
    pub pende: f64,
    /// In testa o in coda (con la cabina di guida).
    pub testa: bool,
    pub galleria: bool,
}

#[derive(Clone, Debug)]
pub struct Treno {
    percorso: Percorso,
    ritardo: f64,
    /// Tratti in galleria (metri).
    gallerie: Vec<(f64, f64)>,
}

struct Pezzo {
    punti: Vec<DVec3>,
    galleria: bool,
}

/// Dalla fine `p` con direzione `d` si continua sul pezzo che gira di meno; a un bivio `sinistra` sceglie il ramo.
fn segue(
    pezzi: &[Pezzo],
    usati: &[bool],
    p: DVec3,
    d: DVec2,
    sinistra: bool,
) -> Option<(usize, bool)> {
    let mut v: Vec<(f64, usize, bool)> = Vec::new();
    for (i, q) in pezzi.iter().enumerate().filter(|(i, _)| !usati[*i]) {
        let n = q.punti.len();
        for (capo, dopo, gira) in [
            (q.punti[0], q.punti[1.min(n - 1)], false),
            (q.punti[n - 1], q.punti[n - 2], true),
        ] {
            if DVec2::new(capo.x - p.x, capo.z - p.z).length() < 1.6 && (capo.y - p.y).abs() < 3.0 {
                let e = DVec2::new(dopo.x - capo.x, dopo.z - capo.z).normalize_or_zero();
                let a = d.angle_to(e);
                if a.abs() < 0.6 {
                    v.push((a, i, gira));
                }
            }
        }
    }
    // un binario morto non porta da nessuna parte: contano solo i rami lunghi quasi come il migliore
    if v.len() > 1 {
        let lunghi: Vec<f64> = v
            .iter()
            .map(|q| porta_lontano(pezzi, usati, q.1, q.2, 60))
            .collect();
        let meglio = lunghi.iter().fold(0.0, |a: f64, b| a.max(*b));
        let mut k = 0;
        v.retain(|_| {
            k += 1;
            lunghi[k - 1] > meglio * 0.8 || lunghi[k - 1] > 6000.0
        });
    }
    // angolo positivo = verso destra
    v.sort_by(|a, b| {
        if sinistra {
            a.0.total_cmp(&b.0)
        } else {
            b.0.total_cmp(&a.0)
        }
    });
    v.first().map(|q| (q.1, q.2))
}

/// Quanti metri si riescono a fare da questo pezzo in avanti (cercando poco: basta distinguere i binari morti).
fn porta_lontano(pezzi: &[Pezzo], usati: &[bool], i: usize, gira: bool, passi: u32) -> f64 {
    let q = &pezzi[i].punti;
    let n = q.len();
    let l: f64 = q.windows(2).map(|w| w[0].distance(w[1])).sum();
    if passi == 0 {
        return l;
    }
    let (p, prima) = if gira {
        (q[0], q[1])
    } else {
        (q[n - 1], q[n - 2])
    };
    let d = DVec2::new(p.x - prima.x, p.z - prima.z).normalize_or_zero();
    let mut usati = usati.to_vec();
    usati[i] = true;
    let mut meglio = 0.0f64;
    // due rami alla volta: gli scambi sono pochi
    for (j, r) in pezzi.iter().enumerate().filter(|(j, _)| !usati[*j]) {
        let m = r.punti.len();
        for (capo, dopo, g) in [
            (r.punti[0], r.punti[1], false),
            (r.punti[m - 1], r.punti[m - 2], true),
        ] {
            if (capo.x - p.x).hypot(capo.z - p.z) < 1.6
                && (capo.y - p.y).abs() < 3.0
                && d.angle_to(DVec2::new(dopo.x - capo.x, dopo.z - capo.z).normalize_or_zero())
                    .abs()
                    < 0.6
                && meglio < 7000.0
            {
                meglio = meglio.max(porta_lontano(pezzi, &usati, j, g, passi - 1));
            }
        }
    }
    l + meglio
}

/// I pezzi si dividono dove un altro comincia o finisce in mezzo a loro (gli scambi).
fn dividi(pezzi: Vec<Pezzo>) -> Vec<Pezzo> {
    let chiave = |p: &DVec3| ((p.x * 5.0).round() as i64, (p.z * 5.0).round() as i64);
    let capi: std::collections::HashSet<_> = pezzi
        .iter()
        .flat_map(|q| [chiave(&q.punti[0]), chiave(&q.punti[q.punti.len() - 1])])
        .collect();
    let mut v = Vec::new();
    for q in pezzi {
        let mut da = 0;
        let n = q.punti.len();
        for i in 1..n {
            if i + 1 == n || capi.contains(&chiave(&q.punti[i])) {
                v.push(Pezzo {
                    punti: q.punti[da..=i].to_vec(),
                    galleria: q.galleria,
                });
                da = i;
            }
        }
    }
    v
}

fn catena(
    pezzi: &[Pezzo],
    primo: usize,
    gira: bool,
    sinistra: bool,
) -> (Vec<DVec3>, Vec<(f64, f64)>) {
    let mut usati = vec![false; pezzi.len()];
    let (mut punti, mut gallerie): (Vec<DVec3>, Vec<(f64, f64)>) = (Vec::new(), Vec::new());
    let mut lungo = 0.0;
    let mut prossimo = Some((primo, gira));
    while let Some((i, g)) = prossimo {
        usati[i] = true;
        let q = &pezzi[i];
        let da = lungo;
        let mut metti = |p: DVec3| {
            if let Some(u) = punti.last() {
                let l = p.distance(*u);
                if l < 0.05 {
                    return;
                }
                lungo += l;
            }
            punti.push(p);
        };
        if g {
            q.punti.iter().rev().for_each(|p| metti(*p))
        } else {
            q.punti.iter().for_each(|p| metti(*p))
        }
        if q.galleria {
            gallerie.push((da, lungo));
        }
        let n = punti.len();
        if n < 2 {
            break;
        }
        let d = punti[n - 1] - punti[n - 2];
        prossimo = segue(
            pezzi,
            &usati,
            punti[n - 1],
            DVec2::new(d.x, d.z).normalize_or(DVec2::X),
            sinistra,
        );
    }
    (punti, gallerie)
}

/// I treni di una regione: due sulla linea più lunga, che si incrociano dove i binari sono due.
pub fn treni(r: &Regione) -> Vec<Treno> {
    let pezzi: Vec<Pezzo> = r
        .ferrovie
        .iter()
        .filter(|f| f.tipo == "rail" && f.punti.len() > 1)
        .map(|f| Pezzo {
            punti: f.punti.iter().map(|p| DVec3::from(*p)).collect(),
            galleria: f.galleria,
        })
        .collect();
    let pezzi = dividi(pezzi);
    if pezzi.is_empty() {
        return Vec::new();
    }
    // si parte dal binario 1 della stazione se c'è, se no dalla catena più lunga che si trova
    let partenza = r
        .stazione
        .as_ref()
        .and_then(|s| s.binari.first())
        .map(|b| DVec3::from(b.punti[0]));
    let mut migliori: Vec<(f64, Vec<DVec3>, Vec<(f64, f64)>)> = Vec::new();
    for sinistra in [true, false] {
        let mut meglio: Option<(f64, Vec<DVec3>, Vec<(f64, f64)>)> = None;
        for i in 0..pezzi.len() {
            let q = &pezzi[i].punti;
            for gira in [false, true] {
                let capo = if gira { q[q.len() - 1] } else { q[0] };
                let buono = match partenza {
                    Some(p) => capo.distance(p) < 12.0,
                    None => i % 7 == 0,
                };
                if !buono {
                    continue;
                }
                let (c, g) = catena(&pezzi, i, gira, sinistra);
                let l = c.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
                if meglio.as_ref().is_none_or(|m| l > m.0) {
                    meglio = Some((l, c, g));
                }
            }
        }
        migliori.extend(meglio.filter(|m| m.0 > 2500.0));
    }
    let mut v: Vec<Treno> = Vec::new();
    for (k, (l, punti, gallerie)) in migliori.into_iter().enumerate() {
        // mezzo giro dopo: si incontrano a metà linea
        let giro =
            2.0 * (crate::linea::viaggio(0.0, l - lungo_treno(), MASSIMA, ACCELERA).1 + SOSTA);
        v.push(Treno {
            percorso: Percorso::nuovo(punti),
            ritardo: giro * 0.5 * k as f64,
            gallerie,
        });
    }
    // se la strada è la stessa fino in fondo se ne tiene uno solo: in mezzo si scontrerebbero
    if v.len() == 2 {
        let l = v[0].percorso.lunga().min(v[1].percorso.lunga()) / 2.0;
        let d = v[1].percorso.punto(l);
        let vicino = v[0]
            .percorso
            .punti
            .iter()
            .map(|p| p.distance(d))
            .fold(f64::MAX, f64::min);
        if vicino < 3.0 {
            v.pop();
        }
    }
    v
}

fn lungo_treno() -> f64 {
    PASSO * CARROZZE as f64
}

impl Treno {
    pub fn lunga(&self) -> f64 {
        self.percorso.lunga()
    }

    pub fn capi(&self) -> [DVec3; 2] {
        [self.percorso.punto(0.0), self.percorso.punto(self.lunga())]
    }

    fn stato(&self, t: f64) -> (f64, f64) {
        va_e_vieni(
            t + self.ritardo,
            self.lunga() - lungo_treno(),
            MASSIMA,
            ACCELERA,
            SOSTA,
        )
    }

    /// Le carrozze al tempo `t`; il primo elemento è la testa verso l'inizio della linea.
    pub fn vetture(&self, t: f64) -> Vec<Vettura> {
        let (s, _) = self.stato(t);
        (0..CARROZZE)
            .map(|k| {
                let c = s + PASSO * (k as f64 + 0.5);
                let (a, b) = (
                    self.percorso.punto(c - CARRELLO),
                    self.percorso.punto(c + CARRELLO),
                );
                // la cabina di guida guarda fuori: la prima verso l'inizio, l'ultima verso la fine
                let d = if k == 0 { a - b } else { b - a };
                Vettura {
                    p: (a + b) * 0.5,
                    angolo: angolo(d),
                    pende: (d.y / d.length().max(0.1)).asin(),
                    testa: k == 0 || k + 1 == CARROZZE,
                    galleria: self.gallerie.iter().any(|g| c > g.0 && c < g.1),
                }
            })
            .collect()
    }

    /// Velocità di adesso (vettore), per il suono.
    pub fn velocita(&self, t: f64) -> DVec3 {
        let a = self.stato(t).0;
        let b = self.stato(t + 0.1).0;
        (self.percorso.punto(b) - self.percorso.punto(a)) * 10.0
    }

    pub fn distanza_da(&self, p: DVec3) -> f64 {
        self.percorso
            .punti
            .iter()
            .step_by(8)
            .map(|q| q.distance(p))
            .fold(f64::MAX, f64::min)
    }
}

impl Vettura {
    pub fn sagoma(&self, velocita: f64) -> Sagoma {
        Sagoma {
            centro: self.p,
            avanti: DVec2::new(-self.angolo.sin(), -self.angolo.cos()),
            mezza_lunga: CARROZZA / 2.0,
            mezza_larga: 1.45,
            alta: 4.0,
            velocita,
        }
    }
}
