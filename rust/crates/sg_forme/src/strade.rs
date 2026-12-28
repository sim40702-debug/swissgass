//! Geometria delle strade di un tassello: asfalto con i bordi che si sbriciolano, raccordi, marciapiedi con cordolo,
//! segnaletica, muri, guardrail, barriere e ponti.

use crate::caso::Caso;
use crate::forma::{Forma, Pennello};
use crate::rete::{Rete, veloce};
use crate::strato::Strato;
use glam::{DVec2, DVec3, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Strada, Superficie, TipoStrada};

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

    /// Larghezza del marciapiede sul lato dato, 0 = niente. Regole di `aggiungiMarciapiedi`.
    fn marciapiede(&self, indice: u32, s: &Strada, c: &Campione, lato: f64) -> f64 {
        if !con_marciapiede(s) || s.ponte || s.galleria || s.sotto_piazza {
            return 0.0;
        }
        if let Some(tagli) = self.rete.tagli.get(&indice) {
            let cum = &self.rete.progressive[indice as usize];
            for g in tagli {
                let fuori = if g.avanti {
                    c.s - cum[g.punto as usize]
                } else {
                    cum[g.punto as usize] - c.s
                };
                let taglio = if g.avanti == (lato > 0.0) { g.l } else { g.r };
                if taglio > 0.0 && fuori > -0.01 && fuori < taglio - 0.03 {
                    return 0.0;
                }
            }
        }
        if (self.att.urbano)(c.p.x, c.p.z) < 0.07 && s.marciapiede != 2 {
            return 0.0;
        }
        if self.occupato(s, c.seg, lato) {
            return 0.0;
        }
        let q = c.a(lato * (c.mezza + 0.9));
        if self.rete.coperto(q.x, q.y, c.p.y, indice, 1.2, false) {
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

    // ---------------------------------------------------------------------------------------------- asfalto

    fn asfalto(&mut self, indice: u32, seg: usize) {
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
        let pezzi = (lunga / 2.6).ceil().max(1.0) as usize;
        let campioni: Vec<Campione> = (0..=pezzi)
            .map(|k| campiona(s, cum, seg, k as f64 / pezzi as f64))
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
        let seme = indice.wrapping_mul(2_654_435_761) >> 20;
        let fondo = if s.ponte && !veloce(s) && s.larghezza < 4.6 && s.acciottolata {
            Fondo::Acciottolato
        } else {
            fondo_di(s)
        };
        let cod = codice(s, fondo, cuc, bordi, continua, seme);

        let mut file: Vec<Vec<(DVec2, f64, f64, bool)>> = Vec::with_capacity(campioni.len());
        let mut luci: Vec<[f32; 3]> = Vec::with_capacity(campioni.len());
        for c in &campioni {
            let h = c.mezza;
            let banchina = |lato: f64| -> bool {
                !s.ponte
                    && !s.galleria
                    && !s.riempimento
                    && !self.occupato(s, seg, lato)
                    && self.marciapiede(indice, s, c, lato) == 0.0
            };
            let (bs, bd) = (banchina(-1.0), banchina(1.0));
            let mut lat: Vec<f64> = vec![-h - 1.5, -h - 0.4, -h];
            let interni = (h / 1.8).ceil().max(1.0) as i32;
            for k in 1 - interni..interni {
                lat.push(h * k as f64 / interni as f64);
            }
            lat.extend([h, h + 0.4, h + 1.5]);
            let fila = lat
                .iter()
                .map(|l| {
                    let q = c.a(*l);
                    let (mut y, mut coperto) = (c.p.y, false);
                    let fuori = l.abs() - h;
                    if fuori > 0.01 {
                        let c_e = if *l < 0.0 { bs } else { bd };
                        if !c_e {
                            // niente banchina: il vertice torna sul bordo e il pezzo sparisce
                            let q = c.a(l.signum() * h);
                            return (q, y, *l, true);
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
                accesa(0.0, centro),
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
                    f.normali
                        .push(normale_strada(&campioni, ck, self.att, v.2).to_array());
                    f.uv.push([v.2 as f32, c.s as f32]);
                    f.uv1.push([c.mezza as f32, cod]);
                    f.colori.push([lu[0], lu[1], lu[2], 1.0]);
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
        self.usura(indice, s, &campioni, urbano, lunga);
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
            let y = self
                .rete
                .piu_vicina(q.x, q.y, 12.0)
                .map(|(s, i, t, _)| {
                    let (p, r) = self.rete.segmento(s, i);
                    p.y + (r.y - p.y) * t
                })
                .filter(|y| (y - c.p.y).abs() < 1.0)
                .unwrap_or(c.p.y);
            let p = self.locale(q, y + 0.006);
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

    fn raccordo(&mut self, k: u32) {
        let r = self.rete.raccordi[k as usize].clone();
        let s = &self.rete.regione.strade[r.strada_a as usize];
        let cod = codice(s, fondo_di(s), 0, false, false, k);
        let passi = ((r.df.abs() / (std::f64::consts::PI / 12.0)).ceil() as usize).max(4);
        let base = self.out.strada.posizioni.len() as u32;
        let metti = |cantiere: &mut Self, q: DVec2, y: f64| {
            let p = cantiere.locale(q, y);
            let f = &mut cantiere.out.strada;
            f.posizioni.push(p.to_array());
            f.normali.push([0.0, 1.0, 0.0]);
            // nessuna riga e nessun bordo: laterale 0 in una strada larghissima
            f.uv.push([0.0, (q.x + q.y) as f32 % 512.0]);
            f.uv1.push([50.0, cod]);
            f.colori.push([0.0, 0.0, 0.0, 1.0]);
        };
        metti(self, DVec2::new(r.angolo.x, r.angolo.z), r.angolo.y - 0.004);
        for i in 0..=passi {
            let t = i as f64 / passi as f64;
            let f = r.f1 + r.df * t;
            let q = r.centro + DVec2::new(f.cos(), f.sin()) * r.raggio;
            metti(self, q, r.t1.y + (r.t2.y - r.t1.y) * t - 0.004);
        }
        for i in 0..passi as u32 {
            let (a, b) = (base + 1 + i, base + 2 + i);
            let pa = Vec3::from(self.out.strada.posizioni[a as usize]);
            let pb = Vec3::from(self.out.strada.posizioni[b as usize]);
            let pc = Vec3::from(self.out.strada.posizioni[base as usize]);
            let su = (pa - pc).cross(pb - pc).y > 0.0;
            let t = if su { [base, a, b] } else { [base, b, a] };
            self.out.strada.indici.extend_from_slice(&t);
        }
        // il marciapiede gira l'angolo
        let c = &self.rete.regione.strade[r.strada_c as usize];
        if !(con_marciapiede(s) && con_marciapiede(c)) || s.ponte || c.ponte {
            return;
        }
        let o = r.centro;
        if (self.att.urbano)(o.x, o.y) < 0.07 || (self.att.edificio)(o.x, o.y, r.angolo.y + 1.0) {
            return;
        }
        let largo = (r.raggio * 0.7).min(1.9);
        let r0 = (r.raggio - largo).max(0.25);
        let fila: Vec<(DVec2, DVec2, f64, f64)> = (0..=passi)
            .map(|i| {
                let t = i as f64 / passi as f64;
                let f = r.f1 + r.df * t;
                let d = DVec2::new(f.cos(), f.sin());
                let y = r.t1.y + (r.t2.y - r.t1.y) * t;
                (o + d * r.raggio, o + d * r0, y, r.df.abs() * r.raggio * t)
            })
            .collect();
        let pen = self.pavimento(o);
        for w in fila.windows(2) {
            self.pezzo_marciapiede(&w[0], &w[1], ALTO_CORDOLO, ALTO_CORDOLO, r.df < 0.0, &pen);
        }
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
        a: &(DVec2, DVec2, f64, f64),
        b: &(DVec2, DVec2, f64, f64),
        ha: f64,
        hb: f64,
        gira: bool,
        pen: &Pennello,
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
        let mut quadro = |p: [Vec3; 4], uv: [[f32; 2]; 4], pen: &Pennello, ao: [f32; 4]| {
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
        );
        let (ma, mb) = (a.0.lerp(a.1, 0.02 / la), b.0.lerp(b.1, 0.02 / lb));
        quadro(
            [v(b.0, yb - 0.015), v(a.0, ya - 0.015), v(ma, ya), v(mb, yb)],
            [[sb, 0.15], [sa, 0.15], [sa, 0.17], [sb, 0.17]],
            &granito,
            [1.0; 4],
        );
        quadro(
            [v(mb, yb), v(ma, ya), v(ca, ya + 0.002), v(cb, yb + 0.002)],
            [[sb, 0.17], [sa, 0.17], [sa, 0.3], [sb, 0.3]],
            &granito,
            [1.0; 4],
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
        );
        // bordo esterno: scende fino al terreno
        let (ta, tb) = (
            (self.att.terreno)(a.1.x, a.1.y).min(za) - 0.25,
            (self.att.terreno)(b.1.x, b.1.y).min(zb) - 0.25,
        );
        quadro(
            [v(b.1, zb), v(a.1, za), v(a.1, ta), v(b.1, tb)],
            [[sb, 0.0], [sa, 0.0], [sa, 0.4], [sb, 0.4]],
            &Pennello::nuovo(Strato::Cemento),
            [1.0, 1.0, 0.5, 0.5],
        );
        let m = |q: DVec2, y: f64| DVec3::new(q.x, y, q.y);
        let g = [m(a.0, ya), m(b.0, yb), m(b.1, zb), m(a.1, za)];
        self.out.marciapiedi.push([g[0], g[1], g[2]]);
        self.out.marciapiedi.push([g[0], g[2], g[3]]);
    }

    fn marciapiedi(&mut self, indice: u32) {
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
        let mut ss: Vec<f64> = (0..=n).map(|k| tot * k as f64 / n as f64).collect();
        let vuoti = Vec::new();
        let tagli = rete.tagli.get(&indice).unwrap_or(&vuoti);
        let mut fermi = Vec::new();
        for g in tagli {
            for taglio in [g.l, g.r] {
                if taglio > 0.0 {
                    let q = cum[g.punto as usize] + if g.avanti { taglio } else { -taglio };
                    if q > 0.1 && q < tot - 0.1 {
                        ss.push(q);
                        fermi.push(q);
                    }
                }
            }
        }
        ss.sort_by(f64::total_cmp);
        ss.dedup_by(|a, b| (*a - *b).abs() < 0.15 && !fermi.contains(a));
        // serve lavorare solo se la strada passa da questo tassello (con un po' di margine per i tratti a cavallo)
        let camp: Vec<Campione> = ss.iter().map(|d| campiona_a(s, cum, *d)).collect();
        let (x0, z0) = (self.origine.x, self.origine.y);
        let lato_t = sg_dati::coord::LATO_TASSELLO;
        let qui = |c: &Campione, m: f64| {
            c.p.x > x0 - m && c.p.x < x0 + lato_t + m && c.p.z > z0 - m && c.p.z < z0 + lato_t + m
        };
        for lato in [-1.0f64, 1.0] {
            let larghi: Vec<f64> = camp
                .iter()
                .map(|c| {
                    if qui(c, 12.0) {
                        self.marciapiede(indice, s, c, lato)
                    } else {
                        0.0
                    }
                })
                .collect();
            // altezza: ai capi liberi il marciapiede scende con uno smusso; contro un raccordo resta alto
            let alti: Vec<f64> = (0..camp.len())
                .map(|k| {
                    let mut m: f64 = 1.0;
                    for verso in [-1i64, 1] {
                        let mut j = k as i64;
                        loop {
                            let p = j + verso;
                            if (camp[j as usize].s - camp[k].s).abs() > 4.0 {
                                break;
                            }
                            if p < 0 || p >= camp.len() as i64 {
                                break;
                            }
                            if larghi[p as usize] == 0.0 {
                                let capo = camp[j as usize].s;
                                if !fermi.iter().any(|f| (f - capo).abs() < 0.2)
                                    && qui(&camp[p as usize], 11.0)
                                {
                                    m = m.min((camp[k].s - capo).abs() / 1.6);
                                }
                                break;
                            }
                            j = p;
                        }
                    }
                    0.015 + (ALTO_CORDOLO - 0.015) * m.clamp(0.0, 1.0)
                })
                .collect();
            for k in 0..camp.len() - 1 {
                if larghi[k] == 0.0 || larghi[k + 1] == 0.0 {
                    continue;
                }
                let (a, b) = (&camp[k], &camp[k + 1]);
                let mezzo = (a.p + b.p) * 0.5;
                if IdTassello::che_contiene(mezzo.x, mezzo.z) != self.id {
                    continue;
                }
                let sez = |c: &Campione, w: f64| {
                    (c.a(lato * c.mezza), c.a(lato * (c.mezza + w)), c.p.y, c.s)
                };
                let pen = self.pavimento(DVec2::new(mezzo.x, mezzo.z));
                self.pezzo_marciapiede(
                    &sez(a, larghi[k]),
                    &sez(b, larghi[k + 1]),
                    alti[k],
                    alti[k + 1],
                    lato < 0.0,
                    &pen,
                );
            }
        }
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
            let giu = |q: DVec2, n: DVec2| {
                (self.att.terreno)(q.x, q.y)
                    .min((self.att.terreno)(q.x + n.x * 1.2, q.y + n.y * 1.2))
            };
            let (ga, gb) = (giu(qa, na), giu(qb, nb));
            if a.p.y - ga > 0.45 || b.p.y - gb > 0.45 {
                let pen = if veloce(s) {
                    cemento
                } else {
                    Pennello::nuovo(Strato::MuroSasso)
                };
                let v = |q: DVec2, n: DVec2, y: f64| self.locale(q + n * 0.02, y);
                let (ya, yb) = (a.p.y - 0.01, b.p.y - 0.01);
                let mut p = [
                    v(qa, na, (ga - 0.4).min(ya)),
                    v(qb, nb, (gb - 0.4).min(yb)),
                    v(qb, nb, yb),
                    v(qa, na, ya),
                ];
                if lato > 0.0 {
                    p = [p[1], p[0], p[3], p[2]];
                }
                let u0 = if lato > 0.0 { -b.s } else { a.s } as f32;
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
            // dare precedenza: quadretti di 50 cm
            let largo = c.mezza - 0.25;
            let n = (largo / 0.75).floor().max(1.0) as i32;
            for k in 0..n {
                let lat = verso * (0.35 + (k as f64 + 0.5) * largo / n as f64 * 0.95);
                self.decalco(&c, lat, 0.0, 0.22, 0.3, segno::BIANCO);
            }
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
    c.marciapiede(
        strada,
        s,
        &campiona_a(s, &rete.progressive[strada as usize], dist),
        lato,
    )
}

fn normale_strada(camp: &[Campione], k: usize, _att: &Attorno, _lat: f64) -> Vec3 {
    let a = &camp[k.saturating_sub(1)];
    let b = &camp[(k + 1).min(camp.len() - 1)];
    let lungo = b.p - a.p;
    let lato = DVec3::new(camp[k].lato.x, 0.0, camp[k].lato.y);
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
    let mut fatte: Vec<u32> = Vec::new();
    for (s, i) in segmenti {
        c.asfalto(*s, *i as usize);
        c.bordi(*s, *i as usize);
        if !fatte.contains(s) {
            fatte.push(*s);
        }
    }
    for s in fatte {
        c.marciapiedi(s);
    }
    if let Some(r) = rete.raccordi_per_tassello.get(&id) {
        for k in r {
            c.raccordo(*k);
        }
    }
    c.segnaletica();
    c.barriere();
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
