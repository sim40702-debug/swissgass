//! Dove stanno gli oggetti: quelli dei dati (panchine, cestini, fontane, segnali veri) e quelli messi con giudizio lungo
//! le strade abitate. Stessi dati, stessi oggetti. Regole ferme: mai in carreggiata, mai dentro o contro un muro, mai uno
//! sull'altro, mai su un albero, sul marciapiede sempre sul lato strada (le porte restano libere).

use super::{Modello, Oggetto, semafori, verso};
use crate::caso::Caso;
use crate::lampioni::Lampione;
use crate::rete::{Rete, sul_segmento, veloce};
use crate::strade::{ALTO_CORDOLO, Attorno, Campione, campiona_a, marciapiede_qui, verso_incrocio};
use glam::{DVec2, DVec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Strada, TipoStrada};
use std::collections::HashMap;

/// Tutto ciò che serve per scegliere un posto.
pub struct Luogo<'a> {
    pub rete: &'a Rete,
    pub id: IdTassello,
    pub att: &'a Attorno<'a>,
    pub alberi: &'a [DVec2],
    pub lampioni: &'a [Lampione],
    /// Lati degli edifici del tassello (a, b), con il fuori a destra andando da a verso b… vedi [`facciate`].
    pub facciate: &'a [(DVec2, DVec2)],
}

/// I lati di un contorno, girati in modo che il fuori stia dalla parte di `(-dz, dx)`.
pub fn facciate(contorno: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    let n = contorno.len();
    let area: f64 = (0..n)
        .map(|i| contorno[i].perp_dot(contorno[(i + 1) % n]))
        .sum();
    (0..n).map(move |i| {
        let (a, b) = (contorno[i], contorno[(i + 1) % n]);
        // con area positiva in (x, z) il dentro sta dalla parte di (-dz, dx)
        if area > 0.0 { (b, a) } else { (a, b) }
    })
}

/// Colori delle bici, degli ombrelloni e delle auto (sRGB).
const BICI: [u32; 7] = [
    0xa33a2c, 0x2f5f9a, 0x1c1d1f, 0x3f7f55, 0xc9c9c9, 0xd8d2c0, 0x6a3f7a,
];
const OMBRELLONI: [u32; 5] = [0xe9e2d0, 0xb0302a, 0x2f5d4a, 0xd8b66a, 0x2c4a7a];
pub const AUTO: [u32; 7] = [
    0xd9dadb, 0x1b1d20, 0x8d9195, 0x9c1c20, 0x24406e, 0x4d5257, 0xe9e9e6,
];

struct Posatore<'a> {
    l: &'a Luogo<'a>,
    v: Vec<Oggetto>,
    occupati: HashMap<(i32, i32), Vec<(DVec2, f64)>>,
    pedonali: Vec<(DVec3, DVec3, f64)>,
}

/// Quanto può stare vicino a una strada e a un muro.
#[derive(Clone, Copy)]
struct Spazio {
    raggio: f64,
    /// Distanza minima dal bordo dell'asfalto.
    strada: f64,
    muro: f64,
}

