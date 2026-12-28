//! Compone le carte: rametti veri con le foglie attaccate una per una, disegnati di fronte su una tela.

use crate::foglie::{Tinta, Tipo, dentro};
use crate::tela::{Punto, Quadro, Tela, incavi};
use glam::{Vec2, Vec3};
use sg_forme::caso::Caso;
use sg_forme::piante::chioma::sfera;
use sg_forme::piante::rametti::Rametto;

/// Lato dell'immagine di una carta e del suo rilievo.
pub const LATO: usize = 512;
const SOPRA: usize = 4;

pub struct Disegno {
    t: Tela,
    largo: f32,
    alto: f32,
}

impl Disegno {
    fn nuovo(r: Rametto) -> Self {
        let (largo, alto) = r.misura();
        Self {
            t: Tela::nuova(LATO * SOPRA, LATO * SOPRA),
            largo,
            alto,
        }
    }
    fn px(&self, p: Vec3) -> Vec2 {
        Vec2::new(
            (p.x / self.largo + 0.5) * self.t.largo as f32,
            (1.0 - p.y / self.alto) * self.t.alto as f32,
        )
    }

    /// Una foglia: superficie curva da `base` verso `dir`, che guarda verso `su`.
    #[allow(clippy::too_many_arguments)]
    fn foglia(
        &mut self,
        tipo: Tipo,
        base: Vec3,
        dir: Vec3,
        su: Vec3,
        lunga: f32,
        larga: f32,
        piega: f32,
        cade: f32,
        tinta: &Tinta,
    ) {
        let lato = dir.cross(su).normalize_or(Vec3::X);
        let su = lato.cross(dir).normalize_or(Vec3::Z);
        let (nu, nv) = match tipo {
            Tipo::Ago => (1, 1),
            _ => (4, 6),
        };
        let punto = |u: f32, v: f32| {
            base + dir * (v * lunga)
                + lato * (u * larga * 0.5)
                + su * (u.abs() * larga * 0.5 * piega)
                - su * (cade * lunga * v * v)
                + Vec3::NEG_Y * (cade * lunga * v * v * 0.35)
        };
        for j in 0..nv {
            for i in 0..nu {
                let q = |a: usize, b: usize| {
                    (
                        (i + a) as f32 / nu as f32 * 2.0 - 1.0,
                        (j + b) as f32 / nv as f32,
                    )
                };
                for tri in [[q(0, 0), q(1, 0), q(1, 1)], [q(0, 0), q(1, 1), q(0, 1)]] {
                    let p = tri.map(|(u, v)| punto(u, v));
                    let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Z);
                    if n.dot(su) < 0.0 {
                        n = -n;
                    }
                    let rovescio = n.z < 0.0;
                    let n = if rovescio { -n } else { n };
                    let px = p.map(|q| self.px(q));
                    let z = p.map(|q| q.z);
                    self.t.triangolo(px, z, |w| {
                        let u = tri[0].0 * w[0] + tri[1].0 * w[1] + tri[2].0 * w[2];
                        let v = tri[0].1 * w[0] + tri[1].1 * w[1] + tri[2].1 * w[2];
                        let (nerva, bordo) = dentro(tipo, u, v)?;
                        let (colore, passa) = tinta.qui(u, v, nerva, bordo, rovescio);
                        // le nervature sono incise
                        let nn = (n + lato * (-u.signum() * nerva * 0.22) + lato * (u * 0.18))
                            .normalize_or(n);
                        let nn = if nn.z < 0.0 { -nn } else { nn };
                        Some(Punto {
                            colore,
                            normale: nn,
                            passa,
                            ao: 1.0,
                        })
                    });
                }
            }
        }
    }

    fn legno(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, colore: [f32; 3]) {
        let d = (b - a).normalize_or(Vec3::Y);
        let lato = d.cross(Vec3::Z).normalize_or(Vec3::X);
        let v = [a - lato * r0, a + lato * r0, b + lato * r1, b - lato * r1];
        let u = [-1.0, 1.0, 1.0, -1.0];
        for t in [[0, 1, 2], [0, 2, 3]] {
            let px = t.map(|i: usize| self.px(v[i]));
            let z = t.map(|i: usize| v[i].z);
            self.t.triangolo(px, z, |w| {
                let x = u[t[0]] * w[0] + u[t[1]] * w[1] + u[t[2]] * w[2];
                Some(Punto {
                    colore: Vec3::from(colore) * (1.0 - 0.25 * x.abs()),
                    normale: (lato * x * 0.9 + Vec3::Z * 0.6).normalize_or(Vec3::Z),
                    passa: 0.0,
                    ao: 1.0,
                })
            });
        }
    }

    fn finisci(mut self) -> (Quadro, Quadro) {
        let r = self.t.largo as f32;
        incavi(&mut self.t, r * 0.016, 0.7);
        incavi(&mut self.t, r * 0.05, 0.6);
        // il buio tra le foglie entra un poco anche nel colore: si perde da lontano, si legge da vicino
        for p in &mut self.t.punti {
            p.colore *= 0.30 + 0.70 * p.ao;
        }
        Quadro::da_tela(&self.t, SOPRA)
    }
}

