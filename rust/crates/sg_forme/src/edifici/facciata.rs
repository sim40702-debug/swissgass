//! La composizione delle facciate: assi, piani, finestre, porte, negozi e balconi di ogni lato.

use super::guscio::Vernice;
use super::monumenti::{self, Monumento};
use super::pianta::{Lato, Pianta};
use super::stile::{Balconi, Famiglia, FormaTetto, OSCURI_VARI, Oscuri, Stile, TINTE_PIAZZA};
use crate::caso::Caso;
use crate::forma::lineare;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arco {
    No,
    Tondo,
    Ribassato,
}

/// Che cosa c'è nell'apertura (i numeri sotto 20 sono quelli dello shader `vetro.wesl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tipo {
    /// Due ante con traversi.
    Finestra = 0,
    /// Un'anta sola, piccola.
    Piccola = 1,
    /// Vetro grande senza traversi.
    Moderna = 2,
    Vetrina = 3,
    PortaFinestra = 4,
    /// Vetro da terra a soffitto degli uffici.
    Ufficio = 5,
    /// Portoncino con il vetro.
    PortaVetro = 6,
    /// Vetrata di chiesa.
    Vetrata = 7,
    /// Finestrone opaco dei capannoni.
    Industriale = 8,
    Portone = 20,
    Garage = 21,
    /// Buco senza vetro: arco di portico, cella campanaria, rientranza.
    Vuoto = 22,
    /// Finestra murata: solo la rientranza.
    Cieca = 23,
    /// Balcone rientrato nella facciata, con la porta-finestra in fondo.
    Loggia = 24,
}

