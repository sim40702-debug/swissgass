//! Fotografa le piante col processore: le immagini per la distanza e i fogli di prova per guardarle.

use crate::tela::{Punto, Quadro, Tela, incavi};
use glam::{Vec2, Vec3};
use sg_forme::caso::Caso;
use sg_forme::forma::lineare;
use sg_forme::piante::{FormaVerde, Genere, Specie, costruisci};
use sg_forme::strato::Strato;

/// Carte pronte da leggere, con i loro livelli.
pub struct Atlante {
    pub colore: Vec<Vec<Quadro>>,
    pub rilievo: Vec<Vec<Quadro>>,
}

/// Dove si mette chi guarda.
#[derive(Clone, Copy)]
pub struct Vista {
    pub destra: Vec3,
    pub su: Vec3,
    pub verso: Vec3,
    pub centro: Vec3,
    /// Metà larghezza e metà altezza inquadrate (m).
    pub mezza: Vec2,
}

impl Vista {
    /// `giro` attorno all'albero, `alza` sopra l'orizzonte (radianti).
    pub fn nuova(giro: f32, alza: f32, centro: Vec3, mezza: Vec2) -> Self {
        let verso = Vec3::new(alza.cos() * giro.sin(), alza.sin(), alza.cos() * giro.cos());
        let destra = Vec3::new(giro.cos(), 0.0, -giro.sin());
        Self {
            destra,
            su: verso.cross(destra),
            verso,
            centro,
            mezza,
        }
    }
}

fn corteccia(s: u8) -> Vec3 {
    let t = Strato::TUTTI
        .get(s as usize)
        .copied()
        .unwrap_or(Strato::Bianco)
        .tinta();
    Vec3::from(lineare(
        ((t[0] as u32) << 16) | ((t[1] as u32) << 8) | t[2] as u32,
    ))
}

/// Disegna una pianta su una tela. Ritorna colore puro, normali nello spazio di chi guarda (z verso l'occhio).
pub fn disegna(
    t: &mut Tela,
    f: &FormaVerde,
    a: &Atlante,
    v: &Vista,
    dove: impl Fn(Vec3) -> Vec3,
    gira: impl Fn(Vec3) -> Vec3,
    tono: Vec3,
) {
    let px = |p: Vec3| {
        let d = p - v.centro;
        Vec2::new(
            (d.dot(v.destra) / v.mezza.x * 0.5 + 0.5) * t.largo as f32,
            (0.5 - d.dot(v.su) / v.mezza.y * 0.5) * t.alto as f32,
        )
    };
    let punti: Vec<(Vec2, f32, Vec3)> = f
        .vertici
        .iter()
        .map(|q| {
            let p = dove(q.p);
            let n = gira(q.n);
            (
                px(p),
                p.dot(v.verso),
                Vec3::new(n.dot(v.destra), n.dot(v.su), n.dot(v.verso)),
            )
        })
        .collect();
    for tri in f.indici.chunks_exact(3) {
        let i = [tri[0], tri[1], tri[2]].map(|i| i as usize);
        let q = i.map(|i| f.vertici[i]);
        let p = i.map(|i| punti[i]);
        let (pp, z) = (p.map(|x| x.0), p.map(|x| x.1));
        let foglia = q[0].genere == Genere::Foglia;
        // livello dell'immagine: quanti punti della carta cadono in un punto della tela
        let area_px = (pp[1] - pp[0]).perp_dot(pp[2] - pp[0]).abs().max(1e-6);
        let area_uv = (q[1].uv - q[0].uv).perp_dot(q[2].uv - q[0].uv).abs();
        let tono_v = {
            let k = (q[0].tono as f32 - 128.0) / 128.0;
            Vec3::new(1.0 + 0.30 * k, 1.0 + 0.22 * k, 1.0 + 0.10 * k) * tono
        };
        let liv = |r: &[Quadro]| -> usize {
            let l = r[0].largo as f32;
            (((area_uv * l * l / area_px).max(1.0).log2() * 0.5).round() as usize).min(r.len() - 1)
        };
        let base = corteccia(q[0].strato);
        t.triangolo(pp, z, |w| {
            let m = |x: [f32; 3]| x[0] * w[0] + x[1] * w[1] + x[2] * w[2];
            let ao = m(q.map(|v| v.ao));
            let n = (p[0].2 * w[0] + p[1].2 * w[1] + p[2].2 * w[2]).normalize_or(Vec3::Z);
            if foglia {
                let uv = q[0].uv * w[0] + q[1].uv * w[1] + q[2].uv * w[2];
                let s = q[0].strato as usize;
                let l = liv(&a.colore[s]);
                let c = a.colore[s][l].leggi(uv);
                // come nello shader: da vicino soglia netta, da lontano tanti punti quanta è la copertura
                let caso = ((uv.x * 7919.3 + uv.y * 6101.7).sin() * 43758.547)
                    .fract()
                    .abs();
                if c[3] < if l == 0 { 0.5 } else { caso } {
                    return None;
                }
                let r = a.rilievo[s][liv(&a.rilievo[s])].leggi(uv);
                // le normali della chioma restano, mosse un poco dalle foglie
                let nf = Vec3::new(r[0] * 2.0 - 1.0, r[1] * 2.0 - 1.0, 0.0) * 0.55;
                let mut nn = (n + nf).normalize_or(n);
                if nn.z < 0.05 {
                    nn.z = 0.05;
                }
                Some(Punto {
                    colore: Vec3::new(c[0], c[1], c[2]) * tono_v,
                    normale: nn.normalize(),
                    passa: r[2],
                    ao: ao * (0.4 + 0.6 * r[3]),
                })
            } else {
                let mut nn = n;
                nn.z = nn.z.abs().max(0.05);
                Some(Punto {
                    colore: base,
                    normale: nn.normalize(),
                    passa: 0.0,
                    ao,
                })
            }
        });
    }
}

