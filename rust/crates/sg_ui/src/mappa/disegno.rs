//! Disegna una vista dell'atlante su un'immagine, con il processore. L'immagine si divide in strisce che si disegnano
//! insieme; le scritte si decidono prima, tutte in una volta, così non si sovrappongono e non si spezzano.

use super::atlante::{
    Atlante, Interesse, Percorso, Poligono, Rilievo, Riquadro, StradaMappa, Verde, si_toccano,
};
use super::scritte::Penna;
use super::tavolozza::{Rgb, Tavolozza};
use super::{Livelli, Livello};
use crate::tema::Peso;
use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;
use sg_dati::coord::IdTassello;
use std::sync::LazyLock;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapMut,
    PremultipliedColorU8, Rect, Stroke, StrokeDash, Transform,
};

/// Cosa si guarda.
#[derive(Clone, Debug, PartialEq)]
pub struct Quadro {
    /// Centro in coordinate del gioco.
    pub centro: [f64; 2],
    /// Punti dell'immagine per metro.
    pub scala: f64,
    pub largo: u32,
    pub alto: u32,
    pub notte: bool,
    /// Grandezza di linee e scritte: punti dell'immagine per punto del tema.
    pub punto: f32,
    pub livelli: Livelli,
    /// Con le scritte.
    pub nomi: bool,
    /// Dove sta il veicolo: lì sopra non si scrive.
    pub evita: Option<[f32; 2]>,
}

impl Quadro {
    pub fn riquadro(&self) -> Riquadro {
        let (mx, mz) = (
            f64::from(self.largo) / 2.0 / self.scala,
            f64::from(self.alto) / 2.0 / self.scala,
        );
        let [x, z] = self.centro;
        [
            (x - mx) as f32,
            (x + mx) as f32,
            (z - mz) as f32,
            (z + mz) as f32,
        ]
    }
    /// Da metri a punti dell'immagine. La differenza si fa in f64: niente tremolii lontano dall'origine.
    pub fn punto_di(&self, p: [f32; 2]) -> [f32; 2] {
        [
            ((f64::from(p[0]) - self.centro[0]) * self.scala + f64::from(self.largo) / 2.0) as f32,
            ((f64::from(p[1]) - self.centro[1]) * self.scala + f64::from(self.alto) / 2.0) as f32,
        ]
    }
}

pub(super) static PENNA: LazyLock<Penna> = LazyLock::new(Penna::default);

pub(super) fn tinta(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    p.set_color(Color::from_rgba8(c[0], c[1], c[2], (a * 255.0) as u8));
    p
}

/// Come `fill_path`, ma le forme schiacciate su una linea si saltano in silenzio (tiny-skia avvisa ogni volta).
pub(super) fn colma(
    tela: &mut PixmapMut,
    p: &Path,
    c: &Paint,
    regola: FillRule,
    t: Transform,
    m: Option<&tiny_skia::Mask>,
) {
    let b = p.bounds();
    if b.width() > 1e-3 && b.height() > 1e-3 {
        tela.fill_path(p, c, regola, t, m);
    }
}

fn mescola(a: [f32; 3], b: Rgb, k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (f32::from(b[i]) - a[i]) * k)
}

/// Una scritta già messa al suo posto.
pub(super) struct Scritta {
    pub percorso: Path,
    pub colore: Rgb,
    pub alone: Rgb,
    pub bordo: f32,
    /// Forza dell'alone.
    pub velo: f32,
}

/// Simbolo tondo di un punto di interesse.
struct Simbolo {
    tipo: Interesse,
    posto: [f32; 2],
}

/// Rettangoli già occupati da scritte.
#[derive(Default)]
pub(super) struct Posti(Vec<[f32; 4]>);

impl Posti {
    /// Prende il posto (centro e misure) se è libero.
    pub fn prendi(&mut self, x: f32, y: f32, l: f32, a: f32) -> bool {
        let r = [x - l / 2.0, x + l / 2.0, y - a / 2.0, y + a / 2.0];
        if self
            .0
            .iter()
            .any(|q| r[0] < q[1] && r[1] > q[0] && r[2] < q[3] && r[3] > q[2])
        {
            return false;
        }
        self.0.push(r);
        true
    }
}

/// Disegna e ritorna i punti RGBA. `insieme` usa tutti i processori: solo a gioco fermo.
pub fn disegna(a: &Atlante, q: &Quadro, insieme: bool) -> Vec<u8> {
    let (scritte, simboli) = if q.nomi {
        nomi(a, q)
    } else {
        (Vec::new(), Vec::new())
    };
    strisce(q, insieme, |tela, y0| {
        striscia(a, q, tela, y0);
        let t = Transform::from_translate(0.0, -(y0 as f32));
        for s in &simboli {
            simbolo(tela, s, q, t);
        }
        metti_scritte(tela, &scritte, t);
    })
}