fn casella(p: DVec2) -> (i32, i32) {
    ((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32)
}

impl<'a> Posatore<'a> {
    fn nuovo(l: &'a Luogo<'a>) -> Self {
        let mut p = Self {
            l,
            v: Vec::new(),
            occupati: HashMap::new(),
            pedonali: Vec::new(),
        };
        for a in l.alberi {
            p.occupa(*a, 0.55);
        }
        for a in l.lampioni {
            p.occupa(DVec2::new(a.piede.x, a.piede.z), 0.3);
        }
        let (ax, az) = l.id.angolo();
        for s in &l.rete.regione.pedonali {
            for (i, k) in s.punti.windows(2).enumerate() {
                let (a, b) = (DVec3::from(k[0]), DVec3::from(k[1]));
                let m = (a + b) * 0.5;
                if (m.x - ax - 250.0).abs() < 300.0 && (m.z - az - 250.0).abs() < 300.0 {
                    p.pedonali.push((a, b, f64::from(s.larghezza_in(i)) / 2.0));
                }
            }
        }
        p
    }
    fn occupa(&mut self, p: DVec2, r: f64) {
        self.occupati.entry(casella(p)).or_default().push((p, r));
    }
    fn mio(&self, p: DVec2) -> bool {
        IdTassello::che_contiene(p.x, p.y) == self.l.id
    }
    /// Distanza dal bordo della carreggiata più vicina (negativa = sopra), a quella quota.
    fn dalla_strada(&self, p: DVec2, y: f64) -> f64 {
        let r = self.l.rete;
        let mut m = f64::MAX;
        r.vicini(p.x, p.y, |s, i| {
            let st = &r.regione.strade[s as usize];
            if st.galleria {
                return;
            }
            let (a, b) = r.segmento(s, i);
            let (t, d) = sul_segmento(p, a, b);
            if (a.y + (b.y - a.y) * t - y).abs() < 3.0 {
                m = m.min(d - f64::from(st.larghezza_in(i as usize)) / 2.0);
            }
        });
        // la curva dei raccordi agli incroci è asfalto anche lei
        if let Some(k) = r
            .raccordi_per_tassello
            .get(&IdTassello::che_contiene(p.x, p.y))
        {
            for k in k {
                let q = &r.raccordi[*k as usize];
                let o = q.centro;
                let v = DVec2::new(q.angolo.x, q.angolo.z);
                if v.distance(p) < v.distance(o)
                    && o.distance(p) > q.raggio
                    && v.distance(p) < q.raggio * 2.0
                {
                    let (t1, t2) = (DVec2::new(q.t1.x, q.t1.z), DVec2::new(q.t2.x, q.t2.z));
                    // dentro il triangolo tra l'angolo e le tangenze
                    let s = |a: DVec2, b: DVec2, c: DVec2| (b - a).perp_dot(c - a);
                    let (d1, d2, d3) = (s(v, t1, p), s(t1, t2, p), s(t2, v, p));
                    if (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0)
                        || (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0)
                    {
                        m = m.min(q.raggio - o.distance(p));
                    }
                }
            }
        }
        m
    }
    /// Su che cosa poggia un oggetto: piazza, via pedonale, marciapiede, terreno.
    fn quota(&self, p: DVec2) -> f64 {
        let t = (self.l.att.terreno)(p.x, p.y);
        if let Some(y) = self.l.rete.quota_piazza(p.x, p.y, t) {
            return y;
        }
        let mut via: Option<(f64, f64)> = None;
        for (a, b, m) in &self.pedonali {
            let (k, d) = sul_segmento(p, *a, *b);
            if d < *m && via.is_none_or(|v| d < v.0) {
                via = Some((d, a.y + (b.y - a.y) * k));
            }
        }
        if let Some(v) = via {
            return v.1;
        }
        if let Some((s, i, k, d)) = self.l.rete.piu_vicina(p.x, p.y, 12.0) {
            let st = &self.l.rete.regione.strade[s as usize];
            let c = &self.l.rete.progressive[s as usize];
            let (a, b) = self.l.rete.segmento(s, i);
            let y = a.y + (b.y - a.y) * k;
            let fuori = d - f64::from(st.larghezza_in(i as usize)) / 2.0;
            let lato = DVec2::new(b.x - a.x, b.z - a.z)
                .perp_dot(p - DVec2::new(a.x, a.z))
                .signum();
            if fuori < 2.4 && !st.ponte {
                let largo = marciapiede_qui(
                    self.l.rete,
                    self.l.id,
                    self.l.att,
                    s,
                    c[i as usize] + (c[i as usize + 1] - c[i as usize]) * k,
                    lato,
                );
                if fuori < largo {
                    return y + ALTO_CORDOLO + fuori.max(0.0) * 0.012;
                }
                return t.max(y - 0.35);
            }
        }
        t
    }
    fn libero(&self, p: DVec2, y: f64, s: Spazio) -> bool {
        if self.dalla_strada(p, y) < s.raggio + s.strada {
            return false;
        }
        if y < self.l.rete.regione.livello_lago + 0.25 {
            return false;
        }
        let (cx, cz) = casella(p);
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                if self
                    .occupati
                    .get(&(x, z))
                    .is_some_and(|v| v.iter().any(|(q, r)| q.distance(p) < r + s.raggio))
                {
                    return false;
                }
            }
        }
        let r = s.raggio + s.muro;
        let muro = |q: DVec2| (self.l.att.edificio)(q.x, q.y, y + 1.0);
        !muro(p)
            && (0..8).all(|k| {
                let a = f64::from(k) * std::f64::consts::PI / 4.0;
                !muro(p + DVec2::new(a.cos(), a.sin()) * r)
            })
    }
    /// Posa l'oggetto se il posto va bene.
    fn prova(&mut self, m: Modello, p: DVec2, angolo: f32, strada: f64, muro: f64) -> bool {
        self.prova_tinto(m, p, angolo, strada, muro, 0xffffff)
    }
    fn prova_tinto(
        &mut self,
        m: Modello,
        p: DVec2,
        angolo: f32,
        strada: f64,
        muro: f64,
        tinta: u32,
    ) -> bool {
        if !self.mio(p) {
            return false;
        }
        let y = self.quota(p);
        if !self.libero(
            p,
            y,
            Spazio {
                raggio: m.ingombro(),
                strada,
                muro,
            },
        ) {
            return false;
        }
        self.metti(Oggetto::nuovo(m, DVec3::new(p.x, y, p.y), angolo).tinto(tinta));
        true
    }
    fn metti(&mut self, o: Oggetto) {
        self.occupa(DVec2::new(o.p.x, o.p.z), o.modello.ingombro());
        self.v.push(o);
    }

    /// Segnale a destra di chi va nel verso `v` della strada, davanti ai suoi occhi.
    fn segnale(&mut self, m: Modello, strada: u32, c: &Campione, v: f64) -> bool {
        let l = self.l;
        let largo = marciapiede_qui(l.rete, l.id, l.att, strada, c.s, v);
        let d = DVec2::new(c.lato.y, -c.lato.x) * v;
        for fuori in if largo > 1.2 {
            [0.42, 1.55]
        } else if largo > 0.0 {
            [0.42, 0.7]
        } else {
            [0.75, 1.2]
        } {
            if self.prova(m, c.a(v * (c.mezza + fuori)), verso(-d.x, -d.y), 0.05, 0.05) {
                return true;
            }
        }
        false
    }
}

fn guida(s: &Strada) -> bool {
    !s.galleria
        && !s.riempimento
        && !s.sotto_piazza
        && !s.sterrata
        && !matches!(s.tipo, TipoStrada::Pedonale | TipoStrada::Pontile)
}
fn grande(s: &Strada) -> bool {
    matches!(
        s.tipo,
        TipoStrada::Principale | TipoStrada::Secondaria | TipoStrada::Terziaria
    )
}
/// Quanto un verso (d) punta verso un luogo: -1 a sinistra, 0 dritto, 1 a destra, `None` = indietro.
fn mano(d: DVec2, verso_dove: DVec2) -> Option<i8> {
    let v = verso_dove.normalize_or(d);
    let (lungo, lato) = (d.dot(v), DVec2::new(-d.y, d.x).dot(v));
    if lungo > 0.80 {
        Some(0)
    } else if lungo > -0.45 {
        Some(if lato > 0.0 { 1 } else { -1 })
    } else {
        None
    }
}

