//! Che cosa c'è attorno a chi ascolta: lago, fiumi, bosco, case, chiese. Le distanze sono quelle vere dei dati; si
//! rifanno due volte al secondo in secondo piano, e il suono le segue piano.

use crate::guida::Guida;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use glam::{DVec2, DVec3};
use sg_audio::{EventoSuono, StatoSuono};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{MASCHERA_LATO, Regione};
use sg_grafica::ambiente::{Ambiente, luci_accese};
use sg_mondo::magazzino::Magazzino;

/// Fin dove si sentono le onde del lago e le campane (m).
const LAGO: f64 = 160.0;
const CAMPANE: f64 = 1100.0;
/// Uno specchio d'acqua più piccolo di così non fa onde (piscine, stagni).
const LAGO_MINIMO: f64 = 250.0;
/// Ogni quanto l'orologio del campanile batte le ore, in secondi di gioco: l'ora sulla mappa sta ferma.
const OGNI: f32 = 300.0;
/// Tempo tra due rintocchi, e quanto dura la distesa di mezzogiorno e della sera.
const TRA_RINTOCCHI: f32 = 2.4;
const DISTESA: f32 = 45.0;

/// Quanto si sente ogni cosa, 0-1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Attorno {
    pub lago: f32,
    pub fiume: f32,
    pub bosco: f32,
    pub citta: f32,
    pub chiesa: f32,
}

fn dal_segmento(p: DVec2, a: DVec2, b: DVec2) -> (f64, DVec2) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    let q = a + ab * t;
    (p.distance(q), q)
}

/// Distanza da un contorno chiuso (0 = dentro) e il punto più vicino.
fn dal_contorno(p: DVec2, c: &[[f64; 2]]) -> (f64, DVec2) {
    let mut m = (f64::MAX, p);
    let mut dentro = false;
    for (i, a) in c.iter().enumerate() {
        let (a, b) = (DVec2::from(*a), DVec2::from(c[(i + 1) % c.len()]));
        let k = dal_segmento(p, a, b);
        if k.0 < m.0 {
            m = k;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            dentro = !dentro;
        }
    }
    if dentro { (0.0, p) } else { m }
}

fn grande(c: &[[f64; 2]]) -> f64 {
    let (mut a, mut b) = (DVec2::MAX, DVec2::MIN);
    for q in c {
        a = a.min(DVec2::from(*q));
        b = b.max(DVec2::from(*q));
    }
    (b - a).max_element()
}

/// 1 accanto, 0 a distanza `r`; scende in fretta come fa il suono.
fn vicino(d: f64, r: f64) -> f32 {
    (1.0 - d / r).clamp(0.0, 1.0).powf(1.7) as f32
}

/// Lago e fiumi. `terreno` = quota del suolo, per i fiumi che nei dati non hanno quota.
fn acque(reg: &Regione, io: DVec3, terreno: &dyn Fn(f64, f64) -> f64) -> (f32, f32) {
    let p = DVec2::new(io.x, io.z);
    let (mut lago, mut fiume) = (0.0f32, 0.0f32);
    for s in reg.specchi.iter().filter(|s| s.contorno.len() > 2) {
        let (d, q) = dal_contorno(p, &s.contorno);
        if d > LAGO {
            continue;
        }
        if s.quota.is_some() {
            let largo = grande(&s.contorno);
            if largo > LAGO_MINIMO {
                let alto = io.y - s.quota.unwrap_or(reg.livello_lago);
                lago = lago.max(vicino(d.hypot(alto), LAGO));
            }
        } else {
            let alto = io.y - terreno(q.x, q.y);
            fiume = fiume.max(vicino(d.hypot(alto), 150.0));
        }
    }
    for f in &reg.fiumi {
        // un torrente si sente da vicino, un fiume largo da più lontano
        let largo = f64::from(f.larghezza);
        let r = (45.0 + 7.0 * largo).min(150.0);
        let forte = (0.35 + largo / 18.0).min(1.0) as f32;
        for k in f.punti.windows(2) {
            let (a, b) = (DVec2::from(k[0]), DVec2::from(k[1]));
            if (a - p).abs().min_element() > r + a.distance(b) {
                continue;
            }
            let (d, q) = dal_segmento(p, a, b);
            let d = (d - largo / 2.0).max(0.0);
            if d < r {
                let alto = io.y - terreno(q.x, q.y);
                fiume = fiume.max(forte * vicino(d.hypot(alto), r));
            }
        }
    }
    (lago, fiume)
}

