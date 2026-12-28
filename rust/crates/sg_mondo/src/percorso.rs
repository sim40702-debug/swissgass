//! Strade da seguire: il cammino più breve sulla rete tra due punti, e un pilota automatico che lo percorre con gli
//! stessi comandi di chi gioca. Serve a benchmark, prove in movimento e guide lunghe.

use crate::magazzino::Magazzino;
use bevy::math::{DVec2, DVec3};
use sg_dati::formato::{Strada, TipoStrada};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

type Nodo = (i64, i64, i64);

fn nodo(p: [f64; 3]) -> Nodo {
    // le strade che si incontrano hanno lo stesso punto; la quota tiene separati i cavalcavia
    (
        (p[0] * 5.0).round() as i64,
        (p[1] / 1.5).round() as i64,
        (p[2] * 5.0).round() as i64,
    )
}

/// Grafo delle strade carrozzabili. Ogni pezzo di strada viene dalla regione che ne possiede il punto di mezzo.
#[derive(Default)]
pub struct Grafo {
    punti: Vec<DVec3>,
    archi: Vec<Vec<(u32, f32, f32)>>,
    indice: HashMap<Nodo, u32>,
}

fn carrozzabile(s: &Strada) -> bool {
    !matches!(s.tipo, TipoStrada::Pedonale | TipoStrada::Pontile) && !s.riempimento
}

/// Preferenza: le strade grandi si percorrono volentieri, i vicoli meno.
fn costo(s: &Strada) -> f32 {
    match s.tipo {
        TipoStrada::Residenziale | TipoStrada::NonClassificata => 1.25,
        TipoStrada::ZonaIncontro => 2.0,
        _ if s.larghezza < 4.0 => 1.5,
        _ => 1.0,
    }
}

impl Grafo {
    /// Le strade delle regioni caricate adesso.
    pub fn nuovo(mag: &Magazzino) -> Self {
        let mut g = Self::default();
        for r in mag.regioni().iter() {
            g.aggiungi(mag, r.numero, &r.regione.strade);
        }
        g
    }

    /// Le strade di tutte le regioni sul disco, lette una alla volta e non tenute. Dura qualche decimo di secondo per
    /// regione: non si chiama mentre si guida.
    pub fn completo(mag: &Magazzino) -> Self {
        let mut g = Self::default();
        for i in 0..mag.scaffali().len() {
            if let Some(r) = mag.di_passaggio(i) {
                g.aggiungi(mag, i, &r.strade);
            }
        }
        g
    }

    fn aggiungi(&mut self, mag: &Magazzino, numero: usize, strade: &[Strada]) {
        for s in strade.iter().filter(|s| carrozzabile(s)) {
            let c = costo(s);
            for w in s.punti.windows(2) {
                if !mag.e_di(numero, (w[0][0] + w[1][0]) / 2.0, (w[0][2] + w[1][2]) / 2.0) {
                    continue;
                }
                let (a, n) = (self.metti(w[0]), self.metti(w[1]));
                if a == n {
                    continue;
                }
                let l = self.punti[a as usize].distance(self.punti[n as usize]) as f32;
                if s.senso_unico >= 0 {
                    self.archi[a as usize].push((n, l * c, s.larghezza));
                }
                if s.senso_unico <= 0 {
                    self.archi[n as usize].push((a, l * c, s.larghezza));
                }
            }
        }
    }