/// Tutti gli oggetti di un tassello.
pub fn oggetti(l: &Luogo) -> Vec<Oggetto> {
    let mut p = Posatore::nuovo(l);
    let rete = l.rete;
    let reg = &rete.regione;
    // --- quelli veri, dai dati ---
    let (ax, az) = l.id.angolo();
    let vicino = |q: DVec2, m: f64| {
        q.x > ax - m && q.x < ax + 500.0 + m && q.y > az - m && q.y < az + 500.0 + m
    };
    let semafori = semafori::posti(rete, Some(l.id));
    for s in &semafori {
        let c = &s.linea;
        let d = DVec2::new(c.lato.y, -c.lato.x) * s.verso;
        let largo = marciapiede_qui(rete, l.id, l.att, s.strada, c.s, s.verso);
        let modello = match (c.mezza > 4.4, s.pedoni) {
            (true, true) => Modello::SemaforoBraccioPedoni,
            (true, false) => Modello::SemaforoBraccio,
            (false, true) => Modello::SemaforoPedoni,
            _ => Modello::Semaforo,
        };
        for fuori in if largo > 0.0 {
            [0.45, 0.8, 1.3]
        } else {
            [0.7, 0.42, 1.2]
        } {
            // un passo dopo la riga d'arresto
            // (tra strada e casa può esserci pochissimo: basta il palo)
            let q = c.a(s.verso * (c.mezza + fuori)) + d * 0.6;
            let prima = p.v.len();
            if p.prova(modello, q, verso(-d.x, -d.y), 0.05, -0.2) {
                p.v[prima].fase = s.fase;
                break;
            }
        }
    }
    let regolato = |q: DVec2| {
        reg.arredo
            .semafori
            .iter()
            .any(|s| DVec2::from(*s).distance(q) < 22.0)
    };
    for (lista, m) in [
        (&reg.arredo.stop, Modello::Stop),
        (&reg.arredo.precedenze, Modello::Cedere),
    ] {
        for q in lista.iter().filter(|q| vicino(DVec2::from(**q), 20.0)) {
            if let Some((s, c, v)) = verso_incrocio(rete, *q) {
                p.segnale(m, s, &c, v);
            }
        }
    }
    let panchina = |seme: DVec2| {
        if (seme.x * 0.013).sin() > 0.35 {
            Modello::PanchinaRossa
        } else {
            Modello::Panchina
        }
    };
    for q in &reg.arredo.panchine {
        let c = DVec2::new(q[0], q[1]);
        if vicino(c, 0.0) {
            p.prova(
                panchina((c / 120.0).floor() * 120.0),
                c,
                (q[2].to_radians() + std::f64::consts::PI) as f32,
                -0.5,
                -0.6,
            );
        }
    }
    for q in &reg.arredo.fontane {
        let c = DVec2::new(q[0], q[1]);
        let nella_stazione = reg.stazione.as_ref().is_some_and(|s| {
            s.fontanelle
                .iter()
                .any(|f| DVec2::from(*f).distance(c) < 1.0)
        });
        if vicino(c, 0.0) && !nella_stazione {
            // la fontana grande solo dove c'è davvero spazio
            let y = p.quota(c);
            let a = q[2] == 1.0
                && p.libero(
                    c,
                    y,
                    Spazio {
                        raggio: 3.2,
                        strada: 0.5,
                        muro: 0.5,
                    },
                );
            let m = if a {
                Modello::FontanaGrande
            } else {
                Modello::Fontana
            };
            let giro = Caso::da_posto((c.x * 10.0) as i64, (c.y * 10.0) as i64, 3)
                .tra(0.0, std::f32::consts::TAU);
            p.prova(m, c, giro, 0.1, -0.5);
        }
    }
    for q in &reg.arredo.cestini {
        let c = DVec2::new(q[0], q[1]);
        if vicino(c, 0.0) {
            p.prova(Modello::Cestino, c, 0.0, 0.0, 0.0);
        }
    }
    for q in &reg.arredo.dissuasori {
        let c = DVec2::new(q[0], q[1]);
        if vicino(c, 0.0) {
            p.prova(Modello::Dissuasore, c, 0.0, 0.0, -0.2);
        }
    }
    // --- passaggi pedonali: il segnale nei due sensi e i paletti che tengono libero l'angolo ---
    for q in &reg.arredo.strisce {
        let c = DVec2::from(*q);
        if !vicino(c, 12.0) {
            continue;
        }
        let Some((s, i, t, _)) = rete.piu_vicina(c.x, c.y, 8.0) else {
            continue;
        };
        let st = &reg.strade[s as usize];
        if !guida(st) || st.larghezza < 5.0 {
            continue;
        }
        let cum = &rete.progressive[s as usize];
        let qui = cum[i as usize] + (cum[i as usize + 1] - cum[i as usize]) * t;
        let tot = cum[cum.len() - 1];
        for v in [1.0, -1.0] {
            let k = qui - v * 2.9;
            if (st.senso_unico != 0 && f64::from(st.senso_unico) != v) || k < 0.5 || k > tot - 0.5 {
                continue;
            }
            if !regolato(c) {
                p.segnale(Modello::Pedoni, s, &campiona_a(st, cum, k), v);
            }
        }
        if (l.att.urbano)(c.x, c.y) > 0.2 {
            for (v, k) in [
                (1.0, -3.6),
                (1.0, -4.9),
                (1.0, 3.6),
                (1.0, 4.9),
                (-1.0, -3.6),
                (-1.0, -4.9),
                (-1.0, 3.6),
                (-1.0, 4.9),
            ] {
                let d = qui + k;
                if d > 0.5 && d < tot - 0.5 && marciapiede_qui(rete, l.id, l.att, s, d, v) > 1.2 {
                    let g = campiona_a(st, cum, d);
                    p.prova(Modello::Paletto, g.a(v * (g.mezza + 0.32)), 0.0, 0.05, 0.5);
                }
            }
        }
    }
    strade(&mut p);
    lungo(&mut p);
    bar(&mut p);
    parchi(&mut p);
    p.v
}