/// Come una specie porta le foglie.
struct Modo {
    tipo: Tipo,
    lunga: f32,
    larga: f32,
    /// Distanza tra le foglie lungo il rametto (m) e lunghezza del picciolo.
    ogni: f32,
    gambo: f32,
    /// Angolo dal rametto (rad), quanto cadono, quanto sono girate a caso.
    apre: f32,
    cade: f32,
    caso: f32,
    legno: [f32; 3],
    /// Rametti laterali per metro.
    lati: f32,
}

fn modo(r: Rametto) -> Modo {
    let scuro = [0.045, 0.034, 0.024];
    let m = |tipo, lunga, larga, ogni, gambo, apre, cade, caso, lati| Modo {
        tipo,
        lunga,
        larga,
        ogni,
        gambo,
        apre,
        cade,
        caso,
        legno: scuro,
        lati,
    };
    match r {
        Rametto::Castagno | Rametto::CastagnoFronda => m(
            Tipo::Castagno,
            0.172,
            0.060,
            0.027,
            0.018,
            0.95,
            0.16,
            0.46,
            8.5,
        ),
        Rametto::Faggio | Rametto::FaggioFronda => m(
            Tipo::Ovale,
            0.078,
            0.050,
            0.022,
            0.009,
            0.90,
            0.06,
            0.32,
            19.0,
        ),
        Rametto::Betulla | Rametto::BetullaFronda => m(
            Tipo::Betulla,
            0.052,
            0.041,
            0.016,
            0.018,
            0.85,
            0.12,
            0.60,
            20.0,
        ),
        Rametto::Platano | Rametto::PlatanoFronda => m(
            Tipo::Lobata,
            0.170,
            0.190,
            0.044,
            0.045,
            0.95,
            0.14,
            0.50,
            7.5,
        ),
        Rametto::Tiglio | Rametto::TiglioFronda => m(
            Tipo::Cuore,
            0.088,
            0.080,
            0.026,
            0.026,
            0.92,
            0.10,
            0.42,
            15.0,
        ),
        Rametto::Alloro => m(
            Tipo::Lancia,
            0.098,
            0.034,
            0.018,
            0.008,
            0.75,
            0.06,
            0.45,
            14.0,
        ),
        Rametto::Siepe => m(
            Tipo::Fogliolina,
            0.052,
            0.026,
            0.012,
            0.004,
            0.85,
            0.05,
            0.50,
            26.0,
        ),
        _ => m(
            Tipo::Ovale,
            0.072,
            0.038,
            0.018,
            0.012,
            0.85,
            0.10,
            0.50,
            18.0,
        ),
    }
}