fn ascolta(mag: &Magazzino, io: DVec3) -> Attorno {
    let mut v = Attorno::default();
    let Some(r) = mag.regione_qui(io.x, io.z) else {
        return v;
    };
    let quota = |x: f64, z: f64| {
        let id = IdTassello::che_contiene(x, z);
        let (a, b) = id.angolo();
        mag.in_memoria(id)
            .map_or(io.y, |t| t.dati.quote.altezza(x - a, z - b))
    };
    (v.lago, v.fiume) = acque(&r.regione, io, &quota);
    v.citta = r.regione.urbano.qui(io.x, io.z).0;
    // bosco: media su due giri di punti
    let mut somma = 0.0;
    for k in 0..16 {
        let (s, c) = (f64::from(k) * 0.785 + 0.2).sin_cos();
        let raggio = if k < 8 { 18.0 } else { 55.0 };
        let (x, z) = (io.x + c * raggio, io.z + s * raggio);
        let id = IdTassello::che_contiene(x, z);
        let (a, b) = id.angolo();
        let cella = ((z - b) / 4.0) as usize * MASCHERA_LATO + ((x - a) / 4.0) as usize;
        somma += mag
            .in_memoria(id)
            .and_then(|t| t.dati.bosco.get(cella).copied())
            .map_or(0.0, f32::from);
    }
    v.bosco = (somma / 16.0 / 255.0 * 1.4).min(1.0);
    let qui = IdTassello::che_contiene(io.x, io.z);
    for ix in -2..=2 {
        for iz in -2..=2 {
            let id = IdTassello::new(qui.ix + ix, qui.iz + iz);
            let Some(t) = mag.in_memoria(id) else {
                continue;
            };
            let (a, b) = id.angolo();
            for (e, p) in t.dati.edifici.iter().zip(&t.piante) {
                if !e.solo_urti && matches!(e.genere, 1 | 2) {
                    let m = (p.min + p.max).as_dvec2() / 2.0 + DVec2::new(a, b);
                    let d = DVec3::new(m.x, f64::from(p.cima), m.y).distance(io);
                    v.chiesa = v.chiesa.max(vicino(d, CAMPANE));
                }
            }
        }
    }
    v
}

/// Quello che si sente adesso, e l'orologio del campanile.
#[derive(Default)]
pub struct Dintorni {
    voluto: Attorno,
    lavoro: Option<Task<Attorno>>,
    attesa: f32,
    /// Secondi dall'ultima volta che l'orologio ha battuto.
    orologio: f32,
    battuti: u32,
}

/// Quanti rintocchi per quest'ora.
fn colpi(ora: f32) -> u32 {
    match (ora.rem_euclid(24.0) as u32) % 12 {
        0 => 12,
        k => k,
    }
}

/// A mezzogiorno e alla sera le campane suonano a distesa.
fn a_distesa(ora: f32) -> bool {
    (11.9..12.5).contains(&ora) || (18.9..19.5).contains(&ora)
}