/// Segnali che nascono dalla rete: rotonde, sensi unici, zone 30, ingressi dei paesi, vicoli ciechi, gallerie, frecce.
fn strade(p: &mut Posatore) {
    let l = p.l;
    let rete = l.rete;
    let reg = &rete.regione;
    let (ax, az) = l.id.angolo();
    let dentro = |q: &[f64; 3], m: f64| {
        q[0] > ax - m && q[0] < ax + 500.0 + m && q[2] > az - m && q[2] < az + 500.0 + m
    };
    let anelli: Vec<&Strada> = reg
        .strade
        .iter()
        .filter(|s| s.rotonda && s.punti.iter().any(|q| dentro(q, 60.0)))
        .collect();
    // i paesi con l'ingresso (distanza dal centro) che può cadere in questo tassello
    let paesi: Vec<(usize, f64)> = reg
        .localita
        .iter()
        .enumerate()
        .filter_map(|(i, q)| {
            let entrata = match q.tipo.as_str() {
                "city" => 650.0,
                "town" => 500.0,
                "village" => 380.0,
                _ => return None,
            };
            dentro(&[q.x, 0.0, q.z], entrata + 5.0).then_some((i, entrata))
        })
        .collect();
    let mut viste: Vec<(DVec2, u8)> = Vec::new();
    for (si, s) in reg.strade.iter().enumerate() {
        if !guida(s) || veloce(s) || s.punti.len() < 2 || !s.punti.iter().any(|q| dentro(q, 40.0)) {
            continue;
        }
        let i = si as u32;
        let cum = &rete.progressive[si];
        let tot = cum[cum.len() - 1];
        let n = s.punti.len();
        if tot < 12.0 {
            continue;
        }
        let capo = |fine: bool| if fine { s.punti[n - 1] } else { s.punti[0] };
        let arretrato = |fine: bool, m: f64| campiona_a(s, cum, if fine { tot - m } else { m });
        let nodo = |q: [f64; 3]| {
            reg.incroci
                .iter()
                .find(|k| (k.centro[0] - q[0]).hypot(k.centro[2] - q[2]) < 1.0)
        };
        let raro = |q: DVec2, tipo: u8, m: f64, viste: &mut Vec<(DVec2, u8)>| {
            let si = !viste.iter().any(|v| v.1 == tipo && v.0.distance(q) < m);
            if si {
                viste.push((q, tipo));
            }
            si
        };
        // rotonde
        if !s.rotonda && !s.ponte {
            for fine in [false, true] {
                let e = DVec3::from(capo(fine));
                let tocca = anelli
                    .iter()
                    .any(|a| a.punti.iter().any(|q| (q[0] - e.x).hypot(q[2] - e.z) < 3.0));
                let entra = s.senso_unico == 0 || (s.senso_unico == 1) == fine;
                if tocca && entra && tot > 18.0 {
                    p.segnale(
                        Modello::CedereRotonda,
                        i,
                        &arretrato(fine, 9.0),
                        if fine { 1.0 } else { -1.0 },
                    );
                }
            }
        }
        // sensi unici: freccia all'inizio, divieto in fondo per chi entrerebbe contromano
        if s.senso_unico != 0 && !s.rotonda && tot > 24.0 {
            let v = f64::from(s.senso_unico);
            let (inizio, fine) = (v < 0.0, v > 0.0);
            if nodo(capo(inizio)).is_some_and(|k| k.bracci.len() >= 3) {
                p.segnale(Modello::SensoUnico, i, &arretrato(inizio, 7.5), v);
            }
            if nodo(capo(fine)).is_some_and(|k| k.bracci.len() >= 3) {
                p.segnale(Modello::DivietoAccesso, i, &arretrato(fine, 7.0), -v);
            }
        }
        // vicoli ciechi
        if s.tipo == TipoStrada::Residenziale && s.senso_unico == 0 && tot > 35.0 {
            for fine in [false, true] {
                let altro = capo(!fine);
                let cieco = nodo(altro).is_none()
                    && !reg.strade.iter().enumerate().any(|(j, o)| {
                        j != si
                            && [o.punti[0], o.punti[o.punti.len() - 1]]
                                .iter()
                                .any(|q| (q[0] - altro[0]).hypot(q[2] - altro[2]) < 2.0)
                    });
                if cieco && nodo(capo(fine)).is_some() {
                    p.segnale(
                        Modello::SenzaUscita,
                        i,
                        &arretrato(fine, 9.0),
                        if fine { -1.0 } else { 1.0 },
                    );
                }
            }
        }
        // zone 30
        if s.tipo == TipoStrada::Residenziale
            && s.larghezza >= 4.0
            && !s.ponte
            && s.senso_unico >= 0
        {
            let c = arretrato(false, 11.0f64.min(tot / 3.0));
            let q = DVec2::new(c.p.x, c.p.z);
            let (d, genere) = reg.urbano.qui(q.x, q.y);
            let cella = Caso::da_posto(
                (q.x / 120.0).round() as i64,
                (q.y / 120.0).round() as i64,
                30,
            )
            .uno();
            if d > 0.1 && genere != 4 && cella < 0.6 && raro(q, 30, 110.0, &mut viste) {
                p.segnale(Modello::Zona30, i, &c, 1.0);
            }
        }
        // ingressi dei paesi
        if (grande(s) || s.tipo == TipoStrada::Semiautostrada) && s.larghezza >= 5.5 && !s.ponte {
            for (quale, entrata) in &paesi {
                let loc = &reg.localita[*quale];
                let d = |k: usize| (s.punti[k][0] - loc.x).hypot(s.punti[k][2] - loc.z);
                for k in 0..n - 1 {
                    let (a, b) = (d(k), d(k + 1));
                    if (a - entrata) * (b - entrata) >= 0.0 {
                        continue;
                    }
                    let c = campiona_a(
                        s,
                        cum,
                        cum[k] + (cum[k + 1] - cum[k]) * (entrata - a) / (b - a),
                    );
                    let v = if b < a { 1.0 } else { -1.0 };
                    let q = DVec2::new(c.p.x, c.p.z);
                    if !raro(q, 50, 80.0, &mut viste)
                        || (s.senso_unico != 0 && f64::from(s.senso_unico) != v)
                    {
                        continue;
                    }
                    if p.segnale(Modello::Paese, i, &c, v)
                        && let Some(o) = p.v.last_mut()
                    {
                        o.tinta = *quale as u32;
                    }
                    let dopo = c.s + v * 22.0;
                    if dopo > 1.0 && dopo < tot - 1.0 {
                        p.segnale(Modello::Principale, i, &campiona_a(s, cum, dopo), v);
                    }
                }
            }
        }
        // prima delle gallerie
        for fine in [false, true] {
            let e = capo(fine);
            let galleria = reg.strade.iter().any(|o| {
                o.galleria
                    && o.volta == 0.0
                    && [o.punti[0], o.punti[o.punti.len() - 1]]
                        .iter()
                        .any(|q| (q[0] - e[0]).hypot(q[2] - e[2]) < 1.5)
            });
            if galleria && tot > 50.0 && (s.senso_unico == 0 || (s.senso_unico == 1) == fine) {
                p.segnale(
                    Modello::SegnaleGalleria,
                    i,
                    &arretrato(fine, 40.0),
                    if fine { 1.0 } else { -1.0 },
                );
            }
        }
        // frecce di direzione prima degli incroci grandi, solo se indicano davvero dalla parte giusta
        if grande(s) && tot > 45.0 {
            for fine in [false, true] {
                let e = capo(fine);
                if s.senso_unico != 0 && (s.senso_unico == 1) != fine {
                    continue;
                }
                let grossi = nodo(e).is_some_and(|k| {
                    k.bracci
                        .iter()
                        .filter(|b| grande(&reg.strade[b.strada as usize]))
                        .count()
                        >= 3
                });
                if !grossi {
                    continue;
                }
                let c = arretrato(fine, 32.0);
                let v = if fine { 1.0 } else { -1.0 };
                let d = DVec2::new(c.lato.y, -c.lato.x) * v;
                let qui = DVec2::new(e[0], e[2]);
                let giusto = |x: f64, z: f64, m: i8| {
                    let w = DVec2::new(x, z) - qui;
                    w.length() > 120.0 && mano(d, w) == Some(m)
                };
                let (bellinzona, ascona, centro, stazione, lago, orselina) = (
                    (17000.0, 3000.0),
                    (-1100.0, 1580.0),
                    (804.0, -18.0),
                    (1236.0, -330.0),
                    (1247.0, 70.0),
                    (786.0, -944.0),
                );
                let scelte = [
                    (
                        Modello::Direzioni2,
                        giusto(bellinzona.0, bellinzona.1, 1)
                            && giusto(stazione.0, stazione.1, 1)
                            && giusto(lago.0, lago.1, -1),
                    ),
                    (
                        Modello::Direzioni1,
                        giusto(ascona.0, ascona.1, 0) && giusto(centro.0, centro.1, -1),
                    ),
                    (
                        Modello::Direzioni3,
                        giusto(orselina.0, orselina.1, 0) && giusto(centro.0, centro.1, -1),
                    ),
                    (Modello::Direzioni0, giusto(bellinzona.0, bellinzona.1, 1)),
                ];
                if let Some((m, _)) = scelte.iter().find(|k| k.1)
                    && raro(DVec2::new(c.p.x, c.p.z), 90, 150.0, &mut viste)
                {
                    p.segnale(*m, i, &c, v);
                }
            }
        }
    }
    // specchi: dove una stradina sbuca tra due muri
    for k in &reg.incroci {
        if !dentro(&k.centro, 0.0) || k.bracci.len() != 3 {
            continue;
        }
        let c = DVec2::new(k.centro[0], k.centro[2]);
        if Caso::da_posto(c.x as i64, c.y as i64, 71).uno() > 0.45
            || reg
                .arredo
                .semafori
                .iter()
                .any(|s| DVec2::from(*s).distance(c) < 30.0)
        {
            continue;
        }
        let dir = |b: &sg_dati::formato::Braccio| {
            let s = &reg.strade[b.strada as usize].punti;
            let j = (i64::from(b.punto) + i64::from(b.verso)).clamp(0, s.len() as i64 - 1) as usize;
            (DVec2::new(s[j][0], s[j][2]) - c).normalize_or(DVec2::X)
        };
        for (j, b) in k.bracci.iter().enumerate() {
            let s = &reg.strade[b.strada as usize];
            let d = dir(b);
            let altri: Vec<_> = k
                .bracci
                .iter()
                .enumerate()
                .filter(|(q, _)| *q != j)
                .map(|q| q.1)
                .collect();
            if s.larghezza > 5.4 || !guida(s) || altri.iter().any(|a| dir(a).dot(d).abs() > 0.5) {
                continue;
            }
            let lato = DVec2::new(-d.y, d.x);
            let fuori = |v: f64| {
                let q = c
                    + d * (f64::from(s.larghezza) / 2.0 + 5.5)
                    + lato * v * (f64::from(s.larghezza) / 2.0 + 2.6);
                (l.att.edificio)(q.x, q.y, k.centro[1] + 1.0)
            };
            if !(fuori(1.0) || fuori(-1.0)) {
                continue;
            }
            let mezza = altri
                .iter()
                .map(|a| f64::from(reg.strade[a.strada as usize].larghezza))
                .fold(0.0, f64::max)
                / 2.0;
            for m in [0.5, 1.0, 1.7] {
                if p.prova(
                    Modello::Specchio,
                    c - d * (mezza + m),
                    verso(d.x, d.y),
                    0.05,
                    0.0,
                ) {
                    break;
                }
            }
        }
    }
}