/// Una pianta da mettere in un'immagine: posizione, giro, scala, tono.
pub struct Posata {
    pub specie: Specie,
    pub variante: usize,
    pub livello: usize,
    pub p: Vec3,
    pub giro: f32,
    pub scala: f32,
    pub tono: Vec3,
}

pub struct Gruppo {
    pub forme: Vec<(FormaVerde, Posata)>,
    pub raggio: f32,
    pub basso: f32,
    pub alto: f32,
}

impl Gruppo {
    pub fn nuovo(p: Vec<Posata>) -> Self {
        let mut g = Self {
            forme: Vec::new(),
            raggio: 0.0,
            basso: -0.3,
            alto: 0.0,
        };
        for q in p {
            let mut pianta = costruisci(q.specie, q.variante);
            let f = std::mem::take(&mut pianta.livelli[q.livello]);
            let r = pianta.raggio * q.scala + q.p.x.hypot(q.p.z);
            g.raggio = g.raggio.max(r);
            g.alto = g.alto.max(pianta.altezza * q.scala + q.p.y);
            g.basso = g.basso.min(q.p.y - 0.3);
            g.forme.push((f, q));
        }
        g
    }
    pub fn albero(s: Specie, variante: usize, livello: usize) -> Self {
        Self::nuovo(vec![Posata {
            specie: s,
            variante,
            livello,
            p: Vec3::ZERO,
            giro: 0.0,
            scala: 1.0,
            tono: Vec3::ONE,
        }])
    }
    /// Centro e metà altezza inquadrata da un'altezza `alza`.
    pub fn vista(&self, giro: f32, alza: f32) -> Vista {
        let h = (self.alto - self.basso) * 0.5;
        Vista::nuova(
            giro,
            alza,
            Vec3::Y * (self.basso + h),
            Vec2::new(self.raggio, h * alza.cos() + self.raggio * alza.sin()),
        )
    }
    pub fn disegna(&self, t: &mut Tela, a: &Atlante, v: &Vista) {
        for (f, q) in &self.forme {
            let r = glam::Quat::from_rotation_y(q.giro);
            disegna(t, f, a, v, |p| q.p + r * (p * q.scala), |n| r * n, q.tono);
        }
    }
}

/// Giri e altezze delle immagini lontane. Lo shader usa gli stessi numeri.
pub const GIRI: usize = 8;
pub const ALZATE: [f32; 4] = [0.0, 0.38, 0.78, 1.30];
/// Lato di ogni riquadro.
pub const RIQUADRO: usize = 128;

/// Tutte le viste di una pianta (o di un gruppo) in un'immagine sola.
pub fn immagine(g: &Gruppo, a: &Atlante) -> (Quadro, Quadro) {
    let (l, h) = (GIRI * RIQUADRO, ALZATE.len() * RIQUADRO);
    let (mut c, mut n) = (Quadro::nuovo(l, h), Quadro::nuovo(l, h));
    // un margine vuoto: i livelli piccoli non prendono colore dal riquadro accanto
    let margine = 4;
    let dentro = RIQUADRO - margine * 2;
    const K: usize = 4;
    for (j, alza) in ALZATE.iter().enumerate() {
        for i in 0..GIRI {
            let giro = i as f32 / GIRI as f32 * std::f32::consts::TAU;
            let mut t = Tela::nuova(dentro * K, dentro * K);
            g.disegna(&mut t, a, &g.vista(giro, *alza));
            incavi(&mut t, dentro as f32 * K as f32 * 0.03, 0.35);
            let (qc, qn) = Quadro::da_tela(&t, K);
            // dove non c'è albero si mette comunque il suo colore medio
            for y in 0..RIQUADRO {
                for x in 0..RIQUADRO {
                    let (xx, yy) = (
                        x.saturating_sub(margine).min(dentro - 1),
                        y.saturating_sub(margine).min(dentro - 1),
                    );
                    let fuori = x < margine
                        || y < margine
                        || x >= RIQUADRO - margine
                        || y >= RIQUADRO - margine;
                    let o = (j * RIQUADRO + y) * l + i * RIQUADRO + x;
                    let q = yy * dentro + xx;
                    c.v[o] = qc.v[q];
                    if fuori {
                        c.v[o][3] = 0.0;
                    }
                    n.v[o] = qn.v[q];
                }
            }
        }
    }
    (c, n)
}

