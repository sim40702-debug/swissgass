//! Le foglie: carte con un rametto, disposte sui rami sottili; normali che seguono il volume della chioma (luce morbida)
//! e buio dentro la chioma calcolato davvero sulla massa di foglie.

use super::rametti::Rametto;
use super::{FormaVerde, Genere, Vertice};
use crate::caso::Caso;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// Una carta: parte da `p`, cresce verso `verso`, guarda verso `faccia`.
#[derive(Clone, Copy, Debug)]
pub struct Carta {
    pub p: Vec3,
    pub verso: Vec3,
    pub faccia: Vec3,
    pub largo: f32,
    pub lungo: f32,
    pub strato: Rametto,
    pub tono: u8,
    pub fase: u8,
    /// Centro del ciuffo a cui appartiene: le normali si gonfiano da qui.
    pub ciuffo: Vec3,
    /// Specchiata: la stessa immagine non si riconosce.
    pub specchio: bool,
}

/// Massa di foglie a cubetti, per sapere quanto cielo arriva in un punto.
pub struct Massa {
    celle: HashMap<(i32, i32, i32), f32>,
    lato: f32,
}

impl Massa {
    pub fn nuova(carte: &[Carta], lato: f32, pieno: f32) -> Self {
        let mut celle = HashMap::new();
        for c in carte {
            let q = c.p + c.verso * c.lungo * 0.5;
            let area = c.largo * c.lungo * pieno;
            *celle.entry(Self::cella(q, lato)).or_insert(0.0) += area / (lato * lato * lato);
        }
        Self { celle, lato }
    }
    fn cella(p: Vec3, lato: f32) -> (i32, i32, i32) {
        let q = (p / lato).floor();
        (q.x as i32, q.y as i32, q.z as i32)
    }
    /// Quanta luce passa da `p` verso `d` (0-1).
    fn passa(&self, p: Vec3, d: Vec3) -> f32 {
        let mut somma = 0.0;
        for k in 1..=9 {
            let q = p + d * (self.lato * (k as f32 - 0.35));
            somma += self
                .celle
                .get(&Self::cella(q, self.lato))
                .copied()
                .unwrap_or(0.0);
        }
        (-somma * self.lato * 0.5).exp()
    }
    /// Cielo visibile (0-1): più conta l'alto.
    pub fn cielo(&self, p: Vec3) -> f32 {
        const DIR: [(Vec3, f32); 9] = [
            (Vec3::new(0.0, 1.0, 0.0), 1.0),
            (Vec3::new(0.707, 0.707, 0.0), 0.8),
            (Vec3::new(-0.707, 0.707, 0.0), 0.8),
            (Vec3::new(0.0, 0.707, 0.707), 0.8),
            (Vec3::new(0.0, 0.707, -0.707), 0.8),
            (Vec3::new(0.69, 0.18, 0.69), 0.5),
            (Vec3::new(-0.69, 0.18, 0.69), 0.5),
            (Vec3::new(0.69, 0.18, -0.69), 0.5),
            (Vec3::new(-0.69, 0.18, -0.69), 0.5),
        ];
        let (mut s, mut w) = (0.0, 0.0);
        for (d, p2) in DIR {
            s += self.passa(p, d) * p2;
            w += p2;
        }
        s / w
    }
}

/// Quanto è ricca una carta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carte {
    /// Piegata lungo il gambo e curva: 4 triangoli.
    Piegate,
    /// Piatta: 2 triangoli.
    Piatte,
}