/// Un germoglio diritto con le foglie alterne, dal punto `da` (0-1) in poi.
fn germoglio(
    d: &mut Disegno,
    m: &Modo,
    r: Rametto,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    da: f32,
    c: &mut Caso,
) {
    let curva = sfera(c) * 0.22;
    let asse = |t: f32| {
        a + dir * (lungo * t)
            + curva * (lungo * t * t)
            + Vec3::NEG_Y * (lungo * lungo * t * t * 0.10)
    };
    let k = 6;
    for i in 0..k {
        let (t0, t1) = (i as f32 / k as f32, (i + 1) as f32 / k as f32);
        let g = 0.0035 * (lungo / 0.4).clamp(0.5, 2.0);
        d.legno(
            asse(t0),
            asse(t1),
            g * (1.0 - t0 * 0.7),
            g * (1.0 - t1 * 0.7),
            m.legno,
        );
    }
    let n = (lungo * (1.0 - da) / m.ogni).max(3.0) as usize;
    let mut lato = c.capita(0.5);
    for i in 0..=n {
        let t = da + (1.0 - da) * i as f32 / n as f32;
        let p = asse(t);
        let avanti = (asse((t + 0.05).min(1.05)) - asse(t - 0.05)).normalize_or(dir);
        let traverso = Vec3::new(avanti.y, -avanti.x, 0.0).normalize_or(Vec3::X)
            * if lato { 1.0 } else { -1.0 };
        lato = !lato;
        // le ultime foglie guardano avanti
        let apre = m.apre * if i == n { 0.1 } else { c.tra(0.7, 1.2) } * (1.0 - 0.35 * t);
        let verso = (avanti * apre.cos() + traverso * apre.sin() + sfera(c) * m.caso * 0.45)
            .normalize_or(avanti);
        let su = (Vec3::Z + sfera(c) * m.caso * 1.25 + Vec3::Y * 0.25).normalize_or(Vec3::Z);
        let q = p + verso * m.gambo + Vec3::Z * c.tra(-0.01, 0.03);
        if m.gambo > 0.012 {
            d.legno(p, q, 0.0011, 0.0009, [0.06, 0.065, 0.025]);
        }
        let s = c.tra(0.68, 1.12) * (0.78 + 0.32 * (t * std::f32::consts::PI).sin());
        let tinta = Tinta::nuova(r.colore(), r.passa(), c);
        d.foglia(
            m.tipo,
            q,
            verso,
            su,
            m.lunga * s,
            m.larga * s * c.tra(0.88, 1.08),
            c.tra(0.05, 0.45),
            m.cade * c.tra(0.3, 1.8),
            &tinta,
        );
    }
}

/// Rametto con germogli laterali; una fronda è un ramo con molti rametti così.
fn ramo(
    d: &mut Disegno,
    m: &Modo,
    r: Rametto,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    livelli: usize,
    c: &mut Caso,
) {
    // in una fronda le foglie stanno in punta ai rametti: tra un rametto e l'altro resta aria, e da lontano il contorno
    // è frastagliato invece di sembrare una foglia sola enorme
    germoglio(
        d,
        m,
        r,
        a,
        dir,
        lungo,
        [0.10, 0.32, 0.72][livelli.min(2)],
        c,
    );
    if livelli == 0 {
        return;
    }
    let fronda = livelli >= 2;
    let n = if fronda {
        9
    } else {
        ((lungo * m.lati) as usize).clamp(2, 16)
    };
    let mut lato = c.capita(0.5);
    for i in 0..n {
        let t = 0.08 + 0.74 * (i as f32 + c.uno() * 0.5) / n as f32;
        let traverso = Vec3::new(dir.y, -dir.x, 0.0) * if lato { 1.0 } else { -1.0 };
        lato = !lato;
        let ang = c.tra(0.55, 0.98);
        let verso = (dir * ang.cos() + traverso * ang.sin() + Vec3::Z * c.tra(-0.35, 0.35))
            .normalize_or(dir);
        let l = lungo
            * if fronda {
                0.56 - 0.26 * t
            } else {
                0.66 - 0.32 * t
            }
            * c.tra(0.62, 1.22);
        ramo(
            d,
            m,
            r,
            a + dir * (lungo * t) + Vec3::Z * c.tra(-0.04, 0.02),
            verso,
            l,
            livelli - 1,
            c,
        );
    }
}

fn foglie_composte(
    d: &mut Disegno,
    r: Rametto,
    a: Vec3,
    dir: Vec3,
    lunga: f32,
    coppie: usize,
    tipo: Tipo,
    misura: (f32, f32),
    c: &mut Caso,
) {
    let asse = |t: f32| a + dir * (lunga * t) + Vec3::NEG_Y * (lunga * t * t * 0.18);
    d.legno(asse(0.0), asse(0.5), 0.0014, 0.0011, [0.06, 0.07, 0.025]);
    d.legno(asse(0.5), asse(1.0), 0.0011, 0.0008, [0.06, 0.07, 0.025]);
    let traverso = Vec3::new(dir.y, -dir.x, 0.0).normalize_or(Vec3::X);
    let tinta0 = Tinta::nuova(r.colore(), r.passa(), c);
    let su0 = sfera(c) * 0.5;
    for i in 0..=coppie * 2 {
        let t = 0.18 + 0.82 * (i / 2) as f32 / coppie as f32;
        let punta = i == coppie * 2;
        let l = if i % 2 == 0 { 1.0 } else { -1.0 };
        let verso = if punta {
            dir
        } else {
            (traverso * l + dir * 0.35 + sfera(c) * 0.15).normalize_or(dir)
        };
        let mut tinta = tinta0;
        tinta.base *= c.tra(0.88, 1.12);
        let s = c.tra(0.85, 1.1);
        d.foglia(
            tipo,
            asse(t),
            verso,
            (Vec3::Z + su0 + sfera(c) * 0.3).normalize_or(Vec3::Z),
            misura.0 * s,
            misura.1 * s,
            0.15,
            0.06,
            &tinta,
        );
    }
}

