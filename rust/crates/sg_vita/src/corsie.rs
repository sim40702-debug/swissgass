//! La rete delle corsie di una regione: dove passano le ruote di chi guida, dove ci si ferma, chi ha la precedenza.
//!
//! Dalle strade nascono catene (strade in fila senza incroci), da ogni catena una corsia per verso (o più), e agli
//! incroci una curva per ogni svolta possibile. Corsie e curve sono tutte [`Elemento`]: una linea con il limite di
//! velocità punto per punto. Due elementi che si toccano sono in [`Conflitto`]: ci passa un veicolo alla volta.
//!
//! I dati non dicono i sensi unici: si deducono (autostrade, rampe, rotonde, carreggiate separate, strade larghe una
//! corsia), sempre nel verso in cui sono disegnate. Sui dati veri il verso è quello giusto: vedi `docs/VITA.md`.

use crate::mezzi::{Mezzo, Misure};
use crate::traffico::Sagoma;
use glam::{DVec2, DVec3, Vec3};
use sg_dati::formato::{Strada, TipoStrada};
use sg_forme::arredo::semafori;
use sg_forme::rete::Rete;
use sg_forme::strade::verso_incrocio;
use std::collections::HashMap;

/// Due veicoli su elementi diversi più vicini di così (tra le mezzerie) si toccherebbero.
const VICINI: f64 = 2.35;
/// Corsia dei dati: le larghezze sono multipli di questa.
const CORSIA: f64 = 3.3;
/// Una strada a doppio senso più stretta di così la fa un veicolo alla volta.
const STRETTA: f64 = 4.8;
const LATO_CELLA: f64 = 24.0;
/// Celle per cercare dove far nascere i veicoli.
pub const LATO_ZONA: f64 = 125.0;

/// Una linea da percorrere.
#[derive(Clone, Debug, Default)]
pub struct Elemento {
    /// Primo punto; gli altri sono relativi a questo.
    pub origine: DVec3,
    pub punti: Vec<Vec3>,
    /// Metri dall'inizio per ogni punto.
    pub s: Vec<f32>,
    /// Velocità massima (m/s) per ogni punto: strada, curva, e spazio per rallentare prima della prossima curva.
    pub limite: Vec<f32>,
    pub lungo: f64,
    /// Dove si può andare dopo, con quale probabilità.
    pub dopo: Vec<(u32, f32)>,
    pub conflitti: Vec<Conflitto>,
    pub corsia: bool,
    /// Pezzo di strada e non curva d'incrocio, anche quando non ci si può fermare.
    tratto: bool,
    /// Corsia a doppio senso stretta: la si prenota come un incrocio.
    pub stretta: bool,
    /// Curva dove chi viene di fronte non ci sta: 1 = nessuno, 2 = solo i pesanti.
    tornante: u8,
    /// Fase del semaforo alla fine della corsia.
    pub semaforo: Option<f32>,
    /// Semafori dei pedoni a metà corsia: metri dall'inizio e fase.
    pub passaggi: Vec<(f64, f32)>,
    /// -1 svolta a destra, 1 a sinistra, 0 dritto.
    pub svolta: i8,
    pub rotonda: bool,
    pub galleria: bool,
    /// Ci passano camion e autobus.
    pub pesanti: bool,
    pub tipo: TipoStrada,
    pub strada: u32,
    /// Metri liberi a sinistra della mezzeria della corsia, prima del bordo della carreggiata.
    pub sinistra: f64,
    /// Lo stesso a destra.
    pub destra: f64,
    /// La corsia nel verso opposto, se ci si può buttare un momento per superare.
    pub rovescio: Option<u32>,
    /// Importanza alla fine della corsia o all'inizio della curva.
    rango: u8,
    /// Corsia, contando da destra.
    quale: u8,
    catena: u32,
    /// Direzioni di ingresso e uscita.
    entra: DVec2,
    esce: DVec2,
}

/// Un altro elemento che occupa lo stesso spazio.
#[derive(Clone, Copy, Debug)]
pub struct Conflitto {
    pub altro: u32,
    /// Il pezzo in comune, sull'altro e su di me (metri).
    pub fine_altro: f32,
    pub inizio_altro: f32,
    pub fine_mio: f32,
    /// Devo dare la precedenza a chi arriva di là.
    pub cedo: bool,
    /// Conta solo se uno dei due è un camion o un autobus: in curva si allargano.
    pub solo_pesanti: bool,
}

impl Elemento {
    /// Qui ci si può fermare senza intralciare un incrocio o una rotonda?
    pub fn capiente(&self, veicolo: f64) -> bool {
        // nei tornanti larghi un'auto si può fermare: sono i pesanti che hanno bisogno di trovarli liberi
        let corsia = self.corsia || (self.tornante == 2 && veicolo < 7.0);
        corsia
            && !self.stretta
            && !self.rotonda
            && self.lungo
                > if self.semaforo.is_some() {
                    veicolo + 2.5
                } else {
                    (veicolo + 2.5).max(18.0)
                }
    }
    pub fn tornante(&self) -> u8 {
        self.tornante
    }
    /// Indice del pezzo che contiene `s` e quanto si è avanti, 0-1.
    fn pezzo(&self, s: f64) -> (usize, f32) {
        let s = s as f32;
        let i = self
            .s
            .partition_point(|v| *v <= s)
            .saturating_sub(1)
            .min(self.s.len().saturating_sub(2));
        let l = (self.s[i + 1] - self.s[i]).max(1e-4);
        (i, ((s - self.s[i]) / l).clamp(0.0, 1.0))
    }
    pub fn punto(&self, s: f64) -> DVec3 {
        let (i, t) = self.pezzo(s);
        self.origine + self.punti[i].lerp(self.punti[i + 1], t).as_dvec3()
    }
    /// Direzione in pianta (x, z).
    pub fn direzione(&self, s: f64) -> DVec2 {
        let (i, _) = self.pezzo(s);
        let d = self.punti[i + 1] - self.punti[i];
        DVec2::new(f64::from(d.x), f64::from(d.z)).normalize_or(DVec2::X)
    }
    pub fn limite_a(&self, s: f64) -> f64 {
        let (i, t) = self.pezzo(s);
        f64::from(self.limite[i] + (self.limite[i + 1] - self.limite[i]) * t)
    }
    /// Il punto di questa linea più vicino a `p` in pianta: metri dall'inizio, scarto a destra, dislivello.
    pub fn proietta(&self, p: DVec3) -> Option<(f64, f64, f64)> {
        let q = (p - self.origine).as_vec3();
        let mut m: Option<(f32, f32, f32, f32)> = None;
        for i in 0..self.punti.len().saturating_sub(1) {
            let (a, b) = (self.punti[i], self.punti[i + 1]);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let l2 = dx * dx + dz * dz;
            if l2 < 1e-8 {
                continue;
            }
            let t = (((q.x - a.x) * dx + (q.z - a.z) * dz) / l2).clamp(0.0, 1.0);
            let (ex, ez) = (q.x - a.x - dx * t, q.z - a.z - dz * t);
            let d2 = ex * ex + ez * ez;
            if m.is_none_or(|m| d2 < m.0) {
                // a destra di chi va avanti = (-dz, dx)
                let lato = (ex * -dz + ez * dx) / l2.sqrt();
                m = Some((
                    d2,
                    self.s[i] + (self.s[i + 1] - self.s[i]) * t,
                    lato,
                    q.y - a.y - (b.y - a.y) * t,
                ));
            }
        }
        m.map(|(d2, s, lato, y)| {
            let d = d2.sqrt().copysign(lato);
            (f64::from(s), f64::from(d), f64::from(y))
        })
    }
}

/// Le corsie di una regione, da costruire una volta sola in secondo piano.
#[derive(Default)]
pub struct Corsie {
    pub elementi: Vec<Elemento>,
    /// Corsie dove può nascere un veicolo, per zona.
    pub zone: HashMap<(i32, i32), Vec<u32>>,
}

