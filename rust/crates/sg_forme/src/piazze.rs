//! Piazze pavimentate, vie pedonali e pontili di Locarno.

use crate::forma::{Forma, Pennello};
use crate::rete::Rete;
use crate::strato::Strato;
use glam::{DVec2, DVec3, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Superficie, TipoStrada};
use std::collections::HashMap;

fn strato_di(s: Superficie) -> Strato {
    match s {
        Superficie::Asfalto => Strato::AsfaltoVecchio,
        Superficie::Marciapiede => Strato::Lastre,
        Superficie::Lastre => Strato::Lastre,
        Superficie::Porfido => Strato::Porfido,
        Superficie::Legno => Strato::Legno,
        Superficie::Ciottoli => Strato::Ciottoli,
        Superficie::Ghiaia => Strato::Ghiaia,
        Superficie::Massicciata => Strato::Massicciata,
        Superficie::Prato => Strato::Prato,
    }
}

/// Le piazze sono fatte di triangoli già pronti: si dà loro una normale liscia e il materiale giusto.
/// Il bordo esterno riceve un fianco verticale che arriva fino al terreno: la piazza non galleggia e sotto non si vede.
pub fn piazze(rete: &Rete, id: IdTassello, terreno: &dyn Fn(f64, f64) -> f64) -> Forma {
    let (ox, oz) = id.angolo();
    let mut f = Forma::default();
    for p in &rete.regione.piazze {
        let v: Vec<DVec3> = p.vertici.iter().map(|q| DVec3::from(*q)).collect();
        let mio = |t: &[u32]| {
            let m = (v[t[0] as usize] + v[t[1] as usize] + v[t[2] as usize]) / 3.0;
            IdTassello::che_contiene(m.x, m.z) == id
        };
        if !p.indici.chunks_exact(3).any(mio) {
            continue;
        }
        let mut normali = vec![DVec3::ZERO; v.len()];
        let mut lati: HashMap<(u32, u32), u32> = HashMap::new();
        for t in p.indici.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v[i as usize]);
            let mut n = (b - a).cross(c - a);
            if n.y < 0.0 {
                n = -n;
            }
            for i in t {
                normali[*i as usize] += n;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *lati.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let grande = p.nome.contains("Piazza Grande");
        let pen = Pennello::nuovo(strato_di(p.superficie)).con(if grande { 1.0 } else { 0.0 });
        let fianco = Pennello::nuovo(Strato::Granito);
        let mut nuovo: HashMap<u32, u32> = HashMap::new();
        for t in p.indici.chunks_exact(3).filter(|t| mio(t)) {
            let i = [t[0], t[1], t[2]].map(|i| {
                *nuovo.entry(i).or_insert_with(|| {
                    let q = v[i as usize];
                    let l = Vec3::new((q.x - ox) as f32, q.y as f32, (q.z - oz) as f32);
                    let n = normali[i as usize].normalize_or(DVec3::Y).as_vec3();
                    f.vertice(l, n, Vec2::new(l.x, l.z), &pen, 1.0)
                })
            });
            let [a, b, c] = i.map(|i| Vec3::from(f.posizioni[i as usize]));
            if (b - a).cross(c - a).y > 0.0 {
                f.triangolo(i[0], i[1], i[2]);
            } else {
                f.triangolo(i[0], i[2], i[1]);
            }
            for (a, b, c) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
                if lati.get(&(a.min(b), a.max(b))) == Some(&1) {
                    let l = |i: u32, y: f64| {
                        let q = v[i as usize];
                        Vec3::new((q.x - ox) as f32, y as f32, (q.z - oz) as f32)
                    };
                    // guarda dalla parte opposta al terzo vertice; una faccia sola, se no le due si contendono i pixel
                    let (p, q, r) = (v[a as usize], v[b as usize], v[c as usize]);
                    let gira = (q.x - p.x) * (r.z - p.z) - (q.z - p.z) * (r.x - p.x) > 0.0;
                    let (a, b) = if gira { (b, a) } else { (a, b) };
                    let giu = |i: u32| {
                        let q = v[i as usize];
                        (terreno(q.x, q.z) - 0.15).clamp(q.y - 6.0, q.y - 0.3)
                    };
                    let (ya, yb) = (v[a as usize].y, v[b as usize].y);
                    f.quadro(
                        [l(a, giu(a)), l(b, giu(b)), l(b, yb), l(a, ya)],
                        Vec2::ZERO,
                        &fianco,
                        [0.6, 0.6, 1.0, 1.0],
                    );
                }
            }
        }
    }
    f
}

