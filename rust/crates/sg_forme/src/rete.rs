//! La rete stradale di una regione pronta per le domande geometriche: chi copre questo punto, a che quota, dove sono
//! i raccordi degli incroci. Le regole sono quelle della 0.18.0 (`strade.js`, `incroci.js`).

use glam::{DVec2, DVec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Regione, Strada, TipoStrada};
use std::collections::HashMap;
use std::sync::Arc;

/// Lato delle celle di ricerca (m), come nella 0.18.0.
pub const CELLA: f64 = 40.0;
const CELLA_TRI: f64 = 4.0;

/// Curva che unisce i bordi di due strade a un incrocio.
#[derive(Clone, Debug)]
pub struct Raccordo {
    pub strada_a: u32,
    pub strada_c: u32,
    /// Angolo vivo tra i due bordi, punti di tangenza, centro e raggio dell'arco.
    pub angolo: DVec3,
    pub t1: DVec3,
    pub t2: DVec3,
    pub centro: DVec2,
    pub raggio: f64,
    pub f1: f64,
    pub df: f64,
    /// Dove l'arco tocca le due strade (nello stesso ordine di `t1` e `t2`).
    pub capi: [Capo; 2],
}

/// Punto di una strada, a tanti metri dall'inizio, sul lato dato (+1 destra, -1 sinistra).
#[derive(Clone, Copy, Debug)]
pub struct Capo {
    pub strada: u32,
    pub dist: f64,
    /// Dove sta l'incrocio lungo la strada.
    pub nodo: f64,
    pub lato: f64,
    /// Da che parte lungo la strada ci si allontana dall'incrocio.
    pub verso: f64,
}

/// La strada che prosegue quella che finisce qui: in OpenStreetMap una via è spezzata in tanti tronconi.
#[derive(Clone, Copy, Debug)]
pub struct Seguito {
    pub strada: u32,
    /// Vero se il troncone che segue si tocca con la sua fine.
    pub fine: bool,
    /// Verso destra nella giunzione, a metà tra le due direzioni e allungato quanto serve: i bordi dei due tronconi
    /// si incontrano nello stesso punto.
    pub lato: DVec2,
}

/// Tratto di strada occupato da un raccordo: lì il marciapiede gira l'angolo.
#[derive(Clone, Copy, Debug)]
pub struct Taglio {
    pub punto: u32,
    pub avanti: bool,
    /// Lunghezza occupata sul lato +1 e sul lato -1 guardando nel verso dei punti… del braccio.
    pub l: f64,
    pub r: f64,
    /// Raccordo che occupa ciascun lato.
    pub rac_l: Option<u32>,
    pub rac_r: Option<u32>,
}

/// Isola al centro di una rotonda: le strade che formano l'anello.
#[derive(Clone, Debug)]
pub struct Isola {
    pub centro: DVec3,
    pub anello: Vec<u32>,
}

/// Strada che entra in una rotonda.
#[derive(Clone, Copy, Debug)]
pub struct Ramo {
    pub strada: u32,
    /// Punto della strada sull'anello e verso in cui ci si allontana.
    pub punto: u32,
    pub avanti: bool,
    /// Dove finisce l'anello, in metri dal nodo, e fin dove la strada è dritta.
    pub fuori: f64,
    pub retto: f64,
}

pub struct Rete {
    pub regione: Arc<Regione>,
    griglia: HashMap<(i32, i32), Vec<(u32, u32)>>,
    triangoli: HashMap<(i32, i32), Vec<[DVec3; 3]>>,
    pub raccordi: Vec<Raccordo>,
    pub tagli: HashMap<u32, Vec<Taglio>>,
    pub per_tassello: HashMap<IdTassello, Vec<(u32, u32)>>,
    pub raccordi_per_tassello: HashMap<IdTassello, Vec<u32>>,
    /// Distanza dall'inizio della strada per ogni punto.
    pub progressive: Vec<Vec<f64>>,
    /// Chi prosegue ogni strada all'inizio (`false`) e alla fine (`true`).
    pub seguiti: HashMap<(u32, bool), Seguito>,
    pub isole: Vec<Isola>,
    /// Lato interno (+1 destra, -1 sinistra) delle strade attorno a un'isola: lì non c'è marciapiede né banchina.
    pub interni: HashMap<u32, f64>,
    pub rami: Vec<Ramo>,
    /// Strisce pedonali per strada: metri dall'inizio (anche appena oltre i capi, se stanno sul troncone accanto).
    pub strisce: HashMap<u32, Vec<f64>>,
}

