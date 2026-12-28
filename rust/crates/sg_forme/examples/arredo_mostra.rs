//! Disegna un modello dell'arredo senza scheda video, per guardarlo in un attimo.
//! Uso: arredo_mostra uscita.ppm nome[:livello] [angolo] [altezza] [tavola.rgba]  (più nomi separati da virgola)
#![allow(clippy::unwrap_used, clippy::expect_used)] // strumento di sviluppo: se manca un file si ferma lì
#[path = "foto/mod.rs"]
mod foto;
use foto::{Foto, disegna};
use glam::Vec3;
use glam::camera::rh::{proj::directx::perspective, view::look_at_mat4};
use sg_forme::arredo::Modello;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let ang = a
        .get(2)
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(35.0)
        .to_radians();
    let alza = a
        .get(3)
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(14.0)
        .to_radians();
    let tavola = a.get(4).and_then(|p| std::fs::read(p).ok());
    let nomi: Vec<&str> = a[1].split(',').collect();
    let (l, h) = (520, 520);
    let col = nomi.len().min(3);
    let righe = nomi.len().div_ceil(col);
    let mut tutto = vec![0u8; l * col * h * righe * 3];
    for (k, q) in nomi.iter().enumerate() {
        let mut s = q.split(':');
        let nome = s.next().unwrap();
        let liv: u8 = s.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let zoom: f32 = s.next().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let m = *Modello::TUTTI
            .iter()
            .find(|m| format!("{m:?}") == nome)
            .unwrap_or_else(|| panic!("{nome}?"));
        let p = m.costruisci(liv);
        let (mut mn, mut mx) = (Vec3::splat(1e9), Vec3::splat(-1e9));
        for v in &p.solido.posizioni {
            mn = mn.min(Vec3::from(*v));
            mx = mx.max(Vec3::from(*v));
        }
        let mut c = (mn + mx) / 2.0;
        if let Some(y) = s.next().and_then(|v| v.parse::<f32>().ok()) {
            c.y = y;
        }
        let r = (mx - mn).length() / 2.0 / zoom;
        let d = Vec3::new(-ang.sin() * alza.cos(), alza.sin(), -ang.cos() * alza.cos());
        let occhio = c + d * r * 3.0;
        let mat = perspective(40f32.to_radians(), l as f32 / h as f32, 0.05, 500.0)
            * look_at_mat4(occhio, c, Vec3::Y);
        let mut f = Foto::nuova(l, h);
        disegna(&p.solido, mat, occhio, &mut f, tavola.as_deref());
        println!(
            "{q}: {} triangoli, misure {:?}",
            p.solido.indici.len() / 3,
            mx - mn
        );
        let (ox, oy) = ((k % col) * l, (k / col) * h);
        for y in 0..h {
            for x in 0..l {
                let c = f.c[y * l + x];
                let i = ((oy + y) * l * col + ox + x) * 3;
                for (j, v) in [c.x, c.y, c.z].iter().enumerate() {
                    tutto[i + j] = (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                }
            }
        }
    }
    let mut o = format!("P6 {} {} 255\n", l * col, h * righe).into_bytes();
    o.extend(tutto);
    std::fs::write(&a[0], o).unwrap();
}
