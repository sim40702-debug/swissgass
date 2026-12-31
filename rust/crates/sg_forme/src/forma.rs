//! Il contenitore di geometria: vertici con gli attributi che i nostri materiali si aspettano.

use crate::strato::Strato;
use glam::{Vec2, Vec3};

/// Una geometria a triangoli.
///
/// Attributi per vertice:
/// - `uv`: metri lungo la superficie (il materiale divide per la misura vera dell'immagine);
/// - `uv1`: x = numero dello [`Strato`], y = parametro del materiale (per le superfici normali 0);
/// - `colore`: tinta lineare (rgb, moltiplica l'immagine) e occlusione (a: 1 = aperto, 0 = chiuso).
///
/// Il davanti di un triangolo è quello da cui i vertici si vedono in senso antiorario.
#[derive(Clone, Debug, Default)]
pub struct Forma {
    pub posizioni: Vec<[f32; 3]>,
    pub normali: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub uv1: Vec<[f32; 2]>,
    pub colori: Vec<[f32; 4]>,
    pub indici: Vec<u32>,
}

/// Pennello: materiale e tinta con cui si aggiungono i pezzi.
#[derive(Clone, Copy, Debug)]
pub struct Pennello {
    pub strato: Strato,
    pub tinta: [f32; 3],
    pub parametro: f32,
}

