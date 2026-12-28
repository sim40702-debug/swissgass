//! Una tela su cui disegnare triangoli con il processore: profondità, colore, normale, luce che passa, buio.

use glam::{Vec2, Vec3};

/// Ciò che si vede in un punto.
#[derive(Clone, Copy, Debug, Default)]
pub struct Punto {
    pub colore: Vec3,
    pub normale: Vec3,
    pub passa: f32,
    pub ao: f32,
}

pub struct Tela {
    pub largo: usize,
    pub alto: usize,
    pub z: Vec<f32>,
    pub punti: Vec<Punto>,
}

impl Tela {
    pub fn nuova(largo: usize, alto: usize) -> Self {
        Self {
            largo,
            alto,
            z: vec![f32::NEG_INFINITY; largo * alto],
            punti: vec![Punto::default(); largo * alto],
        }
    }
    pub fn pieno(&self, i: usize) -> bool {
        self.z[i] > f32::NEG_INFINITY
    }

    /// Triangolo con vertici in pixel (x a destra, y in basso) e profondità (più grande = più vicino).
    /// `f` riceve i pesi dei tre vertici e dice che cosa c'è lì (`None` = buco).
    pub fn triangolo(
        &mut self,
        p: [Vec2; 3],
        z: [f32; 3],
        mut f: impl FnMut([f32; 3]) -> Option<Punto>,
    ) {
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-9 {
            return;
        }
        let min = p[0].min(p[1]).min(p[2]);
        let max = p[0].max(p[1]).max(p[2]);
        let (x0, y0) = (
            min.x.floor().max(0.0) as usize,
            min.y.floor().max(0.0) as usize,
        );
        let (x1, y1) = (
            max.x.ceil().min(self.largo as f32) as usize,
            max.y.ceil().min(self.alto as f32) as usize,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let a = (p[1] - q).perp_dot(p[2] - q) / area;
                let b = (p[2] - q).perp_dot(p[0] - q) / area;
                let c = 1.0 - a - b;
                if a < 0.0 || b < 0.0 || c < 0.0 {
                    continue;
                }
                let zq = a * z[0] + b * z[1] + c * z[2];
                let i = y * self.largo + x;
                if zq <= self.z[i] {
                    continue;
                }
                if let Some(v) = f([a, b, c]) {
                    self.z[i] = zq;
                    self.punti[i] = v;
                }
            }
        }
    }
}

/// Immagine a 4 canali in virgola mobile (colore lineare).
#[derive(Clone, Default)]
pub struct Quadro {
    pub largo: usize,
    pub alto: usize,
    pub v: Vec<[f32; 4]>,
}

impl Quadro {
    pub fn nuovo(largo: usize, alto: usize) -> Self {
        Self {
            largo,
            alto,
            v: vec![[0.0; 4]; largo * alto],
        }
    }

    /// Dalla tela grande a due quadri `k` volte più piccoli: colore + copertura, e normale (0-1) + luce che passa + ao.
    pub fn da_tela(t: &Tela, k: usize) -> (Self, Self) {
        let (l, a) = (t.largo / k, t.alto / k);
        let (mut c, mut n) = (Self::nuovo(l, a), Self::nuovo(l, a));
        for y in 0..a {
            for x in 0..l {
                let (mut sc, mut sn, mut sp, mut so, mut quanti) =
                    (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0f32);
                for j in 0..k {
                    for i in 0..k {
                        let q = (y * k + j) * t.largo + x * k + i;
                        if t.pieno(q) {
                            let p = &t.punti[q];
                            sc += p.colore;
                            sn += p.normale;
                            sp += p.passa;
                            so += p.ao;
                            quanti += 1.0;
                        }
                    }
                }
                if quanti > 0.0 {
                    let i = y * l + x;
                    let m = sc / quanti;
                    let nn = sn.normalize_or(Vec3::Z);
                    c.v[i] = [m.x, m.y, m.z, quanti / (k * k) as f32];
                    n.v[i] = [nn.x * 0.5 + 0.5, nn.y * 0.5 + 0.5, sp / quanti, so / quanti];
                }
            }
        }
        c.allaga(None);
        let copertura: Vec<f32> = c.v.iter().map(|p| p[3]).collect();
        n.allaga(Some(&copertura));
        (c, n)
    }

