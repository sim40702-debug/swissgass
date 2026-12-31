//! Geometria delle strade di un tassello: asfalto con i bordi che si sbriciolano, raccordi, marciapiedi con cordolo,
//! segnaletica, muri, guardrail, barriere e ponti.

use crate::caso::Caso;
use crate::forma::{Forma, Pennello};
use crate::rete::{Raccordo, Rete, veloce};
use crate::strato::Strato;
use glam::{DVec2, DVec3, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Strada, Superficie, TipoStrada};
use std::collections::HashMap;

/// Ciò che la strada deve sapere del mondo attorno.
pub struct Attorno<'a> {
    /// Quota del terreno.
    pub terreno: &'a dyn Fn(f64, f64) -> f64,
    /// Un edificio copre il punto a quella quota?
    pub edificio: &'a dyn Fn(f64, f64, f64) -> bool,
    /// Densità della zona abitata 0-1.
    pub urbano: &'a dyn Fn(f64, f64) -> f32,
}

/// Risultato per un tassello.
#[derive(Default)]
pub struct StradeTassello {
    /// Materiale "strada" (vedi [`codice`]): asfalto, banchine, segnaletica, tombini.
    pub strada: Forma,
    /// La stessa vista da qualche centinaio di metri: un campione ogni dieci metri, senza usura né banchine larghe.
    pub strada_larga: Forma,
    /// Materiale generico: marciapiedi, cordoli, muri, ringhiere, guardrail.
    pub superfici: Forma,
    /// Piani dei marciapiedi per la fisica (coordinate del mondo).
    pub marciapiedi: Vec<[DVec3; 3]>,
}

pub const ALTO_CORDOLO: f64 = 0.12;

/// Fondo stradale nel codice del materiale.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Fondo {
    Asfalto = 0,
    AsfaltoVecchio = 1,
    Sterrato = 2,
    Acciottolato = 3,
    Galleria = 4,
    Porfido = 5,
    Cemento = 6,
}

/// Numero letto dallo shader `strada.wesl` in `uv1.y`: corsie (4 bit), veloce, fondo (3), cucitura destra (2) e sinistra (2),
/// righe di bordo, mezzeria continua, seme (6).
pub fn codice(s: &Strada, fondo: Fondo, cuc: i8, bordi: bool, continua: bool, seme: u32) -> f32 {
    let c = corsie(s) as u32 & 15;
    let (d, z) = if cuc > 0 {
        (cuc as u32, 0)
    } else {
        (0, (-cuc) as u32)
    };
    (c | (veloce(s) as u32) << 4
        | (fondo as u32) << 5
        | d << 8
        | z << 10
        | (bordi as u32) << 12
        | (continua as u32) << 13
        | (seme & 63) << 14) as f32
}

/// Età e rappezzi di una strada: lo stesso numero per tutto il suo asfalto.
fn seme_di(strada: u32) -> u32 {
    strada.wrapping_mul(2_654_435_761) >> 20
}

/// Codici speciali quando `uv1.x` è negativo: pezzi di segnaletica e ghisa.
pub mod segno {
    pub const BIANCO: f32 = 1.0;
    pub const GIALLO: f32 = 2.0;
    pub const TOMBINO: f32 = 3.0;
    pub const CADITOIA: f32 = 4.0;
}

/// Corsie disegnate: quelle dei dati se non contraddicono la larghezza, se no dalla larghezza.
pub fn corsie(s: &Strada) -> u8 {
    let w = s.larghezza;
    if s.corsie > 0 {
        return s.corsie.min((w / 2.6).round() as u8).max(1);
    }
    if w >= 9.0 {
        (w / 3.3).round() as u8
    } else if w >= 5.5 {
        2
    } else {
        1
    }
}

fn con_marciapiede(s: &Strada) -> bool {
    !matches!(
        s.tipo,
        TipoStrada::Autostrada
            | TipoStrada::Semiautostrada
            | TipoStrada::RampaAutostrada
            | TipoStrada::RampaSemiautostrada
            | TipoStrada::Pedonale
            | TipoStrada::Pontile
    ) && s.marciapiede != 1
        && !s.riempimento
}

fn con_guardrail(s: &Strada) -> bool {
    !matches!(
        s.tipo,
        TipoStrada::Residenziale
            | TipoStrada::ZonaIncontro
            | TipoStrada::Pedonale
            | TipoStrada::Pontile
    ) && !s.riempimento
}

fn fondo_di(s: &Strada) -> Fondo {
    if s.galleria {
        Fondo::Galleria
    } else if s.sterrata {
        Fondo::Sterrato
    } else if s.superficie == Superficie::Porfido {
        Fondo::Porfido
    } else if s.acciottolata {
        Fondo::Acciottolato
    } else if matches!(
        s.tipo,
        TipoStrada::NonClassificata | TipoStrada::Residenziale
    ) && s.larghezza < 5.0
    {
        Fondo::AsfaltoVecchio
    } else {
        Fondo::Asfalto
    }
}

/// Un punto campionato lungo una strada.
#[derive(Clone, Copy, Debug)]
pub struct Campione {
    pub p: DVec3,
    /// Verso destra (-dz, dx).
    pub lato: DVec2,
    /// Mezza carreggiata.
    pub mezza: f64,
    /// Distanza dall'inizio della strada.
    pub s: f64,
    pub seg: usize,
}

impl Campione {
    pub fn a(&self, lat: f64) -> DVec2 {
        DVec2::new(self.p.x, self.p.z) + self.lato * lat
    }
}

fn direzione(p: &[[f64; 3]], i: usize) -> DVec2 {
    let a = p[i.saturating_sub(1)];
    let b = p[(i + 1).min(p.len() - 1)];
    DVec2::new(b[0] - a[0], b[2] - a[2]).normalize_or(DVec2::X)
}

/// Normale laterale nel punto `t` del segmento `i`, continua lungo la strada.
fn campiona(s: &Strada, cum: &[f64], i: usize, t: f64) -> Campione {
    let p = &s.punti;
    let (a, b) = (DVec3::from(p[i]), DVec3::from(p[i + 1]));
    let d = direzione(p, i)
        .lerp(direzione(p, i + 1), t)
        .normalize_or(DVec2::X);
    let w = s.larghezza_in(i) as f64 * (1.0 - t) + s.larghezza_in(i + 1) as f64 * t;
    Campione {
        p: a.lerp(b, t),
        lato: DVec2::new(-d.y, d.x),
        mezza: w / 2.0,
        s: cum[i] + (cum[i + 1] - cum[i]) * t,
        seg: i,
    }
}