/// Verso in cui si può andare: 1 come i punti, -1 al contrario, 0 tutti e due.
fn a_senso_unico(s: &Strada) -> i8 {
    if s.senso_unico != 0 {
        return s.senso_unico;
    }
    let larga = f64::from(s.larghezza);
    let una_corsia = larga < CORSIA + 0.4;
    match s.tipo {
        _ if s.rotonda => 1,
        TipoStrada::Autostrada | TipoStrada::RampaAutostrada | TipoStrada::RampaSemiautostrada => 1,
        TipoStrada::RaccordoPrincipale
        | TipoStrada::RaccordoSecondaria
        | TipoStrada::RaccordoTerziaria
            if larga < 6.2 =>
        {
            1
        }
        TipoStrada::Semiautostrada
        | TipoStrada::Principale
        | TipoStrada::Secondaria
        | TipoStrada::Terziaria
            if una_corsia =>
        {
            1
        }
        _ => 0,
    }
}

fn ammessa(s: &Strada) -> bool {
    !matches!(s.tipo, TipoStrada::Pedonale | TipoStrada::Pontile)
        && !s.riempimento
        && !s.sotto_piazza
        && !s.sterrata
        && s.punti.len() > 1
        // vicoli dove passa un'auto alla volta: ci abita chi ci abita, il traffico passa altrove
        && (f64::from(s.larghezza) >= STRETTA || rango(s) >= 6)
}

/// Le strade con una compagna parallela che va dall'altra parte, a sinistra e vicina: carreggiate separate.
fn carreggiate_separate(rete: &Rete, unico: &mut [i8]) {
    let strade = &rete.regione.strade;
    for (n, s) in strade.iter().enumerate() {
        let grande = matches!(
            s.tipo,
            TipoStrada::Semiautostrada
                | TipoStrada::Principale
                | TipoStrada::Secondaria
                | TipoStrada::Terziaria
        );
        if unico[n] != 0 || !grande || !ammessa(s) {
            continue;
        }
        let (mut si, mut tutti) = (0, 0);
        for w in s.punti.windows(2).step_by(3) {
            let a = DVec3::from(w[0]);
            let d = DVec3::from(w[1]) - a;
            let d = DVec2::new(d.x, d.z);
            if d.length() < 0.2 {
                continue;
            }
            let d = d.normalize();
            tutti += 1;
            let mut trovata = false;
            rete.vicini(a.x, a.z, |o, i| {
                let altra = &strade[o as usize];
                if trovata || o as usize == n || altra.tipo != s.tipo || altra.riempimento {
                    return;
                }
                let (p, q) = rete.segmento(o, i);
                let e = DVec2::new(q.x - p.x, q.z - p.z);
                let r = DVec2::new(p.x - a.x, p.z - a.z);
                let lato = r.dot(DVec2::new(-d.y, d.x));
                trovata = e.length() > 0.1
                    && e.normalize().dot(d) < -0.93
                    && r.dot(d).abs() < 12.0
                    && (-24.0..-2.5).contains(&lato)
                    && (p.y - a.y).abs() < 6.0;
            });
            si += i32::from(trovata);
        }
        if tutti > 0 && si * 10 >= tutti * 6 {
            unico[n] = 1;
        }
    }
}

/// Corsie totali e per verso.
fn quante_corsie(s: &Strada, unico: bool) -> usize {
    in_larghezza(f64::from(s.larghezza), unico)
}

fn in_larghezza(larga: f64, unico: bool) -> usize {
    if unico {
        return ((larga / 3.0 + 0.05).floor() as usize).clamp(1, 3);
    }
    // a doppio senso una corsia in mezzo serve a svoltare: qui non si usa
    ((larga / CORSIA / 2.0 + 0.05).floor() as usize).clamp(1, 2)
}

fn rango(s: &Strada) -> u8 {
    if s.rotonda {
        return 20;
    }
    match s.tipo {
        TipoStrada::Autostrada => 15,
        TipoStrada::Semiautostrada => 14,
        TipoStrada::Principale => 10,
        TipoStrada::Secondaria => 9,
        TipoStrada::Terziaria => 8,
        TipoStrada::RaccordoPrincipale
        | TipoStrada::RaccordoSecondaria
        | TipoStrada::RaccordoTerziaria => 6,
        TipoStrada::RampaAutostrada | TipoStrada::RampaSemiautostrada => 6,
        TipoStrada::Residenziale | TipoStrada::NonClassificata => 4,
        _ => 2,
    }
}

/// Quanto traffico attira una strada: veicoli per chilometro e corsia nell'ora di punta.
pub fn attrae(t: TipoStrada) -> f32 {
    match t {
        TipoStrada::Autostrada => 11.0,
        TipoStrada::Semiautostrada => 9.0,
        TipoStrada::Principale => 9.0,
        TipoStrada::Secondaria => 6.5,
        TipoStrada::Terziaria => 4.0,
        TipoStrada::RampaAutostrada | TipoStrada::RampaSemiautostrada => 4.0,
        TipoStrada::RaccordoPrincipale
        | TipoStrada::RaccordoSecondaria
        | TipoStrada::RaccordoTerziaria => 4.0,
        TipoStrada::Residenziale | TipoStrada::NonClassificata => 0.8,
        _ => 0.25,
    }
}

/// Limite di velocità in m/s. `abitato` = quanto è fitta la zona, 0-1.
fn limite(s: &Strada, abitato: f32) -> f64 {
    let dentro = abitato > 0.07;
    let kmh = match s.tipo {
        _ if s.rotonda => 28.0,
        TipoStrada::Autostrada => 112.0,
        TipoStrada::Semiautostrada => 84.0,
        TipoStrada::RampaAutostrada | TipoStrada::RampaSemiautostrada => 58.0,
        TipoStrada::Principale | TipoStrada::Secondaria => {
            if dentro {
                50.0
            } else {
                74.0
            }
        }
        TipoStrada::Terziaria => {
            if dentro {
                46.0
            } else {
                62.0
            }
        }
        TipoStrada::ZonaIncontro => 18.0,
        _ if s.larghezza < STRETTA as f32 => 26.0,
        TipoStrada::Residenziale => 32.0,
        _ => {
            if dentro {
                38.0
            } else {
                48.0
            }
        }
    };
    kmh / 3.6
}

fn chiave(p: [f64; 3]) -> (i64, i64, i64) {
    // gli incroci hanno esattamente lo stesso punto; la quota tiene separati i ponti
    (
        (p[0] * 10.0).round() as i64,
        (p[2] * 10.0).round() as i64,
        (p[1] / 2.0).round() as i64,
    )
}

fn piano(p: DVec3) -> DVec2 {
    DVec2::new(p.x, p.z)
}

#[derive(Clone, Copy)]
struct Tratto {
    strada: u32,
    da: usize,
    a: usize,
    nodi: [u32; 2],
}

/// Punto di una catena.
#[derive(Clone, Copy)]
struct Passo {
    p: DVec3,
    mezza: f64,
    limite: f64,
    strada: u32,
}

struct Catena {
    passi: Vec<Passo>,
    cum: Vec<f64>,
    nodi: [u32; 2],
    /// Verso ammesso rispetto ai passi della catena.
    unico: i8,
    corsie: usize,
    /// Metri tolti all'inizio e alla fine per lasciare libero l'incrocio.
    taglio: [f64; 2],
    /// Semaforo per chi arriva all'inizio (verso contrario) e alla fine.
    semaforo: [Option<f32>; 2],
    medi: [Vec<(f64, f32)>; 2],
    /// Rango per chi arriva all'inizio e alla fine.
    rango: [u8; 2],
    viva: [bool; 2],
    galleria: bool,
    stretta: bool,
    pesanti: bool,
    rotonda: bool,
    tipo: TipoStrada,
}

