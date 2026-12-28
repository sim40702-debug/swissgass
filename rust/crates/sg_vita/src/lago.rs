//! Sul lago: il battello di linea che fa le sue fermate, qualche motoscafo e qualche vela al largo, le barche ormeggiate
//! ai pontili e alle boe davanti ai paesi. Tutto dipende solo dall'orologio e dai dati.

use crate::linea::{Percorso, angolo};
use glam::{DVec2, DVec3};
use sg_dati::formato::{Regione, Specchio, TipoStrada};
use sg_forme::caso::Caso;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Barca {
    Battello,
    Motoscafo,
    Vela,
    Gozzo,
}

impl Barca {
    pub const TUTTE: [Self; 4] = [Self::Battello, Self::Motoscafo, Self::Vela, Self::Gozzo];
    pub fn lunga(self) -> f64 {
        match self {
            Self::Battello => 28.0,
            Self::Motoscafo => 6.4,
            Self::Vela => 7.6,
            Self::Gozzo => 4.6,
        }
    }
}

/// Una barca in un momento.
#[derive(Clone, Copy, Debug)]
pub struct InAcqua {
    pub barca: Barca,
    /// Al pelo dell'acqua.
    pub p: DVec3,
    pub angolo: f64,
    pub velocita: f64,
    pub colore: u8,
}

#[derive(Clone, Debug)]
enum Moto {
    /// Tra le fermate, con le soste.
    Linea { soste: Vec<f64>, velocita: f64 },
    /// In tondo.
    Giro { velocita: f64 },
}

#[derive(Clone, Debug)]
struct Rotta {
    barca: Barca,
    percorso: Percorso,
    moto: Moto,
    ritardo: f64,
    colore: u8,
}

#[derive(Default)]
pub struct Lago {
    rotte: Vec<Rotta>,
    /// Lo specchio, per chi deve sapere dov'è l'acqua.
    pub acque: Option<Acque>,
    pub quota: f64,
    pub ormeggiate: Vec<InAcqua>,
}

/// Dentro lo specchio, isole escluse.
pub struct Acque {
    contorni: Vec<Vec<DVec2>>,
    quota: f64,
    /// Lati per fasce di z, per rispondere in fretta.
    fasce: HashMap<i32, Vec<(DVec2, DVec2)>>,
}

const FASCIA: f64 = 50.0;

impl Acque {
    pub fn nuove(s: &Specchio, quota: f64) -> Self {
        let v = |c: &[[f64; 2]]| c.iter().map(|p| DVec2::from(*p)).collect::<Vec<_>>();
        let contorni: Vec<Vec<DVec2>> = std::iter::once(v(&s.contorno))
            .chain(s.buchi.iter().map(|b| v(b)))
            .collect();
        let mut fasce: HashMap<i32, Vec<(DVec2, DVec2)>> = HashMap::new();
        for c in &contorni {
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                for f in
                    (a.y.min(b.y) / FASCIA).floor() as i32..=(a.y.max(b.y) / FASCIA).floor() as i32
                {
                    fasce.entry(f).or_default().push((a, b));
                }
            }
        }
        Self {
            contorni,
            quota,
            fasce,
        }
    }
    pub fn dentro(&self, p: DVec2) -> bool {
        let Some(l) = self.fasce.get(&((p.y / FASCIA).floor() as i32)) else {
            return false;
        };
        l.iter()
            .filter(|(a, b)| {
                (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
            })
            .count()
            % 2
            == 1
    }
    /// Acqua tutto attorno, a `r` metri.
    pub fn libera(&self, p: DVec2, r: f64) -> bool {
        self.dentro(p)
            && (0..12).all(|k| {
                let a = f64::from(k) * std::f64::consts::TAU / 12.0;
                self.dentro(p + DVec2::new(a.cos(), a.sin()) * r)
            })
    }
}

/// Fermate e boe della linea tra Locarno, Magadino, San Nazzaro, Ascona e Brissago (x, z; vero = fermata).
const LINEA: [(f64, f64, bool); 13] = [
    (1330.0, 95.0, true),
    (1620.0, 520.0, false),
    (2300.0, 1150.0, false),
    (3600.0, 1650.0, false),
    (4850.0, 2020.0, true),
    (3500.0, 2450.0, false),
    (2200.0, 3000.0, false),
    (1150.0, 3700.0, true),
    (100.0, 3300.0, false),
    (-1250.0, 2420.0, true),
    (-2300.0, 3500.0, false),
    (-3800.0, 4600.0, false),
    (-4950.0, 5550.0, true),
];

