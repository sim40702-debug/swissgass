//! Alberi a foglia larga e arbusti: la forma della chioma è fatta di masse di rami irregolari dentro una sagoma tipica
//! della specie; i rami crescono davvero verso quelle masse e le foglie stanno sui rami sottili.

use super::chioma::{Carta, Carte, Massa, dirada, metti, rombi, sfera};
use super::rametti::Rametto;
use super::scheletro::{Crescita, Nodo, Ramo, Tubi, colonizza, ingrossa, legno, rami};
use super::{FormaVerde, Specie};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::Vec3;

/// Ritratto di una specie. Le misure sono (minimo, massimo) tra le varianti.
struct Ritratto {
    altezza: (f32, f32),
    /// Altezza della base della chioma, in parti dell'altezza.
    base: (f32, f32),
    raggio: (f32, f32),
    tronco: f32,
    /// Quanti fusti partono da terra.
    fusti: usize,
    /// Dove la chioma è più larga (0 = in basso, 1 = in cima) e quanto è piena sopra e sotto (esponente).
    pancia: f32,
    su: f32,
    giu: f32,
    /// Masse di foglie: quante, quanto grandi (in parti del raggio), quanto sparse.
    masse: usize,
    grandezza: f32,
    bersagli: usize,
    crescita: Crescita,
    /// Carte del livello ricco e raggio sotto cui un ramo porta foglie.
    carte: usize,
    sottile: f32,
    scala: f32,
    /// Direzione dei rametti: verso l'alto (+) o pendenti (−); quanto le foglie stanno piatte in orizzontale.
    alza: f32,
    piatto: f32,
    rametto: Rametto,
    corteccia: Strato,
    /// Punte dei rami (m).
    punta: f32,
}

const CRESCITA: Crescita = Crescita {
    passo: 0.42,
    sente: 3.2,
    raggiunge: 0.75,
    spinta: 0.10,
    dritto: 0.55,
    nodoso: 0.16,
};

