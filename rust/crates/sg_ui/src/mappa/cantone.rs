//! Tutto il Canton Ticino: confine, distretti, strade principali, località, laghi e regioni. I dati vengono da
//! `risorse/cantone.json` (vedi `strumenti/cantone/prepara.py`), il rilievo da `orizzonte.sgo`.

use super::atlante::{Percorso, Riquadro, distanza, punto_interno, riquadro, si_toccano};
use super::disegno::{PENNA, Posti, Quadro, Scritta, colma, metti_scritte, strisce, tinta};
use super::grande::{Carta, Quale, SchedaPunto};
use super::ricerca::Luogo;
use super::tavolozza::Rgb;
use crate::pagine::Attrezzi;
use crate::tema::Peso;
use bevy::prelude::{Commands, Vec2};
use serde::Deserialize;
use sg_dati::coord::{IdTassello, da_lv95};
use sg_dati::formato::Orizzonte;
use sg_mondo::Magazzino;
use std::path::Path as Cartella;
use std::sync::Arc;
use tiny_skia::{
    FillRule, LineCap, LineJoin, PathBuilder, PixmapMut, PremultipliedColorU8, Rect, Stroke,
    StrokeDash, Transform,
};

#[derive(Deserialize)]
struct FileCantone {
    confine: Vec<i32>,
    distretti: Vec<FileDistretto>,
    strade: Vec<FileStrada>,
    localita: Vec<FileLocalita>,
    laghi: Vec<FileLago>,
    fiumi: Vec<Vec<i32>>,
    regioni: Vec<FileRegione>,
}
#[derive(Deserialize)]
struct FileDistretto {
    n: String,
    p: Vec<i32>,
    e: [f64; 2],
}
#[derive(Deserialize)]
struct FileStrada {
    c: u8,
    n: String,
    p: Vec<i32>,
}
#[derive(Deserialize)]
struct FileLocalita {
    n: String,
    t: String,
    p: [f64; 2],
    a: f64,
}
#[derive(Deserialize)]
struct FileLago {
    n: String,
    p: Vec<i32>,
}
#[derive(Deserialize)]
struct FileRegione {
    id: String,
    /// LV95: est minimo e massimo, nord minimo e massimo.
    cuore: [f64; 4],
}

struct Strada {
    classe: u8,
    nome: String,
    linea: Percorso,
}
struct Localita {
    nome: String,
    ordine: u8,
    posto: [f32; 2],
}
struct Distretto {
    nome: String,
    posto: [f32; 2],
    contorno: Vec<[f32; 2]>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RegioneCantone {
    pub id: String,
    /// x minimo e massimo, z minimo e massimo.
    pub cuore: [f64; 4],
}

pub struct Cantone {
    confine: Vec<[f32; 2]>,
    distretti: Vec<Distretto>,
    strade: Vec<Strada>,
    localita: Vec<Localita>,
    laghi: Vec<(String, Riquadro, Vec<[f32; 2]>)>,
    fiumi: Vec<Percorso>,
    pub regioni: Vec<RegioneCantone>,
    ricerca: Vec<Luogo>,
    limiti: [f64; 4],
    rilievo: Option<(Arc<Orizzonte>, Vec<Rgb>)>,
    mag: Magazzino,
}

/// Dalle differenze ai punti in coordinate del gioco.
fn sciogli(p: &[i32]) -> Vec<[f32; 2]> {
    let (mut e, mut n) = (0i32, 0i32);
    p.as_chunks::<2>()
        .0
        .iter()
        .map(|d| {
            e += d[0];
            n += d[1];
            let (x, z) = da_lv95(f64::from(e), f64::from(n));
            [x as f32, z as f32]
        })
        .collect()
}

fn percorso(p: &[i32]) -> Percorso {
    let punti = sciogli(p);
    Percorso {
        r: riquadro(&punti),
        largo: 0.0,
        punti,
    }
}

fn dentro(c: &[[f32; 2]], x: f32, z: f32) -> bool {
    let mut si = false;
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
            si = !si;
        }
    }
    si
}