/// Divide l'immagine in strisce, le disegna e le unisce.
pub(super) fn strisce(
    q: &Quadro,
    insieme: bool,
    f: impl Fn(&mut PixmapMut, u32) + Sync,
) -> Vec<u8> {
    let riga = q.largo as usize * 4;
    let mut dati = vec![0u8; riga * q.alto as usize];
    let alte = if insieme {
        (q.alto / 12).max(64)
    } else {
        q.alto.max(1)
    };
    let una = |(i, d): (usize, &mut [u8])| {
        let h = (d.len() / riga) as u32;
        if let Some(mut t) = PixmapMut::from_bytes(d, q.largo, h) {
            f(&mut t, i as u32 * alte);
        }
    };
    if insieme {
        dati.par_chunks_mut(riga * alte as usize)
            .enumerate()
            .for_each(una);
    } else {
        dati.chunks_mut(riga * alte as usize)
            .enumerate()
            .for_each(una);
    }
    dati
}

pub(super) fn metti_scritte(tela: &mut PixmapMut, scritte: &[Scritta], t: Transform) {
    let alta = tela.height() as f32;
    for s in scritte {
        let b = s.percorso.bounds();
        if b.bottom() + s.bordo + t.ty < 0.0 || b.top() - s.bordo + t.ty > alta {
            continue;
        }
        let bordo = Stroke {
            width: s.bordo * 2.0,
            line_join: LineJoin::Round,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        tela.stroke_path(&s.percorso, &tinta(s.alone, s.velo), &bordo, t, None);
        colma(
            tela,
            &s.percorso,
            &tinta(s.colore, 1.0),
            FillRule::Winding,
            t,
            None,
        );
    }
}

/// Metri per posto del rilievo: dove cade ogni punto dell'immagine.
fn campiona(r: &Rilievo, v: &[u8], c: usize, i: usize, fx: f32, fz: f32) -> f32 {
    let k = i * r.colonne + c;
    let q = |k: usize| f32::from(v[k]);
    let sopra = q(k) + (q(k + 1) - q(k)) * fx;
    let sotto = q(k + r.colonne) + (q(k + r.colonne + 1) - q(k + r.colonne)) * fx;
    sopra + (sotto - sopra) * fz
}

fn fondo(a: &Atlante, q: &Quadro, tela: &mut PixmapMut, y0: u32) {
    let tav = Tavolozza::di(q.notte);
    let r = &a.rilievo;
    let vuoto = PremultipliedColorU8::from_rgba(tav.vuoto[0], tav.vuoto[1], tav.vuoto[2], 255);
    let Some(vuoto) = vuoto else { return };
    if r.colonne < 2 || r.righe < 2 {
        tela.pixels_mut().fill(vuoto);
        return;
    }
    let (ombra, bosco, quartieri) = (
        q.livelli.acceso(Livello::Rilievo),
        q.livelli.acceso(Livello::Boschi),
        q.livelli.acceso(Livello::Quartieri) && q.scala < 0.9,
    );
    let largo = q.largo as usize;
    let mondo = |p: usize, meta: u32, centro: f64| {
        (p as f64 + 0.5 - f64::from(meta) / 2.0) / q.scala + centro
    };
    let colonne: Vec<(usize, f32, f64)> = (0..largo)
        .map(|c| {
            let x = mondo(c, q.largo, q.centro[0]);
            let u = (x - r.x0) / r.passo;
            if u < 0.0 || u >= (r.colonne - 1) as f64 {
                return (usize::MAX, 0.0, x);
            }
            (u as usize, u.fract() as f32, x)
        })
        .collect();
    // larghezza della sfumatura del bosco: nitida da vicino, morbida quanto un punto
    let netto = (q.scala * r.passo).max(1.0) as f32;
    for (i, riga) in tela.pixels_mut().chunks_exact_mut(largo).enumerate() {
        let z = mondo(i + y0 as usize, q.alto, q.centro[1]);
        let v = (z - r.z0) / r.passo;
        if v < 0.0 || v >= (r.righe - 1) as f64 {
            riga.fill(vuoto);
            continue;
        }
        let (j, fz) = (v as usize, v.fract() as f32);
        for (p, (c, fx, x)) in riga.iter_mut().zip(&colonne) {
            if *c == usize::MAX || r.luce[j * r.colonne + c] == 0 {
                *p = vuoto;
                continue;
            }
            let mut colore = tav.terra.map(f32::from);
            if quartieri {
                let qui = a
                    .quartieri
                    .iter()
                    .find(|g| *x >= g.0[0] && *x < g.0[1] && z >= g.0[2] && z < g.0[3]);
                if let Some((_, g)) = qui.map(|q| &**q) {
                    // tra le celle da 80 m si sfuma: niente quadretti
                    let mut somma = [0.0f32; 5];
                    let (ux, uz) = ((x - g.x0) / 80.0 - 0.5, (z - g.z0) / 80.0 - 0.5);
                    let (kx, kz) = (ux.fract() as f32, uz.fract() as f32);
                    for (dx, dz, k) in [
                        (0.0, 0.0, (1.0 - kx) * (1.0 - kz)),
                        (1.0, 0.0, kx * (1.0 - kz)),
                        (0.0, 1.0, (1.0 - kx) * kz),
                        (1.0, 1.0, kx * kz),
                    ] {
                        let genere = g.qui(x + (dx - 0.5) * 80.0, z + (dz - 0.5) * 80.0).1;
                        somma[usize::from(genere.min(4))] += k;
                    }
                    for (n, (tinta, forza)) in tav.quartieri.iter().enumerate() {
                        if somma[n + 1] > 0.0 {
                            colore = mescola(colore, *tinta, somma[n + 1] * forza);
                        }
                    }
                }
            }
            if bosco {
                let b = campiona(r, &r.bosco, *c, j, *fx, fz) / 255.0;
                let k = ((b - 0.45) * netto + 0.5).clamp(0.0, 1.0);
                if k > 0.0 {
                    colore = mescola(colore, tav.bosco, k);
                }
            }
            if ombra {
                let l = (campiona(r, &r.luce, *c, j, *fx, fz) - 128.0) / 127.0;
                // in ombra si scurisce molto, al sole si schiarisce poco: se no i pendii chiari diventano bianchi
                let k = 1.0 + l * tav.rilievo * if l < 0.0 { 1.5 } else { 0.22 };
                colore = colore.map(|v| v * k);
            }
            let [cr, cg, cb] = colore.map(|v| v.clamp(0.0, 255.0) as u8);
            *p = PremultipliedColorU8::from_rgba(cr, cg, cb, 255).unwrap_or(vuoto);
        }
    }
}

/// Aggiunge una linea al percorso saltando i punti troppo vicini.
fn aggiungi(b: &mut PathBuilder, punti: &[[f32; 2]], q: &Quadro, dy: f32, chiudi: bool) {
    let mut prima = [f32::MAX; 2];
    let ultimo = punti.len().saturating_sub(1);
    for (i, p) in punti.iter().enumerate() {
        let [x, y] = q.punto_di(*p);
        if i == 0 {
            b.move_to(x, y - dy);
        } else if i == ultimo || (x - prima[0]).abs() + (y - prima[1]).abs() > 0.9 {
            b.line_to(x, y - dy);
        } else {
            continue;
        }
        prima = [x, y];
    }
    if chiudi && punti.len() > 2 {
        b.close();
    }
}

fn riempi<'a>(
    tela: &mut PixmapMut,
    forme: impl Iterator<Item = &'a Poligono>,
    q: &Quadro,
    dy: f32,
    c: Rgb,
    vista: &Riquadro,
) {
    // uno per uno: due poligoni che si toccano non si bucano a vicenda
    let p = tinta(c, 1.0);
    for f in forme.filter(|f| si_toccano(&f.r, vista)) {
        let mut b = PathBuilder::new();
        for a in &f.anelli {
            aggiungi(&mut b, a, q, dy, true);
        }
        if let Some(path) = b.finish() {
            colma(
                tela,
                &path,
                &p,
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
        }
    }
}

fn tratto(largo: f32, tratteggio: Option<[f32; 2]>) -> Stroke {
    Stroke {
        width: largo,
        line_cap: if tratteggio.is_some() {
            LineCap::Butt
        } else {
            LineCap::Round
        },
        line_join: LineJoin::Round,
        dash: tratteggio.and_then(|d| StrokeDash::new(d.to_vec(), 0.0)),
        ..Stroke::default()
    }
}

fn traccia<'a>(
    tela: &mut PixmapMut,
    linee: impl Iterator<Item = &'a [[f32; 2]]>,
    q: &Quadro,
    dy: f32,
    c: Rgb,
    t: &Stroke,
) {
    let mut b = PathBuilder::new();
    for l in linee {
        aggiungi(&mut b, l, q, dy, false);
    }
    if let Some(p) = b.finish() {
        tela.stroke_path(&p, &tinta(c, 1.0), t, Transform::identity(), None);
    }
}