pub fn campiona_a(s: &Strada, cum: &[f64], dist: f64) -> Campione {
    let i = cum
        .partition_point(|c| *c <= dist)
        .saturating_sub(1)
        .min(s.punti.len() - 2);
    let l = cum[i + 1] - cum[i];
    let t = if l > 0.0 {
        ((dist - cum[i]) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    campiona(s, cum, i, t)
}

/// Una sezione di marciapiede: bordo strada, bordo esterno, quota della strada, progressiva.
type Sezione = (DVec2, DVec2, f64, f64);

/// Un marciapiede continuo, tra due capi.
struct Tratto {
    sezioni: Vec<Sezione>,
    /// Il marciapiede sta a sinistra di chi va dalla prima all'ultima sezione.
    gira: bool,
    /// Primo e ultimo capo: prosegue in un altro tratto (se no scende a filo e si chiude).
    unito: [bool; 2],
}

/// Lunghezza (m) in cui un capo libero si stringe fino al cordolo.
const SMUSSO: f64 = 3.0;
/// In quante parti si divide il fianco di un pezzo di marciapiede.
const PARTI: usize = 4;

fn mezzo_y(a: &Sezione, b: &Sezione) -> f64 {
    (a.2 + b.2) / 2.0
}

/// Dove stanno i marciapiedi del tassello, a celle: serve a sapere se uno passa sopra l'altro.
struct Pianta(HashMap<(i32, i32), Vec<(usize, [DVec2; 4], f64)>>);

impl Pianta {
    const LATO: f64 = 4.0;

    fn nuova(tratti: &[Tratto]) -> Self {
        let mut m: HashMap<_, Vec<_>> = HashMap::new();
        for (k, t) in tratti.iter().enumerate() {
            for w in t.sezioni.windows(2) {
                let q = [w[0].0, w[1].0, w[1].1, w[0].1];
                let mn = q.iter().fold(DVec2::MAX, |a, b| a.min(*b)) / Self::LATO;
                let mx = q.iter().fold(DVec2::MIN, |a, b| a.max(*b)) / Self::LATO;
                for x in mn.x.floor() as i32..=mx.x.floor() as i32 {
                    for z in mn.y.floor() as i32..=mx.y.floor() as i32 {
                        m.entry((x, z))
                            .or_default()
                            .push((k, q, mezzo_y(&w[0], &w[1])));
                    }
                }
            }
        }
        Self(m)
    }

    /// Il punto sta sul piano di un marciapiede diverso da `io`, circa alla stessa quota?
    fn altri(&self, io: usize, p: DVec2, y: f64) -> bool {
        let c = (p / Self::LATO).floor();
        self.0.get(&(c.x as i32, c.y as i32)).is_some_and(|l| {
            l.iter().any(|(k, q, v)| {
                let lato = |i: usize| (q[(i + 1) % 4] - q[i]).perp_dot(p - q[i]);
                let l = [lato(0), lato(1), lato(2), lato(3)];
                *k != io
                    && (v - y).abs() < 0.3
                    && (l.iter().all(|v| *v > 0.0) || l.iter().all(|v| *v < 0.0))
            })
        })
    }
}

/// Metri in cui il marciapiede scende a filo dell'asfalto dove finisce.
const RAMPA: f64 = 1.6;

/// Sotto questa lunghezza (m) un marciapiede isolato non si fa.
const CORTO: f64 = 5.0;

/// Altezza del cordolo da 0 (a filo) a 1 (piena).
fn altezza_cordolo(su: f64) -> f64 {
    0.015 + (ALTO_CORDOLO - 0.015) * su.clamp(0.0, 1.0)
}

/// Metà della lunghezza delle strisce pedonali, con un po' d'aria.
const MEZZE_STRISCE: f64 = 2.15;
/// Dislivello (m) oltre il quale la strada è sostenuta da un muro.
const SALTO_MURO: f64 = 0.45;
/// Ciglio piano tra l'asfalto e un muretto basso: le ruote ci poggiano ancora.
const CIGLIO: f64 = 0.55;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Banchina {
    Niente,
    /// Terra che scende fino al prato.
    Terra,
    /// Il terreno è mezzo metro o un metro più in basso: ciglio stretto e muretto a secco.
    Muretto,
}

struct Cantiere<'a> {
    rete: &'a Rete,
    att: &'a Attorno<'a>,
    origine: DVec2,
    id: IdTassello,
    out: StradeTassello,
}

impl Cantiere<'_> {
    fn locale(&self, p: DVec2, y: f64) -> Vec3 {
        Vec3::new(
            (p.x - self.origine.x) as f32,
            y as f32,
            (p.y - self.origine.y) as f32,
        )
    }

    fn occupato(&self, s: &Strada, i: usize, lato: f64) -> bool {
        let bit = if lato > 0.0 { 1 } else { 2 };
        let chiuso = s.lati_chiusi.get(i).is_some_and(|c| c & bit != 0);
        let cuc = s.cuciture.get(i).copied().unwrap_or(0) as f64;
        chiuso || (cuc != 0.0 && cuc.signum() == lato)
    }

    /// Il punto sta nel tratto di bordo occupato da un raccordo (lì l'asfalto si allarga e il marciapiede gira l'angolo).
    fn nel_taglio(&self, indice: u32, c: &Campione, lato: f64) -> bool {
        let Some(tagli) = self.rete.tagli.get(&indice) else {
            return false;
        };
        let cum = &self.rete.progressive[indice as usize];
        tagli.iter().any(|g| {
            let fuori = if g.avanti {
                c.s - cum[g.punto as usize]
            } else {
                cum[g.punto as usize] - c.s
            };
            let taglio = if g.avanti == (lato > 0.0) { g.l } else { g.r };
            taglio > 0.0 && fuori > -0.01 && fuori < taglio - 0.03
        })
    }

    /// Da questo lato c'è l'isola di una rotonda, con il suo cordolo.
    fn isola_qui(&self, indice: u32, lato: f64) -> bool {
        self.rete.interni.get(&indice) == Some(&lato)
    }

    /// Che cosa c'è accanto all'asfalto, dove non c'è il marciapiede.
    fn banchina(&self, indice: u32, c: &Campione, lato: f64) -> Banchina {
        let s = &self.rete.regione.strade[indice as usize];
        if s.ponte
            || s.galleria
            || s.riempimento
            || self.occupato(s, c.seg, lato)
            || self.nel_taglio(indice, c, lato)
            || self.isola_qui(indice, lato)
            || self.marciapiede(indice, s, c, lato) > 0.0
        {
            return Banchina::Niente;
        }
        let (q, n) = (c.a(lato * c.mezza), c.lato * lato);
        if c.p.y - self.piede(q, n) > SALTO_MURO && self.scende(q + n * 0.4, n, c.p.y) <= 1.5 {
            Banchina::Muretto
        } else {
            Banchina::Terra
        }
    }

    /// Quota del terreno ai piedi del bordo.
    fn piede(&self, q: DVec2, n: DVec2) -> f64 {
        (self.att.terreno)(q.x, q.y).min((self.att.terreno)(q.x + n.x * 1.2, q.y + n.y * 1.2))
    }

    /// Zona abitata? Si guarda anche qualche metro prima e dopo: al limite del paese il marciapiede non va a singhiozzo.
    fn abitato(&self, p: DVec2, lungo: DVec2) -> bool {
        [0.0, -7.0, 7.0].iter().any(|d| {
            let q = p + lungo * *d;
            (self.att.urbano)(q.x, q.y) >= 0.07
        })
    }

    /// Larghezza del marciapiede sul lato dato, 0 = niente. Regole di `aggiungiMarciapiedi`.
    fn marciapiede(&self, indice: u32, s: &Strada, c: &Campione, lato: f64) -> f64 {
        if !con_marciapiede(s) || s.ponte || s.galleria || s.sotto_piazza {
            return 0.0;
        }
        if self.nel_taglio(indice, c, lato)
            || self.occupato(s, c.seg, lato)
            || self.isola_qui(indice, lato)
        {
            return 0.0;
        }
        let avanti = DVec2::new(c.lato.y, -c.lato.x);
        if s.marciapiede != 2 && !self.abitato(c.a(0.0), avanti) {
            return 0.0;
        }
        let q = c.a(lato * (c.mezza + 0.9));
        if self.rete.attraversa(q.x, q.y, c.p.y, indice, 1.2) {
            return 0.0;
        }
        let dentro = |d: f64| {
            let q = c.a(lato * (c.mezza + d));
            (self.att.edificio)(q.x, q.y, c.p.y + 1.0)
        };
        if dentro(1.0) {
            0.0
        } else if dentro(2.3) {
            0.9
        } else {
            1.9
        }
    }

    /// Campione a tanti metri dall'inizio; ai capi, dove la via prosegue con un altro troncone, i bordi combaciano.
    fn campione(&self, indice: u32, dist: f64) -> Campione {
        let s = &self.rete.regione.strade[indice as usize];
        let cum = &self.rete.progressive[indice as usize];
        let mut c = campiona_a(s, cum, dist);
        self.giunta(indice, &mut c);
        c
    }

    fn giunta(&self, indice: u32, c: &mut Campione) {
        let cum = &self.rete.progressive[indice as usize];
        let tot = cum[cum.len() - 1];
        for (fine, d) in [(false, c.s), (true, tot - c.s)] {
            if d < 0.01
                && let Some(q) = self.rete.seguiti.get(&(indice, fine))
            {
                c.lato = q.lato;
            }
        }
    }

    /// Il marciapiede gira quest'angolo?
    fn raccordo_con_marciapiede(&self, r: &Raccordo) -> bool {
        let strade = &self.rete.regione.strade;
        let (s, c) = (&strade[r.strada_a as usize], &strade[r.strada_c as usize]);
        let o = r.centro;
        con_marciapiede(s)
            && con_marciapiede(c)
            && !s.ponte
            && !c.ponte
            && (s.marciapiede == 2
                || c.marciapiede == 2
                || self.abitato(o, DVec2::X)
                || self.abitato(o, DVec2::Y))
            && !(self.att.edificio)(o.x, o.y, r.angolo.y + 1.0)
    }

    /// Larghezza del marciapiede della strada subito fuori dal raccordo (`k` = 0 o 1).
    fn marciapiede_al_capo(&self, r: &Raccordo, k: usize) -> f64 {
        let q = &r.capi[k];
        let c = self.campione(q.strada, q.dist + q.verso * 0.1);
        let s = &self.rete.regione.strade[q.strada as usize];
        self.marciapiede(q.strada, s, &c, q.lato)
    }

    // ---------------------------------------------------------------------------------------------- asfalto

    fn asfalto(&mut self, indice: u32, seg: usize, larga: bool) {
        let rete = self.rete;
        let s = &rete.regione.strade[indice as usize];
        if s.sotto_piazza {
            return;
        }
        let cum = &rete.progressive[indice as usize];
        let lunga = cum[seg + 1] - cum[seg];
        if lunga < 0.01 {
            return;
        }
        // un campione ogni 2,6 m al massimo, più i bordi delle strisce pedonali: lì la mezzeria si interrompe di netto
        let strisce = rete.strisce.get(&indice).map_or(&[][..], |l| l);
        let sulle_strisce = |d: f64| strisce.iter().any(|q| (q - d).abs() < MEZZE_STRISCE);
        let passo = if larga { 10.0 } else { 2.6 };
        let pezzi = (lunga / passo).ceil().max(1.0) as usize;
        let mut tt: Vec<f64> = (0..=pezzi).map(|k| k as f64 / pezzi as f64).collect();
        for q in strisce {
            for d in [-0.01, 0.01] {
                for v in [q - MEZZE_STRISCE - d, q + MEZZE_STRISCE + d] {
                    let t = (v - cum[seg]) / lunga;
                    if t > 0.0 && t < 1.0 {
                        tt.push(t);
                    }
                }
            }
        }
        tt.sort_by(f64::total_cmp);
        let pezzi = tt.len() - 1;
        let campioni: Vec<Campione> = tt
            .into_iter()
            .map(|t| {
                let mut c = campiona(s, cum, seg, t);
                self.giunta(indice, &mut c);
                c
            })
            .collect();
        let urbano = (self.att.urbano)(campioni[0].p.x, campioni[0].p.z);
        let cuc = match (s.cuciture.get(seg), s.cuciture.get(seg + 1)) {
            (Some(a), Some(b)) if *a != 0 && *b != 0 => *a,
            _ => 0,
        };
        let importante = veloce(s)
            || matches!(
                s.tipo,
                TipoStrada::Principale
                    | TipoStrada::Secondaria
                    | TipoStrada::RaccordoPrincipale
                    | TipoStrada::RaccordoSecondaria
                    | TipoStrada::Terziaria
            );
        let righe = !s.senza_righe
            && !s.riempimento
            && !s.sterrata
            && !s.acciottolata
            && s.superficie == Superficie::Asfalto;
        let bordi = righe && importante && (urbano < 0.12 || veloce(s) || s.larghezza > 7.5);
        let centro = righe && corsie(s) >= 2 && (importante || s.larghezza >= 6.4);
        // in curva stretta la mezzeria è continua
        let piega = direzione(&s.punti, seg).dot(direzione(&s.punti, seg + 1));
        let continua = !veloce(s) && s.senso_unico == 0 && piega < 0.985;
        let seme = seme_di(indice);
        let fondo = if s.ponte && !veloce(s) && s.larghezza < 4.6 && s.acciottolata {
            Fondo::Acciottolato
        } else {
            fondo_di(s)
        };
        let cod = codice(s, fondo, cuc, bordi, continua, seme);

        let mut file: Vec<Vec<(DVec2, f64, f64, bool)>> = Vec::with_capacity(campioni.len());
        let mut luci: Vec<[f32; 3]> = Vec::with_capacity(campioni.len());
        // 1 = bordo vero, che si sbriciola; 0 = lì comincia altro asfalto (sinistra, destra)
        let mut bordo_vero: Vec<[f32; 2]> = Vec::with_capacity(campioni.len());
        for c in &campioni {
            let h = c.mezza;
            bordo_vero.push([-1.0, 1.0].map(|lato: f64| {
                let q = c.a(lato * (h + 0.15));
                let aperto = self.nel_taglio(indice, c, lato)
                    || self.rete.attraversa(q.x, q.y, c.p.y, indice, 0.0);
                if aperto { 0.0 } else { 1.0 }
            }));
            let [bs, bd] = [-1.0, 1.0].map(|lato| self.banchina(indice, c, lato));
            let mut lat: Vec<f64> = vec![-h - 1.5, -h - 0.4, -h];
            if larga {
                lat.remove(0);
            }
            let interni = if larga {
                1
            } else {
                (h / 1.8).ceil().max(1.0) as i32
            };
            for k in 1 - interni..interni {
                lat.push(h * k as f64 / interni as f64);
            }
            lat.extend([h, h + 0.4]);
            if !larga {
                lat.push(h + 1.5);
            }
            let fila = lat
                .iter()
                .map(|l| {
                    let q = c.a(*l);
                    let (mut y, mut coperto) = (c.p.y, false);
                    let fuori = l.abs() - h;
                    if fuori > 0.01 {
                        let b = if *l < 0.0 { bs } else { bd };
                        if b == Banchina::Niente {
                            // il vertice torna sul bordo e il pezzo sparisce
                            let q = c.a(l.signum() * h);
                            return (q, y, *l, true);
                        }
                        if b == Banchina::Muretto && fuori > 1.0 {
                            let l = l.signum() * (h + CIGLIO);
                            let q = c.a(l);
                            coperto = self.rete.coperto(q.x, q.y, c.p.y, indice, 0.0, false);
                            return (q, y - 0.045, l, coperto);
                        }
                        let t = (self.att.terreno)(q.x, q.y);
                        y = if fuori < 1.0 {
                            y - 0.03
                        } else {
                            (t - 0.015).clamp(y - 0.9, y + 0.35)
                        };
                        coperto = self.rete.coperto(q.x, q.y, c.p.y, indice, 0.0, false);
                    } else if !s.galleria
                        && let Some((a, disegnata)) = rete.quota_su_altra(indice, q.x, q.y, y)
                    {
                        y = a - 0.012;
                        coperto = disegnata;
                    } else if rete
                        .quota_piazza(q.x, q.y, y)
                        .is_some_and(|p| (p - y).abs() < 0.6)
                    {
                        y -= 0.05;
                        coperto = true;
                    }
                    (q, y, *l, coperto)
                })
                .collect();
            file.push(fila);
            let accesa = |l: f64, si: bool| -> f32 {
                if !si {
                    return 0.0;
                }
                let q = c.a(l);
                let d = 0.35;
                if rete.coperto(q.x, q.y, c.p.y, indice, d, true) {
                    0.0
                } else {
                    1.0
                }
            };
            luci.push([
                accesa(h - 0.35, bordi || cuc > 0),
                accesa(-h + 0.35, bordi || cuc < 0),
                accesa(0.0, centro && !sulle_strisce(c.s)),
            ]);
        }
        for k in 0..pezzi {
            let n = file[k].len().min(file[k + 1].len());
            // se il numero di vertici cambia (larghezza che varia) si usano le frazioni della fila più corta
            let prendi = |fila: &Vec<(DVec2, f64, f64, bool)>, j: usize| {
                if fila.len() == n {
                    fila[j]
                } else {
                    fila[j * (fila.len() - 1) / (n - 1)]
                }
            };
            for j in 0..n - 1 {
                let q = [
                    prendi(&file[k], j),
                    prendi(&file[k + 1], j),
                    prendi(&file[k + 1], j + 1),
                    prendi(&file[k], j + 1),
                ];
                if q.iter().all(|v| v.3) {
                    continue;
                }
                // la banchina di una strada non sale sull'asfalto di un'altra
                let mezza = campioni[k].mezza;
                if q.iter().map(|v| v.2.abs()).sum::<f64>() / 4.0 > mezza + 0.1
                    && q.iter().any(|v| v.3)
                {
                    let c = q.iter().map(|v| v.0).sum::<DVec2>() / 4.0;
                    if rete.coperto(c.x, c.y, q[0].1, indice, 0.0, false) {
                        continue;
                    }
                }
                let p = q.map(|v| self.locale(v.0, v.1));
                if (p[1] - p[0]).cross(p[2] - p[0]).length_squared()
                    + (p[2] - p[0]).cross(p[3] - p[0]).length_squared()
                    < 1e-7
                {
                    continue;
                }
                let base = self.out.strada.posizioni.len() as u32;
                for (m, v) in q.iter().enumerate() {
                    let ck = if m == 1 || m == 2 { k + 1 } else { k };
                    let c = &campioni[ck];
                    let lu = luci[ck];
                    let f = &mut self.out.strada;
                    f.posizioni.push(p[m].to_array());
                    f.normali.push(normale_strada(&campioni, ck, v).to_array());
                    f.uv.push([v.2 as f32, c.s as f32]);
                    f.uv1.push([c.mezza as f32, cod]);
                    f.colori
                        .push([lu[0], lu[1], lu[2], bordo_vero[ck][usize::from(v.2 > 0.0)]]);
                }
                // j cresce verso destra (-dz, dx): visti dall'alto a, c, b sono antiorari
                self.out.strada.indici.extend_from_slice(&[
                    base,
                    base + 2,
                    base + 1,
                    base,
                    base + 3,
                    base + 2,
                ]);
            }
        }
        if !larga {
            self.usura(indice, s, &campioni, urbano, lunga);
        }
    }

    /// Quota della vernice in un punto: appena sopra l'asfalto della strada più vicina.
    fn quota_segno(&self, q: DVec2, y: f64) -> f64 {
        self.rete
            .piu_vicina(q.x, q.y, 12.0)
            .map(|(s, i, t, _)| {
                let (p, r) = self.rete.segmento(s, i);
                p.y + (r.y - p.y) * t
            })
            .filter(|v| (v - y).abs() < 1.0)
            .unwrap_or(y)
            + 0.006
    }

    /// Dare precedenza: triangoli bianchi con la punta verso chi arriva (`lineaPrecedenza`), da `da` ad `a` metri dalla
    /// mezzeria verso la destra di chi arriva. `verso` = +1 se si arriva nel verso dei punti.
    fn denti(&mut self, c: &Campione, verso: f64, da: f64, a: f64) {
        let avanti = DVec2::new(c.lato.y, -c.lato.x) * verso;
        let destra = c.lato * verso;
        let n = ((a - da) / 0.9).floor().max(1.0);
        let passo = (a - da) / n;
        for k in 0..n as i32 {
            let m = c.a(0.0) + destra * (da + passo * (k as f64 + 0.5));
            let punti = [
                m - destra * 0.3 + avanti * 0.1,
                m + destra * 0.3 + avanti * 0.1,
                m - avanti * 0.6,
            ];
            let p = punti.map(|q| self.locale(q, self.quota_segno(q, c.p.y)));
            let f = &mut self.out.strada;
            let base = f.posizioni.len() as u32;
            for q in p {
                f.posizioni.push(q.to_array());
                f.normali.push([0.0, 1.0, 0.0]);
                f.uv.push([0.0, 0.0]);
                f.uv1.push([-1.0, segno::BIANCO]);
                f.colori.push([1.0, 1.0, 0.0, 1.0]);
            }
            let su = (p[1] - p[0]).cross(p[2] - p[0]).y > 0.0;
            let (i, j) = if su { (1, 2) } else { (2, 1) };
            f.indici.extend_from_slice(&[base, base + i, base + j]);
        }
    }

    /// Un pezzo piano di segnaletica o ghisa appena sopra l'asfalto.
    fn decalco(
        &mut self,
        c: &Campione,
        lat: f64,
        lungo: f64,
        mezza_lat: f64,
        mezza_lungo: f64,
        tipo: f32,
    ) {
        let avanti = DVec2::new(c.lato.y, -c.lato.x);
        let centro = DVec2::new(c.p.x, c.p.z) + c.lato * lat + avanti * lungo;
        let base = self.out.strada.posizioni.len() as u32;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            // a = lungo la strada, b = di traverso
            let q = centro + avanti * (mezza_lungo * a) + c.lato * (mezza_lat * b);
            let p = self.locale(q, self.quota_segno(q, c.p.y));
            let f = &mut self.out.strada;
            f.posizioni.push(p.to_array());
            f.normali.push([0.0, 1.0, 0.0]);
            f.uv.push(match tipo {
                segno::TOMBINO | segno::CADITOIA => [b as f32, a as f32],
                _ => [(mezza_lat * b) as f32, (mezza_lungo * a) as f32],
            });
            f.uv1.push([-1.0, tipo]);
            f.colori
                .push([mezza_lat as f32, mezza_lungo as f32, 0.0, 1.0]);
        }
        self.out.strada.indici.extend_from_slice(&[
            base,
            base + 2,
            base + 1,
            base,
            base + 3,
            base + 2,
        ]);
    }

    /// Tombini al centro delle corsie e caditoie accanto al cordolo.
    fn usura(&mut self, indice: u32, s: &Strada, camp: &[Campione], urbano: f32, lunga: f64) {
        if s.galleria || s.ponte || s.riempimento || s.sterrata || urbano < 0.04 || veloce(s) {
            return;
        }
        let mut r = Caso::da_posto(indice as i64, camp[0].seg as i64, 77);
        if r.uno() < lunga as f32 / 34.0 {
            let c = camp[r.intero(camp.len())];
            let lat = c.mezza * r.tra(-0.55, 0.55) as f64;
            let q = c.a(lat);
            if !self.rete.coperto(q.x, q.y, c.p.y, indice, 0.6, false) {
                self.decalco(&c, lat, 0.0, 0.36, 0.36, segno::TOMBINO);
            }
        }
        for lato in [-1.0, 1.0] {
            if r.uno() < lunga as f32 / 26.0 {
                let c = camp[r.intero(camp.len())];
                if self.marciapiede(indice, s, &c, lato) > 0.0 {
                    self.decalco(&c, lato * (c.mezza - 0.27), 0.0, 0.2, 0.26, segno::CADITOIA);
                }
            }
        }
    }

    /// L'arco di un raccordo: punti del bordo con l'angolo verso il centro e la frazione percorsa. Nelle strade in curva
    /// il punto di tangenza calcolato sulla retta non cade sul bordo vero: lo scarto si spalma lungo l'arco.
    fn arco(&self, r: &Raccordo) -> Vec<(DVec2, DVec2, f64, f64)> {
        let passi = ((r.df.abs() / (std::f64::consts::PI / 12.0)).ceil() as usize).max(4);
        let verso = |f: f64| DVec2::new(f.cos(), f.sin());
        // ai due capi: scarto dal bordo vero e direzione di traverso della strada (il marciapiede combacia)
        let capi = [(0, r.t1, r.f1), (1, r.t2, r.f1 + r.df)].map(|(k, t, f)| {
            let q = &r.capi[k];
            let c = self.campione(q.strada, q.dist);
            let d = c.a(q.lato * c.mezza) - DVec2::new(t.x, t.z);
            let gira = -c.lato * q.lato - verso(f);
            // più di un metro vuol dire che la strada lì è un'altra cosa
            if d.length() < 1.0 {
                (d, gira)
            } else {
                (DVec2::ZERO, DVec2::ZERO)
            }
        });
        (0..=passi)
            .map(|i| {
                let t = i as f64 / passi as f64;
                let d = verso(r.f1 + r.df * t);
                let q = r.centro + d * r.raggio + capi[0].0.lerp(capi[1].0, t);
                // la direzione torna radiale appena si lascia la strada
                let k = |v: f64| (1.0 - v * 2.5).max(0.0);
                let d = d + capi[0].1 * k(t) + capi[1].1 * k(1.0 - t);
                (q, d, r.t1.y + (r.t2.y - r.t1.y) * t, t)
            })
            .collect()
    }

    fn raccordo(&mut self, k: u32) {
        let rete = self.rete;
        let r = &rete.raccordi[k as usize];
        let s = &rete.regione.strade[r.strada_a as usize];
        // stessa età dell'asfalto della prima strada: l'angolo non sembra un rappezzo
        let cod = codice(s, fondo_di(s), 0, false, false, seme_di(r.strada_a));
        let arco = self.arco(r);
        // il ventaglio entra un poco nelle due carreggiate: niente fessure lungo i bordi
        const DENTRO: f64 = 0.35;
        let k = DVec2::new(r.angolo.x, r.angolo.z);
        let bis = (k - r.centro).normalize_or(DVec2::X);
        let ultimo = arco[arco.len() - 1];
        let mut giro = vec![(k + bis * DENTRO, r.angolo.y - 0.012)];
        giro.push((arco[0].0 + arco[0].1 * DENTRO, arco[0].2 - 0.012));
        giro.extend(arco.iter().map(|q| (q.0, q.2 - 0.004)));
        giro.push((ultimo.0 + ultimo.1 * DENTRO, ultimo.2 - 0.012));
        let base = self.out.strada.posizioni.len() as u32;
        for (q, y) in &giro {
            let p = self.locale(*q, *y);
            let f = &mut self.out.strada;
            f.posizioni.push(p.to_array());
            f.normali.push([0.0, 1.0, 0.0]);
            // nessuna riga e nessun bordo: laterale 0 in una strada larghissima
            f.uv.push([0.0, (q.x + q.y) as f32 % 512.0]);
            f.uv1.push([50.0, cod]);
            f.colori.push([0.0, 0.0, 0.0, 1.0]);
        }
        for i in 0..giro.len() as u32 - 2 {
            let (a, b) = (base + 1 + i, base + 2 + i);
            let pa = Vec3::from(self.out.strada.posizioni[a as usize]);
            let pb = Vec3::from(self.out.strada.posizioni[b as usize]);
            let pc = Vec3::from(self.out.strada.posizioni[base as usize]);
            let su = (pa - pc).cross(pb - pc).y > 0.0;
            let t = if su { [base, a, b] } else { [base, b, a] };
            self.out.strada.indici.extend_from_slice(&t);
        }
    }

    /// Il marciapiede gira l'angolo, largo come quello delle due strade che unisce.
    fn tratto_raccordo(&self, r: &Raccordo) -> Option<Tratto> {
        if !self.raccordo_con_marciapiede(r) {
            return None;
        }
        let vicini = [0, 1].map(|k| self.marciapiede_al_capo(r, k));
        let larghi = vicini.map(|w| if w > 0.0 { w } else { 1.9 });
        let lungo = r.df.abs() * r.raggio;
        let sezioni = self
            .arco(r)
            .into_iter()
            .map(|(q, d, y, t)| {
                let largo = larghi[0] + (larghi[1] - larghi[0]) * t;
                let dentro = largo.min(r.raggio - 0.02);
                (q, q - d * dentro, y, lungo * t)
            })
            .collect();
        Some(Tratto {
            sezioni,
            gira: r.df < 0.0,
            unito: vicini.map(|w| w > 0.0),
        })
    }

    // ----------------------------------------------------------------------------------------- marciapiedi

    fn pavimento(&self, q: DVec2) -> Pennello {
        let d = (self.att.urbano)(q.x, q.y);
        if d > 0.26 {
            Pennello::nuovo(Strato::Lastre)
        } else {
            // in periferia i marciapiedi sono asfaltati, più chiari della strada
            Pennello::nuovo(Strato::AsfaltoVecchio).tinto([0.92, 0.91, 0.9])
        }
    }

    /// Un pezzo tra due sezioni (bordo strada, bordo esterno, quota strada, progressiva).
    fn pezzo_marciapiede(
        &mut self,
        a: &Sezione,
        b: &Sezione,
        ha: f64,
        hb: f64,
        gira: bool,
        pen: &Pennello,
        sopra: [bool; PARTI],
    ) {
        const CORDOLO: f64 = 0.14;
        let granito = Pennello::nuovo(Strato::Granito);
        let la = a.0.distance(a.1).max(0.2);
        let lb = b.0.distance(b.1).max(0.2);
        let (ca, cb) = (a.0.lerp(a.1, CORDOLO / la), b.0.lerp(b.1, CORDOLO / lb));
        let ya = a.2 + ha;
        let yb = b.2 + hb;
        // pendenza verso la strada dell'1,5 %
        let (za, zb) = (ya + la * 0.012, yb + lb * 0.012);
        let v = |q: DVec2, y: f64| {
            Vec3::new(
                (q.x - self.origine.x) as f32,
                y as f32,
                (q.y - self.origine.y) as f32,
            )
        };
        let mut quadro =
            |p: [Vec3; 4], uv: [[f32; 2]; 4], pen: &Pennello, ao: [f32; 4], piatto: bool| {
                let p2 = if gira { [p[1], p[0], p[3], p[2]] } else { p };
                let uv = if gira {
                    [uv[1], uv[0], uv[3], uv[2]]
                } else {
                    uv
                };
                let ao = if gira {
                    [ao[1], ao[0], ao[3], ao[2]]
                } else {
                    ao
                };
                let n = (p2[1] - p2[0])
                    .cross(p2[3] - p2[0])
                    .try_normalize()
                    .unwrap_or(Vec3::Y);
                let n = if piatto { Vec3::Y } else { n };
                let f = &mut self.out.superfici;
                let i = p2.map(|_| 0u32);
                let mut i = i;
                for k in 0..4 {
                    i[k] = f.vertice(p2[k], n, Vec2::from(uv[k]), pen, ao[k]);
                }
                f.indici
                    .extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            };
        let (sa, sb) = (a.3 as f32, b.3 as f32);
        // faccia del cordolo, smusso, testa in granito, piano
        let giu = 0.06;
        quadro(
            [
                v(b.0, b.2 - giu),
                v(a.0, a.2 - giu),
                v(a.0, ya - 0.015),
                v(b.0, yb - 0.015),
            ],
            [[sb, 0.0], [sa, 0.0], [sa, 0.15], [sb, 0.15]],
            &granito,
            [0.45, 0.45, 1.0, 1.0],
            false,
        );
        let (ma, mb) = (a.0.lerp(a.1, 0.02 / la), b.0.lerp(b.1, 0.02 / lb));
        quadro(
            [v(b.0, yb - 0.015), v(a.0, ya - 0.015), v(ma, ya), v(mb, yb)],
            [[sb, 0.15], [sa, 0.15], [sa, 0.17], [sb, 0.17]],
            &granito,
            [1.0; 4],
            false,
        );
        quadro(
            [v(mb, yb), v(ma, ya), v(ca, ya + 0.002), v(cb, yb + 0.002)],
            [[sb, 0.17], [sa, 0.17], [sa, 0.3], [sb, 0.3]],
            &granito,
            [1.0; 4],
            false,
        );
        let piano = [v(cb, yb + 0.002), v(ca, ya + 0.002), v(a.1, za), v(b.1, zb)];
        quadro(
            piano,
            [
                [sb, 0.3],
                [sa, 0.3],
                [sa, (0.16 + la) as f32],
                [sb, (0.16 + lb) as f32],
            ],
            pen,
            [1.0; 4],
            false,
        );
        // bordo esterno: scende fino al terreno
        let (ta, tb) = (
            (self.att.terreno)(a.1.x, a.1.y).min(za) - 0.25,
            (self.att.terreno)(b.1.x, b.1.y).min(zb) - 0.25,
        );
        // dove due marciapiedi si accavallano (punta tra due vie) il fianco sporge di pochi centimetri dal piano
        // dell'altro: lì è pavimento anche lui, se no sembra una scheggia scura
        let cemento = Pennello::nuovo(Strato::Cemento);
        for (k, sopra) in sopra.iter().enumerate() {
            let (t0, t1) = (k as f64 / PARTI as f64, (k + 1) as f64 / PARTI as f64);
            let q = |t: f64| a.1.lerp(b.1, t);
            let l = |x: f64, y: f64, t: f64| x + (y - x) * t;
            quadro(
                [
                    v(q(t1), l(za, zb, t1)),
                    v(q(t0), l(za, zb, t0)),
                    v(q(t0), l(ta, tb, t0)),
                    v(q(t1), l(ta, tb, t1)),
                ],
                [
                    [l(a.3, b.3, t1) as f32, 0.0],
                    [l(a.3, b.3, t0) as f32, 0.0],
                    [l(a.3, b.3, t0) as f32, 0.4],
                    [l(a.3, b.3, t1) as f32, 0.4],
                ],
                if *sopra { pen } else { &cemento },
                if *sopra {
                    [1.0; 4]
                } else {
                    [1.0, 1.0, 0.5, 0.5]
                },
                *sopra,
            );
        }
        let m = |q: DVec2, y: f64| DVec3::new(q.x, y, q.y);
        let g = [m(a.0, ya), m(b.0, yb), m(b.1, zb), m(a.1, za)];
        self.out.marciapiedi.push([g[0], g[1], g[2]]);
        self.out.marciapiedi.push([g[0], g[2], g[3]]);
    }

    /// I marciapiedi di una strada, nel tassello e nel suo margine.
    fn tratti_strada(&self, indice: u32, tratti: &mut Vec<Tratto>) {
        let rete = self.rete;
        let s = &rete.regione.strade[indice as usize];
        if !con_marciapiede(s) || s.ponte || s.galleria || s.sotto_piazza || s.punti.len() < 2 {
            return;
        }
        let cum = &rete.progressive[indice as usize];
        let tot = cum[cum.len() - 1];
        if tot < 0.5 {
            return;
        }
        // un campione ogni 3 m circa, più i punti esatti dove finisce un raccordo
        let n = (tot / 3.0).round().max(1.0) as usize;
        let base: Vec<f64> = (0..=n).map(|k| tot * k as f64 / n as f64).collect();
        let vuoti = Vec::new();
        let tagli = rete.tagli.get(&indice).unwrap_or(&vuoti);
        for lato in [-1.0f64, 1.0] {
            // dove comincia un raccordo, e se il marciapiede lì prosegue girando l'angolo
            let mut fermi: Vec<(f64, bool)> = Vec::new();
            for g in tagli {
                let (taglio, rac) = if g.avanti == (lato > 0.0) {
                    (g.l, g.rac_l)
                } else {
                    (g.r, g.rac_r)
                };
                let q = cum[g.punto as usize] + if g.avanti { taglio } else { -taglio };
                if taglio > 0.0 && q >= 0.0 && q <= tot {
                    let gira = rac
                        .is_some_and(|k| self.raccordo_con_marciapiede(&rete.raccordi[k as usize]));
                    fermi.push((q, gira));
                }
            }
            let mut ss = base.clone();
            ss.extend(fermi.iter().map(|f| f.0));
            ss.sort_by(f64::total_cmp);
            let fermo = |v: f64| fermi.iter().find(|f| (f.0 - v).abs() < 1e-9);
            let mut puliti: Vec<f64> = Vec::with_capacity(ss.len());
            for v in ss {
                match puliti.last() {
                    Some(p) if v - p < 1e-9 => {}
                    Some(p) if v - p < 0.15 && fermo(v).is_none() && v < tot => {}
                    Some(p) if v - p < 0.15 && fermo(*p).is_none() && *p > 0.0 => {
                        puliti.pop();
                        puliti.push(v);
                    }
                    _ => puliti.push(v),
                }
            }
            // larghezza in ogni campione; `None` = fuori dal tassello
            let misura = |d: f64| {
                let c = self.campione(indice, d);
                let w = if self.qui(&c) {
                    Some(self.marciapiede(indice, s, &c, lato))
                } else {
                    None
                };
                (c, w)
            };
            let mut camp: Vec<(Campione, Option<f64>)> = Vec::with_capacity(puliti.len() + 8);
            for d in puliti {
                let q = misura(d);
                // tra un campione con e uno senza si cerca il punto esatto dove il marciapiede finisce
                if let Some((c, Some(w))) = camp.last().copied()
                    && let Some(w1) = q.1
                    && (w > 0.0) != (w1 > 0.0)
                    && fermo(if w > 0.0 { c.s } else { d }).is_none()
                {
                    let (mut si, mut no) = if w > 0.0 { (c.s, d) } else { (d, c.s) };
                    let mut buono = None;
                    while (si - no).abs() > 0.12 {
                        let m = (si + no) / 2.0;
                        let prova = misura(m);
                        if prova.1.is_some_and(|w| w > 0.0) {
                            si = m;
                            buono = Some(prova);
                        } else {
                            no = m;
                        }
                    }
                    if let Some(b) = buono
                        && (b.0.s - c.s).abs() > 0.15
                        && (b.0.s - d).abs() > 0.15
                    {
                        camp.push(b);
                    }
                }
                camp.push(q);
            }
            // tratti con il marciapiede: (primo, ultimo) e se ai capi prosegue in un raccordo, in un altro troncone o
            // fuori dal tassello
            let largo = |k: usize| camp[k].1.unwrap_or(0.0);
            let mut k = 0;
            while k < camp.len() {
                if largo(k) == 0.0 {
                    k += 1;
                    continue;
                }
                let primo = k;
                while k + 1 < camp.len() && largo(k + 1) > 0.0 {
                    k += 1;
                }
                let ultimo = k;
                k += 1;
                let attaccato = |k: usize, fuori: Option<usize>| {
                    let c = &camp[k].0;
                    match fuori {
                        Some(f) if camp[f].1.is_none() => true,
                        Some(_) => fermo(c.s).is_some_and(|f| f.1),
                        // capo della strada: il troncone che segue ha il marciapiede da questa parte?
                        None => self.prosegue(indice, c.s > tot / 2.0, lato),
                    }
                };
                let dopo = (ultimo + 1 < camp.len()).then_some(ultimo + 1);
                let unito = [
                    attaccato(primo, primo.checked_sub(1)),
                    attaccato(ultimo, dopo),
                ];
                let sezioni = (primo..=ultimo)
                    .map(|k| {
                        let (c, w) = (&camp[k].0, largo(k));
                        (c.a(lato * c.mezza), c.a(lato * (c.mezza + w)), c.p.y, c.s)
                    })
                    .collect();
                if ultimo > primo {
                    tratti.push(Tratto {
                        sezioni,
                        gira: lato < 0.0,
                        unito,
                    });
                }
            }
        }
    }

    /// Il campione sta nel tassello o nel suo margine (per i tratti a cavallo e per ricucire i capi vicini)?
    fn qui(&self, c: &Campione) -> bool {
        const MARGINE: f64 = 16.0;
        let l = sg_dati::coord::LATO_TASSELLO;
        let dentro = |v: f64, m: f64| v > m - MARGINE && v < m + l + MARGINE;
        dentro(c.p.x, self.origine.x) && dentro(c.p.z, self.origine.y)
    }

    /// Tutti i marciapiedi del tassello. Prima si cercano i tratti, anche appena oltre il confine; poi i capi che si
    /// guardano a pochi metri si uniscono (biforcazioni, incroci larghi); quelli che restano scendono a filo e si chiudono.
    fn tratti(&self) -> Vec<Tratto> {
        let mut strade: Vec<u32> = Vec::new();
        let mut raccordi: Vec<u32> = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let id = IdTassello::new(self.id.ix + dx, self.id.iz + dz);
                if let Some(l) = self.rete.per_tassello.get(&id) {
                    strade.extend(l.iter().map(|q| q.0));
                }
                if let Some(l) = self.rete.raccordi_per_tassello.get(&id) {
                    raccordi.extend(l);
                }
            }
        }
        strade.sort_unstable();
        strade.dedup();
        let mut tratti = Vec::new();
        for s in strade {
            self.tratti_strada(s, &mut tratti);
        }
        for k in raccordi {
            let r = &self.rete.raccordi[k as usize];
            if self.qui(&self.campione(r.capi[0].strada, r.capi[0].dist)) {
                tratti.extend(self.tratto_raccordo(r));
            }
        }
        self.ricuci(&mut tratti);
        tratti
    }

    /// Unisce i capi liberi vicini che si guardano, se in mezzo non passa una strada.
    fn ricuci(&self, tratti: &mut Vec<Tratto>) {
        struct Libero {
            tratto: usize,
            capo: usize,
            sez: Sezione,
            /// Dove andrebbe il marciapiede se continuasse, e da che parte sta il suo bordo esterno.
            avanti: DVec2,
            fuori: DVec2,
        }
        let mut liberi: Vec<Libero> = Vec::new();
        for (k, t) in tratti.iter().enumerate() {
            let n = t.sezioni.len();
            for capo in [0, 1] {
                if t.unito[capo] || n < 2 {
                    continue;
                }
                let (sez, prima) = if capo == 0 {
                    (t.sezioni[0], t.sezioni[1])
                } else {
                    (t.sezioni[n - 1], t.sezioni[n - 2])
                };
                liberi.push(Libero {
                    tratto: k,
                    capo,
                    sez,
                    avanti: (sez.0 - prima.0).normalize_or(DVec2::ZERO),
                    fuori: (sez.1 - sez.0).normalize_or(DVec2::ZERO),
                });
            }
        }
        const SALTO: f64 = 6.0;
        let mut coppie: Vec<(f64, usize, usize, Option<DVec2>)> = Vec::new();
        for i in 0..liberi.len() {
            for j in i + 1..liberi.len() {
                let (a, b) = (&liberi[i], &liberi[j]);
                let v = b.sez.0 - a.sez.0;
                let l = v.length();
                if l > SALTO || (a.sez.2 - b.sez.2).abs() > 0.6 {
                    continue;
                }
                let d = v.normalize_or(DVec2::ZERO);
                // punta di una biforcazione: i due marciapiedi corrono affiancati, spalla a spalla, e si chiudono insieme
                let punta = a.avanti.dot(b.avanti) > -0.1 && a.fuori.dot(d) > 0.3;
                let fila = a.fuori.dot(b.fuori) >= 0.2
                    && (l <= 0.4 || (a.avanti.dot(d) >= 0.3 && b.avanti.dot(d) <= -0.3));
                if !punta && !fila {
                    continue;
                }
                let (fa, fb) = if punta {
                    let f = -(a.avanti + b.avanti).normalize_or(DVec2::ZERO);
                    (f, f)
                } else {
                    (a.fuori, b.fuori)
                };
                let libero = [0.15, 0.5, 0.85].iter().all(|t| {
                    let q = a.sez.0.lerp(b.sez.0, *t) + fa.lerp(fb, *t) * 0.6;
                    !self.rete.coperto(q.x, q.y, a.sez.2, u32::MAX, 0.0, false)
                        && !(self.att.edificio)(q.x, q.y, a.sez.2 + 1.0)
                });
                if libero {
                    coppie.push((l, i, j, punta.then_some(fa)));
                }
            }
        }
        coppie.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut presi = vec![false; liberi.len()];
        for (l, i, j, punta) in coppie {
            if presi[i] || presi[j] {
                continue;
            }
            (presi[i], presi[j]) = (true, true);
            let (a, b) = (&liberi[i], &liberi[j]);
            tratti[a.tratto].unito[a.capo] = true;
            tratti[b.tratto].unito[b.capo] = true;
            if l < 0.02 {
                continue;
            }
            let d = (b.sez.0 - a.sez.0) / l;
            let mut fuori = a.fuori + b.fuori;
            let mut fine = b.sez;
            let mut inizio = a.sez;
            if let Some(f) = punta {
                fuori = f;
                inizio.1 = inizio.0 + f * 1.9;
                fine.1 = fine.0 + f * 1.9;
            }
            (inizio.3, fine.3) = (0.0, l);
            tratti.push(Tratto {
                sezioni: vec![inizio, fine],
                gira: DVec2::new(-d.y, d.x).dot(fuori) < 0.0,
                unito: [true; 2],
            });
        }
    }

    fn posa(&mut self, numero: usize, t: &Tratto, pianta: &Pianta) {
        let n = t.sezioni.len();
        if n < 2 {
            return;
        }
        let (s0, s1) = (t.sezioni[0].3, t.sezioni[n - 1].3);
        // un moncone isolato non lo costruirebbe nessuno
        if s1 - s0 < 0.01 || (t.unito == [false; 2] && s1 - s0 < CORTO) {
            return;
        }
        let alto = |s: f64| {
            let mut su: f64 = 1.0;
            if !t.unito[0] {
                su = su.min((s - s0) / RAMPA);
            }
            if !t.unito[1] {
                su = su.min((s1 - s) / RAMPA);
            }
            altezza_cordolo(su)
        };
        // la rampa comincia dove deve, non al campione più vicino
        let mut sez = t.sezioni.clone();
        for (k, q) in [
            (0, s0 + RAMPA),
            (0, s0 + SMUSSO),
            (1, s1 - RAMPA),
            (1, s1 - SMUSSO),
        ] {
            if t.unito[k] || q <= s0 || q >= s1 {
                continue;
            }
            let j = sez.partition_point(|v| v.3 < q);
            let (a, b) = (sez[j - 1], sez[j]);
            if q - a.3 > 0.2 && b.3 - q > 0.2 {
                let f = (q - a.3) / (b.3 - a.3);
                let y = a.2 + (b.2 - a.2) * f;
                sez.insert(j, (a.0.lerp(b.0, f), a.1.lerp(b.1, f), y, q));
            }
        }
        // ai capi liberi si stringe verso il cordolo: finisce a punta, non con un gradino largo quanto il marciapiede
        for v in &mut sez {
            let mut largo: f64 = 1.0;
            if !t.unito[0] {
                largo = largo.min((v.3 - s0) / SMUSSO);
            }
            if !t.unito[1] {
                largo = largo.min((s1 - v.3) / SMUSSO);
            }
            v.1 = v.0.lerp(v.1, largo.clamp(0.1, 1.0));
        }
        let ultima = sez.len() - 2;
        for (j, w) in sez.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            let mezzo = (a.0 + b.0) / 2.0;
            if IdTassello::che_contiene(mezzo.x, mezzo.y) != self.id {
                continue;
            }
            let pen = self.pavimento(mezzo);
            let sopra = std::array::from_fn(|k| {
                let q = a.1.lerp(b.1, (k as f64 + 0.5) / PARTI as f64);
                pianta.altri(numero, q, mezzo_y(a, b))
            });
            self.pezzo_marciapiede(a, b, alto(a.3), alto(b.3), t.gira, &pen, sopra);
            if j == 0 && !t.unito[0] {
                self.testata(a, alto(a.3), t.gira);
            }
            if j == ultima && !t.unito[1] {
                self.testata(b, alto(b.3), !t.gira);
            }
        }
    }

    /// Il troncone che segue questa strada (alla sua fine o al suo inizio) ha il marciapiede da questa parte?
    fn prosegue(&self, indice: u32, fine: bool, lato: f64) -> bool {
        let Some(q) = self.rete.seguiti.get(&(indice, fine)) else {
            return false;
        };
        let s = &self.rete.regione.strade[q.strada as usize];
        let cum = &self.rete.progressive[q.strada as usize];
        // fine contro inizio: stesso verso, stesso lato; se no i versi sono opposti
        let suo = if fine == q.fine { -lato } else { lato };
        let c = self.campione(q.strada, if q.fine { cum[cum.len() - 1] } else { 0.0 });
        self.marciapiede(q.strada, s, &c, suo) > 0.0
    }

    /// Chiude il marciapiede dove finisce: una faccia di granito dal piano al terreno.
    fn testata(&mut self, s: &Sezione, h: f64, gira: bool) {
        let largo = s.0.distance(s.1);
        let terra = |q: DVec2| (self.att.terreno)(q.x, q.y);
        let (ya, yb) = (s.2 + h, s.2 + h + largo * 0.012);
        let giu = terra(s.0).min(terra(s.1)).min(s.2) - 0.25;
        let mut p = [
            self.locale(s.1, giu),
            self.locale(s.0, giu),
            self.locale(s.0, ya),
            self.locale(s.1, yb),
        ];
        if !gira {
            p = [p[1], p[0], p[3], p[2]];
        }
        self.out.superfici.quadro(
            p,
            Vec2::ZERO,
            &Pennello::nuovo(Strato::Granito),
            [0.6, 0.6, 1.0, 1.0],
        );
    }

    // ------------------------------------------------------------------------- muri, guardrail, ponti

    fn scende(&self, q: DVec2, n: DVec2, y: f64) -> f64 {
        let t = |d: f64| {
            let p = q + n * d;
            y - (self.att.terreno)(p.x, p.y)
        };
        t(2.4).max(t(6.0) * 0.6)
    }

    /// Profilo (distanza dal bordo verso fuori, altezza) tirato lungo un lato tra due campioni.
    fn estrudi(
        &mut self,
        a: &Campione,
        b: &Campione,
        lato: f64,
        profilo: &[(f64, f64)],
        pen: &Pennello,
    ) {
        let mut lungo_profilo = 0.0;
        for w in profilo.windows(2) {
            let v = |c: &Campione, q: (f64, f64)| {
                let p = c.a(lato * (c.mezza + q.0));
                Vec3::new(
                    (p.x - self.origine.x) as f32,
                    (c.p.y + q.1) as f32,
                    (p.y - self.origine.y) as f32,
                )
            };
            let mut p = [v(a, w[0]), v(b, w[0]), v(b, w[1]), v(a, w[1])];
            let d = Vec2::new((w[1].0 - w[0].0) as f32, (w[1].1 - w[0].1) as f32).length();
            let (s0, s1) = (a.s as f32, b.s as f32);
            let mut uv = [
                [s0, lungo_profilo],
                [s1, lungo_profilo],
                [s1, lungo_profilo + d],
                [s0, lungo_profilo + d],
            ];
            if lato > 0.0 {
                p.swap(0, 1);
                p.swap(2, 3);
                uv.swap(0, 1);
                uv.swap(2, 3);
            }
            let n = (p[1] - p[0])
                .cross(p[3] - p[0])
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let f = &mut self.out.superfici;
            let i: Vec<u32> = (0..4)
                .map(|k| f.vertice(p[k], n, Vec2::from(uv[k]), pen, 1.0))
                .collect();
            f.indici
                .extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            lungo_profilo += d;
        }
    }

    fn bordi(&mut self, indice: u32, seg: usize) {
        let rete = self.rete;
        let s = &rete.regione.strade[indice as usize];
        if s.galleria || s.riempimento || s.sotto_piazza {
            return;
        }
        let cum = &rete.progressive[indice as usize];
        let (a, b) = (campiona(s, cum, seg, 0.0), campiona(s, cum, seg, 1.0));
        if b.s - a.s < 0.05 {
            return;
        }
        let acciaio = Pennello::nuovo(Strato::Metallo).tinto([0.75, 0.77, 0.8]);
        let sasso = Pennello::nuovo(Strato::MuroRustico);
        let cemento = Pennello::nuovo(Strato::Cemento);
        for lato in [-1.0f64, 1.0] {
            if self.occupato(s, seg, lato) {
                continue;
            }
            if s.ponte {
                // impalcato, cordolo e parapetto
                if s.acciottolata || s.larghezza < 4.6 {
                    self.estrudi(
                        &a,
                        &b,
                        lato,
                        &[(0.0, 0.0), (0.0, 0.95), (0.4, 0.95), (0.4, -0.7)],
                        &sasso,
                    );
                } else {
                    self.estrudi(
                        &a,
                        &b,
                        lato,
                        &[(0.0, 0.0), (0.0, 0.2), (0.34, 0.2), (0.34, -0.7)],
                        &cemento,
                    );
                    self.ringhiera(&a, &b, lato, 0.17, 0.2, 1.1, &acciaio);
                }
                continue;
            }
            let (qa, qb) = (a.a(lato * a.mezza), b.a(lato * b.mezza));
            let (na, nb) = (a.lato * lato, b.lato * lato);
            if rete.coperto(
                qa.x + na.x * 0.6,
                qa.y + na.y * 0.6,
                a.p.y,
                indice,
                0.3,
                false,
            ) || rete.coperto(
                qb.x + nb.x * 0.6,
                qb.y + nb.y * 0.6,
                b.p.y,
                indice,
                0.3,
                false,
            ) {
                continue;
            }
            // muro di sostegno: il terreno sta più in basso dell'asfalto
            let pezzi = ((b.s - a.s) / 2.6).ceil().max(1.0) as usize;
            let camp: Vec<(Campione, f64, f64)> = (0..=pezzi)
                .map(|k| {
                    let mut c = campiona(s, cum, seg, k as f64 / pezzi as f64);
                    self.giunta(indice, &mut c);
                    let piede = self.piede(c.a(lato * c.mezza), c.lato * lato);
                    let fuori = if self.banchina(indice, &c, lato) == Banchina::Muretto {
                        CIGLIO
                    } else {
                        0.02
                    };
                    (c, piede, fuori)
                })
                .collect();
            let pen = if veloce(s) {
                cemento
            } else {
                Pennello::nuovo(Strato::MuroSasso)
            };
            for w in camp.windows(2) {
                let ((ca, ga, fa), (cb, gb, fb)) = (w[0], w[1]);
                if ca.p.y - ga <= SALTO_MURO && cb.p.y - gb <= SALTO_MURO {
                    continue;
                }
                let v = |c: &Campione, f: f64, y: f64| self.locale(c.a(lato * (c.mezza + f)), y);
                let giu = |f: f64| if f > 0.1 { 0.045 } else { 0.01 };
                let (ya, yb) = (ca.p.y - giu(fa), cb.p.y - giu(fb));
                let mut p = [
                    v(&ca, fa, (ga - 0.4).min(ya)),
                    v(&cb, fb, (gb - 0.4).min(yb)),
                    v(&cb, fb, yb),
                    v(&ca, fa, ya),
                ];
                // il muro guarda fuori dalla strada
                if lato < 0.0 {
                    p = [p[1], p[0], p[3], p[2]];
                }
                let u0 = if lato < 0.0 { -cb.s } else { ca.s } as f32;
                self.out
                    .superfici
                    .quadro(p, Vec2::new(u0, 0.0), &pen, [0.6, 0.6, 1.0, 1.0]);
            }
            let (sa, sb) = (
                self.scende(qa + na * 0.4, na, a.p.y),
                self.scende(qb + nb * 0.4, nb, b.p.y),
            );
            if sa > 1.5 && sb > 1.5 {
                let stretta = s.senza_righe || (s.larghezza < 5.0 && s.strada_di_valle);
                if stretta {
                    self.estrudi(
                        &a,
                        &b,
                        lato,
                        &[
                            (0.15, -0.05),
                            (0.15, 0.52),
                            (0.18, 0.55),
                            (0.47, 0.55),
                            (0.5, 0.52),
                            (0.5, -0.6),
                        ],
                        &sasso,
                    );
                } else if con_guardrail(s) && self.marciapiede(indice, s, &a, lato) == 0.0 {
                    // nastro a doppia onda
                    self.estrudi(
                        &a,
                        &b,
                        lato,
                        &[
                            (0.47, 0.44),
                            (0.40, 0.47),
                            (0.40, 0.55),
                            (0.46, 0.59),
                            (0.46, 0.63),
                            (0.40, 0.67),
                            (0.40, 0.75),
                            (0.47, 0.78),
                            (0.48, 0.61),
                            (0.47, 0.44),
                        ],
                        &acciaio,
                    );
                    self.montanti(&a, &b, lato, 0.53, 2.0, -0.3, 0.72, 0.045, &acciaio);
                }
            }
        }
        if s.ponte {
            // sotto dell'impalcato
            let v = |c: &Campione, l: f64| self.locale(c.a(l), c.p.y - 0.7);
            let (ma, mb) = (a.mezza + 0.34, b.mezza + 0.34);
            let p = [v(&a, -ma), v(&a, ma), v(&b, mb), v(&b, -mb)];
            self.out.superfici.quadro(p, Vec2::ZERO, &cemento, [0.7; 4]);
        }
    }

    fn montanti(
        &mut self,
        a: &Campione,
        b: &Campione,
        lato: f64,
        fuori: f64,
        passo: f64,
        da: f64,
        a_quota: f64,
        meta: f64,
        pen: &Pennello,
    ) {
        let n0 = (a.s / passo).ceil() as i64;
        let n1 = (b.s / passo).ceil() as i64;
        for k in n0..n1 {
            let t = (k as f64 * passo - a.s) / (b.s - a.s);
            let y = a.p.y + (b.p.y - a.p.y) * t;
            let q = a
                .a(lato * (a.mezza + fuori))
                .lerp(b.a(lato * (b.mezza + fuori)), t);
            let n = a.lato.lerp(b.lato, t).normalize_or(DVec2::X);
            let c = self.locale(q, y + (da + a_quota) / 2.0);
            let x = Vec3::new(n.x as f32, 0.0, n.y as f32) * meta as f32;
            let z = Vec3::new(-n.y as f32, 0.0, n.x as f32) * meta as f32;
            self.out
                .superfici
                .scatola(c, x, Vec3::Y * ((a_quota - da) / 2.0) as f32, z, pen, true);
        }
    }

    fn ringhiera(
        &mut self,
        a: &Campione,
        b: &Campione,
        lato: f64,
        fuori: f64,
        basso: f64,
        alto: f64,
        pen: &Pennello,
    ) {
        let punti = |h: f64| {
            [
                self.locale(a.a(lato * (a.mezza + fuori)), a.p.y + h),
                self.locale(b.a(lato * (b.mezza + fuori)), b.p.y + h),
            ]
        };
        let (cima, m1, m2) = (
            punti(alto),
            punti(basso + 0.12),
            punti((basso + alto) * 0.55),
        );
        self.out.superfici.tubo(&cima, 0.025, 8, pen);
        self.out.superfici.tubo(&m1, 0.014, 5, pen);
        self.out.superfici.tubo(&m2, 0.014, 5, pen);
        self.montanti(a, b, lato, fuori, 2.0, basso - 0.05, alto, 0.02, pen);
        self.montanti(a, b, lato, fuori, 0.25, basso + 0.12, alto, 0.006, pen);
    }

    fn barriere(&mut self) {
        let cemento = Pennello::nuovo(Strato::Cemento).tinto([1.1, 1.1, 1.08]);
        for l in &self.rete.regione.barriere {
            let mut s = 0.0f64;
            for w in l.punti.windows(2) {
                let (a, b) = (DVec3::from(w[0]), DVec3::from(w[1]));
                let d2 = DVec2::new(b.x - a.x, b.z - a.z);
                let lunga = d2.length();
                let m = (a + b) * 0.5;
                if lunga > 0.05 && IdTassello::che_contiene(m.x, m.z) == self.id {
                    let d = d2 / lunga;
                    let finto = |p: DVec3, s: f64| Campione {
                        p,
                        lato: DVec2::new(-d.y, d.x),
                        mezza: 0.0,
                        s,
                        seg: 0,
                    };
                    let (ca, cb) = (finto(a, s), finto(b, s + lunga));
                    match l.tipo {
                        0 => {
                            for lato in [-1.0, 1.0] {
                                self.estrudi(
                                    &cb,
                                    &ca,
                                    lato,
                                    &[
                                        (0.3, -0.1),
                                        (0.3, 0.07),
                                        (0.17, 0.3),
                                        (0.09, 0.84),
                                        (0.0, 0.86),
                                    ],
                                    &cemento,
                                );
                            }
                        }
                        2 => {
                            let h = l.altezza as f64;
                            for lato in [-1.0, 1.0] {
                                self.estrudi(
                                    &cb,
                                    &ca,
                                    lato,
                                    &[
                                        (0.17, -0.4),
                                        (0.17, h - 0.03),
                                        (0.21, h - 0.03),
                                        (0.21, h + 0.04),
                                        (0.0, h + 0.05),
                                    ],
                                    &Pennello::nuovo(Strato::MuroSasso),
                                );
                            }
                        }
                        3 => {
                            let pen = Pennello::nuovo(Strato::Metallo).tinto([0.1, 0.11, 0.1]);
                            self.ringhiera(
                                &ca,
                                &cb,
                                1.0,
                                0.0,
                                0.0,
                                l.altezza.max(0.9) as f64,
                                &pen,
                            );
                        }
                        _ => {
                            let h = l.altezza.max(0.8) as f64;
                            for lato in [-1.0, 1.0] {
                                self.estrudi(
                                    &cb,
                                    &ca,
                                    lato,
                                    &[(0.25, -0.2), (0.32, h * 0.5), (0.27, h), (0.0, h + 0.05)],
                                    &Pennello::nuovo(Strato::Muschio),
                                );
                            }
                        }
                    }
                }
                s += lunga;
            }
        }
    }

    // ------------------------------------------------------------------------------------- segnaletica

    fn segnaletica(&mut self) {
        let arredo = &self.rete.regione.arredo;
        let mio = |p: &[f64; 2]| IdTassello::che_contiene(p[0], p[1]) == self.id;
        let strisce: Vec<_> = arredo.strisce.iter().filter(|p| mio(p)).copied().collect();
        let stop: Vec<_> = arredo.stop.iter().filter(|p| mio(p)).copied().collect();
        let prec: Vec<_> = arredo
            .precedenze
            .iter()
            .filter(|p| mio(p))
            .copied()
            .collect();
        for p in strisce {
            let Some(c) = self.campione_vicino(p, 8.0) else {
                continue;
            };
            // strisce pedonali svizzere: gialle, larghe 50 cm con 50 cm di vuoto, lunghe 4 m
            let n = (c.mezza * 2.0 - 0.3).max(1.0) as i32;
            for k in 0..n {
                let lat = -(n as f64) / 2.0 + 0.5 + k as f64;
                self.decalco(&c, lat, 0.0, 0.25, 2.0, segno::GIALLO);
            }
        }
        for p in stop {
            let Some((_, c, verso)) = verso_incrocio(self.rete, p) else {
                continue;
            };
            // si ferma chi arriva: riga larga 50 cm sulla sua metà di strada (a destra nel suo verso)
            let largo = c.mezza - 0.25;
            self.decalco(
                &c,
                verso * largo * 0.5 + verso * 0.1,
                0.0,
                largo * 0.5 - 0.1,
                0.25,
                segno::BIANCO,
            );
        }
        for q in crate::arredo::semafori::posti(self.rete, Some(self.id)) {
            let c = q.linea;
            let p = c.p;
            if IdTassello::che_contiene(p.x, p.z) != self.id {
                continue;
            }
            // davanti al semaforo: tutta la carreggiata se è a senso unico, se no la propria metà
            let (centro, mezza) = if q.unico {
                (0.0, c.mezza - 0.3)
            } else {
                (q.verso * c.mezza * 0.5, c.mezza * 0.5 - 0.2)
            };
            self.decalco(&c, centro, 0.0, mezza, 0.25, segno::BIANCO);
        }
        for p in prec {
            let Some((_, c, verso)) = verso_incrocio(self.rete, p) else {
                continue;
            };
            self.denti(&c, verso, 0.15, c.mezza);
        }
        self.rotonde();
    }

    /// Chi entra in una rotonda: isola spartitraffico in mezzo alla strada e triangoli di precedenza sulla sua corsia.
    fn rotonde(&mut self) {
        let rete = self.rete;
        for r in &rete.rami {
            let s = &rete.regione.strade[r.strada as usize];
            let p = s.punti[r.punto as usize];
            if IdTassello::che_contiene(p[0], p[2]) != self.id || s.sotto_piazza || s.riempimento {
                continue;
            }
            let nodo = rete.progressive[r.strada as usize][r.punto as usize];
            let via = if r.avanti { 1.0 } else { -1.0 };
            let largo = s.larghezza_in(r.punto as usize) as f64;
            let t0 = r.fuori + 1.2;
            let mut isola = 0.0;
            if s.senso_unico == 0 && largo >= 5.4 && r.retto - t0 > 7.0 {
                let mut lungo = (r.retto - t0 - 2.0).min(10.0);
                // le strisce pedonali restano libere
                for q in &rete.regione.arredo.strisce {
                    if (q[0] - p[0]).hypot(q[1] - p[2]) < t0 + lungo + 3.0
                        && let Some((k, i, t, _)) = rete.piu_vicina(q[0], q[1], 4.0)
                        && k == r.strada
                    {
                        let cum = &rete.progressive[k as usize];
                        let i = i as usize;
                        let d = (cum[i] + (cum[i + 1] - cum[i]) * t - nodo) * via;
                        if d > 0.0 {
                            lungo = lungo.min(d - 2.4 - t0);
                        }
                    }
                }
                if lungo > 2.5 {
                    isola = (largo * 0.28).min(1.8);
                    self.spartitraffico(r.strada, nodo + via * t0, via * lungo, isola / 2.0);
                }
            }
            let entra = s.senso_unico == 0 || (s.senso_unico == 1) != r.avanti;
            if !entra || r.retto - t0 <= 4.0 || largo < 3.2 {
                continue;
            }
            // già dichiarata nei dati lì vicino
            let gia = rete.regione.arredo.precedenze.iter().any(|q| {
                (q[0] - p[0]).hypot(q[1] - p[2]) < t0 + 12.0
                    && verso_incrocio(rete, *q).is_some_and(|v| v.0 == r.strada)
            });
            if gia {
                continue;
            }
            let c = self.campione(r.strada, nodo + via * (t0 + 1.0));
            let (da, a) = if s.senso_unico != 0 {
                (-c.mezza + 0.15, c.mezza - 0.15)
            } else if isola > 0.0 {
                (isola * 0.4, c.mezza)
            } else {
                (0.15, c.mezza)
            };
            self.denti(&c, -via, da, a);
        }
    }

    /// Isola spartitraffico: sagoma allungata a rombo che segue la strada, con il cordolo attorno.
    fn spartitraffico(&mut self, strada: u32, inizio: f64, lungo: f64, mezza: f64) {
        let punto = |t: f64, l: f64| {
            let c = self.campione(strada, inizio + lungo * t);
            let q = c.a(mezza * l);
            DVec3::new(q.x, c.p.y, q.y)
        };
        let giro = [
            (0.0, 0.0),
            (0.05, 0.42),
            (0.18, 0.75),
            (0.45, 1.0),
            (0.75, 0.6),
            (0.97, 0.2),
            (1.0, 0.0),
            (0.97, -0.2),
            (0.75, -0.6),
            (0.45, -1.0),
            (0.18, -0.75),
            (0.05, -0.42),
        ]
        .map(|(t, l)| punto(t, l));
        let centro = punto(0.45, 0.0);
        let pen = self.pavimento(DVec2::new(centro.x, centro.z));
        self.rialzo(&giro, centro, 0.14, 0.01, &pen);
    }

    /// Le isole erbose al centro delle rotonde: il cordolo segue il bordo interno dell'asfalto.
    fn isole(&mut self) {
        let rete = self.rete;
        for isola in &rete.isole {
            let o = isola.centro;
            if IdTassello::che_contiene(o.x, o.z) != self.id {
                continue;
            }
            let mut giro: Vec<(f64, DVec3)> = Vec::new();
            for s in &isola.anello {
                let cum = &rete.progressive[*s as usize];
                let tot = cum[cum.len() - 1];
                let n = (tot / 1.5).ceil().max(2.0) as usize;
                let lato = rete.interni.get(s).copied().unwrap_or(1.0);
                for k in 0..n {
                    let c = self.campione(*s, tot * k as f64 / n as f64);
                    let q = c.a(lato * c.mezza);
                    let ang = (q.y - o.z).atan2(q.x - o.x);
                    giro.push((ang, DVec3::new(q.x, c.p.y, q.y)));
                }
            }
            giro.sort_by(|a, b| a.0.total_cmp(&b.0));
            giro.dedup_by(|a, b| a.1.distance(b.1) < 0.4);
            let punti: Vec<DVec3> = giro.into_iter().map(|q| q.1).collect();
            if punti.len() < 6 {
                continue;
            }
            let raggio = punti
                .iter()
                .map(|p| (p.x - o.x).hypot(p.z - o.z))
                .fold(f64::MAX, f64::min);
            let centro = DVec3::new(
                o.x,
                punti.iter().map(|p| p.y).sum::<f64>() / punti.len() as f64,
                o.z,
            );
            self.rialzo(
                &punti,
                centro,
                0.35,
                (raggio * 0.05).min(0.45),
                &Pennello::nuovo(Strato::Prato),
            );
        }
    }

    /// Superficie rialzata chiusa (isole): cordolo di granito largo `cordolo` lungo il contorno, dentro il piano che sale
    /// di `cupola` verso il centro. Le stesse facce vanno alla fisica.
    fn rialzo(&mut self, giro: &[DVec3], centro: DVec3, cordolo: f64, cupola: f64, pen: &Pennello) {
        let n = giro.len();
        let granito = Pennello::nuovo(Strato::Granito);
        let o = self.origine;
        let l = |p: DVec3| Vec3::new((p.x - o.x) as f32, p.y as f32, (p.z - o.y) as f32);
        let su = |p: DVec3, h: f64| p + DVec3::Y * h;
        // verso il centro di tanti metri
        let dentro = |p: DVec3, m: f64| {
            let d = (p.x - centro.x).hypot(p.z - centro.z).max(0.01);
            p.lerp(DVec3::new(centro.x, p.y, centro.z), (m / d).min(0.7))
        };
        // si gira sempre nello stesso senso: il contorno può arrivare in tutti e due
        let area: f64 = (0..n)
            .map(|k| {
                let (a, b) = (giro[k] - centro, giro[(k + 1) % n] - centro);
                a.x * b.z - b.x * a.z
            })
            .sum();
        let anelli = 3;
        let alza = |p: DVec3, k: usize| {
            // k = 0 all'interno del cordolo, `anelli` al centro
            let t = k as f64 / anelli as f64;
            let q = dentro(p, cordolo);
            let cima = DVec3::new(centro.x, centro.y, centro.z);
            let h = ALTO_CORDOLO + cupola * (1.0 - (1.0 - t).powi(2));
            su(q.lerp(cima, t), h)
        };
        for k in 0..n {
            let (mut a, mut b) = (giro[k], giro[(k + 1) % n]);
            if area < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            let (a0, b0) = (su(a, -0.06), su(b, -0.06));
            let (a1, b1) = (su(a, ALTO_CORDOLO - 0.015), su(b, ALTO_CORDOLO - 0.015));
            let (a2, b2) = (
                su(dentro(a, 0.02), ALTO_CORDOLO),
                su(dentro(b, 0.02), ALTO_CORDOLO),
            );
            let (a3, b3) = (alza(a, 0), alza(b, 0));
            let f = &mut self.out.superfici;
            // girando in senso orario visto dall'alto le facce guardano fuori e in su
            f.quadro(
                [l(b0), l(a0), l(a1), l(b1)],
                Vec2::ZERO,
                &granito,
                [0.45, 0.45, 1.0, 1.0],
            );
            f.quadro([l(b1), l(a1), l(a2), l(b2)], Vec2::ZERO, &granito, [1.0; 4]);
            f.quadro([l(b2), l(a2), l(a3), l(b3)], Vec2::ZERO, &granito, [1.0; 4]);
            for j in 0..anelli {
                let q = [alza(b, j), alza(a, j), alza(a, j + 1), alza(b, j + 1)];
                let base = q.map(|p| {
                    let v = l(p);
                    // normale liscia: la cupola è bassissima
                    let r = Vec3::new((p.x - centro.x) as f32, 0.0, (p.z - centro.z) as f32);
                    let pende = (2.0 * cupola / r.length().max(1.0) as f64) as f32;
                    let nn = (Vec3::Y + r.normalize_or_zero() * pende * 0.5).normalize();
                    f.vertice(v, nn, Vec2::new(v.x, v.z), pen, 1.0)
                });
                f.triangolo(base[0], base[1], base[2]);
                if j + 1 < anelli {
                    f.triangolo(base[0], base[2], base[3]);
                }
                self.out.marciapiedi.push([q[0], q[1], q[2]]);
                if j + 1 < anelli {
                    self.out.marciapiedi.push([q[0], q[2], q[3]]);
                }
            }
            let (ea, eb) = (su(a, ALTO_CORDOLO), su(b, ALTO_CORDOLO));
            self.out.marciapiedi.push([eb, ea, a3]);
            self.out.marciapiedi.push([eb, a3, b3]);
        }
    }

    fn campione_vicino(&self, p: [f64; 2], raggio: f64) -> Option<Campione> {
        let (s, i, t, _) = self.rete.piu_vicina(p[0], p[1], raggio)?;
        let strada = &self.rete.regione.strade[s as usize];
        if strada.sotto_piazza {
            return None;
        }
        Some(campiona(
            strada,
            &self.rete.progressive[s as usize],
            i as usize,
            t,
        ))
    }
}