fn robinia(
    d: &mut Disegno,
    r: Rametto,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    livelli: usize,
    c: &mut Caso,
) {
    let b = a + dir * lungo;
    d.legno(a, b, 0.004, 0.0015, [0.045, 0.036, 0.027]);
    let n = (lungo
        / if r == Rametto::RobiniaFronda {
            0.085
        } else {
            0.050
        }) as usize;
    let mut l = 1.0;
    for i in 0..=n {
        let t = 0.08 + 0.92 * i as f32 / n.max(1) as f32;
        let traverso = Vec3::new(dir.y, -dir.x, 0.0) * l;
        l = -l;
        let verso = (dir * 0.6 + traverso * (1.0 - t * 0.5) + sfera(c) * 0.3).normalize_or(dir);
        let lunga = c.tra(0.17, 0.25);
        foglie_composte(
            d,
            r,
            a + dir * (lungo * t) + Vec3::Z * c.tra(-0.03, 0.03),
            verso,
            lunga,
            7,
            Tipo::Fogliolina,
            (0.040, 0.021),
            c,
        );
    }
    if livelli > 0 {
        for i in 0..7 {
            let t = 0.1 + 0.11 * i as f32;
            let traverso = Vec3::new(dir.y, -dir.x, 0.0) * l;
            l = -l;
            let verso =
                (dir + traverso * c.tra(0.7, 1.2) + Vec3::Z * c.tra(-0.2, 0.2)).normalize_or(dir);
            robinia(
                d,
                r,
                a + dir * (lungo * t),
                verso,
                lungo * (0.62 - 0.35 * t),
                livelli - 1,
                c,
            );
        }
    }
}

/// Rametto con aghi: fitti tutt'attorno (abete) o a ciuffetti (larice).
fn aghi(
    d: &mut Disegno,
    r: Rametto,
    abete: bool,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    grosso: f32,
    c: &mut Caso,
) {
    let cade = Vec3::NEG_Y * lungo * 0.10;
    let asse = |t: f32| a + dir * (lungo * t) + cade * t * t;
    d.legno(
        asse(0.0),
        asse(0.5),
        grosso,
        grosso * 0.7,
        [0.040, 0.027, 0.018],
    );
    d.legno(
        asse(0.5),
        asse(1.0),
        grosso * 0.7,
        grosso * 0.4,
        [0.045, 0.030, 0.019],
    );
    // l'immagine non può mostrare aghi più sottili di un punto: si disegnano un po' più larghi e un po' meno
    let punto = d.largo / LATO as f32;
    let largo = (punto * 1.15).max(0.0016);
    if abete {
        let n = (lungo / (largo * 0.42)) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let traverso = Vec3::new(dir.y, -dir.x, 0.0) * if i % 2 == 0 { 1.0 } else { -1.0 };
            let verso =
                (dir * c.tra(0.55, 1.0) + traverso * c.tra(0.25, 1.0) + Vec3::Z * c.tra(-0.2, 0.8))
                    .normalize_or(dir);
            let tinta = Tinta {
                nerva: 0.0,
                secca: 0.0,
                ..Tinta::nuova(r.colore(), r.passa(), c)
            };
            let l = c.tra(0.015, 0.023).max(punto * 5.5) * (1.0 - 0.3 * t);
            d.foglia(
                Tipo::Ago,
                asse(t),
                verso,
                Vec3::Z,
                l,
                largo,
                0.0,
                0.0,
                &tinta,
            );
        }
    } else {
        let n = (lungo / 0.011).max(2.0) as usize;
        for i in 0..n {
            let p = asse((i as f32 + c.uno()) / n as f32);
            for _ in 0..16 {
                let verso = (sfera(c) + Vec3::Z * 0.3 + dir * 0.5).normalize_or(dir);
                let tinta = Tinta {
                    nerva: 0.0,
                    secca: 0.0,
                    ..Tinta::nuova(r.colore(), r.passa(), c)
                };
                d.foglia(
                    Tipo::Ago,
                    p,
                    verso,
                    Vec3::Z,
                    c.tra(0.020, 0.032).max(punto * 6.0),
                    largo * 1.1,
                    0.0,
                    0.0,
                    &tinta,
                );
            }
        }
    }
}