impl Catena {
    fn lunga(&self) -> f64 {
        self.cum[self.cum.len() - 1]
    }
    fn a(&self, s: f64) -> (DVec3, f64, f64) {
        let i = self
            .cum
            .partition_point(|c| *c <= s)
            .saturating_sub(1)
            .min(self.passi.len() - 2);
        let t = ((s - self.cum[i]) / (self.cum[i + 1] - self.cum[i]).max(1e-6)).clamp(0.0, 1.0);
        let (a, b) = (&self.passi[i], &self.passi[i + 1]);
        (
            a.p.lerp(b.p, t),
            a.mezza + (b.mezza - a.mezza) * t,
            a.limite.min(b.limite),
        )
    }
    /// Direzione morbida in pianta attorno a `s`.
    fn direzione(&self, s: f64) -> DVec2 {
        let (a, b) = (
            self.a((s - 1.2).max(0.0)).0,
            self.a((s + 1.2).min(self.lunga())).0,
        );
        (piano(b) - piano(a)).normalize_or(DVec2::X)
    }
    fn puo(&self, verso: usize) -> bool {
        // verso 0 = come i passi, 1 = al contrario
        match self.unico {
            0 => true,
            1 => verso == 0,
            _ => verso == 1,
        }
    }
    /// Distanza della corsia `k` (da destra) dalla mezzeria, verso destra di chi guida.
    fn scarto(&self, mezza: f64, k: usize) -> f64 {
        let n = self.corsie as f64;
        if self.unico != 0 {
            let l = mezza * 2.0 / n;
            mezza - l * (k as f64 + 0.5)
        } else if self.stretta {
            // ci si tiene a destra quanto basta per non strisciare il muro
            (mezza - 1.25).clamp(0.0, 0.9)
        } else {
            let l = (mezza / n).min(3.5);
            // si sta un poco verso il ciglio: chi viene di fronte passa più comodo
            mezza - l * (k as f64 + 0.5) + if k == 0 { 0.17 } else { 0.0 }
        }
    }
}

struct Cantiere<'a> {
    rete: &'a Rete,
    catene: Vec<Catena>,
    /// Bracci di ogni nodo: catena e capo (0 = inizio, 1 = fine).
    bracci: Vec<Vec<(u32, usize)>>,
    centri: Vec<DVec3>,
}

impl<'a> Cantiere<'a> {
    fn nuovo(rete: &'a Rete) -> Self {
        let reg = &rete.regione;
        let mut unico: Vec<i8> = reg.strade.iter().map(a_senso_unico).collect();
        carreggiate_separate(rete, &mut unico);
        // 1. nodi: punti di più strade, o capi
        let mut quanti: HashMap<(i64, i64, i64), u32> = HashMap::new();
        for s in reg.strade.iter().filter(|s| ammessa(s)) {
            for (i, p) in s.punti.iter().enumerate() {
                let capo = i == 0 || i + 1 == s.punti.len();
                *quanti.entry(chiave(*p)).or_default() += if capo { 2 } else { 1 };
            }
        }
        let mut nodi: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut centri: Vec<DVec3> = Vec::new();
        let mut tratti: Vec<Tratto> = Vec::new();
        for (n, s) in reg.strade.iter().enumerate().filter(|(_, s)| ammessa(s)) {
            let mut prima: Option<(usize, u32)> = None;
            for (i, p) in s.punti.iter().enumerate() {
                let k = chiave(*p);
                if quanti.get(&k).copied().unwrap_or(0) < 2 {
                    continue;
                }
                let nodo = *nodi.entry(k).or_insert_with(|| {
                    centri.push(DVec3::from(*p));
                    centri.len() as u32 - 1
                });
                if let Some((da, a)) = prima
                    && DVec3::from(s.punti[da]).distance(DVec3::from(*p)) + (i - da - 1) as f64
                        > 0.2
                {
                    tratti.push(Tratto {
                        strada: n as u32,
                        da,
                        a: i,
                        nodi: [a, nodo],
                    });
                }
                prima = Some((i, nodo));
            }
        }
        let mut ai_nodi: Vec<Vec<(u32, usize)>> = vec![Vec::new(); centri.len()];
        for (t, q) in tratti.iter().enumerate() {
            ai_nodi[q.nodi[0] as usize].push((t as u32, 0));
            ai_nodi[q.nodi[1] as usize].push((t as u32, 1));
        }
        // 2. catene: tratti in fila uguali tra loro
        let strade = &reg.strade;
        let stretta = |n: u32| {
            let s = &strade[n as usize];
            unico[n as usize] == 0 && f64::from(s.larghezza) < STRETTA
        };
        // il tratto che continua oltre il capo `c` di `t`
        let continua = |t: u32, c: usize| -> Option<(u32, usize)> {
            let q = &tratti[t as usize];
            let b = &ai_nodi[q.nodi[c] as usize];
            if b.len() != 2 {
                return None;
            }
            let (o, oc) = if b[0] == (t, c) { b[1] } else { b[0] };
            if o == t {
                return None;
            }
            let p = &tratti[o as usize];
            let (a, z) = (&strade[q.strada as usize], &strade[p.strada as usize]);
            let (ua, uz) = (unico[q.strada as usize], unico[p.strada as usize]);
            // il verso si conserva se i capi si toccano fine-inizio, si rovescia altrimenti
            let stesso = if c == oc { ua == -uz } else { ua == uz };
            let uguali = stesso
                && quante_corsie(a, ua != 0) == quante_corsie(z, uz != 0)
                && stretta(q.strada) == stretta(p.strada)
                && a.galleria == z.galleria
                && a.rotonda == z.rotonda
                && rango(a) == rango(z);
            uguali.then_some((o, oc))
        };
        let mut presa = vec![false; tratti.len()];
        let mut catene = Vec::new();
        for t in 0..tratti.len() as u32 {
            if presa[t as usize] {
                continue;
            }
            // si torna indietro fino al primo tratto della fila
            let (mut primo, mut capo) = (t, 0usize);
            while let Some((o, oc)) = continua(primo, capo) {
                if o == t || presa[o as usize] {
                    break;
                }
                primo = o;
                capo = 1 - oc;
            }
            // poi in avanti: (tratto, al contrario?)
            let mut fila = vec![(primo, capo == 1)];
            presa[primo as usize] = true;
            let (mut q, mut c) = (primo, 1 - capo);
            while let Some((o, oc)) = continua(q, c) {
                if presa[o as usize] {
                    break;
                }
                presa[o as usize] = true;
                fila.push((o, oc == 1));
                q = o;
                c = 1 - oc;
            }
            catene.extend(Self::catena(rete, &tratti, &unico, &fila));
        }
        let mut bracci = vec![Vec::new(); centri.len()];
        for (i, c) in catene.iter().enumerate() {
            bracci[c.nodi[0] as usize].push((i as u32, 0));
            bracci[c.nodi[1] as usize].push((i as u32, 1));
        }
        Self {
            rete,
            catene,
            bracci,
            centri,
        }
    }

    fn catena(
        rete: &Rete,
        tratti: &[Tratto],
        unico: &[i8],
        fila: &[(u32, bool)],
    ) -> Option<Catena> {
        let reg = &rete.regione;
        let mut passi: Vec<Passo> = Vec::new();
        for (t, rovescio) in fila {
            let q = &tratti[*t as usize];
            let s = &reg.strade[q.strada as usize];
            let mut metti = |i: usize| {
                let p = DVec3::from(s.punti[i]);
                if passi
                    .last()
                    .is_some_and(|u| piano(u.p).distance(piano(p)) < 0.05)
                {
                    return;
                }
                passi.push(Passo {
                    p,
                    mezza: f64::from(s.larghezza_in(i)) / 2.0,
                    limite: limite(s, reg.urbano.qui(p.x, p.z).0),
                    strada: q.strada,
                });
            };
            if *rovescio {
                (q.da..=q.a).rev().for_each(&mut metti);
            } else {
                (q.da..=q.a).for_each(&mut metti);
            }
        }
        if passi.len() < 2 {
            return None;
        }
        let mut cum = vec![0.0];
        for w in passi.windows(2) {
            cum.push(cum[cum.len() - 1] + piano(w[0].p).distance(piano(w[1].p)));
        }
        let (primo, ultimo) = (fila[0], fila[fila.len() - 1]);
        let q = &tratti[primo.0 as usize];
        let s = &reg.strade[q.strada as usize];
        let u = unico[q.strada as usize] * if primo.1 { -1 } else { 1 };
        let minima = passi.iter().map(|p| p.mezza * 2.0).fold(f64::MAX, f64::min);
        // la larghezza scritta è quella di partenza: nel punto più stretto possono starci meno corsie
        let l = cum[cum.len() - 1];
        let dentro = passi
            .iter()
            .zip(&cum)
            .filter(|(_, c)| **c > (l * 0.2).min(15.0) && **c < l - (l * 0.2).min(15.0));
        let vera = dentro
            .map(|(p, _)| p.mezza * 2.0)
            .fold(f64::MAX, f64::min)
            .min(f64::from(s.larghezza));
        let corsie = in_larghezza(vera + 0.1, u != 0);
        Some(Catena {
            nodi: [
                q.nodi[usize::from(primo.1)],
                tratti[ultimo.0 as usize].nodi[usize::from(!ultimo.1)],
            ],
            unico: u,
            corsie,
            taglio: [0.0; 2],
            semaforo: [None; 2],
            medi: [Vec::new(), Vec::new()],
            rango: [rango(s); 2],
            viva: [u >= 0, u <= 0],
            galleria: s.galleria,
            stretta: u == 0 && f64::from(s.larghezza) < STRETTA,
            pesanti: (u != 0 && minima / corsie as f64 >= 3.2 || minima >= 6.0) && rango(s) >= 6,
            rotonda: s.rotonda,
            tipo: s.tipo,
            passi,
            cum,
        })
    }

