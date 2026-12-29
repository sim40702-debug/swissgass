//! Attrezzi per costruire gli oggetti: scatole con gli spigoli smussati, torniti, tubi, lastre, facce della tavola.
//!
//! Gli oggetti stanno in metri, in piedi su y = 0, e guardano verso -z (come i veicoli con angolo 0).

use super::tavola::Faccia;
use crate::forma::{Forma, Pennello, triangola};
use crate::strato::Strato;
use glam::{Affine3A, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Come il materiale dell'arredo tratta una superficie (`uv1.y`, vedi `shaders/arredo.wesl`).
/// Sommando [`modo::TINTA`] il colore si moltiplica per quello dell'esemplare.
pub mod modo {
    /// Opaca, come dice lo strato.
    pub const NORMALE: f32 = 0.0;
    /// Vernice lucida su metallo o plastica.
    pub const VERNICE: f32 = 1.0;
    /// Metallo nudo spazzolato o zincato.
    pub const METALLO: f32 = 2.0;
    /// Metallo lucido e specchi.
    pub const SPECCHIO: f32 = 3.0;
    /// Pellicola riflettente dei segnali: uv = punto della tavola.
    pub const SEGNALE: f32 = 4.0;
    /// Schermi e cassonetti luminosi: uv = punto della tavola.
    pub const LUMINOSO: f32 = 5.0;
    /// Lente di semaforo: uv = -1..1, strato = quale luce.
    pub const LENTE: f32 = 6.0;
    /// Gomma e plastica nera.
    pub const GOMMA: f32 = 7.0;
    /// Vetro scuro che non lascia vedere dentro (treni, auto).
    pub const VETRO: f32 = 8.0;
    /// Stampa senza luce propria: uv = punto della tavola.
    pub const STAMPA: f32 = 9.0;
    pub const TINTA: f32 = 0.5;
}

/// Pennello di vernice liscia di un colore sRGB.
pub fn vernice(colore: u32) -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(colore)
        .con(modo::VERNICE)
}
/// Vernice del colore dell'esemplare.
pub fn vernice_varia() -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(0xffffff)
        .con(modo::VERNICE + modo::TINTA)
}
pub fn opaco(colore: u32) -> Pennello {
    Pennello::nuovo(Strato::Bianco).colore(colore)
}
pub fn gomma(colore: u32) -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(colore)
        .con(modo::GOMMA)
}
pub fn zinco() -> Pennello {
    Pennello::nuovo(Strato::Metallo)
        .colore(0xa9adb0)
        .con(modo::METALLO)
}
pub fn acciaio() -> Pennello {
    Pennello::nuovo(Strato::Metallo)
        .colore(0xc4c7ca)
        .con(modo::METALLO)
}
pub fn cromo() -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(0xdfe2e4)
        .con(modo::SPECCHIO)
}
pub fn vetro_scuro() -> Pennello {
    Pennello::nuovo(Strato::Bianco)
        .colore(0x1b2126)
        .con(modo::VETRO)
}
pub fn di(strato: Strato) -> Pennello {
    Pennello::nuovo(strato)
}

/// Il banco di lavoro: una forma e la trasformazione con cui si posano i pezzi.
pub struct Banco {
    pub f: Forma,
    m: Affine3A,
    /// Vicino a terra la luce arriva meno: oscura i vertici bassi (quota del suolo).
    pub terra: Option<f32>,
    /// Quanto cielo arriva a questi pezzi (1 = aperto): sotto una tettoia la mappa della luce non lo sa.
    pub cielo: f32,
    /// Niente smussi: dal livello medio in poi non si vedono e costano il quadruplo.
    pub spigoli_vivi: bool,
    /// Versione per la distanza: chi costruisce salta i particolari.
    pub semplice: bool,
}

impl Default for Banco {
    fn default() -> Self {
        Self::nuovo()
    }
}

