//! Piccioni nelle piazze che volano via, gabbiani e germani sul lago, uno stormo alto nel cielo. Niente uccelli di notte.

use crate::lago::Acque;
use crate::linea::angolo;
use crate::traffico::Giocatore;
use glam::{DVec2, DVec3};
use sg_forme::caso::Caso;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Specie {
    Piccione,
    Gabbiano,
    Germano,
    /// Lontano nel cielo: due ali e basta.
    Stormo,
}

/// Un uccello da disegnare.
#[derive(Clone, Copy, Debug)]
pub struct Uccello {
    pub specie: Specie,
    pub p: DVec3,
    pub angolo: f64,
    pub pende: f64,
    /// Inclinazione in virata.
    pub piega: f64,
    /// Battito delle ali 0-1 e quanto sono aperte.
    pub fase: f64,
    pub apre: f64,
}

/// Un gruppo di piccioni attorno a un punto della piazza.
#[derive(Clone, Debug)]
struct Gruppo {
    posto: DVec3,
    /// Secondi dall'inizio del volo; `None` = a terra.
    volo: Option<f64>,
    atterra: DVec3,
    seme: u32,
}

const QUANTI: usize = 11;
/// Quanto dura un volo.
const VOLO: f64 = 11.0;

#[derive(Default)]
pub struct Uccelli {
    gruppi: Vec<Gruppo>,
    /// Punti delle piazze dove i piccioni possono stare.
    posti: Vec<DVec3>,
    /// Centri scelti sull'acqua: gabbiani, germani.
    gabbiani: Option<DVec3>,
    germani: Vec<DVec3>,
    ultimo: Option<DVec3>,
    tempo: f64,
}

fn caso(seme: u32, i: usize) -> Caso {
    Caso::da_posto(i64::from(seme), i as i64, 0x0CCE)
}

impl Uccelli {
    /// Le piazze attorno sono cambiate.
    pub fn piazze(&mut self, posti: Vec<DVec3>) {
        self.gruppi
            .retain(|g| g.volo.is_some() || posti.iter().any(|p| p.distance(g.posto) < 3.0));
        self.posti = posti;
    }

    pub fn svuota(&mut self) {
        *self = Self::default();
    }