/// Larghezza in metri, minimo in punti, larghezza del bordo, e da quale scala (punti per metro) si vede ogni classe.
const CLASSI: [(f32, f32, f32, f64); 7] = [
    (3.5, 0.8, 0.8, 0.35),
    (5.0, 1.0, 0.9, 0.05),
    (6.5, 1.4, 1.1, 0.02),
    (8.0, 1.8, 1.2, 0.0),
    (9.0, 2.3, 1.3, 0.0),
    (10.0, 2.7, 1.4, 0.0),
    (12.0, 3.1, 1.5, 0.0),
];

fn larghezza(classe: u8, q: &Quadro) -> f32 {
    let (m, min, ..) = CLASSI[usize::from(classe)];
    (min * q.punto).max(m * q.scala as f32 * 1.1)
}

fn strade(tela: &mut PixmapMut, vis: &[&StradaMappa], q: &Quadro, dy: f32) {
    let tav = Tavolozza::di(q.notte);
    let vede =
        |s: &&&StradaMappa| q.scala * f64::from(1.0 / q.punto) >= CLASSI[usize::from(s.classe)].3;
    let gallerie = vis
        .iter()
        .filter(vede)
        .filter(|s| s.galleria && s.classe >= 2);
    let d = [5.0 * q.punto, 4.0 * q.punto];
    traccia(
        tela,
        gallerie.map(|s| s.punti.as_slice()),
        q,
        dy,
        tav.bordi[1],
        &tratto((1.4 * q.punto).max(4.0 * q.scala as f32), Some(d)),
    );
    // da lontano il bordo delle strade piccole le farebbe diventare una macchia grigia
    let bordo = |c: u8| {
        let largo = larghezza(c, q);
        if largo < 2.0 * q.punto {
            0.9 * q.punto
        } else {
            1.7 * CLASSI[usize::from(c)].2 * q.punto
        }
    };
    let di = |classe: u8, ponti: bool| {
        vis.iter()
            .filter(vede)
            .filter(move |s| !s.galleria && s.classe == classe && (!ponti || s.ponte))
            .map(|s| s.punti.as_slice())
    };
    for c in 0..7u8 {
        traccia(
            tela,
            di(c, false),
            q,
            dy,
            tav.bordi[usize::from(c)],
            &tratto(larghezza(c, q) + bordo(c), None),
        );
        traccia(
            tela,
            di(c, false),
            q,
            dy,
            tav.strade[usize::from(c)],
            &tratto(larghezza(c, q), None),
        );
    }
    // i ponti passano sopra: bordo scuro ai lati
    if q.scala > 0.12 {
        for c in 1..7u8 {
            traccia(
                tela,
                di(c, true),
                q,
                dy,
                tav.ponte,
                &tratto(larghezza(c, q) + bordo(c) * 1.3, None),
            );
            traccia(
                tela,
                di(c, true),
                q,
                dy,
                tav.strade[usize::from(c)],
                &tratto(larghezza(c, q), None),
            );
        }
    }
}