    /// Il nodo di un punto. Due regioni scrivono lo stesso punto con differenze minime, che in una griglia possono cadere in
    /// due caselle: si guarda anche in quelle attorno.
    fn metti(&mut self, p: [f64; 3]) -> u32 {
        let k = nodo(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(i) = self.indice.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                        let q = self.punti[*i as usize];
                        if (q.x - p[0]).hypot(q.z - p[2]) < 0.12 && (q.y - p[1]).abs() < 0.75 {
                            return *i;
                        }
                    }
                }
            }
        }
        let i = self.punti.len() as u32;
        self.punti.push(DVec3::from(p));
        self.archi.push(Vec::new());
        self.indice.insert(k, i);
        i
    }

    fn vicino(&self, p: DVec2) -> Option<u32> {
        (0..self.punti.len() as u32)
            .filter(|i| !self.archi[*i as usize].is_empty())
            .min_by(|a, b| {
                let d = |i: u32| {
                    DVec2::new(self.punti[i as usize].x, self.punti[i as usize].z)
                        .distance_squared(p)
                };
                d(*a).total_cmp(&d(*b))
            })
    }

    /// A* tra due punti del mondo.
    pub fn cammino(&self, da: DVec2, a: DVec2) -> Option<Vec<DVec3>> {
        let (s, t) = (self.vicino(da)?, self.vicino(a)?);
        let meta = self.punti[t as usize];
        let stima = |i: u32| self.punti[i as usize].distance(meta) as f32;
        let mut dist: HashMap<u32, (f32, u32)> = HashMap::from([(s, (0.0, s))]);
        let mut coda = BinaryHeap::from([(Reverse((stima(s) * 100.0) as u64), s)]);
        while let Some((Reverse(f), n)) = coda.pop() {
            if n == t {
                let mut v = vec![self.punti[t as usize]];
                let mut q = t;
                while q != s {
                    q = dist[&q].1;
                    v.push(self.punti[q as usize]);
                }
                v.reverse();
                return Some(v);
            }
            let d = dist[&n].0;
            if f as f32 > (d + stima(n)) * 100.0 + 200.0 {
                continue;
            }
            for (m, l, _) in &self.archi[n as usize] {
                let nuova = d + l;
                if dist.get(m).is_none_or(|v| nuova < v.0) {
                    dist.insert(*m, (nuova, n));
                    coda.push((Reverse(((nuova + stima(*m)) * 100.0) as u64), *m));
                }
            }
        }
        None
    }

    /// Un giro per più tappe.
    pub fn giro(&self, tappe: &[[f64; 2]]) -> Vec<DVec3> {
        let mut v: Vec<DVec3> = Vec::new();
        for c in tappe.windows(2) {
            if let Some(t) = self.cammino(DVec2::from(c[0]), DVec2::from(c[1])) {
                let salta = usize::from(!v.is_empty());
                v.extend(t.into_iter().skip(salta));
            }
        }
        v
    }
}

/// Guida lungo una linea come farebbe una persona prudente: guarda avanti, rallenta prima delle curve.
#[derive(Clone, Debug, Default)]
pub struct PilotaAutomatico {
    punti: Vec<DVec3>,
    lunghezze: Vec<f64>,
    /// Metri fatti lungo il percorso.
    pub fatti: f64,
    /// Velocità massima, m/s.
    pub massima: f64,
    /// Quanto si tiene a destra del centro della strada, m.
    pub destra: f64,
}

/// Comandi scelti, da -1 a 1 (sterzo) e da 0 a 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct ComandiAutomatici {
    pub gas: f64,
    pub freno: f64,
    pub sterzo: f64,
}

impl PilotaAutomatico {
    pub fn nuovo(punti: Vec<DVec3>, massima: f64) -> Self {
        // punti ogni metro e mezzo e angoli arrotondati: un incrocio a novanta gradi non si fa in un punto solo
        let mut fitti: Vec<DVec3> = Vec::new();
        for c in punti.windows(2) {
            let n = (c[0].distance(c[1]) / 1.5).ceil().max(1.0) as usize;
            fitti.extend((0..n).map(|k| c[0].lerp(c[1], k as f64 / n as f64)));
        }
        fitti.extend(punti.last());
        for _ in 0..12 {
            for i in 1..fitti.len().saturating_sub(1) {
                fitti[i] = fitti[i] * 0.5 + (fitti[i - 1] + fitti[i + 1]) * 0.25;
            }
        }
        let mut l = 0.0;
        let mut lunghezze = Vec::with_capacity(fitti.len());
        for i in 0..fitti.len() {
            if i > 0 {
                l += fitti[i].distance(fitti[i - 1]);
            }
            lunghezze.push(l);
        }
        Self {
            punti: fitti,
            lunghezze,
            fatti: 0.0,
            massima,
            destra: 0.5,
        }
    }

    pub fn lunghezza(&self) -> f64 {
        self.lunghezze.last().copied().unwrap_or(0.0)
    }
    pub fn finito(&self) -> bool {
        self.fatti >= self.lunghezza() - 12.0
    }