/// Colore di ogni punto del rilievo: dal verde dei fondovalle al chiaro delle cime, con la luce da nord-ovest.
fn colora(o: &Orizzonte) -> Vec<Rgb> {
    let (w, h) = (o.colonne as usize, o.righe as usize);
    let q = |c: usize, r: usize, v: u16| match o.quote[r * w + c] {
        0 => f32::from(v),
        n => f32::from(n),
    };
    let mut ris = Vec::with_capacity(w * h);
    for r in 0..h {
        for c in 0..w {
            let v = o.quote[r * w + c];
            if v == 0 {
                ris.push(FUORI);
                continue;
            }
            let quota = o.base + f32::from(v) * o.scala;
            let dx = q((c + 1).min(w - 1), r, v) - q(c.saturating_sub(1), r, v);
            let dz = q(c, (r + 1).min(h - 1), v) - q(c, r.saturating_sub(1), v);
            let luce = (1.0 - (dx + dz) * o.scala / (4.0 * o.passo) * 1.1).clamp(0.55, 1.3);
            let t = ((quota - 200.0) / 2600.0).clamp(0.0, 1.0);
            let tra =
                |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
            let k = if t < 0.35 {
                tra([176.0, 204.0, 156.0], [214.0, 208.0, 168.0], t / 0.35)
            } else if t < 0.7 {
                tra(
                    [214.0, 208.0, 168.0],
                    [222.0, 200.0, 182.0],
                    (t - 0.35) / 0.35,
                )
            } else {
                tra(
                    [222.0, 200.0, 182.0],
                    [248.0, 247.0, 248.0],
                    (t - 0.7) / 0.3,
                )
            };
            ris.push(k.map(|x| (x * luce).clamp(0.0, 255.0) as u8));
        }
    }
    ris
}

const FUORI: Rgb = [214, 219, 224];
const ACQUA: Rgb = [131, 184, 222];
const TESTO: Rgb = [24, 31, 40];
const VIOLA: Rgb = [112, 48, 134];
const BLU: Rgb = [22, 104, 214];

impl Cantone {
    pub fn leggi(risorse: &Cartella, mag: Magazzino) -> Result<Self, String> {
        let f = risorse.join("cantone.json");
        let testo = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let d: FileCantone =
            serde_json::from_str(&testo).map_err(|e| format!("{}: {e}", f.display()))?;
        Ok(Self::nuovo(d, mag))
    }