/// Vie pedonali (nastri a filo del suolo) e pontili (assi di legno su pali).
pub fn pedonali(rete: &Rete, id: IdTassello, terreno: &dyn Fn(f64, f64) -> f64) -> Forma {
    let (ox, oz) = id.angolo();
    let mut f = Forma::default();
    let locale = |q: DVec2, y: f64| Vec3::new((q.x - ox) as f32, y as f32, (q.y - oz) as f32);
    for s in &rete.regione.pedonali {
        let n = s.punti.len();
        if n < 2 {
            continue;
        }
        let pontile = s.tipo == TipoStrada::Pontile;
        let pen = Pennello::nuovo(strato_di(s.superficie));
        let punti: Vec<DVec3> = s.punti.iter().map(|p| DVec3::from(*p)).collect();
        let lato = |i: usize| {
            let a = punti[i.saturating_sub(1)];
            let b = punti[(i + 1).min(n - 1)];
            let d = DVec2::new(b.x - a.x, b.z - a.z).normalize_or(DVec2::X);
            DVec2::new(-d.y, d.x)
        };
        let mut lunga = 0.0;
        for i in 0..n - 1 {
            let (a, b) = (punti[i], punti[i + 1]);
            let l = DVec2::new(b.x - a.x, b.z - a.z).length();
            let m = (a + b) * 0.5;
            let coperto = |i: usize| s.coperti.get(i).is_some_and(|c| *c != 0);
            if IdTassello::che_contiene(m.x, m.z) != id
                || (coperto(i) && coperto(i + 1))
                || l < 0.01
            {
                lunga += l;
                continue;
            }
            let (ha, hb) = (
                s.larghezza_in(i) as f64 / 2.0,
                s.larghezza_in(i + 1) as f64 / 2.0,
            );
            let (na, nb) = (lato(i), lato(i + 1));
            let p = |c: DVec3, n: DVec2, h: f64, giu: f64| {
                locale(DVec2::new(c.x, c.z) + n * h, c.y - giu)
            };
            let (u0, u1) = (lunga as f32, (lunga + l) as f32);
            let su = [
                p(a, na, -ha, 0.0),
                p(b, nb, -hb, 0.0),
                p(b, nb, hb, 0.0),
                p(a, na, ha, 0.0),
            ];
            // visto dall'alto: antiorario = a-, a+, b+, b-
            let q = [su[0], su[3], su[2], su[1]];
            let norm = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y);
            let uv = [
                Vec2::new(-ha as f32, u0),
                Vec2::new(ha as f32, u0),
                Vec2::new(hb as f32, u1),
                Vec2::new(-hb as f32, u1),
            ];
            let i4: Vec<u32> = (0..4)
                .map(|k| {
                    let uv = if pontile {
                        uv[k]
                    } else {
                        Vec2::new(q[k].x, q[k].z)
                    };
                    f.vertice(q[k], norm, uv, &pen, 1.0)
                })
                .collect();
            f.indici
                .extend_from_slice(&[i4[0], i4[1], i4[2], i4[0], i4[2], i4[3]]);
            let spesso = if pontile { 0.35 } else { 0.25 };
            let bordo = if pontile {
                Pennello::nuovo(Strato::Legno).tinto([0.7; 3])
            } else {
                Pennello::nuovo(Strato::Granito)
            };
            // fianchi
            f.quadro(
                [
                    p(b, nb, -hb, spesso),
                    p(a, na, -ha, spesso),
                    p(a, na, -ha, 0.0),
                    p(b, nb, -hb, 0.0),
                ],
                Vec2::new(u0, 0.0),
                &bordo,
                [0.6, 0.6, 1.0, 1.0],
            );
            f.quadro(
                [
                    p(a, na, ha, spesso),
                    p(b, nb, hb, spesso),
                    p(b, nb, hb, 0.0),
                    p(a, na, ha, 0.0),
                ],
                Vec2::new(u0, 0.0),
                &bordo,
                [0.6, 0.6, 1.0, 1.0],
            );
            if pontile {
                // pali ogni 4 m circa
                let palo = Pennello::nuovo(Strato::Legno).tinto([0.5, 0.48, 0.45]);
                if (lunga / 4.0).floor() != ((lunga + l) / 4.0).floor() {
                    for lato in [-1.0, 1.0] {
                        let c = DVec2::new(b.x, b.z) + nb * (hb - 0.15) * lato;
                        let fondo = terreno(c.x, c.y).min(b.y - 1.0) - 0.5;
                        f.tubo(&[locale(c, fondo), locale(c, b.y + 0.55)], 0.11, 8, &palo);
                    }
                }
            }
            lunga += l;
        }
    }
    f
}
