//! La stazione di Locarno, dai dati veri di `Regione::stazione`: edificio, tettoie, binari, linea di contatto, chiosco,
//! ingresso della Ferrovia Locarno-Domodossola, posteggio. Misure e proporzioni vengono da `stazione_disegno.js`
//! (fotografie, foto aerea a 10 cm, altezze di swissSURFACE3D); i nomi delle ferrovie sono inventati.

use super::mezzi::porta_tinta;
use super::officina::*;
use super::posti::AUTO;
use super::tavola::Faccia;
use super::{Modello, Oggetto, verso};
use crate::caso::Caso;
use crate::forma::{Forma, Pennello};
use crate::lampioni::{Lampione, acceso};
use crate::rete::Rete;
use crate::strato::Strato;
use glam::{Affine3A, DVec2, DVec3, Quat, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Binario, Stazione};
use std::f32::consts::{PI, TAU};

/// Una geometria unica, già nelle coordinate del tassello, con le distanze tra cui si vede.
pub struct Opera {
    pub solido: Forma,
    pub vetro: Forma,
    pub min: Vec3,
    pub max: Vec3,
    /// Si vede tra queste distanze (m) dalla sua scatola.
    pub da: f32,
    pub a: f32,
    pub ombra: bool,
}

impl Opera {
    pub fn nuova(b: Banco, g: Banco, da: f32, a: f32, ombra: bool) -> Option<Self> {
        let (solido, vetro) = (b.f, g.f);
        if solido.vuota() && vetro.vuota() {
            return None;
        }
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in solido.posizioni.iter().chain(&vetro.posizioni) {
            min = min.min(Vec3::from(*p));
            max = max.max(Vec3::from(*p));
        }
        Some(Self {
            solido,
            vetro,
            min,
            max,
            da,
            a,
            ombra,
        })
    }
}

#[derive(Default)]
pub struct Costruita {
    pub opere: Vec<Opera>,
    pub oggetti: Vec<Oggetto>,
    pub lampade: Vec<Lampione>,
}

/// Il tassello che si prende tutta la stazione.
pub fn tassello(s: &Stazione) -> Option<IdTassello> {
    s.aiuola
        .first()
        .map(|_| IdTassello::che_contiene(s.aiuola[0], s.aiuola[1]))
}

const EDIFICIO: [f64; 5] = [1235.94, -330.8, 0.99886, 0.0478, 204.82];
const FERRO: u32 = 0x26282b;

/// Punto e direzione a `s` metri dall'inizio di un binario.
pub fn sul_binario(b: &Binario, d: &[f64], s: f64) -> (DVec3, DVec2) {
    let i = d.partition_point(|q| *q <= s).clamp(1, d.len() - 1);
    let (a, c) = (DVec3::from(b.punti[i - 1]), DVec3::from(b.punti[i]));
    let l = (d[i] - d[i - 1]).max(1e-6);
    (
        a.lerp(c, (s - d[i - 1]) / l),
        DVec2::new(c.x - a.x, c.z - a.z) / l,
    )
}
pub fn progressive(b: &Binario) -> Vec<f64> {
    let mut d = vec![0.0];
    for w in b.punti.windows(2) {
        d.push(d[d.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]));
    }
    d
}
fn da_x(b: &Binario, d: &[f64], x: f64) -> f64 {
    for i in 1..b.punti.len() {
        if b.punti[i][0] >= x {
            let (p, q) = (b.punti[i - 1][0], b.punti[i][0]);
            return d[i - 1] + (d[i] - d[i - 1]) * ((x - p) / (q - p).max(1e-6)).max(0.0);
        }
    }
    d[d.len() - 1]
}

impl Banco {
    /// Quadrilatero girato in modo che si veda da `fuori`.
    pub fn verso(&mut self, p: [Vec3; 4], fuori: Vec3, pen: &Pennello) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        if n.dot(fuori) >= 0.0 {
            self.quadro(p, pen)
        } else {
            self.quadro([p[1], p[0], p[3], p[2]], pen)
        }
    }
    pub fn figura_verso(&mut self, basso: [Vec3; 2], alto: f32, faccia: Faccia, modo: f32) {
        // da sinistra a destra di chi guarda
        let su = Vec3::Y * alto;
        self.figura(
            [basso[0], basso[1], basso[1] + su, basso[0] + su],
            faccia,
            modo,
        );
    }
    /// Prisma verticale su un contorno (x, z).
    pub fn prisma(
        &mut self,
        c: &[Vec2],
        y0: f32,
        y1: f32,
        fianco: &Pennello,
        sopra: Option<&Pennello>,
        sotto: Option<&Pennello>,
    ) {
        let n = c.len();
        let segno = crate::forma::area(c).signum();
        for i in 0..n {
            let (a, b) = (c[i], c[(i + 1) % n]);
            let d = b - a;
            let l = d.length();
            if l < 1e-4 {
                continue;
            }
            // fuori = a destra se il contorno è positivo in (x, z)
            let f = Vec2::new(d.y, -d.x) / l * segno;
            let p = [
                Vec3::new(a.x, y0, a.y),
                Vec3::new(b.x, y0, b.y),
                Vec3::new(b.x, y1, b.y),
                Vec3::new(a.x, y1, a.y),
            ];
            self.verso(p, Vec3::new(f.x, 0.0, f.y), fianco);
        }
        for (y, su, pen) in [(y1, true, sopra), (y0, false, sotto)] {
            let Some(pen) = pen else { continue };
            let nor = if su { Vec3::Y } else { Vec3::NEG_Y };
            let i: Vec<u32> = c
                .iter()
                .map(|p| {
                    self.v(
                        Vec3::new(p.x, y, p.y),
                        nor,
                        *p,
                        pen,
                        if su { 1.0 } else { 0.75 },
                    )
                })
                .collect();
            for t in crate::forma::triangola(c) {
                if su {
                    self.tri(i[t[0]], i[t[1]], i[t[2]])
                } else {
                    self.tri(i[t[0]], i[t[2]], i[t[1]])
                }
            }
        }
    }
}

/// Un vano in una parete: da s0 a s1 lungo la parete, da h0 a h1 sopra la base.
#[derive(Clone, Copy)]
struct Vano {
    s: [f32; 2],
    h: [f32; 2],
    arco: bool,
    ghiera: f32,
    prof: f32,
    /// Finestra cieca o serranda di questo colore; `None` = vetro.
    fondo: Option<u32>,
    intero: bool,
}
const VANO: Vano = Vano {
    s: [0.0; 2],
    h: [0.0; 2],
    arco: false,
    ghiera: 0.0,
    prof: 0.28,
    fondo: None,
    intero: false,
};

/// Una parete con i vani tagliati, spallette, infissi. `o` = origine a terra, `d` = lungo, `f` = fuori.
struct Parete {
    o: Vec3,
    d: Vec3,
    f: Vec3,
    lungo: f32,
    alto: f32,
}

impl Parete {
    fn p(&self, s: f32, h: f32, fuori: f32) -> Vec3 {
        self.o + self.d * s + Vec3::Y * h + self.f * fuori
    }
    fn disegna(&self, b: &mut Banco, vani: &[Vano], fasce: &[(f32, Pennello)]) {
        let mut us = vec![0.0, self.lungo];
        let mut hs = vec![0.0, self.alto];
        for v in vani {
            us.extend(v.s);
            hs.extend(v.h);
        }
        hs.extend(fasce.iter().map(|f| f.0));
        let ordina = |mut l: Vec<f32>, m: f32| {
            l.iter_mut().for_each(|v| *v = v.clamp(0.0, m));
            l.sort_by(f32::total_cmp);
            l.dedup_by(|a, b| (*a - *b).abs() < 0.001);
            l
        };
        let (us, hs) = (ordina(us, self.lungo), ordina(hs, self.alto));
        for u in us.windows(2) {
            for h in hs.windows(2) {
                let (mu, mh) = ((u[0] + u[1]) / 2.0, (h[0] + h[1]) / 2.0);
                if vani
                    .iter()
                    .any(|v| mu > v.s[0] && mu < v.s[1] && mh > v.h[0] && mh < v.h[1])
                {
                    continue;
                }
                let pen = fasce
                    .iter()
                    .find(|f| mh < f.0)
                    .map_or(&fasce[fasce.len() - 1].1, |f| &f.1);
                b.verso(
                    [
                        self.p(u[0], h[0], 0.0),
                        self.p(u[1], h[0], 0.0),
                        self.p(u[1], h[1], 0.0),
                        self.p(u[0], h[1], 0.0),
                    ],
                    self.f,
                    pen,
                );
            }
        }
        let muro = |h: f32| {
            fasce
                .iter()
                .find(|f| h < f.0)
                .map_or(fasce[fasce.len() - 1].1, |f| f.1)
        };
        let ombra = di(Strato::IntonacoLiscio).colore(0x8f877c);
        let cornice = di(Strato::IntonacoLiscio).colore(0xe4e0d8);
        let ferro = vernice(0x3d3a36);
        for v in vani {
            let d = -v.prof;
            let (a, z) = (v.s[0], v.s[1]);
            let (m, r) = ((a + z) / 2.0, (z - a) / 2.0);
            let base = if v.arco { v.h[1] - r } else { v.h[1] };
            let (h0, h1) = (v.h[0], v.h[1]);
            b.verso(
                [
                    self.p(a, h0, 0.0),
                    self.p(a, h0, d),
                    self.p(a, base, d),
                    self.p(a, base, 0.0),
                ],
                self.d,
                &ombra,
            );
            b.verso(
                [
                    self.p(z, h0, 0.0),
                    self.p(z, h0, d),
                    self.p(z, base, d),
                    self.p(z, base, 0.0),
                ],
                -self.d,
                &ombra,
            );
            b.verso(
                [
                    self.p(a, h0, 0.0),
                    self.p(z, h0, 0.0),
                    self.p(z, h0, d),
                    self.p(a, h0, d),
                ],
                Vec3::Y,
                &di(Strato::Granito),
            );
            let p = [
                self.p(a, h0, d),
                self.p(z, h0, d),
                self.p(z, h1, d),
                self.p(a, h1, d),
            ];
            match v.fondo {
                Some(c) => b.verso(p, self.f, &vernice(c)),
                None => {
                    b.verso(p, self.f, &porta_tinta(Strato::Tessuto));
                    let n = b.f.uv.len();
                    for (k, uv) in [[a, h0], [z, h0], [z, h1], [a, h1]].iter().enumerate() {
                        b.f.uv[n - 4 + k] = *uv;
                    }
                }
            }
            if v.arco {
                let n = 14;
                let q = |k: usize, rr: f32| {
                    let t = PI * k as f32 / n as f32;
                    (m - t.cos() * rr, base + t.sin() * rr)
                };
                for k in 0..n {
                    let ((s0, y0), (s1, y1)) = (q(k, r), q(k + 1, r));
                    // pennacchio: dal muro sopra l'arco fino alla cima del vano
                    b.verso(
                        [
                            self.p(s0, y0, 0.0),
                            self.p(s1, y1, 0.0),
                            self.p(s1, h1, 0.0),
                            self.p(s0, h1, 0.0),
                        ],
                        self.f,
                        &muro(base),
                    );
                    let giu =
                        Vec3::Y * (base - (y0 + y1) / 2.0 - 0.01) + self.d * (m - (s0 + s1) / 2.0);
                    b.verso(
                        [
                            self.p(s0, y0, 0.0),
                            self.p(s1, y1, 0.0),
                            self.p(s1, y1, d),
                            self.p(s0, y0, d),
                        ],
                        giu,
                        &ombra,
                    );
                    if v.ghiera > 0.0 {
                        let ((t0, w0), (t1, w1)) = (q(k, r + v.ghiera), q(k + 1, r + v.ghiera));
                        b.verso(
                            [
                                self.p(s0, y0, 0.07),
                                self.p(s1, y1, 0.07),
                                self.p(t1, w1, 0.07),
                                self.p(t0, w0, 0.07),
                            ],
                            self.f,
                            &cornice,
                        );
                        b.verso(
                            [
                                self.p(t0, w0, 0.07),
                                self.p(t1, w1, 0.07),
                                self.p(t1, w1, 0.0),
                                self.p(t0, w0, 0.0),
                            ],
                            -giu,
                            &cornice,
                        );
                    }
                }
            } else {
                b.verso(
                    [
                        self.p(a, h1, 0.0),
                        self.p(z, h1, 0.0),
                        self.p(z, h1, d),
                        self.p(a, h1, d),
                    ],
                    Vec3::NEG_Y,
                    &ombra,
                );
            }
            if v.fondo.is_none() {
                let mut l = |s0: f32, s1: f32, y0: f32, y1: f32| {
                    b.sbarretta(self, s0, s1, y0, y1, d, d + 0.05, &ferro);
                };
                l(a, a + 0.07, h0, base);
                l(z - 0.07, z, h0, base);
                l(a, z, h0, h0 + 0.08);
                l(a, z, base - 0.05, base + 0.05);
                if !v.intero {
                    l(m - 0.04, m + 0.04, h0, h1 - 0.02);
                }
                if v.arco {
                    for t in [1.0 / 3.0, 2.0 / 3.0] {
                        let s = a + (z - a) * t;
                        l(s - 0.03, s + 0.03, h0, base);
                    }
                }
            }
        }
    }
    /// Rilievo sporgente (cornici, davanzali, lesene).
    fn r(&self, b: &mut Banco, s: [f32; 2], h: [f32; 2], sporge: f32, pen: &Pennello) {
        b.sbarretta(self, s[0], s[1], h[0], h[1], 0.0, sporge, pen);
    }
}

impl Banco {
    /// Scatola appoggiata a una parete (senza la faccia contro il muro).
    #[allow(clippy::too_many_arguments)]
    fn sbarretta(
        &mut self,
        w: &Parete,
        s0: f32,
        s1: f32,
        h0: f32,
        h1: f32,
        d0: f32,
        d1: f32,
        pen: &Pennello,
    ) {
        let p = |s: f32, h: f32, d: f32| w.p(s, h, d);
        // da lontano restano solo i rilievi che si leggono come righe d'ombra
        if self.semplice && ((h1 - h0) < 0.18 || (s1 - s0) < 0.24) {
            return;
        }
        self.verso(
            [p(s0, h0, d1), p(s1, h0, d1), p(s1, h1, d1), p(s0, h1, d1)],
            w.f,
            pen,
        );
        self.verso(
            [p(s0, h1, d0), p(s1, h1, d0), p(s1, h1, d1), p(s0, h1, d1)],
            Vec3::Y,
            pen,
        );
        self.verso(
            [p(s0, h0, d0), p(s1, h0, d0), p(s1, h0, d1), p(s0, h0, d1)],
            Vec3::NEG_Y,
            pen,
        );
        self.verso(
            [p(s0, h0, d0), p(s0, h0, d1), p(s0, h1, d1), p(s0, h1, d0)],
            -w.d,
            pen,
        );
        self.verso(
            [p(s1, h0, d0), p(s1, h0, d1), p(s1, h1, d1), p(s1, h1, d0)],
            w.d,
            pen,
        );
    }
}

