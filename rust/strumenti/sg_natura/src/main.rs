//! Prepara le immagini della natura.
//!
//! ```text
//! sg_natura carte CARTELLA              disegna le carte (rametti, fronde, erbe) in PNG, per guardarle
//! sg_natura prova CARTELLA [SPECIE…]    foglio di prova di ogni specie con i suoi livelli
//! sg_natura crea USCITA.sgn             carte e alberi lontani compressi in BC7
//! ```

mod alberi;
mod foglie;
mod rametti;
mod tela;

use alberi::{Atlante, GIRI, Gruppo, Macchia, RIQUADRO, immagine, luce};
use anyhow::{Context, Result, bail};
use glam::Vec3;
use rayon::prelude::*;
use sg_dati::formato::{FileNatura, ImmagineLontana};
use sg_forme::piante::rametti::Rametto;
use sg_forme::piante::{Specie, VERSIONE_PIANTE};
use std::path::Path;
use tela::{Quadro, Tela};

/// Soglia della prova di trasparenza: la stessa dello shader.
const SOGLIA: f32 = 0.5;

fn salva(q: &Quadro, f: &Path) -> Result<()> {
    let b = q.byte(true);
    image::save_buffer(
        f,
        &b,
        q.largo as u32,
        q.alto as u32,
        image::ColorType::Rgba8,
    )
    .with_context(|| f.display().to_string())
}

/// I livelli piccoli fanno la media delle foglie e le appiattiscono: si riporta la differenza tra chiaro e scuro che si
/// vedrebbe davvero guardando la chioma da più lontano.
fn contrasto(mut q: Vec<Quadro>) -> Vec<Quadro> {
    for (k, l) in q.iter_mut().enumerate().skip(1) {
        let peso: f32 = l.v.iter().map(|p| p[3]).sum::<f32>().max(1e-3);
        let medio: [f32; 3] =
            std::array::from_fn(|c| l.v.iter().map(|p| p[c] * p[3]).sum::<f32>() / peso);
        let forza = 1.0 + 0.40 * k.min(4) as f32;
        for p in &mut l.v {
            for c in 0..3 {
                p[c] =
                    (medio[c] + (p[c] - medio[c]) * forza).clamp(medio[c] * 0.25, medio[c] * 2.4);
            }
        }
    }
    q
}

fn atlante() -> Atlante {
    let v: Vec<_> = Rametto::TUTTI
        .par_iter()
        .map(|r| {
            let (c, n) = rametti::disegna(*r);
            (contrasto(c.livelli_veri(8)), n.livelli(8, None, (1, 1)))
        })
        .collect();
    let (colore, rilievo) = v.into_iter().unzip();
    Atlante { colore, rilievo }
}

/// Il trapezio più piccolo che contiene il disegno: (dal piede v0, v1, bordo sinistro in basso e in alto, destro in basso e
/// in alto). Da copiare in `Rametto::sagoma`: fuori di lì la scheda video proverebbe punti vuoti per niente.
fn sagoma(q: &Quadro) -> [f32; 6] {
    let n = q.largo;
    let righe: Vec<Option<(f32, f32)>> = (0..q.alto)
        .rev()
        .map(|y| {
            let pieni: Vec<usize> = (0..n).filter(|x| q.v[y * n + x][3] > 0.12).collect();
            Some((
                *pieni.first()? as f32 / n as f32,
                (*pieni.last()? + 1) as f32 / n as f32,
            ))
        })
        .collect();
    let h = righe.len() as f32;
    let primo = righe.iter().position(Option::is_some).unwrap_or(0) as f32 / h;
    let ultimo = (righe.iter().rposition(Option::is_some).unwrap_or(0) + 1) as f32 / h;
    // bordo che lascia tutto dentro, con l'area minore: si prova ogni partenza in basso
    let bordo = |lato: usize| -> (f32, f32) {
        let mut m = (f32::MAX, 0.0, 0.0);
        for k in -20..=70 {
            let giu = k as f32 / 100.0;
            // distanza dal bordo dell'immagine: più grande = trapezio più stretto
            let mut su = 1.0f32;
            for (y, r) in righe.iter().enumerate() {
                let Some(r) = r else { continue };
                let x = if lato == 0 { r.0 } else { 1.0 - r.1 };
                let t = ((y as f32 + 0.5) / h - primo) / (ultimo - primo);
                if t > 0.01 {
                    su = su.min(giu + (x - giu) / t);
                }
                if t < 0.99 && giu * (1.0 - t) + su * t > x + 1e-4 && t < 0.02 {
                    su = f32::MIN;
                }
            }
            let su = su.min(0.6);
            if su > -0.3 && -(giu + su) < m.0 {
                m = (-(giu + su), giu, su);
            }
        }
        (m.1, m.2)
    };
    let (l, r) = (bordo(0), bordo(1));
    [primo, ultimo, l.0, l.1, 1.0 - r.0, 1.0 - r.1]
}