/// Ciò che si incontra lungo i marciapiedi: posta, idranti, armadietti, cestini, fermate, rastrelliere…
fn lungo(p: &mut Posatore) {
    use Modello as M;
    let l = p.l;
    let rete = l.rete;
    let reg = &rete.regione;
    let vuoto = Vec::new();
    const PASSO: f64 = 9.0;
    for (si, seg) in rete.per_tassello.get(&l.id).unwrap_or(&vuoto) {
        let s = &reg.strade[*si as usize];
        if !guida(s) || s.ponte || veloce(s) || s.larghezza < 3.4 {
            continue;
        }
        let cum = &rete.progressive[*si as usize];
        let (d0, d1) = (cum[*seg as usize], cum[*seg as usize + 1]);
        let tot = cum[cum.len() - 1];
        for k in (d0 / PASSO).ceil() as i64..(d1 / PASSO).ceil() as i64 {
            let d = k as f64 * PASSO;
            if d < 9.0 || d > tot - 9.0 {
                continue;
            }
            let c = campiona_a(s, cum, d);
            let q = DVec2::new(c.p.x, c.p.z);
            let (urbano, genere) = reg.urbano.qui(q.x, q.y);
            if urbano < 0.06 {
                continue;
            }
            for lato in [1.0f64, -1.0] {
                let mut a = Caso::da_posto(
                    (q.x * 4.0) as i64,
                    (q.y * 4.0) as i64,
                    if lato > 0.0 { 401 } else { 402 },
                );
                let largo = marciapiede_qui(rete, l.id, l.att, *si, d, lato);
                let fuori = c.lato * lato;
                // chi guarda la strada, chi guarda chi arriva, chi sta di fianco
                let strada = verso(-fuori.x, -fuori.y);
                let arriva = {
                    let v = DVec2::new(c.lato.y, -c.lato.x) * lato;
                    verso(-v.x, -v.y)
                };
                let bordo = |m: f64| c.a(lato * (c.mezza + m));
                let r = a.uno();
                if largo == 0.0 {
                    // niente marciapiede: solo il minimo, sull'erba accanto
                    if r < 0.012 {
                        p.prova(M::Idrante, bordo(1.0), strada, 0.35, 0.3);
                    } else if r < 0.017 {
                        p.prova(M::Armadietto, bordo(1.5), strada, 0.35, 0.1);
                    } else if r < 0.0195 {
                        p.prova(M::CassettaPosta, bordo(1.2), strada, 0.35, 0.2);
                    }
                    continue;
                }
                let centro = urbano > 0.22 || genere == 2;
                let trafficata = grande(s);
                // probabilità per posto (uno ogni nove metri e per lato), nell'ordine in cui si prova
                let mut t = r;
                let mut tocca = |q: f32| {
                    let si = (0.0..q).contains(&t);
                    t -= q;
                    si
                };
                if tocca(0.024) {
                    p.prova(M::Idrante, bordo(0.5), strada, 0.1, 0.6);
                } else if tocca(0.007) {
                    p.prova(
                        M::CassettaPosta,
                        bordo(0.62),
                        strada + std::f32::consts::PI,
                        0.1,
                        0.55,
                    );
                } else if tocca(0.012) {
                    p.prova(M::Armadietto, bordo(largo + 0.35), strada, 0.6, -0.55);
                } else if tocca(if centro { 0.055 } else { 0.022 }) {
                    p.prova(M::Cestino, bordo(0.5), strada, 0.08, 0.6);
                } else if tocca(if centro { 0.014 } else { 0.0 }) {
                    p.prova(
                        M::Parchimetro,
                        bordo(0.5),
                        strada + std::f32::consts::PI,
                        0.1,
                        0.55,
                    );
                } else if tocca(if centro && largo > 1.2 { 0.016 } else { 0.0 }) {
                    p.prova(M::DivietoSosta, bordo(0.45), arriva, 0.05, 0.3);
                } else if tocca(if centro && largo > 1.2 { 0.022 } else { 0.0 }) {
                    // vasi in fila sul bordo
                    for j in 0..3 {
                        let e = campiona_a(s, cum, d + f64::from(j) * 2.1);
                        p.prova(M::Vaso, e.a(lato * (e.mezza + 0.55)), 0.0, 0.05, 0.55);
                    }
                } else if tocca(if centro && largo > 1.2 { 0.016 } else { 0.0 }) {
                    for j in 0..4 {
                        let e = campiona_a(s, cum, d + f64::from(j) * 1.5);
                        p.prova(M::Paletto, e.a(lato * (e.mezza + 0.32)), 0.0, 0.05, 0.6);
                    }
                } else if tocca(if centro { 0.014 } else { 0.004 }) {
                    // bici in rastrelliera dietro il marciapiede, dove c'è posto
                    let b = bordo(largo + 1.4);
                    let voluto = strada + std::f32::consts::PI;
                    if p.mio(b) && p.prova(M::Rastrelliera, b, voluto, 0.7, 0.0) {
                        rastrelliera(p, b, voluto, &mut a);
                    }
                } else if tocca(if trafficata { 0.03 } else { 0.0 }) {
                    let m = [M::Cartellone0, M::Cartellone1, M::Cartellone2][a.intero(3)];
                    p.prova(m, bordo(largo + 0.9), arriva, 0.8, 0.0);
                } else if tocca(if trafficata && urbano > 0.08 {
                    0.03
                } else {
                    0.0
                }) {
                    fermata(p, &c, lato, largo, strada, arriva);
                } else if tocca(if genere != 4 { 0.004 } else { 0.0 }) {
                    p.prova(M::Colonnina, bordo(largo + 0.5), strada, 0.5, 0.0);
                } else if tocca(if genere == 1 && s.tipo == TipoStrada::Residenziale {
                    0.006
                } else {
                    0.0
                }) {
                    p.prova(M::Bambini, bordo(0.45), arriva, 0.05, 0.3);
                } else if tocca(if centro { 0.006 } else { 0.0 }) {
                    p.prova(M::Lavagna, bordo(largo - 0.45), strada + 1.2, 0.8, 0.15);
                }
            }
        }
    }
}

