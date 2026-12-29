#![allow(clippy::unwrap_used)]
//! Terreno, strade, marciapiedi e muri attorno a un punto, disegnati in un attimo senza scheda video (niente shader).
//! Uso: vedi_strade uscita.ppm [occhio x, altezza dal suolo, z] [guarda x, altezza, z] …  (sei numeri per ogni vista)
#[path = "../../sg_forme/examples/foto/mod.rs"]
mod foto;
use foto::{Foto, disegna};
use glam::camera::rh::{proj::directx::perspective, view::look_at_mat4};
use glam::{DVec2, DVec3, Mat4, Vec3};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_forme::forma::Forma;
use sg_forme::strade::{Attorno, costruisci};
use sg_forme::strato::Strato;
use sg_mondo::Magazzino;

const RAGGIO: f64 = 110.0;

fn sposta(mut f: Forma, d: DVec3) -> Forma {
    for p in &mut f.posizioni {
        *p = (Vec3::from(*p) + d.as_vec3()).to_array();
    }
    f
}

fn numero(s: Strato) -> f32 {
    Strato::TUTTI.iter().position(|q| *q == s).unwrap() as f32
}

/// Solo i triangoli vicini all'origine.
fn sfoltisci(mut f: Forma) -> Forma {
    let r = RAGGIO as f32;
    f.indici = f
        .indici
        .chunks(3)
        .filter(|t| {
            t.iter().any(|i| {
                let p = f.posizioni[*i as usize];
                p[0].hypot(p[2]) < r
            })
        })
        .flatten()
        .copied()
        .collect();
    f
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<f64> = a[1..].iter().map(|v| v.parse().unwrap()).collect();
    let (m, _) = Magazzino::apri(std::path::Path::new(
        &std::env::var("SG_DATI").unwrap_or_else(|_| "uscite/loc".into()),
    ));
    let (l, h) = (800, 450);
    let mut tutto: Vec<u8> = Vec::new();
    for v in n.chunks_exact(6) {
        let reg = m.prepara(v[3], v[5]).unwrap();
        let vic = m.vicinato(IdTassello::che_contiene(v[3], v[5]));
        let o = DVec3::new(v[3], vic.quota(v[3], v[5]), v[5]);
        let ponti = reg.rete.ponti(IdTassello::che_contiene(o.x, o.z));
        let mut forme: Vec<Forma> = Vec::new();
        // terreno a 4 m
        let mut t = Forma::default();
        let k0 = (RAGGIO / 4.0) as i64;
        let lato = (2 * k0 + 1) as u32;
        let base = DVec2::new((o.x / 4.0).floor() * 4.0, (o.z / 4.0).floor() * 4.0);
        for r in -k0..=k0 {
            for c in -k0..=k0 {
                let q = base + DVec2::new(c as f64, r as f64) * 4.0;
                let y = |dx: f64, dz: f64| {
                    let (x, z) = (q.x + dx, q.y + dz);
                    let y = vic.quota(x, z);
                    y.min(reg.rete.sotto_ponte(&ponti, x, z, y))
                };
                let nn = Vec3::new(
                    (y(-4.0, 0.0) - y(4.0, 0.0)) as f32,
                    8.0,
                    (y(0.0, -4.0) - y(0.0, 4.0)) as f32,
                );
                t.posizioni
                    .push((DVec3::new(q.x, y(0.0, 0.0), q.y) - o).as_vec3().to_array());
                t.normali.push(nn.normalize().to_array());
                t.uv.push([0.0; 2]);
                t.uv1.push([numero(Strato::Prato), 0.0]);
                t.colori.push([1.0; 4]);
            }
        }
        for r in 0..lato - 1 {
            for c in 0..lato - 1 {
                let i = r * lato + c;
                t.indici
                    .extend([i, i + lato, i + 1, i + 1, i + lato, i + lato + 1]);
            }
        }
        forme.push(t);
        let c0 = IdTassello::che_contiene(o.x - RAGGIO, o.z - RAGGIO);
        let c1 = IdTassello::che_contiene(o.x + RAGGIO, o.z + RAGGIO);
        for iz in c0.iz..=c1.iz {
            for ix in c0.ix..=c1.ix {
                let id = IdTassello::new(ix, iz);
                let vic = m.vicinato(id);
                let att = Attorno {
                    terreno: &|x, z| vic.quota(x, z),
                    edificio: &|x, z, y| vic.dentro_edificio(x, z, y),
                    urbano: &|x, z| reg.regione.urbano.qui(x, z).0,
                };
                let ang = DVec3::new(ix as f64 * LATO_TASSELLO, 0.0, iz as f64 * LATO_TASSELLO) - o;
                let mut s = costruisci(&reg.rete, id, &att);
                for k in 0..s.strada.uv1.len() {
                    let (u, u1) = (s.strada.uv[k], s.strada.uv1[k]);
                    let (st, c) = if u1[0] < 0.0 {
                        (
                            Strato::Cemento,
                            if u1[1] == 2.0 {
                                [1.6, 1.0, 0.1, 1.0]
                            } else {
                                [2.0, 2.0, 2.0, 1.0]
                            },
                        )
                    } else if u[0].abs() - u1[0] > 1.0 {
                        (Strato::Prato, [1.0, 0.9, 0.7, 1.0])
                    } else if u[0].abs() - u1[0] > 0.2 {
                        (Strato::Ghiaia, [1.0; 4])
                    } else {
                        (Strato::Asfalto, [1.0; 4])
                    };
                    s.strada.uv1[k] = [numero(st), 0.0];
                    s.strada.colori[k] = c;
                }
                let mut altro = sg_forme::piazze::piazze(&reg.rete, id, &|x, z| vic.quota(x, z));
                altro.unisci(&sg_forme::piazze::pedonali(&reg.rete, id, &|x, z| {
                    vic.quota(x, z)
                }));
                let q = sg_mondo::pezzi::ruscelli_di(&m, id);
                let n = q.posizioni.len();
                println!("{id:?}: ruscelli {} triangoli", q.indici.len() / 3);
                let acqua = Forma {
                    normali: vec![[0.0, 1.0, 0.0]; n],
                    uv1: vec![[numero(Strato::Cemento), 0.0]; n],
                    colori: vec![[0.15, 0.7, 1.6, 1.0]; n],
                    uv: q.uv,
                    posizioni: q.posizioni,
                    indici: q.indici,
                };
                for f in [s.strada, s.superfici, altro, acqua] {
                    forme.push(sfoltisci(sposta(f, ang)));
                }
            }
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (og, u) = sg_mondo::case::gruppo_vicino(
                    &m,
                    o.x + dx as f64 * 62.5,
                    o.z + dz as f64 * 62.5,
                );
                let g = u.muri;
                let f = Forma {
                    normali: g
                        .normali
                        .iter()
                        .map(|n| [n[0], n[1], n[2]].map(|v| v as f32 / 127.0))
                        .collect(),
                    uv1: g.dati.iter().map(|d| [d[0] as f32, 0.0]).collect(),
                    colori: g
                        .colori
                        .iter()
                        .map(|c| {
                            let t = |v: u8| (v as f32 / 255.0).powi(2) * 4.0;
                            [t(c[0]), t(c[1]), t(c[2]), c[3] as f32 / 255.0]
                        })
                        .collect(),
                    uv: g.uv,
                    posizioni: g.posizioni,
                    indici: g.indici,
                };
                forme.push(sposta(f, DVec3::new(og.x, 0.0, og.y) - o));
            }
        }
        let occhio = DVec3::new(v[0], vic.quota(v[0], v[2]) + v[1], v[2]) - o;
        let occhio = occhio.as_vec3();
        let mat: Mat4 = perspective(55f32.to_radians(), l as f32 / h as f32, 0.05, 500.0)
            * look_at_mat4(occhio, Vec3::Y * v[4] as f32, Vec3::Y);
        let mut f = Foto::nuova(l, h);
        for q in &forme {
            disegna(q, mat, occhio, &mut f, None);
        }
        for c in &f.c {
            for v in c.to_array() {
                tutto.push((v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
        }
    }
    let alto = tutto.len() / (l * 3);
    let mut out = format!("P6 {l} {alto} 255\n").into_bytes();
    out.extend(tutto);
    std::fs::write(&a[0], out).unwrap();
}