    /// Quanto accorciare ogni catena perché la sua fine stia fuori dalle altre strade dell'incrocio.
    fn taglia(&mut self) {
        for n in 0..self.bracci.len() {
            let b = self.bracci[n].clone();
            if b.len() < 2 {
                continue;
            }
            // le mezzerie degli altri bracci, vicino al nodo
            let vicine: Vec<Vec<(DVec2, f64)>> = b
                .iter()
                .map(|(c, capo)| {
                    let c = &self.catene[*c as usize];
                    let l = c.lunga();
                    (0..=30)
                        .map(|k| f64::from(k) * 1.0)
                        .take_while(|d| *d <= l)
                        .map(|d| {
                            let (p, m, _) = c.a(if *capo == 0 { d } else { l - d });
                            (piano(p), m)
                        })
                        .collect()
                })
                .collect();
            for (i, (c, capo)) in b.iter().enumerate() {
                let (l, mia, stretta) = {
                    let c = &self.catene[*c as usize];
                    (
                        c.lunga(),
                        c.passi[if *capo == 0 { 0 } else { c.passi.len() - 1 }].mezza,
                        c.stretta,
                    )
                };
                let massimo = (l * 0.45).min(24.0);
                let mut d = if b.len() == 2 { 1.5 } else { 2.0 };
                // direzione del braccio, per non contare chi lo continua dritto
                let dir =
                    |v: &[(DVec2, f64)]| (v[v.len().min(9) - 1].0 - v[0].0).normalize_or(DVec2::X);
                let io = dir(&vicine[i]);
                while d < massimo && b.len() > 2 {
                    let c = &self.catene[*c as usize];
                    let p = piano(c.a(if *capo == 0 { d } else { l - d }).0);
                    let libero = vicine.iter().enumerate().all(|(j, v)| {
                        j == i
                            || dir(v).dot(io) < -0.9
                            || v.iter().all(|(q, m)| {
                                let serve = m + if stretta { 1.6 } else { mia.min(3.0) * 0.55 };
                                q.distance(p) > serve
                            })
                    });
                    if libero {
                        break;
                    }
                    d += 0.5;
                }
                self.catene[*c as usize].taglio[*capo] = d.min(massimo);
            }
        }
    }

    /// Semafori, stop e precedenze dei dati sulle catene.
    fn segnali(&mut self) {
        // dove sta ogni strada: catena, progressiva
        let mut di_chi: HashMap<u32, Vec<u32>> = HashMap::new();
        for (i, c) in self.catene.iter().enumerate() {
            for p in &c.passi {
                let v = di_chi.entry(p.strada).or_default();
                if v.last() != Some(&(i as u32)) {
                    v.push(i as u32);
                }
            }
        }
        // catena, progressiva e verso (0/1) di un punto su una strada
        let trova =
            |catene: &[Catena], strada: u32, p: DVec2, d: DVec2| -> Option<(usize, f64, usize)> {
                let mut m: Option<(f64, usize, f64, usize)> = None;
                for i in di_chi.get(&strada)? {
                    let c = &catene[*i as usize];
                    for (k, w) in c.passi.windows(2).enumerate() {
                        let (a, b) = (piano(w[0].p), piano(w[1].p));
                        let e = b - a;
                        let t = ((p - a).dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0);
                        let q = (a + e * t).distance(p);
                        if q < 2.0 && m.is_none_or(|m| q < m.0) {
                            m = Some((
                                q,
                                *i as usize,
                                c.cum[k] + e.length() * t,
                                usize::from(e.dot(d) < 0.0),
                            ));
                        }
                    }
                }
                m.map(|m| (m.1, m.2, m.3))
            };
        for q in semafori::posti(self.rete, None) {
            let p = DVec2::new(q.linea.p.x, q.linea.p.z);
            let d = DVec2::new(q.linea.lato.y, -q.linea.lato.x) * q.verso;
            let Some((c, s, verso)) = trova(&self.catene, q.strada, p, d) else {
                continue;
            };
            let c = &mut self.catene[c];
            let resta = if verso == 0 { c.lunga() - s } else { s };
            let capo = 1 - verso;
            if resta < 30.0 && resta < c.lunga() * 0.6 {
                c.taglio[capo] = c.taglio[capo].max(resta + 0.3);
                c.semaforo[capo] = Some(q.fase);
            } else {
                c.medi[verso].push((s, q.fase));
            }
        }
        let arredo = &self.rete.regione.arredo;
        for (elenco, r) in [(&arredo.stop, 0u8), (&arredo.precedenze, 1)] {
            for p in elenco {
                let Some((s, camp, verso)) = verso_incrocio(self.rete, *p) else {
                    continue;
                };
                let d = DVec2::new(camp.lato.y, -camp.lato.x) * verso;
                let Some((c, _, v)) = trova(&self.catene, s, DVec2::new(camp.p.x, camp.p.z), d)
                else {
                    continue;
                };
                let c = &mut self.catene[c];
                if !c.rotonda {
                    c.rango[1 - v] = c.rango[1 - v].min(r);
                }
            }
        }
    }

    /// Toglie i vicoli ciechi: chi ci entra non saprebbe più uscire. Dove finiscono i dati invece si può uscire.
    fn pota(&mut self) {
        let cuore = self.rete.regione.cuore;
        let fuori: Vec<bool> = self
            .centri
            .iter()
            .map(|p| {
                let q = 500.0;
                p.x < cuore[0] - q || p.x > cuore[1] + q || p.z < cuore[2] - q || p.z > cuore[3] + q
            })
            .collect();
        loop {
            let mut tolte = 0;
            for i in 0..self.catene.len() {
                for verso in 0..2 {
                    let c = &self.catene[i];
                    if !c.viva[verso] {
                        continue;
                    }
                    let nodo = c.nodi[1 - verso] as usize;
                    let esce = self.bracci[nodo].iter().any(|(o, capo)| {
                        // si parte dal capo 0 nel verso 0, dal capo 1 nel verso 1; niente inversioni a U
                        let u = (*o as usize, *capo) == (i, 1 - verso);
                        !u && self.catene[*o as usize].viva[*capo]
                    });
                    if !esce && !(fuori[nodo] && self.bracci[nodo].len() < 2) {
                        self.catene[i].viva[verso] = false;
                        tolte += 1;
                    }
                }
            }
            if tolte == 0 {
                break;
            }
        }
    }

