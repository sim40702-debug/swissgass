//! Conifere: un tronco dritto e palchi di rami che scendono o salgono secondo la specie.

use super::chioma::{Carta, sfera};
use super::latifoglie::{Impalcatura, livelli};
use super::rametti::Rametto;
use super::scheletro::Ramo;
use super::{FormaVerde, Specie};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::Vec3;

pub(super) fn costruisci(s: Specie, variante: usize, seme: u64) -> Vec<FormaVerde> {
    let mut caso = Caso::nuovo(seme);
    let c = &mut caso;
    let k = variante as f32 / (s.varianti() - 1) as f32;
    let i = match s {
        Specie::Cipresso => cipresso(k, c),
        Specie::Cedro => cedro(k, c),
        Specie::Larice => palchi(false, k, c),
        _ => palchi(true, k, c),
    };
    livelli(
        &i,
        Strato::CortecciaConifera,
        false,
        s != Specie::Cipresso,
        if s == Specie::Cipresso { 0.8 } else { 0.45 },
        c,
    )
}

/// Abete rosso (`abete`) o larice.
fn palchi(abete: bool, k: f32, c: &mut Caso) -> Impalcatura {
    let alta = if abete {
        13.0 + 15.0 * k
    } else {
        13.0 + 11.0 * k
    } + c.tra(-1.0, 1.0);
    let largo = if abete { 2.3 + 2.0 * k } else { 2.3 + 1.1 * k };
    // nel bosco i rami bassi si seccano: la chioma comincia più in alto negli alberi alti
    let base = alta
        * if abete {
            0.06 + 0.16 * k
        } else {
            0.16 + 0.14 * k
        };
    let r0 = alta * 0.0115;
    let mut rami = Vec::new();
    let mut p = Vec3::new(0.0, -0.45, 0.0);
    let mut tronco = vec![(p, r0 * 1.02)];
    p = Vec3::ZERO;
    let storto = sfera(c) * Vec3::new(1.0, 0.0, 1.0) * 0.010;
    while p.y < alta {
        let t = p.y / alta;
        tronco.push((p, r0 * (1.0 - t).powf(0.85) + 0.006));
        p += Vec3::Y * 0.7 + storto * (1.0 - t) + sfera(c) * 0.006;
    }
    let asse = tronco.clone();
    let sul_tronco = |y: f32| -> Vec3 {
        let i = ((y / 0.7) as usize + 1).min(asse.len() - 2);
        let (a, b) = (asse[i].0, asse[i + 1].0);
        a.lerp(b, ((y - a.y) / (b.y - a.y).max(1e-3)).clamp(0.0, 1.0))
    };
    let raggio_a = |y: f32| r0 * (1.0 - (y / alta).clamp(0.0, 1.0)).powf(0.85) + 0.006;
    rami.push(Ramo {
        punti: tronco,
        ordine: 0,
    });
    let rametto = if abete {
        Rametto::Abete
    } else {
        Rametto::Larice
    };
    let (rl, ra) = rametto.misura();
    let mut carte = Vec::new();
    let mut y = base;
    let mut giro = c.tra(0.0, std::f32::consts::TAU);
    while y < alta - 0.35 {
        let t = (y - base) / (alta - base);
        // profilo a cono con le spalle: più larga in basso, punta stretta
        let lungo = largo
            * (1.0 - t).powf(if abete { 0.78 } else { 0.62 })
            * if t < 0.08 { 0.7 + t * 3.75 } else { 1.0 }
            + 0.18;
        let quanti = if abete { 6 } else { 5 };
        giro += 0.9;
        for q in 0..quanti {
            if !abete && c.capita(0.18) {
                continue;
            }
            let ang =
                giro + (q as f32 + c.tra(-0.28, 0.28)) / quanti as f32 * std::f32::consts::TAU;
            let l = lungo * c.tra(0.62, 1.18);
            let fuori = Vec3::new(ang.cos(), 0.0, ang.sin());
            let yb = (y + c.tra(-0.30, 0.30)).max(base * 0.95);
            // in alto i rami salgono, in basso scendono e poi rialzano la punta
            let pende = if abete {
                0.34 - 0.62 * (1.0 - t)
            } else {
                0.12 - 0.22 * (1.0 - t)
            };
            let rialza = if abete { 0.42 } else { 0.30 };
            let da = sul_tronco(yb);
            let punto = |u: f32| {
                da + fuori * (l * u)
                    + Vec3::Y
                        * l
                        * (pende * u + rialza * u * u * 0.55 - if abete { 0.10 * u } else { 0.0 })
            };
            let rr = (raggio_a(yb) * 0.33).min(0.045);
            rami.push(Ramo {
                punti: (0..=4)
                    .map(|i| {
                        let u = i as f32 / 4.0;
                        (punto(u), rr * (1.0 - u * 0.8))
                    })
                    .collect(),
                ordine: 1,
            });
            let tono = c.tra(70.0, 186.0);
            let mut u = if abete { 0.05 } else { 0.18 };
            let passo = (if abete { 0.27 } else { 0.22 } / l).clamp(0.05, 0.5);
            let mut lato = c.capita(0.5);
            while u < 1.0 {
                let q = punto(u);
                let avanti = (punto((u + 0.05).min(1.05)) - q).normalize_or(fuori);
                let fianco =
                    avanti.cross(Vec3::Y).normalize_or(Vec3::X) * if lato { 1.0 } else { -1.0 };
                lato = !lato;
                let apre = c.tra(0.55, 1.05) * (1.0 - u * 0.75);
                // i rametti dell'abete pendono un po' ai lati del ramo
                // metà dei rametti dell'abete pende come una tenda sotto il ramo: è quello che gli dà il corpo
                let tenda = c.capita(if abete { 0.6 } else { 0.35 });
                let (verso, faccia) = if tenda {
                    let v = (Vec3::NEG_Y * 0.95 + avanti * c.tra(0.25, 0.7) + sfera(c) * 0.22)
                        .normalize_or(Vec3::NEG_Y);
                    (
                        v,
                        (fianco * 0.8 + fuori * 0.35 + sfera(c) * 0.5).normalize_or(fianco),
                    )
                } else {
                    let v = (avanti
                        + fianco * apre
                        + Vec3::Y
                            * if abete {
                                -0.22 - 0.25 * (1.0 - u)
                            } else {
                                -0.10
                            }
                        + sfera(c) * 0.16)
                        .normalize_or(avanti);
                    (
                        v,
                        (Vec3::Y + fianco * 0.25 + sfera(c) * if abete { 0.35 } else { 0.9 })
                            .normalize_or(Vec3::Y),
                    )
                };
                let sc =
                    c.tra(0.75, 1.2) * (0.75 + 0.42 * (1.0 - t)) * if l < 0.8 { 0.72 } else { 1.0 };
                carte.push(Carta {
                    p: q - verso * 0.05,
                    verso,
                    faccia,
                    largo: rl * sc,
                    lungo: ra * sc,
                    strato: rametto,
                    tono: (tono + c.tra(-28.0, 28.0)).clamp(0.0, 255.0) as u8,
                    fase: (c.uno() * 255.0) as u8,
                    ciuffo: sul_tronco((yb - l * 0.55).max(0.2)),
                    specchio: c.capita(0.5),
                });
                u += passo * c.tra(0.8, 1.2);
            }
        }
        y += if abete {
            0.42 + 0.26 * (1.0 - t)
        } else {
            0.46 + 0.3 * (1.0 - t)
        } * (alta / 20.0).max(0.8);
    }
    // la cima
    for _ in 0..3 {
        carte.push(Carta {
            p: sul_tronco(alta - 0.6),
            verso: (Vec3::Y + sfera(c) * 0.12).normalize_or(Vec3::Y),
            faccia: sfera(c),
            largo: rl * 0.6,
            lungo: ra * 0.95,
            strato: rametto,
            tono: 150,
            fase: 100,
            ciuffo: sul_tronco(alta - 1.6),
            specchio: false,
        });
    }
    Impalcatura {
        rami,
        carte,
        altezza: alta,
    }
}