fn ritratto(s: Specie, variante: usize) -> Ritratto {
    let base = Ritratto {
        altezza: (11.0, 16.0),
        base: (0.22, 0.34),
        raggio: (3.8, 5.2),
        tronco: 0.24,
        fusti: 1,
        pancia: 0.42,
        su: 2.0,
        giu: 1.6,
        masse: 44,
        grandezza: 0.28,
        bersagli: 1400,
        crescita: CRESCITA,
        carte: 1400,
        sottile: 0.026,
        scala: 0.92,
        alza: 0.10,
        piatto: 0.45,
        rametto: Rametto::Castagno,
        corteccia: Strato::CortecciaScura,
        punta: 0.007,
    };
    match s {
        // castagno: chioma larga e irregolare, tronco grosso, rami che salgono
        Specie::Castagno => Ritratto {
            altezza: if variante >= 3 {
                (7.5, 10.0)
            } else {
                (12.5, 17.0)
            },
            raggio: if variante >= 3 {
                (2.4, 3.2)
            } else {
                (4.0, 5.6)
            },
            tronco: if variante >= 3 { 0.13 } else { 0.32 },
            scala: 1.0,
            carte: if variante >= 3 { 640 } else { 1650 },
            bersagli: if variante >= 3 { 500 } else { 1600 },
            ..base
        },
        // faggio: alto, chioma a cupola, piani di foglie orizzontali, corteccia liscia e grigia
        Specie::Faggio => Ritratto {
            altezza: if variante == 3 {
                (9.0, 11.0)
            } else {
                (15.0, 20.0)
            },
            base: (0.26, 0.40),
            raggio: if variante == 3 {
                (2.2, 2.8)
            } else {
                (3.6, 4.8)
            },
            tronco: if variante == 3 { 0.11 } else { 0.27 },
            pancia: 0.5,
            su: 1.7,
            masse: 58,
            grandezza: 0.27,
            carte: if variante == 3 { 900 } else { 1950 },
            bersagli: 1700,
            alza: 0.02,
            piatto: 0.85,
            rametto: Rametto::Faggio,
            corteccia: Strato::CortecciaPlatano,
            crescita: Crescita {
                spinta: 0.16,
                nodoso: 0.10,
                ..CRESCITA
            },
            ..base
        },
        // betulla: snella, chioma rada, rametti che pendono
        Specie::Betulla => Ritratto {
            altezza: (11.0, 16.0),
            base: (0.24, 0.34),
            raggio: (2.0, 2.9),
            tronco: 0.135,
            pancia: 0.34,
            su: 1.35,
            giu: 1.6,
            masse: 46,
            grandezza: 0.34,
            carte: 1200,
            bersagli: 1300,
            sottile: 0.016,
            scala: 0.95,
            alza: -0.55,
            piatto: 0.15,
            rametto: Rametto::Betulla,
            corteccia: Strato::CortecciaBetulla,
            crescita: Crescita {
                spinta: 0.22,
                passo: 0.36,
                raggiunge: 0.6,
                ..CRESCITA
            },
            punta: 0.0045,
            ..base
        },
        // tiglio: ovale fitto, ordinato
        Specie::Tiglio => Ritratto {
            altezza: (9.5, 14.0),
            base: (0.20, 0.27),
            raggio: (3.0, 4.1),
            tronco: 0.2,
            pancia: 0.36,
            su: 1.8,
            masse: 56,
            grandezza: 0.26,
            carte: 1800,
            bersagli: 1600,
            alza: -0.05,
            piatto: 0.5,
            rametto: Rametto::Tiglio,
            ..base
        },
        // platano del lungolago: potato basso e largo, braccia grosse quasi orizzontali
        Specie::Platano => Ritratto {
            altezza: (6.6, 7.8),
            base: (0.36, 0.42),
            raggio: (3.9, 4.8),
            tronco: 0.24,
            pancia: 0.36,
            su: 2.6,
            giu: 2.4,
            masse: 48,
            grandezza: 0.25,
            carte: 1350,
            bersagli: 1300,
            sottile: 0.032,
            alza: 0.22,
            piatto: 0.5,
            rametto: Rametto::Platano,
            corteccia: Strato::CortecciaPlatano,
            crescita: Crescita {
                spinta: -0.02,
                passo: 0.40,
                dritto: 0.8,
                ..CRESCITA
            },
            punta: 0.0095,
            ..base
        },
        Specie::PlatanoAlto => Ritratto {
            altezza: (16.0, 21.0),
            base: (0.24, 0.3),
            raggio: (5.4, 6.8),
            tronco: 0.42,
            pancia: 0.45,
            masse: 62,
            grandezza: 0.22,
            carte: 1950,
            bersagli: 1700,
            scala: 1.12,
            rametto: Rametto::Platano,
            corteccia: Strato::CortecciaPlatano,
            crescita: Crescita {
                passo: 0.5,
                raggiunge: 0.9,
                sente: 4.0,
                ..CRESCITA
            },
            ..base
        },
        // robinia: chioma alta, rada e a nuvole staccate
        Specie::Robinia => Ritratto {
            altezza: (10.0, 15.0),
            base: (0.36, 0.46),
            raggio: (2.6, 3.7),
            tronco: 0.16,
            pancia: 0.55,
            masse: 19,
            grandezza: 0.31,
            carte: 900,
            bersagli: 650,
            alza: -0.12,
            piatto: 0.4,
            rametto: Rametto::Robinia,
            crescita: Crescita {
                nodoso: 0.26,
                ..CRESCITA
            },
            ..base
        },
        Specie::Nocciolo => Ritratto {
            altezza: (3.8, 5.6),
            base: (0.12, 0.18),
            raggio: (1.7, 2.5),
            tronco: 0.045,
            fusti: 7,
            pancia: 0.55,
            su: 2.0,
            masse: 32,
            grandezza: 0.34,
            carte: 760,
            bersagli: 700,
            sottile: 0.017,
            rametto: Rametto::Tiglio,
            crescita: Crescita {
                passo: 0.26,
                sente: 2.0,
                raggiunge: 0.45,
                spinta: 0.2,
                ..CRESCITA
            },
            punta: 0.005,
            ..base
        },
        // alberello da giardino: acero, prugno, magnolia giovane
        Specie::Alberello => Ritratto {
            altezza: (3.4, 5.2),
            base: (0.30, 0.38),
            raggio: (1.3, 2.0),
            tronco: 0.07,
            masse: 28,
            grandezza: 0.34,
            carte: 700,
            bersagli: 700,
            sottile: 0.014,
            rametto: Rametto::Alberello,
            crescita: Crescita {
                passo: 0.24,
                sente: 2.0,
                raggiunge: 0.42,
                ..CRESCITA
            },
            punta: 0.0045,
            ..base
        },
        Specie::Alloro => Ritratto {
            altezza: (2.4, 4.2),
            base: (0.02, 0.05),
            raggio: (1.0, 1.6),
            tronco: 0.05,
            fusti: 5,
            pancia: 0.35,
            su: 1.8,
            giu: 3.0,
            masse: 44,
            grandezza: 0.36,
            carte: 1000,
            bersagli: 900,
            sottile: 0.02,
            alza: 0.45,
            piatto: 0.2,
            rametto: Rametto::Alloro,
            crescita: Crescita {
                passo: 0.2,
                sente: 1.6,
                raggiunge: 0.36,
                spinta: 0.2,
                ..CRESCITA
            },
            punta: 0.005,
            ..base
        },
        Specie::Oleandro => Ritratto {
            altezza: (1.7, 2.6),
            base: (0.02, 0.05),
            raggio: (0.85, 1.25),
            tronco: 0.032,
            fusti: 8,
            pancia: 0.55,
            su: 2.0,
            giu: 2.4,
            masse: 30,
            grandezza: 0.38,
            carte: 420,
            bersagli: 420,
            sottile: 0.015,
            scala: 0.95,
            alza: 0.6,
            piatto: 0.1,
            rametto: Rametto::Oleandro,
            crescita: Crescita {
                passo: 0.2,
                sente: 1.4,
                raggiunge: 0.34,
                spinta: 0.3,
                ..CRESCITA
            },
            punta: 0.004,
            ..base
        },
        // siepe tosata, un pezzo da 1,6 m: qui la sagoma è una scatola (vedi `bersaglio`)
        Specie::Siepe => Ritratto {
            altezza: (1.35, 1.6),
            base: (0.02, 0.03),
            raggio: (0.85, 0.85),
            tronco: 0.025,
            fusti: 6,
            carte: 420,
            bersagli: 300,
            sottile: 0.02,
            alza: 0.35,
            piatto: 0.1,
            rametto: Rametto::Siepe,
            crescita: Crescita {
                passo: 0.16,
                sente: 1.2,
                raggiunge: 0.26,
                spinta: 0.2,
                ..CRESCITA
            },
            punta: 0.004,
            ..base
        },
        // rovi e cespugli bassi del bordo del bosco
        _ => Ritratto {
            altezza: (0.8, 1.4),
            base: (0.02, 0.05),
            raggio: (0.9, 1.5),
            tronco: 0.018,
            fusti: 9,
            pancia: 0.3,
            su: 1.8,
            giu: 3.0,
            masse: 12,
            grandezza: 0.45,
            carte: 170,
            bersagli: 160,
            sottile: 0.02,
            alza: 0.2,
            piatto: 0.5,
            rametto: Rametto::Rovo,
            crescita: Crescita {
                passo: 0.2,
                sente: 1.4,
                raggiunge: 0.36,
                ..CRESCITA
            },
            punta: 0.004,
            ..base
        },
    }
}

