//! La stazione, le gallerie e gli oggetti da un punto di vista, senza scheda video.
//! Uso: arredo_opera regione.sgr uscita.ppm tavola.rgba occhio.x,y,z guarda.x,y,z [altri punti di vista…]
#![allow(clippy::unwrap_used, clippy::expect_used)] // strumento di sviluppo: se manca un file si ferma lì
#[path = "foto/mod.rs"]
mod foto;
use foto::{Foto, disegna};
use glam::camera::rh::{proj::directx::perspective, view::look_at_mat4};
use glam::{DVec3, Mat4, Quat, Vec3};
use sg_forme::arredo::zona::Zona;
use sg_forme::arredo::{Modello, opere, posti, stazione};
use std::collections::HashMap;

fn tre(s: &str) -> DVec3 {
    let v: Vec<f64> = s.split(',').map(|k| k.parse().unwrap()).collect();
    DVec3::new(v[0], v[1], v[2])
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let tavola = std::fs::read(&a[2]).ok();
    let viste: Vec<(DVec3, DVec3)> = a[3..].chunks(2).map(|k| (tre(&k[0]), tre(&k[1]))).collect();
    let o = viste[0].0;
    let z = Zona::apri(std::path::Path::new(&a[0]), o.x, o.z, 900.0).expect("pacchetto");
    let mut pezzi: Vec<(DVec3, sg_forme::forma::Forma, f32, f32, Vec3, Vec3)> = Vec::new();
    let mut oggetti = Vec::new();
    let st = z.rete.regione.stazione.clone();
    let mut conti = [0usize; 3];
    for id in z.tasselli.keys() {
        let (x, y) = id.angolo();
        let ang = DVec3::new(x, 0.0, y);
        let p = sg_forme::piazze::piazze(&z.rete, *id, &|_, _| f64::MAX);
        pezzi.push((ang, p, 0.0, 1e9, Vec3::splat(-1e9), Vec3::splat(1e9)));
        let (o, fili) = z
            .con(*id, |l| {
                let mut o = posti::oggetti(l);
                let (pali, fili) = posti::linee(l);
                o.extend(pali);
                (o, fili)
            })
            .unwrap();
        oggetti.extend(o);
        // le strade: solo un nastro grigio per capire dove si è
        let mut nastro = sg_forme::arredo::officina::Banco::grande();
        for (s, i) in z.rete.per_tassello.get(id).into_iter().flatten() {
            let st = &z.rete.regione.strade[*s as usize];
            let c = &z.rete.progressive[*s as usize];
            let k = |j: usize| {
                let q = sg_forme::strade::campiona_a(st, c, c[j]);
                [1.0, -1.0].map(|l| {
                    let p = q.a(l * q.mezza);
                    Vec3::new((p.x - x) as f32, q.p.y as f32, (p.y - y) as f32)
                })
            };
            let (a, b) = (k(*i as usize), k(*i as usize + 1));
            nastro.verso(
                [a[0], b[0], b[1], a[1]],
                Vec3::Y,
                &sg_forme::arredo::officina::opaco(0x555558),
            );
        }
        pezzi.push((ang, nastro.f, 0.0, 1e9, Vec3::splat(-1e9), Vec3::splat(1e9)));
        // e il terreno
        let q = |v: f64, m: f64| (v - m).clamp(0.0, 499.9) + m;
        let t = sg_forme::terreno::maglia(
            500.0,
            125,
            &|a, b| z.terreno(q(x + a, x), q(y + b, y)) as f32 - 0.03,
            None,
            &|a, b| {
                z.tasselli[id]
                    .0
                    .fori
                    .contains(&(((b / 4.0) as u16) * 125 + (a / 4.0) as u16))
            },
        );
        let n = t.posizioni.len();
        pezzi.push((
            ang,
            sg_forme::forma::Forma {
                posizioni: t.posizioni,
                normali: t.normali,
                uv: t.uv,
                uv1: vec![[24.0, 0.0]; n],
                colori: vec![[1.0; 4]; n],
                indici: t.indici,
            },
            0.0,
            1e9,
            Vec3::splat(-1e9),
            Vec3::splat(1e9),
        ));
        let t = std::time::Instant::now();
        let v = opere::opere(
            &z.rete,
            *id,
            &|x, y| z.terreno(x, y),
            &|x, y, h| z.edificio(x, y, h),
            &fili,
        );
        println!(
            "{id:?}: {} opere, {} triangoli, {:.0} ms",
            v.len(),
            v.iter().map(|o| o.solido.indici.len() / 3).sum::<usize>(),
            t.elapsed().as_secs_f64() * 1000.0
        );
        for q in v {
            q.solido.controlla().unwrap();
            pezzi.push((ang, q.solido, q.da, q.a, q.min, q.max));
        }
        if let Some(s) = &st
            && stazione::tassello(s) == Some(*id)
        {
            let t = std::time::Instant::now();
            let c = stazione::costruisci(&z.rete, s, *id, &|x, y| z.terreno(x, y));
            println!(
                "stazione: {} opere, {} oggetti, {} lampade, {:.0} ms",
                c.opere.len(),
                c.oggetti.len(),
                c.lampade.len(),
                t.elapsed().as_secs_f64() * 1000.0
            );
            oggetti.extend(c.oggetti);
            for q in c.opere {
                q.solido.controlla().unwrap();
                q.vetro.controlla().unwrap();
                let n = (q.solido.indici.len() + q.vetro.indici.len()) / 3;
                conti[0] += n;
                if std::env::var("CONTA").is_ok() && n > 1500 {
                    println!(
                        "  {n:6} triangoli, {:.0}..{:.0} m, {:?} {:?}",
                        q.da,
                        q.a,
                        q.min.round(),
                        q.max.round()
                    )
                }
                if q.da == 0.0 {
                    conti[1] += n
                } else {
                    conti[2] += n
                }
                pezzi.push((ang, q.solido, q.da, q.a, q.min, q.max));
            }
        }
    }
    println!(
        "triangoli della stazione {}, da vicino {}, solo da lontano {}",
        conti[0], conti[1], conti[2]
    );
    let (l, h) = (960, 540);
    let mut modelli: HashMap<(Modello, u8), sg_forme::forma::Forma> = HashMap::new();
    let mut tutto = Vec::new();
    for (o, g) in &viste {
        let mut f = Foto::nuova(l, h);
        let vista = perspective(65f32.to_radians(), l as f32 / h as f32, 0.05, 5000.0)
            * look_at_mat4(Vec3::ZERO, (*g - *o).as_vec3(), Vec3::Y);
        let mut tri = [0usize; 2];
        for (ang, p, da, fino, min, max) in &pezzi {
            let s = (*ang - *o).as_vec3();
            let q = -s;
            let d = (q - q.clamp(*min, *max)).length();
            if d < *da || d >= *fino {
                continue;
            }
            tri[0] += p.indici.len() / 3;
            disegna(
                p,
                vista * Mat4::from_translation(s),
                q,
                &mut f,
                tavola.as_deref(),
            );
        }
        for k in &oggetti {
            let d = (k.p - *o).length() as f32;
            let v = k.modello.vista();
            let Some(liv) = v.iter().position(|m| d < *m) else {
                continue;
            };
            let p = modelli
                .entry((k.modello, liv as u8))
                .or_insert_with(|| k.modello.costruisci(liv as u8).solido);
            tri[1] += p.indici.len() / 3;
            let r = Quat::from_rotation_y(k.angolo);
            let s = (k.p - *o).as_vec3();
            disegna(
                p,
                vista * Mat4::from_rotation_translation(r, s),
                r.inverse() * -s,
                &mut f,
                tavola.as_deref(),
            );
        }
        println!("opere {} triangoli, oggetti {}", tri[0], tri[1]);
        for c in &f.c {
            for v in [c.x, c.y, c.z] {
                tutto.push((v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
        }
    }
    let mut o = format!("P6 {l} {} 255\n", h * viste.len()).into_bytes();
    o.extend(tutto);
    std::fs::write(&a[1], o).unwrap();
}