impl Tipo {
    pub fn di_vetro(self) -> bool {
        (self as u8) < 20
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scuro {
    No,
    Aperto,
    /// Una sola anta aperta.
    Mezzo,
    Chiuso,
    /// Ante accostate, aperte di tanti gradi.
    Accostato(f32),
    /// Tapparella abbassata di una parte (0-1).
    Tapparella(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Apertura {
    pub s: [f32; 2],
    pub y: [f32; 2],
    pub arco: Arco,
    pub tipo: Tipo,
    /// Quanto è rientrata.
    pub fondo: f32,
    pub scuro: Scuro,
    /// Cornice larga così (0 = niente) e timpano sopra.
    pub cornice: f32,
    pub timpano: bool,
    /// Mensola di cornice sopra l'architrave.
    pub cimasa: bool,
    pub davanzale: bool,
    /// Colore delle ante se non è quello della casa.
    pub tinta_scuri: Option<[f32; 3]>,
    /// Pannello colorato tra questa finestra e quella di sotto.
    pub pannello: bool,
    pub fiori: bool,
    /// Asse e piano: da qui nasce la luce della stanza.
    pub seme: u8,
    /// Quota del pavimento della stanza.
    pub pavimento: f32,
    /// Stanza dietro: quanto continua a sinistra e a destra dell'apertura.
    pub stanza: [f32; 2],
    /// Negozio: numero dell'insegna.
    pub negozio: Option<u8>,
}

impl Apertura {
    pub fn larga(&self) -> f32 {
        self.s[1] - self.s[0]
    }
    pub fn mezzo(&self) -> f32 {
        (self.s[0] + self.s[1]) / 2.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parapetto {
    Ferro,
    Pieno,
    Legno,
}

#[derive(Clone, Copy, Debug)]
pub struct Balcone {
    pub s: [f32; 2],
    pub y: f32,
    pub profondo: f32,
    pub tipo: Parapetto,
    pub mensole: bool,
    pub tenda: bool,
    pub seme: u8,
}

/// Insegna sopra la vetrina.
#[derive(Clone, Copy, Debug)]
pub struct Insegna {
    pub s: [f32; 2],
    pub y: [f32; 2],
    pub numero: u8,
    pub tenda: bool,
    pub bandiera: bool,
}

/// Un piano: quota del pavimento e del soffitto.
#[derive(Clone, Copy, Debug)]
pub struct Piano {
    pub y: [f32; 2],
    /// 0 = piano terra, negativi sotto, positivi sopra.
    pub numero: i32,
}

/// Una parete da disegnare: un lato della pianta, o il muro in fondo a un portico.
#[derive(Clone, Debug)]
pub struct Facciata {
    pub lato: usize,
    /// Quanto è arretrata rispetto al contorno.
    pub indietro: f32,
    /// Tratti della parete con la quota da cui partono.
    pub tratti: Vec<[f32; 3]>,
    pub cima: f32,
    pub fasce: Vec<f32>,
    pub aperture: Vec<Apertura>,
    pub balconi: Vec<Balcone>,
    pub insegne: Vec<Insegna>,
    pub principale: bool,
    pub seme: u8,
    /// Un fronte molto lungo si legge come più case affiancate: fine del pezzo (m) e tinta rispetto al muro.
    pub sezioni: Vec<(f32, [f32; 3])>,
    /// Finestre in fila e piani per la vista da lontano.
    pub campate: u8,
    pub piani: u8,
}

pub const PORTICO_PROFONDO: f32 = 3.2;
pub const PORTICO_ALTO: f32 = 4.0;
const PORTICO_CAMPATA: f32 = 4.2;
pub const PILASTRO: f32 = 0.7;

/// Campate di un portico lungo `l`: le stesse della fisica.
pub fn campate_portico(l: f32) -> usize {
    ((l / PORTICO_CAMPATA + 0.5).floor() as usize).max(1)
}

/// Lo stesso miscuglio di `vetro.wesl` e `casa.wesl`: la luce di una stanza non cambia con la distanza.
pub fn seme_finestra(facciata: u8, asse: u32, piano: u32) -> u8 {
    let mut h = facciata as u32 + asse * 59 + piano * 197;
    h = h.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    ((h >> 22) ^ h) as u8
}

/// I piani della casa, dal più basso.
pub fn piani(s: &Stile, terra: f32, sotto: f32, cima: f32) -> Vec<Piano> {
    let mut v = Vec::new();
    // seminterrati verso valle
    let mut y = terra;
    let mut n = 0;
    while y - sotto > 2.3 && n > -4 {
        n -= 1;
        v.push(Piano {
            y: [y - s.alto_piano, y],
            numero: n,
        });
        y -= s.alto_piano;
    }
    v.reverse();
    let alto = cima - terra;
    let resto = alto - s.alto_terra;
    if resto < s.alto_piano * 0.62 {
        v.push(Piano {
            y: [terra, cima],
            numero: 0,
        });
        return v;
    }
    let quanti = (resto / s.alto_piano).round().max(1.0);
    // si aggiusta l'altezza dei piani; quello che avanza va al piano terra
    let h = (resto / quanti).min(s.alto_piano * 1.12);
    let y0 = cima - h * quanti;
    v.push(Piano {
        y: [terra, y0],
        numero: 0,
    });
    for k in 0..quanti as i32 {
        v.push(Piano {
            y: [y0 + h * k as f32, y0 + h * (k + 1) as f32],
            numero: k + 1,
        });
    }
    v
}

#[derive(Clone, Copy, Debug)]
struct Asse {
    s: f32,
    /// 0 stanza, 1 bagno, 2 niente.
    genere: u8,
}

/// Assi delle finestre con un ritmo: mai una griglia uniforme sulle facciate principali.
fn assi(l: f32, larga: f32, minimo: f32, st: &Stile, principale: bool, c: &mut Caso) -> Vec<Asse> {
    let margine = (minimo * 0.5 + 0.15).max(larga * 0.5 + 0.45);
    let utile = l - 2.0 * margine;
    if l < larga + 0.9 {
        return Vec::new();
    }
    if utile < minimo {
        return vec![Asse {
            s: l / 2.0,
            genere: 0,
        }];
    }
    let passo = st.passo.max(minimo);
    let n = (utile / passo).round().max(1.0) as usize + 1;
    let mut salti = vec![1.0f32; n - 1];
    let medio = utile / (n - 1) as f32;
    let spazio = (minimo / medio).min(1.0);
    if n >= 4 && spazio < 0.93 {
        match c.intero(4) {
            // a coppie
            0 => salti
                .iter_mut()
                .enumerate()
                .for_each(|(i, s)| *s = if i % 2 == 0 { spazio.max(0.74) } else { 1.35 }),
            // centro largo
            1 => {
                let m = n - 1;
                salti[(m - 1) / 2] = 1.3;
                salti[m / 2] = 1.3;
            }
            // ali strette
            2 => {
                let m = n - 1;
                salti[0] = spazio.max(0.78);
                salti[m - 1] = spazio.max(0.78);
            }
            _ => {}
        }
        // coppie simmetriche anche con un numero dispari di salti
        let m = salti.len();
        for i in 0..m / 2 {
            salti[m - 1 - i] = salti[i];
        }
    }
    let somma: f32 = salti.iter().sum();
    let mut s = margine;
    let mut v = vec![s];
    for k in &salti {
        s += k * utile / somma;
        v.push(s);
    }
    v.into_iter()
        .map(|s| {
            let r = c.uno();
            let genere = if principale || st.disordine < 0.01 {
                if r < st.disordine * 0.25 { 1 } else { 0 }
            } else if r < st.disordine * 0.5 {
                2
            } else if r < st.disordine * 0.5 + 0.22 {
                1
            } else {
                0
            };
            let storta = st.disordine > 0.45;
            Asse {
                s: if storta { s + c.tra(-0.25, 0.25) } else { s },
                genere,
            }
        })
        .collect()
}

fn scuro(st: &Stile, c: &mut Caso, sotto_balcone: bool) -> Scuro {
    let r = c.uno();
    match st.oscuri {
        Oscuri::Nessuno => Scuro::No,
        Oscuri::Persiane => {
            if r < 0.62 || sotto_balcone && r < 0.8 {
                Scuro::Aperto
            } else if r < 0.76 {
                Scuro::Chiuso
            } else if r < 0.94 {
                Scuro::Accostato(c.tra(14.0, 60.0))
            } else {
                Scuro::Mezzo
            }
        }
        Oscuri::Tapparelle => {
            if r < 0.5 {
                Scuro::Tapparella(0.08)
            } else if r < 0.62 {
                Scuro::Tapparella(1.0)
            } else {
                Scuro::Tapparella(c.tra(0.15, 0.75))
            }
        }
    }
}

pub struct Regole<'a> {
    pub stile: &'a Stile,
    pub pianta: &'a Pianta,
    pub piani: &'a [Piano],
    pub cima: f32,
    pub id: u64,
    pub ingresso: Option<usize>,
    pub monumento: Option<Monumento>,
}

pub fn base_apertura(s: [f32; 2], y: [f32; 2], tipo: Tipo) -> Apertura {
    Apertura {
        s,
        y,
        arco: Arco::No,
        tipo,
        fondo: 0.18,
        scuro: Scuro::No,
        cornice: 0.0,
        timpano: false,
        cimasa: false,
        davanzale: false,
        tinta_scuri: None,
        pannello: false,
        fiori: false,
        seme: 0,
        pavimento: y[0],
        stanza: [1.2, 1.2],
        negozio: None,
    }
}

impl Regole<'_> {
    /// Il punto alla quota `y` sta fuori terra e non è coperto dalla casa attaccata?
    fn libera(&self, l: &Lato, s: [f32; 2], y: [f32; 2], porta: bool) -> bool {
        let margine = if porta { -0.5 } else { 0.35 };
        s[0] > 0.2
            && s[1] < l.l - 0.2
            && l.terra(s[0]).max(l.terra(s[1])) + margine < y[0]
            && l.copertura(s[0] - 0.4, s[1] + 0.4) < y[0] - 0.3
            && y[1] < self.cima - 0.12
    }

    /// Facciate di un lato (due se c'è il portico: sopra e in fondo).
    pub fn lato(&self, i: usize) -> Vec<Facciata> {
        let l = &self.pianta.lati[i];
        let st = self.stile;
        let c = &mut Caso::nuovo(self.id.wrapping_add(i as u64 * 7717));
        let seme = c.u32() as u8;
        let vista = l.strada < 14.0;
        let principale = self.ingresso == Some(i) || vista && l.l > 5.0;
        let giu = l.terra_min() - 0.7;
        let mut tratti = vec![[0.0, l.l, giu]];
        // accanto a un portico il muro parte da sopra: lì sotto si passa
        let (pr, dp) = (self.pianta.prima(i), self.pianta.dopo(i));
        let mut archi_laterali = Vec::new();
        for (k, inizio) in [(pr, true), (dp, false)] {
            if let Some(y) = self.pianta.lati[k].portico
                && l.portico.is_none()
            {
                let d = PORTICO_PROFONDO.min(l.l);
                let (s0, s1) = if inizio { (0.0, d) } else { (l.l - d, l.l) };
                if let Some(t) = tratti
                    .iter_mut()
                    .find(|t| t[0] <= s0 + 1e-3 && t[1] >= s1 - 1e-3)
                {
                    if inizio { t[0] = s1 } else { t[1] = s0 }
                }
                let libero = l.copertura(s0, s1) < y + 1.0;
                tratti.push([s0, s1, if libero { y - 0.7 } else { y + PORTICO_ALTO }]);
                if libero && d > 2.0 {
                    let (a, b) = if inizio {
                        (PILASTRO, d - 0.15)
                    } else {
                        (l.l - d + 0.15, l.l - PILASTRO)
                    };
                    let r = (b - a) / 2.0;
                    let mut q =
                        base_apertura([a, b], [y - 0.6, (y + 2.3 + r).min(y + 3.75)], Tipo::Vuoto);
                    q.arco = Arco::Tondo;
                    q.fondo = 0.5;
                    archi_laterali.push(q);
                }
            }
        }
        tratti.retain(|t| t[1] - t[0] > 0.02);
        tratti.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut f = Facciata {
            lato: i,
            indietro: 0.0,
            tratti,
            cima: self.cima,
            fasce: self.piani.iter().map(|p| p.y[0]).collect(),
            aperture: archi_laterali,
            balconi: Vec::new(),
            insegne: Vec::new(),
            principale,
            seme,
            sezioni: Vec::new(),
            campate: 0,
            piani: self.piani.iter().filter(|p| p.numero >= 0).count() as u8,
        };
        if let Some(y) = l.portico {
            return self.con_portico(l, f, y, c);
        }
        if let Some(m) = self.monumento
            && monumenti::componi(
                m,
                l,
                &mut f,
                self.piani,
                self.cima,
                self.ingresso == Some(i),
            )
        {
            return vec![f];
        }
        match st.famiglia {
            Famiglia::Rudere => {}
            Famiglia::Capannone => self.capannone(l, &mut f, c),
            Famiglia::Chiesa => self.chiesa(l, &mut f, c),
            Famiglia::Campanile => self.campanile(l, &mut f),
            Famiglia::Garage => self.garage(l, &mut f, c),
            _ => {
                self.civile(l, &mut f, c, 0);
                self.dividi(l, &mut f, c);
            }
        }
        vec![f]
    }

    fn con_portico(&self, l: &Lato, mut sopra: Facciata, y: f32, c: &mut Caso) -> Vec<Facciata> {
        let n = campate_portico(l.l);
        let passo = l.l / n as f32;
        sopra.tratti = vec![[0.0, l.l, y - 0.7]];
        let tondo = c.capita(0.75);
        for k in 0..n {
            let (a, b) = (
                passo * k as f32 + PILASTRO / 2.0,
                passo * (k + 1) as f32 - PILASTRO / 2.0,
            );
            if b - a < 0.8 {
                continue;
            }
            let mut q = base_apertura([a, b], [y - 0.6, y + 3.72], Tipo::Vuoto);
            q.arco = if tondo { Arco::Tondo } else { Arco::Ribassato };
            q.fondo = PILASTRO;
            sopra.aperture.push(q);
        }
        sopra.fasce.retain(|q| *q > y + PORTICO_ALTO + 1.5);
        sopra.fasce.insert(0, y + PORTICO_ALTO);
        sopra.fasce.insert(0, y - 0.7);
        self.civile(l, &mut sopra, c, 1);
        self.dividi(l, &mut sopra, c);
        // il muro in fondo, con i negozi
        let mut dietro = Facciata {
            indietro: PORTICO_PROFONDO,
            tratti: vec![[0.0, l.l, y - 0.3]],
            cima: y + PORTICO_ALTO,
            fasce: vec![y - 0.3],
            aperture: Vec::new(),
            balconi: Vec::new(),
            insegne: Vec::new(),
            campate: 0,
            piani: 1,
            ..sopra.clone()
        };
        self.negozi(l, &mut dietro, y + 0.05, y + PORTICO_ALTO, c, true);
        vec![sopra, dietro]
    }

    /// Un isolato dell'Ottocento è una fila di case: i fronti lunghi cambiano tinta dove non ci sono aperture.
    fn dividi(&self, l: &Lato, f: &mut Facciata, c: &mut Caso) {
        let vecchia = matches!(self.stile.famiglia, Famiglia::Palazzo | Famiglia::Popolare);
        if !vecchia || l.l < 25.0 || f.piani < 3 {
            return;
        }
        let n = (l.l / c.tra(13.0, 18.0)).round().clamp(2.0, 6.0) as usize;
        let (mut sezioni, mut scuri) = (Vec::new(), Vec::new());
        let libero = |s: f32| {
            f.aperture.iter().all(|a| {
                // le ante aperte vogliono posto, le vetrine no
                let m = if a.tipo.di_vetro() && a.tipo != Tipo::Vetrina {
                    0.65
                } else {
                    0.12
                };
                s < a.s[0] - m || s > a.s[1] + m
            }) && f
                .balconi
                .iter()
                .all(|b| s < b.s[0] - 0.1 || s > b.s[1] + 0.1)
                && f.insegne.iter().all(|i| s < i.s[0] || s > i.s[1])
        };
        let mut prima = 0usize;
        for k in 0..n {
            let fine = if k + 1 == n {
                Some(l.l)
            } else {
                let voluta = l.l * (k + 1) as f32 / n as f32;
                (0..44)
                    .map(|i| voluta + (i / 2) as f32 * 0.2 * if i % 2 == 0 { 1.0 } else { -1.0 })
                    .find(|s| libero(*s))
            };
            let Some(fine) = fine else { continue };
            // mai la stessa tinta due volte di fila; il primo pezzo tiene quella della casa
            let mult = if sezioni.is_empty() {
                [1.0; 3]
            } else {
                prima = (prima + 1 + c.intero(TINTE_PIAZZA.len() - 1)) % TINTE_PIAZZA.len();
                let v = lineare(TINTE_PIAZZA[prima]);
                std::array::from_fn(|i| v[i] * 0.92 / self.stile.tinta_muro[i].max(0.05))
            };
            // anche le persiane cambiano colore da una casa all'altra
            if !sezioni.is_empty() {
                let da = sezioni.last().map_or(0.0, |s: &(f32, [f32; 3])| s.0);
                scuri.push((da, fine, lineare(*c.scegli(&OSCURI_VARI))));
            }
            sezioni.push((fine, mult));
        }
        if sezioni.len() < 2 {
            return;
        }
        for (da, fine, v) in scuri {
            for a in f
                .aperture
                .iter_mut()
                .filter(|a| a.mezzo() > da && a.mezzo() < fine)
            {
                a.tinta_scuri = Some(v);
            }
        }
        f.sezioni = sezioni;
    }

    /// Negozi affiancati su tutto il lato.
    fn negozi(
        &self,
        l: &Lato,
        f: &mut Facciata,
        y: f32,
        soffitto: f32,
        c: &mut Caso,
        portico: bool,
    ) {
        let n = ((l.l - 0.6) / c.tra(3.3, 4.3)).round().max(1.0) as usize;
        let passo = (l.l - 0.6) / n as f32;
        let alta = (soffitto - y - 0.95).min(2.75);
        let casa = if n > 2 { c.intero(n) } else { usize::MAX };
        let mut numero = 0u8;
        let mut restano = 0;
        let mut inizio = 0.0;
        let arco = self.stile.famiglia == Famiglia::Palazzo && c.capita(0.35) && !portico;
        for k in 0..n {
            let (a, b) = (
                0.3 + passo * k as f32 + 0.28,
                0.3 + passo * (k + 1) as f32 - 0.28,
            );
            let libera = l.copertura(a, b) < y;
            if k == casa {
                restano = 0;
                let m = (a + b) / 2.0;
                let mut q = base_apertura([m - 0.75, m + 0.75], [y, y + alta], Tipo::Portone);
                q.fondo = 0.3;
                q.arco = if arco { Arco::Tondo } else { Arco::No };
                q.cornice = 0.16;
                if libera {
                    f.aperture.push(q);
                }
                continue;
            }
            if restano == 0 {
                numero = c.u32() as u8;
                restano = if k + 1 < n && k + 1 != casa && c.capita(0.35) {
                    2
                } else {
                    1
                };
                inizio = a;
            }
            restano -= 1;
            let ingresso = restano == 0;
            let terra = if portico {
                y
            } else {
                l.terra(a).max(l.terra(b))
            };
            if libera && terra < y + 0.4 {
                let mut q = base_apertura([a, b], [y + 0.02, y + alta], Tipo::Vetrina);
                q.fondo = 0.22;
                q.pavimento = y;
                q.arco = if arco { Arco::Ribassato } else { Arco::No };
                q.negozio = Some(numero);
                // il bit basso dice allo shader da che parte sta la porta (o che non c'è)
                q.seme = if ingresso { numero | 1 } else { numero & !1 };
                q.stanza = [
                    if a > inizio + 0.1 { passo } else { 0.25 },
                    if ingresso { 0.25 } else { passo },
                ];
                f.aperture.push(q);
                if ingresso {
                    f.insegne.push(Insegna {
                        s: [inizio, b],
                        y: [y + alta + 0.16, (y + alta + 0.76).min(soffitto - 0.1)],
                        numero,
                        tenda: !portico && c.capita(0.3),
                        bandiera: !portico && c.capita(0.3),
                    });
                }
            }
        }
    }

    /// Case, palazzi, condomini e uffici. `da` = primo piano da comporre.
    fn civile(&self, l: &Lato, f: &mut Facciata, c: &mut Caso, da: i32) {
        let st = self.stile;
        let f_attico = st.tetto != FormaTetto::Piatto;
        let [larga, alta, davanzale] = st.finestra;
        // le ante aperte hanno bisogno di posto sul muro
        let minimo = if st.oscuri == Oscuri::Persiane {
            larga * 2.0 + 0.22
        } else {
            larga + 0.55
        };
        let assi = assi(l.l, larga, minimo, st, f.principale, c);
        f.campate = assi.len() as u8;
        let centro = assi
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (a.1.s - l.l / 2.0)
                    .abs()
                    .total_cmp(&(b.1.s - l.l / 2.0).abs())
            })
            .map(|v| v.0);
        let ingresso = self.ingresso == Some(l_indice(f));
        let ultimo = self.piani.last().map_or(0, |p| p.numero);
        let affaccio = l.strada < 9.0 && l.l > 4.4 && l.terra_max() - l.terra_min() < 1.1;
        let tipo = match st.famiglia {
            Famiglia::Uffici => Tipo::Ufficio,
            Famiglia::Villa | Famiglia::Condominio => Tipo::Moderna,
            _ => Tipo::Finestra,
        };
        let nobile = if da > 0 { da } else { 1 };
        // la scala comune dei condomini: una striscia di vetro da terra al tetto
        let scala = (st.famiglia == Famiglia::Condominio
            && f.principale
            && ultimo >= 3
            && assi.len() >= 4
            && c.capita(0.6))
        .then(|| if c.capita(0.5) { assi.len() / 2 } else { 1 });
        // quali assi hanno il balcone, uguali a ogni piano nei condomini
        let con_balcone: Vec<bool> = (0..assi.len())
            .map(|i| {
                f.principale
                    && match st.balconi {
                        Balconi::Nessuno => false,
                        Balconi::Ferro => Some(i) == centro || c.capita(st.quanti_balconi * 0.25),
                        _ => c.capita(st.quanti_balconi * 0.65),
                    }
            })
            .collect();
        for p in self
            .piani
            .iter()
            .filter(|p| p.numero >= da || p.numero < 0 && da == 0)
        {
            let [y0, y1] = p.y;
            let h = y1 - y0;
            let terra = p.numero == 0;
            if terra && st.negozi && affaccio && (ultimo > 0 || h > 3.4) && f.principale && h > 3.0
            {
                self.negozi(l, f, l.terra_max().max(y0 - 0.6) + 0.06, y1, c, false);
                continue;
            }
            // il garage nelle ville e il portone
            let mut occupati: Vec<[f32; 2]> = Vec::new();
            if terra && ingresso {
                let s = centro.map_or(l.l / 2.0, |i| assi[i].s);
                let (w, k) = match st.famiglia {
                    Famiglia::Palazzo => (1.7, 2.75),
                    Famiglia::Popolare => (1.25, 2.4),
                    Famiglia::Rustico => (0.95, 1.95),
                    Famiglia::Condominio | Famiglia::Uffici => (2.2, 2.4),
                    _ => (1.05, 2.15),
                };
                let y = y0.max(l.terra(s) + 0.03);
                let q = [s - w / 2.0, s + w / 2.0];
                if y + k < y1 - 0.1
                    && l.copertura(q[0], q[1]) < y
                    && q[0] > 0.15
                    && q[1] < l.l - 0.15
                {
                    let vetro = matches!(st.famiglia, Famiglia::Condominio | Famiglia::Uffici);
                    let mut a = base_apertura(
                        q,
                        [y, y + k],
                        if vetro {
                            Tipo::PortaVetro
                        } else {
                            Tipo::Portone
                        },
                    );
                    a.fondo = if st.famiglia == Famiglia::Palazzo {
                        0.35
                    } else {
                        0.22
                    };
                    a.arco = match st.famiglia {
                        Famiglia::Palazzo if c.capita(0.6) => Arco::Tondo,
                        Famiglia::Popolare | Famiglia::Paese if c.capita(0.35) => Arco::Ribassato,
                        _ => Arco::No,
                    };
                    a.cornice = if st.cornici.is_some() { 0.17 } else { 0.0 };
                    a.seme = 255;
                    f.aperture.push(a);
                    occupati.push([q[0] - 0.5, q[1] + 0.5]);
                }
                if matches!(st.famiglia, Famiglia::Villa | Famiglia::Condominio)
                    && l.l > 8.0
                    && c.capita(0.55)
                {
                    let quanti = if st.famiglia == Famiglia::Condominio {
                        ((l.l - 6.0) / 3.6).clamp(1.0, 4.0) as usize
                    } else {
                        1
                    };
                    for k in 0..quanti {
                        let a = 0.6 + k as f32 * 2.95;
                        let q = [a, a + 2.55];
                        let y = l.terra(a).max(l.terra(a + 2.5)) + 0.02;
                        if y + 2.2 < y1
                            && (y - y0).abs() < 0.8
                            && l.copertura(q[0], q[1]) < y
                            && occupati.iter().all(|o| q[1] < o[0] || q[0] > o[1])
                        {
                            let mut a = base_apertura(q, [y, y + 2.15], Tipo::Garage);
                            a.fondo = 0.25;
                            f.aperture.push(a);
                            occupati.push([q[0] - 0.4, q[1] + 0.4]);
                        }
                    }
                }
            }
            for (i, asse) in assi.iter().enumerate() {
                if asse.genere == 2
                    || occupati
                        .iter()
                        .any(|o| asse.s + larga / 2.0 > o[0] && asse.s - larga / 2.0 < o[1])
                {
                    continue;
                }
                let bagno = asse.genere == 1;
                if scala == Some(i) && p.numero > 0 {
                    let mut a = base_apertura(
                        [asse.s - 0.55, asse.s + 0.55],
                        [y0 + 0.12, y1 - 0.2],
                        Tipo::Ufficio,
                    );
                    if self.libera(l, a.s, a.y, false) {
                        a.pavimento = y0;
                        a.seme = seme_finestra(f.seme, i as u32, (p.numero + 4) as u32);
                        a.pannello = true;
                        f.aperture.push(a);
                    }
                    continue;
                }
                let cc = &mut Caso::nuovo(
                    self.id
                        ^ ((l_indice(f) as u64) << 40)
                        ^ ((i as u64) << 20)
                        ^ (p.numero as u64 & 0xff) << 8,
                );
                let alto = p.numero == ultimo && ultimo >= 2 && f_attico;
                // il piano nobile è il più alto, l'ultimo il più basso
                let spinta = match st.famiglia {
                    Famiglia::Palazzo if p.numero == nobile => 1.12,
                    Famiglia::Palazzo | Famiglia::Popolare if alto => 0.78,
                    _ => 1.0,
                };
                let (mut w, mut k) = (larga, (alta * spinta).min(h - davanzale - 0.32));
                let mut sotto = y0 + davanzale;
                let mut t = tipo;
                if bagno {
                    w = (larga * 0.6).max(0.5);
                    k = (alta * 0.62).max(0.55);
                    sotto = y0 + davanzale + alta - k - 0.05;
                    t = if tipo == Tipo::Finestra {
                        Tipo::Piccola
                    } else {
                        Tipo::Moderna
                    };
                }
                if st.famiglia == Famiglia::Rustico {
                    t = if larga < 0.7 {
                        Tipo::Piccola
                    } else {
                        Tipo::Finestra
                    };
                }
                let balcone = con_balcone[i]
                    && p.numero > 0
                    && !bagno
                    && (st.balconi != Balconi::Ferro || p.numero == nobile || Some(i) == centro);
                let mut a =
                    base_apertura([asse.s - w / 2.0, asse.s + w / 2.0], [sotto, sotto + k], t);
                if balcone {
                    a.y[0] = y0 + 0.06;
                    a.tipo = Tipo::PortaFinestra;
                    if st.balconi != Balconi::Ferro {
                        let largo = (w * 1.25).max(1.3).min(minimo.max(1.3));
                        a.s = [asse.s - largo / 2.0, asse.s + largo / 2.0];
                    }
                }
                let loggia = balcone && st.balconi == Balconi::Logge;
                if loggia {
                    let m = (st.passo * 0.5 - 0.25).clamp(1.2, 1.7);
                    a.s = [asse.s - m, asse.s + m];
                    a.y = [y0 + 0.05, y1 - 0.3];
                    a.tipo = Tipo::Loggia;
                }
                if !self.libera(l, a.s, a.y, false) || k < 0.45 {
                    continue;
                }
                a.pavimento = y0;
                a.seme = seme_finestra(f.seme, i as u32, (p.numero + 4) as u32);
                let prima = if i > 0 {
                    asse.s - assi[i - 1].s
                } else {
                    asse.s * 2.0
                };
                let dopo = if i + 1 < assi.len() {
                    assi[i + 1].s - asse.s
                } else {
                    (l.l - asse.s) * 2.0
                };
                a.stanza = [
                    (prima / 2.0 - w / 2.0).clamp(0.15, 2.4),
                    (dopo / 2.0 - w / 2.0).clamp(0.15, 2.4),
                ];
                a.fondo = match st.famiglia {
                    Famiglia::Rustico => 0.3,
                    Famiglia::Palazzo | Famiglia::Paese => 0.22,
                    Famiglia::Uffici => 0.12,
                    _ => 0.17,
                };
                a.davanzale = !balcone && t != Tipo::Ufficio;
                a.pannello = st.pannelli.is_some() && !balcone && !bagno;
                if !bagno {
                    a.scuro = scuro(st, cc, balcone);
                }
                if let Some((largo, _)) = st.cornici {
                    a.cornice = largo;
                    a.cimasa = st.famiglia == Famiglia::Palazzo && p.numero == nobile && !bagno;
                    a.timpano = st.famiglia == Famiglia::Palazzo
                        && p.numero == nobile
                        && !bagno
                        && !self.id.is_multiple_of(3);
                }
                if st.famiglia == Famiglia::Palazzo
                    && self.id.is_multiple_of(5)
                    && p.numero == nobile
                    && !bagno
                {
                    a.arco = Arco::Tondo;
                    a.timpano = false;
                    if a.scuro != Scuro::No {
                        a.scuro = Scuro::No;
                    }
                }
                a.fiori = a.davanzale
                    && !bagno
                    && st.oscuri == Oscuri::Persiane
                    && f.principale
                    && p.numero > 0
                    && cc.capita(0.2);
                if loggia {
                    a.fondo = 1.2;
                    a.cornice = 0.0;
                }
                f.aperture.push(a);
                if !balcone || loggia {
                    continue;
                }
                let m = match st.balconi {
                    Balconi::Ferro => a.larga() / 2.0 + 0.32,
                    _ => (st.passo * 0.5 - 0.12).min(prima.min(dopo) * 0.5 - 0.04),
                };
                let s = [(asse.s - m).max(0.25), (asse.s + m).min(l.l - 0.25)];
                let tipo = match st.balconi {
                    Balconi::Pieno => Parapetto::Pieno,
                    Balconi::Legno => Parapetto::Legno,
                    _ => Parapetto::Ferro,
                };
                if l.copertura(s[0] - 0.6, s[1] + 0.6) > y0 - 1.0 {
                    continue;
                }
                let lungo = !matches!(st.balconi, Balconi::Ferro);
                f.balconi.push(Balcone {
                    s,
                    y: y0 + 0.04,
                    profondo: match st.balconi {
                        Balconi::Ferro => 0.75,
                        Balconi::Legno => 1.0,
                        _ => 1.35,
                    },
                    tipo,
                    mensole: !lungo || st.balconi == Balconi::Legno,
                    tenda: lungo && st.balconi != Balconi::Legno && cc.capita(0.16),
                    seme: cc.u32() as u8,
                });
            }
        }
        // balconi vicini alla stessa quota diventano uno solo
        if !matches!(st.balconi, Balconi::Ferro) {
            f.balconi
                .sort_by(|a, b| a.y.total_cmp(&b.y).then(a.s[0].total_cmp(&b.s[0])));
            let mut uniti: Vec<Balcone> = Vec::with_capacity(f.balconi.len());
            for b in f.balconi.drain(..) {
                match uniti.last_mut() {
                    Some(u)
                        if (u.y - b.y).abs() < 0.01
                            && b.s[0] - u.s[1] < 0.5
                            && b.s[1] - u.s[0] < 11.0 =>
                    {
                        u.s[1] = b.s[1];
                        u.tenda |= b.tenda;
                    }
                    _ => uniti.push(b),
                }
            }
            f.balconi = uniti;
        }
    }

    fn capannone(&self, l: &Lato, f: &mut Facciata, c: &mut Caso) {
        let st = self.stile;
        let n = ((l.l - 1.0) / st.passo).floor() as usize;
        if n == 0 {
            return;
        }
        f.campate = n as u8;
        let passo = l.l / n as f32;
        let alto = self.cima - l.terra_max();
        for i in 0..n {
            let m = passo * (i as f32 + 0.5);
            let y = l.terra(m) + 0.05;
            let portone = f.principale && (i % 3 == 1 || n < 3) && alto > 3.4;
            if portone {
                let w = (passo - 0.9).min(4.0);
                let k = (alto - 0.9).clamp(2.4, 4.4);
                let mut a = base_apertura([m - w / 2.0, m + w / 2.0], [y, y + k], Tipo::Garage);
                a.fondo = 0.2;
                if self.libera(l, a.s, a.y, true) && l.terra(a.s[0]).max(l.terra(a.s[1])) < y + 0.4
                {
                    f.aperture.push(a);
                }
            } else {
                let w = (passo - 0.8).min(st.finestra[0]);
                let mut a = base_apertura(
                    [m - w / 2.0, m + w / 2.0],
                    [self.cima - 1.0 - st.finestra[1], self.cima - 1.0],
                    Tipo::Industriale,
                );
                a.fondo = 0.1;
                a.pavimento = y;
                a.seme = seme_finestra(f.seme, i as u32, 4);
                if self.libera(l, a.s, a.y, false) {
                    f.aperture.push(a);
                }
            }
            if self.ingresso == Some(f.lato) && i == 0 && passo > 3.0 {
                let mut a = base_apertura(
                    [m - passo * 0.5 + 0.5, m - passo * 0.5 + 1.5],
                    [y, y + 2.1],
                    Tipo::Portone,
                );
                a.fondo = 0.1;
                if self.libera(l, a.s, a.y, true)
                    && f.aperture
                        .iter()
                        .all(|b| b.s[0] > a.s[1] + 0.1 || b.s[1] < a.s[0] - 0.1 || b.y[0] > a.y[1])
                {
                    f.aperture.push(a);
                }
            }
        }
        let _ = c;
    }

    fn chiesa(&self, l: &Lato, f: &mut Facciata, c: &mut Caso) {
        let alto = self.cima - l.terra_max();
        if self.ingresso == Some(f.lato) {
            // la facciata: portale, occhio o finestrone, due nicchie se c'è posto
            let m = l.l / 2.0;
            let y = l.terra(m) + 0.35;
            let w = (l.l * 0.22).clamp(1.2, 2.2);
            let mut a = base_apertura(
                [m - w / 2.0, m + w / 2.0],
                [y, y + (w * 1.75).min(alto * 0.5)],
                Tipo::Portone,
            );
            a.fondo = 0.45;
            a.cornice = 0.28;
            a.timpano = true;
            a.arco = if c.capita(0.5) { Arco::Tondo } else { Arco::No };
            a.seme = 255;
            f.aperture.push(a);
            let sopra = a.y[1] + 1.1;
            let r = (l.l * 0.09).clamp(0.45, 1.1);
            if sopra + r * 2.6 < self.cima {
                let mut o = base_apertura([m - r, m + r], [sopra, sopra + r * 2.4], Tipo::Vetrata);
                o.arco = Arco::Tondo;
                o.cornice = 0.18;
                o.fondo = 0.4;
                f.aperture.push(o);
            }
            return;
        }
        let n = (l.l / 4.8).floor() as usize;
        f.campate = n as u8;
        for i in 0..n {
            let m = l.l * (i as f32 + 0.5) / n as f32;
            let k = (alto * 0.36).clamp(1.0, 3.4);
            let y = l.terra_max() + alto * 0.45;
            let mut a = base_apertura([m - 0.5, m + 0.5], [y, y + k], Tipo::Vetrata);
            a.arco = Arco::Tondo;
            a.fondo = 0.4;
            a.cornice = 0.12;
            a.pavimento = l.terra(m);
            a.seme = 7;
            if self.libera(l, a.s, a.y, false) {
                f.aperture.push(a);
            }
        }
    }

    fn campanile(&self, l: &Lato, f: &mut Facciata) {
        if l.l < 1.6 {
            return;
        }
        let m = l.l / 2.0;
        let w = (l.l * 0.36).clamp(0.6, 1.8);
        // la cella delle campane, aperta
        let mut a = base_apertura(
            [m - w / 2.0, m + w / 2.0],
            [self.cima - 0.9 - w * 1.9, self.cima - 0.9],
            Tipo::Vuoto,
        );
        a.arco = Arco::Tondo;
        a.fondo = 0.45;
        a.cornice = 0.14;
        a.seme = 1;
        if l.copertura(0.0, l.l) < a.y[0] {
            f.aperture.push(a);
        }
        let mut y = l.terra_max() + 4.0;
        while y + 1.0 < a.y[0] - 2.4 {
            let mut b = base_apertura([m - 0.14, m + 0.14], [y, y + 0.9], Tipo::Cieca);
            b.fondo = 0.3;
            if l.copertura(0.0, l.l) < y {
                f.aperture.push(b);
            }
            y += 4.2;
        }
    }

    fn garage(&self, l: &Lato, f: &mut Facciata, c: &mut Caso) {
        let alto = self.cima - l.terra_max();
        if self.ingresso == Some(f.lato) && l.l > 2.9 {
            let n = (l.l / 3.0).floor().clamp(1.0, 4.0);
            let passo = l.l / n;
            for i in 0..n as usize {
                let m = passo * (i as f32 + 0.5);
                let y = l.terra(m) + 0.03;
                let mut a = base_apertura(
                    [m - 1.2, m + 1.2],
                    [y, y + (alto - 0.35).clamp(1.7, 2.15)],
                    Tipo::Garage,
                );
                a.fondo = 0.14;
                if a.y[1] < self.cima - 0.1 && l.copertura(a.s[0], a.s[1]) < y {
                    f.aperture.push(a);
                }
            }
        } else if l.l > 2.5 && c.capita(0.4) {
            let y = l.terra_max() + 1.3;
            let mut a = base_apertura(
                [l.l / 2.0 - 0.35, l.l / 2.0 + 0.35],
                [y, y + 0.55],
                Tipo::Piccola,
            );
            a.seme = 3;
            a.pavimento = y - 1.3;
            if self.libera(l, a.s, a.y, false) {
                f.aperture.push(a);
            }
        }
    }
}

fn l_indice(f: &Facciata) -> usize {
    f.lato
}

/// Quale lato ha l'ingresso: quello che guarda la strada più vicina, se è abbastanza lungo.
pub fn ingresso(p: &Pianta, st: &Stile, cima: f32) -> Option<usize> {
    let minimo = if st.famiglia == Famiglia::Rustico {
        2.2
    } else {
        2.8
    };
    p.lati
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.l > minimo && l.attaccato(l.terra_max() + 1.0) < 0.35 && cima - l.terra_max() > 2.0
        })
        .min_by(|a, b| {
            let v = |l: &Lato| {
                let chiesa = if st.famiglia == Famiglia::Chiesa {
                    l.l * 1.2
                } else {
                    -l.l.min(12.0) * 0.35
                };
                l.strada.min(20.0) + (l.terra_max() - l.terra_min()) * 3.0 + chiesa
            };
            v(a.1).total_cmp(&v(b.1))
        })
        .map(|v| v.0)
}

/// Vernice di una facciata lontana: campate, piani, larghezza e altezza delle finestre rispetto al modulo.
pub fn vernice_lontana(f: &Facciata, st: &Stile, muro: &Vernice) -> Vernice {
    let h = (f.cima - f.fasce.first().copied().unwrap_or(0.0)).max(2.0) / f.piani.max(1) as f32;
    let _ = h;
    let mut v = *muro;
    v.modo = super::guscio::Modo::Facciata;
    v.seme = f.seme;
    // 0 niente, 1 persiane, 2 tapparelle o niente, 3 balconi lunghi
    let genere = if !f.balconi.is_empty()
        && matches!(
            st.balconi,
            Balconi::Ringhiera | Balconi::Pieno | Balconi::Logge
        ) {
        3
    } else if st.oscuri == Oscuri::Persiane {
        1
    } else {
        2
    };
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    v.extra = [
        q(st.finestra[0] / 5.0),
        q(st.finestra[1] / 5.0),
        genere,
        q(st.eta),
    ];
    v
}
