//! Lo scheletro di un albero: rami che crescono verso lo spazio libero (colonizzazione dello spazio), spessori secondo la
//! regola dei tubi (la sezione di un ramo è la somma di quelle che porta) e tubi di corteccia.

use super::{FormaVerde, Genere, Vertice};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Nodo {
    pub p: Vec3,
    pub r: f32,
    pub padre: usize,
}

/// Un ramo: la sua linea di mezzo con i raggi.
#[derive(Clone, Debug)]
pub struct Ramo {
    pub punti: Vec<(Vec3, f32)>,
    /// 0 = tronco, 1 = rami grossi…
    pub ordine: u8,
}

/// Come cresce.
#[derive(Clone, Copy, Debug)]
pub struct Crescita {
    /// Lunghezza di ogni passo (m).
    pub passo: f32,
    /// Entro quanto un ramo sente un punto libero, e a che distanza lo ha raggiunto.
    pub sente: f32,
    pub raggiunge: f32,
    /// Spinta costante verso l'alto (positiva) o verso il basso.
    pub spinta: f32,
    /// Quanto ogni passo conserva la direzione di prima.
    pub dritto: f32,
    /// Storture a caso.
    pub nodoso: f32,
}

/// Fa crescere i rami da `inizio` (già collegati tra loro) verso i `bersagli`.
pub fn colonizza(
    inizio: Vec<Nodo>,
    mut bersagli: Vec<Vec3>,
    c: &Crescita,
    caso: &mut Caso,
) -> Vec<Nodo> {
    let mut nodi = inizio;
    // per ogni bersaglio il nodo più vicino, aggiornato solo con i nodi nuovi
    let mut vicino: Vec<(f32, usize)> = vec![(f32::MAX, 0); bersagli.len()];
    let mut da = 0;
    for _ in 0..260 {
        for (b, v) in bersagli.iter().zip(&mut vicino) {
            for (i, n) in nodi.iter().enumerate().skip(da) {
                let d = n.p.distance_squared(*b);
                if d < v.0 {
                    *v = (d, i);
                }
            }
        }
        da = nodi.len();
        // via i bersagli raggiunti
        let r2 = c.raggiunge * c.raggiunge;
        let mut k = 0;
        while k < bersagli.len() {
            if vicino[k].0 < r2 {
                bersagli.swap_remove(k);
                vicino.swap_remove(k);
            } else {
                k += 1;
            }
        }
        if bersagli.is_empty() {
            break;
        }
        let mut tira: Vec<(usize, Vec3)> = Vec::new();
        let s2 = c.sente * c.sente;
        // se nessuno sente niente si allunga comunque verso il più vicino
        let minimo = vicino.iter().map(|v| v.0).fold(f32::MAX, f32::min);
        let soglia = s2.max(minimo * 1.0001);
        for (b, v) in bersagli.iter().zip(&vicino) {
            if v.0 <= soglia {
                let d = (*b - nodi[v.1].p).normalize_or(Vec3::Y);
                match tira.binary_search_by_key(&v.1, |t| t.0) {
                    Ok(i) => tira[i].1 += d,
                    Err(i) => tira.insert(i, (v.1, d)),
                }
            }
        }
        let mut nati = 0;
        for (i, d) in tira {
            let n = nodi[i];
            let prima = (n.p - nodi[n.padre].p).normalize_or(Vec3::Y);
            let storto = Vec3::new(
                caso.tra(-1.0, 1.0),
                caso.tra(-1.0, 1.0),
                caso.tra(-1.0, 1.0),
            ) * c.nodoso;
            let dir = (d.normalize_or(Vec3::Y) + prima * c.dritto + Vec3::Y * c.spinta + storto)
                .normalize_or(Vec3::Y);
            let p = n.p + dir * c.passo;
            // un nodo che ricade su un altro bloccherebbe la crescita
            if nodi
                .iter()
                .rev()
                .take(400)
                .any(|q| q.p.distance_squared(p) < c.passo * c.passo * 0.06)
            {
                continue;
            }
            nodi.push(Nodo {
                p,
                r: 0.0,
                padre: i,
            });
            nati += 1;
        }
        if nati == 0 || nodi.len() > 6000 {
            break;
        }
    }
    nodi
}

/// Raggi secondo la regola dei tubi: `punta` in cima, circa `base` alla radice.
pub fn ingrossa(nodi: &mut [Nodo], punta: f32, base: f32) {
    let mut foglie = vec![true; nodi.len()];
    for i in 1..nodi.len() {
        foglie[nodi[i].padre] = false;
    }
    // l'esponente si cerca in modo che il tronco venga grosso quanto voluto
    let (mut lo, mut hi) = (1.4f32, 6.0f32);
    let mut somma = vec![0.0f32; nodi.len()];
    for _ in 0..24 {
        let e = (lo + hi) * 0.5;
        for (s, f) in somma.iter_mut().zip(&foglie) {
            *s = if *f { punta.powf(e) } else { 0.0 };
        }
        for i in (1..nodi.len()).rev() {
            somma[nodi[i].padre] += somma[i];
        }
        let r = somma[0].powf(1.0 / e);
        if r > base {
            lo = e;
        } else {
            hi = e;
        }
        for (n, s) in nodi.iter_mut().zip(&somma) {
            n.r = s.powf(1.0 / e);
        }
    }
}