/// Punto di stop o precedenza: campione arretrato fuori dall'incrocio e lato (+1 se si arriva nel verso dei punti).
pub fn verso_incrocio(rete: &Rete, p: [f64; 2]) -> Option<(u32, Campione, f64)> {
    let (s, i, t, _) = rete.piu_vicina(p[0], p[1], 5.0)?;
    let strada = &rete.regione.strade[s as usize];
    let cum = &rete.progressive[s as usize];
    let qui = campiona(strada, cum, i as usize, t).s;
    let tot = cum[cum.len() - 1];
    // incrocio più vicino lungo la strada
    let mut meglio: Option<(f64, f64)> = None;
    for n in &rete.regione.incroci {
        for b in n.bracci.iter().filter(|b| b.strada == s) {
            let d = cum[b.punto as usize] - qui;
            if d.abs() < 30.0 && meglio.is_none_or(|m| d.abs() < m.0.abs()) {
                meglio = Some((d, cum[b.punto as usize]));
            }
        }
    }
    let (d, nodo) = meglio?;
    let verso = if d.abs() < 0.5 {
        if nodo > tot / 2.0 { 1.0 } else { -1.0 }
    } else {
        d.signum()
    };
    // si arretra finché non si è più sopra l'altra strada
    let mut q = qui.min(tot).max(0.0);
    for _ in 0..24 {
        let c = campiona_a(strada, cum, q);
        if !rete.coperto(c.p.x, c.p.z, c.p.y, s, 1.4, false) {
            return Some((s, c, verso));
        }
        q -= verso * 0.5;
        if q < 0.0 || q > tot {
            return None;
        }
    }
    None
}