    /// I pezzi di una catena dove due veicoli di fronte non passano insieme: (da, a, 1 = nessuno, 2 = solo i pesanti).
    fn tornanti(&self, c: &Catena) -> Vec<(f64, f64, u8)> {
        if c.unico != 0 || c.stretta {
            return Vec::new();
        }
        let (s0, s1) = (c.taglio[0], c.lunga() - c.taglio[1]);
        let mut v: Vec<(f64, f64, u8)> = Vec::new();
        let mut s = s0;
        while s <= s1 {
            let (a, b) = ((s - 4.0).max(0.0), (s + 4.0).min(c.lunga()));
            let curva = c.direzione(a).angle_to(c.direzione(b)).abs() / (b - a).max(1.0);
            let tra = 2.0 * c.scarto(c.a(s).1, c.corsie - 1);
            // il muso gira largo: quanto, dipende da lunghezza al quadrato e curva
            let come = if 2.12 + 9.0 * curva > tra {
                1
            } else if c.pesanti && 2.4 + 37.0 * curva > tra {
                2
            } else {
                0
            };
            if come > 0 {
                let m = if c.pesanti { 9.0 } else { 5.5 };
                let (da, a) = ((s - m).max(s0), (s + m).min(s1));
                match v.last_mut() {
                    Some(u) if da < u.1 + 12.0 => *u = (u.0, a, u.2.min(come)),
                    _ => v.push((da, a, come)),
                }
            }
            s += 1.0;
        }
        // un pezzetto dritto ai capi non basta a fermarsi: meglio tutto insieme
        if let Some(p) = v.first_mut()
            && p.0 < s0 + 7.0
        {
            p.0 = s0;
        }
        if let Some(u) = v.last_mut()
            && u.1 > s1 - 7.0
        {
            u.1 = s1;
        }
        v
    }

    /// Le corsie di una catena in un verso, tagliate dove ci sono tornanti: per ogni corsia i pezzi in fila.
    fn corsie(&self, i: usize, verso: usize, fuori: &mut Vec<Elemento>) -> Vec<Vec<u32>> {
        let c = &self.catene[i];
        let l = c.lunga();
        let (s0, s1) = (c.taglio[0], l - c.taglio[1]);
        let mut punti = vec![s0];
        punti.extend(
            c.cum
                .iter()
                .copied()
                .filter(|s| *s > s0 + 0.6 && *s < s1 - 0.6),
        );
        punti.push(s1);
        let segno = if verso == 0 { 1.0 } else { -1.0 };
        if verso == 1 {
            punti.reverse();
        }
        // tagli in metri della corsia intera: la proporzione basta, i pezzi sono sempre gli stessi nei due versi
        let mut tagli: Vec<(f64, f64, u8)> = Vec::new();
        let mut da = s0;
        for (a, b, come) in self.tornanti(c) {
            if a > da {
                tagli.push((da, a, 0));
            }
            tagli.push((a, b, come));
            da = b;
        }
        if da < s1 {
            tagli.push((da, s1, 0));
        }
        if verso == 1 {
            tagli = tagli.into_iter().rev().map(|(a, b, q)| (b, a, q)).collect();
        }
        let mut v = Vec::new();
        for k in 0..c.corsie {
            let linea = |s: f64| {
                let (p, mezza, lim) = c.a(s);
                let d = c.direzione(s) * segno;
                let q = c.scarto(mezza, k);
                (
                    p + DVec3::new(-d.y, 0.0, d.x) * q,
                    lim,
                    mezza + q,
                    mezza - q,
                )
            };
            let mut fila: Vec<u32> = Vec::new();
            for (n, (da, a, come)) in tagli.iter().enumerate() {
                let mut qui = vec![*da];
                qui.extend(
                    punti
                        .iter()
                        .copied()
                        .filter(|s| (s - da) * segno > 0.4 && (a - s) * segno > 0.4),
                );
                qui.push(*a);
                let campioni: Vec<_> = qui.iter().map(|s| linea(*s)).collect();
                let mut e = Elemento::da_linea(
                    &campioni.iter().map(|q| q.0).collect::<Vec<_>>(),
                    &campioni.iter().map(|q| q.1).collect::<Vec<_>>(),
                );
                let ultimo = n + 1 == tagli.len();
                e.corsia = *come == 0;
                e.tratto = true;
                e.tornante = *come;
                e.stretta = c.stretta;
                e.semaforo = c.semaforo[1 - verso].filter(|_| ultimo && *come == 0);
                e.passaggi = c.medi[verso]
                    .iter()
                    .map(|(s, f)| ((s - da) * segno, *f))
                    .filter(|(s, _)| *s > 4.0 && *s < e.lungo - 1.0)
                    .collect();
                e.passaggi.sort_by(|a, b| a.0.total_cmp(&b.0));
                e.rotonda = c.rotonda;
                e.galleria = c.galleria;
                e.pesanti = c.pesanti;
                e.tipo = c.tipo;
                e.strada = c.passi[c.passi.len() / 2].strada;
                e.sinistra = campioni.iter().map(|q| q.2).fold(f64::MAX, f64::min);
                e.destra = campioni.iter().map(|q| q.3).fold(f64::MAX, f64::min);
                e.rango = if ultimo && *come == 0 {
                    c.rango[1 - verso]
                } else {
                    255
                };
                e.quale = k as u8;
                e.catena = i as u32;
                let io = fuori.len() as u32;
                if let Some(prima) = fila.last() {
                    fuori[*prima as usize].dopo.push((io, 1.0));
                }
                fila.push(io);
                fuori.push(e);
            }
            // la velocità scende in tempo anche da un pezzo all'altro
            for w in (1..fila.len()).rev() {
                let v = fuori[fila[w] as usize].limite[0];
                fuori[fila[w - 1] as usize].frena_prima(v);
            }
            v.push(fila);
        }
        v
    }
}

impl Elemento {
    fn da_linea(linea: &[DVec3], limiti: &[f64]) -> Self {
        let origine = linea[0];
        let mut e = Self {
            origine,
            punti: linea.iter().map(|p| (*p - origine).as_vec3()).collect(),
            ..Self::default()
        };
        let mut l = 0.0f32;
        e.s.push(0.0);
        for w in e.punti.windows(2) {
            // in pianta: le pendenze allungano di pochissimo e tutto il resto ragiona in pianta
            l += (w[1].x - w[0].x).hypot(w[1].z - w[0].z);
            e.s.push(l);
        }
        e.lungo = f64::from(l);
        let n = e.punti.len();
        e.entra = e.direzione(0.0);
        e.esce = e.direzione(e.lungo);
        e.limite = limiti.iter().map(|v| *v as f32).collect();
        // curve: quanto gira la strada su una finestra di qualche metro
        for i in 0..n {
            let s = f64::from(e.s[i]);
            let (a, b) = ((s - 4.0).max(0.0), (s + 4.0).min(e.lungo));
            if b - a > 2.0 {
                let gira = e.direzione(a).angle_to(e.direzione(b)).abs();
                let curva = gira / (b - a);
                e.limite[i] = e.limite[i]
                    .min((2.3 / curva.max(1e-4)).sqrt() as f32)
                    .max(3.0);
            }
        }
        e.frena_prima(f32::MAX);
        e
    }

    /// Una copia del pezzo tra `a` e `b`, senza legami con gli altri.
    fn pezzo_da(&self, a: f64, b: f64) -> Self {
        let mut s = vec![a];
        s.extend(
            self.s
                .iter()
                .map(|v| f64::from(*v))
                .filter(|v| *v > a + 0.3 && *v < b - 0.3),
        );
        s.push(b);
        let linea: Vec<DVec3> = s.iter().map(|v| self.punto(*v)).collect();
        let limiti: Vec<f64> = s.iter().map(|v| self.limite_a(*v)).collect();
        let mut e = Self::da_linea(&linea, &limiti);
        e.rotonda = self.rotonda;
        e.tratto = self.tratto;
        e.galleria = self.galleria;
        e.pesanti = self.pesanti;
        e.tipo = self.tipo;
        e.strada = self.strada;
        e.sinistra = self.sinistra;
        e.destra = self.destra;
        e.rango = self.rango;
        e.quale = self.quale;
        e.catena = self.catena;
        e
    }

    /// Il limite scende in tempo prima di ogni punto lento e prima di `alla_fine`.
    fn frena_prima(&mut self, alla_fine: f32) {
        let n = self.limite.len();
        self.limite[n - 1] = self.limite[n - 1].min(alla_fine);
        for i in (0..n - 1).rev() {
            let d = self.s[i + 1] - self.s[i];
            let v = self.limite[i + 1];
            self.limite[i] = self.limite[i].min((v * v + 2.0 * 1.4 * d).sqrt());
        }
    }
}

