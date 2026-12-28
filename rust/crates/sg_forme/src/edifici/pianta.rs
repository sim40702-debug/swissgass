//! La pianta di una casa letta come la leggerebbe un muratore: lati puliti (senza punti in fila), quale lato guarda la
//! strada, dove c'è una casa attaccata, quanto è alto il terreno lungo il muro.

use crate::forma::{area, dentro};
use glam::Vec2;

/// Una casa come la vedono le altre: contorno in metri nel riferimento del gruppo.
#[derive(Clone, Debug, Default)]
pub struct Vicina {
    pub contorno: Vec<Vec2>,
    pub min: Vec2,
    pub max: Vec2,
    pub base: f32,
    pub cima: f32,
}

impl Vicina {
    pub fn nuova(contorno: Vec<Vec2>, base: f32, cima: f32) -> Self {
        let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in &contorno {
            min = min.min(*p);
            max = max.max(*p);
        }
        Self {
            contorno,
            min,
            max,
            base,
            cima,
        }
    }
    pub fn contiene(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all() && dentro(&self.contorno, p)
    }
    /// Distanza in pianta dal contorno (0 dentro).
    pub fn distanza(&self, p: Vec2) -> f32 {
        if self.contiene(p) {
            return 0.0;
        }
        let n = self.contorno.len();
        (0..n)
            .map(|i| dal_segmento(p, self.contorno[i], self.contorno[(i + 1) % n]))
            .fold(f32::MAX, f32::min)
    }
}

pub fn dal_segmento(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

/// Quello che una casa può chiedere del mondo attorno (coordinate del gruppo, quote vere).
pub struct Dintorni<'a> {
    pub terreno: &'a dyn Fn(f32, f32) -> f32,
    /// Strada o piazza sul punto alla quota data, con un margine in più attorno.
    pub occupato: &'a dyn Fn(Vec2, f32, f32) -> bool,
    /// Distanza dal bordo della strada più vicina, al massimo una decina di metri.
    pub strada: &'a dyn Fn(Vec2, f32) -> Option<f32>,
    /// Quota della piazza pavimentata nel punto, se c'è.
    pub piazza: &'a dyn Fn(Vec2, f32) -> Option<f32>,
}

/// Passo dei campioni lungo un muro (m).
const PASSO: f32 = 0.8;

#[derive(Clone, Debug)]
pub struct Lato {
    pub a: Vec2,
    pub b: Vec2,
    /// Direzione da sinistra a destra vista da fuori, e verso fuori.
    pub u: Vec2,
    pub n: Vec2,
    pub l: f32,
    /// Quota del pavimento del portico, se il piano terra è aperto.
    pub portico: Option<f32>,
    /// Quota del terreno ogni `l / (len - 1)` metri.
    terra: Vec<f32>,
    /// Fin dove arriva la casa attaccata, stessi punti (`f32::MIN` = niente).
    copre: Vec<f32>,
    /// Distanza dalla strada davanti (`f32::MAX` = nessuna entro una decina di metri).
    pub strada: f32,
    /// Angolo convesso (la casa sporge) all'inizio e alla fine.
    pub convesso: [bool; 2],
    /// Seno dell'angolo tra questo lato e il vicino, all'inizio e alla fine (1 = angolo retto).
    pub giro: [f32; 2],
}

impl Lato {
    fn su(&self, v: &[f32], s: f32) -> f32 {
        let k = (s / self.l.max(1e-3)).clamp(0.0, 1.0) * (v.len() - 1) as f32;
        let i = (k as usize).min(v.len() - 2);
        v[i] + (v[i + 1] - v[i]) * (k - i as f32)
    }
    pub fn terra(&self, s: f32) -> f32 {
        self.su(&self.terra, s)
    }
    pub fn terra_min(&self) -> f32 {
        self.terra.iter().copied().fold(f32::MAX, f32::min)
    }
    pub fn terra_max(&self) -> f32 {
        self.terra.iter().copied().fold(f32::MIN, f32::max)
    }
    /// Quota più alta della casa attaccata tra due punti del muro.
    pub fn copertura(&self, s0: f32, s1: f32) -> f32 {
        let m = self.copre.len() - 1;
        let q = |s: f32| (s / self.l.max(1e-3)).clamp(0.0, 1.0) * m as f32;
        let (i, j) = (q(s0).floor() as usize, (q(s1).ceil() as usize).min(m));
        self.copre[i..=j].iter().copied().fold(f32::MIN, f32::max)
    }
    /// Parte del muro coperta da un'altra casa almeno fino alla quota `y`.
    pub fn attaccato(&self, y: f32) -> f32 {
        self.copre.iter().filter(|c| **c > y).count() as f32 / self.copre.len() as f32
    }
    /// La casa attaccata copre tutto il muro fin sopra `y`.
    pub fn nascosto(&self, y: f32) -> bool {
        self.copre.iter().all(|c| *c >= y)
    }
    pub fn punto(&self, s: f32) -> Vec2 {
        self.a + self.u * s
    }
}