/// Larghezza del marciapiede costruito a `dist` metri dall'inizio della strada, sul lato dato (0 = non c'è).
pub fn marciapiede_qui(
    rete: &Rete,
    id: IdTassello,
    att: &Attorno,
    strada: u32,
    dist: f64,
    lato: f64,
) -> f64 {
    let s = &rete.regione.strade[strada as usize];
    if s.punti.len() < 2 {
        return 0.0;
    }
    let c = Cantiere {
        rete,
        att,
        origine: DVec2::ZERO,
        id,
        out: StradeTassello::default(),
    };
    c.marciapiede(strada, s, &c.campione(strada, dist), lato)
}

/// Diagnosi: metri di marciapiede del tassello e capi che finiscono nel nulla, con il motivo.
pub fn capi_liberi(rete: &Rete, id: IdTassello, att: &Attorno) -> (f64, Vec<(DVec2, String)>) {
    let (x, z) = id.angolo();
    let c = Cantiere {
        rete,
        att,
        origine: DVec2::new(x, z),
        id,
        out: StradeTassello::default(),
    };
    let (mut metri, mut capi) = (0.0, Vec::new());
    for t in c.tratti() {
        let n = t.sezioni.len();
        let lungo = t.sezioni[n - 1].3 - t.sezioni[0].3;
        if t.unito == [false; 2] && lungo < CORTO {
            continue;
        }
        for w in t.sezioni.windows(2) {
            if IdTassello::che_contiene(w[0].0.x, w[0].0.y) == id {
                metri += w[1].3 - w[0].3;
            }
        }
        for (k, (s, p)) in [(0, (0, 1)), (1, (n - 1, n - 2))] {
            let (s, p) = (t.sezioni[s], t.sezioni[p]);
            if t.unito[k] || IdTassello::che_contiene(s.0.x, s.0.y) != id {
                continue;
            }
            // un passo più in là, dove starebbe il marciapiede
            let q = s.0 + (s.0 - p.0).normalize_or(DVec2::X) * 0.6;
            let q = q + (s.1 - s.0).normalize_or(DVec2::X) * 0.9;
            let motivo = if rete.coperto(q.x, q.y, s.2, u32::MAX, 1.2, false) {
                "strada"
            } else if (att.edificio)(q.x, q.y, s.2 + 1.0) {
                "casa"
            } else if (att.urbano)(q.x, q.y) < 0.07 {
                "campagna"
            } else {
                "altro"
            };
            capi.push((s.0, format!("{motivo} {lungo:.0} m")));
        }
    }
    (metri, capi)
}