fn gira_di(a: &Elemento, b: &Elemento) -> f64 {
    a.esce.angle_to(b.entra).abs()
}

/// Un veicolo con il muso a `s` su questo pezzo; prima dell'inizio si suppone una strada dritta.
fn in_posa(e: &Elemento, s: f64, m: &Misure) -> Sagoma {
    let a_terra = |s: f64| {
        let oltre = |d: DVec2, s: f64| DVec3::new(d.x, 0.0, d.y) * s;
        if s < 0.0 {
            e.punto(0.0) + oltre(e.entra, s)
        } else if s > e.lungo {
            e.punto(e.lungo) + oltre(e.esce, s - e.lungo)
        } else {
            e.punto(s)
        }
    };
    let (a, b) = (a_terra(s - m.sbalzo), a_terra(s - m.sbalzo - m.passo));
    let avanti = (piano(a) - piano(b)).normalize_or(e.entra);
    let indietro = m.lungo / 2.0 - m.sbalzo - m.passo / 2.0;
    Sagoma {
        centro: (a + b) * 0.5 - DVec3::new(avanti.x, 0.0, avanti.y) * indietro,
        avanti,
        mezza_lunga: m.lungo / 2.0,
        mezza_larga: m.largo / 2.0 + 0.15,
        alta: m.alto,
        velocita: 0.0,
    }
}

/// Tutto lo spazio che un furgone (o un autobus, dove passa) copre facendo questa curva.
fn spazzata(e: &Elemento) -> Vec<Sagoma> {
    let mut v = passa(e, Mezzo::Furgone, 7.0);
    if e.pesanti {
        v.extend(passa(e, Mezzo::Bus, 7.0));
    }
    v
}

/// Le sagome di un mezzo lungo la curva, fino a `oltre` metri dopo la fine (la coda gira ancora).
fn passa(e: &Elemento, mezzo: Mezzo, oltre: f64) -> Vec<Sagoma> {
    let fine = e.lungo + oltre;
    let n = (fine / 0.9).ceil() as usize;
    (0..=n)
        .map(|k| in_posa(e, fine * k as f64 / n as f64, &mezzo.misure()))
        .collect()
}

/// Due curve vicine: 0 = ci si passa insieme, 1 = nemmeno due furgoni, 2 = no se uno è un camion o un autobus.
fn si_sfiorano(a: &Elemento, b: &Elemento) -> u8 {
    let tocca = |p: &[Sagoma], q: &[Sagoma]| {
        p.iter().any(|x| {
            q.iter()
                .any(|y| x.centro.distance(y.centro) < 12.0 && x.tocca(y))
        })
    };
    let (fa, fb) = (passa(a, Mezzo::Furgone, 2.0), passa(b, Mezzo::Furgone, 2.0));
    if tocca(&fa, &fb) {
        return 1;
    }
    let pesante = |e: &Elemento, f: &[Sagoma]| e.pesanti && tocca(&passa(e, Mezzo::Bus, 2.0), f);
    if pesante(a, &fb) || pesante(b, &fa) {
        2
    } else {
        0
    }
}

/// Curva dolce tra due corsie; `y` segue anche la quota del centro dell'incrocio.
fn curva(da: &Elemento, a: &Elemento, centro: DVec3) -> Vec<DVec3> {
    let (p0, p1) = (da.punto(da.lungo), a.punto(0.0));
    let (d0, d1) = (da.esce, a.entra);
    let corda = piano(p0).distance(piano(p1));
    let gira = d0.angle_to(d1).abs();
    // maniglie che danno quasi un arco di cerchio
    let m = corda * (0.34 + 0.06 * (gira / 1.57).min(1.6));
    let (q0, q3) = (piano(p0), piano(p1));
    let (q1, q2) = (q0 + d0 * m, q3 - d1 * m);
    let n = (corda * (1.0 + gira * 0.1) / 1.1).ceil().clamp(2.0, 40.0) as usize;
    let b = |t: f64| {
        let u = 1.0 - t;
        q0 * (u * u * u) + q1 * (3.0 * u * u * t) + q2 * (3.0 * u * t * t) + q3 * (t * t * t)
    };
    // quanto si passa vicino al centro: lì conta la sua quota
    let t_c = 0.5;
    let passa = (1.0 - b(t_c).distance(piano(centro)) / 6.0).clamp(0.0, 1.0);
    let gobba = (centro.y - (p0.y + p1.y) / 2.0) * passa;
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let q = b(t);
            DVec3::new(
                q.x,
                p0.y + (p1.y - p0.y) * t + gobba * 4.0 * t * (1.0 - t),
                q.y,
            )
        })
        .collect()
}

