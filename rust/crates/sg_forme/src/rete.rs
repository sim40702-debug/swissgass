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
}

/// Tratto di strada occupato da un raccordo: lì il marciapiede gira l'angolo.
#[derive(Clone, Copy, Debug)]
pub struct Taglio {
    pub punto: u32,
    pub avanti: bool,
    /// Lunghezza occupata sul lato +1 e sul lato -1 guardando nel verso dei punti… del braccio.
    pub l: f64,
    pub r: f64,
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
    let mut retto = if pts.len() > 1 { pts[pts.len() - 1].1 } else { 0.0 };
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
        r
    }

    fn calcola_raccordi(&mut self) {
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
                let limite = (a.retto - t).min(c.retto - u).min(14.0);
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
                });
                let (ta, tc) = (t + tt, u + tt);
                b[ia].taglio_l = b[ia].taglio_l.max(ta);
                b[ic].taglio_r = b[ic].taglio_r.max(tc);
            }
            for a in &b {
                if a.taglio_l > 0.0 || a.taglio_r > 0.0 {
                    self.tagli.entry(a.s).or_default().push(Taglio {
                        punto: a.i,
                        avanti: a.avanti,
                        l: a.taglio_l,
                        r: a.taglio_r,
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
        (
            DVec3::from(p[i as usize]),
            DVec3::from(p[i as usize + 1]),
        )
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
            let q = a.y + (b.y - a.y) * t;
            if (q - y).abs() <= 3.0 {
                let ultimo = altra.punti.len() as u32 - 2;
                let oltre = (i == 0 && t <= 0.0) || (i == ultimo && t >= 1.0);
                disegnata |= !oltre;
                quota = Some(q);
                grado = altra.grado;
            }
        });
        quota.map(|q| (q, disegnata))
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