    /// Punto del percorso a `s` metri dall'inizio.
    pub fn punto(&self, s: f64) -> DVec3 {
        let i = self.lunghezze.partition_point(|l| *l <= s);
        if i == 0 || self.punti.is_empty() {
            return self.punti.first().copied().unwrap_or_default();
        }
        if i >= self.punti.len() {
            return self.punti[self.punti.len() - 1];
        }
        let (a, b) = (self.lunghezze[i - 1], self.lunghezze[i]);
        self.punti[i - 1].lerp(self.punti[i], (s - a) / (b - a).max(1e-6))
    }

    pub fn direzione(&self, s: f64) -> DVec2 {
        let d = self.punto(s + 3.0) - self.punto(s);
        DVec2::new(d.x, d.z).normalize_or(DVec2::X)
    }

    /// `angolo`: 0 = nord, come nella fisica.
    pub fn guida(&mut self, p: DVec3, angolo: f64, velocita: f64) -> ComandiAutomatici {
        // dove siamo: si cerca solo poco avanti, così un percorso che si incrocia non fa saltare
        let mut migliore = (f64::MAX, self.fatti);
        let mut s = (self.fatti - 6.0).max(0.0);
        while s < self.fatti + 30.0 {
            let q = self.punto(s);
            let d = (q.x - p.x).hypot(q.z - p.z);
            if d < migliore.0 {
                migliore = (d, s);
            }
            s += 1.0;
        }
        self.fatti = migliore.1.max(self.fatti);
        let avanti = 2.6 + velocita * 0.42;
        // un po' a destra, come si deve
        let dir = self.direzione(self.fatti + avanti);
        let q = self.punto(self.fatti + avanti) + DVec3::new(-dir.y, 0.0, dir.x) * self.destra;
        let voluto = (-(q.x - p.x)).atan2(-(q.z - p.z));
        let mut errore = voluto - angolo;
        errore = (errore + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        // velocità sicura: la curva più stretta entro lo spazio di frenata
        let mut sicura = self.massima;
        let mut k = 3.0;
        while k < 12.0 + velocita * velocita / 7.0 {
            let (a, b) = (
                self.direzione(self.fatti + k - 3.0),
                self.direzione(self.fatti + k + 3.0),
            );
            let curva = a.angle_to(b).abs() / 6.0;
            let v = (3.4 / curva.max(1e-4)).sqrt();
            sicura = sicura.min((v * v + 2.0 * 4.5 * (k - 3.0).max(0.0)).sqrt());
            k += 3.0;
        }
        let resta = self.lunghezza() - self.fatti;
        sicura = sicura.min((2.0 * 4.0 * resta.max(0.0)).sqrt());
        if errore.abs() > 0.6 {
            sicura = sicura.min(6.0);
        }
        let dv = sicura - velocita;
        ComandiAutomatici {
            gas: (dv * 0.35).clamp(0.0, 0.8),
            freno: (-dv * 0.25 - 0.05).clamp(0.0, 0.7),
            // angolo positivo = sinistra, sterzo positivo = destra
            sterzo: (-errore * 2.8).clamp(-1.0, 1.0),
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn segue_una_curva() {
        let punti = vec![
            DVec3::ZERO,
            DVec3::new(0.0, 0.0, -100.0),
            DVec3::new(100.0, 0.0, -100.0),
        ];
        let mut a = PilotaAutomatico::nuovo(punti, 15.0);
        let (mut p, mut ang, mut v) = (DVec3::ZERO, 0.0f64, 0.0f64);
        let dt = 1.0 / 60.0;
        for _ in 0..60 * 60 {
            let c = a.guida(p, ang, v);
            v += (c.gas * 5.0 - c.freno * 8.0) * dt;
            v = v.max(0.0);
            ang -= c.sterzo * (6.0 / v.max(4.0)).min(1.2) * dt;
            p += DVec3::new(-ang.sin(), 0.0, -ang.cos()) * v * dt;
            if a.finito() {
                break;
            }
        }
        assert!(a.finito(), "fermo a {} di {}", a.fatti, a.lunghezza());
        assert!(p.distance(DVec3::new(100.0, 0.0, -100.0)) < 20.0, "{p}");
    }
}