impl Corsie {
    pub fn nuove(rete: &Rete) -> Self {
        let mut c = Cantiere::nuovo(rete);
        c.taglia();
        c.segnali();
        c.pota();
        let mut e: Vec<Elemento> = Vec::new();
        // corsie: per ogni catena e verso
        let mut di: Vec<[Vec<Vec<u32>>; 2]> = Vec::with_capacity(c.catene.len());
        for i in 0..c.catene.len() {
            let mut v = [Vec::new(), Vec::new()];
            let q = &c.catene[i];
            if q.lunga() > 0.8 {
                for (verso, v) in v.iter_mut().enumerate() {
                    if q.viva[verso] && q.puo(verso) {
                        *v = c.corsie(i, verso, &mut e);
                    }
                }
            }
            if !q.stretta && q.unico == 0 && !v[0].is_empty() && !v[1].is_empty() {
                for (a, b) in v[0][v[0].len() - 1]
                    .iter()
                    .zip(v[1][v[1].len() - 1].iter().rev())
                {
                    if e[*a as usize].corsia && e[*b as usize].corsia {
                        e[*a as usize].rovescio = Some(*b);
                        e[*b as usize].rovescio = Some(*a);
                    }
                }
            }
            di.push(v);
        }
        Self::curve(&c, &di, &mut e);
        Self::spezza(&mut e);
        Self::conflitti(&mut e);
        let mut zone: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, q) in e.iter().enumerate() {
            if q.corsia && !q.rotonda && q.lungo > 14.0 && !q.stretta {
                let mut prima = None;
                for k in 0..=(q.lungo / 40.0) as usize {
                    let p = q.punto(k as f64 * 40.0);
                    let z = zona(p.x, p.z);
                    if prima != Some(z) {
                        zone.entry(z).or_default().push(i as u32);
                        prima = Some(z);
                    }
                }
            }
        }
        for v in zone.values_mut() {
            v.sort_unstable();
            v.dedup();
        }
        Self { elementi: e, zone }
    }

    fn curve(c: &Cantiere, di: &[[Vec<Vec<u32>>; 2]], e: &mut Vec<Elemento>) {
        for (n, bracci) in c.bracci.iter().enumerate() {
            let centro = c.centri[n];
            for (i, capo) in bracci {
                // si arriva al capo 1 nel verso 0, al capo 0 nel verso 1
                let entrano = &di[*i as usize][1 - *capo];
                let quante = entrano.len();
                for (k, da) in entrano.iter().map(|f| f[f.len() - 1]).enumerate() {
                    let da = &da;
                    let mut scelte: Vec<(f64, u32, f32, i8)> = Vec::new();
                    let mut ripiego: Option<(f64, u32, i8)> = None;
                    for (o, oc) in bracci {
                        let escono: Vec<u32> = di[*o as usize][*oc].iter().map(|f| f[0]).collect();
                        if (o, oc) == (i, capo) || escono.is_empty() {
                            continue;
                        }
                        let (d0, d1) = (e[*da as usize].esce, e[escono[0] as usize].entra);
                        // positivo = a destra (z verso sud)
                        let gira = d0.angle_to(d1);
                        let svolta: i8 = if gira > 0.6 {
                            -1
                        } else if gira < -0.6 {
                            1
                        } else {
                            0
                        };
                        let ultima = escono.len() - 1;
                        let verso = match svolta {
                            -1 if k == 0 => 0,
                            1 if k + 1 == quante => ultima,
                            0 => k.min(ultima),
                            _ => usize::MAX,
                        };
                        let meta = escono[verso.min(ultima)];
                        if ripiego.is_none_or(|r| gira.abs() < r.0) {
                            ripiego = Some((gira.abs(), meta, svolta));
                        }
                        if verso == usize::MAX || gira.abs() > 2.5 {
                            continue;
                        }
                        let dritto = if svolta == 0 { 2.6 } else { 1.0 };
                        let peso = attrae(e[meta as usize].tipo).max(0.3) * dritto;
                        scelte.push((gira, meta, peso, svolta));
                    }
                    if scelte.is_empty()
                        && let Some((g, m, s)) = ripiego
                    {
                        scelte.push((g, m, 1.0, s));
                    }
                    // in rotonda e nelle biforcazioni le frecce si mettono solo per uscire
                    for (_, meta, peso, svolta) in scelte {
                        let (a, b) = (&e[*da as usize], &e[meta as usize]);
                        let linea = curva(a, b, centro);
                        let l = a.limite[a.limite.len() - 1].min(b.limite[0]).max(6.0);
                        let mut q = Elemento::da_linea(&linea, &vec![f64::from(l); linea.len()]);
                        q.svolta = if a.rotonda {
                            if b.rotonda { 0 } else { -1 }
                        } else if b.rotonda {
                            0
                        } else {
                            svolta
                        };
                        q.rotonda = a.rotonda && b.rotonda;
                        q.galleria = a.galleria && b.galleria;
                        // un autobus non gira nello stretto
                        q.pesanti =
                            b.pesanti && (gira_di(a, b) < 0.5 || q.lungo / gira_di(a, b) > 8.5);
                        q.tipo = b.tipo;
                        q.strada = b.strada;
                        q.rango = if a.semaforo.is_some() { 12 } else { a.rango };
                        q.quale = a.quale;
                        q.catena = a.catena;
                        q.sinistra = 1.5;
                        q.entra = a.esce;
                        q.esce = b.entra;
                        q.dopo.push((meta, 1.0));
                        let piano_ = q.limite[0];
                        let mio = e.len() as u32;
                        e.push(q);
                        let a = &mut e[*da as usize];
                        a.dopo.push((mio, peso));
                        // chi entra piano in curva rallenta già sulla corsia (la strada dritta resta libera)
                        if a.dopo.len() == 1 && quante == 1 && bracci.len() == 2 {
                            a.frena_prima(piano_);
                        }
                    }
                }
            }
        }
    }

    /// Dove la testa o la coda di una corsia stanno sulla traiettoria di altri (strade che si uniscono di sbieco), quel
    /// pezzo diventa parte dell'incrocio: ci si ferma prima, e si entra solo quando è libero.
    fn spezza(e: &mut Vec<Elemento>) {
        let mut celle: HashMap<(i32, i32), Vec<(u32, Vec3)>> = HashMap::new();
        let cella = |p: DVec3| {
            (
                (p.x / LATO_CELLA).floor() as i32,
                (p.z / LATO_CELLA).floor() as i32,
            )
        };
        let base = e.first().map_or(DVec3::ZERO, |q| q.origine);
        let spazzate: Vec<Vec<Sagoma>> = e
            .iter()
            .map(|q| if q.corsia { Vec::new() } else { spazzata(q) })
            .collect();
        for (i, q) in e.iter().enumerate().filter(|(_, q)| !q.corsia) {
            let n = (q.lungo / 1.2).ceil().max(1.0) as usize;
            for k in 0..=n {
                let p = q.punto(q.lungo * k as f64 / n as f64);
                celle
                    .entry(cella(p))
                    .or_default()
                    .push((i as u32, (p - base).as_vec3()));
            }
        }
        let quante = e.len();
        for l in 0..quante {
            if !e[l].corsia || e[l].stretta || e[l].lungo < 9.0 {
                continue;
            }
            let (mut testa, mut coda) = (0.0f64, e[l].lungo);
            let n = (e[l].lungo / 1.2).ceil() as usize;
            for k in 0..=n {
                let s = e[l].lungo * k as f64 / n as f64;
                // solo vicino ai capi: in mezzo le altre strade stanno per conto loro
                if s > 45.0 && s < e[l].lungo - 45.0 {
                    continue;
                }
                let p = e[l].punto(s);
                let v = (p - base).as_vec3();
                let (cx, cz) = cella(p);
                let tocca = (cx - 1..=cx + 1).any(|x| {
                    (cz - 1..=cz + 1).any(|z| {
                        celle.get(&(x, z)).is_some_and(|c| {
                            c.iter().any(|(i, q)| {
                                let (dx, dz) = (q.x - v.x, q.z - v.z);
                                let c = &e[*i as usize];
                                // un autobus che gira spazza più largo
                                let largo = if !c.pesanti {
                                    VICINI as f32
                                } else if c.entra.dot(c.esce) < 0.9 {
                                    3.4
                                } else {
                                    2.8
                                };
                                dx * dx + dz * dz < largo * largo && (q.y - v.y).abs() < 3.0 && {
                                    c.tornante == 0
                                        && !c.dopo.iter().any(|d| d.0 as usize == l)
                                        && !e[l].dopo.iter().any(|d| d.0 == *i)
                                }
                            })
                        })
                    })
                });
                if tocca {
                    if s < e[l].lungo / 2.0 {
                        testa = s + 1.0;
                    } else {
                        coda = coda.min(s - 1.0);
                    }
                }
            }
            // chi sta fermo alla fine non deve essere sfiorato da chi gira
            let fermo = Misure {
                largo: if e[l].pesanti { 2.5 } else { 1.95 },
                ..Mezzo::Suv.misure()
            };
            let p = e[l].punto(coda);
            let mut vicine: Vec<u32> = Vec::new();
            let (cx, cz) = cella(p);
            let v = (p - base).as_vec3();
            for q in (cx - 1..=cx + 1).flat_map(|x| (cz - 1..=cz + 1).map(move |z| (x, z))) {
                for (i, q) in celle.get(&q).into_iter().flatten() {
                    let c = &e[*i as usize];
                    if !vicine.contains(i)
                        && (q.x - v.x).hypot(q.z - v.z) < 9.0
                        && (q.y - v.y).abs() < 3.0
                        && !c.dopo.iter().any(|d| d.0 as usize == l)
                        && !e[l].dopo.iter().any(|d| d.0 == *i)
                    {
                        vicine.push(*i);
                    }
                }
            }
            for i in &vicine {
                let gira = &spazzate[*i as usize];
                let mut tolti = 0.0;
                while tolti < 12.0 && coda - testa > 9.0 {
                    let io = in_posa(&e[l], coda - 0.6, &fermo);
                    if !gira.iter().any(|g| g.tocca(&io)) {
                        break;
                    }
                    coda -= 0.8;
                    tolti += 0.8;
                }
            }
            if coda - testa < 9.0 {
                // tutta dentro l'incrocio
                if testa > 0.0 || coda < e[l].lungo {
                    e[l].corsia = false;
                    e[l].rango = 255;
                    if let Some(r) = e[l].rovescio.take() {
                        e[r as usize].rovescio = None;
                    }
                }
                continue;
            }
            if coda < e[l].lungo - 0.5 {
                let mut fine = e[l].pezzo_da(coda, e[l].lungo);
                fine.dopo = std::mem::take(&mut e[l].dopo);
                fine.rango = if e[l].semaforo.is_some() {
                    12
                } else {
                    e[l].rango
                };
                let n = e.len() as u32;
                e[l].dopo.push((n, 1.0));
                e.push(fine);
            }
            if testa > 0.5 {
                let mut inizio = e[l].pezzo_da(0.0, testa);
                inizio.rango = 255;
                inizio.dopo.push((l as u32, 1.0));
                let n = e.len() as u32;
                e.push(inizio);
                // chi arrivava sulla corsia adesso arriva sul pezzo nuovo
                for q in e.iter_mut().take(n as usize) {
                    if !q.corsia {
                        for d in q.dopo.iter_mut().filter(|d| d.0 as usize == l) {
                            d.0 = n;
                        }
                    }
                }
            }
            if testa > 0.5 || coda < e[l].lungo - 0.5 {
                let mut m = e[l].pezzo_da(
                    if testa > 0.5 { testa } else { 0.0 },
                    if coda < e[l].lungo - 0.5 {
                        coda
                    } else {
                        e[l].lungo
                    },
                );
                let q = &mut e[l];
                m.corsia = true;
                m.dopo = std::mem::take(&mut q.dopo);
                m.semaforo = q.semaforo;
                m.rovescio = q.rovescio;
                m.passaggi = q
                    .passaggi
                    .iter()
                    .map(|(s, f)| (s - testa, *f))
                    .filter(|(s, _)| *s > 2.0 && *s < m.lungo - 1.0)
                    .collect();
                *q = m;
            }
        }
    }

    /// Cerca gli elementi che si toccano: curve tra loro, e le strade strette con chi arriva di fronte.
    fn conflitti(e: &mut [Elemento]) {
        // campioni ogni metro circa in celle: (elemento, s, punto)
        let mut celle: HashMap<(i32, i32), Vec<(u32, f32, Vec3)>> = HashMap::new();
        let cella = |p: DVec3| {
            (
                (p.x / LATO_CELLA).floor() as i32,
                (p.z / LATO_CELLA).floor() as i32,
            )
        };
        let base = e.first().map_or(DVec3::ZERO, |q| q.origine);
        let conta = |q: &Elemento| !q.corsia || q.stretta || q.lungo < 9.0;
        for (i, q) in e.iter().enumerate().filter(|(_, q)| conta(q)) {
            let n = (q.lungo / 1.2).ceil().max(1.0) as usize;
            for k in 0..=n {
                let s = q.lungo * k as f64 / n as f64;
                let p = q.punto(s);
                celle
                    .entry(cella(p))
                    .or_default()
                    .push((i as u32, s as f32, (p - base).as_vec3()));
            }
        }
        // coppia (a, b) con a < b: estremi su a e su b
        let mut coppie: HashMap<(u32, u32), [f32; 5]> = HashMap::new();
        for ((cx, cz), v) in &celle {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1), (1, -1)] {
                let Some(w) = celle.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for (n, (i, s, p)) in v.iter().enumerate() {
                    for (j, t, q) in &w[if (dx, dz) == (0, 0) { n + 1 } else { 0 }..] {
                        if i == j {
                            continue;
                        }
                        let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z);
                        let d2 = dx * dx + dz * dz;
                        // nei tornanti contano anche corsie più lontane tra loro
                        let largo = if e[*i as usize].tornante > 0 && e[*j as usize].tornante > 0 {
                            4.5
                        } else {
                            4.4
                        };
                        if d2 > largo * largo || dy.abs() > 3.0 {
                            continue;
                        }
                        let ((a, s), (b, t)) = if i < j {
                            ((*i, *s), (*j, *t))
                        } else {
                            ((*j, *t), (*i, *s))
                        };
                        let r = coppie.entry((a, b)).or_insert([s, s, t, t, d2]);
                        *r = [
                            r[0].min(s),
                            r[1].max(s),
                            r[2].min(t),
                            r[3].max(t),
                            r[4].min(d2),
                        ];
                    }
                }
            }
        }
        let mut coppie: Vec<_> = coppie.into_iter().collect();
        coppie.sort_unstable_by_key(|(k, _)| *k);
        for ((a, b), mut r) in coppie {
            let (qa, qb) = (&e[a as usize], &e[b as usize]);
            // versi opposti della stessa strada: solo nei tornanti e nelle strettoie
            let opposti = qa.catena == qb.catena
                && qa.rango == 255
                && qb.rango == 255
                && qa.entra.dot(qb.esce) < 0.0;
            let nel_tornante = opposti && qa.tornante > 0 && qb.tornante > 0;
            let larghi = r[4] > (VICINI * VICINI) as f32;
            let mut solo_pesanti = nel_tornante && qa.tornante.min(qb.tornante) == 2;
            // uno viene dopo l'altro: ci si segue, non ci si scontra
            let in_fila = |x: &Elemento, y: u32| x.dopo.iter().any(|(d, _)| *d == y);
            if in_fila(qa, b) || in_fila(qb, a) {
                continue;
            }
            // stessa corsia di partenza: ci si segue fino al bivio
            if !qa.corsia
                && !qb.corsia
                && qa.catena == qb.catena
                && qa.quale == qb.quale
                && qa.entra.dot(qb.entra) > 0.99
                && qa.origine.distance(qb.origine) < 0.1
            {
                continue;
            }
            // corsie affiancate della stessa strada
            if qa.catena == qb.catena && qa.tratto && qb.tratto && qa.entra.dot(qb.entra) > 0.0 {
                continue;
            }
            // una curva e la corsia da cui parte o in cui arriva un'altra: vale solo per le strade strette
            if larghi && !nel_tornante {
                // le mezzerie non sono vicine, ma chi gira spazza più largo di quanto è largo
                match si_sfiorano(qa, qb) {
                    0 => continue,
                    n => solo_pesanti = n == 2,
                }
                // finché la coda non è uscita del tutto
                r = [0.0, qa.lungo as f32, 0.0, qb.lungo as f32, r[4]];
            }
            let (ca, cb) = (cede(qa, qb), cede(qb, qa));
            let m = 1.0;
            let (la, lb) = (qa.lungo as f32, qb.lungo as f32);
            let nuovo = |altro: u32, r: [f32; 5], l: f32, lm: f32, cedo: bool| Conflitto {
                altro,
                inizio_altro: (r[2] - m).max(0.0),
                fine_altro: (r[3] + m).min(l),
                fine_mio: (r[1] + m).min(lm),
                cedo,
                solo_pesanti,
            };
            let (x, y) = (
                nuovo(b, r, lb, la, ca),
                nuovo(a, [r[2], r[3], r[0], r[1], 0.0], la, lb, cb),
            );
            e[a as usize].conflitti.push(x);
            e[b as usize].conflitti.push(y);
        }
    }
}