/// Aggiunge le carte. `gonfia` 0-1: quanto le normali seguono la chioma invece della carta.
pub fn metti(
    f: &mut FormaVerde,
    carte: &[Carta],
    massa: &Massa,
    come: Carte,
    gonfia: f32,
    cima: f32,
) {
    for c in carte {
        let destra = c.verso.cross(c.faccia).normalize_or(Vec3::X);
        let faccia = destra.cross(c.verso).normalize_or(Vec3::Y);
        let vertice = |u: f32, v: f32, su: f32| {
            let p = c.p + destra * ((u - 0.5) * c.largo) + c.verso * (v * c.lungo) + faccia * su;
            let fuori = (p - c.ciuffo).normalize_or(faccia);
            // la carta guarda sempre verso fuori dalla chioma
            let fc = if faccia.dot(fuori) < 0.0 {
                -faccia
            } else {
                faccia
            };
            let n = (fc * (1.0 - gonfia) + fuori * gonfia + Vec3::Y * 0.12).normalize_or(Vec3::Y);
            Vertice {
                p,
                flette: ((p.y / cima.max(1.0)).clamp(0.0, 1.0).powi(2) * 0.5 + 0.2 + 0.3 * v)
                    .clamp(0.0, 1.0),
                n,
                ao: massa.cielo(p).clamp(0.0, 1.0),
                uv: Vec2::new(if c.specchio { 1.0 - u } else { u }, 1.0 - v),
                strato: c.strato as u8,
                genere: Genere::Foglia,
                tono: c.tono,
                fase: c.fase,
            }
        };
        // la carta è tagliata sul disegno: vedi `Rametto::sagoma`
        let [v0, v1, l0, l1, r0, r1] = c.strato.sagoma();
        let vertice = |a: f32, b: f32, su: f32| {
            let (l, r) = (l0 + (l1 - l0) * b, r0 + (r1 - r0) * b);
            let u = l + (r - l) * a;
            // i bordi della piega scendono quanto sono lontani dal gambo
            let piega = if su < 0.0 && a != 0.5 {
                su * ((u - 0.5).abs() * 2.0).min(1.3)
            } else {
                su
            };
            vertice(u, v0 + (v1 - v0) * b, piega)
        };
        let b = f.vertici.len() as u32;
        match come {
            Carte::Piatte => {
                f.quadro([
                    vertice(0.0, 0.0, 0.0),
                    vertice(1.0, 0.0, 0.0),
                    vertice(1.0, 1.0, 0.0),
                    vertice(0.0, 1.0, 0.0),
                ]);
            }
            Carte::Piegate => {
                let giu = -c.largo * 0.16;
                let punta = -c.lungo * 0.10;
                f.vertici.extend([
                    vertice(0.0, 0.0, giu),
                    vertice(0.5, 0.0, 0.0),
                    vertice(1.0, 0.0, giu),
                    vertice(0.0, 1.0, giu + punta),
                    vertice(0.5, 1.0, punta),
                    vertice(1.0, 1.0, giu + punta),
                ]);
                f.indici.extend([
                    b,
                    b + 1,
                    b + 4,
                    b,
                    b + 4,
                    b + 3,
                    b + 1,
                    b + 2,
                    b + 5,
                    b + 1,
                    b + 5,
                    b + 4,
                ]);
            }
        }
    }
}

/// Le stesse carte come rombi pieni, grandi quanto la parte coperta dalle foglie (solo per le ombre lontane).
pub fn rombi(f: &mut FormaVerde, carte: &[Carta], cima: f32) {
    for c in carte {
        let destra = c.verso.cross(c.faccia).normalize_or(Vec3::X);
        let v = |u: f32, v: f32| {
            let p = c.p + destra * ((u - 0.5) * c.largo) + c.verso * (v * c.lungo);
            Vertice {
                p,
                flette: ((p.y / cima.max(1.0)).clamp(0.0, 1.0).powi(2) * 0.5 + 0.35)
                    .clamp(0.0, 1.0),
                n: Vec3::Y,
                ao: 1.0,
                genere: Genere::Legno,
                tono: 128,
                fase: c.fase,
                ..Default::default()
            }
        };
        f.quadro([v(0.5, 0.06), v(0.94, 0.5), v(0.5, 0.96), v(0.06, 0.5)]);
    }
}

/// Direzione a caso sulla sfera.
pub fn sfera(c: &mut Caso) -> Vec3 {
    let y = c.tra(-1.0, 1.0);
    let a = c.tra(0.0, std::f32::consts::TAU);
    let r = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(r * a.cos(), y, r * a.sin())
}

/// Una parte delle carte, più grandi e con la fronda intera: la massa resta la stessa.
pub fn dirada(carte: &[Carta], quante: usize, ingrandisci: f32, caso: &mut Caso) -> Vec<Carta> {
    if carte.is_empty() || quante == 0 {
        return Vec::new();
    }
    let n = quante.min(carte.len());
    (0..n)
        .map(|k| {
            // a passi regolari con un po' di caso: nessuna zona resta vuota
            let i = ((k as f32 + caso.uno()) / n as f32 * carte.len() as f32) as usize;
            let mut c = carte[i.min(carte.len() - 1)];
            let (l, a) = c.strato.misura();
            let scala = c.lungo / a;
            c.strato = c.strato.fronda();
            let (l2, a2) = c.strato.misura();
            let cresce = if a2 > a {
                ingrandisci / (a2 / a)
            } else {
                ingrandisci
            };
            // la carta più grande si centra dove stava la piccola
            let mezzo = c.p + c.verso * c.lungo * 0.5;
            c.lungo = a2 * scala * cresce;
            c.largo = l2 * scala * cresce;
            let _ = l;
            c.p = mezzo - c.verso * c.lungo * 0.5;
            c
        })
        .collect()
}