fn striscia(a: &Atlante, q: &Quadro, tela: &mut PixmapMut, y0: u32) {
    let tav = Tavolozza::di(q.notte);
    let dy = y0 as f32;
    // riquadro della striscia, un poco più grande per bordi e linee larghe
    let tutto = q.riquadro();
    let sbordo = (14.0 * f64::from(q.punto) / q.scala) as f32 + 10.0;
    let z = |y: u32| (q.centro[1] + (f64::from(y) - f64::from(q.alto) / 2.0) / q.scala) as f32;
    let vista = [
        tutto[0] - sbordo,
        tutto[1] + sbordo,
        z(y0) - sbordo,
        z(y0 + tela.height()) + sbordo,
    ];
    let l = |x: Livello| q.livelli.acceso(x);
    fondo(a, q, tela, y0);
    if l(Livello::Boschi) && q.scala > 0.03 {
        for (tipo, c) in [
            (Verde::Prato, tav.prato),
            (Verde::Parco, tav.parco),
            (Verde::Cimitero, tav.cimitero),
            (Verde::Sport, tav.sport),
        ] {
            riempi(
                tela,
                a.verdi.iter().filter(|v| v.0 == tipo).map(|v| &v.1),
                q,
                dy,
                c,
                &vista,
            );
        }
    }
    if l(Livello::Acque) {
        riempi(tela, a.acque.iter().map(|p| &**p), q, dy, tav.acqua, &vista);
        for f in a.fiumi.iter().filter(|f| si_toccano(&f.r, &vista)) {
            let largo = (1.1 * q.punto).max(f.largo * q.scala as f32);
            traccia(
                tela,
                std::iter::once(f.punti.as_slice()),
                q,
                dy,
                tav.acqua,
                &tratto(largo, None),
            );
        }
    }
    if l(Livello::Edifici) && q.scala > 0.22 {
        edifici(a, tela, q, dy, &vista);
    }
    let vis = if l(Livello::Strade) {
        a.strade_in(&vista)
    } else {
        Vec::new()
    };
    strade(tela, &vis, q, dy);
    if l(Livello::Ferrovie) {
        let v = |p: &&std::sync::Arc<Percorso>| si_toccano(&p.r, &vista);
        let largo = (1.6 * q.punto).max(2.2 * q.scala as f32);
        let binari = || a.ferrovie.iter().filter(v).map(|f| f.punti.as_slice());
        traccia(tela, binari(), q, dy, tav.ferrovia, &tratto(largo, None));
        if q.scala > 0.05 {
            let d = [6.0 * q.punto, 6.0 * q.punto];
            let dentro = if q.notte { tav.terra } else { tav.alone };
            traccia(tela, binari(), q, dy, dentro, &tratto(largo * 0.5, Some(d)));
        }
        let d = [5.0 * q.punto, 3.0 * q.punto];
        let funi = a.funivie.iter().filter(v).map(|f| f.punti.as_slice());
        traccia(
            tela,
            funi,
            q,
            dy,
            tav.funivia,
            &tratto(1.6 * q.punto, Some(d)),
        );
    }
    if l(Livello::Zone) && q.scala < 0.4 * f64::from(q.punto) {
        let mut b = PathBuilder::new();
        for l in a.zone.iter().flat_map(|z| &z.confini) {
            aggiungi(&mut b, l, q, dy, false);
        }
        if let Some(p) = b.finish() {
            let t = tratto(1.5 * q.punto, Some([7.0 * q.punto, 6.0 * q.punto]));
            tela.stroke_path(&p, &tinta(tav.zona, 0.5), &t, Transform::identity(), None);
        }
    }
}