/// Toglie da un contorno i vertici dove il bordo torna indietro su sé stesso (spine del rilievo).
fn senza_punte(mut p: Vec<Vec2>) -> Vec<Vec2> {
    let mut i = 0;
    while p.len() > 3 && i < p.len() {
        let n = p.len();
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        if (a - b).normalize_or_zero().dot((c - b).normalize_or_zero()) > 0.8 {
            p.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    p
}

struct Lavoro<'a> {
    st: &'a Stazione,
    rete: &'a Rete,
    terreno: &'a dyn Fn(f64, f64) -> f64,
    ox: f64,
    oz: f64,
    out: Costruita,
    /// Orologi: centro, normale, raggio, due facce.
    orologi: Vec<(Vec3, Vec3, f32, bool)>,
}

impl Lavoro<'_> {
    fn p(&self, x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new((x - self.ox) as f32, y as f32, (z - self.oz) as f32)
    }
    fn pianta(&self, nome: &str) -> Vec<Vec2> {
        self.st
            .tetti
            .iter()
            .find(|t| t.nome == nome)
            .map(|t| {
                senza_punte(
                    t.contorno
                        .iter()
                        .map(|q| Vec2::new((q[0] - self.ox) as f32, (q[1] - self.oz) as f32))
                        .collect(),
                )
            })
            .unwrap_or_default()
    }
    fn suolo(&self, x: f64, z: f64) -> f64 {
        self.rete
            .quota_piazza(x, z, 205.0)
            .unwrap_or_else(|| (self.terreno)(x, z))
    }
    fn opera(
        &mut self,
        da: f32,
        a: f32,
        ombra: bool,
        f: impl FnOnce(&mut Self, &mut Banco, &mut Banco),
    ) {
        let (mut b, mut g) = (Banco::grande(), Banco::grande());
        f(self, &mut b, &mut g);
        self.out.opere.extend(Opera::nuova(b, g, da, a, ombra));
    }
    fn binario(&self, n: &str) -> Option<(&Binario, Vec<f64>)> {
        self.st
            .binari
            .iter()
            .find(|b| b.nome == n)
            .map(|b| (b, progressive(b)))
    }
    fn oggetto(&mut self, m: Modello, x: f64, z: f64, angolo: f32) {
        let y = self.suolo(x, z);
        self.out
            .oggetti
            .push(Oggetto::nuovo(m, DVec3::new(x, y, z), angolo));
    }
    fn neon(&mut self, x: f64, y: f64, z: f64) {
        let s = self.suolo(x, z);
        self.out.lampade.push(Lampione {
            piede: DVec3::new(x, s, z),
            lampada: DVec3::new(x, y, z),
            verso: DVec2::X,
            antico: false,
            neon: true,
        });
    }

    // ------------------------------------------------------------------------------------------------ edificio

    fn edificio(&mut self) {
        let [ex, ez, ux, uz, y0] = EDIFICIO;
        let (ox, oz) = (self.ox, self.oz);
        let pt = move |u: f32, v: f32, h: f32| {
            let (u, v) = (f64::from(u), f64::from(v));
            Vec3::new(
                (ex + ux * u + uz * v - ox) as f32,
                y0 as f32 + h,
                (ez + uz * u - ux * v - oz) as f32,
            )
        };
        let est = Vec3::new(ux as f32, 0.0, uz as f32);
        let nord = Vec3::new(uz as f32, 0.0, -ux as f32);
        let (sud, ovest) = (-nord, -est);
        let muro = di(Strato::IntonacoLiscio).colore(0xb9afa2);
        let basso = di(Strato::IntonacoRuvido).colore(0xb0a699);
        let cornice = di(Strato::IntonacoLiscio).colore(0xe4e0d8);
        let pietra = di(Strato::Granito).colore(0x8c857b);
        let tegola = di(Strato::Coppi).colore(0x6b4c3c);
        let blocco = |b: &mut Banco,
                      u: [f32; 2],
                      v: [f32; 2],
                      h: [f32; 2],
                      pen: &Pennello,
                      sopra: Option<&Pennello>| {
            let c = [
                pt(u[0], v[0], 0.0),
                pt(u[1], v[0], 0.0),
                pt(u[1], v[1], 0.0),
                pt(u[0], v[1], 0.0),
            ]
            .map(|p| Vec2::new(p.x, p.z));
            b.prisma(
                &c,
                y0 as f32 + h[0],
                y0 as f32 + h[1],
                pen,
                Some(sopra.unwrap_or(pen)),
                Some(pen),
            );
        };
        let bifora = |vani: &mut Vec<Vano>, c: f32, h: [f32; 2], luce: f32| {
            vani.push(Vano {
                s: [c - luce - 0.14, c - 0.14],
                h,
                intero: true,
                ..VANO
            });
            vani.push(Vano {
                s: [c + 0.14, c + luce + 0.14],
                h,
                intero: true,
                ..VANO
            });
        };
        let faccia_torre =
            |b: &mut Banco, o: Vec3, d: Vec3, f: Vec3, l: f32, fronte: bool, porta: u8| {
                let mut vani = Vec::new();
                let c = l / 2.0;
                let assi = if fronte {
                    vec![c]
                } else {
                    vec![l * 0.2, l * 0.5, l * 0.8]
                };
                for s in &assi {
                    bifora(&mut vani, *s, [11.45, 13.0], 0.62);
                }
                if fronte {
                    bifora(&mut vani, c, [7.3, 9.75], 0.8);
                } else {
                    for s in &assi {
                        vani.push(Vano {
                            s: [s - 0.62, s + 0.62],
                            h: [7.3, 9.6],
                            ..VANO
                        });
                    }
                }
                if porta == 1 {
                    vani.push(Vano {
                        s: [c - 0.95, c + 0.95],
                        h: [0.0, 3.1],
                        prof: 0.45,
                        ..VANO
                    });
                }
                if porta == 2 {
                    vani.push(Vano {
                        s: [c - 2.6, c - 1.2],
                        h: [0.0, 3.0],
                        ..VANO
                    });
                    vani.push(Vano {
                        s: [c + 1.2, c + 2.6],
                        h: [0.9, 3.0],
                        ..VANO
                    });
                }
                let w = Parete {
                    o,
                    d,
                    f,
                    lungo: l,
                    alto: 14.6,
                };
                w.disegna(b, &vani, &[(0.55, pietra), (6.1, basso), (14.6, muro)]);
                let mut r =
                    |s: [f32; 2], h: [f32; 2], sp: f32, pen: &Pennello| w.r(b, s, h, sp, pen);
                r([0.0, l], [3.45, 3.65], 0.07, &pietra);
                r([0.0, l], [5.95, 6.45], 0.2, &pietra);
                r([0.0, l], [6.8, 7.05], 0.1, &pietra);
                r([0.0, l], [11.05, 11.25], 0.1, &pietra);
                for s in &assi {
                    let s = *s;
                    let m = if fronte { 1.0 } else { 0.85 };
                    if fronte {
                        for q in [-m - 0.1, 0.0, m + 0.1] {
                            r([s + q - 0.13, s + q + 0.13], [7.2, 9.9], 0.1, &cornice);
                        }
                        r([s - m - 0.25, s + m + 0.25], [9.85, 10.2], 0.12, &cornice);
                        r([s - m - 0.35, s + m + 0.35], [6.98, 7.2], 0.2, &cornice);
                        let n = 8;
                        for k in 0..n {
                            let g = |t: f32| 9.9 + (PI * (0.16 + 0.68 * t)).sin() * 0.95;
                            let (a, z) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                            let x = |t: f32| s + (t - 0.5) * 3.0;
                            let h = (g(a) + g(z)) / 2.0;
                            r([x(a), x(z)], [h, h + 0.2], 0.32, &pietra);
                        }
                    } else {
                        r([s - m, s - 0.62], [7.2, 9.75], 0.08, &cornice);
                        r([s + 0.62, s + m], [7.2, 9.75], 0.08, &cornice);
                        r([s - m, s + m], [9.6, 9.95], 0.08, &cornice);
                        r([s - m - 0.2, s + m + 0.2], [10.2, 10.45], 0.3, &pietra);
                        r([s - m - 0.1, s + m + 0.1], [7.0, 7.2], 0.16, &cornice);
                    }
                    for q in [-0.9, 0.0, 0.9] {
                        r([s + q - 0.11, s + q + 0.11], [11.25, 13.05], 0.08, &cornice);
                    }
                }
                // fregio bianco, mensole e gocciolatoio
                r([0.0, l], [13.05, 13.3], 0.12, &cornice);
                r([0.0, l], [13.3, 14.1], 0.05, &cornice);
                r([-0.4, l + 0.4], [14.1, 14.6], 0.42, &cornice);
                let n = (l / 0.62).round() as i32;
                for k in 0..n {
                    let s = (k as f32 + 0.5) * l / n as f32;
                    r([s - 0.13, s + 0.13], [13.55, 14.1], 0.34, &cornice);
                }
                if porta == 1 {
                    r([c - 1.15, c - 0.95], [0.0, 3.1], 0.06, &cornice);
                    r([c + 0.95, c + 1.15], [0.0, 3.1], 0.06, &cornice);
                }
            };
        for vicino in [true, false] {
            self.opera(
                if vicino { 0.0 } else { 260.0 },
                if vicino { 260.0 } else { 1800.0 },
                true,
                |_, b, _| {
                    b.semplice = !vicino;
                    for (u0, u1) in [(-16.6f32, -7.9f32), (7.9, 16.6)] {
                        let l = u1 - u0;
                        faccia_torre(b, pt(u0, 0.0, 0.0), est, sud, l, true, 1);
                        faccia_torre(b, pt(u0, 16.8, 0.0), est, nord, l, true, 2);
                        faccia_torre(b, pt(u0, 0.0, 0.0), nord, ovest, 16.8, false, 0);
                        faccia_torre(b, pt(u1, 0.0, 0.0), nord, est, 16.8, false, 0);
                        // tetto a padiglione, sporto di 95 cm
                        let (s, h0, h1, m) = (0.95, 14.6, 16.3, (u0 + u1) / 2.0);
                        let c = [
                            pt(u0 - s, -s, h0),
                            pt(u1 + s, -s, h0),
                            pt(u1 + s, 16.8 + s, h0),
                            pt(u0 - s, 16.8 + s, h0),
                        ];
                        let (e, f) = (pt(m, 4.4, h1), pt(m, 12.4, h1));
                        b.verso([c[0], c[1], e, e], Vec3::Y, &tegola);
                        b.verso([c[1], c[2], f, e], Vec3::Y, &tegola);
                        b.verso([c[2], c[3], f, f], Vec3::Y, &tegola);
                        b.verso([c[3], c[0], e, f], Vec3::Y, &tegola);
                        b.verso(
                            c,
                            Vec3::NEG_Y,
                            &di(Strato::LegnoVerniciato).colore(0xcfc9bf),
                        );
                        for k in 0..4 {
                            b.sbarra(c[k], c[(k + 1) % 4], 0.16, 0.2, &vernice(0x3a3330));
                        }
                        for (p, q) in [(c[0], e), (c[1], e), (c[2], f), (c[3], f), (e, f)] {
                            b.asta(p + Vec3::Y * 0.04, q + Vec3::Y * 0.04, 0.12, 6, &tegola);
                        }
                        let w = if u0 < 0.0 { u1 + 0.14 } else { u0 - 0.14 };
                        b.asta(
                            pt(w, 0.45, 0.0),
                            pt(w, 0.45, 14.2),
                            0.055,
                            8,
                            &vernice(0x5a4a3c),
                        );
                    }
                    // corpo centrale: cinque arcate sotto, cinque finestre sopra
                    let (l, passo) = (15.8, 3.08);
                    let primo = l / 2.0 - 2.0 * passo;
                    for (o, f) in [(pt(-7.9, 0.6, 0.0), sud), (pt(-7.9, 15.2, 0.0), nord)] {
                        let mut vani = Vec::new();
                        for k in 0..5 {
                            let s = primo + k as f32 * passo;
                            vani.push(Vano {
                                s: [s - 1.12, s + 1.12],
                                h: [0.0, 4.75],
                                arco: true,
                                ghiera: 0.42,
                                prof: 0.5,
                                ..VANO
                            });
                            vani.push(Vano {
                                s: [s - 0.55, s + 0.55],
                                h: [7.35, 9.55],
                                ..VANO
                            });
                        }
                        let w = Parete {
                            o,
                            d: est,
                            f,
                            lungo: l,
                            alto: 11.5,
                        };
                        w.disegna(b, &vani, &[(0.5, pietra), (5.9, basso), (11.5, muro)]);
                        let mut r = |s: [f32; 2], h: [f32; 2], sp: f32, pen: &Pennello| {
                            w.r(b, s, h, sp, pen)
                        };
                        r([0.0, l], [5.95, 6.4], 0.2, &pietra);
                        r([0.0, l], [6.8, 7.0], 0.1, &pietra);
                        r([0.0, l], [10.95, 11.15], 0.15, &pietra);
                        r([0.0, l], [11.15, 11.55], 0.45, &pietra);
                        for k in 0..=5 {
                            // pilastri a bugne di granito tra le arcate
                            let s = primo + (k as f32 - 0.5) * passo;
                            let sotto = [(s - 0.4).max(0.0), (s + 0.4).min(l)];
                            for j in 0..8 {
                                let h = j as f32 * 0.41;
                                r(
                                    sotto,
                                    [0.03 + h, 0.4 + h],
                                    0.13,
                                    &di(Strato::Granito).colore(if j % 2 == 0 {
                                        0xb7b3ab
                                    } else {
                                        0xaba79f
                                    }),
                                );
                            }
                            r(
                                [(s - 0.5).max(0.0), (s + 0.5).min(l)],
                                [3.32, 3.6],
                                0.2,
                                &cornice,
                            );
                        }
                        for k in 0..5 {
                            let s = primo + k as f32 * passo;
                            r([s - 0.2, s + 0.2], [4.7, 5.95], 0.26, &cornice);
                            r([s - 0.28, s + 0.28], [5.45, 5.8], 0.34, &pietra);
                            r([s - 0.78, s - 0.55], [7.2, 9.75], 0.08, &cornice);
                            r([s + 0.55, s + 0.78], [7.2, 9.75], 0.08, &cornice);
                            r([s - 0.78, s + 0.78], [9.55, 9.9], 0.08, &cornice);
                            r([s - 1.0, s + 1.0], [10.15, 10.42], 0.32, &pietra);
                            r([s - 0.95, s + 0.95], [7.0, 7.2], 0.16, &cornice);
                            r([s - 0.85, s - 0.62], [9.85, 10.15], 0.2, &pietra);
                            r([s + 0.62, s + 0.85], [9.85, 10.15], 0.2, &pietra);
                        }
                    }
                    let piatto = di(Strato::TettoPiatto);
                    blocco(
                        b,
                        [-7.9, 7.9],
                        [0.6, 15.2],
                        [11.45, 11.55],
                        &pietra,
                        Some(&piatto),
                    );
                    blocco(
                        b,
                        [-7.9, 7.9],
                        [3.0, 14.6],
                        [11.5, 13.45],
                        &di(Strato::IntonacoLiscio).colore(0x7a756e),
                        Some(&piatto),
                    );
                    blocco(
                        b,
                        [-8.1, 8.1],
                        [2.4, 14.9],
                        [13.45, 13.65],
                        &cornice,
                        Some(&piatto),
                    );
                    // ali con tre finestroni e balaustra
                    for (u0, u1) in [(-26.3f32, -16.6f32), (16.6, 26.3)] {
                        let (e, v0, v1) = (u1 - u0, 1.9, 13.9);
                        let lato = if u0 < 0.0 {
                            (pt(u0, v0, 0.0), nord, ovest, v1 - v0, 4)
                        } else {
                            (pt(u1, v0, 0.0), nord, est, v1 - v0, 4)
                        };
                        let chiaro = di(Strato::IntonacoLiscio).colore(0xbdb4a7);
                        for (o, d, f, lungo, quanti) in [
                            (pt(u0, v0, 0.0), est, sud, e, 3),
                            (pt(u0, v1, 0.0), est, nord, e, 3),
                            lato,
                        ] {
                            let mut vani = Vec::new();
                            let asse = |k: i32| (k as f32 + 0.5) * lungo / quanti as f32;
                            for k in 0..quanti {
                                let s = asse(k);
                                vani.push(Vano {
                                    s: [s - 0.8, s + 0.8],
                                    h: [0.7, 2.75],
                                    intero: true,
                                    ..VANO
                                });
                                vani.push(Vano {
                                    s: [s - 0.8, s + 0.8],
                                    h: [2.9, 4.75],
                                    fondo: Some(0x948876),
                                    prof: 0.2,
                                    ..VANO
                                });
                            }
                            let w = Parete {
                                o,
                                d,
                                f,
                                lungo,
                                alto: 5.5,
                            };
                            w.disegna(b, &vani, &[(0.5, pietra), (5.5, chiaro)]);
                            w.r(b, [-0.3, lungo + 0.3], [5.3, 5.75], 0.3, &pietra);
                            w.r(b, [0.0, lungo], [6.5, 6.7], 0.12, &pietra);
                            for k in 0..quanti {
                                for q in [-0.95, 0.8] {
                                    w.r(
                                        b,
                                        [asse(k) + q, asse(k) + q + 0.15],
                                        [0.6, 4.85],
                                        0.05,
                                        &cornice,
                                    );
                                }
                            }
                            let n = quanti * 2;
                            for k in 0..=n {
                                let s = k as f32 * lungo / n as f32;
                                b.sbarretta(
                                    &w,
                                    (s - 0.22).max(0.0),
                                    (s + 0.22).min(lungo),
                                    5.75,
                                    6.75,
                                    -0.3,
                                    0.1,
                                    &di(Strato::Granito).colore(0xa09a90),
                                );
                            }
                            let mut s = if b.semplice { lungo } else { 0.0 };
                            while s < lungo {
                                let t = (s + 0.62).min(lungo);
                                b.sbarra(
                                    w.p(s, 5.86, -0.1),
                                    w.p(t, 6.5, -0.1),
                                    0.035,
                                    0.035,
                                    &vernice(FERRO),
                                );
                                b.sbarra(
                                    w.p(s, 6.5, -0.1),
                                    w.p(t, 5.86, -0.1),
                                    0.035,
                                    0.035,
                                    &vernice(FERRO),
                                );
                                s += 0.62;
                            }
                        }
                        blocco(
                            b,
                            [u0, u1],
                            [v0, v1],
                            [5.5, 5.8],
                            &pietra,
                            Some(&di(Strato::Lastre)),
                        );
                    }
                    // scalinata davanti alla facciata e bordo del ripiano
                    for k in 0..5 {
                        let g = di(Strato::Granito).colore(if k % 2 == 0 {
                            0xa9a7a2
                        } else {
                            0x9f9d98
                        });
                        blocco(
                            b,
                            [-17.6, 17.6],
                            [-4.9 + k as f32 * 0.38, -3.0],
                            [-0.84, -0.8 + (k + 1) as f32 * 0.16 + 0.004],
                            &g,
                            None,
                        );
                    }
                },
            );
        }
        self.opera(0.0, 220.0, true, |io, b, _| {
            let inox = acciaio();
            for (a, z) in [(-26.4f32, -17.6f32), (17.6, 26.4)] {
                blocco(
                    b,
                    [a, z],
                    [-3.06, -2.75],
                    [-0.9, 0.22],
                    &di(Strato::Granito),
                    None,
                );
                let n = ((z - a) / 0.9) as i32;
                for k in 0..=n {
                    let u = a + 0.3 + k as f32 * (z - a - 0.6) / n as f32;
                    b.asta(pt(u, -2.9, 0.2), pt(u, -2.9, 1.15), 0.02, 8, &inox);
                }
                for h in [0.5, 0.82, 1.15] {
                    b.asta(pt(a, -2.9, h), pt(z, -2.9, h), 0.02, 8, &inox);
                }
            }
            for u in [-2.4, 2.4, 6.6] {
                b.asta(pt(u, -5.0, 0.05), pt(u, -3.1, 0.9), 0.025, 8, &inox);
                b.asta(pt(u, -5.0, -0.8), pt(u, -5.0, 0.05), 0.025, 8, &inox);
                b.asta(pt(u, -3.1, 0.0), pt(u, -3.1, 0.9), 0.025, 8, &inox);
            }
            b.figura_verso(
                [pt(-1.1, -0.15, 3.05), pt(1.1, -0.15, 3.05)],
                0.42,
                Faccia::Gas,
                modo::LUMINOSO,
            );
            b.figura_verso(
                [pt(1.5, 15.75, 3.35), pt(-1.5, 15.75, 3.35)],
                0.56,
                Faccia::Locarno,
                modo::LUMINOSO,
            );
            for (u, f) in [(-1.9f32, Faccia::Biglietti), (1.9, Faccia::Orario)] {
                blocco(
                    b,
                    [u - 0.35, u + 0.35],
                    [-0.9, -0.62],
                    [0.0, 2.0],
                    &vernice(0x9a1a1f),
                    None,
                );
                b.figura_verso(
                    [pt(u - 0.32, -0.905, 0.3), pt(u + 0.32, -0.905, 0.3)],
                    1.6,
                    f,
                    if u < 0.0 {
                        modo::LUMINOSO
                    } else {
                        modo::STAMPA
                    },
                );
            }
            io.orologi.push((pt(12.25, -0.06, 4.75), sud, 0.55, false));
        });
        // caffè della stazione, a ovest dell'ala
        let guarda = verso(-ux, -uz);
        for (u, v) in [
            (-29.4f32, 2.5f32),
            (-29.4, 6.3),
            (-29.4, 10.1),
            (-32.9, 2.5),
            (-32.9, 6.3),
        ] {
            let q = pt(u, v, 0.0);
            let (x, z) = (f64::from(q.x) + ox, f64::from(q.z) + oz);
            self.oggetto(Modello::Ombrellone, x, z, guarda);
            if let Some(o) = self.out.oggetti.last_mut() {
                o.tinta = 0xe9e2d0;
            }
            for e in [-0.78, 0.78] {
                let q = pt(u, v + e, 0.0);
                self.oggetto(
                    Modello::Tavolino,
                    f64::from(q.x) + ox,
                    f64::from(q.z) + oz,
                    guarda + e * 0.2,
                );
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ tettoie

    fn tettoie(&mut self) {
        let ferro = vernice(FERRO);
        let legno = di(Strato::LegnoVerniciato).colore(0x6b6458);
        // di notte il soffitto prende la luce che rimbalza dal marciapiede
        let chiaro = |p: Pennello| p.con(acceso(0.045));
        for (nome, y0, y1, fianco, sopra, sotto) in [
            (
                "binario1",
                209.56f32,
                209.82f32,
                vernice(0x3a3c3f),
                di(Strato::Lamiera).colore(0x5a5c5e),
                legno,
            ),
            (
                "binario23",
                209.5,
                209.92,
                vernice(0xbfc0bd),
                di(Strato::TettoPiatto),
                legno,
            ),
            (
                "galleria",
                209.9,
                210.28,
                vernice(0x55585b),
                di(Strato::Lamiera).colore(0xc9bfb4),
                vernice(0x4b4d50),
            ),
            (
                "diagonale",
                209.35,
                209.7,
                vernice(0xa5a7a6),
                di(Strato::TettoPiatto),
                vernice(0x4b4d50),
            ),
            (
                "fart",
                210.7,
                211.05,
                vernice(0x6d7073),
                di(Strato::TettoPiatto),
                vernice(0x4b4d50),
            ),
        ] {
            let c = self.pianta(nome);
            if c.len() < 3 {
                continue;
            }
            self.opera(0.0, 1400.0, true, |_, b, _| {
                b.prisma(&c, y0, y1, &fianco, Some(&sopra), None);
                b.cielo = 0.45;
                b.prisma(&c, y0, y0 + 0.002, &fianco, None, Some(&chiaro(sotto)));
            });
        }
        // colonne e mensole
        let colonne = self.st.colonne.clone();
        for k in 0..12 {
            let vicino = k % 2 == 0;
            // gruppi di 35 m: il dettaglio solo per le colonne vicine
            let mie: Vec<_> = colonne
                .iter()
                .filter(|c| (((c.centro[0] - 1175.0) / 35.0) as i32).clamp(0, 5) == k / 2)
                .collect();
            self.opera(
                if vicino { 0.0 } else { 70.0 },
                if vicino { 70.0 } else { 900.0 },
                true,
                |io, b, _| {
                    b.cielo = 0.5;
                    for c in &mie {
                        let [x, y0, z] = c.centro;
                        let y1 = y0 as f32 + c.misure[2];
                        let q = io.p(x, 0.0, z);
                        let p = |dx: f32, y: f32, dz: f32| Vec3::new(q.x + dx, y, q.z + dz);
                        let l = c.misure[0] / 2.0;
                        let y0 = y0 as f32;
                        if !vicino {
                            b.cassa(p(-l, y0 - 0.1, -l), p(l, y1, l), 0.0, &ferro);
                            continue;
                        }
                        match c.tipo.as_str() {
                            "ghisa" => {
                                b.cassa(
                                    p(-0.23, y0 - 0.1, -0.23),
                                    p(0.23, y0 + 0.14, 0.23),
                                    0.02,
                                    &di(Strato::Granito),
                                );
                                b.tornio(
                                    p(0.0, y0, 0.0),
                                    &[
                                        [0.17, 0.14],
                                        [0.17, 0.2],
                                        [0.12, 0.26],
                                        [0.1, 0.9],
                                        [0.13, 0.94],
                                        [0.13, 1.0],
                                        [0.09, 1.05],
                                        [0.08, c.misure[2] - 1.25],
                                        [0.14, c.misure[2] - 1.15],
                                        [0.14, c.misure[2] - 1.02],
                                        [0.08, c.misure[2] - 0.95],
                                        [0.08, c.misure[2]],
                                    ],
                                    16,
                                    &ferro,
                                );
                                for (dx, dz) in [
                                    (0.0545f32, 1.0f32),
                                    (-0.0545, -1.0),
                                    (1.0, -0.0545),
                                    (-1.0, 0.0545),
                                ] {
                                    let punti: Vec<Vec3> = (0..=6)
                                        .map(|k| {
                                            let w = k as f32 / 6.0 * PI / 2.0;
                                            let r = 0.08 + (1.0 - w.cos()) * 1.05;
                                            p(dx * r, y1 - 1.1 + w.sin() * 1.05, dz * r)
                                        })
                                        .collect();
                                    b.curva(&punti, 0.03, 6, &ferro);
                                }
                                b.sbarra(
                                    p(0.1, y1 - 0.02, -1.7),
                                    p(-0.2, y1 - 0.02, 4.6),
                                    0.14,
                                    0.22,
                                    &ferro,
                                );
                            }
                            "acciaio" => {
                                b.cassa(
                                    p(-0.36, y0 - 0.1, -0.36),
                                    p(0.36, y0 + 0.5, 0.36),
                                    0.03,
                                    &di(Strato::Cemento),
                                );
                                // profilo a H: due ali e l'anima
                                for s in [-1.0, 1.0] {
                                    b.cassa(
                                        p(-l, y0 + 0.5, s * l - 0.012),
                                        p(l, y1, s * l + 0.012),
                                        0.0,
                                        &ferro,
                                    );
                                    // mensola rastremata
                                    let e = [
                                        Vec2::new(0.0, y1 - 0.62),
                                        Vec2::new(2.75, y1 - 0.12),
                                        Vec2::new(2.75, y1 + 0.06),
                                        Vec2::new(0.0, y1 + 0.06),
                                    ];
                                    b.con(
                                        Affine3A::from_rotation_translation(
                                            Quat::from_rotation_y(-s * PI / 2.0),
                                            p(0.0, 0.0, 0.0),
                                        ),
                                        |b| b.lastra(&e, -0.06, 0.06, &ferro),
                                    );
                                }
                                b.cassa(p(-0.012, y0 + 0.5, -l), p(0.012, y1, l), 0.0, &ferro);
                            }
                            _ => {
                                b.tornio(
                                    p(0.0, y0, 0.0),
                                    &[
                                        [l * 1.7, -0.1],
                                        [l * 1.7, 0.02],
                                        [l, 0.04],
                                        [l, c.misure[2] + 0.05],
                                    ],
                                    14,
                                    &vernice(0x33363a),
                                );
                            }
                        }
                    }
                },
            );
        }
        // travi e plafoniere lungo i marciapiedi
        let tubo = Pennello::nuovo(Strato::Bianco)
            .tinto([0.93, 0.98, 1.0])
            .con(acceso(55.0));
        for (x0, z0, x1, z1, y, passo, doppia) in [
            (1187.0, -352.0, 1359.0, -342.7, 209.36, 4.2, false),
            (1210.0, -362.8, 1374.5, -354.0, 209.24, 4.2, true),
            (1191.0, -355.4, 1229.0, -374.2, 209.2, 4.0, false),
            (1181.4, -316.0, 1183.3, -353.0, 209.72, 4.6, false),
        ] {
            let (a, c) = (DVec2::new(x0, z0), DVec2::new(x1, z1));
            let l = a.distance(c);
            let d = (c - a) / l;
            let n = (l / passo).round() as i32;
            self.opera(0.0, 650.0, false, |io, b, _| {
                b.cielo = 0.5;
                b.sbarra(io.p(x0, y, z0), io.p(x1, y, z1), 0.18, 0.26, &ferro);
                for k in 0..n {
                    let q = a + d * (f64::from(k) + 0.5) * l / f64::from(n);
                    for lato in if doppia { vec![-0.8, 0.8] } else { vec![0.45] } {
                        let m = q + DVec2::new(-d.y, d.x) * lato;
                        let (e, f) = (m - d * 0.75, m + d * 0.75);
                        b.sbarra(
                            io.p(e.x, y - 0.13, e.y),
                            io.p(f.x, y - 0.13, f.y),
                            0.17,
                            0.05,
                            &vernice(0xc9cbcc),
                        );
                        b.sbarra(
                            io.p(e.x, y - 0.175, e.y),
                            io.p(f.x, y - 0.175, f.y),
                            0.12,
                            0.04,
                            &tubo,
                        );
                    }
                }
            });
            for k in (0..n).step_by(2) {
                let q = a + d * (f64::from(k) + 0.5) * l / f64::from(n);
                self.neon(q.x, y - 0.25, q.y);
            }
        }
        self.opera(0.0, 240.0, false, |io, b, _| {
            b.cielo = 0.5;
            // correnti del soffitto e lamelle della galleria, si vedono da sotto
            for o in [-1.9f64, 1.9] {
                for k in 0..4 {
                    let e = o + f64::from(k) * 0.25 * o.signum();
                    b.sbarra(
                        io.p(1210.0, 209.46, -362.8 + e),
                        io.p(1374.5, 209.46, -354.0 + e),
                        0.06,
                        0.06,
                        &di(Strato::Legno).colore(0x8a8272),
                    );
                }
            }
            for k in 0..=34 {
                let f = f64::from(k) / 34.0;
                let (x, z) = (1177.04 + 2.22 * f, -314.31 - 41.87 * f);
                b.sbarra(
                    io.p(x + 0.15, 209.82, z),
                    io.p(x + 7.0, 209.82, z + 0.36),
                    0.08,
                    0.18,
                    &vernice(0x3d4043),
                );
            }
            for f in [0.9, 6.2] {
                b.sbarra(
                    io.p(1177.04 + f, 209.7, -314.3),
                    io.p(1179.26 + f, 209.7, -356.1),
                    0.2,
                    0.32,
                    &vernice(0x33363a),
                );
            }
        });
    }

    // --------------------------------------------------------------------------------- binari e linea di contatto

    fn binari(&mut self) {
        const PEZZO: f64 = 62.0;
        let st = self.st;
        for b0 in &st.binari {
            let d = progressive(b0);
            let tot = d[d.len() - 1];
            let n = (tot / PEZZO).ceil() as i32;
            for k in 0..n {
                let (da, a) = (
                    tot * f64::from(k) / f64::from(n),
                    tot * f64::from(k + 1) / f64::from(n),
                );
                for vicino in [true, false] {
                    self.opera(
                        if vicino { 0.0 } else { 110.0 },
                        if vicino { 110.0 } else { 800.0 },
                        false,
                        |io, b, _| {
                            let q = |s: f64| {
                                let (p, u) = sul_binario(b0, &d, s);
                                (io.p(p.x, p.y, p.z), Vec3::new(u.x as f32, 0.0, u.y as f32))
                            };
                            let altri: Vec<&Binario> =
                                st.binari.iter().filter(|o| o.nome < b0.nome).collect();
                            rotaie(b, &q, [da, a], vicino, 0.0);
                            if vicino {
                                let cemento = b0.nome == "1" || b0.nome == "2";
                                traverse(
                                    b,
                                    &q,
                                    [da, a],
                                    0.62,
                                    cemento.then_some(330.0),
                                    0.0,
                                    &|s| {
                                        // agli scambi le traverse di due binari si sovrappongono: se ne tiene una sola
                                        let p = sul_binario(b0, &d, s).0;
                                        !altri.iter().any(|o| {
                                            o.punti
                                                .iter()
                                                .any(|v| (v[0] - p.x).hypot(v[2] - p.z) < 1.15)
                                        })
                                    },
                                );
                            }
                        },
                    );
                }
            }
        }
        // respingenti
        let resp = st.respingenti.clone();
        self.opera(0.0, 260.0, true, |io, b, _| {
            for r in &resp {
                let c = io.p(r.centro[0], r.centro[1], r.centro[2]);
                let a = verso(-r.avanti[0], -r.avanti[1]);
                // guarda verso i treni: +z locale = avanti
                b.posa(c, a, respingente);
            }
        });
    }

    fn linea_aerea(&mut self) {
        let st = self.st;
        const ALTO: f64 = 211.75;
        let zinco_ = zinco().colore(0x8b9196);
        let portali = st.portali.clone();
        for [x, za, zb] in portali {
            for vicino in [true, false] {
                self.opera(
                    if vicino { 0.0 } else { 160.0 },
                    if vicino { 160.0 } else { 900.0 },
                    true,
                    |io, b, _| {
                        let p = |dx: f64, y: f64, z: f64| io.p(x + dx, y, z);
                        for z in [za, zb] {
                            let y0 = 204.2;
                            b.blocco(
                                p(0.0, y0 + 0.45, z),
                                Vec3::new(0.8, 0.9, 0.8),
                                0.03,
                                &di(Strato::Cemento),
                            );
                            if !vicino {
                                b.sbarra(
                                    p(0.0, y0 + 0.8, z),
                                    p(0.0, ALTO + 0.9, z),
                                    0.3,
                                    0.14,
                                    &zinco_,
                                );
                                continue;
                            }
                            for o in [-0.17, 0.17] {
                                b.sbarra(
                                    p(o, y0 + 0.8, z),
                                    p(o * 0.6, ALTO + 0.9, z),
                                    0.1,
                                    0.05,
                                    &zinco_,
                                );
                            }
                            for k in 0..12 {
                                let s = if k % 2 == 0 { -0.16 } else { 0.16 };
                                b.sbarra(
                                    p(s, y0 + 1.0 + f64::from(k) * 0.6, z),
                                    p(-s, y0 + 1.6 + f64::from(k) * 0.6, z),
                                    0.035,
                                    0.012,
                                    &zinco_,
                                );
                            }
                        }
                        if !vicino {
                            b.sbarra(
                                p(0.0, ALTO + 0.28, za + 0.3),
                                p(0.0, ALTO + 0.28, zb - 0.3),
                                0.1,
                                0.5,
                                &zinco_,
                            );
                            return;
                        }
                        for h in [ALTO, ALTO + 0.55] {
                            for o in [-0.14, 0.14] {
                                b.sbarra(p(o, h, za + 0.3), p(o, h, zb - 0.3), 0.06, 0.06, &zinco_);
                            }
                        }
                        let n = (((za - zb) / 1.1).round() as i32).max(4);
                        for k in 0..n {
                            let t = |k: i32| za + (zb - za) * f64::from(k) / f64::from(n);
                            for o in [-0.14, 0.14] {
                                b.sbarra(
                                    p(o, ALTO, t(k)),
                                    p(o, ALTO + 0.55, t(k + 1)),
                                    0.03,
                                    0.03,
                                    &zinco_,
                                );
                                b.sbarra(
                                    p(o, ALTO, t(k + 1)),
                                    p(o, ALTO + 0.55, t(k + 1)),
                                    0.03,
                                    0.03,
                                    &zinco_,
                                );
                            }
                        }
                        b.posa(p(-0.2, ALTO, za - 0.62), PI / 2.0, |b| {
                            b.manifesto(
                                0.0,
                                [0.0, 0.5],
                                0.5,
                                0.0,
                                Faccia::AltaTensione,
                                modo::STAMPA,
                            )
                        });
                    },
                );
            }
        }
        // fune portante, filo di contatto e pendini; sospensioni ai portali
        for nome in ["1", "2", "3", "4", "5"] {
            let Some((bin, d)) = self.binario(nome) else {
                continue;
            };
            let tot = d[d.len() - 1];
            let fine = da_x(bin, &d, 1504.5);
            let mut pali = vec![2.2];
            pali.extend(
                st.portali
                    .iter()
                    .map(|q| da_x(bin, &d, q[0]))
                    .filter(|s| *s > 6.0 && *s < tot - 1.0),
            );
            if nome == "1" || nome == "2" {
                let mut s = fine + 48.0;
                while s < tot {
                    pali.push(s);
                    s += 48.0;
                }
            }
            let bin = bin.clone();
            self.opera(0.0, 230.0, false, |io, b, _| {
                let rame = opaco(0x3a2a22).con(modo::GOMMA);
                let porcellana = vernice(0x6b3b26);
                let q = |s: f64| {
                    let (p, u) = sul_binario(&bin, &d, s);
                    (io.p(p.x, p.y, p.z), Vec3::new(u.x as f32, 0.0, u.y as f32))
                };
                for w in pali.windows(2) {
                    let n = (((w[1] - w[0]) / 7.0).round() as i32).max(3);
                    let punto = |i: i32| {
                        let t = f64::from(i) / f64::from(n);
                        let p = q(w[0] + (w[1] - w[0]) * t).0;
                        let filo = p + Vec3::Y * 5.75;
                        (filo, filo + Vec3::Y * (1.15 - 3.0 * t * (1.0 - t)) as f32)
                    };
                    for i in 0..n {
                        let ((f0, c0), (f1, c1)) = (punto(i), punto(i + 1));
                        b.asta(f0, f1, 0.012, 3, &rame);
                        b.asta(c0, c1, 0.012, 3, &rame);
                        b.asta(f0, c0, 0.006, 3, &rame);
                    }
                    let (p, u) = q(w[1]);
                    let lato = Vec3::new(-u.z, 0.0, u.x);
                    if w[1] <= fine + 1.0 {
                        let cima = Vec3::new(p.x, ALTO as f32, p.z);
                        b.asta(cima, p + Vec3::Y * 6.95, 0.022, 6, &zinco_);
                        b.tornio(
                            p + Vec3::Y * 7.0,
                            &[
                                [0.03, 0.0],
                                [0.08, 0.03],
                                [0.03, 0.07],
                                [0.08, 0.1],
                                [0.03, 0.14],
                                [0.08, 0.17],
                                [0.03, 0.21],
                                [0.03, 0.26],
                            ],
                            10,
                            &porcellana,
                        );
                        b.asta(
                            p + Vec3::Y * 6.95 - lato * 0.7,
                            p + Vec3::Y * 5.85,
                            0.022,
                            6,
                            &zinco_,
                        );
                    } else if nome == "1" {
                        let z = p + lato * 3.0;
                        b.sbarra(z - Vec3::Y * 0.6, z + Vec3::Y * 7.6, 0.22, 0.22, &zinco_);
                        b.asta(
                            z + Vec3::Y * 7.0,
                            p + Vec3::Y * 7.0 - lato * 5.0,
                            0.04,
                            6,
                            &zinco_,
                        );
                        b.asta(
                            z + Vec3::Y * 7.5,
                            p + Vec3::Y * 7.0 - lato * 4.4,
                            0.02,
                            5,
                            &zinco_,
                        );
                    }
                }
            });
        }
    }

    // ------------------------------------------------------------------------------ marciapiedi, righe, ringhiere

    fn striscia(&self, b: &mut Banco, a: DVec2, c: DVec2, larga: f64, pen: &Pennello) {
        let l = a.distance(c);
        if l < 0.05 {
            return;
        }
        let n = ((l / 1.5).ceil() as i32).max(1);
        let lato = DVec2::new(-(c.y - a.y), c.x - a.x) / l * larga / 2.0;
        let q = |k: i32, s: f64| {
            let p = a.lerp(c, f64::from(k) / f64::from(n)) + lato * s;
            self.rete
                .quota_piazza(p.x, p.y, 205.0)
                .map(|y| self.p(p.x, y + 0.008, p.y))
        };
        for k in 0..n {
            if let (Some(p0), Some(p1), Some(p2), Some(p3)) =
                (q(k, 1.0), q(k + 1, 1.0), q(k + 1, -1.0), q(k, -1.0))
            {
                b.verso([p0, p1, p2, p3], Vec3::Y, pen);
            }
        }
    }

    fn bordi(&mut self) {
        let st = self.st;
        let bianco = opaco(0xe9e9e4);
        let giallo = opaco(0xe5b821);
        for (nome, lato, x0, x1) in [
            ("1", 1.0f64, 1208.0, 1436.0),
            ("2", -1.0, 1212.0, 1446.0),
            ("3", 1.0, 1234.0, 1446.0),
        ] {
            let Some((bin, d)) = self.binario(nome) else {
                continue;
            };
            let bin = bin.clone();
            let (da, a) = (da_x(&bin, &d, x0), da_x(&bin, &d, x1));
            self.opera(0.0, 420.0, false, |io, b, _| {
                type Riga = (Vec<Vec3>, Vec3);
                let mut prima: Option<Riga> = None;
                let n = ((a - da) / 1.5) as i32;
                for k in 0..=n {
                    let s = da + 1.5 * f64::from(k);
                    let (p, u) = sul_binario(&bin, &d, s);
                    let f = |o: f64| DVec2::new(p.x - u.y * o * lato, p.z + u.x * o * lato);
                    let w = f(2.0);
                    let ora = io
                        .rete
                        .quota_piazza(w.x, w.y, p.y + 0.6)
                        .filter(|y| y - p.y > 0.25)
                        .map(|y| {
                            let q = |o: f64, h: f64| {
                                let v = f(o);
                                io.p(v.x, y + h, v.y)
                            };
                            let giu = |o: f64| {
                                let v = f(o);
                                io.p(v.x, p.y - 0.1, v.y)
                            };
                            (
                                vec![
                                    giu(1.75),
                                    q(1.75, -0.12),
                                    q(1.69, -0.12),
                                    q(1.69, 0.004),
                                    q(2.05, 0.008),
                                    q(2.62, 0.009),
                                    q(2.72, 0.009),
                                    q(2.84, 0.009),
                                    q(3.13, 0.009),
                                ],
                                Vec3::new((u.y * lato) as f32, 0.0, (-u.x * lato) as f32),
                            )
                        });
                    if let (Some((v, fuori)), Some((w, _))) = (&prima, &ora) {
                        let cem = di(Strato::Cemento);
                        b.verso([v[0], w[0], w[1], v[1]], *fuori, &cem);
                        b.verso([v[1], w[1], w[2], v[2]], Vec3::NEG_Y, &cem);
                        b.verso([v[2], w[2], w[3], v[3]], *fuori, &di(Strato::Granito));
                        b.verso(
                            [v[3], w[3], w[4], v[4]],
                            Vec3::Y,
                            &di(Strato::Granito).colore(0xc3beb3),
                        );
                        b.verso([v[5], w[5], w[6], v[6]], Vec3::Y, &bianco);
                        b.verso([v[7], w[7], w[8], v[8]], Vec3::Y, &opaco(0xd0d0ca));
                    }
                    prima = ora;
                }
            });
        }
        self.opera(0.0, 420.0, false, |io, b, _| {
            for q in st.stalli.iter().chain(std::iter::once(&st.stalli_piazza)) {
                let (a, c) = (DVec2::new(q[0], q[1]), DVec2::new(q[2], q[3]));
                let l = a.distance(c);
                let u = (c - a) / l;
                io.striscia(b, a, c, 0.12, &bianco);
                let mut s = 0.0;
                while s <= l {
                    let p = a + u * s;
                    io.striscia(b, p, p + DVec2::new(-u.y, u.x) * q[4], 0.12, &bianco);
                    s += 2.5;
                }
            }
            // fermate dei bus: zigzag giallo; passaggio pedonale
            for (x0, z0, x1, z1) in [
                (1193.0, -359.6, 1226.0, -376.4),
                (1218.0, -376.2, 1246.0, -390.4),
                (1283.0, -377.4, 1300.0, -376.6),
            ] {
                let (a, c) = (DVec2::new(x0, z0), DVec2::new(x1, z1));
                let l = a.distance(c);
                let u = (c - a) / l;
                let v = DVec2::new(-u.y, u.x);
                let n = (l / 2.4).round() as i32;
                let mut p = a - v * 0.4;
                for k in 1..=n {
                    let r = a
                        + u * (f64::from(k) * l / f64::from(n))
                        + v * if k % 2 == 1 { -2.0 } else { -0.4 };
                    io.striscia(b, p, r, 0.14, &giallo);
                    p = r;
                }
            }
            for k in 0..6 {
                let k = f64::from(k);
                io.striscia(
                    b,
                    DVec2::new(1213.5 + k * 1.05, -371.0 - k * 1.9),
                    DVec2::new(1217.6 + k * 1.05, -373.0 - k * 1.9),
                    0.55,
                    &giallo,
                );
            }
            // isole tra le corsie dei bus
            for (x0, z0, x1, z1) in [
                (1201.0, -371.4, 1212.0, -377.0),
                (1219.0, -380.6, 1231.0, -386.8),
            ] {
                let (a, c) = (DVec2::new(x0, z0), DVec2::new(x1, z1));
                let m = (a + c) / 2.0;
                let y = io.suolo(m.x, m.y);
                b.posa(io.p(m.x, y, m.y), verso(c.x - a.x, c.y - a.y), |b| {
                    b.blocco(
                        Vec3::new(0.0, -0.1, 0.0),
                        Vec3::new(1.5, 0.48, a.distance(c) as f32),
                        0.03,
                        &di(Strato::Granito),
                    );
                });
            }
            // muretti con la ringhiera: testa dei binari e verso il binario 4
            let ferro = vernice(0x4b5054);
            for r in &st.ringhiere {
                for w in r.windows(2) {
                    let (a, c) = (DVec2::from(w[0]), DVec2::from(w[1]));
                    let l = a.distance(c);
                    b.sbarra(
                        io.p(a.x, 204.6, a.y),
                        io.p(c.x, 204.6, c.y),
                        0.3,
                        0.8,
                        &di(Strato::Cemento),
                    );
                    let n = ((l / 1.8).round() as i32).max(1);
                    for k in 0..=n {
                        let p = a.lerp(c, f64::from(k) / f64::from(n));
                        b.asta(
                            io.p(p.x, 204.9, p.y),
                            io.p(p.x, 206.0, p.y),
                            0.024,
                            8,
                            &ferro,
                        );
                    }
                    for (h, g) in [
                        (205.25, 0.012),
                        (205.5, 0.012),
                        (205.75, 0.012),
                        (206.02, 0.024),
                    ] {
                        b.asta(io.p(a.x, h, a.y), io.p(c.x, h, c.y), g, 8, &ferro);
                    }
                }
            }
        });
    }

    // -------------------------------------------------------------------------------- cartelli, orologi, panchine

    fn cartelli(&mut self) {
        let st = self.st;
        let ferro = vernice(FERRO);
        let lungo = Vec3::new(0.9985, 0.0, 0.0545);
        let traverso = Vec3::Z;
        // cartello leggibile dalle due parti: centro in basso, direzione, larghezza, altezza
        let doppio = |b: &mut Banco, c: Vec3, u: Vec3, w: f32, h: f32, f: Faccia, modo: f32| {
            let n = Vec3::new(-u.z, 0.0, u.x);
            b.sbarra(
                c - u * (w / 2.0 + 0.025) + Vec3::Y * h / 2.0,
                c + u * (w / 2.0 + 0.025) + Vec3::Y * h / 2.0,
                0.09,
                h + 0.04,
                &vernice(0x202226),
            );
            for s in [1.0f32, -1.0] {
                let q = c + n * 0.047 * s;
                b.figura_verso([q - u * s * w / 2.0, q + u * s * w / 2.0], h, f, modo);
            }
        };
        let ghisa: Vec<_> = st
            .colonne
            .iter()
            .filter(|c| c.tipo == "ghisa")
            .cloned()
            .collect();
        let acciaio_: Vec<_> = st
            .colonne
            .iter()
            .filter(|c| c.tipo == "acciaio")
            .cloned()
            .collect();
        let settore = |k: usize, n: usize| {
            [Faccia::SettoreA, Faccia::SettoreB, Faccia::SettoreC][(k / n).min(2)]
        };
        let mut orologi = Vec::new();
        self.opera(0.0, 210.0, false, |io, b, _| {
            b.cielo = 0.55;
            for (k, c) in ghisa.iter().enumerate() {
                let q = io.p(c.centro[0], 0.0, c.centro[2]);
                let p = |dx: f32, y: f32, dz: f32| Vec3::new(q.x + dx, y, q.z + dz);
                let appendi = |b: &mut Banco, c: Vec3| {
                    for o in [-0.5, 0.5] {
                        b.asta(
                            c + Vec3::Z * o,
                            Vec3::new(c.x, 209.55, c.z + o),
                            0.014,
                            6,
                            &ferro,
                        );
                    }
                };
                if k % 3 == 1 {
                    doppio(
                        b,
                        p(0.0, 207.35, -0.2),
                        lungo,
                        1.75,
                        0.34,
                        Faccia::Locarno,
                        modo::LUMINOSO,
                    );
                }
                if k % 6 == 3 {
                    orologi.push((p(1.6, 208.1, 1.0), Vec3::NEG_X, 0.42, true));
                }
                if k % 5 == 2 {
                    appendi(b, p(2.0, 208.5, 1.2));
                    doppio(
                        b,
                        p(2.0, 208.05, 0.9),
                        traverso,
                        0.5,
                        0.5,
                        Faccia::Num1,
                        modo::LUMINOSO,
                    );
                    doppio(
                        b,
                        p(2.0, 208.05, 1.45),
                        traverso,
                        0.5,
                        0.5,
                        settore(k, 8),
                        modo::LUMINOSO,
                    );
                }
                if k == 1 || k == 12 {
                    appendi(b, p(1.0, 208.5, 1.6));
                    doppio(
                        b,
                        p(1.0, 207.9, 1.6),
                        traverso,
                        2.6,
                        0.55,
                        Faccia::Tabellone1,
                        modo::LUMINOSO,
                    );
                }
            }
            for (k, c) in acciaio_.iter().enumerate() {
                let q = io.p(c.centro[0], 0.0, c.centro[2]);
                let p = |dx: f32, y: f32, dz: f32| Vec3::new(q.x + dx, y, q.z + dz);
                if k % 2 == 1 {
                    for o in [-0.26, 0.26] {
                        doppio(
                            b,
                            p(0.0, 207.35, o),
                            lungo,
                            1.75,
                            0.34,
                            Faccia::Locarno,
                            modo::LUMINOSO,
                        );
                    }
                }
                if k % 6 == 1 {
                    orologi.push((p(1.5, 208.1, 0.0), Vec3::NEG_X, 0.42, true));
                }
                if k % 4 == 0 {
                    for (o, t) in [
                        (-1.35, Faccia::Num3),
                        (-0.8, settore(k, 7)),
                        (0.8, settore(k, 7)),
                        (1.35, Faccia::Num2),
                    ] {
                        b.asta(p(0.9, 208.4, o), p(0.9, 209.5, o), 0.014, 6, &ferro);
                        doppio(b, p(0.9, 207.95, o), traverso, 0.5, 0.5, t, modo::LUMINOSO);
                    }
                }
                if k == 0 || k == 9 {
                    for (o, t) in [(-1.55, Faccia::Tabellone3), (1.55, Faccia::Tabellone2)] {
                        b.asta(p(-0.6, 208.4, o), p(-0.6, 209.5, o), 0.02, 6, &ferro);
                        doppio(
                            b,
                            p(-0.6, 207.95, o),
                            traverso,
                            2.5,
                            0.52,
                            t,
                            modo::LUMINOSO,
                        );
                    }
                }
            }
            // taxi e posteggi
            for (x, z, f) in [
                (1216.6, -325.2, Faccia::Taxi),
                (1184.6, -309.0, Faccia::Parcheggio),
                (1277.5, -386.0, Faccia::Parcheggio),
            ] {
                let y = io.suolo(x, z);
                b.asta(io.p(x, y, z), io.p(x, y + 2.8, z), 0.035, 10, &zinco());
                doppio(
                    b,
                    io.p(x, y + 2.1, z),
                    Vec3::new(0.95, 0.0, -0.3).normalize(),
                    0.62,
                    0.62,
                    f,
                    modo::STAMPA,
                );
            }
        });
        self.orologi.extend(orologi);
        // pannelli con manifesti e orari
        let mut pannelli: Vec<(f64, f64, Faccia, f64, f64)> = vec![
            (1181.8, -315.4, Faccia::Manifesto0, 1.0, 0.0),
            (1184.0, -350.5, Faccia::Orario, 0.05, -1.0),
        ];
        for (k, c) in ghisa.iter().enumerate() {
            let (x, z) = (c.centro[0], c.centro[2]);
            if k % 4 == 1 && k > 8 {
                self.oggetto(
                    Modello::Panchina,
                    x + 3.0,
                    z + 2.6,
                    verso(-0.0545, 0.9985) + PI,
                );
            }
            if k % 6 == 4 {
                self.cestoni(x + 1.0, z + 1.4);
            }
            if k % 7 == 5 {
                pannelli.push((
                    x + 2.8,
                    z + 0.9,
                    if k % 2 == 1 {
                        Faccia::Manifesto1
                    } else {
                        Faccia::Orario
                    },
                    0.9985,
                    0.0545,
                ));
            }
        }
        for (k, c) in acciaio_.iter().enumerate() {
            let (x, z) = (c.centro[0], c.centro[2]);
            if k % 3 == 1 {
                self.oggetto(Modello::Panchina, x + 3.4, z + 0.42, PI);
                self.oggetto(Modello::Panchina, x + 3.4, z - 0.42, 0.0);
            }
            if k % 5 == 2 {
                self.cestoni(x + 1.9, z);
            }
            if k == 0 || k == 13 {
                pannelli.push((x + 1.8, z, Faccia::Orario, 0.9985, 0.0545));
            }
        }
        for z in [-317.0, -325.0, -333.0, -341.0] {
            self.oggetto(
                Modello::Panchina,
                1177.4 + (-314.0 - z) * 0.053 + 1.2,
                z,
                PI / 2.0,
            );
        }
        for q in &st.fontanelle {
            self.oggetto(Modello::Fontanella, q[0], q[1], 0.0);
        }
        self.opera(0.0, 180.0, false, |io, b, _| {
            for (x, z, f, ux, uz) in &pannelli {
                let y = io.suolo(*x, *z);
                let u = Vec3::new(*ux as f32, 0.0, *uz as f32).normalize();
                let c = io.p(*x, y, *z);
                for s in [-0.62, 0.62] {
                    b.asta(c + u * s, c + u * s + Vec3::Y * 2.1, 0.03, 10, &zinco());
                }
                doppio(
                    b,
                    c + Vec3::Y * 0.5,
                    u,
                    1.1,
                    1.55,
                    *f,
                    if matches!(f, Faccia::Orario) {
                        modo::STAMPA
                    } else {
                        modo::LUMINOSO
                    },
                );
            }
        });
        // orologi: il quadrante lo disegna lo shader con l'ora del gioco
        let orologi = std::mem::take(&mut self.orologi);
        self.opera(0.0, 260.0, false, |_, b, _| {
            for (c, n, r, due) in &orologi {
                let u = Vec3::new(-n.z, 0.0, n.x);
                let t = if *due { 0.08 } else { 0.05 };
                b.con(
                    Affine3A::from_mat3_translation(glam::Mat3::from_cols(u, *n, u.cross(*n)), *c),
                    |b| {
                        b.tornio(
                            Vec3::ZERO,
                            &[
                                [0.0, -t],
                                [r * 1.06, -t],
                                [r * 1.08, -t * 0.6],
                                [r * 1.08, t * 0.6],
                                [r * 1.06, t],
                                [r * 1.0, t],
                            ],
                            36,
                            &vernice(0x24262a),
                        );
                    },
                );
                for s in if *due { vec![1.0f32, -1.0] } else { vec![1.0] } {
                    let q = *c + *n * (t + 0.002) * s;
                    let e = u * -s;
                    // quadrante rotondo ritagliato nella figura
                    let pen = Pennello {
                        strato: Strato::AsfaltoVecchio,
                        tinta: [1.0; 3],
                        parametro: modo::LUMINOSO,
                    };
                    let [u0, v0, u1, v1] = Faccia::Orologio.uv();
                    let uv = |x: f32, y: f32| {
                        Vec2::new(
                            u0 + (u1 - u0) * (0.5 + x * 0.475),
                            v0 + (v1 - v0) * (0.5 - y * 0.475),
                        )
                    };
                    let m = b.v(q, *n * s, uv(0.0, 0.0), &pen, 1.0);
                    let k = 40;
                    for i in 0..k {
                        let (sa, ca) = (i as f32 / k as f32 * TAU).sin_cos();
                        // e = destra di chi guarda
                        b.v(
                            q + (-e * ca + Vec3::Y * sa) * *r,
                            *n * s,
                            uv(ca, sa),
                            &pen,
                            1.0,
                        );
                    }
                    for i in 0..k {
                        b.tri(m, m + 1 + i, m + 1 + (i + 1) % k);
                    }
                }
                if *due {
                    b.asta(
                        *c + Vec3::Y * *r,
                        Vec3::new(c.x, 209.55, c.z),
                        0.02,
                        8,
                        &vernice(0x24262a),
                    );
                }
            }
        });
    }

    /// Contenitore a quattro bocche per la raccolta separata.
    fn cestoni(&mut self, x: f64, z: f64) {
        self.opera(0.0, 120.0, false, |io, b, _| {
            let y = io.suolo(x, z);
            b.posa(io.p(x, y, z), 0.0, |b| {
                b.terra = Some(y as f32);
                b.cassa(
                    Vec3::new(-0.75, 0.04, -0.25),
                    Vec3::new(0.75, 1.05, 0.25),
                    0.02,
                    &acciaio(),
                );
                b.cassa(
                    Vec3::new(-0.77, 1.05, -0.27),
                    Vec3::new(0.77, 1.09, 0.27),
                    0.008,
                    &vernice(0x3a3f43),
                );
                for (k, c) in [0x2c5fa8, 0xd9b51c, 0x3b8a4a, 0x55585c]
                    .into_iter()
                    .enumerate()
                {
                    let q = -0.54 + k as f32 * 0.36;
                    for s in [-1.0f32, 1.0] {
                        b.cassa(
                            Vec3::new(q - 0.16, 0.78, s * 0.252 - 0.006),
                            Vec3::new(q + 0.16, 1.0, s * 0.252 + 0.006),
                            0.004,
                            &vernice(c),
                        );
                        b.cassa(
                            Vec3::new(q - 0.1, 0.84, s * 0.258 - 0.004),
                            Vec3::new(q + 0.1, 0.9, s * 0.258 + 0.004),
                            0.002,
                            &opaco(0x0c0d0e),
                        );
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------------- chiosco, ingresso FART, magazzini, cabine

    fn vetrina(&self, b: &mut Banco, c: &[Vec2], y0: f32, y1: f32, base: f32) {
        let mut vetro = porta_tinta(Strato::Tessuto);
        vetro.tinta = [0.6; 3];
        b.prisma(c, y0 + base, y1, &vetro, None, None);
        b.prisma(
            c,
            y0 - 0.6,
            y0 + base,
            &di(Strato::Cemento).colore(0xb9b8b3),
            None,
            None,
        );
        for i in 0..c.len() {
            let (p, q) = (c[i], c[(i + 1) % c.len()]);
            let m = ((p.distance(q) / 1.6).round() as i32).max(1);
            for k in 0..m {
                let v = p.lerp(q, k as f32 / m as f32);
                b.cassa(
                    Vec3::new(v.x - 0.05, y0 + base, v.y - 0.05),
                    Vec3::new(v.x + 0.05, y1, v.y + 0.05),
                    0.008,
                    &vernice(FERRO),
                );
            }
        }
    }

    fn minori(&mut self) {
        let ferro = vernice(FERRO);
        let blu = vernice(0x1b57b5);
        let chiosco = self.pianta("chiosco");
        self.opera(0.0, 900.0, true, |io, b, _| {
            if chiosco.len() > 2 {
                io.vetrina(b, &chiosco, 203.9, 206.9, 0.7);
                b.prisma(
                    &chiosco,
                    206.9,
                    207.6,
                    &vernice(0x6f6a63),
                    Some(&di(Strato::Lamiera).colore(0x7c776d)),
                    None,
                );
            }
            for (x, z, f) in [
                (1184.7, -326.0, Faccia::Edicola),
                (1185.3, -339.0, Faccia::Caffe),
            ] {
                // sulla parete a ovest, chi guarda sta a ovest
                b.figura_verso(
                    [
                        io.p(x - 0.32, 207.0, z - 1.6),
                        io.p(x - 0.2, 207.0, z + 1.6),
                    ],
                    0.5,
                    f,
                    modo::LUMINOSO,
                );
            }
        });
        // portale blu con la scritta, volta di vetro sopra le scale mobili
        let volta = self.pianta("volta");
        self.opera(0.0, 900.0, true, |io, b, g| {
            for z in [-381.6, -373.4] {
                b.blocco(
                    io.p(1264.6, 206.65, z),
                    Vec3::new(1.0, 3.9, 0.5),
                    0.02,
                    &blu,
                );
            }
            b.blocco(
                io.p(1264.6, 208.15, -377.5),
                Vec3::new(1.0, 0.9, 8.7),
                0.02,
                &blu,
            );
            b.figura_verso(
                [io.p(1264.09, 207.8, -381.7), io.p(1264.09, 207.8, -373.3)],
                0.7,
                Faccia::Fart,
                modo::LUMINOSO,
            );
            b.prisma(
                &volta,
                204.0,
                205.9,
                &di(Strato::Cemento),
                Some(&opaco(0x202326)),
                None,
            );
            for k in 0..9 {
                let x = 1264.4 + f64::from(k) * 2.0;
                let (za, zb) = (-378.24 + f64::from(k) * 0.1, -372.97 + f64::from(k) * 0.1);
                let arco = |i: i32, dx: f64, dz: f64| {
                    let w = std::f64::consts::PI * f64::from(i) / 10.0;
                    io.p(
                        x + dx,
                        205.9 + w.sin() * 1.9,
                        (za + zb) / 2.0 - w.cos() * (zb - za) / 2.0 + dz,
                    )
                };
                let p: Vec<Vec3> = (0..=10).map(|i| arco(i, 0.0, 0.0)).collect();
                b.curva(&p, 0.045, 8, &zinco());
                if k < 8 {
                    for i in 0..10 {
                        g.foglio(
                            [
                                arco(i, 0.0, 0.0),
                                arco(i + 1, 0.0, 0.0),
                                arco(i + 1, 2.0, 0.1),
                                arco(i, 2.0, 0.1),
                            ],
                            &opaco(0xffffff),
                        );
                    }
                    for i in [2, 5, 8] {
                        b.asta(arco(i, 0.0, 0.0), arco(i, 2.0, 0.1), 0.02, 6, &zinco());
                    }
                }
            }
            // imbocco delle scale mobili: vano scuro, balaustre, pettini
            b.verso(
                [
                    io.p(1264.3, 204.8, -377.9),
                    io.p(1264.3, 204.8, -373.3),
                    io.p(1264.3, 207.4, -373.3),
                    io.p(1264.3, 207.4, -377.9),
                ],
                Vec3::NEG_X,
                &opaco(0x14171a),
            );
            for z in [-377.7, -376.2, -375.0, -373.5] {
                b.asta(
                    io.p(1262.95, 205.68, z),
                    io.p(1264.6, 205.62, z),
                    0.05,
                    10,
                    &gomma(0x1b1d20),
                );
                b.cassa(
                    io.p(1262.9, 204.8, z) - Vec3::Z * 0.03,
                    io.p(1264.4, 205.62, z) + Vec3::Z * 0.03,
                    0.01,
                    &acciaio(),
                );
            }
            for z in [-376.95, -374.25] {
                b.blocco(
                    io.p(1263.6, 204.8, z),
                    Vec3::new(1.5, 0.12, 1.05),
                    0.005,
                    &acciaio(),
                );
            }
            for z in [-375.2, -379.4] {
                b.blocco(
                    io.p(1258.6, 205.7, z),
                    Vec3::new(0.8, 2.0, 1.0),
                    0.04,
                    &vernice(0xd9d6cf),
                );
                b.blocco(
                    io.p(1258.6, 206.82, z),
                    Vec3::new(0.84, 0.25, 1.04),
                    0.03,
                    &vernice(0xd96a28),
                );
                b.figura_verso(
                    [
                        io.p(1258.19, 205.0, z - 0.42),
                        io.p(1258.19, 205.0, z + 0.42),
                    ],
                    1.5,
                    Faccia::Biglietti,
                    modo::LUMINOSO,
                );
            }
        });
        // ex scalo: piano di carico, pilastri di legno, tetto a due falde, bici su due piani
        let m = self.pianta("magazzino");
        if m.len() >= 6 {
            let (a, c, d, e) = (m[0], m[1], m[2], m[5]); // nord-est, sud-est, sud-ovest, nord-ovest
            let (basso, colmo) = (209.7f32, 210.95f32);
            self.opera(0.0, 900.0, true, |_, b, _| {
                b.prisma(
                    &m,
                    204.5,
                    206.2,
                    &di(Strato::Cemento),
                    Some(&di(Strato::Cemento)),
                    None,
                );
                let q3 = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
                let (e0, e1) = (a.lerp(c, 0.5), e.lerp(d, 0.5));
                let tetto = di(Strato::TegolePiane).colore(0x7a4a35);
                let assi = di(Strato::Legno).colore(0x8a6a4a);
                for (p, q) in [(a, e), (c, d)] {
                    let f = [q3(p, basso), q3(q, basso), q3(e1, colmo), q3(e0, colmo)];
                    b.verso(f, Vec3::Y, &tetto);
                    b.verso(f.map(|v| v - Vec3::Y * 0.05), Vec3::NEG_Y, &assi);
                    b.sbarra(q3(p, basso - 0.05), q3(q, basso - 0.05), 0.14, 0.2, &assi);
                    for k in 0..=9 {
                        let t = k as f32 / 9.0;
                        let s = p.lerp(q, 0.02 + t * 0.96).lerp(e0.lerp(e1, t), 0.12);
                        b.sbarra(q3(s, 206.2), q3(s, basso + 0.1), 0.18, 0.18, &assi);
                        b.sbarra(
                            q3(s, basso - 0.8),
                            q3(s.lerp(e0.lerp(e1, t), 0.18), basso),
                            0.1,
                            0.1,
                            &assi,
                        );
                    }
                }
                for (p, q, r) in [(a, c, e0), (e, d, e1)] {
                    let v = [q3(p, basso), q3(q, basso), q3(r, colmo), q3(r, colmo)];
                    b.verso(
                        v,
                        q3(r, 0.0) - q3(if r == e0 { e1 } else { e0 }, 0.0),
                        &assi,
                    );
                }
            });
            let mut caso = Caso::nuovo(515);
            let along = (e - a).normalize();
            for k in 0..46 {
                for f in [0.27f32, 0.73] {
                    if caso.capita(0.3) {
                        continue;
                    }
                    let t = 0.03 + k as f32 * 0.94 / 46.0;
                    let p = a.lerp(e, t).lerp(c.lerp(d, t), f);
                    let giro = verso(f64::from(-along.y), f64::from(along.x))
                        + if f < 0.5 { 0.0 } else { PI };
                    self.out.oggetti.push(
                        Oggetto::nuovo(
                            Modello::Bici,
                            DVec3::new(f64::from(p.x) + self.ox, 206.2, f64::from(p.y) + self.oz),
                            giro + caso.tra(-0.04, 0.04),
                        )
                        .tinto(*caso.scegli(&[0xa33a2c, 0x2f5f9a, 0x222222, 0x3f7f55, 0xc9c9c9])),
                    );
                }
            }
        }
        // ascensori e cabine d'attesa di vetro
        let (ascensori, cabine) = (self.st.ascensori.clone(), self.st.cabine.clone());
        self.opera(0.0, 600.0, true, |io, b, g| {
            b.cielo = 0.6;
            g.cielo = 0.6;
            for q in &ascensori {
                let y = 205.55f32;
                let c = io.p(q[0], 0.0, q[1]);
                let p = |x: f32, h: f32, z: f32| Vec3::new(c.x + x, y + h, c.z + z);
                b.cassa(
                    p(-1.55, -1.2, -1.25),
                    p(1.55, 0.3, 1.25),
                    0.02,
                    &di(Strato::Cemento),
                );
                b.cassa(
                    p(-1.7, 2.7, -1.4),
                    p(1.7, 3.1, 1.4),
                    0.03,
                    &vernice(0x6d7073),
                );
                b.cassa(p(-0.7, 0.3, -0.9), p(0.7, 2.5, 0.9), 0.02, &acciaio());
                for x in [-1.5, 1.5] {
                    for z in [-1.2, 1.2] {
                        b.cassa(
                            p(x - 0.06, 0.0, z - 0.06),
                            p(x + 0.06, 2.7, z + 0.06),
                            0.01,
                            &ferro,
                        );
                    }
                }
                for x in [-1.5, 1.5] {
                    g.foglio(
                        [
                            p(x, 0.3, -1.14),
                            p(x, 0.3, 1.14),
                            p(x, 2.7, 1.14),
                            p(x, 2.7, -1.14),
                        ],
                        &opaco(0xffffff),
                    );
                }
                for z in [-1.2, 1.2] {
                    g.foglio(
                        [
                            p(-1.44, 0.3, z),
                            p(1.44, 0.3, z),
                            p(1.44, 2.7, z),
                            p(-1.44, 2.7, z),
                        ],
                        &opaco(0xffffff),
                    );
                }
                b.cassa(
                    p(-0.5, 2.62, -0.1),
                    p(0.5, 2.69, 0.1),
                    0.0,
                    &Pennello::nuovo(Strato::Bianco)
                        .tinto([1.0, 0.97, 0.9])
                        .con(acceso(30.0)),
                );
            }
            for c in &cabine {
                let y = io.suolo(c.centro[0], c.centro[2]);
                let [l, w, h] = c.misure;
                b.posa(
                    io.p(c.centro[0], y, c.centro[2]),
                    verso(c.avanti[0], c.avanti[1]) - PI / 2.0,
                    |b| {
                        // x locale = lungo il marciapiede
                        b.cassa(
                            Vec3::new(-l / 2.0, -0.05, -w / 2.0),
                            Vec3::new(l / 2.0, 0.08, w / 2.0),
                            0.01,
                            &di(Strato::Granito),
                        );
                        b.cassa(
                            Vec3::new(-l / 2.0 - 0.05, h - 0.3, -w / 2.0 - 0.05),
                            Vec3::new(l / 2.0 + 0.05, h, w / 2.0 + 0.05),
                            0.02,
                            &vernice(0x33363a),
                        );
                        for k in 0..=5 {
                            for s in [-1.0f32, 1.0] {
                                let x = (k as f32 / 5.0 - 0.5) * (l - 0.08);
                                b.cassa(
                                    Vec3::new(x - 0.04, 0.05, s * w / 2.0 - 0.04),
                                    Vec3::new(x + 0.04, h - 0.3, s * w / 2.0 + 0.04),
                                    0.008,
                                    &ferro,
                                );
                            }
                        }
                        for s in [-0.45f32, 0.45] {
                            for k in 0..3 {
                                b.cassa(
                                    Vec3::new(
                                        -l / 2.0 + 0.6,
                                        0.44,
                                        s + (k as f32 - 1.0) * 0.12 - 0.05,
                                    ),
                                    Vec3::new(
                                        l / 2.0 - 0.6,
                                        0.48,
                                        s + (k as f32 - 1.0) * 0.12 + 0.05,
                                    ),
                                    0.006,
                                    &di(Strato::Legno).colore(0x9a7148),
                                );
                            }
                            for x in [-2.4f32, 0.0, 2.4] {
                                b.cassa(
                                    Vec3::new(x - 0.03, 0.08, s - 0.16),
                                    Vec3::new(x + 0.03, 0.44, s + 0.16),
                                    0.005,
                                    &ferro,
                                );
                            }
                        }
                        b.cassa(
                            Vec3::new(-1.6, h - 0.33, -0.08),
                            Vec3::new(1.6, h - 0.29, 0.08),
                            0.0,
                            &Pennello::nuovo(Strato::Bianco)
                                .tinto([1.0, 0.97, 0.9])
                                .con(acceso(30.0)),
                        );
                    },
                );
                g.posa(
                    io.p(c.centro[0], y, c.centro[2]),
                    verso(c.avanti[0], c.avanti[1]) - PI / 2.0,
                    |g| {
                        let b = opaco(0xffffff);
                        for s in [-1.0f32, 1.0] {
                            let z = s * w / 2.0;
                            g.foglio(
                                [
                                    Vec3::new(-l / 2.0, 0.1, z),
                                    Vec3::new(l / 2.0, 0.1, z),
                                    Vec3::new(l / 2.0, h - 0.32, z),
                                    Vec3::new(-l / 2.0, h - 0.32, z),
                                ],
                                &b,
                            );
                            let x = s * l / 2.0;
                            g.foglio(
                                [
                                    Vec3::new(x, 0.1, -w / 2.0),
                                    Vec3::new(x, 0.1, 0.15),
                                    Vec3::new(x, h - 0.32, 0.15),
                                    Vec3::new(x, h - 0.32, -w / 2.0),
                                ],
                                &b,
                            );
                        }
                    },
                );
            }
        });
        for q in &ascensori {
            self.neon(q[0], 208.1, q[1]);
        }
        self.scalo();
    }

    /// Il magazzino merci di fine Ottocento: intonaco azzurrino, lesene di mattoni, sopralzo di legno.
    fn scalo(&mut self) {
        let (cx, cz, l, w) = (1477.0, -326.0, 21.6f32, 12.6f32);
        let (ex, ez) = (0.9985f32, -0.0535f32);
        let c = self.p(cx, 0.0, cz);
        let p = move |s: f32, h: f32, d: f32| {
            Vec3::new(c.x + ex * s - ez * d, h, c.z + ez * s + ex * d)
        };
        let (dir, giu) = (Vec3::new(ex, 0.0, ez), Vec3::new(-ez, 0.0, ex));
        let (base, gronda) = (205.2f32, 210.7f32);
        let suolo = [(-l / 2.0, w / 2.0), (l / 2.0, w / 2.0), (l / 2.0, -w / 2.0)]
            .iter()
            .map(|(s, d)| {
                let q = p(*s, 0.0, *d);
                (self.terreno)(f64::from(q.x) + self.ox, f64::from(q.z) + self.oz) as f32
            })
            .fold(base, f32::min)
            - 0.5;
        self.opera(0.0, 1200.0, true, |_, b, _| {
            let legno = di(Strato::Legno).colore(0xa9783f);
            let mattone = di(Strato::Mattoni).colore(0x9c4a34);
            let intonaco = di(Strato::IntonacoRuvido).colore(0x7d8791);
            let tetto = di(Strato::TegolePiane).colore(0x6b4a3a);
            let piede = [
                p(-l / 2.0, 0.0, -w / 2.0),
                p(l / 2.0, 0.0, -w / 2.0),
                p(l / 2.0, 0.0, w / 2.0),
                p(-l / 2.0, 0.0, w / 2.0),
            ]
            .map(|v| Vec2::new(v.x, v.z));
            b.prisma(&piede, suolo, base, &di(Strato::MuroSasso), None, None);
            for (o, d, f, lungo, n) in [
                (p(-l / 2.0, base, w / 2.0), dir, giu, l, 6),
                (p(-l / 2.0, base, -w / 2.0), dir, -giu, l, 6),
                (p(l / 2.0, base, w / 2.0), -giu, dir, w, 2),
                (p(-l / 2.0, base, w / 2.0), -giu, -dir, w, 2),
            ] {
                let vani: Vec<Vano> = (0..n)
                    .map(|k| {
                        let s = (k as f32 + 0.5) * lungo / n as f32;
                        if n == 6 {
                            Vano {
                                s: [s - 0.6, s + 0.6],
                                h: [0.3, 3.6],
                                arco: true,
                                prof: 0.12,
                                fondo: Some(0xe6e4df),
                                ..VANO
                            }
                        } else {
                            Vano {
                                s: [s - 1.0, s + 1.0],
                                h: [2.2, 4.0],
                                ..VANO
                            }
                        }
                    })
                    .collect();
                let q = Parete {
                    o,
                    d,
                    f,
                    lungo,
                    alto: gronda - base,
                };
                q.disegna(b, &vani, &[(9.0, intonaco)]);
                for k in 0..=3 {
                    let s = k as f32 * lungo / 3.0;
                    q.r(
                        b,
                        [(s - 0.4).max(0.0), (s + 0.4).min(lungo)],
                        [0.0, gronda - base],
                        0.08,
                        &mattone,
                    );
                }
                q.r(
                    b,
                    [0.0, lungo],
                    [gronda - base - 0.35, gronda - base],
                    0.1,
                    &mattone,
                );
            }
            let (a, z, m) = (-l / 2.0 - 0.8, l / 2.0 + 0.8, -1.5);
            let mut falda = |s0: f32, s1: f32, d0: f32, h0: f32, d1: f32, h1: f32| {
                for q in [-1.0f32, 1.0] {
                    let f = [
                        p(s0, h0, d0 * q),
                        p(s1, h0, d0 * q),
                        p(s1, h1, d1 * q),
                        p(s0, h1, d1 * q),
                    ];
                    b.verso(f, Vec3::Y, &tetto);
                    b.verso(f.map(|v| v - Vec3::Y * 0.12), Vec3::NEG_Y, &legno);
                    b.sbarra(
                        p(s0, h0 - 0.05, d0 * q),
                        p(s1, h0 - 0.05, d0 * q),
                        0.12,
                        0.16,
                        &legno,
                    );
                }
            };
            falda(a, m, 7.1, 210.5, 0.0, 213.55);
            falda(m, z, 7.1, 210.5, 3.4, 212.05);
            falda(m - 0.5, z, 4.3, 213.75, 0.0, 215.4);
            for q in [-1.0f32, 1.0] {
                let lungo = l / 2.0 - m;
                let vani: Vec<Vano> = (0..4)
                    .map(|k| {
                        let s = (k as f32 + 0.5) * lungo / 4.0;
                        Vano {
                            s: [s - 0.7, s + 0.7],
                            h: [0.6, 1.9],
                            ..VANO
                        }
                    })
                    .collect();
                Parete {
                    o: p(m, 211.9, 3.4 * q),
                    d: dir,
                    f: giu * q,
                    lungo,
                    alto: 2.25,
                }
                .disegna(b, &vani, &[(9.0, legno)]);
            }
            for (s, v) in [(m, -dir), (l / 2.0, dir)] {
                b.verso(
                    [
                        p(s, 211.8, -3.4),
                        p(s, 211.8, 3.4),
                        p(s, 214.1, 3.4),
                        p(s, 214.1, -3.4),
                    ],
                    v,
                    &legno,
                );
                b.verso(
                    [
                        p(s, 214.1, -3.4),
                        p(s, 214.1, 3.4),
                        p(s, 215.3, 0.0),
                        p(s, 215.3, 0.0),
                    ],
                    v,
                    &legno,
                );
                b.verso(
                    [
                        p(s, 210.6, -6.3),
                        p(s, 210.6, 6.3),
                        p(s, 212.0, 3.4),
                        p(s, 212.0, -3.4),
                    ],
                    v,
                    &legno,
                );
            }
            b.verso(
                [
                    p(-l / 2.0, 210.6, -6.3),
                    p(-l / 2.0, 210.6, 6.3),
                    p(-l / 2.0, 213.4, 0.0),
                    p(-l / 2.0, 213.4, 0.0),
                ],
                -dir,
                &legno,
            );
        });
    }

    // -------------------------------------------------------------------------------------- palma, bandiere, aiuola

    fn verde(&mut self) {
        let st = self.st;
        let mut caso = Caso::nuovo(5);
        let [x, z] = st.palma;
        let y = (self.terreno)(x, z);
        let c = self.p(x, y, z);
        for vicino in [true, false] {
            self.opera(
                if vicino { 0.0 } else { 60.0 },
                if vicino { 60.0 } else { 600.0 },
                true,
                |_, b, _| {
                    // aiuola tonda di granito con i fiori, tronco a squame, corona di fronde pennate
                    b.tornio(
                        c,
                        &[[3.05, -0.4], [3.0, 0.38], [2.75, 0.4], [2.72, 0.28]],
                        36,
                        &di(Strato::Granito),
                    );
                    b.tornio(c, &[[2.75, 0.28], [0.0, 0.36]], 24, &di(Strato::Terra));
                    for k in 0..if vicino { 220 } else { 40 } {
                        let a = caso.tra(0.0, TAU);
                        let r = 0.7 + caso.uno().sqrt() * 1.9;
                        let p = c + Vec3::new(a.cos() * r, 0.36, a.sin() * r);
                        let col = [0xd23b2e, 0xe8c12c, 0x3f7a34, 0xd86a9a, 0x4e7a30][k % 5];
                        ciuffo(
                            b,
                            p,
                            if vicino { 0.14 } else { 0.3 },
                            if vicino { 5 } else { 3 },
                            col,
                            &mut caso,
                        );
                    }
                    let tronco = di(Strato::TroncoPalma);
                    for k in 0..16 {
                        let h = 0.3 + k as f32 * 0.25;
                        b.tornio(
                            c + Vec3::Y * h,
                            &[[0.36, 0.0], [0.46, 0.17], [0.4, 0.26]],
                            14,
                            &tronco,
                        );
                    }
                    let cima = c + Vec3::Y * 4.35;
                    for k in 0..64 {
                        let giro = k as f32 * 2.39996;
                        let su = 1.25 - 1.75 * (k as f32 / 64.0);
                        fronda(
                            b,
                            cima,
                            giro,
                            su,
                            3.9 + caso.uno() * 0.8,
                            if k % 3 == 0 { 0x5b7834 } else { 0x44632a },
                            vicino,
                            &mut caso,
                        );
                    }
                    for k in 0..5 {
                        let a = k as f32 * 1.26;
                        b.serpe(
                            &[
                                cima,
                                cima + Vec3::new(a.cos() * 0.8, -0.2, a.sin() * 0.8),
                                cima + Vec3::new(a.cos() * 1.1, -0.9, a.sin() * 1.1),
                            ],
                            &|t| 0.04 + 0.12 * t,
                            6,
                            &opaco(0xc9771f),
                        );
                    }
                },
            );
        }
        // la rotonda in mezzo alla piazza
        let [ax, az] = st.aiuola;
        let g = self.suolo(ax, az);
        let c = self.p(ax, g, az);
        for vicino in [true, false] {
            self.opera(
                if vicino { 0.0 } else { 60.0 },
                if vicino { 60.0 } else { 420.0 },
                true,
                |_, b, _| {
                    b.tornio(
                        c,
                        &[[2.35, -0.3], [2.3, 0.3], [2.1, 0.33], [2.08, 0.26]],
                        36,
                        &di(Strato::Granito),
                    );
                    b.tornio(c, &[[2.1, 0.26], [0.0, 0.42]], 24, &di(Strato::Terra));
                    for k in 0..if vicino { 260 } else { 60 } {
                        let a = caso.tra(0.0, TAU);
                        let r = 0.35 + caso.uno().sqrt() * 1.65;
                        let p = c + Vec3::new(a.cos() * r, 0.3 + (2.1 - r) * 0.05, a.sin() * r);
                        ciuffo(
                            b,
                            p,
                            if r < 1.0 { 0.26 } else { 0.15 },
                            6,
                            if r < 1.0 {
                                [0x47702f, 0x5b8038, 0x6b8f3d][k % 3]
                            } else {
                                [0xd8403a, 0xf0ead8, 0x4e7a30, 0xe8c12c][k % 4]
                            },
                            &mut caso,
                        );
                    }
                },
            );
        }
        self.out.oggetti.push(Oggetto::nuovo(
            Modello::LampioneParco,
            DVec3::new(ax, g + 0.3, az),
            0.0,
        ));
        self.out.lampade.push(Lampione {
            piede: DVec3::new(ax, g, az),
            lampada: DVec3::new(ax, g + 0.3 + f64::from(super::strada::LAMPADA_PARCO), az),
            verso: DVec2::X,
            antico: true,
            neon: false,
        });
        // bandiere, mosse appena dal vento
        let bandiere = st.bandiere.clone();
        self.opera(0.0, 450.0, true, |io, b, _| {
            for (k, q) in bandiere.iter().enumerate() {
                let y = io
                    .rete
                    .quota_piazza(q[0], q[1], 204.0)
                    .unwrap_or_else(|| (io.terreno)(q[0], q[1]));
                let c = io.p(q[0], y, q[1]);
                b.tornio(
                    c,
                    &[
                        [0.09, -0.3],
                        [0.09, 0.4],
                        [0.055, 0.45],
                        [0.03, 9.0],
                        [0.05, 9.02],
                        [0.05, 9.08],
                        [0.0, 9.12],
                    ],
                    12,
                    &vernice(0xe4e6e7),
                );
                let f = [
                    Faccia::Bandiera0,
                    Faccia::Bandiera1,
                    Faccia::Bandiera2,
                    Faccia::Bandiera3,
                    Faccia::Bandiera4,
                ][k % 5];
                let n = 10;
                let p = |i: usize| {
                    let o = i as f32 / n as f32;
                    let onda = (o * 7.0 + k as f32).sin() * 0.11 * o;
                    c + Vec3::new(0.05 + o * 1.25, 6.95 - o * o * 0.35, onda + o * 0.45)
                };
                for i in 0..n {
                    let (a, z) = (p(i), p(i + 1));
                    let su = Vec3::Y * 1.9;
                    let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                    b.ritaglio(
                        [a, z, z + su, a + su],
                        f,
                        [t0, 0.0, t1, 1.0],
                        modo::STAMPA,
                        [1.0; 3],
                    );
                }
            }
        });
        // piazzale dei bus: lampioni con lo sbraccio, sul marciapiede appena fuori dalla tettoia, rivolti alla corsia
        for (x, z, dx, dz) in PIAZZALE {
            let y = self.suolo(x, z);
            let verso = DVec2::new(dx, dz).normalize();
            let l = Lampione {
                piede: DVec3::new(x, y, z),
                lampada: DVec3::new(x + verso.x * 1.9, y + 8.0, z + verso.y * 1.9),
                verso,
                antico: false,
                neon: false,
            };
            self.opera(0.0, 420.0, true, |io, b, _| {
                let c = io.p(x, y, z);
                let d = Vec3::new(verso.x as f32, 0.0, verso.y as f32);
                b.tornio(
                    c,
                    &[
                        [0.15, -0.1],
                        [0.15, 0.02],
                        [0.09, 0.05],
                        [0.085, 1.1],
                        [0.06, 1.16],
                        [0.05, 7.5],
                    ],
                    12,
                    &zinco(),
                );
                let braccio: Vec<Vec3> = (0..=6)
                    .map(|k| {
                        let (s, co) = (k as f32 / 6.0 * std::f32::consts::FRAC_PI_2).sin_cos();
                        c + Vec3::Y * (7.45 + 0.6 * s) + d * (1.6 * (1.0 - co))
                    })
                    .collect();
                b.curva(&braccio, 0.042, 8, &zinco());
                b.con(
                    glam::Affine3A::from_rotation_translation(
                        glam::Quat::from_rotation_arc(Vec3::NEG_Z, d),
                        c + Vec3::Y * 8.05 + d * 1.9,
                    ),
                    |b| {
                        b.cassa(
                            Vec3::new(-0.16, -0.045, -0.34),
                            Vec3::new(0.16, 0.05, 0.34),
                            0.03,
                            &vernice(0x54595d),
                        );
                        b.quadro(
                            [
                                Vec3::new(-0.12, -0.047, -0.28),
                                Vec3::new(0.12, -0.047, -0.28),
                                Vec3::new(0.12, -0.047, 0.28),
                                Vec3::new(-0.12, -0.047, 0.28),
                            ],
                            &Pennello::nuovo(Strato::Bianco)
                                .tinto([1.0, 0.86, 0.66])
                                .con(acceso(120.0)),
                        );
                    },
                );
            });
            self.out.lampade.push(l);
        }
        // lampioni alti del posteggio e del piazzale
        for (x, z, h) in [
            (1204.0, -327.4, 4.5),
            (1222.0, -324.4, 4.5),
            (1262.0, -322.6, 4.5),
            (1295.6, -396.5, 9.0),
            (1330.0, -394.2, 9.0),
            (1368.0, -390.0, 9.0),
            (1402.0, -386.0, 9.0),
            (1438.0, -384.0, 9.0),
            (1400.0, -374.0, 9.0),
        ] {
            let y = self.suolo(x, z);
            self.opera(0.0, 420.0, true, |io, b, _| {
                let c = io.p(x, y, z);
                let h = h as f32;
                b.tornio(
                    c,
                    &[
                        [0.13, -0.1],
                        [0.13, 0.03],
                        [0.08, 0.06],
                        [0.05, h],
                        [0.06, h + 0.02],
                    ],
                    12,
                    &zinco(),
                );
                b.tornio(
                    c + Vec3::Y * h,
                    &[
                        [0.0, -0.02],
                        [0.3, -0.02],
                        [0.32, 0.02],
                        [0.2, 0.1],
                        [0.0, 0.13],
                    ],
                    20,
                    &vernice(0x54595d),
                );
                b.disco(
                    c + Vec3::Y * (h - 0.022),
                    Vec3::NEG_Y,
                    0.25,
                    20,
                    &Pennello::nuovo(Strato::Bianco)
                        .tinto([1.0, 0.86, 0.66])
                        .con(acceso(120.0)),
                );
            });
            self.out.lampade.push(Lampione {
                piede: DVec3::new(x, y, z),
                lampada: DVec3::new(x, y + h - 0.05, z),
                verso: DVec2::X,
                antico: h < 6.0,
                neon: false,
            });
        }
    }

    // ---------------------------------------------------------------------------------------------- mezzi fermi

    fn mezzi(&mut self) {
        let st = self.st;
        for t in &st.treni {
            let rame = t.tipo == "rame";
            let m = match (rame, t.variante != 0) {
                (false, true) => Modello::TiloTesta,
                (false, false) => Modello::TiloMezzo,
                (true, true) => Modello::GottardoTesta,
                (true, false) => Modello::GottardoMezzo,
            };
            let s = if t.variante == -1 { -1.0 } else { 1.0 };
            self.out.oggetti.push(Oggetto::nuovo(
                m,
                DVec3::from(t.centro),
                verso(t.avanti[0] * s, t.avanti[1] * s),
            ));
        }
        for t in &st.bus {
            let m = if t.tipo == "posta" {
                Modello::BusPosta
            } else {
                Modello::BusSnodato
            };
            let y = self.suolo(t.centro[0], t.centro[2]);
            self.out.oggetti.push(Oggetto::nuovo(
                m,
                DVec3::new(t.centro[0], y, t.centro[2]),
                verso(t.avanti[0], t.avanti[1]),
            ));
        }
        let mut caso = Caso::nuovo(88);
        for t in &st.auto {
            let y = self
                .rete
                .quota_piazza(t.centro[0], t.centro[2], 204.5)
                .unwrap_or_else(|| (self.terreno)(t.centro[0], t.centro[2]));
            let m = [
                Modello::AutoCompatta,
                Modello::AutoFamiliare,
                Modello::AutoFurgone,
            ][caso.pesato(&[0.5, 0.4, 0.1])];
            self.out.oggetti.push(
                Oggetto::nuovo(
                    m,
                    DVec3::new(t.centro[0], y + 0.01, t.centro[2]),
                    verso(t.avanti[0], t.avanti[1]),
                )
                .tinto(AUTO[(t.variante.max(0) as usize) % 7]),
            );
        }
    }
}

/// Lampioni del piazzale dei bus: piede (x, z) e verso dello sbraccio.
const PIAZZALE: [(f64, f64, f64, f64); 6] = [
    (1183.5, -356.8, -0.44, -0.9),
    (1194.0, -359.95, -0.44, -0.9),
    (1213.6, -369.5, -0.44, -0.9),
    (1228.8, -376.55, -0.44, -0.9),
    (1247.0, -378.0, 0.0, -1.0),
    (1285.0, -376.2, 0.0, -1.0),
];

/// Le due rotaie tra due progressive: `q(s)` = piano del ferro e direzione.
pub fn rotaie(
    b: &mut Banco,
    q: &dyn Fn(f64) -> (Vec3, Vec3),
    tratto: [f64; 2],
    vicino: bool,
    scarto: f32,
) {
    let l = tratto[1] - tratto[0];
    let n = ((l / if vicino { 3.0 } else { 8.0 }).ceil() as i32).max(1);
    // ruggine sul gambo, acciaio vivo sul piano di rotolamento
    let ruggine = di(Strato::Metallo).colore(0x5a4334);
    let lucida = acciaio();
    let profilo: &[(f32, f32, f32, f32, bool)] = if vicino {
        &[
            (-0.07, 0.02, -0.07, 0.035, false),
            (-0.07, 0.035, -0.012, 0.06, false),
            (-0.012, 0.06, -0.012, 0.15, false),
            (-0.012, 0.15, -0.036, 0.16, false),
            (-0.036, 0.16, -0.036, 0.185, false),
            (-0.036, 0.185, 0.036, 0.185, true),
            (0.036, 0.185, 0.036, 0.16, false),
            (0.036, 0.16, 0.012, 0.15, false),
            (0.012, 0.15, 0.012, 0.06, false),
            (0.012, 0.06, 0.07, 0.035, false),
            (0.07, 0.035, 0.07, 0.02, false),
        ]
    } else {
        &[
            (-0.05, 0.02, -0.036, 0.185, false),
            (-0.036, 0.185, 0.036, 0.185, true),
            (0.036, 0.185, 0.05, 0.02, false),
        ]
    };
    for k in 0..n {
        let s = |k: i32| tratto[0] + l * f64::from(k) / f64::from(n);
        let ((p0, u0), (p1, u1)) = (q(s(k)), q(s(k + 1)));
        for c in [-0.755f32, 0.755] {
            let g = |p: Vec3, u: Vec3, o: f32, h: f32| {
                p + Vec3::new(-u.z, 0.0, u.x) * (c + o + scarto) + Vec3::Y * h
            };
            for (o0, h0, o1, h1, su) in profilo {
                let f = [
                    g(p0, u0, *o0, *h0),
                    g(p1, u1, *o0, *h0),
                    g(p1, u1, *o1, *h1),
                    g(p0, u0, *o1, *h1),
                ];
                let lato = Vec3::new(-u0.z, 0.0, u0.x);
                // fuori = perpendicolare al profilo percorso da sinistra a destra
                let nor = Vec3::Y * (o1 - o0) - lato * (h1 - h0);
                b.verso(f, nor, if *su { &lucida } else { &ruggine });
            }
        }
    }
}

/// Le traverse, ogni `passo` metri. Oltre `cemento` metri dall'inizio sono di cemento. `tieni` può toglierne.
pub fn traverse(
    b: &mut Banco,
    q: &dyn Fn(f64) -> (Vec3, Vec3),
    tratto: [f64; 2],
    passo: f64,
    cemento: Option<f64>,
    scarto: f32,
    tieni: &dyn Fn(f64) -> bool,
) {
    let mut k = (tratto[0] / passo).ceil() as i64;
    while (k as f64) * passo < tratto[1] {
        let s = k as f64 * passo;
        k += 1;
        if !tieni(s) {
            continue;
        }
        let (p, u) = q(s);
        let mut c = Caso::nuovo(k as u64 * 77);
        let di_cemento = cemento.is_some_and(|m| s > m);
        let tono = c.tra(0.75, 1.15);
        let mut pen = if di_cemento {
            di(Strato::Cemento).colore(0x97938a)
        } else {
            di(Strato::Legno).colore(0x5b4a3b)
        };
        pen.tinta = pen.tinta.map(|v| v * tono);
        let x = Vec3::new(-u.z, 0.0, u.x);
        let m = Affine3A::from_mat3_translation(
            glam::Mat3::from_cols(x, Vec3::Y, x.cross(Vec3::Y)),
            p + x * scarto,
        );
        b.con(m, |b| {
            let w = 0.12;
            // si vedono solo il piano e i fianchi
            let (y0, y1) = (-0.09, 0.02);
            let v = Vec3::new;
            b.quadro(
                [
                    v(-1.3, y1, w),
                    v(1.3, y1, w),
                    v(1.3, y1, -w),
                    v(-1.3, y1, -w),
                ],
                &pen,
            );
            b.quadro_ao(
                [v(-1.3, y0, w), v(1.3, y0, w), v(1.3, y1, w), v(-1.3, y1, w)],
                &pen,
                [0.4, 0.4, 1.0, 1.0],
            );
            b.quadro_ao(
                [
                    v(1.3, y0, -w),
                    v(-1.3, y0, -w),
                    v(-1.3, y1, -w),
                    v(1.3, y1, -w),
                ],
                &pen,
                [0.4, 0.4, 1.0, 1.0],
            );
            for e in [-1.0f32, 1.0] {
                let f = [
                    v(e * 1.3, y0, w),
                    v(e * 1.3, y0, -w),
                    v(e * 1.3, y1, -w),
                    v(e * 1.3, y1, w),
                ];
                b.verso(f, Vec3::X * e, &pen);
                // piastra e caviglie
                let r = di(Strato::Metallo).colore(0x4d3a2e);
                b.quadro(
                    [
                        v(e * 0.755 - 0.17, y1 + 0.006, 0.08),
                        v(e * 0.755 + 0.17, y1 + 0.006, 0.08),
                        v(e * 0.755 + 0.17, y1 + 0.006, -0.08),
                        v(e * 0.755 - 0.17, y1 + 0.006, -0.08),
                    ],
                    &r,
                );
            }
        });
    }
}

fn respingente(b: &mut Banco) {
    let v = Vec3::new;
    let g = opaco(0x3a3c40);
    for x in [-0.78f32, 0.78] {
        b.sbarra(v(x, 0.2, -1.5), v(x, 1.25, 0.55), 0.18, 0.24, &g);
        b.sbarra(v(x, 0.2, 0.55), v(x, 1.4, 0.55), 0.2, 0.28, &g);
        b.sbarra(v(x, 0.22, -1.6), v(x, 0.22, 1.6), 0.2, 0.12, &g);
        b.asta(
            v(x * 1.1, 1.05, 0.7),
            v(x * 1.1, 1.05, 1.13),
            0.085,
            12,
            &zinco(),
        );
        b.asta(
            v(x * 1.1, 1.05, 1.13),
            v(x * 1.1, 1.05, 1.19),
            0.22,
            20,
            &gomma(0x2b2d30),
        );
    }
    b.cassa(v(-1.25, 0.86, 0.48), v(1.25, 1.26, 0.72), 0.02, &g);
    for k in 0..5 {
        let x = -1.1 + k as f32 * 0.45;
        b.cassa(
            v(x, 0.9, 0.72),
            v(x + 0.22, 1.22, 0.726),
            0.0,
            &vernice(if k % 2 == 0 { 0xb8151c } else { 0xf0f0ec }),
        );
    }
    // fanale rosso
    b.cassa(
        v(-0.12, 1.3, 0.55),
        v(0.12, 1.56, 0.68),
        0.02,
        &gomma(0x1a1b1d),
    );
    b.con(
        Affine3A::from_rotation_translation(Quat::from_rotation_x(PI / 2.0), v(0.0, 1.43, 0.68)),
        |b| {
            b.tornio(
                Vec3::ZERO,
                &[[0.075, 0.0], [0.07, 0.012], [0.0, 0.016]],
                16,
                &Pennello::nuovo(Strato::Bianco)
                    .tinto([1.0, 0.03, 0.02])
                    .con(acceso(8.0)),
            );
        },
    );
}

/// Ciuffo di foglie o petali: piccole facce che si aprono da un punto.
fn ciuffo(b: &mut Banco, p: Vec3, r: f32, n: usize, colore: u32, caso: &mut Caso) {
    let pen = opaco(colore);
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + caso.uno();
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let s = Vec3::new(-a.sin(), 0.0, a.cos()) * r * 0.32;
        let (m, e) = (
            p + d * r * 0.45 + Vec3::Y * r * 0.9,
            p + d * r + Vec3::Y * r * caso.tra(0.5, 1.2),
        );
        let base = b.f.posizioni.len() as u32;
        for (q, n) in [(p, 0.6), (m - s, 1.0), (e, 1.0), (m + s, 1.0)] {
            b.v(q, (d * 0.4 + Vec3::Y).normalize(), Vec2::ZERO, &pen, n);
        }
        b.f.indici.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}

/// Fronda di palma: una costa curva con le foglioline a pettine sui due lati.
#[allow(clippy::too_many_arguments)]
fn fronda(
    b: &mut Banco,
    cima: Vec3,
    giro: f32,
    su: f32,
    lunga: f32,
    colore: u32,
    vicino: bool,
    caso: &mut Caso,
) {
    let pen = opaco(colore);
    let costa = opaco(0x8a8a4a);
    let dir = Vec3::new(giro.cos(), 0.0, giro.sin());
    let lato = Vec3::new(-giro.sin(), 0.0, giro.cos());
    let n = 9;
    let mut p = vec![cima];
    let mut w = su;
    for _ in 0..n {
        let q = p[p.len() - 1] + (dir * w.cos() + Vec3::Y * w.sin()) * lunga / n as f32;
        p.push(q);
        w -= 0.24;
    }
    b.serpe(
        &p,
        &|t| 0.028 * (1.0 - t) + 0.004,
        if vicino { 4 } else { 3 },
        &costa,
    );
    let quante = if vicino { 26 } else { 8 };
    for k in 1..quante {
        let t = k as f32 / quante as f32;
        let f = t * n as f32;
        let i = (f as usize).min(n - 1);
        let c = p[i].lerp(p[i + 1], f - i as f32);
        let avanti = (p[i + 1] - p[i]).normalize();
        let l = 0.62 * (PI * (0.12 + 0.84 * t)).sin().max(0.12) * caso.tra(0.85, 1.1);
        for s in [-1.0f32, 1.0] {
            let d = (lato * s + avanti * 0.75 - Vec3::Y * 0.32).normalize();
            let e = c + d * l;
            let g = avanti * if vicino { 0.035 } else { 0.12 };
            let nor = d.cross(avanti).normalize_or(Vec3::Y);
            let nor = if nor.y < 0.0 { -nor } else { nor };
            let base = b.f.posizioni.len() as u32;
            for q in [c - g, c + g, e] {
                b.v(
                    q,
                    (nor + Vec3::Y * 0.5).normalize(),
                    Vec2::ZERO,
                    &pen,
                    0.65 + 0.35 * t,
                );
            }
            b.f.indici.extend([0, 1, 2].map(|i| base + i));
        }
    }
}

/// Costruisce tutta la stazione nelle coordinate del tassello `id`.
pub fn costruisci(
    rete: &Rete,
    st: &Stazione,
    id: IdTassello,
    terreno: &dyn Fn(f64, f64) -> f64,
) -> Costruita {
    let (ox, oz) = id.angolo();
    let mut l = Lavoro {
        st,
        rete,
        terreno,
        ox,
        oz,
        out: Costruita::default(),
        orologi: Vec::new(),
    };
    l.edificio();
    l.tettoie();
    l.binari();
    l.linea_aerea();
    l.bordi();
    l.cartelli();
    l.minori();
    l.verde();
    l.mezzi();
    l.out
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::arredo::zona::Zona;
    use crate::rete::sul_segmento;
    use std::path::Path;

    /// Lampioni e mezzi fermi della stazione non stanno sulla carreggiata (dati veri, se ci sono).
    #[test]
    fn niente_della_stazione_in_strada() {
        let radice = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Some(z) = ["dati", "uscite/loc"].iter().find_map(|c| {
            Zona::apri(
                &radice.join(c).join("R_2696_1106.sgr"),
                1250.0,
                -350.0,
                500.0,
            )
        }) else {
            println!("dati di Locarno assenti: prova saltata");
            return;
        };
        let st = z.rete.regione.stazione.clone().expect("stazione");
        let id = tassello(&st).expect("tassello");
        let c = costruisci(&z.rete, &st, id, &|x, y| z.terreno(x, y));
        assert!(c.lampade.len() > 60 && c.oggetti.len() > 200);
        let bordo = |p: DVec3| {
            let mut b = f64::MAX;
            z.rete.vicini(p.x, p.z, |s, i| {
                let st = &z.rete.regione.strade[s as usize];
                let (a, e) = z.rete.segmento(s, i);
                let (t, d) = sul_segmento(DVec2::new(p.x, p.z), a, e);
                if !st.galleria && (a.y + (e.y - a.y) * t - p.y).abs() < 2.5 {
                    b = b.min(d - f64::from(st.larghezza_in(i as usize)) / 2.0);
                }
            });
            b
        };
        for l in c.lampade.iter().filter(|l| !l.neon) {
            let b = bordo(l.piede);
            assert!(b > 0.25, "lampione in strada a {}: {b:.2} m", l.piede);
        }
        for o in &c.oggetti {
            let b = bordo(o.p);
            assert!(b > 0.0, "{:?} in strada a {}: {b:.2} m", o.modello, o.p);
        }
    }
}