    /// Riempie i punti vuoti col colore dei vicini pieni: niente bordi scuri quando l'immagine rimpicciolisce.
    /// Senza `peso` conta il quarto canale (che resta com'è).
    pub fn allaga(&mut self, peso: Option<&[f32]>) {
        let mut pieni: Vec<bool> = match peso {
            Some(p) => p.iter().map(|v| *v > 0.0).collect(),
            None => self.v.iter().map(|v| v[3] > 0.0).collect(),
        };
        let canali = if peso.is_some() { 4 } else { 3 };
        let (l, a) = (self.largo as i32, self.alto as i32);
        let mut medio = [0.0f32; 4];
        let mut n = 0.0;
        for (v, p) in self.v.iter().zip(&pieni) {
            if *p {
                for k in 0..4 {
                    medio[k] += v[k];
                }
                n += 1.0;
            }
        }
        for m in &mut medio {
            *m /= f32::max(n, 1.0);
        }
        for _ in 0..12 {
            let mut nuovi = Vec::new();
            for y in 0..a {
                for x in 0..l {
                    let i = (y * l + x) as usize;
                    if pieni[i] {
                        continue;
                    }
                    let mut s = [0.0; 4];
                    let mut w = 0.0;
                    for (dx, dy) in [
                        (1, 0),
                        (-1, 0),
                        (0, 1),
                        (0, -1),
                        (1, 1),
                        (-1, 1),
                        (1, -1),
                        (-1, -1),
                    ] {
                        let (xx, yy) = (x + dx, y + dy);
                        if xx < 0 || yy < 0 || xx >= l || yy >= a {
                            continue;
                        }
                        let j = (yy * l + xx) as usize;
                        if pieni[j] {
                            for k in 0..4 {
                                s[k] += self.v[j][k];
                            }
                            w += 1.0;
                        }
                    }
                    if w > 0.0 {
                        nuovi.push((i, s.map(|v| v / w)));
                    }
                }
            }
            if nuovi.is_empty() {
                break;
            }
            for (i, s) in nuovi {
                self.v[i][..canali].copy_from_slice(&s[..canali]);
                pieni[i] = true;
            }
        }
        for (v, p) in self.v.iter_mut().zip(&pieni) {
            if !p {
                v[..canali].copy_from_slice(&medio[..canali]);
            }
        }
    }

