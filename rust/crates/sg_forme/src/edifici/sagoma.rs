//! Case lontanissime: una scatola e un tetto, dodici triangoli. Si vedono da 2,5 a 9 km, decine di migliaia insieme.

use super::guscio::{Guscio, Modo, Vernice};
use super::luoghi::Paese;
use super::pianta::rettangolo;
use super::stile::{FormaTetto, Indizi, Stile};
use crate::strato::Strato;
use glam::{Vec2, Vec3};
use sg_dati::formato::Edificio;

pub fn sagoma(g: &mut Guscio, e: &Edificio, contorno: &[Vec2], i: &Indizi, p: &Paese, terra: f32) {
    if e.solo_urti || e.genere == 3 || contorno.len() < 3 {
        return;
    }
    let st = Stile::di(e, i, p);
    let (u, m, c) = rettangolo(contorno);
    // stessa area della pianta vera
    let k = (i.area / (4.0 * m.x * m.y).max(1.0)).sqrt().min(1.0);
    let m = m * k;
    let (u3, w3) = (Vec3::new(u.x, 0.0, u.y), Vec3::new(-u.y, 0.0, u.x));
    let o = Vec3::new(c.x, 0.0, c.y);
    let q = |a: f32, b: f32, y: f32| o + u3 * (a * m.x) + w3 * (b * m.y) + Vec3::Y * y;
    let piani = ((e.cima - terra) / 3.0).round().clamp(1.0, 14.0);
    // giro orario visto dall'alto: il davanti è fuori
    let angoli = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)];
    let giu = terra - 8.0;
    for j in 0..4 {
        let (a, b) = (angoli[(j + 1) % 4], angoli[j]);
        let l = if j % 2 == 0 { m.y } else { m.x } * 2.0;
        let campate = (l / st.passo).round().max(1.0);
        let mut v = st.muro.modo(Modo::Facciata).seme((e.id >> (j * 5)) as u8);
        v.extra = [51, 76, 2, 90];
        let y = terra;
        let p = [
            q(a.0, a.1, y),
            q(b.0, b.1, y),
            q(b.0, b.1, e.cima),
            q(a.0, a.1, e.cima),
        ];
        let p = if (p[1] - p[0]).cross(Vec3::Y).dot(p[0] - o + (p[1] - o)) > 0.0 {
            p
        } else {
            [p[1], p[0], p[3], p[2]]
        };
        g.quattro(
            p,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(campate, 0.0),
                Vec2::new(campate, piani),
                Vec2::new(0.0, piani),
            ],
            &v,
            [(l / campate / 12.0).min(1.0); 4],
            [((e.cima - terra) / piani / 8.0).min(1.0); 4],
        );
        if e.cima - e.base > 3.0 {
            let z = [
                p[0] - Vec3::Y * (terra - giu),
                p[1] - Vec3::Y * (terra - giu),
                p[1],
                p[0],
            ];
            g.quadro(z, &st.muro, 0.6);
        }
    }
    let y = e.cima;
    if st.tetto == FormaTetto::Piatto {
        let v = Vernice::nuova(Strato::TettoPiatto)
            .colore([0.27, 0.26, 0.25])
            .modo(Modo::Tetto);
        g.poligono(&angoli.map(|a| q(a.0, a.1, y)), true, u, &v, 1.0);
        return;
    }
    let v = Vernice::nuova(st.coperto)
        .colore(st.colore_tetto)
        .modo(Modo::Tetto);
    let alto = if e.misurato && e.alzata > 0.0 {
        e.alzata
    } else {
        (m.y * st.pendenza).min(4.8)
    };
    let rientro = if st.tetto == FormaTetto::Padiglione {
        (1.0 - m.y / m.x).max(0.0)
    } else {
        1.0
    };
    let (a, b) = (q(-rientro, 0.0, y + alto), q(rientro, 0.0, y + alto));
    g.poligono(&[q(-1.0, 1.0, y), q(1.0, 1.0, y), b, a], true, u, &v, 1.0);
    g.poligono(&[q(1.0, -1.0, y), q(-1.0, -1.0, y), a, b], true, u, &v, 1.0);
    let testa = if rientro < 0.99 { v } else { st.muro };
    for (p, r) in [(-1.0, a), (1.0, b)] {
        let t = [q(p, -1.0, y), q(p, 1.0, y), r];
        let t = if (t[1] - t[0]).cross(t[2] - t[0]).dot(u3 * p) > 0.0 {
            t
        } else {
            [t[1], t[0], t[2]]
        };
        g.tre(t, [Vec2::ZERO, Vec2::X, Vec2::Y], &testa, 0.0, 0.95);
    }
}