fn carte(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    Rametto::TUTTI.par_iter().try_for_each(|r| {
        let (mut c, n) = rametti::disegna(*r);
        let pieni = c.v.iter().filter(|p| p[3] > SOGLIA).count() as f32 / c.v.len() as f32;
        let m =
            c.v.iter()
                .filter(|p| p[3] > SOGLIA)
                .fold(Vec3::ZERO, |s, p| s + Vec3::new(p[0], p[1], p[2]))
                / (pieni * c.v.len() as f32);
        println!(
            "{:18} coperta {:.2}  colore medio {:.3} {:.3} {:.3}",
            r.chiave(),
            pieni,
            m.x,
            m.y,
            m.z
        );
        let g = sagoma(&c);
        let area = (g[1] - g[0]) * ((g[4] - g[2]) + (g[5] - g[3])) * 0.5;
        println!("            Rametto::{r:?} => [{:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}], // area {area:.2}", g[0], g[1], g[2], g[3], g[4], g[5]);
        // su fondo chiaro e schiarita: per guardarla
        for p in &mut c.v {
            for k in 0..3 {
                p[k] = p[k] * 3.0 * p[3] + 0.8 * (1.0 - p[3]);
            }
            p[3] = 1.0;
        }
        salva(&c, &dir.join(format!("{}.png", r.chiave())))?;
        let mut n = n;
        for p in &mut n.v {
            p[3] = 1.0;
        }
        salva(&n, &dir.join(format!("{}_n.png", r.chiave())))
    })
}

fn prova(dir: &Path, quali: &[String]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let a = atlante();
    let sole = Vec3::new(0.55, 0.62, 0.55).normalize();
    let (l, h) = (440usize, 520usize);
    let foglio = |pezzi: Vec<(Gruppo, f32, f32, bool)>| -> Quadro {
        let fatti: Vec<Quadro> = pezzi
            .into_par_iter()
            .map(|(g, giro, alza, contro)| {
                let mut v = g.vista(giro, alza);
                let k = (v.mezza.x / l as f32).max(v.mezza.y / h as f32) * 1.04;
                v.mezza = glam::Vec2::new(k * l as f32, k * h as f32);
                let mut t = Tela::nuova(l * 2, h * 2);
                g.disegna(&mut t, &a, &v);
                let s = if contro {
                    Vec3::new(-0.45, 0.5, -0.74).normalize()
                } else {
                    sole
                };
                luce(&t, &v, s).meta(false)
            })
            .collect();
        let mut q = Quadro::nuovo(l * fatti.len(), h);
        for (i, f) in fatti.iter().enumerate() {
            for y in 0..h {
                q.v[y * q.largo + i * l..y * q.largo + (i + 1) * l]
                    .copy_from_slice(&f.v[y * l..(y + 1) * l]);
            }
        }
        q
    };
    for s in Specie::TUTTE {
        if !quali.is_empty() && !quali.iter().any(|q| q == s.chiave()) {
            continue;
        }
        let n = s.varianti();
        let pezzi = vec![
            (Gruppo::albero(*s, 0, 0), 0.6, 0.05, false),
            (Gruppo::albero(*s, 0, 1), 0.6, 0.05, false),
            (Gruppo::albero(*s, 0, 2), 0.6, 0.05, false),
            (Gruppo::albero(*s, n - 1, 0), 2.6, 0.05, true),
        ];
        salva(&foglio(pezzi), &dir.join(format!("{}.png", s.chiave())))?;
    }
    if quali.is_empty() || quali.iter().any(|q| q == "macchie") {
        let pezzi = Macchia::TUTTE
            .iter()
            .map(|m| (m.gruppo(0), 0.6, 0.35, false))
            .collect();
        salva(&foglio(pezzi), &dir.join("macchie.png"))?;
    }
    Ok(())
}

