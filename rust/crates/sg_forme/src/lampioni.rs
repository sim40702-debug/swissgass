//! Lampioni lungo le strade abitate: posizioni ripetibili e forma. Ne nascono anche le luci vere e la mappa di luce a terra.

use crate::forma::{Forma, Pennello};
use crate::rete::{Rete, veloce};
use crate::strade::Attorno;
use crate::strato::Strato;
use glam::{DVec2, DVec3, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::TipoStrada;

/// Un lampione: piede del palo, lampada, verso della strada.
#[derive(Clone, Copy, Debug)]
pub struct Lampione {
    pub piede: DVec3,
    pub lampada: DVec3,
    pub verso: DVec2,
    /// Lanterna da centro storico invece del braccio moderno.
    pub antico: bool,
    /// Plafoniera sotto una tettoia: luce fredda e vicina.
    pub neon: bool,
}

/// Parametro del materiale per una superficie che si accende con i lampioni: centinaia di cd/m².
pub fn acceso(centinaia: f32) -> f32 {
    10.0 + centinaia
}

pub fn posti(rete: &Rete, id: IdTassello, att: &Attorno) -> Vec<Lampione> {
    let mut v: Vec<Lampione> = Vec::new();
    let vuoto = Vec::new();
    for (s, i) in rete.per_tassello.get(&id).unwrap_or(&vuoto) {
        let st = &rete.regione.strade[*s as usize];
        if st.galleria
            || st.riempimento
            || st.sotto_piazza
            || st.sterrata
            || matches!(st.tipo, TipoStrada::Pedonale | TipoStrada::Pontile)
        {
            continue;
        }
        let cum = &rete.progressive[*s as usize];
        let (a, b) = rete.segmento(*s, *i);
        let urbano = (att.urbano)(a.x, a.z);
        if urbano < 0.075 && !(st.ponte && urbano > 0.03) || veloce(st) {
            continue;
        }
        let passo = if urbano > 0.24 { 24.0 } else { 31.0 };
        let (d0, d1) = (cum[*i as usize], cum[*i as usize + 1]);
        // la fila comincia a mezzo passo dall'inizio della strada, non sull'incrocio
        let inizio = passo * 0.5;
        let k0 = ((d0 - inizio) / passo).ceil() as i64;
        let k1 = ((d1 - inizio) / passo).ceil() as i64;
        for k in k0..k1 {
            let t = (k as f64 * passo + inizio - d0) / (d1 - d0);
            let p = a.lerp(b, t);
            let d = DVec2::new(b.x - a.x, b.z - a.z).normalize_or(DVec2::X);
            // strade larghe: alternati sui due lati; strette: sempre dalla stessa parte
            let destra = if st.larghezza > 6.5 {
                k % 2 == 0
            } else {
                s % 2 == 0
            };
            let mut fatto = false;
            for lato in if destra { [1.0, -1.0] } else { [-1.0, 1.0] } {
                if fatto {
                    break;
                }
                let n = DVec2::new(-d.y, d.x) * lato;
                let h = st.larghezza_in(*i as usize) as f64 / 2.0;
                let q = DVec2::new(p.x, p.z) + n * (h + 0.45);
                if rete.coperto(q.x, q.y, p.y, *s, 0.5, false)
                    || (att.edificio)(q.x, q.y, p.y + 1.0)
                    || rete.in_piazza(q.x, q.y)
                {
                    continue;
                }
                if v.iter()
                    .any(|l| DVec2::new(l.piede.x, l.piede.z).distance(q) < 14.0)
                {
                    fatto = true;
                    continue;
                }
                let antico = urbano > 0.27;
                let alto = if antico {
                    4.2
                } else if st.larghezza > 7.0 {
                    7.6
                } else {
                    6.2
                };
                let braccio = if antico { 0.0 } else { 1.25 };
                let l = q - n * braccio;
                v.push(Lampione {
                    piede: DVec3::new(q.x, p.y, q.y),
                    lampada: DVec3::new(l.x, p.y + alto, l.y),
                    verso: -n,
                    antico,
                    neon: false,
                });
                fatto = true;
            }
        }
    }
    v
}

/// Gli stessi lampioni visti da lontano: palo e lampada, una trentina di triangoli.
pub fn forma_semplice(lampioni: &[Lampione], id: IdTassello, f: &mut Forma) {
    let (ox, oz) = id.angolo();
    let loc = |p: DVec3| Vec3::new((p.x - ox) as f32, p.y as f32, (p.z - oz) as f32);
    for l in lampioni {
        let (p, c) = (loc(l.piede), loc(l.lampada));
        let v = Vec3::new(l.verso.x as f32, 0.0, l.verso.y as f32);
        let lato = Vec3::new(-v.z, 0.0, v.x);
        let tubo = Pennello::nuovo(Strato::Metallo);
        if l.antico {
            let ferro = tubo.tinto([0.045, 0.05, 0.048]);
            f.tubo(&[p - Vec3::Y * 0.3, c - Vec3::Y * 0.36], 0.065, 4, &ferro);
            let luce = Pennello::nuovo(Strato::Bianco)
                .tinto([1.0, 0.74, 0.42])
                .con(acceso(42.0));
            f.scatola(
                c - Vec3::Y * 0.12,
                v * 0.13,
                Vec3::Y * 0.2,
                lato * 0.13,
                &luce,
                true,
            );
            f.scatola(
                c + Vec3::Y * 0.13,
                v * 0.2,
                Vec3::Y * 0.05,
                lato * 0.2,
                &ferro,
                false,
            );
        } else {
            let zinco = tubo.tinto([0.42, 0.43, 0.44]);
            let alto = p + Vec3::Y * (c.y - p.y);
            f.tubo(
                &[p - Vec3::Y * 0.3, alto - Vec3::Y * 0.2, alto + v],
                0.055,
                4,
                &zinco,
            );
            f.scatola(
                c,
                v * 0.34,
                Vec3::Y * 0.045,
                lato * 0.14,
                &zinco.tinto([0.3, 0.31, 0.32]),
                false,
            );
            let luce = Pennello::nuovo(Strato::Bianco)
                .tinto([1.0, 0.8, 0.55])
                .con(acceso(180.0));
            let g = c - Vec3::Y * 0.048;
            f.quadro(
                [
                    g - v * 0.25 - lato * 0.1,
                    g + v * 0.25 - lato * 0.1,
                    g + v * 0.25 + lato * 0.1,
                    g - v * 0.25 + lato * 0.1,
                ],
                glam::Vec2::ZERO,
                &luce,
                [1.0; 4],
            );
        }
    }
}

pub fn forma(lampioni: &[Lampione], id: IdTassello, f: &mut Forma) {
    let (ox, oz) = id.angolo();
    let loc = |p: DVec3| Vec3::new((p.x - ox) as f32, p.y as f32, (p.z - oz) as f32);
    for l in lampioni {
        let (p, c) = (loc(l.piede), loc(l.lampada));
        let v = Vec3::new(l.verso.x as f32, 0.0, l.verso.y as f32);
        let lato = Vec3::new(-v.z, 0.0, v.x);
        if l.antico {
            let ferro = Pennello::nuovo(Strato::Metallo).tinto([0.045, 0.05, 0.048]);
            f.tubo(&[p - Vec3::Y * 0.3, p + Vec3::Y * 0.5], 0.11, 10, &ferro);
            f.tubo(&[p + Vec3::Y * 0.5, p + Vec3::Y * 0.56], 0.13, 10, &ferro);
            f.tubo(&[p + Vec3::Y * 0.56, c - Vec3::Y * 0.42], 0.05, 10, &ferro);
            let luce = Pennello::nuovo(Strato::Bianco)
                .tinto([1.0, 0.74, 0.42])
                .con(acceso(42.0));
            f.scatola(
                c - Vec3::Y * 0.12,
                v * 0.13,
                Vec3::Y * 0.2,
                lato * 0.13,
                &luce,
                true,
            );
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let q = c + v * (0.14 * a) + lato * (0.14 * b);
                f.tubo(&[q - Vec3::Y * 0.34, q + Vec3::Y * 0.1], 0.012, 4, &ferro);
            }
            f.scatola(
                c - Vec3::Y * 0.36,
                v * 0.11,
                Vec3::Y * 0.04,
                lato * 0.11,
                &ferro,
                false,
            );
            f.scatola(
                c + Vec3::Y * 0.13,
                v * 0.2,
                Vec3::Y * 0.03,
                lato * 0.2,
                &ferro,
                false,
            );
            f.scatola(
                c + Vec3::Y * 0.2,
                v * 0.11,
                Vec3::Y * 0.05,
                lato * 0.11,
                &ferro,
                false,
            );
        } else {
            let zinco = Pennello::nuovo(Strato::Metallo).tinto([0.42, 0.43, 0.44]);
            let alto = c.y - p.y;
            f.tubo(&[p - Vec3::Y * 0.3, p + Vec3::Y * 1.1], 0.085, 10, &zinco);
            f.tubo(
                &[p + Vec3::Y * 1.1, p + Vec3::Y * (alto - 0.5)],
                0.055,
                8,
                &zinco,
            );
            let mut curva = Vec::new();
            for k in 0..=5 {
                let t = k as f32 / 5.0;
                let a = t * std::f32::consts::FRAC_PI_2;
                curva.push(
                    p + Vec3::Y * (alto - 0.5 + 0.5 * a.sin()) + v * (0.75 * (1.0 - a.cos())),
                );
            }
            // l'ultimo tratto entra nella testa: se si fermasse prima si vedrebbe il cielo in mezzo
            curva.push(p + Vec3::Y * alto + v * 1.0);
            f.tubo(&curva, 0.04, 8, &zinco);
            // testa a LED: sottile, con la lente sotto
            let t = c + v * 0.0;
            f.scatola(
                t,
                v * 0.34,
                Vec3::Y * 0.045,
                lato * 0.14,
                &zinco.tinto([0.3, 0.31, 0.32]),
                false,
            );
            let luce = Pennello::nuovo(Strato::Bianco)
                .tinto([1.0, 0.8, 0.55])
                .con(acceso(180.0));
            let g = t - Vec3::Y * 0.048;
            f.quadro(
                [
                    g - v * 0.25 - lato * 0.1,
                    g + v * 0.25 - lato * 0.1,
                    g + v * 0.25 + lato * 0.1,
                    g - v * 0.25 + lato * 0.1,
                ],
                glam::Vec2::ZERO,
                &luce,
                [1.0; 4],
            );
        }
    }
}
