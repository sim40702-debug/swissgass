//! La stazione, le gallerie e gli oggetti da un punto di vista, senza scheda video.
//! Uso: arredo_opera regione.sgr uscita.ppm tavola.rgba occhio.x,y,z guarda.x,y,z [altri punti di vista…]
#[path = "foto/mod.rs"]
mod foto;
use foto::{Foto, disegna};
use glam::{DVec3, Mat4, Quat, Vec3};
use sg_forme::arredo::zona::Zona;
use sg_forme::arredo::{Modello, posti, stazione};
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
        let p = sg_forme::piazze::piazze(&z.rete, *id);
        pezzi.push((ang, p, 0.0, 1e9, Vec3::splat(-1e9), Vec3::splat(1e9)));
        oggetti.extend(z.con(*id, posti::oggetti).unwrap());
        if let Some(s) = &st
            && stazione::tassello(s) == Some(*id)
        {
            let t = std::time::Instant::now();
            let c = stazione::costruisci(&z.rete, s, *id, &|x, y| z.terreno(x, y));
            println!("stazione: {} opere, {} oggetti, {} lampade, {:.0} ms", c.opere.len(), c.oggetti.len(), c.lampade.len(), t.elapsed().as_secs_f64() * 1000.0);
            oggetti.extend(c.oggetti);
            for q in c.opere {
                q.solido.controlla().unwrap();
                q.vetro.controlla().unwrap();
                let n = (q.solido.indici.len() + q.vetro.indici.len()) / 3;
                conti[0] += n;
                if std::env::var("CONTA").is_ok() && n > 1500 { println!("  {n:6} triangoli, {:.0}..{:.0} m, {:?} {:?}", q.da, q.a, q.min.round(), q.max.round()) }
                if q.da == 0.0 { conti[1] += n } else { conti[2] += n }
                pezzi.push((ang, q.solido, q.da, q.a, q.min, q.max));
            }
        }
    }
    println!("triangoli della stazione {}, da vicino {}, solo da lontano {}", conti[0], conti[1], conti[2]);
    let (l, h) = (960, 540);
    let mut modelli: HashMap<(Modello, u8), sg_forme::forma::Forma> = HashMap::new();
    let mut tutto = Vec::new();
    for (o, g) in &viste {
        let mut f = Foto::nuova(l, h);
        let vista = Mat4::perspective_rh(65f32.to_radians(), l as f32 / h as f32, 0.05, 5000.0) * Mat4::look_at_rh(Vec3::ZERO, (*g - *o).as_vec3(), Vec3::Y);
        let mut tri = [0usize; 2];
        for (ang, p, da, fino, min, max) in &pezzi {
            let s = (*ang - *o).as_vec3();
            let q = -s;
            let d = (q - q.clamp(*min, *max)).length();
            if d < *da || d >= *fino {
                continue;
            }
            tri[0] += p.indici.len() / 3;
            disegna(p, vista * Mat4::from_translation(s), q, &mut f, tavola.as_deref());
        }
        for k in &oggetti {
            let d = (k.p - *o).length() as f32;
            let v = k.modello.vista();
            let Some(liv) = v.iter().position(|m| d < *m) else { continue };
            let p = modelli.entry((k.modello, liv as u8)).or_insert_with(|| k.modello.costruisci(liv as u8).solido);
            tri[1] += p.indici.len() / 3;
            let r = Quat::from_rotation_y(k.angolo);
            let s = (k.p - *o).as_vec3();
            disegna(p, vista * Mat4::from_rotation_translation(r, s), r.inverse() * -s, &mut f, tavola.as_deref());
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