/// Le bici nella rastrelliera, qualcuna manca.
fn rastrelliera(p: &mut Posatore, b: DVec2, angolo: f32, a: &mut Caso) {
    let (s, c) = f64::from(angolo).sin_cos();
    let x = DVec2::new(c, -s);
    let z = DVec2::new(s, c);
    let y = p.quota(b);
    for k in 0..5 {
        if a.uno() < 0.32 {
            continue;
        }
        let q = b + x * (-1.1 + f64::from(k) * 0.55) + z * 0.12;
        p.v.push(
            Oggetto::nuovo(
                Modello::Bici,
                DVec3::new(q.x, y, q.y),
                angolo + a.tra(-0.05, 0.05),
            )
            .tinto(*a.scegli(&BICI)),
        );
    }
}

/// Fermata del bus: pensilina se c'è spazio dietro il marciapiede, se no solo la palina.
fn fermata(p: &mut Posatore, c: &Campione, lato: f64, largo: f64, strada: f32, arriva: f32) {
    let dietro = c.a(lato * (c.mezza + largo + 0.75));
    let d = DVec2::new(c.lato.y, -c.lato.x) * lato;
    p.prova(
        Modello::Palina,
        c.a(lato * (c.mezza + 0.45)) + d * 3.2,
        arriva,
        0.05,
        0.4,
    );
    let y = p.quota(dietro);
    // la pensilina è lunga: libero su tutta la lunghezza
    let libera = [-1.9, 0.0, 1.9].iter().all(|k| {
        p.libero(
            dietro + d * *k,
            y,
            Spazio {
                raggio: 0.75,
                strada: 0.6,
                muro: 0.15,
            },
        )
    });
    if libera && p.mio(dietro) {
        let base = c.p.y + ALTO_CORDOLO + 0.02;
        if (y - base).abs() < 0.5 {
            p.metti(Oggetto::nuovo(
                Modello::Pensilina,
                DVec3::new(dietro.x, base.max(y), dietro.y),
                strada,
            ));
            p.prova(Modello::Cestino, dietro - d * 2.6, strada, 0.3, 0.1);
        }
    }
}