/// Raggio della sagoma all'altezza `t` (0-1) della chioma, in parti del raggio massimo.
fn sagoma(r: &Ritratto, t: f32) -> f32 {
    if t < r.pancia {
        let x = 1.0 - t / r.pancia;
        (1.0 - x.powf(r.giu)).max(0.0).powf(0.6)
    } else {
        let x = (t - r.pancia) / (1.0 - r.pancia);
        (1.0 - x.powf(r.su)).max(0.0).powf(0.62)
    }
}

pub(super) struct Impalcatura {
    pub rami: Vec<Ramo>,
    pub carte: Vec<Carta>,
    pub altezza: f32,
}

fn cresci(s: Specie, r: &Ritratto, variante: usize, caso: &mut Caso) -> Impalcatura {
    let n = s.varianti().max(2) as f32 - 1.0;
    // le varianti si dividono la gamma di misure, con un po' di caso
    let k = |c: &mut Caso, (a, b): (f32, f32)| {
        a + (b - a) * ((variante as f32 / n) * 0.7 + c.uno() * 0.3).clamp(0.0, 1.0)
    };
    let alta = k(caso, r.altezza);
    let base = alta * k(caso, r.base);
    let raggio = k(caso, r.raggio);
    let chioma = alta - base;
    // masse di foglie dentro la sagoma, soprattutto verso l'esterno
    let mut masse: Vec<(Vec3, f32)> = Vec::new();
    let fuori_asse = Vec3::new(caso.tra(-1.0, 1.0), 0.0, caso.tra(-1.0, 1.0)) * raggio * 0.12;
    let lobi = (
        caso.tra(0.0, std::f32::consts::TAU),
        caso.tra(0.0, std::f32::consts::TAU),
    );
    let mut prove = 0;
    while masse.len() < r.masse && prove < 4000 {
        prove += 1;
        let t = caso.uno().powf(0.85);
        let ang = caso.tra(0.0, std::f32::consts::TAU);
        let lobo =
            1.0 + 0.16 * (ang * 2.0 + lobi.0).sin() + 0.12 * (ang * 3.0 + lobi.1 + t * 3.0).sin();
        let g = raggio * r.grandezza * caso.tra(0.65, 1.25);
        let massimo = (sagoma(r, t) * raggio * lobo - g * 0.55).max(0.0);
        let d = massimo * caso.uno().powf(0.48);
        let p = fuori_asse + Vec3::new(ang.cos() * d, base + t * chioma, ang.sin() * d);
        // si tengono discoste: tra una massa e l'altra si vede il cielo
        if masse.iter().all(|m| m.0.distance(p) > (m.1 + g) * 0.42) || prove > 3000 {
            masse.push((p, g));
        }
    }
    let scatola = s == Specie::Siepe;
    let mut bersagli = Vec::with_capacity(r.bersagli);
    for _ in 0..r.bersagli {
        if scatola {
            bersagli.push(Vec3::new(
                caso.tra(-0.82, 0.82),
                caso.tra(0.1, alta - 0.12),
                caso.tra(-0.36, 0.36),
            ));
            continue;
        }
        let m = caso.scegli(&masse);
        let q = m.0 + sfera(caso) * m.1 * caso.uno().powf(0.45) * Vec3::new(1.0, 0.72, 1.0);
        if q.y > base * 0.55 && q.y < alta {
            bersagli.push(q);
        }
    }
    // fusti
    let mut nodi: Vec<Nodo> = Vec::new();
    let r0 = r.tronco
        * if r.fusti == 1 {
            (alta / ((r.altezza.0 + r.altezza.1) * 0.5)).powf(1.2)
        } else {
            1.0
        };
    nodi.push(Nodo {
        p: Vec3::new(0.0, -0.45, 0.0),
        r: 0.0,
        padre: 0,
    });
    let passo = r.crescita.passo;
    if r.fusti == 1 {
        let storto = Vec3::new(caso.tra(-1.0, 1.0), 0.0, caso.tra(-1.0, 1.0))
            * match s {
                Specie::Castagno | Specie::Robinia => 0.07,
                _ => 0.03,
            };
        // il tronco entra nella chioma: i rami grossi partono a quote diverse
        let fin = base
            + chioma
                * match s {
                    Specie::Betulla => 0.7,
                    Specie::Faggio => 0.5,
                    Specie::Tiglio | Specie::PlatanoAlto | Specie::Robinia => 0.35,
                    Specie::Platano => 0.05,
                    _ => 0.18,
                };
        let mut p = Vec3::ZERO;
        let mut dir = Vec3::Y;
        while p.y < fin {
            nodi.push(Nodo {
                p,
                r: 0.0,
                padre: nodi.len() - 1,
            });
            dir =
                (dir + storto * passo + sfera(caso) * 0.06 + Vec3::Y * 0.12).normalize_or(Vec3::Y);
            p += dir * passo;
        }
    } else {
        for f in 0..r.fusti {
            let a = (f as f32 + caso.uno() * 0.7) / r.fusti as f32 * std::f32::consts::TAU;
            let larga = if scatola {
                Vec3::new(0.8, 0.0, 0.2)
            } else {
                Vec3::ONE * (raggio * 0.16)
            };
            let mut p = Vec3::new(a.cos(), 0.0, a.sin()) * larga * caso.tra(0.5, 1.0);
            let mut padre = 0;
            let dir = (Vec3::Y + Vec3::new(a.cos(), 0.0, a.sin()) * caso.tra(0.15, 0.5))
                .normalize_or(Vec3::Y);
            while p.y < base.max(passo * 2.0) {
                nodi.push(Nodo { p, r: 0.0, padre });
                padre = nodi.len() - 1;
                p += (dir + sfera(caso) * 0.12) * passo;
            }
        }
    }
    let mut nodi = colonizza(nodi, bersagli, &r.crescita, caso);
    let grosso = if r.fusti == 1 {
        r0
    } else {
        r0 * (r.fusti as f32).sqrt()
    };
    ingrossa(&mut nodi, r.punta, grosso);
    let rami = rami(&nodi);

    // foglie: sui rami sottili, più fitte verso le punte
    let mut posti: Vec<(Vec3, Vec3, f32, usize)> = Vec::new();
    for (ir, ramo) in rami.iter().enumerate() {
        for w in ramo.punti.windows(2) {
            let ((a, ra), (b, rb)) = (w[0], w[1]);
            if ra.min(rb) < r.sottile {
                let peso = if rb < r.punta * 1.6 { 2.2 } else { 1.0 };
                posti.push((b, (b - a).normalize_or(Vec3::Y), peso, ir));
            }
        }
    }
    let toni: Vec<f32> = rami.iter().map(|_| caso.uno()).collect();
    let totale: f32 = posti.iter().map(|p| p.2).sum();
    let mut carte = Vec::with_capacity(r.carte);
    let centro = fuori_asse + Vec3::Y * (base + chioma * 0.42);
    let mut avanzo = 0.0;
    for (p, d, peso, ir) in &posti {
        avanzo += r.carte as f32 * peso / totale;
        while avanzo >= 1.0 {
            avanzo -= 1.0;
            let fuori = (*p - centro).normalize_or(Vec3::Y);
            let verso = (*d * 0.55 + fuori * 0.5 + sfera(caso) * 0.75 + Vec3::Y * r.alza)
                .normalize_or(Vec3::Y);
            let faccia = (Vec3::Y * (0.15 + 0.75 * r.piatto)
                + fuori * (0.95 - 0.5 * r.piatto)
                + sfera(caso) * (1.0 - 0.5 * r.piatto))
                .normalize_or(Vec3::Y);
            let (l, a) = r.rametto.misura();
            let sc = r.scala * caso.tra(0.78, 1.18);
            let massa = masse
                .iter()
                .min_by(|x, y| {
                    x.0.distance_squared(*p)
                        .total_cmp(&y.0.distance_squared(*p))
                })
                .map_or(centro, |m| m.0);
            let tono = 128.0 + (toni[*ir] - 0.5) * 80.0 + (caso.uno() - 0.5) * 40.0;
            carte.push(Carta {
                p: *p + sfera(caso) * 0.05 - verso * 0.08,
                verso,
                faccia,
                largo: l * sc,
                lungo: a * sc,
                strato: r.rametto,
                tono: tono.clamp(0.0, 255.0) as u8,
                fase: (caso.uno() * 255.0) as u8,
                // tra il centro della massa e quello dell'albero: volume grande e volumi piccoli insieme
                ciuffo: if scatola {
                    Vec3::new(p.x, p.y * 0.8, 0.0)
                } else {
                    massa.lerp(centro, 0.45) - Vec3::Y * raggio * 0.12
                },
                specchio: caso.capita(0.5),
            });
        }
    }
    if scatola {
        // siepe tosata: foglie su tutta la superficie della scatola, tagliate a filo
        let mezza = Vec3::new(0.86, alta * 0.5, 0.36);
        for c in &mut carte {
            let mut q = Vec3::new(
                caso.tra(-1.0, 1.0),
                caso.tra(-1.0, 1.0),
                caso.tra(-1.0, 1.0),
            );
            let mut fuori = match caso.pesato(&[0.62, 0.30, 0.08]) {
                0 => Vec3::Z * q.z.signum(),
                1 => Vec3::Y,
                _ => Vec3::X * q.x.signum(),
            };
            let dentro = caso.uno().powi(2) * 0.30;
            q = q * (Vec3::ONE - fuori.abs()) + fuori * (1.0 - dentro);
            c.p = q * mezza + Vec3::Y * mezza.y;
            fuori = (fuori + sfera(caso) * 0.45).normalize_or(fuori);
            c.verso = (Vec3::Y * 0.55 + fuori * 0.5 + sfera(caso) * 0.6).normalize_or(Vec3::Y);
            c.faccia = (fuori + sfera(caso) * 0.35).normalize_or(fuori);
            c.p -= c.verso * c.lungo * 0.55;
            c.ciuffo = Vec3::new(c.p.x, c.p.y * 0.75, 0.0);
        }
    }
    if s == Specie::Betulla {
        // rametti lunghi che pendono dalle punte
        for c in &mut carte {
            c.verso = (c.verso + Vec3::NEG_Y * 0.55).normalize_or(Vec3::NEG_Y);
        }
    }
    Impalcatura {
        rami,
        carte,
        altezza: alta,
    }
}