#[derive(Clone, Debug)]
pub struct Pianta {
    pub lati: Vec<Lato>,
    pub area: f32,
    pub centro: Vec2,
    /// Asse lungo del rettangolo più stretto che contiene la pianta, e i suoi mezzi lati (lungo, corto).
    pub asse: Vec2,
    pub mezzi: Vec2,
    /// Terreno più basso e più alto lungo il contorno.
    pub terra: [f32; 2],
}

/// Toglie i punti doppi e quelli in fila; tiene quelli che delimitano un portico. `vero[i]` = lato di partenza.
fn pulisci(p: &[Vec2], tieni: &[bool]) -> (Vec<Vec2>, Vec<usize>) {
    let mut q: Vec<(Vec2, usize)> = Vec::with_capacity(p.len());
    for (i, v) in p.iter().enumerate() {
        if q.last().is_none_or(|u| u.0.distance(*v) > 0.12) {
            q.push((*v, i));
        } else if let Some(u) = q.last_mut()
            && tieni[i]
        {
            u.1 = i;
        }
    }
    while q.len() > 3 && q[0].0.distance(q[q.len() - 1].0) <= 0.12 {
        q.pop();
    }
    loop {
        let n = q.len();
        if n <= 3 {
            break;
        }
        // il punto che cambia meno la forma
        let peggiore = (0..n)
            .filter(|i| !tieni[q[*i].1] && !tieni[q[(i + n - 1) % n].1])
            .map(|i| {
                (
                    i,
                    dal_segmento(q[i].0, q[(i + n - 1) % n].0, q[(i + 1) % n].0),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match peggiore {
            Some((i, d)) if d < 0.07 => {
                q.remove(i);
            }
            _ => break,
        }
    }
    (
        q.iter().map(|v| v.0).collect(),
        q.iter().map(|v| v.1).collect(),
    )
}

/// Rettangolo più piccolo attorno ai punti: asse lungo, mezzi lati, centro.
pub fn rettangolo(p: &[Vec2]) -> (Vec2, Vec2, Vec2) {
    let mut m: Option<(f32, Vec2, Vec2, Vec2)> = None;
    let n = p.len();
    for i in 0..n {
        let u = p[(i + 1) % n] - p[i];
        if u.length() < 0.5 {
            continue;
        }
        let u = u.normalize();
        let v = Vec2::new(-u.y, u.x);
        let (mut a, mut b) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for q in p {
            let l = Vec2::new(q.dot(u), q.dot(v));
            a = a.min(l);
            b = b.max(l);
        }
        let d = b - a;
        if m.is_none_or(|k| d.x * d.y < k.0 - 0.01) {
            let c = (a + b) / 2.0;
            m = Some((d.x * d.y, u, d / 2.0, u * c.x + v * c.y));
        }
    }
    match m {
        Some((_, u, d, c)) if d.x >= d.y => (u, d, c),
        Some((_, u, d, c)) => (Vec2::new(-u.y, u.x), Vec2::new(d.y, d.x), c),
        None => (
            Vec2::X,
            Vec2::splat(1.0),
            p.first().copied().unwrap_or_default(),
        ),
    }
}

impl Pianta {
    /// `portici` = (lato del contorno originale, quota del pavimento). `altre` = le case vicine, esclusa questa.
    pub fn nuova(
        contorno: &[Vec2],
        portici: &[(u16, f32)],
        altre: &[&Vicina],
        din: &Dintorni,
        quota: f32,
    ) -> Option<Self> {
        let n = contorno.len();
        if n < 3 {
            return None;
        }
        let mut p = contorno.to_vec();
        let mut port: Vec<Option<f32>> = vec![None; n];
        for (l, y) in portici {
            if let Some(q) = port.get_mut(*l as usize) {
                *q = Some(*y);
            }
        }
        // si gira in modo che il davanti dei muri stia fuori
        if area(&p) > 0.0 {
            p.reverse();
            // il lato k (k → k+1) diventa il lato n-2-k
            port = (0..n).map(|k| port[(2 * n - 2 - k) % n]).collect();
        }
        let tieni: Vec<bool> = port.iter().map(|q| q.is_some()).collect();
        let (p, vero) = pulisci(&p, &tieni);
        let n = p.len();
        let grande = -area(&p);
        if n < 3 || grande < 1.0 {
            return None;
        }
        let dir: Vec<Vec2> = (0..n)
            .map(|i| (p[(i + 1) % n] - p[i]).normalize_or(Vec2::X))
            .collect();
        let mut lati = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b, u) = (p[i], p[(i + 1) % n], dir[i]);
            let l = a.distance(b);
            let nn = Vec2::new(-u.y, u.x);
            let quanti = ((l / PASSO).ceil() as usize).clamp(1, 80) + 1;
            let mut terra = Vec::with_capacity(quanti);
            let mut copre = Vec::with_capacity(quanti);
            for k in 0..quanti {
                let s = l * k as f32 / (quanti - 1) as f32;
                let q = a + u * s + nn * 0.05;
                terra.push((din.terreno)(q.x, q.y));
                // agli spigoli si guarda un poco più dentro il lato
                let q = a + u * s.clamp(0.15f32.min(l / 2.0), (l - 0.15).max(l / 2.0));
                let mut c = f32::MIN;
                for v in altre {
                    if v.contiene(q + nn * 0.25) || v.contiene(q + nn * 0.8) {
                        c = c.max(v.cima);
                    }
                }
                copre.push(c);
            }
            let meta = a + u * (l / 2.0) + nn * 0.5;
            let strada = (din.strada)(meta, quota).unwrap_or(f32::MAX);
            let piazza = (din.piazza)(a + u * (l / 2.0) + nn * 1.5, quota).is_some();
            let (g0, g1) = (
                dir[(i + n - 1) % n].perp_dot(u),
                u.perp_dot(dir[(i + 1) % n]),
            );
            lati.push(Lato {
                a,
                b,
                u,
                n: nn,
                l,
                portico: port[vero[i]],
                terra,
                copre,
                strada: if piazza { 0.0 } else { strada },
                // contorno orario (area negativa): uno spigolo che sporge gira in negativo
                convesso: [g0 < 0.0, g1 < 0.0],
                giro: [g0.abs(), g1.abs()],
            });
        }
        let (asse, mezzi, _) = rettangolo(&p);
        let terra = [
            lati.iter().map(Lato::terra_min).fold(f32::MAX, f32::min),
            lati.iter().map(Lato::terra_max).fold(f32::MIN, f32::max),
        ];
        Some(Self {
            area: grande,
            centro: p.iter().copied().sum::<Vec2>() / n as f32,
            asse,
            mezzi,
            terra,
            lati,
        })
    }

    pub fn punti(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.lati.iter().map(|l| l.a)
    }
    pub fn prima(&self, i: usize) -> usize {
        (i + self.lati.len() - 1) % self.lati.len()
    }
    pub fn dopo(&self, i: usize) -> usize {
        (i + 1) % self.lati.len()
    }
}

#[cfg(test)]
pub(super) mod prove {
    use super::*;

    pub fn deserto() -> Dintorni<'static> {
        Dintorni {
            terreno: &|_, _| 0.0,
            occupato: &|_, _, _| false,
            strada: &|_, _| None,
            piazza: &|_, _| None,
        }
    }

    #[test]
    fn lati_puliti_e_verso_fuori() {
        // quadrato con un punto in mezzo a un lato, nei due versi, portico sul lato sud
        let mut c = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 8.0),
            Vec2::new(0.0, 8.0),
        ];
        for giro in 0..2 {
            let sud = if giro == 0 { 3 } else { 0 };
            let p = Pianta::nuova(&c, &[(sud, 1.5)], &[], &deserto(), 0.0).unwrap();
            assert_eq!(p.lati.len(), 4);
            assert!((p.area - 80.0).abs() < 0.01);
            for l in &p.lati {
                assert!((l.n.dot((l.a + l.b) / 2.0 - Vec2::new(5.0, 4.0))) > 0.0);
                assert_eq!(l.convesso, [true, true]);
                assert_eq!(l.portico.is_some(), l.n.y > 0.9, "{l:?}");
            }
            assert!((p.mezzi - Vec2::new(5.0, 4.0)).length() < 1e-3);
            c.reverse();
        }
    }

    #[test]
    fn muro_in_comune() {
        let c = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 8.0),
            Vec2::new(0.0, 8.0),
        ];
        let v = Vicina::nuova(
            vec![
                Vec2::new(10.0, 2.0),
                Vec2::new(16.0, 2.0),
                Vec2::new(16.0, 8.0),
                Vec2::new(10.0, 8.0),
            ],
            0.0,
            9.0,
        );
        let p = Pianta::nuova(&c, &[], &[&v], &deserto(), 0.0).unwrap();
        let est = p.lati.iter().find(|l| l.n.x > 0.9).unwrap();
        assert!(est.attaccato(5.0) > 0.6 && est.attaccato(5.0) < 0.95);
        assert!(!est.nascosto(5.0));
        assert!(p.lati.iter().filter(|l| l.attaccato(5.0) > 0.2).count() == 1);
    }
}
