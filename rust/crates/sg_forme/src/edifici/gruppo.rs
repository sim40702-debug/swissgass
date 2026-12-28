//! Un gruppo di case da disegnare insieme: una geometria per i muri e una per i vetri, qualunque sia il livello.

use super::casa::{Casa, Sito, Uscita};
use super::guscio::PASSO_CENTRO;
use super::luoghi::Paesi;
use super::monumenti::riconosci;
use super::pianta::{Dintorni, Vicina};
use super::sagoma::sagoma;
use super::stile::Indizi;
use super::tetto::Livello;
use crate::forma::area;
use crate::rete::{Rete, sul_segmento};
use glam::{DVec2, DVec3, Vec2};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Edificio, Griglia80};

/// Un tassello di edifici con i contorni già in metri.
pub struct Fonte<'a> {
    pub id: IdTassello,
    pub edifici: &'a [Edificio],
}

/// Il mondo attorno al gruppo.
pub struct Mondo<'a> {
    /// Tutti i tasselli che possono contenere case del gruppo o vicine.
    pub fonti: &'a [Fonte<'a>],
    pub terreno: &'a dyn Fn(f64, f64) -> f64,
    pub rete: &'a Rete,
    pub urbano: &'a Griglia80,
    pub paesi: &'a Paesi,
}

/// Quale dettaglio si vuole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dettaglio {
    Casa(Livello),
    Sagoma,
}

/// Centro della casa in passi da 10 cm rispetto al centro del gruppo: decide a quale gruppo appartiene. Si calcola con
/// numeri interi, così ogni livello trova lo stesso centro.
fn centro_in_passi(e: &Edificio, scarto: DVec2) -> [i16; 2] {
    std::array::from_fn(|k| {
        let (min, max) = e.contorno.iter().fold((i64::MAX, i64::MIN), |a, p| {
            (a.0.min(p[k] as i64), a.1.max(p[k] as i64))
        });
        let due = min + max + 2 * (scarto[k] * 100.0).round() as i64;
        (due + 10)
            .div_euclid(20)
            .clamp(i16::MIN as i64, i16::MAX as i64) as i16
    })
}

/// Costruisce tutte le case con il centro nel quadrato di lato `lato` che comincia in `origine`.
/// Le posizioni sono relative a `origine` (x, z); le quote sono quelle vere meno `quota`.
pub fn costruisci(m: &Mondo, origine: DVec2, lato: f64, dettaglio: Dettaglio) -> Uscita {
    let mut out = Uscita::default();
    let locale = |f: &Fonte, e: &Edificio| -> Vec<Vec2> {
        let (ax, az) = f.id.angolo();
        let s = DVec2::new(ax, az) - origine;
        e.contorno
            .iter()
            .map(|p| (s + DVec2::new(p[0] as f64 / 100.0, p[1] as f64 / 100.0)).as_vec2())
            .collect()
    };
    let margine = 26.0f32;
    let largo = lato as f32;
    let mut vicine: Vec<(u64, Vicina)> = Vec::new();
    let mut mie: Vec<(&Edificio, usize, [i16; 2])> = Vec::new();
    for f in m.fonti {
        for e in f.edifici {
            if e.contorno.len() < 3 {
                continue;
            }
            let c = locale(f, e);
            let v = Vicina::nuova(c, e.base, e.cima);
            if v.max.x < -margine
                || v.max.y < -margine
                || v.min.x > largo + margine
                || v.min.y > largo + margine
            {
                continue;
            }
            let (ax, az) = f.id.angolo();
            let q = centro_in_passi(e, DVec2::new(ax, az) - origine - lato / 2.0);
            let mezzo = (lato / PASSO_CENTRO as f64).round() as i32;
            let dentro = |v: i16| (-mezzo..mezzo).contains(&(v as i32 * 2));
            if dentro(q[0]) && dentro(q[1]) {
                mie.push((e, vicine.len(), q));
            }
            vicine.push((e.id, v));
        }
    }
    let terreno = |x: f32, z: f32| (m.terreno)(origine.x + x as f64, origine.y + z as f64) as f32;
    let occupato = |p: Vec2, y: f32, margine: f32| {
        m.rete.coperto(
            origine.x + p.x as f64,
            origine.y + p.y as f64,
            y as f64,
            u32::MAX,
            margine as f64,
            false,
        )
    };
    let strada = |p: Vec2, y: f32| -> Option<f32> {
        let q = DVec2::new(origine.x + p.x as f64, origine.y + p.y as f64);
        let mut d: Option<f32> = None;
        m.rete.vicini(q.x, q.y, |s, i| {
            let st = &m.rete.regione.strade[s as usize];
            if st.galleria {
                return;
            }
            let (a, b) = m.rete.segmento(s, i);
            let (t, k) = sul_segmento(q, a, b);
            if (DVec3::lerp(a, b, t).y - y as f64).abs() > 7.0 {
                return;
            }
            let k = (k as f32 - st.larghezza_in(i as usize) / 2.0).max(0.0);
            if k < 30.0 && d.is_none_or(|v| k < v) {
                d = Some(k);
            }
        });
        d
    };
    let piazza = |p: Vec2, y: f32| {
        m.rete
            .quota_piazza(origine.x + p.x as f64, origine.y + p.y as f64, y as f64)
            .map(|v| v as f32)
    };
    let din = Dintorni {
        terreno: &terreno,
        occupato: &occupato,
        strada: &strada,
        piazza: &piazza,
    };
    for (e, i, q) in mie {
        let v = &vicine[i].1;
        let k = (v.min + v.max) / 2.0;
        out.muri.centro = q;
        out.vetri.centro = q;
        out.neve.centro = q;
        let vero = origine + k.as_dvec2();
        let (densita, zona) = m.urbano.qui(vero.x, vero.y);
        let paese = m.paesi.qui(vero.x, vero.y);
        // i monumenti restano riconoscibili da lontano: un livello in più degli altri
        let monumento = riconosci(vero, area(&v.contorno).abs());
        let dettaglio = match (monumento, dettaglio) {
            (Some(_), Dettaglio::Sagoma) => Dettaglio::Casa(Livello::Lontano),
            (Some(_), Dettaglio::Casa(Livello::Lontano)) => Dettaglio::Casa(Livello::Medio),
            (_, d) => d,
        };
        let Dettaglio::Casa(liv) = dettaglio else {
            let grande = area(&v.contorno).abs();
            if grande < 110.0 {
                continue;
            }
            let terra = terreno(k.x, k.y).clamp(v.base, (v.cima - 2.0).max(v.base));
            let ind = Indizi {
                area: grande,
                alta: v.cima - terra,
                densita,
                zona,
                quota: v.base,
            };
            sagoma(&mut out.muri, e, &v.contorno, &ind, paese, terra);
            continue;
        };
        let (min, max) = (v.min - Vec2::splat(11.0), v.max + Vec2::splat(11.0));
        let altre: Vec<&Vicina> = vicine
            .iter()
            .enumerate()
            .filter(|(j, w)| *j != i && w.1.max.cmpgt(min).all() && w.1.min.cmplt(max).all())
            .map(|w| &w.1.1)
            .collect();
        let s = Sito {
            dati: e,
            contorno: &v.contorno,
            altre: &altre,
            din: &din,
            paese,
            densita,
            zona,
            monumento,
        };
        if let Some(c) = Casa::progetta(&s) {
            c.disegna(liv, &s, &mut out);
        }
    }
    out
}