/// Cedro: un tronco grosso e palchi quasi orizzontali, larghi e staccati tra loro, con la cima appiattita.
fn cedro(k: f32, c: &mut Caso) -> Impalcatura {
    let alta = 29.0 + 1.5 * k;
    let storto = c.tra(0.0, std::f32::consts::TAU);
    let asse = |y: f32| {
        let s = (y / alta).max(0.0);
        Vec3::new(
            (s * 3.1 + storto).sin() * 0.35 * s,
            y,
            (s * 2.3 + storto).cos() * 0.35 * s,
        )
    };
    let grosso = |y: f32| 0.55 * (1.0 - (y / alta).clamp(0.0, 1.0)).powf(1.15) + 0.03;
    let mut rami = vec![Ramo {
        punti: (0..=20)
            .map(|i| {
                let y = -0.5 + (alta - 0.3) * i as f32 / 20.0;
                (asse(y), grosso(y))
            })
            .collect(),
        ordine: 0,
    }];
    let (rl, ra) = Rametto::AbeteRamo.misura();
    let mut carte = Vec::new();
    let palchi = 17;
    let mut giro = c.tra(0.0, std::f32::consts::TAU);
    for p in 0..palchi {
        let t = 0.17 + 0.80 * (p as f32 / (palchi - 1) as f32).powf(0.92);
        let largo = 7.2 * (1.0 - ((t - 0.17) / 0.86).powf(2.2)).max(0.03).sqrt();
        let quanti = if t > 0.85 { 3 } else { 4 };
        giro += 1.1;
        for q in 0..quanti {
            let ang =
                giro + (q as f32 + c.tra(-0.25, 0.25)) / quanti as f32 * std::f32::consts::TAU;
            let fuori = Vec3::new(ang.cos(), 0.0, ang.sin());
            let fianco = Vec3::new(-ang.sin(), 0.0, ang.cos());
            let l = largo * c.tra(0.72, 1.12);
            let da = asse(alta * t - l * 0.10 + c.tra(-0.45, 0.45));
            // sale un poco e poi si distende: la punta pende appena
            let punto = |u: f32| da + fuori * (l * u) + Vec3::Y * (l * (0.22 * u - 0.13 * u * u));
            let r0 = (grosso(da.y) * 0.42).min(0.16);
            rami.push(Ramo {
                punti: (0..=5)
                    .map(|i| {
                        let u = i as f32 / 5.0;
                        (punto(u), r0 * (1.0 - u * 0.85))
                    })
                    .collect(),
                ordine: 1,
            });
            // il palco: un ventaglio piatto di rametti sui due lati del ramo
            let n = (5.5 + l * 3.9) as usize;
            let tono = c.tra(70.0, 170.0);
            for i in 0..n {
                let u = 0.22 + 0.80 * (i as f32 + c.uno()) / n as f32;
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                let apre = l * 0.36 * (1.0 - ((u - 0.55) / 0.6).powi(2)).max(0.05).sqrt();
                let lato = s * apre * c.uno().sqrt();
                let dove = punto(u) + fianco * lato + Vec3::Y * c.tra(-0.45, 0.35);
                let pende = c.capita(0.42);
                let verso = if pende {
                    (Vec3::NEG_Y * 0.8 + fuori * 0.9 + sfera(c) * 0.4).normalize_or(Vec3::NEG_Y)
                } else {
                    (fuori + fianco * (s * c.tra(0.3, 1.0)) + Vec3::Y * c.tra(-0.12, 0.10))
                        .normalize_or(fuori)
                };
                let faccia = if pende {
                    (fuori + sfera(c) * 0.5).normalize_or(fuori)
                } else {
                    (Vec3::Y + sfera(c) * 0.55).normalize_or(Vec3::Y)
                };
                let sc = c.tra(0.62, 0.95);
                carte.push(Carta {
                    p: dove - verso * ra * sc * 0.4,
                    verso,
                    faccia,
                    largo: rl * sc,
                    lungo: ra * sc,
                    strato: Rametto::AbeteRamo,
                    tono: (tono + c.tra(-28.0, 28.0)).clamp(0.0, 255.0) as u8,
                    fase: (c.uno() * 255.0) as u8,
                    ciuffo: punto(u * 0.8) - Vec3::Y * 0.8,
                    specchio: c.capita(0.5),
                });
            }
        }
    }
    for _ in 0..14 {
        let v = (sfera(c) + Vec3::Y * 0.7).normalize_or(Vec3::Y);
        carte.push(Carta {
            p: asse(alta - 0.9) + sfera(c) * 0.5,
            verso: v,
            faccia: sfera(c),
            largo: rl * 0.5,
            lungo: ra * 0.5,
            strato: Rametto::AbeteRamo,
            tono: 140,
            fase: 100,
            ciuffo: asse(alta - 2.0),
            specchio: false,
        });
    }
    Impalcatura {
        rami,
        carte,
        altezza: alta,
    }
}

