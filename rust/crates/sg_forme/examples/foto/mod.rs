//! Disegno senza scheda video per gli esempi: z-buffer e una luce.
use glam::{Mat4, Vec3, Vec4};
use sg_forme::forma::Forma;

pub struct Foto {
    pub l: usize,
    pub a: usize,
    pub c: Vec<Vec3>,
    pub z: Vec<f32>,
}
impl Foto {
    pub fn nuova(l: usize, a: usize) -> Self {
        Self {
            l,
            a,
            c: vec![Vec3::new(0.32, 0.4, 0.5); l * a],
            z: vec![0.0; l * a],
        }
    }
}
pub fn disegna(f: &Forma, m: Mat4, occhio: Vec3, foto: &mut Foto, tavola: Option<&[u8]>) {
    let sole = Vec3::new(0.45, 0.75, -0.5).normalize();
    for t in f.indici.chunks(3) {
        let i = [t[0] as usize, t[1] as usize, t[2] as usize];
        let p = i.map(|k| Vec3::from(f.posizioni[k]));
        let q = p.map(|v| m * v.extend(1.0));
        if q.iter().any(|v| v.w < 0.05)
            || q.iter().all(|v| v.x > v.w)
            || q.iter().all(|v| v.x < -v.w)
            || q.iter().all(|v| v.y > v.w)
            || q.iter().all(|v| v.y < -v.w)
        {
            continue;
        }
        let s = q.map(|v: Vec4| {
            (
                (v.x / v.w * 0.5 + 0.5) * foto.l as f32,
                (0.5 - v.y / v.w * 0.5) * foto.a as f32,
                v.w,
            )
        });
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
        // di spalle: nel gioco la faccia non c'è e si vede il vuoto dietro; con SG_SPALLE si colora di viola
        let spalle = area >= 0.0;
        if area == 0.0 || (spalle && std::env::var_os("SG_SPALLE").is_none()) {
            continue;
        }
        let x0 = s.iter().map(|v| v.0).fold(f32::MAX, f32::min).max(0.0) as usize;
        let x1 = (s
            .iter()
            .map(|v| v.0)
            .fold(f32::MIN, f32::max)
            .min(foto.l as f32 - 1.0))
        .max(0.0) as usize;
        let y0 = s.iter().map(|v| v.1).fold(f32::MAX, f32::min).max(0.0) as usize;
        let y1 = (s
            .iter()
            .map(|v| v.1)
            .fold(f32::MIN, f32::max)
            .min(foto.a as f32 - 1.0))
        .max(0.0) as usize;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((s[1].0 - px) * (s[2].1 - py) - (s[2].0 - px) * (s[1].1 - py)) / area;
                let w1 = ((s[2].0 - px) * (s[0].1 - py) - (s[0].0 - px) * (s[2].1 - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let inv = w0 / s[0].2 + w1 / s[1].2 + w2 / s[2].2;
                let k = y * foto.l + x;
                if inv <= foto.z[k] {
                    continue;
                }
                foto.z[k] = inv;
                let b = [w0 / s[0].2 / inv, w1 / s[1].2 / inv, w2 / s[2].2 / inv];
                let mut n = Vec3::ZERO;
                let mut col = Vec4::ZERO;
                let mut uv = [0.0f32; 2];
                let mut pos = Vec3::ZERO;
                for j in 0..3 {
                    n += Vec3::from(f.normali[i[j]]) * b[j];
                    col += Vec4::from(f.colori[i[j]]) * b[j];
                    uv[0] += f.uv[i[j]][0] * b[j];
                    uv[1] += f.uv[i[j]][1] * b[j];
                    pos += p[j] * b[j];
                }
                let n = n.normalize_or(Vec3::Y);
                let modo = f.uv1[i[0]][1];
                let strato = sg_forme::strato::Strato::TUTTI[(f.uv1[i[0]][0] as usize).min(39)];
                let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
                let mut c = Vec3::new(
                    lin(strato.tinta()[0]),
                    lin(strato.tinta()[1]),
                    lin(strato.tinta()[2]),
                );
                let figura = [4.0, 5.0, 9.0].contains(&modo);
                if let (true, Some(t)) = (figura, tavola) {
                    let k = ((uv[1] * 2048.0) as usize).min(2047) * 2048
                        + ((uv[0] * 2048.0) as usize).min(2047);
                    c = Vec3::new(lin(t[k * 4]), lin(t[k * 4 + 1]), lin(t[k * 4 + 2]));
                } else if figura {
                    c = Vec3::new(uv[0] * 40.0 % 1.0, uv[1] * 40.0 % 1.0, 0.5);
                }
                if modo == 6.0 {
                    c = [Vec3::X, Vec3::new(1.0, 0.6, 0.0), Vec3::Y, Vec3::X, Vec3::Y]
                        [f.uv1[i[0]][0] as usize];
                }
                c *= col.truncate();
                if (modo.fract() - 0.5).abs() < 0.01 {
                    c *= Vec3::new(0.35, 0.05, 0.05);
                }
                let v = (occhio - pos).normalize();
                let h = (v + sole).normalize();
                let r = v.reflect(n) * -1.0;
                let lucido = match modo as i32 {
                    1 => 0.25,
                    2 | 3 => 0.8,
                    8 => 0.7,
                    _ => 0.03,
                };
                let cielo = if r.y > 0.0 {
                    Vec3::new(0.35, 0.5, 0.75)
                } else {
                    Vec3::new(0.12, 0.11, 0.1)
                };
                let l = c * (n.dot(sole).max(0.0) * 1.6 + 0.35 + 0.25 * n.y) * col.w
                    + (cielo * 0.5 + Vec3::splat(n.dot(h).max(0.0).powf(60.0) * 2.0))
                        * lucido
                        * if modo as i32 == 1 { 0.3 } else { 0.8 };
                foto.c[k] = if spalle { Vec3::new(1.0, 0.0, 1.0) } else { l };
            }
        }
    }
}