impl Banco {
    pub fn nuovo() -> Self {
        Self {
            f: Forma::default(),
            m: Affine3A::IDENTITY,
            terra: Some(0.0),
            semplice: false,
            spigoli_vivi: false,
            cielo: 1.0,
        }
    }
    /// Banco per geometrie grandi già in coordinate del tassello.
    pub fn grande() -> Self {
        Self {
            f: Forma::default(),
            m: Affine3A::IDENTITY,
            terra: None,
            semplice: false,
            spigoli_vivi: false,
            cielo: 1.0,
        }
    }

    /// Posa dei pezzi spostati e girati (angolo attorno a y, 0 = verso -z).
    pub fn posa(&mut self, dove: Vec3, angolo: f32, f: impl FnOnce(&mut Self)) {
        self.con(
            Affine3A::from_rotation_translation(Quat::from_rotation_y(angolo), dove),
            f,
        );
    }
    pub fn con(&mut self, t: Affine3A, f: impl FnOnce(&mut Self)) {
        let prima = self.m;
        self.m = prima * t;
        f(self);
        self.m = prima;
    }

    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, pen: &Pennello, ao: f32) -> u32 {
        let q = self.m.transform_point3(p);
        let n = self.m.transform_vector3(n).normalize_or(Vec3::Y);
        let mut ao = ao * self.cielo;
        if let Some(t) = self.terra {
            let h = ((q.y - t) / 0.3).clamp(0.0, 1.0);
            ao *= 0.5 + 0.5 * h * (2.0 - h);
        }
        self.f.vertice(q, n, uv, pen, ao)
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.f.triangolo(a, b, c);
    }

    /// Quadrilatero (antiorario visto da davanti), uv in metri.
    pub fn quadro(&mut self, p: [Vec3; 4], pen: &Pennello) {
        self.quadro_ao(p, pen, [1.0; 4]);
    }
    pub fn quadro_ao(&mut self, p: [Vec3; 4], pen: &Pennello, ao: [f32; 4]) {
        let Some(n) = (p[2] - p[0]).cross(p[3] - p[1]).try_normalize() else {
            return;
        };
        let u = (p[1] - p[0])
            .try_normalize()
            .or_else(|| (p[2] - p[3]).try_normalize())
            .unwrap_or(Vec3::X);
        let w = n.cross(u);
        let i: Vec<u32> = (0..4)
            .map(|k| {
                let d = p[k] - p[0];
                self.v(p[k], n, Vec2::new(d.dot(u), -d.dot(w)), pen, ao[k])
            })
            .collect();
        self.tri(i[0], i[1], i[2]);
        self.tri(i[0], i[2], i[3]);
    }
    /// Telo, vetro, lamiera sottile: una faccia sola, il materiale la mostra dalle due parti.
    pub fn foglio(&mut self, p: [Vec3; 4], pen: &Pennello) {
        self.quadro(p, pen);
    }

    /// Scatola da `a` a `b` con gli spigoli smussati di `s` metri (0 = vivi).
    pub fn cassa(&mut self, a: Vec3, b: Vec3, s: f32, pen: &Pennello) {
        let (a, b) = (a.min(b), a.max(b));
        let c = (a + b) / 2.0;
        let m = (b - a) / 2.0;
        let s = if self.spigoli_vivi {
            0.0
        } else {
            s.min(m.min_element() * 0.95).max(0.0)
        };
        // per ogni angolo tre vertici, uno per faccia
        let mut ind = [[0u32; 3]; 8];
        for (k, i) in ind.iter_mut().enumerate() {
            let g = Vec3::new(
                if k & 1 == 0 { -1.0 } else { 1.0 },
                if k & 2 == 0 { -1.0 } else { 1.0 },
                if k & 4 == 0 { -1.0 } else { 1.0 },
            );
            let p = |asse: usize| {
                let mut d = m - Vec3::splat(s);
                d[asse] = m[asse];
                c + d * g
            };
            for (asse, q) in i.iter_mut().enumerate() {
                let pos = p(asse);
                let mut n = Vec3::ZERO;
                n[asse] = g[asse];
                let l = pos - a;
                let uv = match asse {
                    0 => Vec2::new(l.z, -l.y),
                    1 => Vec2::new(l.x, l.z),
                    _ => Vec2::new(l.x, -l.y),
                };
                *q = self.v(pos, n, uv, pen, 1.0);
            }
        }
        let mut faccia = |i: [u32; 4], fuori: Vec3| {
            let q = i.map(|k| Vec3::from(self.f.posizioni[k as usize]));
            let n = self.m.transform_vector3(fuori);
            if (q[2] - q[0]).cross(q[3] - q[1]).dot(n) > 0.0 {
                self.f
                    .indici
                    .extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            } else {
                self.f
                    .indici
                    .extend_from_slice(&[i[0], i[2], i[1], i[0], i[3], i[2]]);
            }
        };
        for asse in 0..3 {
            let (u, w) = (1 << ((asse + 1) % 3), 1 << ((asse + 2) % 3));
            for lato in [0usize, 1] {
                let k = lato << asse;
                let mut n = Vec3::ZERO;
                n[asse] = lato as f32 * 2.0 - 1.0;
                faccia(
                    [
                        ind[k][asse],
                        ind[k | u][asse],
                        ind[k | u | w][asse],
                        ind[k | w][asse],
                    ],
                    n,
                );
            }
        }
        if s > 0.0 {
            // dodici strisce sugli spigoli
            for asse in 0..3 {
                let (u, w) = ((asse + 1) % 3, (asse + 2) % 3);
                for q in 0..4usize {
                    let k = ((q & 1) << u) | ((q >> 1) << w);
                    let j = k | (1 << asse);
                    let mut n = Vec3::ZERO;
                    n[u] = (q & 1) as f32 * 2.0 - 1.0;
                    n[w] = (q >> 1) as f32 * 2.0 - 1.0;
                    faccia([ind[k][u], ind[j][u], ind[j][w], ind[k][w]], n);
                }
            }
            for (k, i) in ind.iter().enumerate() {
                let g = Vec3::new(
                    (k & 1) as f32 - 0.5,
                    ((k >> 1) & 1) as f32 - 0.5,
                    (k >> 2) as f32 - 0.5,
                );
                let q = i.map(|k| Vec3::from(self.f.posizioni[k as usize]));
                let n = self.m.transform_vector3(g);
                if (q[1] - q[0]).cross(q[2] - q[0]).dot(n) > 0.0 {
                    self.f.triangolo(i[0], i[1], i[2]);
                } else {
                    self.f.triangolo(i[0], i[2], i[1]);
                }
            }
        }
    }

    /// Scatola data da centro e misure.
    pub fn blocco(&mut self, c: Vec3, misure: Vec3, s: f32, pen: &Pennello) {
        self.cassa(c - misure / 2.0, c + misure / 2.0, s, pen);
    }

    /// Sbarra a sezione rettangolare da `a` a `b` (larga e alta).
    pub fn sbarra(&mut self, a: Vec3, b: Vec3, larga: f32, alta: f32, pen: &Pennello) {
        let d = b - a;
        let Some(z) = d.try_normalize() else { return };
        let x = Vec3::Y.cross(z).try_normalize().unwrap_or(Vec3::X);
        let y = z.cross(x);
        let m = Affine3A::from_mat3_translation(glam::Mat3::from_cols(x, y, z), a);
        let l = d.length();
        self.con(m, |q| {
            q.cassa(
                Vec3::new(-larga / 2.0, -alta / 2.0, 0.0),
                Vec3::new(larga / 2.0, alta / 2.0, l),
                0.0,
                pen,
            )
        });
    }

    /// Solido di rotazione attorno a un asse verticale per `c`: profilo (raggio, quota) dal basso in alto, con il fuori a
    /// destra di chi sale. Gli spigoli oltre 35 gradi restano vivi.
    pub fn tornio(&mut self, c: Vec3, profilo: &[[f32; 2]], lati: usize, pen: &Pennello) {
        let n = profilo.len();
        if n < 2 {
            return;
        }
        let p: Vec<Vec2> = profilo.iter().map(|q| Vec2::from(*q)).collect();
        let normale = |i: usize| {
            let d = (p[i + 1] - p[i]).normalize_or(Vec2::Y);
            Vec2::new(d.y, -d.x)
        };
        let mut lungo = 0.0;
        for i in 0..n - 1 {
            let l = p[i].distance(p[i + 1]);
            if l < 1e-6 {
                continue;
            }
            let mio = normale(i);
            let liscia = |j: usize| {
                let altra = normale(j);
                if altra.dot(mio) > 0.82 {
                    (altra + mio).normalize_or(mio)
                } else {
                    mio
                }
            };
            let na = if i > 0 && p[i - 1].distance(p[i]) > 1e-6 {
                liscia(i - 1)
            } else {
                mio
            };
            let nb = if i + 2 < n && p[i + 2].distance(p[i + 1]) > 1e-6 {
                liscia(i + 1)
            } else {
                mio
            };
            let base = self.f.posizioni.len() as u32;
            for k in 0..=lati {
                let a = k as f32 / lati as f32 * TAU;
                let (s, co) = a.sin_cos();
                for (q, m, l) in [(p[i], na, lungo), (p[i + 1], nb, lungo + l)] {
                    let r = p[i].x.max(p[i + 1].x);
                    self.v(
                        c + Vec3::new(co * q.x, q.y, s * q.x),
                        Vec3::new(co * m.x, m.y, s * m.x),
                        Vec2::new(a * r, -l),
                        pen,
                        1.0,
                    );
                }
            }
            for k in 0..lati as u32 {
                let (a, b) = (base + k * 2, base + k * 2 + 2);
                if p[i].x > 1e-5 {
                    self.tri(a, b + 1, b);
                }
                if p[i + 1].x > 1e-5 {
                    self.tri(a, a + 1, b + 1);
                }
            }
            lungo += l;
        }
    }

    /// Cilindro da `a` a `b` con i coperchi.
    pub fn asta(&mut self, a: Vec3, b: Vec3, r: f32, lati: usize, pen: &Pennello) {
        self.curva(&[a, b], r, lati, pen);
    }

    /// Tubo lungo una spezzata, liscio, con i coperchi.
    pub fn curva(&mut self, punti: &[Vec3], r: f32, lati: usize, pen: &Pennello) {
        self.serpe(punti, &|_| r, lati, pen);
    }

    /// Tubo con il raggio che cambia (0-1 lungo i punti).
    pub fn serpe(
        &mut self,
        punti: &[Vec3],
        raggio: &dyn Fn(f32) -> f32,
        lati: usize,
        pen: &Pennello,
    ) {
        let n = punti.len();
        if n < 2 {
            return;
        }
        let mut lato = (punti[1] - punti[0])
            .normalize_or(Vec3::Y)
            .any_orthonormal_vector();
        let base = self.f.posizioni.len() as u32;
        let mut lunga = 0.0;
        let mut capi = Vec::new();
        for (i, p) in punti.iter().enumerate() {
            let prima = (*p - punti[i.saturating_sub(1)]).normalize_or_zero();
            let dopo = (punti[(i + 1).min(n - 1)] - *p).normalize_or_zero();
            let t = (prima + dopo).normalize_or(Vec3::Y);
            lato = (lato - t * lato.dot(t)).normalize_or(t.any_orthonormal_vector());
            let altro = t.cross(lato);
            // nelle pieghe il tubo resta largo uguale
            let piega = (1.0 / t.dot(if i == 0 { dopo } else { prima }).max(0.6)).min(1.5);
            if i > 0 {
                lunga += p.distance(punti[i - 1]);
            }
            let r = raggio(i as f32 / (n - 1) as f32);
            for k in 0..=lati {
                let (s, c) = (k as f32 / lati as f32 * TAU).sin_cos();
                let d = lato * c + altro * s;
                self.v(
                    *p + d * r * piega,
                    d,
                    Vec2::new(k as f32 / lati as f32 * TAU * r, lunga),
                    pen,
                    1.0,
                );
            }
            if i == 0 || i == n - 1 {
                capi.push((*p, if i == 0 { -t } else { t }, lato, altro, r));
            }
        }
        let g = lati as u32 + 1;
        for i in 0..n as u32 - 1 {
            for k in 0..lati as u32 {
                let (a, b) = (base + i * g + k, base + i * g + k + 1);
                self.tri(a, b, b + g);
                self.tri(a, b + g, a + g);
            }
        }
        for (i, (p, t, x, y, r)) in capi.into_iter().enumerate() {
            if r < 1e-4 {
                continue;
            }
            let c = self.v(p, t, Vec2::ZERO, pen, 1.0);
            let i0 = c + 1;
            for k in 0..lati {
                let (s, co) = (k as f32 / lati as f32 * TAU).sin_cos();
                self.v(p + (x * co + y * s) * r, t, Vec2::new(co, s) * r, pen, 1.0);
            }
            for k in 0..lati as u32 {
                let (a, b) = (i0 + k, i0 + (k + 1) % lati as u32);
                if i == 0 {
                    self.tri(c, b, a)
                } else {
                    self.tri(c, a, b)
                }
            }
        }
    }

    /// Lastra: contorno nel piano (x, y) tra z0 (davanti) e z1 (dietro), con il bordo liscio dove l'angolo è dolce.
    pub fn lastra(&mut self, contorno: &[Vec2], z0: f32, z1: f32, pen: &Pennello) {
        let n = contorno.len();
        let (z0, z1) = (z0.min(z1), z0.max(z1));
        for (z, davanti) in [(z0, true), (z1, false)] {
            let nor = Vec3::new(0.0, 0.0, if davanti { -1.0 } else { 1.0 });
            let i: Vec<u32> = contorno
                .iter()
                .map(|p| self.v(p.extend(z), nor, Vec2::new(p.x, -p.y), pen, 1.0))
                .collect();
            for t in triangola(contorno) {
                let q = t.map(|k| contorno[k]);
                // antiorario in (x, y) = si vede da +z
                let anti = (q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0;
                if anti != davanti {
                    self.tri(i[t[0]], i[t[1]], i[t[2]]);
                } else {
                    self.tri(i[t[0]], i[t[2]], i[t[1]]);
                }
            }
        }
        let verso = crate::forma::area(contorno).signum();
        let nor = |k: usize| {
            let d = (contorno[(k + 1) % n] - contorno[k]).normalize_or(Vec2::X);
            Vec2::new(d.y, -d.x) * verso
        };
        for k in 0..n {
            let mio = nor(k);
            let liscia = |j: usize| {
                let a = nor(j);
                if a.dot(mio) > 0.8 {
                    (a + mio).normalize_or(mio)
                } else {
                    mio
                }
            };
            let (na, nb) = (liscia((k + n - 1) % n), liscia((k + 1) % n));
            let (a, b) = (contorno[k], contorno[(k + 1) % n]);
            let l = a.distance(b);
            let i = [
                self.v(a.extend(z0), na.extend(0.0), Vec2::new(0.0, 0.0), pen, 1.0),
                self.v(b.extend(z0), nb.extend(0.0), Vec2::new(l, 0.0), pen, 1.0),
                self.v(
                    b.extend(z1),
                    nb.extend(0.0),
                    Vec2::new(l, z1 - z0),
                    pen,
                    1.0,
                ),
                self.v(
                    a.extend(z1),
                    na.extend(0.0),
                    Vec2::new(0.0, z1 - z0),
                    pen,
                    1.0,
                ),
            ];
            if verso < 0.0 {
                self.tri(i[0], i[2], i[1]);
                self.tri(i[0], i[3], i[2]);
            } else {
                self.tri(i[0], i[1], i[2]);
                self.tri(i[0], i[2], i[3]);
            }
        }
    }

    /// Palla (o uovo) con semiassi `r`; `da`-`a` = parte in altezza (-1..1).
    pub fn sfera(&mut self, c: Vec3, r: Vec3, lati: usize, anelli: usize, pen: &Pennello) {
        let base = self.f.posizioni.len() as u32;
        for j in 0..=anelli {
            let (sf, cf) = ((j as f32 / anelli as f32 - 0.5) * std::f32::consts::PI).sin_cos();
            for k in 0..=lati {
                let (s, co) = (k as f32 / lati as f32 * TAU).sin_cos();
                let d = Vec3::new(co * cf, sf, s * cf);
                self.v(
                    c + d * r,
                    d / r,
                    Vec2::new(k as f32 / lati as f32 * TAU * r.x, sf * r.y),
                    pen,
                    1.0,
                );
            }
        }
        let g = lati as u32 + 1;
        for j in 0..anelli as u32 {
            for k in 0..lati as u32 {
                let (a, b) = (base + j * g + k, base + j * g + k + 1);
                if j > 0 {
                    self.tri(a, b + g, b);
                }
                if j + 1 < anelli as u32 {
                    self.tri(a, a + g, b + g);
                }
            }
        }
    }

    /// Disco piatto con normale `n`.
    pub fn disco(&mut self, c: Vec3, n: Vec3, r: f32, lati: usize, pen: &Pennello) {
        let x = if n.y.abs() > 0.9 {
            Vec3::X
        } else {
            Vec3::Y.cross(n).normalize_or(Vec3::X)
        };
        let y = n.cross(x);
        let m = self.v(c, n, Vec2::ZERO, pen, 1.0);
        for k in 0..lati {
            let (s, co) = (k as f32 / lati as f32 * TAU).sin_cos();
            self.v(c + (x * co + y * s) * r, n, Vec2::new(co, s) * r, pen, 1.0);
        }
        for k in 0..lati as u32 {
            self.tri(m, m + 1 + k, m + 1 + (k + 1) % lati as u32);
        }
    }

    /// Figura della tavola su un quadrilatero: basso a sinistra, basso a destra, alto a destra, alto a sinistra di chi guarda.
    pub fn figura(&mut self, p: [Vec3; 4], faccia: Faccia, modo: f32) {
        self.ritaglio(p, faccia, [0.0, 0.0, 1.0, 1.0], modo, [1.0; 3]);
    }
    /// Una parte della figura (0-1, dall'alto a sinistra), con una tinta.
    pub fn ritaglio(
        &mut self,
        p: [Vec3; 4],
        faccia: Faccia,
        parte: [f32; 4],
        modo: f32,
        tinta: [f32; 3],
    ) {
        let [u0, v0, u1, v1] = faccia.uv();
        let u = |t: f32| u0 + (u1 - u0) * t;
        let w = |t: f32| v0 + (v1 - v0) * t;
        let uv = [
            Vec2::new(u(parte[0]), w(parte[3])),
            Vec2::new(u(parte[2]), w(parte[3])),
            Vec2::new(u(parte[2]), w(parte[1])),
            Vec2::new(u(parte[0]), w(parte[1])),
        ];
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Z);
        let pen = Pennello::nuovo(Strato::Bianco).tinto(tinta).con(modo);
        let i: Vec<u32> = (0..4).map(|k| self.v(p[k], n, uv[k], &pen, 1.0)).collect();
        self.tri(i[0], i[1], i[2]);
        self.tri(i[0], i[2], i[3]);
    }
    /// Un rettangolo della tavola in punti (x0, y0, x1, y1) su un quadrilatero, come [`Self::figura`].
    pub fn punti(&mut self, p: [Vec3; 4], r: [f32; 4], modo: f32) {
        let k = 1.0 / super::tavola::LATO as f32;
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Z);
        let pen = Pennello::nuovo(Strato::Bianco).con(modo);
        let uv = [[r[0], r[3]], [r[2], r[3]], [r[2], r[1]], [r[0], r[1]]];
        let i: Vec<u32> = (0..4)
            .map(|j| self.v(p[j], n, Vec2::from(uv[j]) * k, &pen, 1.0))
            .collect();
        self.tri(i[0], i[1], i[2]);
        self.tri(i[0], i[2], i[3]);
    }
    /// Figura in piedi che guarda -z: centro (x, z), quote e larghezza.
    pub fn manifesto(
        &mut self,
        x: f32,
        y: [f32; 2],
        larga: f32,
        z: f32,
        faccia: Faccia,
        modo: f32,
    ) {
        let m = larga / 2.0;
        self.figura(
            [
                Vec3::new(x + m, y[0], z),
                Vec3::new(x - m, y[0], z),
                Vec3::new(x - m, y[1], z),
                Vec3::new(x + m, y[1], z),
            ],
            faccia,
            modo,
        );
    }
    /// Figura ritagliata nella sagoma `contorno` (x, y), che guarda -z. Il rettangolo della figura è `[x0, y0, x1, y1]`.
    pub fn sagoma(&mut self, contorno: &[Vec2], z: f32, faccia: Faccia, rett: [f32; 4], modo: f32) {
        let [u0, v0, u1, v1] = faccia.uv();
        let pen = Pennello::nuovo(Strato::Bianco).con(modo);
        let i: Vec<u32> = contorno
            .iter()
            .map(|p| {
                let s = (rett[2] - p.x) / (rett[2] - rett[0]);
                let t = (rett[3] - p.y) / (rett[3] - rett[1]);
                self.v(
                    p.extend(z),
                    Vec3::NEG_Z,
                    Vec2::new(u0 + (u1 - u0) * s, v0 + (v1 - v0) * t),
                    &pen,
                    1.0,
                )
            })
            .collect();
        for t in triangola(contorno) {
            let q = t.map(|k| contorno[k]);
            if (q[1] - q[0]).perp_dot(q[2] - q[0]) < 0.0 {
                self.tri(i[t[0]], i[t[1]], i[t[2]]);
            } else {
                self.tri(i[t[0]], i[t[2]], i[t[1]]);
            }
        }
    }

    /// Superficie tirata tra sezioni aperte con lo stesso numero di punti; il fuori sta dove dice `fuori(punto)`.
    pub fn pelle(&mut self, sezioni: &[Vec<Vec3>], pen: &Pennello, spigolo: f32) {
        let (r, c) = (sezioni.len(), sezioni.first().map_or(0, Vec::len));
        if r < 2 || c < 2 {
            return;
        }
        let q = |i: usize, j: usize| sezioni[i][j];
        let n_faccia = |i: usize, j: usize| {
            (q(i + 1, j + 1) - q(i, j))
                .cross(q(i, j + 1) - q(i + 1, j))
                .normalize_or_zero()
        };
        for i in 0..r - 1 {
            for j in 0..c - 1 {
                let mio = n_faccia(i, j);
                if mio == Vec3::ZERO {
                    continue;
                }
                let nor = |vi: usize, vj: usize| {
                    let mut s = Vec3::ZERO;
                    for a in vi.saturating_sub(1)..=vi.min(r - 2) {
                        for b in vj.saturating_sub(1)..=vj.min(c - 2) {
                            let k = n_faccia(a, b);
                            if k.dot(mio) > spigolo {
                                s += k;
                            }
                        }
                    }
                    s.normalize_or(mio)
                };
                let k = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let o = q(i, j);
                let (du, dw) = (
                    (q(i + 1, j) - o).normalize_or_zero(),
                    (q(i, j + 1) - o).normalize_or_zero(),
                );
                let id: Vec<u32> = k
                    .iter()
                    .map(|(a, b)| {
                        let p = q(*a, *b);
                        self.v(p, nor(*a, *b), Vec2::new(p.dot(du), p.dot(dw)), pen, 1.0)
                    })
                    .collect();
                self.tri(id[0], id[1], id[2]);
                self.tri(id[0], id[2], id[3]);
            }
        }
    }
}