fn spruzzo(
    d: &mut Disegno,
    r: Rametto,
    abete: bool,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    livelli: usize,
    c: &mut Caso,
) {
    aghi(
        d,
        r,
        abete,
        a,
        dir,
        lungo,
        0.003 + 0.003 * livelli as f32,
        c,
    );
    if livelli == 0 {
        return;
    }
    let ogni = if abete { 0.043 } else { 0.048 } * if lungo > 1.2 { 2.1 } else { 1.0 };
    let n = (lungo / ogni) as usize;
    let mut l = 1.0;
    for i in 1..n {
        let t = i as f32 / n as f32;
        let traverso = Vec3::new(dir.y, -dir.x, 0.0) * l;
        l = -l;
        if !abete && c.capita(0.12) {
            continue;
        }
        let verso = (dir * 0.75 + traverso * c.tra(0.6, 1.0) + Vec3::Z * c.tra(-0.25, 0.25))
            .normalize_or(dir);
        let lung = lungo * (0.46 * (1.0 - t).powf(0.8) + 0.07) * c.tra(0.45, 1.15);
        spruzzo(
            d,
            r,
            abete,
            a + dir * (lungo * t) + Vec3::NEG_Y * lungo * 0.10 * t * t,
            verso,
            lung,
            livelli - 1,
            c,
        );
    }
}

fn cipresso(
    d: &mut Disegno,
    r: Rametto,
    a: Vec3,
    dir: Vec3,
    lungo: f32,
    grosso: f32,
    livelli: usize,
    c: &mut Caso,
) {
    let b = a + dir * lungo;
    let mut col = Vec3::from(r.colore()) * c.tra(0.7, 1.35);
    if livelli > 2 {
        col = Vec3::new(0.035, 0.028, 0.018);
    }
    d.legno(a, b, grosso, grosso * 0.6, col.to_array());
    if livelli == 0 {
        return;
    }
    let n = (lungo / (0.0125 * (1 + livelli) as f32)).max(4.0) as usize;
    let mut l = 1.0;
    for i in 0..n {
        let t = 0.06 + 0.94 * i as f32 / n as f32;
        let traverso = Vec3::new(dir.y, -dir.x, 0.0) * l;
        l = -l;
        let verso =
            (dir + traverso * c.tra(0.35, 0.75) + Vec3::Z * c.tra(-0.3, 0.3)).normalize_or(dir);
        cipresso(
            d,
            r,
            a + dir * (lungo * t) + Vec3::Z * c.tra(-0.01, 0.012),
            verso,
            lungo * (0.46 - 0.26 * t) * c.tra(0.7, 1.15),
            (grosso * 0.55).max(0.0020),
            livelli - 1,
            c,
        );
    }
}