    fn nuovo(d: FileCantone, mag: Magazzino) -> Self {
        let confine = sciogli(&d.confine);
        let r = riquadro(&confine);
        let mut ricerca = Vec::new();
        let distretti: Vec<Distretto> = d
            .distretti
            .into_iter()
            .map(|z| {
                let (x, y) = da_lv95(z.e[0], z.e[1]);
                ricerca.push(Luogo::nuovo(&z.n, "Distretto", 0, x, y, 0.022));
                Distretto {
                    nome: z.n,
                    posto: [x as f32, y as f32],
                    contorno: sciogli(&z.p),
                }
            })
            .collect();
        let mut locali: Vec<(f64, Localita)> = d
            .localita
            .into_iter()
            .map(|l| {
                let (genere, ordine) = match l.t.as_str() {
                    "city" => ("Città", 0),
                    "town" => ("Città", 1),
                    "village" => ("Paese", 2),
                    "suburb" | "quarter" | "neighbourhood" => ("Quartiere", 4),
                    _ => ("Frazione", 3),
                };
                let (x, z) = da_lv95(l.p[0], l.p[1]);
                // senza testo si propongono solo le città: i paesi sono più di duecento
                let peso = if ordine < 2 { 1 } else { 2 + ordine };
                ricerca.push(Luogo::nuovo(&l.n, genere, peso, x, z, 0.09));
                let abitanti = l.a;
                let l = Localita {
                    nome: l.n,
                    ordine,
                    posto: [x as f32, z as f32],
                };
                (abitanti, l)
            })
            .collect();
        // a parità di importanza prima i comuni più popolosi
        locali.sort_by(|a, b| {
            (a.1.ordine, b.0)
                .partial_cmp(&(b.1.ordine, a.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let rilievo = mag.orizzonte().map(|o| {
            let c = colora(&o);
            (o, c)
        });
        let regioni = d
            .regioni
            .into_iter()
            .map(|r| {
                let ((x0, z1), (x1, z0)) = (
                    da_lv95(r.cuore[0], r.cuore[2]),
                    da_lv95(r.cuore[1], r.cuore[3]),
                );
                RegioneCantone {
                    id: r.id,
                    cuore: [x0, x1, z0, z1],
                }
            })
            .collect();
        Self {
            distretti,
            strade: d
                .strade
                .into_iter()
                .map(|s| Strada {
                    classe: s.c.min(2),
                    nome: s.n,
                    linea: percorso(&s.p),
                })
                .collect(),
            localita: locali.into_iter().map(|l| l.1).collect(),
            laghi: d
                .laghi
                .into_iter()
                .map(|l| {
                    let p = sciogli(&l.p);
                    (l.n, riquadro(&p), p)
                })
                .collect(),
            fiumi: d.fiumi.iter().map(|f| percorso(f)).collect(),
            regioni,
            ricerca,
            limiti: r.map(f64::from),
            confine,
            rilievo,
            mag,
        }
    }

    /// Nome del lago in un punto (anche per la mappa della regione).
    pub fn lago(&self, x: f64, z: f64) -> Option<String> {
        self.laghi
            .iter()
            .find(|l| !l.0.is_empty() && dentro(&l.2, x as f32, z as f32))
            .map(|l| l.0.clone())
    }

    pub fn regione(&self, x: f64, z: f64) -> Option<&RegioneCantone> {
        self.regioni
            .iter()
            .find(|r| x >= r.cuore[0] && x < r.cuore[1] && z >= r.cuore[2] && z < r.cuore[3])
    }

    /// La regione è su questo computer (anche se è arrivata a gioco aperto).
    pub fn c_e(&self, r: &RegioneCantone) -> bool {
        self.mag.scaffali().iter().any(|m| m.id == r.id)
    }

    fn quota(&self, x: f64, z: f64) -> Option<f32> {
        let (o, _) = self.rilievo.as_ref()?;
        let q = sg_mondo::magazzino::su_maglia(o, x, z);
        (q > 1.0).then_some(q)
    }

    fn vicina(&self, x: f64, z: f64, raggio: f64) -> Option<&Localita> {
        let d = |l: &Localita| (f64::from(l.posto[0]) - x).hypot(f64::from(l.posto[1]) - z);
        self.localita
            .iter()
            .filter(|l| d(l) < raggio)
            .min_by(|a, b| d(a).total_cmp(&d(b)))
    }

    fn distretto(&self, x: f64, z: f64) -> Option<&str> {
        self.distretti
            .iter()
            .find(|d| dentro(&d.contorno, x as f32, z as f32))
            .map(|d| d.nome.as_str())
    }

    fn fondo(&self, q: &Quadro, tela: &mut PixmapMut, y0: u32) {
        let px = |c: Rgb| PremultipliedColorU8::from_rgba(c[0], c[1], c[2], 255);
        let Some(fuori) = px(FUORI) else { return };
        let Some((o, colori)) = &self.rilievo else {
            tela.pixels_mut().fill(fuori);
            return;
        };
        let (w, h) = (o.colonne as usize, o.righe as usize);
        let largo = q.largo as usize;
        for (i, riga) in tela.pixels_mut().chunks_exact_mut(largo).enumerate() {
            let z =
                (f64::from(y0) + i as f64 + 0.5 - f64::from(q.alto) / 2.0) / q.scala + q.centro[1];
            let v = (z - o.z0) / f64::from(o.passo);
            if v < 0.0 || v >= (h - 1) as f64 {
                riga.fill(fuori);
                continue;
            }
            let (j, fz) = (v as usize, v.fract() as f32);
            for (c, p) in riga.iter_mut().enumerate() {
                let x = (c as f64 + 0.5 - f64::from(q.largo) / 2.0) / q.scala + q.centro[0];
                let u = (x - o.x0) / f64::from(o.passo);
                if u < 0.0 || u >= (w - 1) as f64 {
                    *p = fuori;
                    continue;
                }
                let (k, fx) = (j * w + u as usize, u.fract() as f32);
                let m = |n: usize| {
                    let q = |a: usize| f32::from(colori[a][n]);
                    let sopra = q(k) + (q(k + 1) - q(k)) * fx;
                    let sotto = q(k + w) + (q(k + w + 1) - q(k + w)) * fx;
                    (sopra + (sotto - sopra) * fz) as u8
                };
                *p = px([m(0), m(1), m(2)]).unwrap_or(fuori);
            }
        }
    }

    fn striscia(&self, q: &Quadro, tela: &mut PixmapMut, y0: u32) {
        self.fondo(q, tela, y0);
        let k = q.punto;
        let scala = q.scala / f64::from(k);
        let dy = y0 as f32;
        let i = Transform::identity();
        let tutto = q.riquadro();
        let sbordo = (12.0 * f64::from(k) / q.scala) as f32;
        let z = |y: u32| (q.centro[1] + (f64::from(y) - f64::from(q.alto) / 2.0) / q.scala) as f32;
        let vista = [
            tutto[0] - sbordo,
            tutto[1] + sbordo,
            z(y0) - sbordo,
            z(y0 + tela.height()) + sbordo,
        ];
        let linea = |b: &mut PathBuilder, p: &[[f32; 2]], chiudi: bool| {
            let mut prima = Vec2::MAX;
            for (n, m) in p.iter().enumerate() {
                let [x, y] = q.punto_di(*m);
                let v = Vec2::new(x, y - dy);
                if n == 0 {
                    b.move_to(v.x, v.y);
                } else if v.distance_squared(prima) > 0.8 || n + 1 == p.len() {
                    b.line_to(v.x, v.y);
                } else {
                    continue;
                }
                prima = v;
            }
            if chiudi {
                b.close();
            }
        };
        let tratto = |largo: f32| Stroke {
            width: largo * k,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        // fuori dal cantone: un velo chiaro, il gioco finisce al confine
        let mut b = PathBuilder::new();
        if let Some(r) = Rect::from_xywh(
            -20.0,
            -20.0,
            q.largo as f32 + 40.0,
            tela.height() as f32 + 40.0,
        ) {
            b.push_rect(r);
        }
        linea(&mut b, &self.confine, true);
        if let Some(p) = b.finish() {
            colma(tela, &p, &tinta(FUORI, 0.8), FillRule::EvenOdd, i, None);
        }
        for (_, _, p) in self.laghi.iter().filter(|l| si_toccano(&l.1, &vista)) {
            let mut b = PathBuilder::new();
            linea(&mut b, p, true);
            if let Some(p) = b.finish() {
                colma(tela, &p, &tinta(ACQUA, 1.0), FillRule::Winding, i, None);
            }
        }
        let mut b = PathBuilder::new();
        for f in self.fiumi.iter().filter(|f| si_toccano(&f.r, &vista)) {
            linea(&mut b, &f.punti, false);
        }
        if let Some(p) = b.finish() {
            tela.stroke_path(&p, &tinta(ACQUA, 1.0), &tratto(1.3), i, None);
        }
        // distretti e confine
        let mut b = PathBuilder::new();
        for d in &self.distretti {
            linea(&mut b, &d.contorno, true);
        }
        if let Some(p) = b.finish() {
            let mut t = tratto(1.1);
            t.line_cap = LineCap::Butt;
            t.dash = StrokeDash::new(vec![6.0 * k, 5.0 * k], 0.0);
            tela.stroke_path(&p, &tinta(VIOLA, 0.5), &t, i, None);
        }
        let mut b = PathBuilder::new();
        linea(&mut b, &self.confine, true);
        if let Some(p) = b.finish() {
            tela.stroke_path(&p, &tinta(VIOLA, 0.85), &tratto(2.2), i, None);
        }
        // strade: prima le secondarie, sopra le autostrade
        for (classe, largo, dentro, bordo, da) in [
            (2u8, 1.3f32, [255u8; 3], [150, 138, 118], 0.011),
            (1, 2.0, [250, 212, 98], [139, 113, 58], 0.0),
            (0, 2.9, [236, 140, 62], [128, 70, 26], 0.0),
        ] {
            if scala < da {
                continue;
            }
            let mut b = PathBuilder::new();
            for s in &self.strade {
                if s.classe == classe && si_toccano(&s.linea.r, &vista) {
                    linea(&mut b, &s.linea.punti, false);
                }
            }
            if let Some(p) = b.finish() {
                let largo = largo * if scala > 0.05 { 1.8 } else { 1.0 };
                tela.stroke_path(&p, &tinta(bordo, 1.0), &tratto(largo + 1.4), i, None);
                tela.stroke_path(&p, &tinta(dentro, 1.0), &tratto(largo), i, None);
            }
        }
        // regioni: un velo su quelle che non sono ancora sul computer, un bordo blu attorno alle altre
        for presente in [false, true] {
            let mut b = PathBuilder::new();
            for r in self.regioni.iter().filter(|r| self.c_e(r) == presente) {
                let c = r.cuore.map(|v| v as f32);
                let ([x0, y0], [x1, y1]) = (q.punto_di([c[0], c[2]]), q.punto_di([c[1], c[3]]));
                if let Some(r) = Rect::from_ltrb(x0, y0 - dy, x1, y1 - dy) {
                    b.push_rect(r);
                }
            }
            let Some(p) = b.finish() else { continue };
            if presente {
                colma(tela, &p, &tinta(BLU, 0.07), FillRule::Winding, i, None);
                tela.stroke_path(&p, &tinta(BLU, 0.9), &tratto(2.0), i, None);
            } else {
                colma(
                    tela,
                    &p,
                    &tinta([40, 50, 70], 0.10),
                    FillRule::Winding,
                    i,
                    None,
                );
                tela.stroke_path(&p, &tinta([40, 50, 70], 0.35), &tratto(1.0), i, None);
            }
        }
    }

    fn nomi(&self, q: &Quadro) -> (Vec<Scritta>, Vec<([f32; 2], f32)>) {
        let k = q.punto;
        let scala = q.scala / f64::from(k);
        let mut posti = Posti::default();
        if let Some(p) = q.evita {
            let [x, y] = q.punto_di(p);
            posti.prendi(x, y, 30.0 * k, 30.0 * k);
        }
        let mut scritte = Vec::new();
        let mut punti = Vec::new();
        let (l, h) = (q.largo as f32, q.alto as f32);
        let mut metti = |t: &str, peso, misura: f32, spazio: f32, p: [f32; 2], colore, velo| {
            if let Some(percorso) = PENNA.percorso(t, peso, misura * k, spazio * k, p, 0.0) {
                scritte.push(Scritta {
                    percorso,
                    colore,
                    alone: [255; 3],
                    bordo: 1.7 * k,
                    velo,
                });
            }
        };
        let massimo = match scala {
            s if s < 0.007 => 1,
            s if s < 0.02 => 2,
            s if s < 0.06 => 3,
            _ => 4,
        };
        // le città prima di tutto, poi i distretti, poi il resto
        let mut distretti = scala < 0.03;
        for luogo in self.localita.iter().take_while(|l| l.ordine <= massimo) {
            if luogo.ordine > 1 && distretti {
                distretti = false;
                for d in &self.distretti {
                    let p = q.punto_di(d.posto);
                    let t = d.nome.to_uppercase();
                    let largo = PENNA.larga(&t, Peso::Forte, 15.0 * k, 2.0 * k);
                    if posti.prendi(p[0], p[1], largo + 6.0 * k, 20.0 * k) {
                        metti(&t, Peso::Forte, 15.0, 2.0, p, VIOLA, 0.7);
                    }
                }
            }
            let [x, y] = q.punto_di(luogo.posto);
            if x < 0.0 || x > l || y < 0.0 || y > h {
                continue;
            }
            let (peso, misura) = match luogo.ordine {
                0 | 1 => (Peso::Forte, 17.0),
                2 => (Peso::Forte, 13.5),
                _ => (Peso::Medio, 12.5),
            };
            let largo = PENNA.larga(&luogo.nome, peso, misura * k, 0.0);
            // sopra il suo punto, o sotto se sopra non c'è posto
            let libero = [-0.85, 0.95]
                .map(|d| y + d * misura * k)
                .into_iter()
                .find(|s| posti.prendi(x, *s, largo + 6.0 * k, misura * 1.25 * k));
            let Some(sopra) = libero else { continue };
            punti.push(([x, y], if luogo.ordine < 2 { 3.4 } else { 2.3 } * k));
            metti(&luogo.nome, peso, misura, 0.0, [x, sopra], TESTO, 0.9);
        }
        if scala > 0.006 {
            for (nome, r, p) in &self.laghi {
                let largo = (r[1] - r[0]) * q.scala as f32;
                let testo = PENNA.larga(nome, Peso::Medio, 14.0 * k, 0.0);
                if nome.is_empty() || largo < testo * 0.7 {
                    continue;
                }
                if let Some(c) = punto_interno(p, r) {
                    let p = q.punto_di(c);
                    if posti.prendi(p[0], p[1], testo, 18.0 * k) {
                        metti(nome, Peso::Medio, 14.0, 0.0, p, [30, 84, 128], 0.8);
                    }
                }
            }
        }
        (scritte, punti)
    }
}

impl Carta for Cantone {
    fn limiti(&self) -> [f64; 4] {
        self.limiti
    }
    fn scala_massima(&self) -> f64 {
        0.5
    }
    fn disegna(&self, q: &Quadro) -> Vec<u8> {
        let (scritte, punti) = if q.nomi {
            self.nomi(q)
        } else {
            Default::default()
        };
        strisce(q, true, |tela, y0| {
            self.striscia(q, tela, y0);
            let t = Transform::from_translate(0.0, -(y0 as f32));
            for (p, r) in &punti {
                if let Some(c) = PathBuilder::from_circle(p[0], p[1], *r) {
                    colma(tela, &c, &tinta(TESTO, 1.0), FillRule::Winding, t, None);
                }
            }
            metti_scritte(tela, &scritte, t);
        })
    }
    fn luoghi(&self) -> &[Luogo] {
        &self.ricerca
    }
    fn punto(&self, x: f64, z: f64, nome: &str) -> SchedaPunto {
        let distretto = self.distretto(x, z);
        let vicina = self.vicina(x, z, 2500.0);
        let titolo = match (nome.is_empty(), vicina, distretto) {
            (false, ..) => nome.to_string(),
            (true, Some(l), _) => l.nome.clone(),
            (true, None, Some(d)) => d.to_string(),
            _ => "Punto sulla mappa".into(),
        };
        let mut righe = Vec::new();
        if let Some(d) = distretto.filter(|d| *d != titolo) {
            righe.push(format!("Distretto: {d}"));
        }
        let strada = self
            .strade
            .iter()
            .filter(|s| !s.nome.is_empty())
            .map(|s| (s, distanza(&s.linea.punti, x as f32, z as f32)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|s| s.1 < 250.0);
        if let Some((s, _)) = strada {
            // più numeri insieme nei dati: "2;13"
            righe.push(format!("Strada: {}", s.nome.replace(';', ", ")));
        }
        if let Some(q) = self.quota(x, z) {
            righe.push(format!("Quota: {q:.0} m"));
        }
        righe.push(format!("LV95: {}", super::testo_lv95(x, z)));
        let in_ticino = dentro(&self.confine, x as f32, z as f32);
        let pronta = in_ticino && self.mag.esiste(IdTassello::che_contiene(x, z));
        let nota = match (in_ticino, pronta) {
            (false, _) => "Fuori dal Canton Ticino.",
            // cosa si può fare lo dice il pannello, che sa a che punto è lo scaricamento
            (true, false) => "",
            (true, true) => "",
        };
        SchedaPunto {
            titolo,
            righe,
            nota: nota.into(),
            si_parte: pronta,
            manca: (in_ticino && !pronta)
                .then(|| self.regione(x, z).map(|r| r.id.clone()))
                .flatten(),
        }
    }
    fn sotto(&self, x: f64, z: f64, _scala: f64) -> String {
        let quota = self
            .quota(x, z)
            .map(|q| format!("   {q:.0} m"))
            .unwrap_or_default();
        format!("{}{quota}", super::testo_lv95(x, z))
    }
    fn stato(&self) -> String {
        let quante = self.regioni.iter().filter(|r| self.c_e(r)).count();
        let tutte = self.regioni.len();
        let ci_sono = if quante == 1 {
            "1 regione".into()
        } else {
            format!("{quante} regioni")
        };
        format!("{ci_sono} su {tutte} su questo computer (bordo blu).")
    }
}

pub(crate) fn monta(commands: &mut Commands, a: &Attrezzi) {
    super::grande::monta_carta(commands, a, Quale::Cantone);
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn dalle_differenze_ai_punti() {
        // LV95 2'704'000 / 1'114'000 è l'origine del gioco; z cresce verso sud
        let p = sciogli(&[2_704_000, 1_114_000, 100, 50, -30, -250]);
        assert_eq!(p, [[0.0, 0.0], [100.0, -50.0], [70.0, 200.0]]);
    }

    #[test]
    fn il_file_del_cantone_si_legge() {
        let c = Cartella::new(env!("CARGO_MANIFEST_DIR")).join("../../risorse");
        // senza regioni sul disco
        let (mag, _) = Magazzino::apri(Cartella::new("cartella che non c'è"));
        let k = Cantone::leggi(&c, mag).unwrap();
        assert!(k.localita.len() > 900 && k.strade.len() > 5000);
        assert_eq!(k.regioni.len(), 19);
        assert!(k.regioni.iter().all(|r| !k.c_e(r)));
        // Piazza Grande a Locarno
        assert_eq!(k.distretto(804.0, -18.0), Some("Locarnese"));
        assert_eq!(k.vicina(804.0, -18.0, 2500.0).unwrap().nome, "Locarno");
        assert_eq!(k.regione(804.0, -18.0).unwrap().id, "R_2696_1106");
        assert!(!k.punto(804.0, -18.0, "").si_parte, "la regione non c'è");
        assert!(
            k.lago(-1000.0, 3500.0)
                .is_some_and(|l| l.contains("Maggiore"))
        );
        let q = super::super::ricerca::cerca(&k.ricerca, "lugano", 5);
        assert_eq!(k.ricerca[q[0]].nome, "Lugano");
    }
}