    /// Metà lato. I colori si pesano con la copertura.
    pub fn meta(&self, pesato: bool) -> Self {
        let mut o = Self::nuovo((self.largo / 2).max(1), (self.alto / 2).max(1));
        for y in 0..o.alto {
            for x in 0..o.largo {
                let mut s = [0.0; 4];
                let mut w = 0.0;
                for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let q = self.v[(y * 2 + j).min(self.alto - 1) * self.largo
                        + (x * 2 + i).min(self.largo - 1)];
                    let p = if pesato { q[3] + 0.004 } else { 1.0 };
                    for k in 0..if pesato { 3 } else { 4 } {
                        s[k] += q[k] * p;
                    }
                    if pesato {
                        s[3] += q[3] * 0.25;
                    }
                    w += p;
                }
                for v in s.iter_mut().take(if pesato { 3 } else { 4 }) {
                    *v /= w;
                }
                o.v[y * o.largo + x] = s;
            }
        }
        o
    }

    /// Tutti i livelli con la copertura vera (media): per chi la confronta con i puntini invece che con una soglia.
    pub fn livelli_veri(self, n: usize) -> Vec<Self> {
        let mut v = vec![self];
        for k in 1..n {
            let q = v[k - 1].meta(true);
            v.push(q);
        }
        v
    }

    /// Tutti i livelli fino a `n`. Con `soglia` la parte di punti che supera la prova resta quella del livello pieno:
    /// da lontano le foglie non spariscono. `riquadri` = quante immagini separate ci sono in (x, y).
    pub fn livelli(self, n: usize, soglia: Option<f32>, riquadri: (usize, usize)) -> Vec<Self> {
        let mut crudi = vec![self];
        for k in 1..n {
            let q = crudi[k - 1].meta(soglia.is_some());
            crudi.push(q);
        }
        let Some(s) = soglia else { return crudi };
        let voluta = crudi[0].copertura(s, riquadri);
        for q in crudi.iter_mut().skip(1) {
            q.regola(s, riquadri, &voluta);
        }
        crudi
    }

    fn nel_riquadro(&self, r: (usize, usize), k: usize) -> impl Iterator<Item = usize> + '_ {
        let (l, a) = ((self.largo / r.0).max(1), (self.alto / r.1).max(1));
        let (cx, cy) = (k % r.0, k / r.0);
        let largo = self.largo;
        (0..a)
            .flat_map(move |y| (0..l).map(move |x| (cy * a + y) * largo + cx * l + x))
            .filter(|i| *i < self.v.len())
    }

    fn copertura(&self, s: f32, r: (usize, usize)) -> Vec<f32> {
        (0..r.0 * r.1)
            .map(|k| {
                let (mut n, mut si) = (0.0, 0.0);
                for i in self.nel_riquadro(r, k) {
                    n += 1.0;
                    // un passaggio dolce conta anche i punti quasi pieni
                    si += ((self.v[i][3] - s) * 8.0 + 0.5).clamp(0.0, 1.0);
                }
                si / f32::max(n, 1.0)
            })
            .collect()
    }

    fn regola(&mut self, s: f32, r: (usize, usize), voluta: &[f32]) {
        for (k, v) in voluta.iter().enumerate() {
            let posti: Vec<usize> = self.nel_riquadro(r, k).collect();
            let conta = |scala: f32| {
                posti
                    .iter()
                    .map(|i| ((self.v[*i][3] * scala - s) * 8.0 + 0.5).clamp(0.0, 1.0))
                    .sum::<f32>()
                    / posti.len().max(1) as f32
            };
            let (mut lo, mut hi) = (0.5f32, 6.0f32);
            for _ in 0..18 {
                let m = (lo + hi) * 0.5;
                if conta(m) < *v { lo = m } else { hi = m }
            }
            for i in posti {
                self.v[i][3] = (self.v[i][3] * lo).min(1.0);
            }
        }
    }

    pub fn byte(&self, srgb: bool) -> Vec<u8> {
        let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let mut o = Vec::with_capacity(self.v.len() * 4);
        for p in &self.v {
            for c in &p[..3] {
                o.push(if srgb { b(a_srgb(*c)) } else { b(*c) });
            }
            o.push(b(p[3]));
        }
        o
    }

    /// Lettura bilineare con bordo fermo.
    pub fn leggi(&self, uv: Vec2) -> [f32; 4] {
        let x = (uv.x * self.largo as f32 - 0.5).clamp(0.0, (self.largo - 1) as f32);
        let y = (uv.y * self.alto as f32 - 0.5).clamp(0.0, (self.alto - 1) as f32);
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let q =
            |i: usize, j: usize| self.v[j.min(self.alto - 1) * self.largo + i.min(self.largo - 1)];
        let (a, b, c, d) = (q(i, j), q(i + 1, j), q(i, j + 1), q(i + 1, j + 1));
        std::array::from_fn(|k| {
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
        })
    }
}

pub fn a_srgb(x: f32) -> f32 {
    let x = x.max(0.0);
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Buio negli angoli, dalle profondità: ogni punto guarda i vicini che stanno più in alto.
pub fn incavi(t: &mut Tela, raggio: f32, forza: f32) {
    let z = t.z.clone();
    let (l, a) = (t.largo as i32, t.alto as i32);
    for y in 0..a {
        for x in 0..l {
            let i = (y * l + x) as usize;
            if !t.pieno(i) {
                continue;
            }
            let mut o = 0.0;
            for k in 0..16 {
                let ang = k as f32 * 2.399;
                let r = raggio * ((k as f32 + 0.5) / 16.0).sqrt();
                let (xx, yy) = (x + (ang.cos() * r) as i32, y + (ang.sin() * r) as i32);
                if xx < 0 || yy < 0 || xx >= l || yy >= a {
                    continue;
                }
                let d = z[(yy * l + xx) as usize] - z[i];
                if d > 0.0 && d.is_finite() {
                    o += (d * 3.0 / raggio).min(1.0);
                }
            }
            t.punti[i].ao *= 1.0 - forza * o / 16.0;
        }
    }
}