fn normale_strada(camp: &[Campione], k: usize, v: &(DVec2, f64, f64, bool)) -> Vec3 {
    let a = &camp[k.saturating_sub(1)];
    let b = &camp[(k + 1).min(camp.len() - 1)];
    let lungo = b.p - a.p;
    let c = &camp[k];
    let mut lato = DVec3::new(c.lato.x, 0.0, c.lato.y);
    // sul bordo esterno della banchina la normale segue la scarpata
    let fuori = v.2.abs() - c.mezza;
    if fuori > 1.0 {
        lato = lato * (1.1 * v.2.signum()) + DVec3::Y * (v.1 - c.p.y + 0.03);
        if v.2 < 0.0 {
            lato = -lato;
        }
    }
    let n = lato.cross(lungo).normalize_or(DVec3::Y);
    let n = if n.y < 0.0 { -n } else { n };
    n.as_vec3()
}

/// Tutte le strade che passano dal tassello.
pub fn costruisci(rete: &Rete, id: IdTassello, att: &Attorno) -> StradeTassello {
    let (x, z) = id.angolo();
    let mut c = Cantiere {
        rete,
        att,
        origine: DVec2::new(x, z),
        id,
        out: StradeTassello::default(),
    };
    let vuoto = Vec::new();
    let segmenti = rete.per_tassello.get(&id).unwrap_or(&vuoto);
    for (s, i) in segmenti {
        c.asfalto(*s, *i as usize, true);
    }
    let mut larga = std::mem::take(&mut c.out.strada);
    for (s, i) in segmenti {
        c.asfalto(*s, *i as usize, false);
        c.bordi(*s, *i as usize);
    }
    // da qui in poi raccordi, strisce e scritte: da lontano restano i pezzi più grandi di un punto dello schermo
    let asfalto = c.out.strada.indici.len();
    let tratti = c.tratti();
    let pianta = Pianta::nuova(&tratti);
    for (k, t) in tratti.iter().enumerate() {
        c.posa(k, t, &pianta);
    }
    if let Some(r) = rete.raccordi_per_tassello.get(&id) {
        for k in r {
            c.raccordo(*k);
        }
    }
    c.segnaletica();
    c.isole();
    c.barriere();
    let mut resto = c.out.strada.clone();
    resto.indici.drain(..asfalto);
    larga.unisci(&resto.leggera(0.3));
    c.out.strada_larga = larga;
    c.out
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_dati::formato::{Braccio, Incrocio, Regione};
    use std::sync::Arc;

    fn rete_a_t() -> Rete {
        let punti = |a: [f64; 2], b: [f64; 2]| -> Vec<[f64; 3]> {
            (0..=20)
                .map(|k| {
                    let t = k as f64 / 20.0;
                    [a[0] + (b[0] - a[0]) * t, 200.0, a[1] + (b[1] - a[1]) * t]
                })
                .collect()
        };
        let r = Regione {
            strade: vec![
                Strada {
                    punti: punti([150.0, 250.0], [250.0, 250.0]),
                    larghezza: 7.0,
                    tipo: TipoStrada::Principale,
                    ..Default::default()
                },
                Strada {
                    punti: punti([200.0, 250.0], [200.0, 350.0]),
                    larghezza: 5.0,
                    grado: 1,
                    ..Default::default()
                },
            ],
            incroci: vec![Incrocio {
                centro: [200.0, 200.0, 250.0],
                bracci: vec![
                    Braccio {
                        strada: 0,
                        punto: 10,
                        verso: 1,
                    },
                    Braccio {
                        strada: 0,
                        punto: 10,
                        verso: -1,
                    },
                    Braccio {
                        strada: 1,
                        punto: 0,
                        verso: 1,
                    },
                ],
            }],
            ..Default::default()
        };
        Rete::nuova(Arc::new(r))
    }

    #[test]
    fn incrocio_a_t() {
        let rete = rete_a_t();
        assert_eq!(rete.raccordi.len(), 2, "due raccordi, uno per angolo");
        let att = Attorno {
            terreno: &|_, _| 199.85,
            edificio: &|_, _, _| false,
            urbano: &|_, _| 0.2,
        };
        let s = costruisci(&rete, IdTassello::new(0, 0), &att);
        s.strada.controlla().unwrap();
        s.superfici.controlla().unwrap();
        // tutto l'asfalto guarda in su
        for t in s.strada.indici.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(s.strada.posizioni[i as usize]));
            assert!((b - a).cross(c - a).y > -1e-6, "{a} {b} {c}");
        }
        assert!(!s.marciapiedi.is_empty());
        // i piani dei marciapiedi (normale quasi verticale) guardano in su
        let giu = s.superfici.normali.iter().filter(|n| n[1] < -0.5).count();
        assert_eq!(giu, 0);
        assert!(s.superfici.normali.iter().filter(|n| n[1] > 0.9).count() > 100);
        // nessun marciapiede in mezzo alla strada che entra
        for t in &s.marciapiedi {
            let m = (t[0] + t[1] + t[2]) / 3.0;
            assert!(
                !((m.x - 200.0).abs() < 2.3 && m.z > 254.0 && m.z < 349.0),
                "{m}"
            );
            assert!(
                (m.z - 250.0).abs() > 3.4 || (m.x - 200.0).abs() < 60.0 && m.z > 253.4,
                "{m}"
            );
        }
    }

    fn capi(r: Regione) -> (f64, Vec<(DVec2, String)>) {
        let rete = Rete::nuova(Arc::new(r));
        let att = Attorno {
            terreno: &|_, _| 199.85,
            edificio: &|_, _, _| false,
            urbano: &|_, _| 0.2,
        };
        let id = IdTassello::new(0, 0);
        costruisci(&rete, id, &att).superfici.controlla().unwrap();
        capi_liberi(&rete, id, &att)
    }

    fn via(punti: &[[f64; 2]]) -> Strada {
        Strada {
            punti: punti.iter().map(|p| [p[0], 200.0, p[1]]).collect(),
            larghezza: 6.0,
            tipo: TipoStrada::Secondaria,
            ..Default::default()
        }
    }

    #[test]
    fn il_marciapiede_non_si_interrompe_tra_due_tronconi() {
        // la stessa via spezzata in due, con una piega e il secondo troncone disegnato al contrario
        let (metri, liberi) = capi(Regione {
            strade: vec![
                via(&[[100.0, 250.0], [150.0, 250.0], [200.0, 250.0]]),
                via(&[[290.0, 290.0], [245.0, 270.0], [200.0, 250.0]]),
            ],
            ..Default::default()
        });
        assert_eq!(liberi.len(), 4, "solo i due capi della via: {liberi:?}");
        assert!(liberi.iter().all(|c| (c.0.x - 200.0).abs() > 80.0));
        assert!((metri - 2.0 * 198.5).abs() < 8.0, "{metri}");
    }

    #[test]
    fn muri_e_testate_guardano_fuori() {
        // terreno mezzo metro più in basso e niente abitato oltre x = 200: marciapiede che finisce, poi muretto
        let r = Regione {
            strade: vec![via(&[[100.0, 250.0], [200.0, 250.0], [300.0, 250.0]])],
            ..Default::default()
        };
        let rete = Rete::nuova(Arc::new(r));
        let att = Attorno {
            terreno: &|_, _| 199.3,
            edificio: &|_, _, _| false,
            urbano: &|x, _| if x < 200.0 { 0.2 } else { 0.0 },
        };
        let s = costruisci(&rete, IdTassello::new(0, 0), &att);
        let f = &s.superfici;
        let numero = |s| Strato::TUTTI.iter().position(|q| *q == s).unwrap() as f32;
        let (mut muri, mut capi) = (0, 0);
        for t in f.indici.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
            let n = (b - a).cross(c - a).normalize_or_zero();
            let m = (a + b + c) / 3.0;
            let strato = f.uv1[t[0] as usize][0];
            if strato == numero(Strato::MuroSasso) && m.x > 212.0 && m.x < 298.0 {
                assert!(
                    n.z * (m.z - 250.0) > 0.0,
                    "muro girato verso la strada: {m} {n}"
                );
                muri += 1;
            }
            if strato == numero(Strato::Granito) && n.x.abs() > 0.9 {
                let fuori = if m.x < 150.0 { -1.0 } else { 1.0 };
                assert!(
                    n.x * fuori > 0.0,
                    "testata girata verso il marciapiede: {m} {n}"
                );
                capi += 1;
            }
        }
        assert!(muri > 20 && capi == 8, "{muri} {capi}");
    }

    #[test]
    fn la_mezzeria_si_ferma_alle_strisce() {
        let mut r = Regione {
            strade: vec![via(&[[100.0, 250.0], [200.0, 250.0]])],
            ..Default::default()
        };
        r.strade[0].larghezza = 7.0;
        r.arredo.strisce = vec![[150.0, 250.0]];
        let rete = Rete::nuova(Arc::new(r));
        let att = Attorno {
            terreno: &|_, _| 199.85,
            edificio: &|_, _, _| false,
            urbano: &|_, _| 0.2,
        };
        let s = costruisci(&rete, IdTassello::new(0, 0), &att).strada;
        let (mut dentro, mut fuori) = (0, 0);
        for (k, u) in s.uv1.iter().enumerate() {
            if u[0] < 0.0 || s.uv[k][0].abs() > 0.1 {
                continue;
            }
            if (s.uv[k][1] - 50.0).abs() < 2.1 {
                assert_eq!(s.colori[k][2], 0.0);
                dentro += 1;
            } else if (s.uv[k][1] - 50.0).abs() > 2.2 {
                assert_eq!(s.colori[k][2], 1.0);
                fuori += 1;
            }
        }
        assert!(dentro > 0 && fuori > 50, "{dentro} {fuori}");
    }

    #[test]
    fn rotonda_con_isola() {
        let anello: Vec<[f64; 2]> = (0..=24)
            .map(|k| {
                let a = f64::from(k % 24) / 24.0 * std::f64::consts::TAU;
                [250.0 + 12.0 * a.cos(), 250.0 + 12.0 * a.sin()]
            })
            .collect();
        let mut tondo = via(&anello);
        tondo.rotonda = true;
        tondo.senso_unico = 1;
        let r = Regione {
            strade: vec![
                tondo,
                via(&[[262.0, 250.0], [300.0, 250.0], [340.0, 250.0]]),
            ],
            incroci: vec![Incrocio {
                centro: [262.0, 200.0, 250.0],
                bracci: [(0, 0, 1), (0, 24, -1), (1, 0, 1)]
                    .map(|(strada, punto, verso)| Braccio {
                        strada,
                        punto,
                        verso,
                    })
                    .to_vec(),
            }],
            ..Default::default()
        };
        let rete = Rete::nuova(Arc::new(r));
        assert_eq!((rete.isole.len(), rete.rami.len()), (1, 1));
        let att = Attorno {
            terreno: &|_, _| 199.85,
            edificio: &|_, _, _| false,
            urbano: &|_, _| 0.2,
        };
        let s = costruisci(&rete, IdTassello::new(0, 0), &att);
        s.superfici.controlla().unwrap();
        // l'isola guarda in su e le ruote ci poggiano sopra
        let prato = Strato::TUTTI
            .iter()
            .position(|q| *q == Strato::Prato)
            .unwrap() as f32;
        let f = &s.superfici;
        let erba: Vec<_> = f
            .indici
            .chunks(3)
            .filter(|t| f.uv1[t[0] as usize][0] == prato)
            .collect();
        assert!(!erba.is_empty());
        for t in erba {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
        let sopra = |x: f64, z: f64| {
            s.marciapiedi.iter().any(|t| {
                let l = |a: DVec3, b: DVec3| (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
                let q = [l(t[0], t[1]), l(t[1], t[2]), l(t[2], t[0])];
                q.iter().all(|v| *v >= 0.0) || q.iter().all(|v| *v <= 0.0)
            })
        };
        assert!(sopra(252.0, 251.0), "isola centrale");
        assert!(
            sopra(262.0 + 3.0 + 1.2 + 4.0, 250.0),
            "isola spartitraffico"
        );
        assert!(!sopra(262.0, 250.5), "l'anello resta libero");
    }

    #[test]
    fn il_codice_sta_in_un_f32() {
        let s = Strada {
            larghezza: 12.0,
            corsie: 4,
            ..Default::default()
        };
        let c = codice(&s, Fondo::Cemento, -3, true, true, 63);
        assert_eq!(c as u32 as f32, c);
        assert_eq!((c as u32) & 15, 4);
        assert_eq!((c as u32 >> 5) & 7, 6);
        assert_eq!((c as u32 >> 10) & 3, 3);
    }
}