/// Disegna una carta: colore + copertura, normale + luce che passa + buio.
pub fn disegna(r: Rametto) -> (Quadro, Quadro) {
    let mut d = Disegno::nuovo(r);
    let mut caso = Caso::nuovo(77 + r as u64 * 13);
    let c = &mut caso;
    let (l, h) = r.misura();
    let piede = Vec3::new(0.0, 0.0, 0.0);
    match r {
        Rametto::Robinia => robinia(&mut d, r, piede, Vec3::Y, h * 0.72, 1, c),
        Rametto::RobiniaFronda => robinia(&mut d, r, piede, Vec3::Y, h * 0.84, 2, c),
        Rametto::Abete | Rametto::Larice => spruzzo(
            &mut d,
            r,
            r == Rametto::Abete,
            piede,
            Vec3::Y,
            h * 0.95,
            2,
            c,
        ),
        Rametto::AbeteRamo | Rametto::LariceRamo => spruzzo(
            &mut d,
            r,
            r == Rametto::AbeteRamo,
            piede,
            Vec3::Y,
            h * 0.96,
            3,
            c,
        ),
        Rametto::Cipresso => {
            cipresso(&mut d, r, piede, Vec3::Y, h * 0.86, 0.006, 3, c);
            for x in [-1.0f32, 1.0] {
                cipresso(
                    &mut d,
                    r,
                    Vec3::new(0.0, h * 0.04, -0.02),
                    Vec3::new(x * 0.28, 1.0, 0.0).normalize_or(Vec3::Y),
                    h * 0.72,
                    0.005,
                    3,
                    c,
                );
            }
        }
        Rametto::PalmaVentaglio => ventaglio(&mut d, r, c),
        Rametto::PalmaPenna => {
            d.legno(piede, Vec3::Y * h, 0.012, 0.003, [0.07, 0.085, 0.03]);
            let n = 92;
            for i in 0..n * 2 {
                let t = 0.03 + 0.96 * (i / 2) as f32 / n as f32;
                let lato = if i % 2 == 0 { 1.0 } else { -1.0 };
                let apre = 1.15 - 0.75 * t;
                let verso = Vec3::new(lato * apre.sin(), apre.cos(), c.tra(-0.2, 0.25))
                    .normalize_or(Vec3::Y);
                let lungo = l
                    * 0.56
                    * (std::f32::consts::PI * (0.10 + 0.84 * t)).sin().powf(0.5)
                    * c.tra(0.86, 1.06);
                let tinta = Tinta {
                    nerva: 0.3,
                    ..Tinta::nuova(r.colore(), r.passa(), c)
                };
                d.foglia(
                    Tipo::Lancia,
                    Vec3::new(0.0, h * t, 0.0),
                    verso,
                    (Vec3::Z + sfera(c) * 0.35).normalize_or(Vec3::Z),
                    lungo,
                    0.028,
                    0.5,
                    0.10,
                    &tinta,
                );
            }
        }
        Rametto::Oleandro => {
            let m = Modo {
                tipo: Tipo::Lancia,
                lunga: 0.135,
                larga: 0.023,
                ogni: 0.012,
                gambo: 0.005,
                apre: 0.75,
                cade: 0.10,
                caso: 0.55,
                legno: [0.05, 0.06, 0.03],
                lati: 9.0,
            };
            ramo(&mut d, &m, r, piede, Vec3::Y, h * 0.80, 1, c);
            // mazzetti di fiori rosa in cima
            for k in 0..3 {
                let cx = Vec3::new(c.tra(-0.12, 0.12), h * c.tra(0.72, 0.92), 0.10);
                for _ in 0..6 + k {
                    let p = cx + sfera(c) * Vec3::new(0.055, 0.045, 0.02);
                    fiore(&mut d, p, 0.021, 5, [0.55, 0.16, 0.24], [0.5, 0.34, 0.3], c);
                }
            }
        }
        Rametto::Rovo => {
            for k in 0..5 {
                let ang = (k as f32 - 2.0) * 0.42;
                let dir = Vec3::new(ang.sin(), ang.cos(), c.tra(-0.2, 0.2)).normalize_or(Vec3::Y);
                let lungo = h * c.tra(0.55, 0.86);
                d.legno(piede, dir * lungo, 0.003, 0.0015, [0.055, 0.035, 0.025]);
                for i in 0..8 {
                    let t = 0.2 + 0.1 * i as f32 + c.tra(0.0, 0.05);
                    let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let traverso = Vec3::new(dir.y, -dir.x, 0.0) * s;
                    let q = dir * (lungo * t.min(1.0));
                    let v0 = (traverso + dir * 0.5 + sfera(c) * 0.3).normalize_or(dir);
                    let su = (Vec3::Z + sfera(c) * 0.5).normalize_or(Vec3::Z);
                    let b = q + v0 * 0.035;
                    d.legno(q, b, 0.001, 0.001, [0.06, 0.05, 0.03]);
                    let tr = v0.cross(su).normalize_or(Vec3::X);
                    for g in [-1.0f32, 0.0, 1.0] {
                        let v = (v0 * if g == 0.0 { 1.0 } else { 0.25 } + tr * g).normalize_or(v0);
                        let tinta = Tinta::nuova(r.colore(), r.passa(), c);
                        d.foglia(
                            Tipo::Betulla,
                            b,
                            v,
                            su,
                            c.tra(0.050, 0.072),
                            0.050,
                            0.25,
                            0.1,
                            &tinta,
                        );
                    }
                }
            }
        }
        Rametto::Felce => {
            d.legno(piede, Vec3::Y * h, 0.004, 0.001, [0.05, 0.05, 0.02]);
            let n = 34;
            for i in 0..n * 2 {
                let t = 0.14 + 0.85 * (i / 2) as f32 / n as f32;
                let lato = if i % 2 == 0 { 1.0 } else { -1.0 };
                let lunga = l
                    * 0.50
                    * ((1.0 - t) * 1.45).min(1.0).powf(0.85)
                    * (0.45 + 2.6 * (t - 0.14)).min(1.0)
                    * c.tra(0.9, 1.05);
                let dir = Vec3::new(lato, 0.24, c.tra(-0.12, 0.12)).normalize_or(Vec3::X);
                let a = Vec3::new(0.0, h * t, 0.0);
                let m = (lunga / 0.0085).max(2.0) as usize;
                let tinta = Tinta {
                    nerva: 0.2,
                    secca: 0.0,
                    ..Tinta::nuova(r.colore(), r.passa(), c)
                };
                d.legno(a, a + dir * lunga, 0.0012, 0.0006, [0.05, 0.065, 0.02]);
                for k in 0..m * 2 {
                    let q = (k / 2) as f32 / m as f32;
                    let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let v = (Vec3::new(-dir.y, dir.x, 0.0) * s + dir * 0.4).normalize_or(Vec3::Y);
                    d.foglia(
                        Tipo::Fogliolina,
                        a + dir * (lunga * q),
                        v,
                        Vec3::Z,
                        0.0098 * (1.0 - 0.7 * q) + 0.002,
                        0.0070,
                        0.1,
                        0.05,
                        &tinta,
                    );
                }
            }
        }
        Rametto::Spiga => {
            for k in 0..2 {
                let x = c.tra(-0.2, 0.2);
                let a = Vec3::new(x * l, 0.0, 0.0);
                let b = Vec3::new((x + c.tra(-0.2, 0.2)) * l, h * (0.97 - 0.2 * k as f32), 0.0);
                d.legno(a, b, 0.0008, 0.0005, [0.065, 0.075, 0.032]);
                let dir = (b - a).normalize_or(Vec3::Y);
                for i in 0..26 {
                    let t = 0.78 + 0.22 * i as f32 / 26.0;
                    let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let v = (dir + Vec3::X * s * c.tra(0.2, 0.75)).normalize_or(dir);
                    let tinta = Tinta {
                        nerva: 0.0,
                        ..Tinta::nuova(r.colore(), r.passa(), c)
                    };
                    d.foglia(
                        Tipo::Lancia,
                        a.lerp(b, t),
                        v,
                        Vec3::Z,
                        c.tra(0.008, 0.015) * (1.25 - t * 0.6),
                        0.0024,
                        0.0,
                        0.0,
                        &tinta,
                    );
                }
            }
        }
        Rametto::FioreBianco | Rametto::FioreGiallo => {
            let bianco = r == Rametto::FioreBianco;
            for k in 0..3 {
                let a = Vec3::new((k as f32 - 1.0) * 0.03, 0.0, 0.0);
                let b = Vec3::new(
                    (k as f32 - 1.0) * 0.060 + c.tra(-0.025, 0.025),
                    h * (0.92 - 0.24 * k as f32 + c.tra(-0.08, 0.03)),
                    0.01,
                );
                d.legno(a, b, 0.0011, 0.0009, [0.045, 0.07, 0.02]);
                for i in 0..5 {
                    let tinta = Tinta::nuova(r.colore(), r.passa(), c);
                    let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                    d.foglia(
                        Tipo::Lancia,
                        a.lerp(b, 0.05 + 0.13 * i as f32),
                        Vec3::new(s * 0.8, 1.0, 0.1).normalize_or(Vec3::Y),
                        Vec3::Z,
                        0.05,
                        0.008,
                        0.2,
                        0.2,
                        &tinta,
                    );
                }
                if bianco {
                    fiore(
                        &mut d,
                        b,
                        0.014,
                        15,
                        [0.62, 0.62, 0.58],
                        [0.60, 0.36, 0.03],
                        c,
                    );
                } else {
                    fiore(
                        &mut d,
                        b,
                        0.010,
                        5,
                        [0.62, 0.42, 0.02],
                        [0.45, 0.32, 0.03],
                        c,
                    );
                }
            }
        }
        _ => {
            let mut m = modo(r);
            let fronda = h > 1.2;
            if fronda {
                // più rada: la massa la fanno tante carte una dietro l'altra
                m.ogni *= if r == Rametto::CastagnoFronda || r == Rametto::BetullaFronda {
                    1.35
                } else {
                    1.9
                };
            }
            ramo(
                &mut d,
                &m,
                r,
                piede,
                Vec3::Y,
                h * if fronda { 0.88 } else { 0.80 },
                if fronda { 2 } else { 1 },
                c,
            );
        }
    }
    d.finisci()
}

