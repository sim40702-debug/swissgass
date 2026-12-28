//! Scritte sulle mappe: i contorni delle lettere diventano percorsi, così si possono girare e bordare.

use crate::tema::{INTER_FORTE, INTER_MEDIO, Peso};
use ab_glyph::{Font, FontRef, OutlineCurve};
use tiny_skia::{Path, PathBuilder, Transform};

pub struct Penna {
    medio: Option<FontRef<'static>>,
    forte: Option<FontRef<'static>>,
}

impl Default for Penna {
    fn default() -> Self {
        Self {
            medio: FontRef::try_from_slice(INTER_MEDIO).ok(),
            forte: FontRef::try_from_slice(INTER_FORTE).ok(),
        }
    }
}

impl Penna {
    fn di(&self, p: Peso) -> Option<&FontRef<'static>> {
        match p {
            Peso::Medio => self.medio.as_ref(),
            Peso::Forte => self.forte.as_ref(),
        }
    }

    /// Larghezza di una scritta alta `misura` punti, con `spazio` in più tra le lettere.
    pub fn larga(&self, t: &str, p: Peso, misura: f32, spazio: f32) -> f32 {
        let Some(f) = self.di(p) else { return 0.0 };
        let k = misura / f.units_per_em().unwrap_or(1000.0);
        let n = t.chars().count().saturating_sub(1) as f32;
        t.chars()
            .map(|c| f.h_advance_unscaled(f.glyph_id(c)) * k)
            .sum::<f32>()
            + n * spazio
    }

    /// Il percorso della scritta centrata in (x, y) e girata di `giro` radianti (in senso orario).
    pub fn percorso(
        &self,
        t: &str,
        p: Peso,
        misura: f32,
        spazio: f32,
        posto: [f32; 2],
        giro: f32,
    ) -> Option<Path> {
        let f = self.di(p)?;
        let k = misura / f.units_per_em().unwrap_or(1000.0);
        let mut b = PathBuilder::new();
        let mut x = -self.larga(t, p, misura, spazio) / 2.0;
        // metà delle maiuscole sulla linea di mezzo
        let y = misura * 0.36;
        for c in t.chars() {
            let g = f.glyph_id(c);
            if let Some(o) = f.outline(g) {
                let q = |p: ab_glyph::Point| (x + p.x * k, y - p.y * k);
                let mut ultimo = None;
                for curva in &o.curves {
                    let da = match curva {
                        OutlineCurve::Line(a, _)
                        | OutlineCurve::Quad(a, ..)
                        | OutlineCurve::Cubic(a, ..) => *a,
                    };
                    if ultimo != Some(da) {
                        if ultimo.is_some() {
                            b.close();
                        }
                        let (px, py) = q(da);
                        b.move_to(px, py);
                    }
                    ultimo = Some(match curva {
                        OutlineCurve::Line(_, e) => {
                            let (px, py) = q(*e);
                            b.line_to(px, py);
                            *e
                        }
                        OutlineCurve::Quad(_, m, e) => {
                            let ((mx, my), (px, py)) = (q(*m), q(*e));
                            b.quad_to(mx, my, px, py);
                            *e
                        }
                        OutlineCurve::Cubic(_, m, n, e) => {
                            let ((mx, my), (nx, ny), (px, py)) = (q(*m), q(*n), q(*e));
                            b.cubic_to(mx, my, nx, ny, px, py);
                            *e
                        }
                    });
                }
                if ultimo.is_some() {
                    b.close();
                }
            }
            x += f.h_advance_unscaled(g) * k + spazio;
        }
        let t = Transform::from_rotate(giro.to_degrees()).post_translate(posto[0], posto[1]);
        b.finish()?.transform(t)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn scritta_centrata() {
        let p = Penna::default();
        let r = p
            .percorso("Locarno", Peso::Forte, 20.0, 0.0, [100.0, 50.0], 0.0)
            .unwrap()
            .bounds();
        assert!(((r.left() + r.right()) / 2.0 - 100.0).abs() < 1.5, "{r:?}");
        assert!((r.top()..r.bottom()).contains(&50.0));
        let l = p.larga("Locarno", Peso::Forte, 20.0, 0.0);
        assert!((r.width() - l).abs() < 4.0);
        // girata di un quarto è alta quanto era larga
        let v = p
            .percorso(
                "Locarno",
                Peso::Forte,
                20.0,
                0.0,
                [0.0, 0.0],
                std::f32::consts::FRAC_PI_2,
            )
            .unwrap()
            .bounds();
        assert!((v.height() - r.width()).abs() < 0.5);
    }
}