fn comprimi(q: &[Quadro], srgb: bool) -> Vec<u8> {
    let mut v = Vec::new();
    for l in q {
        let b = l.byte(srgb);
        let s = intel_tex_2::RgbaSurface {
            data: &b,
            width: l.largo as u32,
            height: l.alto as u32,
            stride: l.largo as u32 * 4,
        };
        v.extend(intel_tex_2::bc7::compress_blocks(
            &intel_tex_2::bc7::alpha_basic_settings(),
            &s,
        ));
    }
    v
}

fn crea(uscita: &Path) -> Result<()> {
    // fino a 4 x 4: sotto, i blocchi non esistono
    let livelli = 8usize;
    let a = atlante();
    println!("carte disegnate");
    let colore: Vec<Vec<u8>> = a
        .colore
        .par_iter()
        .map(|q| comprimi(&q[..livelli], true))
        .collect();
    // il rilievo sta a metà risoluzione
    let rilievo: Vec<Vec<u8>> = a
        .rilievo
        .par_iter()
        .map(|q| comprimi(&q[1..livelli], false))
        .collect();
    let mut da_fare: Vec<(u8, u8, Gruppo)> = Vec::new();
    for s in Specie::TUTTE {
        for v in 0..s.immagini() {
            // le varianti si dividono la gamma: la seconda immagine è di quelle alte
            let quale = if s.immagini() == 1 {
                s.varianti() / 2
            } else {
                v * (s.varianti() - 1).min(2)
            };
            da_fare.push((*s as u8, v as u8, Gruppo::albero(*s, quale, 0)));
        }
    }
    for m in Macchia::TUTTE {
        da_fare.push((200 + m as u8, 0, m.gruppo(0)));
    }
    // i riquadri restano separati fino a 4 punti di lato
    let liv_i = 6usize;
    let immagini: Vec<ImmagineLontana> = da_fare
        .par_iter()
        .map(|(specie, variante, g)| {
            let (c, n) = immagine(g, &a);
            let r = (GIRI, alberi::ALZATE.len());
            ImmagineLontana {
                specie: *specie,
                variante: *variante,
                raggio: g.raggio,
                basso: g.basso,
                alto: g.alto,
                colore: comprimi(&c.livelli(liv_i, Some(SOGLIA), r), true),
                rilievo: comprimi(&n.livelli(liv_i, None, r)[1..], false),
            }
        })
        .collect();
    let f = FileNatura {
        versione: VERSIONE_PIANTE,
        lato: rametti::LATO as u32,
        livelli: livelli as u32,
        colore,
        rilievo,
        largo_i: (GIRI * RIQUADRO) as u32,
        alto_i: (alberi::ALZATE.len() * RIQUADRO) as u32,
        livelli_i: liv_i as u32,
        immagini,
    };
    let grezzo: usize = f
        .colore
        .iter()
        .chain(&f.rilievo)
        .map(Vec::len)
        .sum::<usize>()
        + f.immagini
            .iter()
            .map(|i| i.colore.len() + i.rilievo.len())
            .sum::<usize>();
    sg_dati::pacchetto::scrivi_valore(uscita, &f)?;
    println!(
        "{}: {} carte, {} immagini, {:.1} MB sul disco, {:.1} MB sulla scheda video",
        uscita.display(),
        f.colore.len(),
        f.immagini.len(),
        std::fs::metadata(uscita)?.len() as f64 / 1e6,
        grezzo as f64 / 1e6
    );
    Ok(())
}

fn main() -> Result<()> {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    match (arg.first().map(String::as_str), arg.get(1)) {
        (Some("carte"), Some(d)) => carte(Path::new(d)),
        (Some("prova"), Some(d)) => prova(Path::new(d), &arg[2..]),
        (Some("crea"), Some(f)) => crea(Path::new(f)),
        _ => bail!("uso: sg_natura carte CARTELLA | prova CARTELLA [SPECIE…] | crea USCITA.sgn"),
    }
}