fn fiore(
    d: &mut Disegno,
    p: Vec3,
    raggio: f32,
    petali: usize,
    colore: [f32; 3],
    cuore: [f32; 3],
    c: &mut Caso,
) {
    let g = c.tra(0.0, std::f32::consts::TAU);
    let faccia = (Vec3::Z + sfera(c) * 0.55).normalize_or(Vec3::Z);
    let (u, w) = faccia.any_orthonormal_pair();
    let tinta = Tinta {
        base: Vec3::from(colore) * c.tra(0.85, 1.1),
        nerva: 0.0,
        secca: 0.0,
        seme: 0.0,
        passa: 0.5,
    };
    for i in 0..petali {
        let a = g + i as f32 / petali as f32 * std::f32::consts::TAU;
        let v = u * a.cos() + w * a.sin();
        let largo = (raggio * 4.4 / petali as f32).min(raggio * 1.1);
        d.foglia(
            Tipo::Petalo,
            p + v * raggio * 0.12,
            v,
            faccia,
            raggio,
            largo,
            0.1,
            0.05,
            &tinta,
        );
    }
    let t2 = Tinta {
        base: Vec3::from(cuore),
        nerva: 0.0,
        secca: 0.0,
        seme: 0.0,
        passa: 0.1,
    };
    for a in 0..4 {
        let a = a as f32 * 1.57;
        d.foglia(
            Tipo::Fogliolina,
            p + faccia * 0.003 - (u * a.cos() + w * a.sin()) * raggio * 0.30,
            u * a.cos() + w * a.sin(),
            faccia,
            raggio * 0.6,
            raggio * 0.5,
            0.0,
            0.0,
            &t2,
        );
    }
}