pub fn veloce(s: &Strada) -> bool {
    matches!(
        s.tipo,
        TipoStrada::Autostrada
            | TipoStrada::Semiautostrada
            | TipoStrada::RampaAutostrada
            | TipoStrada::RampaSemiautostrada
    ) && !s.riempimento
}

fn cella(v: f64, lato: f64) -> i32 {
    (v / lato).floor() as i32
}

/// Punto più vicino sul segmento ab: (t, distanza) in pianta.
pub fn sul_segmento(p: DVec2, a: DVec3, b: DVec3) -> (f64, f64) {
    let (a2, b2) = (DVec2::new(a.x, a.z), DVec2::new(b.x, b.z));
    let d = b2 - a2;
    let l2 = d.length_squared();
    let t = if l2 > 0.0 {
        ((p - a2).dot(d) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (t, p.distance(a2 + d * t))
}

/// Raccordi per strada e lato: dove sta l'incrocio e dove arriva l'arco.
type Presi = HashMap<(u32, bool), Vec<(f64, f64)>>;

struct BraccioVivo {
    s: u32,
    i: u32,
    avanti: bool,
    dir: DVec2,
    w: f64,
    retto: f64,
    pts: Vec<(DVec3, f64)>,
    ang: f64,
    taglio_l: f64,
    taglio_r: f64,
    rac_l: Option<u32>,
    rac_r: Option<u32>,
}

fn quota_lungo(b: &BraccioVivo, d: f64) -> f64 {
    if d <= 0.0 {
        return b.pts[0].0.y;
    }
    for k in b.pts.windows(2) {
        if d <= k[1].1 {
            let t = (d - k[0].1) / (k[1].1 - k[0].1).max(1e-6);
            return k[0].0.y + (k[1].0.y - k[0].0.y) * t;
        }
    }
    b.pts[b.pts.len() - 1].0.y
}

fn braccio(strada: &Strada, s: u32, i: usize, verso: i64) -> BraccioVivo {
    let p = &strada.punti;
    let mut pts = vec![(DVec3::from(p[i]), 0.0)];
    let mut k = i as i64 + verso;
    while k >= 0 && (k as usize) < p.len() && pts[pts.len() - 1].1 < 40.0 {
        let q = DVec3::from(p[k as usize]);
        let (prec, d) = pts[pts.len() - 1];
        let l = DVec2::new(q.x - prec.x, q.z - prec.z).length();
        if l >= 0.01 {
            pts.push((q, d + l));
        }
        k += verso;
    }
    let mut j = 1;
    while j + 1 < pts.len() && pts[j].1 < 4.0 {
        j += 1;
    }
    let piano = |q: DVec3| DVec2::new(q.x, q.z);
    let dir = if pts.len() > 1 {
        (piano(pts[j].0) - piano(pts[0].0)).normalize_or(DVec2::X)
    } else {
        DVec2::X
    };
    // tratto dritto: finché la strada resta entro 35 cm dalla retta di riferimento
    let mut retto = if pts.len() > 1 {
        pts[pts.len() - 1].1
    } else {
        0.0
    };
    for k in 1..pts.len() {
        let d = piano(pts[k].0) - piano(pts[0].0);
        let lat = (d.x * -dir.y + d.y * dir.x).abs();
        if lat > 0.35 || d.dot(dir) < pts[k - 1].1 * 0.8 - 0.5 {
            retto = if k > 1 { pts[k - 1].1 } else { 0.0 };
            break;
        }
    }
    BraccioVivo {
        s,
        i: i as u32,
        avanti: verso > 0,
        dir,
        w: strada.larghezza_in(i) as f64,
        retto,
        pts,
        ang: dir.y.atan2(dir.x),
        taglio_l: 0.0,
        taglio_r: 0.0,
        rac_l: None,
        rac_r: None,
    }
}

impl Rete {
    pub fn nuova(regione: Arc<Regione>) -> Self {
        let mut r = Self {
            regione: regione.clone(),
            griglia: HashMap::new(),
            triangoli: HashMap::new(),
            raccordi: Vec::new(),
            tagli: HashMap::new(),
            per_tassello: HashMap::new(),
            raccordi_per_tassello: HashMap::new(),
            progressive: Vec::new(),
            seguiti: HashMap::new(),
            isole: Vec::new(),
            interni: HashMap::new(),
            rami: Vec::new(),
            strisce: HashMap::new(),
        };
        for (s, strada) in regione.strade.iter().enumerate() {
            let mut cum = vec![0.0];
            for (i, k) in strada.punti.windows(2).enumerate() {
                let (a, b) = (DVec3::from(k[0]), DVec3::from(k[1]));
                cum.push(cum[i] + DVec2::new(b.x - a.x, b.z - a.z).length());
                for cx in cella(a.x.min(b.x), CELLA)..=cella(a.x.max(b.x), CELLA) {
                    for cz in cella(a.z.min(b.z), CELLA)..=cella(a.z.max(b.z), CELLA) {
                        r.griglia
                            .entry((cx, cz))
                            .or_default()
                            .push((s as u32, i as u32));
                    }
                }
                let m = (a + b) * 0.5;
                r.per_tassello
                    .entry(IdTassello::che_contiene(m.x, m.z))
                    .or_default()
                    .push((s as u32, i as u32));
            }
            r.progressive.push(cum);
        }
        for p in &regione.piazze {
            for t in p.indici.chunks_exact(3) {
                let v = [t[0], t[1], t[2]].map(|i| DVec3::from(p.vertici[i as usize]));
                let (x0, x1) = (
                    v[0].x.min(v[1].x).min(v[2].x),
                    v[0].x.max(v[1].x).max(v[2].x),
                );
                let (z0, z1) = (
                    v[0].z.min(v[1].z).min(v[2].z),
                    v[0].z.max(v[1].z).max(v[2].z),
                );
                for cx in cella(x0, CELLA_TRI)..=cella(x1, CELLA_TRI) {
                    for cz in cella(z0, CELLA_TRI)..=cella(z1, CELLA_TRI) {
                        r.triangoli.entry((cx, cz)).or_default().push(v);
                    }
                }
            }
        }
        r.calcola_raccordi();
        r.calcola_seguiti();
        r.calcola_isole();
        r.calcola_strisce();
        r
    }

    fn calcola_strisce(&mut self) {
        let mut strisce: HashMap<u32, Vec<f64>> = HashMap::new();
        let tot = |s: u32| self.progressive[s as usize].last().copied().unwrap_or(0.0);
        for p in &self.regione.arredo.strisce {
            let Some((s, i, t, _)) = self.piu_vicina(p[0], p[1], 8.0) else {
                continue;
            };
            let cum = &self.progressive[s as usize];
            let d = cum[i as usize] + (cum[i as usize + 1] - cum[i as usize]) * t;
            strisce.entry(s).or_default().push(d);
            for (fine, manca) in [(false, d), (true, tot(s) - d)] {
                if let Some(q) = self.seguiti.get(&(s, fine))
                    && manca < 3.0
                {
                    let d = if q.fine {
                        tot(q.strada) + manca
                    } else {
                        -manca
                    };
                    strisce.entry(q.strada).or_default().push(d);
                }
            }
        }
        self.strisce = strisce;
    }

    /// Le rotonde con l'isola: stesse regole di `aggiungiRotonde`. In OpenStreetMap un anello è spesso spezzato in archi:
    /// si uniscono quelli che si toccano ai capi e si tengono solo gli anelli chiusi e rotondi.
    fn calcola_isole(&mut self) {
        let strade = &self.regione.strade;
        let archi: Vec<u32> = (0..strade.len() as u32)
            .filter(|s| {
                let s = &strade[*s as usize];
                s.rotonda && s.punti.len() >= 2 && !s.sotto_piazza && !s.galleria
            })
            .collect();
        let chiave = |q: [f64; 3]| ((q[0] * 2.0).round() as i64, (q[2] * 2.0).round() as i64);
        let capi = |s: u32| {
            let p = &strade[s as usize].punti;
            [chiave(p[0]), chiave(p[p.len() - 1])]
        };
        let mut nodi: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for s in &archi {
            for k in capi(*s) {
                nodi.entry(k).or_default().push(*s);
            }
        }
        let mut visti: Vec<u32> = Vec::new();
        let (mut isole, mut interni) = (Vec::new(), HashMap::new());
        for primo in &archi {
            if visti.contains(primo) {
                continue;
            }
            let mut anello = vec![*primo];
            let mut k = 0;
            while k < anello.len() {
                for c in capi(anello[k]) {
                    for s in &nodi[&c] {
                        if !anello.contains(s) {
                            anello.push(*s);
                        }
                    }
                }
                k += 1;
            }
            visti.extend(&anello);
            let chiuso = anello
                .iter()
                .all(|s| capi(*s).iter().all(|c| nodi[c].len() == 2));
            if !chiuso {
                continue;
            }
            let punti: Vec<DVec3> = anello
                .iter()
                .flat_map(|s| strade[*s as usize].punti.iter().map(|p| DVec3::from(*p)))
                .collect();
            let n = punti.len() as f64;
            // i capi in comune contano due volte: il centro si prende dal rettangolo che contiene l'anello
            let (mn, mx) = punti.iter().fold(
                (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
                |(a, b), p| (a.min(*p), b.max(*p)),
            );
            let mut centro = (mn + mx) / 2.0;
            centro.y = punti.iter().map(|p| p.y).sum::<f64>() / n;
            let raggi = || punti.iter().map(|p| (p.x - centro.x).hypot(p.z - centro.z));
            let (minimo, massimo) = (
                raggi().fold(f64::MAX, f64::min),
                raggi().fold(0.0, f64::max),
            );
            let larga = anello
                .iter()
                .map(|s| strade[*s as usize].larghezza as f64)
                .fold(0.0, f64::max);
            let interno = minimo - larga / 2.0;
            // le rotonde enormi (piazze) restano con il terreno vero al centro
            if massimo - minimo > massimo * 0.35 || !(1.2..=22.5).contains(&interno) {
                continue;
            }
            // nessuna strada deve passare dentro l'isola
            let mut attraversata = false;
            self.vicini(centro.x, centro.z, |s, i| {
                let altra = &strade[s as usize];
                if altra.galleria || anello.contains(&s) {
                    return;
                }
                let (a, b) = self.segmento(s, i);
                let (t, d) = sul_segmento(DVec2::new(centro.x, centro.z), a, b);
                let y = a.y + (b.y - a.y) * t;
                // chi entra si ferma sull'anello: conta solo un asse che passa sopra l'isola
                attraversata |= (y - centro.y).abs() < 4.0 && d < interno - 0.5;
            });
            if attraversata {
                continue;
            }
            for s in &anello {
                let (a, b) = self.segmento(*s, 0);
                let d = b - a;
                let destra = DVec2::new(-d.z, d.x).dot(DVec2::new(centro.x - a.x, centro.z - a.z));
                interni.insert(*s, destra.signum());
            }
            isole.push(Isola { centro, anello });
        }
        self.isole = isole;
        self.interni = interni;
    }

    /// A ogni capo di strada si cerca il troncone che la prosegue più dritto (e che a sua volta sceglie lei).
    fn calcola_seguiti(&mut self) {
        let strade = &self.regione.strade;
        // direzione che esce dal capo verso l'interno della strada
        let uscente = |s: u32, fine: bool| {
            let p = &strade[s as usize].punti;
            let n = p.len();
            let (a, b) = if fine {
                (p[n - 1], p[n - 2])
            } else {
                (p[0], p[1])
            };
            DVec2::new(b[0] - a[0], b[2] - a[2]).normalize_or(DVec2::X)
        };
        let mut nodi: HashMap<(i64, i64), Vec<(u32, bool)>> = HashMap::new();
        for (s, strada) in strade.iter().enumerate() {
            if strada.punti.len() < 2 || strada.riempimento || strada.sotto_piazza {
                continue;
            }
            for fine in [false, true] {
                let p = strada.punti[if fine { strada.punti.len() - 1 } else { 0 }];
                let k = ((p[0] * 4.0).round() as i64, (p[2] * 4.0).round() as i64);
                nodi.entry(k).or_default().push((s as u32, fine));
            }
        }
        let quota = |(s, fine): (u32, bool)| {
            let p = &strade[s as usize].punti;
            p[if fine { p.len() - 1 } else { 0 }][1]
        };
        for capi in nodi.values().filter(|c| c.len() > 1) {
            let migliore = |io: (u32, bool)| {
                let d = uscente(io.0, io.1);
                capi.iter()
                    .filter(|c| **c != io && (quota(**c) - quota(io)).abs() < 0.5)
                    .map(|c| (d.dot(uscente(c.0, c.1)), *c))
                    // meno di 60 gradi di piega
                    .filter(|(k, _)| *k < -0.5)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                    .map(|(_, c)| c)
            };
            for io in capi {
                let Some(altro) = migliore(*io) else { continue };
                if migliore(altro) != Some(*io) {
                    continue;
                }
                // direzione di marcia di `io` (nel verso dei suoi punti) attraverso il nodo
                let (a, b) = (uscente(io.0, io.1), uscente(altro.0, altro.1));
                let d = if io.1 { b - a } else { a - b }.normalize_or(DVec2::X);
                let mia = if io.1 { -a } else { a };
                let lungo = 1.0 / d.dot(mia).max(0.5);
                self.seguiti.insert(
                    *io,
                    Seguito {
                        strada: altro.0,
                        fine: altro.1,
                        lato: DVec2::new(-d.y, d.x) * lungo,
                    },
                );
            }
        }
    }

    fn calcola_raccordi(&mut self) {
        // primo giro: quanto spazio vorrebbe ogni raccordo; secondo: tra due incroci vicini, se i due archi dello stesso
        // lato si accavallano, ognuno ne ha metà
        self.raccorda(&HashMap::new());
        let mut presi: Presi = HashMap::new();
        for r in &self.raccordi {
            for q in &r.capi {
                presi
                    .entry((q.strada, q.lato > 0.0))
                    .or_default()
                    .push((q.nodo, q.dist));
            }
        }
        self.raccordi.clear();
        self.tagli.clear();
        self.raccordi_per_tassello.clear();
        self.rami.clear();
        self.raccorda(&presi);
    }

    fn raccorda(&mut self, presi: &Presi) {
        let regione = self.regione.clone();
        for nodo in &regione.incroci {
            let mut b: Vec<BraccioVivo> = nodo
                .bracci
                .iter()
                .map(|q| {
                    braccio(
                        &regione.strade[q.strada as usize],
                        q.strada,
                        q.punto as usize,
                        q.verso as i64,
                    )
                })
                .collect();
            if b.len() < 3 || self.in_piazza(nodo.centro[0], nodo.centro[2]) {
                continue;
            }
            b.sort_by(|a, c| a.ang.total_cmp(&c.ang));
            let n = b.len();
            let centro = DVec2::new(nodo.centro[0], nodo.centro[2]);
            // metà strada verso il raccordo di fronte, se i due si toccherebbero
            let meta = |b: &BraccioVivo, lato: f64| {
                let verso = if b.avanti { 1.0 } else { -1.0 };
                let lista = presi.get(&(b.s, lato * verso > 0.0));
                let lista = lista.map_or(&[][..], |l| l);
                let qui = self.progressive[b.s as usize][b.i as usize];
                let mio = lista
                    .iter()
                    .find(|q| q.0 == qui && (q.1 - qui) * verso > 0.0)
                    .map_or(qui, |q| q.1);
                lista
                    .iter()
                    .filter(|q| {
                        let di_fronte = (q.0 - qui) * verso > 0.1 && (q.1 - q.0) * verso < 0.0;
                        di_fronte && (q.1 - mio) * verso < 0.0
                    })
                    .map(|q| (q.0 - qui).abs() / 2.0)
                    .fold(f64::MAX, f64::min)
            };
            for idx in 0..n {
                let (ia, ic) = (idx, (idx + 1) % n);
                let (a, c) = (&b[ia], &b[ic]);
                let mut alfa = c.ang - a.ang;
                if alfa <= 0.0 {
                    alfa += std::f64::consts::TAU;
                }
                if !(0.44..=2.75).contains(&alfa) {
                    continue;
                }
                let (ha, hc) = (a.w / 2.0, c.w / 2.0);
                let na = DVec2::new(-a.ang.sin(), a.ang.cos());
                let nc = DVec2::new(-c.ang.sin(), c.ang.cos());
                let q = -nc * hc - na * ha;
                let det = -alfa.sin();
                let t = (-q.x * c.dir.y + c.dir.x * q.y) / det;
                let u = (a.dir.x * q.y - a.dir.y * q.x) / det;
                let mut raggio = ((ha + hc) * 0.9 + 1.5).clamp(3.5, 9.0);
                let tg = (alfa / 2.0).tan();
                let mut tt = raggio / tg;
                let limite = (a.retto.min(meta(a, 1.0)) - t)
                    .min(c.retto.min(meta(c, -1.0)) - u)
                    .min(14.0);
                if tt > limite {
                    tt = limite;
                    raggio = tt * tg;
                }
                if raggio < 0.8 || t + tt < 0.5 || u + tt < 0.5 {
                    continue;
                }
                let k = centro + na * ha + a.dir * t;
                let (t1, t2) = (k + a.dir * tt, k + c.dir * tt);
                let bis = (a.dir + c.dir).normalize_or(a.dir);
                let o = k + bis * (raggio / (alfa / 2.0).sin());
                let f1 = (t1.y - o.y).atan2(t1.x - o.x);
                let f2 = (t2.y - o.y).atan2(t2.x - o.x);
                let mut df = f2 - f1;
                while df > std::f64::consts::PI {
                    df -= std::f64::consts::TAU;
                }
                while df < -std::f64::consts::PI {
                    df += std::f64::consts::TAU;
                }
                let yk = (quota_lungo(a, t) + quota_lungo(c, u)) / 2.0;
                let y1 = quota_lungo(a, t + tt);
                let y2 = quota_lungo(c, u + tt);
                self.raccordi_per_tassello
                    .entry(IdTassello::che_contiene(k.x, k.y))
                    .or_default()
                    .push(self.raccordi.len() as u32);
                let numero = Some(self.raccordi.len() as u32);
                let capo = |b: &BraccioVivo, d: f64, lato: f64| {
                    let verso = if b.avanti { 1.0 } else { -1.0 };
                    Capo {
                        strada: b.s,
                        nodo: self.progressive[b.s as usize][b.i as usize],
                        dist: self.progressive[b.s as usize][b.i as usize] + verso * d,
                        lato: lato * verso,
                        verso,
                    }
                };
                let capi = [capo(a, t + tt, 1.0), capo(c, u + tt, -1.0)];
                self.raccordi.push(Raccordo {
                    strada_a: a.s,
                    strada_c: c.s,
                    angolo: DVec3::new(k.x, yk, k.y),
                    t1: DVec3::new(t1.x, y1, t1.y),
                    t2: DVec3::new(t2.x, y2, t2.y),
                    centro: o,
                    raggio,
                    f1,
                    df,
                    capi,
                });
                let (ta, tc) = (t + tt, u + tt);
                b[ia].taglio_l = b[ia].taglio_l.max(ta);
                b[ic].taglio_r = b[ic].taglio_r.max(tc);
                b[ia].rac_l = numero;
                b[ic].rac_r = numero;
            }
            let rotonda = |a: &&BraccioVivo| regione.strade[a.s as usize].rotonda;
            if b.iter().filter(rotonda).count() >= 2 {
                let larga = b.iter().filter(rotonda).map(|a| a.w).fold(0.0, f64::max);
                for a in b.iter().filter(|a| !rotonda(a)) {
                    self.rami.push(Ramo {
                        strada: a.s,
                        punto: a.i,
                        avanti: a.avanti,
                        fuori: larga / 2.0,
                        retto: a.retto,
                    });
                }
            }
            for a in &b {
                if a.taglio_l > 0.0 || a.taglio_r > 0.0 {
                    self.tagli.entry(a.s).or_default().push(Taglio {
                        punto: a.i,
                        avanti: a.avanti,
                        l: a.taglio_l,
                        r: a.taglio_r,
                        rac_l: a.rac_l,
                        rac_r: a.rac_r,
                    });
                }
            }
        }
    }

    /// Triangoli di piazza sopra o sotto il punto: quota del più vicino a `y`.
    pub fn quota_piazza(&self, x: f64, z: f64, y: f64) -> Option<f64> {
        let lista = self
            .triangoli
            .get(&(cella(x, CELLA_TRI), cella(z, CELLA_TRI)))?;
        let mut migliore: Option<f64> = None;
        for t in lista {
            let den = (t[1].z - t[2].z) * (t[0].x - t[2].x) + (t[2].x - t[1].x) * (t[0].z - t[2].z);
            if den.abs() < 1e-5 {
                continue;
            }
            let a = ((t[1].z - t[2].z) * (x - t[2].x) + (t[2].x - t[1].x) * (z - t[2].z)) / den;
            let b = ((t[2].z - t[0].z) * (x - t[2].x) + (t[0].x - t[2].x) * (z - t[2].z)) / den;
            let c = 1.0 - a - b;
            if a < -1e-4 || b < -1e-4 || c < -1e-4 {
                continue;
            }
            let q = a * t[0].y + b * t[1].y + c * t[2].y;
            if migliore.is_none_or(|m| (q - y).abs() < (m - y).abs()) {
                migliore = Some(q);
            }
        }
        migliore
    }

    pub fn in_piazza(&self, x: f64, z: f64) -> bool {
        self.quota_piazza(x, z, 0.0).is_some()
    }

    /// Visita i segmenti di strada vicini al punto.
    pub fn vicini(&self, x: f64, z: f64, mut f: impl FnMut(u32, u32)) {
        let (cx, cz) = (cella(x, CELLA), cella(z, CELLA));
        for ix in cx - 1..=cx + 1 {
            for iz in cz - 1..=cz + 1 {
                if let Some(l) = self.griglia.get(&(ix, iz)) {
                    for (s, i) in l {
                        f(*s, *i);
                    }
                }
            }
        }
    }

    pub fn segmento(&self, s: u32, i: u32) -> (DVec3, DVec3) {
        let p = &self.regione.strade[s as usize].punti;
        (DVec3::from(p[i as usize]), DVec3::from(p[i as usize + 1]))
    }

    /// Il punto sta sulla carreggiata (allargata di `margine`) di una strada diversa da `escludi`?
    /// Le gallerie non contano. `righe`: regole per la segnaletica (i riempimenti non la coprono).
    pub fn coperto(&self, x: f64, z: f64, y: f64, escludi: u32, margine: f64, righe: bool) -> bool {
        if self
            .quota_piazza(x, z, y)
            .is_some_and(|q| (q - y).abs() < 3.0)
        {
            return true;
        }
        let strade = &self.regione.strade;
        let io_veloce = righe && strade.get(escludi as usize).is_some_and(veloce);
        let mut si = false;
        self.vicini(x, z, |s, i| {
            if si || s == escludi {
                return;
            }
            let altra = &strade[s as usize];
            if altra.galleria || (righe && altra.riempimento) || altra.sotto_piazza {
                return;
            }
            let (a, b) = self.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(x, z), a, b);
            if (a.y + (b.y - a.y) * t - y).abs() > 3.5 {
                return;
            }
            let tra_veloci = io_veloce && veloce(altra);
            if tra_veloci && (t <= 0.0 || t >= 1.0 || s > escludi) {
                return;
            }
            let m = if tra_veloci { -0.05 } else { margine };
            if d < altra.larghezza_in(i as usize) as f64 / 2.0 + m {
                si = true;
            }
        });
        si
    }

    /// La strada `s`, a `dist` metri dal suo inizio, è il troncone che prosegue `io` vicino alla giunzione?
    fn e_seguito(&self, io: u32, s: u32, dist: f64) -> bool {
        const VICINO: f64 = 9.0;
        let cum = &self.progressive[s as usize];
        [false, true]
            .iter()
            .filter_map(|f| self.seguiti.get(&(io, *f)))
            .any(|q| {
                let d = if q.fine {
                    cum[cum.len() - 1] - dist
                } else {
                    dist
                };
                q.strada == s && d < VICINO
            })
    }

    /// Come [`Rete::coperto`], per i marciapiedi della strada `io`: conta solo l'asfalto che c'è davvero. Una strada che
    /// finisce non copre ciò che sta oltre la sua fine (il lato opposto di un incrocio a T), e il troncone che prosegue
    /// `io` non le toglie il bordo vicino alla giunzione.
    pub fn attraversa(&self, x: f64, z: f64, y: f64, io: u32, margine: f64) -> bool {
        if self
            .quota_piazza(x, z, y)
            .is_some_and(|q| (q - y).abs() < 3.0)
        {
            return true;
        }
        let strade = &self.regione.strade;
        let mut si = false;
        self.vicini(x, z, |s, i| {
            if si || s == io {
                return;
            }
            let altra = &strade[s as usize];
            if altra.galleria || altra.sotto_piazza {
                return;
            }
            let (a, b) = self.segmento(s, i);
            let p = DVec2::new(x, z);
            let (t, d) = sul_segmento(p, a, b);
            if (a.y + (b.y - a.y) * t - y).abs() > 3.5
                || d >= altra.larghezza_in(i as usize) as f64 / 2.0 + margine
            {
                return;
            }
            let ultimo = altra.punti.len() as u32 - 2;
            let ab = DVec2::new(b.x - a.x, b.z - a.z);
            let lungo = (p - DVec2::new(a.x, a.z)).dot(ab) / ab.length().max(1e-6);
            if (i == 0 && lungo < 0.0) || (i == ultimo && lungo > ab.length()) {
                return;
            }
            si = !self.e_seguito(io, s, self.progressive[s as usize][i as usize] + lungo);
        });
        si
    }

    /// Quota della strada più importante di `s` la cui carreggiata copre il punto: i bordi di chi entra seguono quel piano.
    ///
    /// Il secondo valore dice se lì l'altra è disegnata davvero: oltre la sua fine il nastro non c'è più, e scartare il
    /// proprio pezzo lascerebbe un buco nell'asfalto.
    pub fn quota_su_altra(&self, s: u32, x: f64, z: f64, y: f64) -> Option<(f64, bool)> {
        let strade = &self.regione.strade;
        let io = &strade[s as usize];
        let (mut quota, mut grado, mut disegnata) = (None, io.grado, false);
        self.vicini(x, z, |o, i| {
            let altra = &strade[o as usize];
            if o == s || altra.grado >= grado || altra.galleria || altra.sotto_piazza {
                return;
            }
            if altra.ponte && !io.riempimento {
                return;
            }
            let (a, b) = self.segmento(o, i);
            let (t, d) = sul_segmento(DVec2::new(x, z), a, b);
            if d > altra.larghezza_in(i as usize) as f64 / 2.0 + 0.05 {
                return;
            }
            // i due tronconi della stessa via si toccano senza accavallarsi
            let cum = &self.progressive[o as usize];
            if self.e_seguito(
                s,
                o,
                cum[i as usize] + (cum[i as usize + 1] - cum[i as usize]) * t,
            ) {
                return;
            }
            let q = a.y + (b.y - a.y) * t;
            if (q - y).abs() <= 3.0 {
                disegnata |= self.sul_nastro(o, i, DVec2::new(x, z));
                quota = Some(q);
                grado = altra.grado;
            }
        });
        quota.map(|q| (q, disegnata))
    }

    /// Il punto, che sta entro la larghezza del segmento, è davvero sul nastro disegnato e non oltre un suo capo?
    /// Oltre un punto interno decide il segmento accanto, tranne nello spicchio esterno della piega.
    fn sul_nastro(&self, s: u32, i: u32, p: DVec2) -> bool {
        let lungo = |i: u32| {
            let (a, b) = self.segmento(s, i);
            let d = DVec2::new(b.x - a.x, b.z - a.z);
            let l = d.length().max(1e-6);
            ((p - DVec2::new(a.x, a.z)).dot(d) / l, l)
        };
        let ultimo = self.regione.strade[s as usize].punti.len() as u32 - 2;
        let (q, l) = lungo(i);
        if q <= 0.0 {
            i > 0 && {
                let (q, l) = lungo(i - 1);
                q >= l
            }
        } else if q >= l {
            i < ultimo && lungo(i + 1).0 <= 0.0
        } else {
            true
        }
    }

    /// Quota massima del terreno disegnato in un punto: sotto l'impalcato di un ponte non deve bucare l'asfalto. Vale solo
    /// dove il terreno sta quasi alla quota del ponte (le spalle); infinito altrove.
    /// `ponti` viene da [`Rete::ponti`].
    pub fn sotto_ponte(&self, ponti: &[(u32, u32)], x: f64, z: f64, y: f64) -> f64 {
        let mut m = f64::INFINITY;
        for (s, i) in ponti.iter().copied() {
            let ponte = &self.regione.strade[s as usize];
            let (a, b) = self.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(x, z), a, b);
            let q = a.y + (b.y - a.y) * t;
            // mezzo passo di griglia in più: il triangolo che passa sotto il bordo
            let largo = ponte.larghezza_in(i as usize) as f64 / 2.0 + 2.0;
            if d < largo && (q - 0.4..q + 1.0).contains(&y) {
                m = m.min(q - 0.4);
            }
        }
        m
    }

    /// Segmenti di ponte nel tassello e in quelli attorno.
    pub fn ponti(&self, id: IdTassello) -> Vec<(u32, u32)> {
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| IdTassello::new(id.ix + dx, id.iz + dz)))
            .filter_map(|id| self.per_tassello.get(&id))
            .flatten()
            .filter(|(s, _)| {
                let s = &self.regione.strade[*s as usize];
                s.ponte && !s.galleria
            })
            .copied()
            .collect()
    }

    /// Il punto sta nel terrapieno di una strada (non di un ponte), alla sua quota: un ruscello lì passa in un tubo.
    pub fn sotto_strada(&self, x: f64, z: f64, y: f64) -> bool {
        let mut si = false;
        self.vicini(x, z, |s, i| {
            let altra = &self.regione.strade[s as usize];
            if si || altra.galleria || altra.ponte {
                return;
            }
            let (a, b) = self.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(x, z), a, b);
            si = d < altra.larghezza_in(i as usize) as f64 / 2.0 + 1.2
                && (a.y + (b.y - a.y) * t - y).abs() < 2.5;
        });
        si
    }

    /// Strada (non galleria) più vicina entro `raggio`: strada, segmento, t, distanza.
    pub fn piu_vicina(&self, x: f64, z: f64, raggio: f64) -> Option<(u32, u32, f64, f64)> {
        let mut m: Option<(u32, u32, f64, f64)> = None;
        self.vicini(x, z, |s, i| {
            let st = &self.regione.strade[s as usize];
            if st.galleria || st.riempimento {
                return;
            }
            let (a, b) = self.segmento(s, i);
            let (t, d) = sul_segmento(DVec2::new(x, z), a, b);
            if d <= raggio && m.is_none_or(|v| d < v.3) {
                m = Some((s, i, t, d));
            }
        });
        m
    }
}