pub fn lago(r: &Regione) -> Lago {
    let mut l = Lago::default();
    let Some(s) = r
        .specchi
        .iter()
        .filter(|s| s.quota.is_some_and(|q| (q - r.livello_lago).abs() < 1.0))
        .max_by_key(|s| s.contorno.len())
    else {
        return l;
    };
    let acque = Acque::nuove(s, r.livello_lago);
    let q = acque.quota;
    let punto = |x: f64, z: f64| DVec3::new(x, q, z);
    // --- battelli di linea, solo se la linea sta davvero in questo lago
    if LINEA
        .iter()
        .all(|(x, z, _)| acque.dentro(DVec2::new(*x, *z)))
    {
        let punti: Vec<DVec3> = LINEA.iter().map(|p| punto(p.0, p.1)).collect();
        let percorso = Percorso::dolce(&punti, 12.0, false);
        let soste: Vec<f64> = LINEA
            .iter()
            .filter(|p| p.2)
            .map(|p| {
                let k = percorso.punti.iter().enumerate().min_by(|a, b| {
                    let d = |q: &DVec3| q.distance_squared(punto(p.0, p.1));
                    d(a.1).total_cmp(&d(b.1))
                });
                k.map_or(0.0, |k| percorso.cum[k.0])
            })
            .collect();
        for k in 0..3 {
            l.rotte.push(Rotta {
                barca: Barca::Battello,
                percorso: percorso.clone(),
                moto: Moto::Linea {
                    soste: soste.clone(),
                    velocita: 6.4,
                },
                ritardo: 1500.0 * f64::from(k) + 640.0,
                colore: 24,
            });
        }
    }
    // --- riva: dove c'è un paese vicino ci sono boe e barche
    let mut largo: Vec<DVec2> = Vec::new();
    let c = &acque.contorni[0];
    let mut avanzo = 0.0;
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        let lungo = a.distance(b);
        avanzo += lungo;
        if avanzo < 26.0 || lungo < 0.5 {
            continue;
        }
        avanzo = 0.0;
        let mut caso = Caso::da_posto(a.x as i64, a.y as i64, 0xBA);
        let n = DVec2::new(-(b - a).y, (b - a).x) / lungo;
        let verso = if acque.dentro(a + n * 6.0) { n } else { -n };
        // paese vicino alla riva?
        let paese = [15.0, 60.0, 110.0]
            .iter()
            .map(|d| r.urbano.qui(a.x - verso.x * d, a.y - verso.y * d).0)
            .fold(0.0, f32::max);
        if caso.capita(0.06) {
            largo.push(a + verso * f64::from(caso.tra(260.0, 700.0)));
        }
        if paese < 0.09 || !caso.capita(0.42) {
            continue;
        }
        let p = a + verso * f64::from(caso.tra(28.0, 85.0));
        if acque.libera(p, 11.0)
            && l.ormeggiate
                .iter()
                .all(|o| DVec2::new(o.p.x, o.p.z).distance(p) > 13.0)
        {
            let barca =
                [Barca::Motoscafo, Barca::Vela, Barca::Gozzo][caso.pesato(&[4.0, 5.0, 3.0])];
            // alla boa le barche girano tutte con lo stesso vento
            let ang = 0.7 + f64::from(caso.tra(-0.25, 0.25));
            l.ormeggiate.push(InAcqua {
                barca,
                p: punto(p.x, p.y),
                angolo: ang,
                velocita: 0.0,
                colore: caso.intero(7) as u8,
            });
        }
    }
    // --- pontili: una barca per parte ogni pochi metri
    for (n, m) in r
        .pedonali
        .iter()
        .enumerate()
        .filter(|(_, m)| m.tipo == TipoStrada::Pontile && m.punti.len() > 1)
    {
        let v = Percorso::nuovo(m.punti.iter().map(|p| DVec3::from(*p)).collect());
        let mut s = 3.0;
        while s < v.lunga() - 1.0 {
            for lato in [1.0, -1.0] {
                let mut caso = Caso::da_posto(n as i64, (s * 10.0) as i64 + lato as i64, 0xB0);
                let d = v.punto(s + 0.5) - v.punto(s - 0.5);
                let f = DVec2::new(-d.z, d.x).normalize_or(DVec2::X) * lato;
                let barca =
                    [Barca::Motoscafo, Barca::Vela, Barca::Gozzo][caso.pesato(&[4.0, 3.0, 4.0])];
                let a = v.punto(s);
                let p = DVec2::new(a.x, a.z)
                    + f * (f64::from(m.larghezza) / 2.0 + barca.lunga() / 2.0 + 0.5);
                let libera = [0.0, 0.5, -0.5]
                    .iter()
                    .all(|k| acque.libera(p + f * (barca.lunga() * k), 1.4));
                if caso.capita(0.7)
                    && libera
                    && l.ormeggiate
                        .iter()
                        .all(|o| DVec2::new(o.p.x, o.p.z).distance(p) > 3.0)
                {
                    l.ormeggiate.push(InAcqua {
                        barca,
                        p: punto(p.x, p.y),
                        angolo: angolo(DVec3::new(-f.x, 0.0, -f.y)),
                        velocita: 0.0,
                        colore: caso.intero(7) as u8,
                    });
                }
            }
            s += 3.4;
        }
    }
    // --- al largo: vele e motoscafi che girano in tondo dove c'è spazio
    for (k, c) in largo.iter().enumerate() {
        let mut caso = Caso::da_posto(c.x as i64, c.y as i64, 0xBB);
        let raggio = f64::from(caso.tra(90.0, 190.0));
        let barca = if k % 3 == 0 {
            Barca::Motoscafo
        } else {
            Barca::Vela
        };
        let giro: Vec<DVec3> = (0..7)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 7.0;
                let r = raggio * f64::from(caso.tra(0.7, 1.15));
                punto(c.x + a.cos() * r, c.y + a.sin() * r)
            })
            .collect();
        let percorso = Percorso::dolce(&giro, 8.0, true);
        if !percorso
            .punti
            .iter()
            .step_by(4)
            .all(|p| acque.libera(DVec2::new(p.x, p.z), 25.0))
        {
            continue;
        }
        let velocita = if barca == Barca::Vela { 2.2 } else { 8.5 };
        l.rotte.push(Rotta {
            barca,
            percorso,
            moto: Moto::Giro { velocita },
            ritardo: f64::from(caso.uno()) * 400.0,
            colore: caso.intero(7) as u8,
        });
    }
    l.quota = q;
    l.acque = Some(acque);
    l
}