fn edifici(a: &Atlante, tela: &mut PixmapMut, q: &Quadro, dy: f32, vista: &Riquadro) {
    let tav = Tavolozza::di(q.notte);
    let da = IdTassello::che_contiene(f64::from(vista[0]), f64::from(vista[2]));
    let al = IdTassello::che_contiene(f64::from(vista[1]), f64::from(vista[3]));
    let (mut case, mut chiese) = (PathBuilder::new(), PathBuilder::new());
    let piccole = q.scala < 0.9;
    for iz in da.iz..=al.iz {
        for ix in da.ix..=al.ix {
            for (r, chiesa, p) in &a.case_di(IdTassello::new(ix, iz)).case {
                if !si_toccano(r, vista) {
                    continue;
                }
                let b = if *chiesa { &mut chiese } else { &mut case };
                // da lontano basta il riquadro: è più piccolo di pochi punti
                let lato = (r[1] - r[0]).max(r[3] - r[2]) * q.scala as f32;
                if piccole && lato < 7.0 {
                    let ([x0, y0], [x1, y1]) = (q.punto_di([r[0], r[2]]), q.punto_di([r[1], r[3]]));
                    if let Some(k) =
                        Rect::from_xywh(x0, y0 - dy, (x1 - x0).max(0.8), (y1 - y0).max(0.8))
                    {
                        b.push_rect(k);
                    }
                } else {
                    aggiungi(b, p, q, dy, true);
                }
            }
        }
    }
    let t = Transform::identity();
    if let Some(p) = case.finish() {
        colma(
            tela,
            &p,
            &tinta(tav.edificio, 1.0),
            FillRule::Winding,
            t,
            None,
        );
        if q.scala > 1.2 {
            tela.stroke_path(
                &p,
                &tinta(tav.edificio_bordo, 1.0),
                &tratto(0.8 * q.punto, None),
                t,
                None,
            );
        }
    }
    if let Some(p) = chiese.finish() {
        colma(
            tela,
            &p,
            &tinta(tav.chiesa, 1.0),
            FillRule::Winding,
            t,
            None,
        );
    }
}

// ------------------------------------------------------------------------------------------------------ nomi