/// Poligono regolare nel piano (x, y).
pub fn regolare(lati: usize, raggio: f32, gira: f32, centro: Vec2) -> Vec<Vec2> {
    (0..lati)
        .map(|k| {
            let a = k as f32 / lati as f32 * TAU + gira;
            centro + Vec2::new(a.cos(), a.sin()) * raggio
        })
        .collect()
}

/// Rettangolo con gli angoli tondi nel piano (x, y).
pub fn tondo(a: Vec2, b: Vec2, r: f32, passi: usize) -> Vec<Vec2> {
    let mut v = Vec::new();
    for (c, k) in [
        (Vec2::new(b.x - r, b.y - r), 0.0),
        (Vec2::new(a.x + r, b.y - r), 1.0),
        (Vec2::new(a.x + r, a.y + r), 2.0),
        (Vec2::new(b.x - r, a.y + r), 3.0),
    ] {
        for i in 0..=passi {
            let w = (k + i as f32 / passi as f32) * std::f32::consts::FRAC_PI_2;
            v.push(c + Vec2::new(w.cos(), w.sin()) * r);
        }
    }
    v
}

#[cfg(test)]
mod prove {
    use super::*;

    /// Tutte le facce guardano fuori (normale del vertice d'accordo con il verso del triangolo).
    pub fn versi(f: &Forma) {
        f.controlla().unwrap();
        for t in f.indici.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
            let n = (b - a).cross(c - a);
            if n.length() < 1e-9 {
                continue;
            }
            let m = [t[0], t[1], t[2]]
                .map(|i| Vec3::from(f.normali[i as usize]))
                .iter()
                .sum::<Vec3>();
            assert!(
                n.dot(m) > 0.0,
                "faccia al contrario: {a} {b} {c} normale {m}"
            );
        }
    }
    fn volume(f: &Forma) -> f32 {
        f.indici
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    #[test]
    fn solidi_chiusi_e_dritti() {
        let p = opaco(0x808080);
        let mut b = Banco::nuovo();
        b.posa(Vec3::new(1.0, 0.0, 2.0), 0.7, |b| {
            b.cassa(Vec3::ZERO, Vec3::new(1.0, 2.0, 0.5), 0.05, &p)
        });
        versi(&b.f);
        assert!((volume(&b.f) - 1.0).abs() < 0.03, "{}", volume(&b.f));
        let mut b = Banco::nuovo();
        b.tornio(
            Vec3::X,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0]],
            32,
            &p,
        );
        versi(&b.f);
        assert!((volume(&b.f) - 0.785).abs() < 0.01);
        let mut b = Banco::nuovo();
        b.asta(Vec3::ZERO, Vec3::new(0.0, 1.0, 1.0), 0.1, 24, &p);
        versi(&b.f);
        assert!(volume(&b.f) > 0.0);
        let mut b = Banco::nuovo();
        b.lastra(
            &tondo(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 1.0), 0.2, 4),
            0.0,
            0.1,
            &p,
        );
        versi(&b.f);
        assert!((volume(&b.f) - 0.1966).abs() < 0.002, "{}", volume(&b.f));
        let mut b = Banco::nuovo();
        b.sfera(Vec3::Y, Vec3::splat(1.0), 24, 12, &p);
        b.disco(Vec3::Y * 3.0, Vec3::Y, 1.0, 12, &p);
        b.manifesto(0.0, [0.0, 1.0], 1.0, 0.0, Faccia::Stop, modo::SEGNALE);
        b.sagoma(
            &regolare(8, 0.5, 0.3, Vec2::ZERO),
            0.0,
            Faccia::Stop,
            [-0.5, -0.5, 0.5, 0.5],
            modo::SEGNALE,
        );
        versi(&b.f);
        let k = b.f.normali.len() - 1;
        assert!(b.f.normali[k][2] < -0.99);
    }
}