/// Metri e verso lungo una linea con soste di un minuto a ogni fermata, avanti e indietro.
fn con_soste(t: f64, soste: &[f64], v: f64) -> (f64, f64) {
    const SOSTA: f64 = 60.0;
    let tratti: Vec<(f64, f64)> = soste
        .windows(2)
        .map(|w| (w[0], w[1]))
        .chain(soste.windows(2).rev().map(|w| (w[1], w[0])))
        .collect();
    let durata = |a: f64, b: f64| crate::linea::viaggio(0.0, (b - a).abs(), v, 0.12).1;
    let giro: f64 = tratti.iter().map(|q| durata(q.0, q.1) + SOSTA).sum();
    let mut q = t.rem_euclid(giro.max(1.0));
    for (a, b) in tratti {
        let d = durata(a, b);
        if q < d {
            let s = crate::linea::viaggio(q, (b - a).abs(), v, 0.12).0;
            return (a + (b - a).signum() * s, (b - a).signum());
        }
        q -= d;
        if q < SOSTA {
            return (b, 0.0);
        }
        q -= SOSTA;
    }
    (soste[0], 0.0)
}

impl Lago {
    /// Le barche in movimento entro `raggio` da `centro`. Di notte (`buio`) escono solo i battelli, fino a mezzanotte.
    pub fn in_moto(&self, t: f64, centro: DVec3, raggio: f64, buio: bool) -> Vec<(u32, InAcqua)> {
        let mut v = Vec::new();
        for (i, r) in self.rotte.iter().enumerate() {
            if buio && r.barca != Barca::Battello {
                continue;
            }
            let dove = |t: f64| match &r.moto {
                Moto::Linea { soste, velocita } => con_soste(t + r.ritardo, soste, *velocita).0,
                Moto::Giro { velocita } => {
                    (t * velocita + r.ritardo * velocita).rem_euclid(r.percorso.lunga())
                }
            };
            let s = dove(t);
            let p = r.percorso.punto(s);
            if p.distance(centro) > raggio {
                continue;
            }
            // un poco indietro nel tempo: la direzione resta anche da fermi
            let mut d = p - r.percorso.punto(dove(t - 1.0));
            let velocita = if d.length() > 30.0 { 5.0 } else { d.length() };
            if velocita < 0.05 {
                d = r.percorso.punto(s + 5.0) - r.percorso.punto(s - 5.0);
            } else if velocita < 2.0 && r.barca == Barca::Battello {
                let e = r.percorso.punto(s + 8.0) - r.percorso.punto(s - 8.0);
                d = if e.dot(d) < 0.0 { -e } else { e };
            }
            v.push((
                i as u32,
                InAcqua {
                    barca: r.barca,
                    p,
                    angolo: angolo(d),
                    velocita,
                    colore: r.colore,
                },
            ));
        }
        v
    }
    pub fn vuoto(&self) -> bool {
        self.rotte.is_empty() && self.ormeggiate.is_empty()
    }
    /// Per le prove: tutti i punti delle rotte.
    pub fn punti(&self) -> impl Iterator<Item = (Barca, DVec3)> + '_ {
        self.rotte
            .iter()
            .flat_map(|r| r.percorso.punti.iter().map(|p| (r.barca, *p)))
    }
}