/// Divide l'albero in rami: a ogni bivio continua il figlio più grosso, gli altri cominciano un ramo nuovo.
pub fn rami(nodi: &[Nodo]) -> Vec<Ramo> {
    let mut figli: Vec<Vec<usize>> = vec![Vec::new(); nodi.len()];
    for i in 1..nodi.len() {
        figli[nodi[i].padre].push(i);
    }
    let mut out = Vec::new();
    let mut coda = vec![(0usize, None::<usize>, 0u8)];
    while let Some((primo, attacco, ordine)) = coda.pop() {
        let mut punti = Vec::new();
        if let Some(a) = attacco {
            punti.push((nodi[a].p, nodi[primo].r));
        }
        let mut i = primo;
        loop {
            punti.push((nodi[i].p, nodi[i].r));
            let Some(&grosso) = figli[i]
                .iter()
                .max_by(|a, b| nodi[**a].r.total_cmp(&nodi[**b].r))
            else {
                break;
            };
            for f in &figli[i] {
                if *f != grosso {
                    coda.push((*f, Some(i), ordine.saturating_add(1)));
                }
            }
            i = grosso;
        }
        // linee più morbide: i passi della crescita non si devono vedere
        for _ in 0..2 {
            let copia = punti.clone();
            for k in 1..punti.len().saturating_sub(1) {
                punti[k].0 = copia[k].0 * 0.5 + (copia[k - 1].0 + copia[k + 1].0) * 0.25;
            }
        }
        if punti.len() > 1 {
            out.push(Ramo { punti, ordine });
        }
    }
    out
}

/// Come si disegnano i tubi di un livello.
#[derive(Clone, Copy, Debug)]
pub struct Tubi {
    /// I rami più sottili di così non si disegnano (m).
    pub minimo: f32,
    pub lati_massimi: usize,
    /// Un punto ogni quanti.
    pub salta: usize,
}

/// Tubi di corteccia. `cima` = altezza della pianta (per il vento).
pub fn legno(
    f: &mut FormaVerde,
    rami: &[Ramo],
    strato: Strato,
    t: &Tubi,
    cima: f32,
    caso: &mut Caso,
) {
    for r in rami {
        if r.punti[0].1.max(r.punti[1.min(r.punti.len() - 1)].1) < t.minimo {
            continue;
        }
        let mut punti: Vec<(Vec3, f32)> = Vec::new();
        for (k, p) in r.punti.iter().enumerate() {
            let ultimo = k + 1 == r.punti.len();
            let primi = r.ordine == 0 && k < 4;
            if k == 0 || ultimo || k % t.salta == 0 || (primi && t.salta <= 2) {
                punti.push(*p);
            }
            if p.1 < t.minimo * 0.6 && k > 0 {
                break;
            }
        }
        if punti.len() < 2 {
            continue;
        }
        if let Some(u) = punti.last_mut()
            && u.1 < 0.09
        {
            u.1 *= 0.5;
        }
        let r0 = punti[0].1;
        let lati = ((r0 / 0.035).sqrt() * 4.0)
            .round()
            .clamp(3.0, t.lati_massimi as f32) as usize;
        tubo(f, &punti, lati, strato, cima, r.ordine, caso);
    }
}

fn tubo(
    f: &mut FormaVerde,
    punti: &[(Vec3, f32)],
    lati: usize,
    strato: Strato,
    cima: f32,
    ordine: u8,
    caso: &mut Caso,
) {
    let base = f.vertici.len() as u32;
    let mut lato = (punti[1].0 - punti[0].0)
        .any_orthogonal_vector()
        .normalize_or(Vec3::X);
    // giri interi dell'immagine attorno al ramo: la cucitura non si vede
    let giro = (punti[0].1 * std::f32::consts::TAU).ceil().max(1.0)
        * if punti[0].1 < 0.06 { 0.5 } else { 1.0 };
    let (u0, v0) = (caso.uno(), caso.uno());
    let fase = (caso.uno() * 255.0) as u8;
    let mut lunga = 0.0;
    for (i, (p, r)) in punti.iter().enumerate() {
        let da = punti[i.saturating_sub(1)].0;
        let a = punti[(i + 1).min(punti.len() - 1)].0;
        let t = (a - da).normalize_or(Vec3::Y);
        lato = (lato - t * lato.dot(t)).normalize_or(t.any_orthonormal_vector());
        let altro = t.cross(lato);
        if i > 0 {
            lunga += p.distance(punti[i - 1].0);
        }
        for k in 0..=lati {
            let ang = k as f32 / lati as f32 * std::f32::consts::TAU;
            let mut n = lato * ang.cos() + altro * ang.sin();
            let mut raggio = *r;
            if ordine == 0 && p.y < 1.4 {
                // il piede si allarga in radici irregolari
                let su = (-(p.y.max(0.0)) / 0.32).exp();
                raggio *= 1.0
                    + su * (0.42
                        + 0.3 * (ang * 3.0 + u0 * 6.0).sin()
                        + 0.16 * (ang * 5.0 + v0 * 9.0).sin());
                n = (n + Vec3::Y * su * 0.5).normalize_or(n);
            }
            f.vertici.push(Vertice {
                p: *p + n * raggio,
                flette: ((p.y / cima.max(1.0)).clamp(0.0, 1.0).powi(2) * 0.5
                    + if ordine > 0 { 0.12 } else { 0.0 })
                .clamp(0.0, 1.0),
                n,
                ao: 1.0,
                uv: Vec2::new(u0 + k as f32 / lati as f32 * giro, v0 - lunga),
                strato: strato as u8,
                genere: Genere::Legno,
                tono: 128,
                fase,
            });
        }
    }
    let g = lati as u32 + 1;
    for i in 0..punti.len() as u32 - 1 {
        for k in 0..lati as u32 {
            let (a, b) = (base + i * g + k, base + i * g + k + 1);
            f.indici.extend([a, b, b + g, a, b + g, a + g]);
        }
    }
}