    fn scegli(&mut self, centro: DVec3, acque: Option<&Acque>, quota: f64) {
        self.ultimo = Some(centro);
        self.gruppi.retain(|g| g.posto.distance(centro) < 190.0);
        let mut c = Caso::da_posto((centro.x / 40.0) as i64, (centro.z / 40.0) as i64, 0x91C);
        for _ in 0..12 {
            if self.gruppi.len() >= 3 || self.posti.is_empty() {
                break;
            }
            let p = *c.scegli(&self.posti);
            let d = p.distance(centro);
            if d > 14.0 && d < 120.0 && self.gruppi.iter().all(|g| g.posto.distance(p) > 22.0) {
                self.gruppi.push(Gruppo {
                    posto: p,
                    atterra: p,
                    volo: None,
                    seme: c.u32(),
                });
            }
        }
        self.gabbiani = None;
        self.germani.clear();
        if let Some(a) = acque {
            let qui = DVec2::new(centro.x, centro.z);
            // l'acqua più vicina, cercando in cerchi
            'cerca: for r in [20.0, 45.0, 80.0, 130.0, 190.0, 260.0] {
                for k in 0..16 {
                    let t = f64::from(k) * std::f64::consts::TAU / 16.0;
                    let p = qui + DVec2::new(t.cos(), t.sin()) * r;
                    if a.libera(p, 12.0) {
                        self.gabbiani = Some(DVec3::new(p.x, quota, p.y));
                        break 'cerca;
                    }
                }
            }
            for _ in 0..30 {
                let t = f64::from(c.uno()) * std::f64::consts::TAU;
                let p = qui + DVec2::new(t.cos(), t.sin()) * f64::from(c.tra(12.0, 150.0));
                let vicino_a_riva = a.libera(p, 5.0) && !a.libera(p, 26.0);
                if self.germani.len() < 4 && vicino_a_riva {
                    self.germani.push(DVec3::new(p.x, quota, p.y));
                }
            }
        }
    }

    pub fn avanza(
        &mut self,
        dt: f64,
        centro: DVec3,
        g: Option<&Giocatore>,
        acque: Option<&Acque>,
        quota: f64,
    ) {
        self.tempo += dt;
        if self.ultimo.is_none_or(|u| u.distance(centro) > 35.0)
            || (self.gruppi.is_empty() && !self.posti.is_empty() && self.tempo.rem_euclid(3.0) < dt)
        {
            self.scegli(centro, acque, quota);
        }
        for q in &mut self.gruppi {
            match &mut q.volo {
                None => {
                    let paura = g.is_some_and(|g| {
                        let d = g.p.distance(q.posto);
                        d < 4.0 || d < 5.5 + g.velocita.abs() * 0.7
                    });
                    if paura {
                        q.volo = Some(0.0);
                        // si posano altrove, se c'è un altro posto non lontano
                        let mut c = caso(q.seme, 999);
                        let altri: Vec<DVec3> = self
                            .posti
                            .iter()
                            .copied()
                            .filter(|p| (18.0..70.0).contains(&p.distance(q.posto)))
                            .collect();
                        q.atterra = if altri.is_empty() {
                            q.posto
                        } else {
                            *c.scegli(&altri)
                        };
                    }
                }
                Some(t) => {
                    *t += dt;
                    if *t > VOLO + 2.0 {
                        q.volo = None;
                        q.posto = q.atterra;
                        q.seme = q.seme.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    }
                }
            }
        }
    }

    /// Tutti gli uccelli di adesso.
    pub fn tutti(&self, centro: DVec3) -> Vec<Uccello> {
        let mut v = Vec::with_capacity(80);
        let t = self.tempo;
        for g in &self.gruppi {
            v.extend((0..QUANTI).map(|i| piccione(g, i, t)));
        }
        if let Some(c) = self.gabbiani {
            v.extend((0..5).map(|i| {
                let mut k = caso(77, i);
                let (r, h) = (f64::from(k.tra(14.0, 34.0)), f64::from(k.tra(7.0, 19.0)));
                let w = f64::from(k.tra(0.20, 0.30)) * if i % 2 == 0 { 1.0 } else { -1.0 };
                let a = t * w + i as f64 * 1.9;
                let dove = |a: f64| {
                    c + DVec3::new(
                        a.cos() * r,
                        h + (a * 1.7 + i as f64).sin() * 2.2,
                        a.sin() * r * 0.75,
                    )
                };
                let d = dove(a + 0.02 * w.signum()) - dove(a);
                // planano quasi sempre, ogni tanto qualche battuta
                let batte = ((t * 0.31 + i as f64 * 0.7).sin() * 3.0 - 1.4).clamp(0.0, 1.0);
                Uccello {
                    specie: Specie::Gabbiano,
                    p: dove(a),
                    angolo: angolo(d),
                    pende: 0.05,
                    piega: -w.signum() * 0.42,
                    fase: if batte > 0.0 {
                        (t * 2.6 + i as f64 * 0.3).fract()
                    } else {
                        0.02
                    },
                    apre: 1.0,
                }
            }));
        }
        for (n, c) in self.germani.iter().enumerate() {
            v.extend((0..3 + n % 2).map(|i| {
                let mut k = caso(300 + n as u32, i);
                let f = f64::from(k.uno()) * 6.0;
                let dove = |t: f64| {
                    let (a, b) = (t * 0.05 + f, t * 0.037 + f * 1.7);
                    *c + DVec3::new(
                        a.sin() * 2.6 + i as f64 * 0.9,
                        0.0,
                        b.cos() * 2.2 + (i % 2) as f64,
                    )
                };
                let d = dove(t + 0.5) - dove(t);
                Uccello {
                    specie: Specie::Germano,
                    p: dove(t) + DVec3::Y * (t * 1.3 + f).sin() * 0.012,
                    angolo: angolo(d),
                    pende: 0.0,
                    piega: 0.0,
                    fase: 0.0,
                    apre: 0.0,
                }
            }));
        }
        // stormo: una macchia che si stira e si gira, a due o trecento metri
        let w = t * 0.045;
        let alto = centro
            + DVec3::new(
                w.cos() * 210.0,
                85.0 + (t * 0.09).sin() * 16.0,
                w.sin() * 170.0,
            );
        v.extend((0..34).map(|i| {
            let mut k = caso(500, i);
            let (a, b, c) = (
                f64::from(k.tra(-1.0, 1.0)),
                f64::from(k.tra(-1.0, 1.0)),
                f64::from(k.tra(-1.0, 1.0)),
            );
            let f = f64::from(k.uno()) * std::f64::consts::TAU;
            let onda = 1.0 + 0.45 * (t * 0.23 + a * 1.5).sin();
            let p = alto
                + DVec3::new(
                    a * 17.0 * onda + (t * 0.7 + f).sin() * 1.6,
                    b * 5.0 + (t * 0.5 + a * 3.0).sin() * 3.0,
                    c * 11.0 / onda + (t * 0.6 + f * 2.0).cos() * 1.5,
                );
            Uccello {
                specie: Specie::Stormo,
                p,
                angolo: angolo(DVec3::new(-w.sin(), 0.0, w.cos())),
                pende: 0.0,
                piega: 0.25,
                fase: (t * 3.4 + f).fract(),
                apre: 1.0,
            }
        }));
        v
    }
}