impl Pennello {
    pub fn nuovo(strato: Strato) -> Self {
        Self {
            strato,
            tinta: [1.0; 3],
            parametro: 0.0,
        }
    }
    /// Tinta lineare che moltiplica l'immagine.
    pub fn tinto(mut self, t: [f32; 3]) -> Self {
        self.tinta = t;
        self
    }
    /// Tinta tale che il colore medio finale sia `esadecimale` (sRGB 0xRRGGBB).
    pub fn colore(mut self, esadecimale: u32) -> Self {
        let voluto = lineare(esadecimale);
        let [r, g, b] = self.strato.tinta();
        let medio = lineare(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
        self.tinta = [
            voluto[0] / medio[0].max(0.02),
            voluto[1] / medio[1].max(0.02),
            voluto[2] / medio[2].max(0.02),
        ];
        self
    }
    pub fn con(mut self, parametro: f32) -> Self {
        self.parametro = parametro;
        self
    }
}

/// Da colore sRGB 0xRRGGBB a componenti lineari.
pub fn lineare(esadecimale: u32) -> [f32; 3] {
    let c = |v: u32| {
        let x = (v & 0xff) as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    [c(esadecimale >> 16), c(esadecimale >> 8), c(esadecimale)]
}

impl Forma {
    pub fn vuota(&self) -> bool {
        self.indici.is_empty()
    }

    pub fn vertice(&mut self, p: Vec3, n: Vec3, uv: Vec2, pen: &Pennello, ao: f32) -> u32 {
        let i = self.posizioni.len() as u32;
        self.posizioni.push(p.to_array());
        self.normali.push(n.to_array());
        self.uv.push(uv.to_array());
        self.uv1.push([pen.strato as u8 as f32, pen.parametro]);
        self.colori
            .push([pen.tinta[0], pen.tinta[1], pen.tinta[2], ao]);
        i
    }

    pub fn triangolo(&mut self, a: u32, b: u32, c: u32) {
        self.indici.extend_from_slice(&[a, b, c]);
    }

    /// Quadrilatero piano a, b, c, d in senso antiorario visto da davanti, con uv in metri (u lungo a→b, v lungo a→d)
    /// a partire da `uv0`. `ao` = occlusione nei quattro vertici.
    pub fn quadro(&mut self, p: [Vec3; 4], uv0: Vec2, pen: &Pennello, ao: [f32; 4]) {
        let n = (p[1] - p[0])
            .cross(p[3] - p[0])
            .try_normalize()
            .or_else(|| (p[2] - p[1]).cross(p[0] - p[1]).try_normalize())
            .unwrap_or(Vec3::Y);
        let u = (p[1] - p[0]).normalize_or(Vec3::X);
        let v = n.cross(u);
        let base = self.posizioni.len() as u32;
        for (q, a) in p.iter().zip(ao) {
            let d = *q - p[0];
            self.vertice(*q, n, uv0 + Vec2::new(d.dot(u), -d.dot(v)), pen, a);
        }
        self.indici
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Parete verticale da `a` a `b` (piede), alta da `a.y`/`b.y` a `cima`; il davanti sta a destra andando da a verso b
    /// visto dall'alto con z verso sud (cioè verso l'esterno di un contorno orario in x, z).
    pub fn parete(&mut self, a: Vec3, b: Vec3, cima: f32, u0: f32, pen: &Pennello, ao_giu: f32) {
        self.quadro(
            [a, b, Vec3::new(b.x, cima, b.z), Vec3::new(a.x, cima, a.z)],
            Vec2::new(u0, -a.y),
            pen,
            [ao_giu, ao_giu, 1.0, 1.0],
        );
    }

    /// Scatola orientata: centro, semiassi (con le loro lunghezze). Niente faccia sotto se `senza_fondo`.
    pub fn scatola(
        &mut self,
        c: Vec3,
        x: Vec3,
        y: Vec3,
        z: Vec3,
        pen: &Pennello,
        senza_fondo: bool,
    ) {
        let v = |sx: f32, sy: f32, sz: f32| c + x * sx + y * sy + z * sz;
        let facce = [
            [
                v(-1., -1., 1.),
                v(1., -1., 1.),
                v(1., 1., 1.),
                v(-1., 1., 1.),
            ],
            [
                v(1., -1., -1.),
                v(-1., -1., -1.),
                v(-1., 1., -1.),
                v(1., 1., -1.),
            ],
            [
                v(1., -1., 1.),
                v(1., -1., -1.),
                v(1., 1., -1.),
                v(1., 1., 1.),
            ],
            [
                v(-1., -1., -1.),
                v(-1., -1., 1.),
                v(-1., 1., 1.),
                v(-1., 1., -1.),
            ],
            [
                v(-1., 1., 1.),
                v(1., 1., 1.),
                v(1., 1., -1.),
                v(-1., 1., -1.),
            ],
            [
                v(-1., -1., -1.),
                v(1., -1., -1.),
                v(1., -1., 1.),
                v(-1., -1., 1.),
            ],
        ];
        // con assi sinistrorsi le facce andrebbero al contrario
        let dritta = x.cross(y).dot(z) > 0.0;
        for (i, f) in facce.into_iter().enumerate() {
            if i == 5 && senza_fondo {
                continue;
            }
            let f = if dritta { f } else { [f[1], f[0], f[3], f[2]] };
            self.quadro(f, Vec2::ZERO, pen, [1.0; 4]);
        }
    }

    /// Tubo a sezione regolare lungo una spezzata.
    pub fn tubo(&mut self, punti: &[Vec3], raggio: f32, lati: usize, pen: &Pennello) {
        if punti.len() < 2 {
            return;
        }
        let mut lato = (punti[1] - punti[0]).any_orthonormal_vector();
        let mut lunga = 0.0;
        let base = self.posizioni.len() as u32;
        for (i, p) in punti.iter().enumerate() {
            let da = punti[i.saturating_sub(1)];
            let a = punti[(i + 1).min(punti.len() - 1)];
            let t = (a - da).normalize_or(Vec3::Y);
            lato = (lato - t * lato.dot(t)).normalize_or(t.any_orthonormal_vector());
            let altro = t.cross(lato);
            if i > 0 {
                lunga += p.distance(punti[i - 1]);
            }
            for k in 0..=lati {
                let ang = k as f32 / lati as f32 * std::f32::consts::TAU;
                let n = lato * ang.cos() + altro * ang.sin();
                self.vertice(*p + n * raggio, n, Vec2::new(ang * raggio, lunga), pen, 1.0);
            }
        }
        let giro = lati as u32 + 1;
        for i in 0..punti.len() as u32 - 1 {
            for k in 0..lati as u32 {
                let (a, b) = (base + i * giro + k, base + i * giro + k + 1);
                self.indici
                    .extend_from_slice(&[a, b, b + giro, a, b + giro, a + giro]);
            }
        }
    }

    /// Poligono semplice in pianta (x, z) a quota data, rivolto verso l'alto (`su`) o verso il basso.
    pub fn poligono(&mut self, contorno: &[Vec2], quota: f32, su: bool, pen: &Pennello) {
        let tri = triangola(contorno);
        let n = if su { Vec3::Y } else { Vec3::NEG_Y };
        let base = self.posizioni.len() as u32;
        for p in contorno {
            self.vertice(Vec3::new(p.x, quota, p.y), n, *p, pen, 1.0);
        }
        for t in tri {
            // la triangolazione dà triangoli orari in (x, z) = antiorari visti dall'alto
            let [a, b, c] = t.map(|i| base + i as u32);
            if su {
                self.triangolo(a, b, c);
            } else {
                self.triangolo(a, c, b);
            }
        }
    }

    pub fn unisci(&mut self, altra: &Forma) {
        let base = self.posizioni.len() as u32;
        self.posizioni.extend_from_slice(&altra.posizioni);
        self.normali.extend_from_slice(&altra.normali);
        self.uv.extend_from_slice(&altra.uv);
        self.uv1.extend_from_slice(&altra.uv1);
        self.colori.extend_from_slice(&altra.colori);
        self.indici.extend(altra.indici.iter().map(|i| i + base));
    }

    /// Solo i triangoli per cui `quali` (chiamata con i tre vertici) dice di sì, con i soli vertici che servono.
    pub fn scegli(&self, quali: impl Fn([Vec3; 3]) -> bool) -> Forma {
        let mut f = Forma::default();
        let mut posto = vec![u32::MAX; self.posizioni.len()];
        for t in self.indici.as_chunks::<3>().0 {
            if !quali(t.map(|i| Vec3::from(self.posizioni[i as usize]))) {
                continue;
            }
            for i in t.map(|i| i as usize) {
                if posto[i] == u32::MAX {
                    posto[i] = f.posizioni.len() as u32;
                    f.posizioni.push(self.posizioni[i]);
                    f.normali.push(self.normali[i]);
                    f.uv.push(self.uv[i]);
                    f.uv1.push(self.uv1[i]);
                    f.colori.push(self.colori[i]);
                }
                f.indici.push(posto[i]);
            }
        }
        f
    }

    /// Per chi guarda da lontano: via i triangoli più sottili di `sottile` metri (cordoli, fianchi, ringhiere).
    pub fn leggera(&self, sottile: f32) -> Forma {
        self.scegli(|[a, b, c]| {
            let doppia = (b - a).cross(c - a).length();
            let lungo = a.distance(b).max(b.distance(c)).max(c.distance(a));
            doppia > sottile * lungo
        })
    }

    /// Unisce i vertici identici: la scheda video ne calcola meno.
    pub fn salda(&mut self) {
        let mut visti: std::collections::HashMap<[u32; 14], u32> =
            std::collections::HashMap::with_capacity(self.posizioni.len());
        let mut nuovo = Vec::with_capacity(self.posizioni.len());
        let mut n = 0;
        for i in 0..self.posizioni.len() {
            let mut k = [0u32; 14];
            let voci = self.posizioni[i]
                .iter()
                .chain(&self.normali[i])
                .chain(&self.uv[i])
                .chain(&self.uv1[i])
                .chain(&self.colori[i]);
            for (a, b) in k.iter_mut().zip(voci) {
                *a = (b + 0.0).to_bits();
            }
            let posto = *visti.entry(k).or_insert(n);
            if posto == n {
                let q = n as usize;
                self.posizioni[q] = self.posizioni[i];
                self.normali[q] = self.normali[i];
                self.uv[q] = self.uv[i];
                self.uv1[q] = self.uv1[i];
                self.colori[q] = self.colori[i];
                n += 1;
            }
            nuovo.push(posto);
        }
        let n = n as usize;
        self.posizioni.truncate(n);
        self.normali.truncate(n);
        self.uv.truncate(n);
        self.uv1.truncate(n);
        self.colori.truncate(n);
        for i in &mut self.indici {
            *i = nuovo[*i as usize];
        }
    }

    /// Divide un tassello in `n` x `n` riquadri di `lato` metri secondo il centro dei triangoli: quelli fuori dalla vista
    /// non si disegnano. Ritorna (colonna, riga, forma) dei riquadri non vuoti.
    pub fn riquadri(&self, n: usize, lato: f32) -> Vec<(usize, usize, Forma)> {
        let cella = |v: f32| ((v / lato).floor().max(0.0) as usize).min(n - 1);
        let mut chi: Vec<Vec<u32>> = vec![Vec::new(); n * n];
        for t in self.indici.as_chunks::<3>().0 {
            let m = t
                .map(|i| Vec3::from(self.posizioni[i as usize]))
                .iter()
                .sum::<Vec3>()
                / 3.0;
            chi[cella(m.z) * n + cella(m.x)].extend_from_slice(t);
        }
        let mut posto = vec![u32::MAX; self.posizioni.len()];
        let mut v = Vec::new();
        for (k, ind) in chi.into_iter().enumerate().filter(|c| !c.1.is_empty()) {
            let mut f = Forma::default();
            for &i in &ind {
                let q = i as usize;
                if posto[q] == u32::MAX {
                    posto[q] = f.posizioni.len() as u32;
                    f.posizioni.push(self.posizioni[q]);
                    f.normali.push(self.normali[q]);
                    f.uv.push(self.uv[q]);
                    f.uv1.push(self.uv1[q]);
                    f.colori.push(self.colori[q]);
                }
                f.indici.push(posto[q]);
            }
            for &i in &ind {
                posto[i as usize] = u32::MAX;
            }
            v.push((k % n, k / n, f));
        }
        v
    }

    /// Controllo per le prove: niente numeri non validi, indici giusti, normali di lunghezza 1.
    pub fn controlla(&self) -> Result<(), String> {
        let n = self.posizioni.len();
        if [
            self.normali.len(),
            self.uv.len(),
            self.uv1.len(),
            self.colori.len(),
        ]
        .iter()
        .any(|l| *l != n)
        {
            return Err("attributi di lunghezza diversa".into());
        }
        if !self.indici.len().is_multiple_of(3) || self.indici.iter().any(|i| *i as usize >= n) {
            return Err("indici sbagliati".into());
        }
        for (i, p) in self.posizioni.iter().enumerate() {
            if p.iter().any(|v| !v.is_finite()) {
                return Err(format!("posizione {i} non valida: {p:?}"));
            }
            let l = Vec3::from(self.normali[i]).length();
            if (l - 1.0).abs() > 0.02 {
                return Err(format!("normale {i} lunga {l}"));
            }
        }
        Ok(())
    }
}

/// Area con segno in (x, z): > 0 se il contorno è antiorario con z verso l'alto del foglio.
pub fn area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

/// Triangolazione di un poligono semplice (taglio delle orecchie). Ogni triangolo, visto dall'alto (y su, z verso chi
/// guarda in basso), è antiorario, cioè rivolto verso il cielo.
pub fn triangola(p: &[Vec2]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    // si lavora con area positiva
    if area(p) < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::with_capacity(n - 2);
    let mut giri = 0;
    let mut i = 0;
    while idx.len() > 3 && giri < idx.len() * 2 {
        let m = idx.len();
        let (a, b, c) = (idx[(i + m - 1) % m], idx[i % m], idx[(i + 1) % m]);
        let (pa, pb, pc) = (p[a], p[b], p[c]);
        let convesso = (pb - pa).perp_dot(pc - pb) > 1e-9;
        let libera = convesso
            && !idx.iter().any(|k| {
                let q = p[*k];
                // i punti doppi (il taglio che unisce un'isola al contorno) non bloccano l'orecchio
                q != pa && q != pb && q != pc && dentro_triangolo(q, pa, pb, pc)
            });
        if libera {
            out.push([a, b, c]);
            idx.remove(i % m);
            giri = 0;
            if i >= idx.len() {
                i = 0;
            }
        } else {
            i = (i + 1) % m;
            giri += 1;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    } else {
        // contorno che si incrocia: un ventaglio è meglio di un buco
        for k in 1..idx.len() - 1 {
            out.push([idx[0], idx[k], idx[k + 1]]);
        }
    }
    // con area positiva in (x, z) il triangolo guarda in basso: si gira
    for t in &mut out {
        t.swap(1, 2);
    }
    out
}

fn dentro_triangolo(q: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (b - a).perp_dot(q - a);
    let d2 = (c - b).perp_dot(q - b);
    let d3 = (a - c).perp_dot(q - c);
    d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
}

/// Il punto sta dentro il poligono?
pub fn dentro(p: &[Vec2], q: Vec2) -> bool {
    let n = p.len();
    let mut si = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (p[i], p[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            si = !si;
        }
        j = i;
    }
    si
}

#[cfg(test)]
mod prove {
    use super::*;

    fn guarda_su(f: &Forma) -> bool {
        f.indici.chunks(3).all(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
            (b - a).cross(c - a).y > 0.0
        })
    }

    #[test]
    fn poligono_concavo_nei_due_versi() {
        let mut l = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 3.0),
            Vec2::new(0.0, 3.0),
        ];
        for _ in 0..2 {
            let mut f = Forma::default();
            f.poligono(&l, 5.0, true, &Pennello::nuovo(Strato::Bianco));
            assert!(f.controlla().is_ok());
            assert!(guarda_su(&f));
            let a: f32 = f
                .indici
                .chunks(3)
                .map(|t| {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
                    (b - a).cross(c - a).length() / 2.0
                })
                .sum();
            assert!((a - 6.0).abs() < 1e-4, "{a}");
            l.reverse();
        }
    }

    #[test]
    fn scatola_chiusa_verso_fuori() {
        for z in [Vec3::Z, Vec3::NEG_Z] {
            let mut f = Forma::default();
            f.scatola(
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                z,
                &Pennello::nuovo(Strato::Bianco),
                false,
            );
            for t in f.indici.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
                assert!((b - a).cross(c - a).dot(a + b + c) > 0.0);
            }
        }
    }

    #[test]
    fn tubo_verso_fuori() {
        let mut f = Forma::default();
        f.tubo(
            &[Vec3::ZERO, Vec3::Y * 2.0],
            0.5,
            8,
            &Pennello::nuovo(Strato::Metallo),
        );
        assert!(f.controlla().is_ok());
        let t = &f.indici[..3];
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
        assert!(
            (b - a)
                .cross(c - a)
                .dot(Vec3::from(f.normali[t[0] as usize]))
                > 0.0
        );
    }
}
