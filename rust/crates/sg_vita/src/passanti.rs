//! Chi va a piedi: marciapiedi, vie pedonali, piazze, lungolago. Pochi alla volta, mai in carreggiata, e si scansano se
//! arriva una moto. Con la pioggia aprono l'ombrello (e molti stanno a casa), di notte non c'è quasi nessuno.

use crate::linea::{Percorso, angolo};
use crate::traffico::{Giocatore, Sguardo};
use glam::{DVec2, DVec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::TipoStrada;
use sg_forme::arredo::posti::Luogo;
use sg_forme::caso::Caso;
use sg_forme::strade::{ALTO_CORDOLO, campiona_a, marciapiede_qui};
use std::collections::HashMap;
use std::sync::Arc;

/// Un tratto dove si cammina.
#[derive(Clone, Debug)]
pub struct Sentiero {
    pub linea: Percorso,
    /// Quanta gente attira, per metro.
    pub attrae: f32,
}

/// Quante persone al massimo.
pub const MASSIMO: usize = 26;
/// Fin dove vive la gente (m).
pub const RAGGIO: f64 = 135.0;
/// Figure diverse (mesh).
pub const FIGURE: usize = 8;

/// Tutti i sentieri di un tassello. `ingombri`: oggetti posati (centro, raggio).
pub fn sentieri(l: &Luogo, ingombri: &[(DVec2, f64)]) -> Vec<Sentiero> {
    let mut v = Vec::new();
    let rete = l.rete;
    let mut griglia: HashMap<(i32, i32), Vec<(DVec2, f64)>> = HashMap::new();
    let casella = |p: DVec2| ((p.x / 4.0).floor() as i32, (p.y / 4.0).floor() as i32);
    for (p, r) in ingombri
        .iter()
        .copied()
        .chain(l.alberi.iter().map(|a| (*a, 0.3)))
        .chain(
            l.lampioni
                .iter()
                .map(|q| (DVec2::new(q.piede.x, q.piede.z), 0.15)),
        )
    {
        griglia.entry(casella(p)).or_default().push((p, r));
    }
    let libero = |p: DVec2, y: f64, largo: f64| {
        let (cx, cz) = casella(p);
        !(cx - 1..=cx + 1).any(|x| {
            (cz - 1..=cz + 1).any(|z| {
                griglia
                    .get(&(x, z))
                    .is_some_and(|g| g.iter().any(|(q, r)| q.distance(p) < r + largo))
            })
        }) && !(l.att.edificio)(p.x, p.y, y + 1.0)
    };
    // 1. marciapiedi
    let mut fatte: Vec<u32> = rete
        .per_tassello
        .get(&l.id)
        .into_iter()
        .flatten()
        .map(|q| q.0)
        .collect();
    fatte.sort_unstable();
    fatte.dedup();
    for s in fatte {
        let st = &rete.regione.strade[s as usize];
        if st.ponte || st.galleria || st.riempimento || st.punti.len() < 2 {
            continue;
        }
        let cum = &rete.progressive[s as usize];
        let tot = cum[cum.len() - 1];
        for lato in [1.0, -1.0] {
            let mut fila: Vec<DVec3> = Vec::new();
            let mut dentro = 0.0f32;
            let n = (tot / 2.5) as usize;
            for k in 0..=n + 1 {
                let c = campiona_a(st, cum, (k as f64 * 2.5).min(tot));
                let mio = k <= n && IdTassello::che_contiene(c.p.x, c.p.z) == l.id;
                let largo = if mio {
                    marciapiede_qui(rete, l.id, l.att, s, c.s, lato)
                } else {
                    0.0
                };
                let posto = (largo > 0.8)
                    .then(|| {
                        [0.62, 0.42, 0.82]
                            .iter()
                            .map(|f| c.a(lato * (c.mezza + largo * f)))
                            .find(|p| libero(*p, c.p.y, 0.32))
                    })
                    .flatten();
                match posto {
                    Some(p) => {
                        dentro = dentro.max((l.att.urbano)(p.x, p.y));
                        fila.push(DVec3::new(p.x, c.p.y + ALTO_CORDOLO, p.y));
                    }
                    None => {
                        chiudi(&mut v, &mut fila, 18.0, 0.35 + dentro * 3.0);
                        dentro = 0.0;
                    }
                }
            }
        }
    }
    // 2. vie pedonali e passeggiate
    for m in rete
        .regione
        .pedonali
        .iter()
        .filter(|m| m.tipo != TipoStrada::Pontile && m.punti.len() > 1)
    {
        let linea = Percorso::nuovo(m.punti.iter().map(|p| DVec3::from(*p)).collect());
        let q = f64::from(m.larghezza) * 0.24;
        for lato in [1.0, -1.0] {
            let mut fila: Vec<DVec3> = Vec::new();
            for k in 0..=(linea.lunga() / 2.5) as usize {
                let s = k as f64 * 2.5;
                let p = linea.punto(s);
                let d = linea.punto(s + 1.0) - linea.punto(s - 1.0);
                let f = DVec2::new(-d.z, d.x).normalize_or(DVec2::X) * lato;
                let buono = IdTassello::che_contiene(p.x, p.z) == l.id;
                let posto = buono
                    .then(|| {
                        [q, q * 0.4, q * 1.5]
                            .iter()
                            .map(|o| DVec2::new(p.x, p.z) + f * *o)
                            .find(|p2| libero(*p2, p.y, 0.32) && !in_strada(l, *p2, p.y))
                    })
                    .flatten();
                match posto {
                    Some(p2) => fila.push(DVec3::new(p2.x, p.y, p2.y)),
                    None => chiudi(&mut v, &mut fila, 14.0, 1.6),
                }
            }
            chiudi(&mut v, &mut fila, 14.0, 1.6);
        }
    }
    // 3. piazze: linee dritte da un punto all'altro
    for (n, p) in rete
        .regione
        .piazze
        .iter()
        .enumerate()
        .filter(|(_, p)| p.nome != "Binari")
    {
        let facce = p.indici.as_chunks::<3>().0;
        // i punti si scelgono per area: vicino ai bordi i triangoli sono tanti e piccoli
        let vertici = |t: &[u32; 3]| t.map(|i| DVec3::from(p.vertici[i as usize]));
        let miei: Vec<[DVec3; 3]> = facce
            .iter()
            .map(vertici)
            .filter(|v| {
                let c = (v[0] + v[1] + v[2]) / 3.0;
                IdTassello::che_contiene(c.x, c.z) == l.id
            })
            .collect();
        if miei.is_empty() {
            continue;
        }
        let aree: Vec<f32> = miei
            .iter()
            .map(|v| ((v[1] - v[0]).cross(v[2] - v[0]).length() * 0.5) as f32)
            .collect();
        let mut caso = Caso::da_posto(
            n as i64,
            i64::from(l.id.ix) * 1000 + i64::from(l.id.iz),
            0x9A,
        );
        let quanti = ((aree.iter().sum::<f32>() / 220.0) as usize).clamp(2, 34);
        let mut punto = || {
            let v = &miei[caso.pesato(&aree)];
            let (a, b) = (f64::from(caso.uno()).sqrt(), f64::from(caso.uno()));
            v[0] * (1.0 - a) + v[1] * (a * (1.0 - b)) + v[2] * (a * b)
        };
        for _ in 0..quanti * 12 {
            let (a, b) = (punto(), punto());
            let lungo = a.distance(b);
            if !(9.0..90.0).contains(&lungo) {
                continue;
            }
            let k = (lungo / 1.5) as usize;
            let mut fila = Vec::with_capacity(k + 1);
            for i in 0..=k {
                let q = a.lerp(b, i as f64 / k as f64);
                let Some(y) = rete
                    .quota_piazza(q.x, q.z, q.y)
                    .filter(|y| (y - q.y).abs() < 1.2)
                else {
                    break;
                };
                if !libero(DVec2::new(q.x, q.z), y, 0.4) || in_strada(l, DVec2::new(q.x, q.z), y) {
                    break;
                }
                fila.push(DVec3::new(q.x, y, q.z));
            }
            if fila.len() == k + 1 {
                chiudi(&mut v, &mut fila, 9.0, 2.2);
            }
        }
    }
    v
}

/// Il punto è sull'asfalto di una strada vera (le piazze non contano)?
fn in_strada(l: &Luogo, p: DVec2, y: f64) -> bool {
    let strade = &l.rete.regione.strade;
    let mut si = false;
    l.rete.vicini(p.x, p.y, |s, i| {
        let st = &strade[s as usize];
        if si || st.galleria || st.sotto_piazza {
            return;
        }
        let (a, b) = l.rete.segmento(s, i);
        let (t, d) = sg_forme::rete::sul_segmento(p, a, b);
        si = d < f64::from(st.larghezza_in(i as usize)) / 2.0 + 0.3
            && (a.y + (b.y - a.y) * t - y).abs() < 2.5;
    });
    si
}

fn chiudi(v: &mut Vec<Sentiero>, fila: &mut Vec<DVec3>, minimo: f64, attrae: f32) {
    let punti = std::mem::take(fila);
    if punti.len() < 2 {
        return;
    }
    let mut linea = Percorso::nuovo(punti);
    if linea.lunga() > minimo {
        // chi cammina non segue gli spigoli
        for _ in 0..2 {
            for i in 1..linea.punti.len() - 1 {
                linea.punti[i] =
                    linea.punti[i] * 0.5 + (linea.punti[i - 1] + linea.punti[i + 1]) * 0.25;
            }
        }
        v.push(Sentiero {
            linea: Percorso::nuovo(linea.punti),
            attrae,
        });
    }
}

/// Una persona.
#[derive(Clone, Debug)]
pub struct Persona {
    pub id: u32,
    pub figura: u8,
    pub sopra: u8,
    pub sotto: u8,
    pub testa: u8,
    pub ombrello: Option<u8>,
    tassello: IdTassello,
    sentiero: usize,
    s: f64,
    verso: f64,
    passo: f64,
    /// Di adesso.
    velocita: f64,
    /// Fermo a guardare per tanti secondi.
    pausa: f64,
    /// Si è scansato di tanto, a destra di dove guarda il sentiero.
    lato: f64,
    /// Fase del passo, 0-1.
    pub fase: f64,
    pub p: DVec3,
    pub angolo: f64,
    pub alta: f64,
}

impl Persona {
    /// 0-1: quanto è lungo il passo adesso.
    pub fn ampiezza(&self) -> f64 {
        (self.velocita / 1.25).clamp(0.0, 1.0)
    }
}

/// Le condizioni di adesso.
#[derive(Clone, Copy, Debug)]
pub struct Momento {
    pub centro: DVec3,
    pub sguardo: Option<Sguardo>,
    pub giocatore: Option<Giocatore>,
    pub densita: f32,
    pub ora: f32,
    pub pioggia: f32,
}

pub struct Gente {
    pub persone: Vec<Persona>,
    sentieri: HashMap<IdTassello, Arc<Vec<Sentiero>>>,
    caso: Caso,
    prossimo: u32,
    vuota: bool,
    attesa: f64,
}

fn in_giro(ora: f32, pioggia: f32) -> f32 {
    let giorno =
        (1.0 / (1.0 + (-(ora - 7.8) * 2.2).exp())) * (1.0 / (1.0 + ((ora - 22.0) * 1.6).exp()));
    (0.05 + 0.95 * giorno) * (1.0 - 0.55 * pioggia.clamp(0.0, 1.0))
}

impl Gente {
    pub fn nuova(seme: u64) -> Self {
        Self {
            persone: Vec::new(),
            sentieri: HashMap::new(),
            caso: Caso::nuovo(seme),
            prossimo: 1,
            vuota: true,
            attesa: 0.0,
        }
    }
    pub fn metti(&mut self, id: IdTassello, s: Arc<Vec<Sentiero>>) {
        self.sentieri.insert(id, s);
    }
    pub fn togli(&mut self, id: IdTassello) {
        self.sentieri.remove(&id);
        self.persone.retain(|p| p.tassello != id);
    }
    pub fn svuota(&mut self) {
        self.persone.clear();
        self.vuota = true;
        self.attesa = 0.0;
    }

    fn popola(&mut self, m: &Momento) {
        // sentieri vicini e quanto attirano
        let mut vicini: Vec<(IdTassello, usize, f32)> = Vec::new();
        let mut ids: Vec<_> = self.sentieri.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            for (i, s) in self.sentieri[&id].iter().enumerate() {
                let l = s.linea.lunga();
                let meta = s.linea.punto(l / 2.0);
                if meta.distance(m.centro) < RAGGIO + l / 2.0 {
                    let dentro = (0..5)
                        .filter(|k| {
                            s.linea
                                .punto(l * (f64::from(*k) + 0.5) / 5.0)
                                .distance(m.centro)
                                < RAGGIO
                        })
                        .count();
                    if dentro > 0 {
                        vicini.push((id, i, s.attrae * (l * dentro as f64 / 5.0) as f32));
                    }
                }
            }
        }
        let totale: f32 = vicini.iter().map(|v| v.2).sum();
        let voluti = ((totale * 0.022 * m.densita * in_giro(m.ora, m.pioggia)).round() as usize)
            .min(MASSIMO);
        let visto = |p: DVec3| m.sguardo.is_some_and(|s| s.vede(p));
        self.persone.retain(|p| {
            let d = p.p.distance(m.centro);
            d < RAGGIO + 25.0 && !(d > RAGGIO - 40.0 && !visto(p.p))
        });
        if self.persone.len() > voluti + 3 {
            let via = self.persone.iter().position(|p| !visto(p.p));
            if let Some(i) = via {
                self.persone.swap_remove(i);
            }
        }
        if vicini.is_empty() {
            return;
        }
        let pesi: Vec<f32> = vicini.iter().map(|v| v.2).collect();
        let prove = if self.vuota { voluti * 4 } else { 2 };
        for _ in 0..prove {
            if self.persone.len() >= voluti {
                break;
            }
            let (id, i, _) = vicini[self.caso.pesato(&pesi)];
            let c = &mut self.caso;
            let l = &self.sentieri[&id][i].linea;
            let s = l.lunga() * f64::from(c.uno());
            let p = l.punto(s);
            let d = p.distance(m.centro);
            let buona = if self.vuota {
                d > 4.0
            } else {
                d > 105.0 || (d > 22.0 && !visto(p))
            };
            if !buona || d > RAGGIO || self.persone.iter().any(|q| q.p.distance(p) < 1.6) {
                continue;
            }
            let figura = c.intero(FIGURE) as u8;
            let passo = f64::from(c.tra(1.0, 1.5));
            let ombrello = (m.pioggia > 0.12 && c.capita(0.75)).then(|| c.intero(8) as u8);
            // qualcuno sta fermo a guardare o aspetta
            let pausa = if c.capita(0.18) {
                f64::from(c.tra(6.0, 40.0))
            } else {
                0.0
            };
            self.persone.push(Persona {
                id: self.prossimo,
                figura,
                sopra: c.intero(32) as u8,
                sotto: c.intero(32) as u8,
                testa: c.intero(8) as u8,
                ombrello,
                tassello: id,
                sentiero: i,
                s,
                verso: if c.capita(0.5) { 1.0 } else { -1.0 },
                passo,
                velocita: if pausa > 0.0 { 0.0 } else { passo },
                pausa,
                lato: 0.0,
                fase: f64::from(c.uno()),
                p,
                angolo: 0.0,
                alta: f64::from(c.tra(0.93, 1.06)),
            });
            self.prossimo += 1;
        }
        self.vuota = false;
    }

    pub fn avanza(&mut self, dt: f64, m: &Momento) {
        if m.densita <= 0.0 {
            self.svuota();
            return;
        }
        self.attesa -= dt;
        if self.attesa <= 0.0 && !self.sentieri.is_empty() {
            self.attesa = 0.5;
            self.popola(m);
        }
        let posti: Vec<(u32, DVec3)> = self.persone.iter().map(|p| (p.id, p.p)).collect();
        for q in &mut self.persone {
            let Some(tutti) = self.sentieri.get(&q.tassello) else {
                continue;
            };
            let linea = &tutti[q.sentiero].linea;
            let lunga = linea.lunga();
            let mut voluta = q.passo;
            if q.pausa > 0.0 {
                q.pausa -= dt;
                voluta = 0.0;
            }
            // chi gioca passa di qui tra poco: ci si ferma e ci si scansa dall'altra parte
            let mut lato = 0.0;
            if let Some(g) = &m.giocatore {
                let r = DVec2::new(q.p.x - g.p.x, q.p.z - g.p.z);
                let d = DVec2::new(-g.angolo.sin(), -g.angolo.cos());
                let (avanti, fianco) = (r.dot(d), r.perp_dot(d));
                let pericolo = g.velocita.abs() > 0.8
                    && avanti > -1.5
                    && avanti < 3.0 + g.velocita.abs() * 1.6
                    && fianco.abs() < 1.6;
                if pericolo || r.length() < 1.3 {
                    voluta = 0.0;
                    // dalla parte dove si è già, lontano dalla linea della moto
                    let via = if r.length() < 0.05 {
                        DVec2::new(-d.y, d.x)
                    } else {
                        (r - d * avanti).normalize_or(DVec2::new(-d.y, d.x))
                    };
                    let t = linea.punto(q.s + 0.5) - linea.punto(q.s - 0.5);
                    let destra = DVec2::new(-t.z, t.x).normalize_or(DVec2::X);
                    lato = via.dot(destra).signum() * 1.15;
                }
            }
            // ci si gira attorno senza venirsi addosso
            let t = linea.punto(q.s + 0.5) - linea.punto(q.s - 0.5);
            let avanti = DVec3::new(t.x, 0.0, t.z).normalize_or(DVec3::X) * q.verso;
            if lato == 0.0
                && posti.iter().any(|(id, p)| {
                    let r = *p - q.p;
                    *id != q.id && r.length() < 2.4 && r.dot(avanti) > 0.0
                })
            {
                lato = 0.38 * q.verso;
            }
            q.velocita += (voluta - q.velocita).clamp(-3.0 * dt, 1.8 * dt);
            let rapido = if lato.abs() > 1.0 { 3.2 } else { 0.7 };
            q.lato += (lato - q.lato).clamp(-rapido * dt, rapido * dt);
            let fatti = q.velocita * dt;
            q.s += q.verso * fatti;
            // mezzo ciclo ogni passo di circa 0,72 m
            q.fase = (q.fase + fatti / (1.44 * q.alta)).fract();
            if q.s <= 0.0 || q.s >= lunga {
                q.s = q.s.clamp(0.0, lunga);
                // si continua su un sentiero che comincia qui, se no ci si gira
                let qui = linea.punto(q.s);
                let altro = tutti
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != q.sentiero)
                    .find_map(|(i, o)| {
                        let l = o.linea.lunga();
                        if o.linea.punti[0].distance(qui) < 2.6 {
                            Some((i, 0.0, 1.0))
                        } else if o.linea.punto(l).distance(qui) < 2.6 {
                            Some((i, l, -1.0))
                        } else {
                            None
                        }
                    });
                match altro {
                    Some((i, s, v)) => (q.sentiero, q.s, q.verso) = (i, s, v),
                    None => {
                        q.verso = -q.verso;
                        q.pausa = f64::from(self.caso.tra(0.5, 6.0));
                    }
                }
            }
            let linea = &tutti[q.sentiero].linea;
            let base = linea.punto(q.s);
            let t = linea.punto(q.s + 0.6) - linea.punto(q.s - 0.6);
            let destra = DVec3::new(-t.z, 0.0, t.x).normalize_or(DVec3::X);
            let voluto = base + destra * q.lato;
            // passando da un sentiero all'altro si cammina, non si salta
            let salto = voluto - q.p;
            let massimo = (q.passo * 1.6).max(rapido) * dt + 0.002;
            q.p = if salto.length() > 6.0 || salto.length() < massimo {
                voluto
            } else {
                q.p + salto * (massimo / salto.length())
            };
            let a = angolo(t * q.verso);
            let gira = (a - q.angolo + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            q.angolo += gira.clamp(-4.5 * dt, 4.5 * dt);
        }
    }
}