/// Tavolini, ombrelloni e fioriere davanti alle case che danno su una piazza.
fn bar(p: &mut Posatore) {
    use Modello as M;
    let l = p.l;
    let rete = l.rete;
    let stazione = |q: DVec2| q.x > 1170.0 && q.x < 1480.0 && q.y > -400.0 && q.y < -300.0;
    for (a, b) in l.facciate {
        let d = *b - *a;
        let lungo = d.length();
        if lungo < 7.0 {
            continue;
        }
        let u = d / lungo;
        let n = DVec2::new(-u.y, u.x);
        let m = (*a + *b) * 0.5;
        if !p.mio(m) || stazione(m) {
            continue;
        }
        let y0 = (l.att.terreno)(m.x, m.y);
        let piazza = |q: DVec2| {
            rete.quota_piazza(q.x, q.y, y0)
                .is_some_and(|y| (y - y0).abs() < 2.5)
        };
        if !piazza(m + n * 1.2) || !piazza(m + n * 5.0) {
            continue;
        }
        let mut caso = Caso::da_posto((m.x * 5.0) as i64, (m.y * 5.0) as i64, 905);
        if caso.uno() > 0.62 {
            continue;
        }
        let tinta = *caso.scegli(&OMBRELLONI);
        // si lascia il passaggio davanti al muro e si parte dal mezzo della facciata
        let larga = lungo.min(16.0) - 3.0;
        let file = (larga / 3.4).floor().max(1.0) as i32;
        let guarda = verso(n.x, n.y);
        for i in 0..file {
            let s = (f64::from(i) - f64::from(file - 1) / 2.0) * 3.4;
            for (r, dist) in [4.0f64, 7.5].iter().enumerate() {
                if r == 1 && caso.uno() < 0.4 {
                    continue;
                }
                let q = m + u * s + n * *dist;
                if !piazza(q) || !p.mio(q) {
                    continue;
                }
                let y = p.quota(q);
                // tutto il gruppo lontano dalla strada che attraversa la piazza
                if !p.libero(
                    q,
                    y,
                    Spazio {
                        raggio: 1.6,
                        strada: 1.3,
                        muro: 0.9,
                    },
                ) {
                    continue;
                }
                p.v.push(
                    Oggetto::nuovo(M::Ombrellone, DVec3::new(q.x, y, q.y), guarda).tinto(tinta),
                );
                for (e, w) in [(-0.78, 0.05), (0.78, -0.05)] {
                    let t = q + u * e + n * w;
                    p.v.push(Oggetto::nuovo(
                        M::Tavolino,
                        DVec3::new(t.x, p.quota(t), t.y),
                        guarda + caso.tra(-0.25, 0.25),
                    ));
                }
                p.occupa(q, 1.6);
            }
        }
        for e in [-1.0, 1.0] {
            let q = m + u * e * (f64::from(file) * 1.7 + 0.5) + n * 4.0;
            p.prova(
                M::Fioriera,
                q,
                guarda + std::f32::consts::FRAC_PI_2,
                1.0,
                0.8,
            );
        }
        let q = m + u * (f64::from(file) * 1.7 - 0.4) + n * 6.0;
        p.prova(M::Lavagna, q, guarda + 0.5, 1.0, 0.8);
        if caso.uno() < 0.4 {
            let q = m - u * (lungo * 0.5 - 0.8) + n * 1.1;
            p.prova(M::Transenna, q, guarda, 1.0, -0.6);
        }
    }
}

/// Lungolago e giardini: lampioni veri, chioschi con i tavolini, cestini e rastrelliere accanto ai sentieri.
fn parchi(p: &mut Posatore) {
    use Modello as M;
    let l = p.l;
    let reg = &l.rete.regione;
    for q in &reg.arredo.lampioni {
        let c = DVec2::from(*q);
        if p.mio(c) {
            p.prova(M::LampioneParco, c, 0.0, 0.1, 0.0);
        }
    }
    const PASSO: f64 = 13.0;
    for (vi, via) in reg.pedonali.iter().enumerate() {
        if via.tipo == TipoStrada::Pontile || via.punti.len() < 2 {
            continue;
        }
        let mut cum = 0.0;
        for w in via.punti.windows(2) {
            let (a, b) = (DVec3::from(w[0]), DVec3::from(w[1]));
            let d = DVec2::new(b.x - a.x, b.z - a.z);
            let lunga = d.length();
            let u = d.normalize_or(DVec2::X);
            for k in (cum / PASSO).ceil() as i64..((cum + lunga) / PASSO).ceil() as i64 {
                let t = (k as f64 * PASSO - cum) / lunga.max(1e-6);
                let c = a.lerp(b, t);
                let q = DVec2::new(c.x, c.z);
                if !p.mio(q) {
                    continue;
                }
                let mut z =
                    Caso::da_posto((q.x * 3.0) as i64, (q.y * 3.0) as i64, 1300 + vi as u64);
                let lato = if z.capita(0.5) { 1.0 } else { -1.0 };
                let n = DVec2::new(-u.y, u.x) * lato;
                let mezza = f64::from(via.larghezza) / 2.0;
                let verso_via = verso(-n.x, -n.y);
                let r = z.uno();
                if r < 0.05 {
                    p.prova(M::Cestino, q + n * (mezza + 0.4), verso_via, 0.5, 0.4);
                } else if r < 0.30 {
                    p.prova(M::Panchina, q + n * (mezza + 0.75), verso_via, 0.6, 0.4);
                } else if r < 0.34 {
                    let e = q + n * (mezza + 1.6);
                    if p.prova(
                        M::Rastrelliera,
                        e,
                        verso_via + std::f32::consts::PI,
                        1.0,
                        0.3,
                    ) {
                        rastrelliera(p, e, verso_via + std::f32::consts::PI, &mut z);
                    }
                } else if r < 0.37 {
                    p.prova(M::Totem, q + n * (mezza + 0.7), verso(u.x, u.y), 0.8, 0.5);
                } else if r < 0.42 && mezza > 1.4 {
                    let e = q + n * (mezza + 2.6);
                    let tinta = *z.scegli(&OMBRELLONI);
                    if p.prova(M::Chiosco, e, verso_via, 2.0, 1.0) {
                        for (s, f) in [(-4.4, 0.2), (4.4, 0.2), (-7.9, 0.4), (7.9, 0.0)] {
                            let g = e + u * s + n * f;
                            let y = p.quota(g);
                            if p.mio(g)
                                && (y - c.y).abs() < 0.8
                                && p.libero(
                                    g,
                                    y,
                                    Spazio {
                                        raggio: 1.6,
                                        strada: 1.3,
                                        muro: 0.6,
                                    },
                                )
                            {
                                p.v.push(
                                    Oggetto::nuovo(
                                        M::Ombrellone,
                                        DVec3::new(g.x, y, g.y),
                                        verso_via,
                                    )
                                    .tinto(tinta),
                                );
                                for (h, w) in [(-0.78, 0.05), (0.78, -0.05)] {
                                    let t = g + u * h + n * w;
                                    p.v.push(Oggetto::nuovo(
                                        M::Tavolino,
                                        DVec3::new(t.x, p.quota(t), t.y),
                                        verso_via + z.tra(-0.25, 0.25),
                                    ));
                                }
                                p.occupa(g, 1.6);
                            }
                        }
                    }
                }
            }
            cum += lunga;
        }
    }
}