fn liscio(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn piccione(g: &Gruppo, i: usize, t: f64) -> Uccello {
    let mut k = caso(g.seme, i);
    let (a, r) = (
        f64::from(k.uno()) * std::f64::consts::TAU,
        f64::from(k.uno()).sqrt() * 2.6,
    );
    let f = f64::from(k.uno());
    let mut casa = |c: DVec3| {
        c + DVec3::new(a.cos() * r, 0.0, a.sin() * r)
            + DVec3::new(f64::from(k.uno()), 0.0, f64::from(k.uno())) * 0.4
    };
    let (da, verso) = (casa(g.posto), casa(g.atterra));
    let Some(volo) = g.volo else {
        // a terra: qualche passo, poi becca
        let giro = (t * 0.11 + f * 7.0).floor();
        let mut q = Caso::da_posto(g.seme as i64 + i as i64 * 31, giro as i64, 7);
        let dentro = (t * 0.11 + f * 7.0).fract();
        let dir = f64::from(q.uno()) * std::f64::consts::TAU;
        let passo = liscio(dentro * 3.0) * 0.35;
        let avanti = DVec3::new(-dir.sin(), 0.0, -dir.cos());
        let becca = if dentro > 0.4 {
            ((t * 5.0 + f * 9.0).sin().max(0.0)) * 0.55
        } else {
            0.0
        };
        return Uccello {
            specie: Specie::Piccione,
            p: da + avanti * (passo - 0.17),
            angolo: dir,
            pende: -becca,
            piega: 0.0,
            fase: 0.0,
            apre: 0.0,
        };
    };
    // partono quasi insieme, girano in alto, si posano uno alla volta
    let q = ((volo - f * 0.35) / (VOLO + f * 1.4)).clamp(0.0, 1.0);
    let dove = |q: f64| {
        let base = da.lerp(verso, liscio(q));
        let arco = (q * std::f64::consts::PI).sin();
        let gira = q * std::f64::consts::TAU * 1.15 + a * 0.12;
        base + DVec3::new(
            gira.sin() * 15.0 * arco,
            (liscio(q * 5.0) * liscio((1.0 - q) * 3.2)) * (7.5 + f * 2.5),
            (1.0 - gira.cos()) * 9.0 * arco,
        )
    };
    let p = dove(q);
    let d = dove((q + 0.006).min(1.0)) - dove((q - 0.006).max(0.0));
    let fermo = q <= 0.0 || q >= 1.0;
    Uccello {
        specie: Specie::Piccione,
        p,
        angolo: if d.length() > 0.01 { angolo(d) } else { a },
        pende: if fermo {
            0.0
        } else {
            (d.y / d.length().max(0.05)).clamp(-0.6, 0.8) * 0.7
        },
        piega: if fermo { 0.0 } else { 0.25 },
        fase: (t * 6.5 + f).fract(),
        apre: if fermo { 0.0 } else { 1.0 },
    }
}