/// Dalla pianta cresciuta ai livelli di dettaglio.
pub(super) fn livelli(
    i: &Impalcatura,
    corteccia: Strato,
    basso: bool,
    aghi: bool,
    gonfia: f32,
    caso: &mut Caso,
) -> Vec<FormaVerde> {
    let massa = Massa::nuova(&i.carte, if basso { 0.35 } else { 0.8 }, 0.42);
    let tubi = if basso {
        [
            (0.007, 5, 2),
            (0.018, 3, 3),
            (0.05, 3, 5),
            (0.05, 3, 6),
            (0.05, 3, 8),
        ]
    } else {
        // il livello lontano tiene il tronco e i rami grossi, anche negli alberi sottili
        let grosso = i.rami.first().map_or(0.2, |r| r.punti[r.punti.len() / 3].1);
        [
            (0.016, 9, 1),
            (0.045f32.min(grosso * 0.3), 5, 3),
            (0.10f32.min(grosso * 0.6), 4, 5),
            (0.12f32.min(grosso * 0.7), 3, 8),
            (0.12f32.min(grosso * 0.7), 3, 9),
        ]
    };
    let n = i.carte.len();
    let mut out = Vec::new();
    for (l, (minimo, lati, salta)) in tubi.into_iter().enumerate() {
        let mut f = FormaVerde::default();
        let mut c2 = caso.clone();
        legno(
            &mut f,
            &i.rami,
            corteccia,
            &Tubi {
                minimo,
                lati_massimi: lati,
                salta,
            },
            i.altezza,
            &mut c2,
        );
        match l {
            0 => metti(&mut f, &i.carte, &massa, Carte::Piegate, gonfia, i.altezza),
            1 => {
                let c = dirada(
                    &i.carte,
                    (n as f32 * if aghi { 0.43 } else { 0.42 }) as usize,
                    if basso {
                        1.6
                    } else if aghi {
                        1.45
                    } else {
                        1.42
                    },
                    &mut c2,
                );
                metti(&mut f, &c, &massa, Carte::Piatte, gonfia, i.altezza);
            }
            // solo per le mappe di ombra: metà delle foglie basta a fermare il sole e costa la metà dei punti
            3 => {
                let quante = ((n as f32 * if aghi { 0.062 } else { 0.042 }) as usize).max(10);
                let c = dirada(&i.carte, quante, 3.0, &mut c2);
                metti(&mut f, &c, &massa, Carte::Piatte, gonfia, i.altezza);
            }
            // come la forma d'ombra, ma con rombi pieni al posto delle carte: nelle ombre lontane un punto copre 7 cm, le foglie
            // non si distinguono e la scheda video fa a meno di leggere le immagini
            4 => {
                let quante = ((n as f32 * if aghi { 0.062 } else { 0.042 }) as usize).max(10);
                rombi(&mut f, &dirada(&i.carte, quante, 3.0, &mut c2), i.altezza);
            }
            _ => {
                let c = dirada(
                    &i.carte,
                    ((n as f32 * if aghi { 0.155 } else { 0.13 }) as usize).max(12),
                    if basso {
                        2.7
                    } else if aghi {
                        2.05
                    } else {
                        2.2
                    },
                    &mut c2,
                );
                metti(
                    &mut f,
                    &c,
                    &massa,
                    Carte::Piatte,
                    (gonfia + 0.12).min(1.0),
                    i.altezza,
                );
            }
        }
        out.push(f);
    }
    out
}

pub(super) fn costruisci(s: Specie, variante: usize, seme: u64) -> Vec<FormaVerde> {
    let mut caso = Caso::nuovo(seme);
    let r = ritratto(s, variante);
    let i = cresci(s, &r, variante, &mut caso);
    let basso = i.altezza < 6.0 && s != Specie::Platano;
    livelli(&i, r.corteccia, basso, false, 0.62, &mut caso)
}