/// Foglio di prova con una luce semplice, per guardare la forma: sole da destra in alto, cielo, foglie controluce.
pub fn luce(t: &Tela, v: &Vista, sole: Vec3) -> Quadro {
    let mut q = Quadro::nuovo(t.largo, t.alto);
    let s = Vec3::new(sole.dot(v.destra), sole.dot(v.su), sole.dot(v.verso));
    for i in 0..t.z.len() {
        if !t.pieno(i) {
            let y = (i / t.largo) as f32 / t.alto as f32;
            q.v[i] = [0.35 + 0.25 * y, 0.5 + 0.2 * y, 0.75 + 0.05 * y, 1.0];
            continue;
        }
        let p = &t.punti[i];
        let nl = p.normale.dot(s);
        let ombra = (0.12 + 1.1 * p.ao).min(1.0);
        let diretta = nl.max(0.0) * 3.4 * ombra;
        let passa = p.passa * ((0.6 - nl) / 1.6).clamp(0.0, 1.0) * 2.6 * ombra;
        let c = p.colore * (diretta + 1.1 * p.ao * (0.6 + 0.4 * p.normale.y))
            + p.colore * Vec3::new(1.1, 1.35, 0.6) * passa;
        let k = c * 2.4;
        let k = k / (Vec3::ONE + k * 0.6);
        q.v[i] = [k.x, k.y, k.z, 1.0];
    }
    q
}

/// Macchie di bosco viste da lontano: una ventina di alberi insieme.
#[derive(Clone, Copy, Debug)]
pub enum Macchia {
    Castagneto,
    Misto,
    Faggeta,
    Abetaia,
    Lariceto,
}

impl Macchia {
    pub const TUTTE: [Macchia; 5] = [
        Macchia::Castagneto,
        Macchia::Misto,
        Macchia::Faggeta,
        Macchia::Abetaia,
        Macchia::Lariceto,
    ];
    pub fn gruppo(self, seme: u64) -> Gruppo {
        let mut c = Caso::nuovo(900 + self as u64 * 7 + seme);
        let (specie, pesi): (&[Specie], &[f32]) = match self {
            Macchia::Castagneto => (
                &[
                    Specie::Castagno,
                    Specie::Robinia,
                    Specie::Betulla,
                    Specie::Tiglio,
                ],
                &[0.62, 0.12, 0.12, 0.14],
            ),
            Macchia::Misto => (
                &[
                    Specie::Castagno,
                    Specie::Faggio,
                    Specie::Betulla,
                    Specie::Abete,
                ],
                &[0.35, 0.35, 0.12, 0.18],
            ),
            Macchia::Faggeta => (
                &[Specie::Faggio, Specie::Betulla, Specie::Abete],
                &[0.78, 0.08, 0.14],
            ),
            Macchia::Abetaia => (&[Specie::Abete, Specie::Larice], &[0.88, 0.12]),
            Macchia::Lariceto => (&[Specie::Larice, Specie::Abete], &[0.68, 0.32]),
        };
        let mut posti: Vec<Vec3> = Vec::new();
        let mut prove = 0;
        while posti.len() < 20 && prove < 4000 {
            prove += 1;
            let a = c.tra(0.0, std::f32::consts::TAU);
            let r = 14.5 * c.uno().sqrt();
            let p = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
            if posti.iter().all(|q| q.distance(p) > 4.6) {
                posti.push(p);
            }
        }
        Gruppo::nuovo(
            posti
                .into_iter()
                .map(|p| {
                    let s = specie[c.pesato(pesi)];
                    let l = c.tra(0.78, 1.22);
                    let caldo = c.tra(-0.14, 0.14);
                    Posata {
                        specie: s,
                        variante: c.intero(s.varianti()),
                        livello: 1,
                        p,
                        giro: c.tra(0.0, std::f32::consts::TAU),
                        scala: c.tra(0.68, 1.10),
                        tono: Vec3::new(l * (1.0 + caldo), l, l * (1.0 - caldo)),
                    }
                })
                .collect(),
        )
    }
}