impl Dintorni {
    pub fn racconta(
        &mut self,
        mag: Option<&Magazzino>,
        guida: &Guida,
        amb: &Ambiente,
        dt: f32,
        stato: &mut StatoSuono,
    ) {
        self.attesa -= dt;
        if let Some(t) = &mut self.lavoro {
            if let Some(v) = block_on(poll_once(t)) {
                self.voluto = v;
                self.lavoro = None;
            }
        } else if self.attesa <= 0.0
            && let Some(m) = mag
        {
            self.attesa = 0.5;
            let (m, io) = (
                m.clone(),
                DVec3::from_array(guida.posizione().to_array()),
            );
            self.lavoro =
                Some(AsyncComputeTaskPool::get().spawn(async move { ascolta(&m, io) }));
        }
        let v = self.voluto;
        stato.lago = v.lago;
        stato.fiume = v.fiume;
        stato.ambiente.bosco = v.bosco;
        stato.ambiente.citta = v.citta;
        stato.ambiente.notte = luci_accese(amb);
        self.campane(amb.ora, dt, stato);
    }

    fn campane(&mut self, ora: f32, dt: f32, stato: &mut StatoSuono) {
        self.orologio += dt;
        if self.orologio > OGNI {
            self.orologio = 0.0;
            self.battuti = 0;
        }
        // la prima volta dopo mezzo minuto
        let t = self.orologio - 30.0;
        let quanti = colpi(ora);
        if self.battuti < quanti && t > self.battuti as f32 * TRA_RINTOCCHI {
            self.battuti += 1;
            if self.voluto.chiesa > 0.01 {
                stato.eventi.aggiungi(EventoSuono::Rintocco {
                    forza: self.voluto.chiesa,
                });
            }
        }
        let da = quanti as f32 * TRA_RINTOCCHI + 3.0;
        stato.campane = if a_distesa(ora) && (da..da + DISTESA).contains(&t) {
            self.voluto.chiesa
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_dati::formato::{Fiume, Specchio};

    #[test]
    fn acqua_piu_forte_da_vicino() {
        let quadro = |x: f64, l: f64| vec![[x, 0.0], [x + l, 0.0], [x + l, l], [x, l]];
        let specchio = |x, l, quota| Specchio {
            contorno: quadro(x, l),
            buchi: Vec::new(),
            quota,
        };
        let reg = Regione {
            specchi: vec![
                specchio(0.0, 1000.0, Some(193.0)),
                // una piscina non fa onde
                specchio(-520.0, 20.0, Some(200.0)),
            ],
            fiumi: vec![Fiume {
                larghezza: 10.0,
                punti: vec![[-1000.0, 5000.0], [1000.0, 5000.0]],
            }],
            ..Default::default()
        };
        let q = |x: f64, y: f64, z: f64| acque(&reg, DVec3::new(x, y, z), &|_, _| 200.0);
        assert_eq!(q(500.0, 193.0, 500.0), (1.0, 0.0), "in mezzo al lago");
        let (a, b) = (q(-20.0, 194.0, 500.0).0, q(-100.0, 194.0, 500.0).0);
        assert!(a > b && b > 0.0, "{a} {b}");
        assert_eq!(q(-20.0, 600.0, 500.0).0, 0.0, "dalla montagna non si sente");
        assert_eq!(q(-510.0, 201.0, 10.0).0, 0.0, "piscina");
        assert!(q(0.0, 201.0, 4990.0).1 > 0.5 && q(0.0, 201.0, 4600.0).1 == 0.0);
    }

    #[test]
    fn l_orologio_batte_le_ore() {
        assert_eq!([colpi(0.2), colpi(12.0), colpi(15.7)], [12, 12, 3]);
        let mut d = Dintorni {
            voluto: Attorno {
                chiesa: 0.8,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut n = 0;
        let mut distesa = 0;
        for _ in 0..(OGNI as usize * 20) {
            let mut s = StatoSuono::default();
            d.campane(12.0, 0.05, &mut s);
            n += s.eventi.iter().count();
            distesa += usize::from(s.campane > 0.0);
        }
        assert_eq!(n, 12);
        assert!((distesa as f32 * 0.05 - DISTESA).abs() < 1.0);
    }
}