/// Decide quali scritte e simboli ci stanno: prima i paesi, poi i laghi, le stazioni, le strade.
fn nomi(a: &Atlante, q: &Quadro) -> (Vec<Scritta>, Vec<Simbolo>) {
    let tav = Tavolozza::di(q.notte);
    let k = q.punto;
    let scala = q.scala / f64::from(k);
    let vista = q.riquadro();
    let (l, h) = (q.largo as f32, q.alto as f32);
    let mut posti = Posti::default();
    let mut scritte = Vec::new();
    let mut simboli = Vec::new();
    if let Some(p) = q.evita {
        let [x, y] = q.punto_di(p);
        posti.prendi(x, y, 34.0 * k, 34.0 * k);
    }
    let mut metti =
        |posti: &mut Posti, t: &str, peso, misura: f32, [x, y]: [f32; 2], colore: Rgb| -> bool {
            let misura = misura * k;
            let largo = PENNA.larga(t, peso, misura, 0.0);
            if x + largo / 2.0 < 0.0 || x - largo / 2.0 > l || y < 0.0 || y > h {
                return false;
            }
            if !posti.prendi(x, y, largo + 8.0 * k, misura * 1.25) {
                return false;
            }
            if let Some(percorso) = PENNA.percorso(t, peso, misura, 0.0, [x, y], 0.0) {
                scritte.push(Scritta {
                    percorso,
                    colore,
                    alone: tav.alone,
                    bordo: 1.7 * k,
                    velo: 0.88,
                });
            }
            true
        };
    if q.livelli.acceso(Livello::Luoghi) {
        let mut v: Vec<_> = a.luoghi.iter().collect();
        v.sort_by_key(|x| x.ordine);
        for x in v {
            if x.ordine == 3 && scala < 0.2 || x.ordine == 2 && scala < 0.018 {
                continue;
            }
            let (peso, misura) = match x.ordine {
                0 => (Peso::Forte, 21.0),
                1 => (Peso::Forte, 18.0),
                2 => (Peso::Forte, 14.5),
                _ => (Peso::Medio, 13.0),
            };
            // se il posto è preso si prova appena sopra, poi appena sotto
            let [px, py] = q.punto_di(x.posto);
            let salto = (misura * 0.7 + 18.0) * k;
            let _ = [0.0, -salto, salto]
                .into_iter()
                .any(|d| metti(&mut posti, &x.nome, peso, misura, [px, py + d], tav.luogo));
        }
    }
    if q.livelli.acceso(Livello::Acque) && scala < 0.4 {
        for (p, nome) in &a.laghi {
            metti(
                &mut posti,
                nome,
                Peso::Medio,
                16.0,
                q.punto_di(*p),
                tav.testo_acqua,
            );
        }
    }
    if q.livelli.acceso(Livello::Interesse) && scala > 0.12 {
        let chiese = if scala > 0.45 {
            chiese(a, &vista)
        } else {
            Vec::new()
        };
        let altri = a
            .interesse
            .iter()
            .map(|p| (p.tipo, p.posto, p.nome.as_str()));
        for (tipo, posto, nome) in altri.chain(chiese.iter().map(|p| (Interesse::Chiesa, *p, ""))) {
            if matches!(tipo, Interesse::Galleria | Interesse::Ponte) && scala < 0.35 {
                continue;
            }
            let [x, y] = q.punto_di(posto);
            if x < 0.0 || x > l || y < 0.0 || y > h || !posti.prendi(x, y, 18.0 * k, 18.0 * k) {
                continue;
            }
            simboli.push(Simbolo {
                tipo,
                posto: [x, y],
            });
            if scala > 0.8 && !nome.is_empty() {
                metti(
                    &mut posti,
                    nome,
                    Peso::Medio,
                    12.0,
                    [x, y + 17.0 * k],
                    tav.testo,
                );
            }
        }
    }
    drop(metti);
    if q.livelli.acceso(Livello::Zone) && scala < 0.2 {
        for z in a.zone.iter().filter(|z| !z.nome.is_empty()) {
            let misura = if scala < 0.05 { 17.0 } else { 22.0 } * k;
            let t = z.nome.to_uppercase();
            let giro = if z.verticale {
                -std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            // non occupa posto e non lo chiede: è sotto a tutto, chiaro e spaziato
            if let Some(percorso) = PENNA.percorso(
                &t,
                Peso::Medio,
                misura,
                misura * 0.22,
                q.punto_di(z.posto),
                giro,
            ) {
                scritte.insert(
                    0,
                    Scritta {
                        percorso,
                        colore: tav.zona,
                        alone: tav.alone,
                        bordo: 1.6 * k,
                        velo: 0.55,
                    },
                );
            }
        }
    }
    if q.livelli.acceso(Livello::Strade) && q.livelli.acceso(Livello::NomiStrade) && scala > 0.3 {
        vie(a, q, &mut posti, &mut scritte);
    }
    (scritte, simboli)
}

fn chiese(a: &Atlante, vista: &Riquadro) -> Vec<[f32; 2]> {
    let da = IdTassello::che_contiene(f64::from(vista[0]), f64::from(vista[2]));
    let al = IdTassello::che_contiene(f64::from(vista[1]), f64::from(vista[3]));
    let mut v = Vec::new();
    for iz in da.iz..=al.iz {
        for ix in da.ix..=al.ix {
            let c = a.case_di(IdTassello::new(ix, iz));
            v.extend(
                c.case
                    .iter()
                    .filter(|c| c.1)
                    .map(|(r, ..)| [(r[0] + r[1]) / 2.0, (r[2] + r[3]) / 2.0]),
            );
        }
    }
    v
}

/// Nomi delle vie, lungo la via, sul tratto dritto più lungo che si vede.
fn vie(a: &Atlante, q: &Quadro, posti: &mut Posti, scritte: &mut Vec<Scritta>) {
    let tav = Tavolozza::di(q.notte);
    let k = q.punto;
    let scala = q.scala / f64::from(k);
    let misura = if scala > 1.2 { 14.0 } else { 12.5 } * k;
    let (l, h) = (q.largo as f32, q.alto as f32);
    let mut fatte: std::collections::HashMap<&str, [f32; 2]> = std::collections::HashMap::new();
    let mut quante = 0;
    for s in a.strade_in(&q.riquadro()).into_iter().rev() {
        if quante > 220 {
            break;
        }
        if s.nome.is_empty() || s.galleria || (s.classe == 0 && scala < 0.9) {
            continue;
        }
        let largo = PENNA.larga(&s.nome, Peso::Medio, misura, 0.0);
        let mut migliore: Option<([f32; 2], f32, f32)> = None;
        for (p, giro, lungo) in
            tratti_dritti(&s.punti.iter().map(|p| q.punto_di(*p)).collect::<Vec<_>>())
        {
            let dentro = p[0] > 0.0 && p[0] < l && p[1] > 0.0 && p[1] < h;
            if dentro && lungo > largo * 0.95 && migliore.is_none_or(|m| lungo > m.2) {
                migliore = Some((p, giro, lungo));
            }
        }
        let Some((p, giro, _)) = migliore else {
            continue;
        };
        // lo stesso nome si ripete solo lontano
        if let Some(v) = fatte.get(&*s.nome)
            && (v[0] - p[0]).hypot(v[1] - p[1]) < 520.0 * k
        {
            continue;
        }
        let (c, n) = (giro.cos().abs(), giro.sin().abs());
        if !posti.prendi(
            p[0],
            p[1],
            largo * c + misura * n + 4.0,
            largo * n + misura * c + 4.0,
        ) {
            continue;
        }
        if let Some(percorso) = PENNA.percorso(&s.nome, Peso::Medio, misura, 0.0, p, giro) {
            scritte.push(Scritta {
                percorso,
                colore: tav.testo,
                alone: tav.alone,
                bordo: 1.5 * k,
                velo: 0.85,
            });
            fatte.insert(&s.nome, p);
            quante += 1;
        }
    }
}

/// Unisce i segmenti quasi allineati: centro, inclinazione leggibile (mai a testa in giù) e lunghezza di ogni tratto.
fn tratti_dritti(p: &[[f32; 2]]) -> Vec<([f32; 2], f32, f32)> {
    let mut v = Vec::new();
    let mut inizio = 0;
    let dir = |a: [f32; 2], b: [f32; 2]| (b[1] - a[1]).atan2(b[0] - a[0]);
    for i in 1..p.len() {
        let ultimo = i + 1 == p.len();
        let gira = !ultimo && {
            let d = dir(p[i], p[i + 1]) - dir(p[inizio], p[i]);
            let d =
                (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            d.abs() > 0.22
        };
        if gira || ultimo {
            let (a, b) = (p[inizio], p[i]);
            let mut g = dir(a, b);
            if g > std::f32::consts::FRAC_PI_2 {
                g -= std::f32::consts::PI;
            } else if g <= -std::f32::consts::FRAC_PI_2 {
                g += std::f32::consts::PI;
            }
            v.push((
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
                g,
                (b[0] - a[0]).hypot(b[1] - a[1]),
            ));
            inizio = i;
        }
    }
    v
}

fn simbolo(tela: &mut PixmapMut, s: &Simbolo, q: &Quadro, t: Transform) {
    let tav = Tavolozza::di(q.notte);
    let k = q.punto;
    let [x, y] = s.posto;
    if y + 12.0 * k + t.ty < 0.0 || y - 12.0 * k + t.ty > tela.height() as f32 {
        return;
    }
    let colore = match s.tipo {
        Interesse::Chiesa => tav.zona,
        Interesse::Stazione => tav.funivia,
        Interesse::Galleria | Interesse::Ponte => tav.ferrovia,
    };
    let Some(tondo) = PathBuilder::from_circle(x, y, 7.5 * k) else {
        return;
    };
    colma(
        tela,
        &tondo,
        &tinta(if q.notte { tav.edificio } else { tav.alone }, 1.0),
        FillRule::Winding,
        t,
        None,
    );
    tela.stroke_path(&tondo, &tinta(colore, 1.0), &tratto(1.4 * k, None), t, None);
    let mut b = PathBuilder::new();
    let p = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    let vai = |b: &mut PathBuilder, v: &[(f32, f32)]| {
        for (i, (dx, dy)) in v.iter().enumerate() {
            let (a, c) = p(*dx, *dy);
            if i == 0 {
                b.move_to(a, c)
            } else {
                b.line_to(a, c)
            }
        }
    };
    match s.tipo {
        Interesse::Chiesa => {
            vai(&mut b, &[(0.0, -4.2), (0.0, 4.2)]);
            vai(&mut b, &[(-2.8, -1.4), (2.8, -1.4)]);
        }
        Interesse::Stazione => vai(&mut b, &[(-3.2, 2.4), (0.0, -3.4), (3.2, 2.4), (-3.2, 2.4)]),
        Interesse::Galleria => {
            let ((a, c), (m, n), (e, f)) = (p(-3.4, 3.4), p(0.0, -8.0), p(3.4, 3.4));
            b.move_to(a, c);
            b.quad_to(m, n, e, f);
        }
        Interesse::Ponte => {
            vai(&mut b, &[(-4.0, -1.6), (4.0, -1.6)]);
            let ((a, c), (m, n), (e, f)) = (p(-3.4, 3.2), p(0.0, -2.8), p(3.4, 3.2));
            b.move_to(a, c);
            b.quad_to(m, n, e, f);
        }
    }
    if let Some(p) = b.finish() {
        tela.stroke_path(&p, &tinta(colore, 1.0), &tratto(1.7 * k, None), t, None);
    }
}

// ------------------------------------------------------------------------------------------------------ immagini

pub fn immagine(l: u32, a: u32, rgba: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: l,
            height: a,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Da colori premoltiplicati (tiny-skia) a colori normali, come li vuole Bevy.
fn sciogli(t: &Pixmap) -> Vec<u8> {
    t.pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

fn icona(lato: u32, f: impl Fn(&mut PixmapMut)) -> Image {
    let Some(mut t) = Pixmap::new(lato, lato) else {
        return Image::default();
    };
    f(&mut t.as_mut());
    immagine(lato, lato, sciogli(&t))
}

fn disegna_icona(t: &mut PixmapMut, p: Option<Path>, dentro: Rgb, bordo: f32) {
    let Some(p) = p else { return };
    let i = Transform::identity();
    t.stroke_path(
        &p,
        &tinta([255; 3], 1.0),
        &tratto(bordo * 2.0, None),
        i,
        None,
    );
    colma(t, &p, &tinta(dentro, 1.0), FillRule::Winding, i, None);
}

/// Freccia del veicolo, punta in alto.
pub fn freccia() -> Image {
    icona(96, |t| {
        let mut b = PathBuilder::new();
        for (i, (x, y)) in [(48.0, 14.0), (76.0, 80.0), (48.0, 65.0), (20.0, 80.0)]
            .into_iter()
            .enumerate()
        {
            if i == 0 {
                b.move_to(x, y)
            } else {
                b.line_to(x, y)
            }
        }
        b.close();
        disegna_icona(t, b.finish(), [28, 104, 232], 6.0);
    })
}

/// Segnaposto: la punta sta in basso, a metà.
pub fn segnaposto() -> Image {
    icona(96, |t| {
        let mut b = PathBuilder::new();
        b.move_to(48.0, 92.0);
        b.cubic_to(12.0, 52.0, 18.0, 8.0, 48.0, 8.0);
        b.cubic_to(78.0, 8.0, 84.0, 52.0, 48.0, 92.0);
        b.close();
        disegna_icona(t, b.finish(), [230, 48, 60], 4.5);
        if let Some(c) = PathBuilder::from_circle(48.0, 36.0, 10.0) {
            colma(
                t,
                &c,
                &tinta([255; 3], 1.0),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    })
}

/// Due file di monti per lo sfondo del caricamento (il disegno è quello della 0.18.0).
pub fn monti(l: u32, a: u32) -> Image {
    const DIETRO: [(f32, f32); 11] = [
        (0.0, 300.0),
        (140.0, 220.0),
        (260.0, 280.0),
        (420.0, 120.0),
        (560.0, 250.0),
        (700.0, 170.0),
        (860.0, 290.0),
        (1010.0, 150.0),
        (1150.0, 260.0),
        (1290.0, 200.0),
        (1600.0, 250.0),
    ];
    const DAVANTI: [(f32, f32); 10] = [
        (0.0, 350.0),
        (180.0, 290.0),
        (340.0, 340.0),
        (520.0, 230.0),
        (690.0, 330.0),
        (880.0, 260.0),
        (1060.0, 345.0),
        (1240.0, 275.0),
        (1420.0, 340.0),
        (1600.0, 290.0),
    ];
    let Some(mut t) = Pixmap::new(l, a) else {
        return Image::default();
    };
    let s = Transform::from_scale(l as f32 / 1600.0, a as f32 / 420.0);
    for (linea, c) in [(&DIETRO[..], [22, 30, 42]), (&DAVANTI[..], [17, 23, 32])] {
        let mut b = PathBuilder::new();
        b.move_to(0.0, 420.0);
        for (x, y) in linea {
            b.line_to(*x, *y);
        }
        b.line_to(1600.0, 420.0);
        b.close();
        if let Some(p) = b.finish() {
            colma(
                &mut t.as_mut(),
                &p,
                &tinta(c, 1.0),
                FillRule::Winding,
                s,
                None,
            );
        }
    }
    immagine(l, a, sciogli(&t))
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn metri_e_punti() {
        let q = Quadro {
            centro: [1000.0, -500.0],
            scala: 0.5,
            largo: 800,
            alto: 600,
            notte: false,
            punto: 1.0,
            livelli: Livelli::default(),
            nomi: true,
            evita: None,
        };
        assert_eq!(q.punto_di([1000.0, -500.0]), [400.0, 300.0]);
        assert_eq!(q.punto_di([1100.0, -700.0]), [450.0, 200.0]);
        assert_eq!(q.riquadro(), [200.0, 1800.0, -1100.0, 100.0]);
    }

    #[test]
    fn le_scritte_non_si_coprono() {
        let mut p = Posti::default();
        assert!(p.prendi(100.0, 100.0, 80.0, 20.0));
        assert!(!p.prendi(150.0, 105.0, 80.0, 20.0));
        assert!(p.prendi(200.0, 100.0, 80.0, 20.0));
        assert!(p.prendi(100.0, 130.0, 80.0, 20.0));
    }

    #[test]
    fn nomi_delle_vie_mai_a_testa_in_giu() {
        // da destra a sinistra, con una curva stretta alla fine
        let v = tratti_dritti(&[[300.0, 0.0], [200.0, 2.0], [100.0, 0.0], [100.0, 50.0]]);
        assert_eq!(v.len(), 2);
        assert!(v[0].1.abs() < 0.1 && (v[0].2 - 200.0).abs() < 1.0, "{v:?}");
        for (_, g, _) in v {
            assert!(g.abs() <= std::f32::consts::FRAC_PI_2 + 1e-3);
        }
    }
}