/// Una linea di pali di legno con i fili, lungo le stradine fuori dal centro.
pub fn linee(l: &Luogo) -> (Vec<Oggetto>, Vec<[DVec3; 2]>) {
    let rete = l.rete;
    let reg = &rete.regione;
    let (mut pali, mut fili) = (Vec::new(), Vec::new());
    let p = Posatore::nuovo(l);
    let vuoto = Vec::new();
    let mut fatte = Vec::new();
    for (si, _) in rete.per_tassello.get(&l.id).unwrap_or(&vuoto) {
        if fatte.contains(si) {
            continue;
        }
        fatte.push(*si);
        let s = &reg.strade[*si as usize];
        let cum = &rete.progressive[*si as usize];
        let tot = cum[cum.len() - 1];
        if !guida(s)
            || s.ponte
            || s.larghezza > 6.2
            || tot < 90.0
            || si % 3 != 0
            || !matches!(
                s.tipo,
                TipoStrada::Residenziale | TipoStrada::NonClassificata | TipoStrada::Terziaria
            )
        {
            continue;
        }
        let lato = if si % 2 == 0 { 1.0 } else { -1.0 };
        let n = ((tot - 24.0) / 38.0).floor() as i32;
        let posto = |k: i32| -> Option<(DVec3, f32)> {
            let c = campiona_a(
                s,
                cum,
                12.0 + f64::from(k) * (tot - 24.0) / f64::from(n.max(1)),
            );
            let urbano = (l.att.urbano)(c.p.x, c.p.z);
            if !(0.012..0.085).contains(&urbano) {
                return None;
            }
            let q = c.a(lato * (c.mezza + 1.5));
            let t = (l.att.terreno)(q.x, q.y);
            // i due capi devono dare la stessa risposta in tutti i tasselli: niente oggetti posati nel conto
            if (t - c.p.y).abs() > 2.0
                || p.dalla_strada(q, c.p.y) < 0.6
                || (l.att.edificio)(q.x, q.y, t + 1.0)
            {
                return None;
            }
            let d = DVec2::new(c.lato.y, -c.lato.x);
            Some((DVec3::new(q.x, t - 0.05, q.y), verso(d.x, d.y)))
        };
        let v: Vec<_> = (0..=n).map(posto).collect();
        for (k, q) in v.iter().enumerate() {
            let Some((q, a)) = q else { continue };
            if !p.mio(DVec2::new(q.x, q.z)) {
                continue;
            }
            pali.push(Oggetto::nuovo(Modello::PaloLegno, *q, *a));
            if let Some(Some((e, b))) = v.get(k + 1) {
                let punta = |q: &DVec3, a: f32, i: glam::Vec3| {
                    let r = glam::Quat::from_rotation_y(a) * i;
                    *q + r.as_dvec3()
                };
                for i in super::strada::ISOLATORI {
                    fili.push([punta(q, *a, i), punta(e, *b, i)]);
                }
            }
        }
    }
    (pali, fili)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::arredo::zona::Zona;
    use std::path::Path;

    /// Con i dati veri di Locarno (se ci sono): niente in carreggiata, niente dentro i muri, sempre gli stessi oggetti.
    #[test]
    fn locarno_in_ordine() {
        let radice = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Some(z) = ["dati", "uscite/loc"]
            .iter()
            .find_map(|c| Zona::apri(&radice.join(c).join("R_2696_1106.sgr"), 1000.0, 0.0, 1000.0))
        else {
            println!("dati di Locarno assenti: prova saltata");
            return;
        };
        let mut quanti = 0;
        let mut semafori = 0;
        for x in 0..4 {
            for y in -2..1 {
                let id = IdTassello::new(x, y);
                let (a, b) = (z.con(id, oggetti), z.con(id, oggetti));
                assert_eq!(a, b, "due volte lo stesso tassello, oggetti diversi");
                for o in a.unwrap_or_default() {
                    quanti += 1;
                    semafori += usize::from(format!("{:?}", o.modello).starts_with("Semaforo"));
                    let p = DVec2::new(o.p.x, o.p.z);
                    let r = &z.rete;
                    let r0 = o.modello.ingombro().min(0.3);
                    r.vicini(p.x, p.y, |s, i| {
                        let st = &r.regione.strade[s as usize];
                        if st.galleria {
                            return;
                        }
                        let (a, b) = r.segmento(s, i);
                        let (t, d) = sul_segmento(p, a, b);
                        if (a.y + (b.y - a.y) * t - o.p.y).abs() < 2.5 {
                            let bordo = d - f64::from(st.larghezza_in(i as usize)) / 2.0;
                            // le panchine vere possono toccare il bordo, il resto no
                            assert!(
                                bordo
                                    > if matches!(
                                        o.modello,
                                        Modello::Panchina | Modello::PanchinaRossa
                                    ) {
                                        0.0
                                    } else {
                                        r0 - 0.01
                                    },
                                "{:?} in strada a {p}: {bordo:.2} m da {}",
                                o.modello,
                                st.nome
                            );
                        }
                    });
                    let vero = matches!(o.modello, Modello::Panchina | Modello::PanchinaRossa);
                    assert!(
                        vero || !z.edificio(p.x, p.y, o.p.y + 1.0),
                        "{:?} dentro una casa a {p}",
                        o.modello
                    );
                    assert!(
                        (o.p.y - z.terreno(p.x, p.y)).abs() < 4.0,
                        "{:?} lontano da terra a {p}",
                        o.modello
                    );
                }
            }
        }
        assert!(quanti > 800, "{quanti}");
        assert!(semafori >= 28, "{semafori} semafori");
    }
}