/// Cipresso: una colonna di rametti che salgono stretti.
fn cipresso(k: f32, c: &mut Caso) -> Impalcatura {
    let alta = 7.0 + 6.5 * k;
    let largo = 0.62 + 0.4 * k;
    let mut rami = vec![Ramo {
        punti: (0..=8)
            .map(|i| {
                (
                    Vec3::Y * (-0.4 + (alta * 0.9) * i as f32 / 8.0),
                    0.14 * (1.0 - i as f32 / 8.6),
                )
            })
            .collect(),
        ordine: 0,
    }];
    let (rl, ra) = Rametto::Cipresso.misura();
    let n = (520.0 + 420.0 * k) as usize;
    let mut carte = Vec::with_capacity(n);
    let gobbe = (
        c.tra(0.0, std::f32::consts::TAU),
        c.tra(0.0, std::f32::consts::TAU),
    );
    for i in 0..n {
        let t = ((i as f32 + c.uno()) / n as f32).powf(1.12);
        let y = 0.25 + t * (alta - 0.7);
        let ang = c.tra(0.0, std::f32::consts::TAU);
        let prof = (1.0 - t).powf(0.55) * (0.62 + 0.38 * (t * 7.0).min(1.0));
        let r = largo
            * prof
            * (1.0
                + 0.13 * (ang * 3.0 + y * 1.3 + gobbe.0).sin()
                + 0.1 * (y * 2.6 + gobbe.1).sin());
        let fuori = Vec3::new(ang.cos(), 0.0, ang.sin());
        let dentro = c.uno().powf(2.2);
        let verso =
            (Vec3::Y * 1.0 + fuori * c.tra(0.10, 0.42) + sfera(c) * 0.13).normalize_or(Vec3::Y);
        let sc = c.tra(0.75, 1.15) * (0.6 + 0.4 * prof);
        carte.push(Carta {
            p: Vec3::Y * y + fuori * (r * (1.0 - dentro * 0.6)).max(0.02) - verso * ra * sc * 0.35,
            verso,
            faccia: (fuori + sfera(c) * 0.35).normalize_or(fuori),
            largo: rl * sc,
            lungo: ra * sc,
            strato: Rametto::Cipresso,
            tono: c.tra(80.0, 176.0) as u8,
            fase: (c.uno() * 255.0) as u8,
            ciuffo: Vec3::Y * (y - 0.35),
            specchio: c.capita(0.5),
        });
    }
    for _ in 0..6 {
        let ang = c.tra(0.0, std::f32::consts::TAU);
        let y = c.tra(0.3, alta * 0.5);
        let f = Vec3::new(ang.cos(), 0.0, ang.sin());
        rami.push(Ramo {
            punti: vec![
                (Vec3::Y * y, 0.03),
                (Vec3::Y * (y + 0.6) + f * 0.25, 0.02),
                (Vec3::Y * (y + 1.5) + f * 0.35, 0.01),
            ],
            ordine: 1,
        });
    }
    Impalcatura {
        rami,
        carte,
        altezza: alta,
    }
}