/// Foglia della palma cinese: segmenti stretti a raggiera, uniti nella prima metà, con le punte spezzate.
fn ventaglio(d: &mut Disegno, r: Rametto, c: &mut Caso) {
    let (_, h) = r.misura();
    let centro = Vec3::new(0.0, h * 0.24, 0.0);
    let n = 44;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        let a = t * 2.35;
        let dir = Vec3::new(a.sin(), a.cos(), if i % 2 == 0 { 0.03 } else { -0.03 })
            .normalize_or(Vec3::Y);
        let lungo = h * (0.70 - 0.20 * t.abs().powf(1.6)) * c.tra(0.93, 1.04);
        let passo = 4.7 / n as f32;
        let mut tinta = Tinta::nuova(r.colore(), r.passa(), c);
        tinta.nerva = 0.35;
        // parte unita: spicchio pieno fino al 45 %, poi segmenti separati che si stringono
        let k = 9;
        for j in 0..k {
            let (u0, u1) = (j as f32 / k as f32, (j + 1) as f32 / k as f32);
            let largo = |u: f32| {
                let spicchio = u * lungo * passo * 0.55;
                if u < 0.45 {
                    spicchio
                } else {
                    (0.45 * lungo * passo * 0.55) * (1.0 - (u - 0.45) / 0.55).powf(0.6)
                }
            };
            let cade = |u: f32| Vec3::NEG_Y * lungo * 0.12 * (u - 0.5).max(0.0).powi(2) * 2.0;
            let (p0, p1) = (
                centro + dir * lungo * u0 + cade(u0),
                centro + dir * lungo * u1 + cade(u1),
            );
            let lato = Vec3::new(dir.y, -dir.x, 0.0);
            let v = [
                p0 - lato * largo(u0),
                p0 + lato * largo(u0),
                p1 + lato * largo(u1),
                p1 - lato * largo(u1),
            ];
            let x = [-1.0, 1.0, 1.0, -1.0];
            let y = [u0, u0, u1, u1];
            for tri in [[0usize, 1, 2], [0, 2, 3]] {
                let px = tri.map(|i| d.px(v[i]));
                let z = tri.map(|i| v[i].z + dir.z);
                d.t.triangolo(px, z, |w| {
                    let xx = x[tri[0]] * w[0] + x[tri[1]] * w[1] + x[tri[2]] * w[2];
                    let yy = y[tri[0]] * w[0] + y[tri[1]] * w[1] + y[tri[2]] * w[2];
                    let nerva = 1.0 - (xx.abs() / 0.16).min(1.0);
                    let (mut colore, passa) = tinta.qui(xx, yy, nerva, 0.0, false);
                    // punte gialle
                    colore = colore.lerp(
                        Vec3::new(0.12, 0.09, 0.035),
                        ((yy - 0.93) / 0.07).clamp(0.0, 1.0) * 0.8,
                    );
                    let n =
                        (Vec3::Z + lato * xx.signum() * 0.45 * (1.0 - nerva)).normalize_or(Vec3::Z);
                    Some(Punto {
                        colore,
                        normale: n,
                        passa,
                        ao: 0.75 + 0.25 * yy,
                    })
                });
            }
        }
    }
}