/// `a` deve lasciar passare `b`?
fn cede(a: &Elemento, b: &Elemento) -> bool {
    if a.corsia || b.corsia || a.rango == 255 || b.rango == 255 {
        return false; // strettoie: chi arriva prima
    }
    if a.rango != b.rango {
        return a.rango < b.rango;
    }
    let (da, db) = (a.entra, b.entra);
    if da.dot(db) < -0.75 {
        // di fronte: chi gira a sinistra aspetta
        return a.svolta > 0 && b.svolta <= 0;
    }
    if da.dot(db) > 0.9 {
        return a.quale > b.quale;
    }
    // precedenza a destra: b arriva da destra se va verso la mia sinistra
    db.dot(DVec2::new(-da.y, da.x)) < 0.0
}

pub fn zona(x: f64, z: f64) -> (i32, i32) {
    (
        (x / LATO_ZONA).floor() as i32,
        (z / LATO_ZONA).floor() as i32,
    )
}

/// Il centro della strada più vicina, per le prove.
pub fn sulla_strada(rete: &Rete, p: DVec3, margine: f64) -> bool {
    let mut si = false;
    rete.vicini(p.x, p.z, |s, i| {
        if si {
            return;
        }
        let st = &rete.regione.strade[s as usize];
        let (a, b) = rete.segmento(s, i);
        let (t, d) = sg_forme::rete::sul_segmento(DVec2::new(p.x, p.z), a, b);
        let mezza = f64::from(
            st.larghezza_in(i as usize)
                .max(st.larghezza_in(i as usize + 1)),
        ) / 2.0;
        si = d < mezza + margine && (a.y + (b.y - a.y) * t - p.y).abs() < 2.0;
    });
    // l'asfalto riempie anche gli angoli arrotondati tra due strade
    let q = piano(p);
    si || rete.quota_piazza(p.x, p.z, p.y).is_some()
        || rete.raccordi.iter().any(|r| {
            let (k, a, b) = (piano(r.angolo), piano(r.t1), piano(r.t2));
            let lato = |u: DVec2, v: DVec2, w: DVec2| (v - u).perp_dot(w - u);
            let (x, y, z) = (lato(k, a, q), lato(a, b, q), lato(b, k, q));
            let dentro = (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0);
            dentro && q.distance(r.centro) > r.raggio - margine
        })
}
