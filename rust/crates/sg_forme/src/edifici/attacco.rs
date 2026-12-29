//! Dove la casa tocca terra: marciapiedino, gradini, e attorno il giardino con muretto, recinzione, siepe e cancello.
//! Niente di questo entra nelle strade, nelle piazze o nelle altre case, e niente ferma la moto (non è nella fisica).

use super::casa::{Casa, Sito, Uscita};
use super::facciata::Tipo;
use super::guscio::{Guscio, Modo, SENZA_DIETRO, TUTTE, Telaio, Vernice};
use super::pianta::Lato;
use super::stile::Famiglia;
use super::tetto::Livello;
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

/// Densità della zona oltre la quale tra le case c'è il selciato invece del prato, e fin dove arriva dal muro (m).
pub const FITTO: f32 = 0.27;
pub const SELCIATO: f32 = 4.0;

pub fn attacco(casa: &Casa, liv: Livello, s: &Sito, out: &mut Uscita) {
    let g = &mut out.muri;
    let vicino = liv == Livello::Vicino;
    if vicino {
        for f in casa.facciate.iter().filter(|f| f.indietro == 0.0) {
            let l = &casa.pianta.lati[f.lato];
            let t = Telaio::nuovo(l.a, l.u, l.n);
            if l.portico.is_none() {
                marciapiedino(casa, l, &t, s, g);
            }
            for a in f
                .aperture
                .iter()
                .filter(|a| matches!(a.tipo, Tipo::Portone | Tipo::PortaVetro))
            {
                gradini(a.s, a.y[0], l, &t, s, g);
                if a.tipo == Tipo::PortaVetro {
                    // pensilina sopra l'atrio
                    let v = casa.stile.rilievi;
                    t.blocco(
                        g,
                        [a.s[0] - 0.7, a.s[1] + 0.7],
                        [a.y[1] + 0.12, a.y[1] + 0.28],
                        [0.0, 1.4],
                        &v,
                        SENZA_DIETRO,
                        0.9,
                    );
                }
            }
        }
    }
    // Il selciato dei vicoli c'è anche da media distanza, a maglia larga: se no tra le case tornerebbero terra e prato.
    if liv == Livello::Medio && s.densita > FITTO && casa.stile.famiglia != Famiglia::Capannone {
        for l in casa.pianta.lati.iter().filter(|l| l.portico.is_none()) {
            lastrico(l, &Telaio::nuovo(l.a, l.u, l.n), s, 2.6, 2.0, g);
        }
    }
    if casa.con_giardino() {
        recinto(casa, vicino, s, g);
    }
}

/// Fascia pavimentata lungo il muro: copre il taglio tra intonaco e prato.
fn marciapiedino(casa: &Casa, l: &Lato, t: &Telaio, s: &Sito, g: &mut Guscio) {
    if s.densita > FITTO && casa.stile.famiglia != Famiglia::Capannone {
        return lastrico(l, t, s, 1.3, 1.0, g);
    }
    let c = Caso::nuovo(casa.id() ^ 0x31).intero(3);
    let (larga, v) = match casa.stile.famiglia {
        Famiglia::Rustico | Famiglia::Paese => (
            0.55,
            Vernice::nuova(if c == 0 {
                Strato::Piode
            } else {
                Strato::Ciottoli
            })
            .per(0.9),
        ),
        Famiglia::Villa => (
            0.8,
            Vernice::nuova(if c == 0 {
                Strato::Ghiaia
            } else {
                Strato::Lastre
            })
            .per(0.95),
        ),
        Famiglia::Capannone => (1.4, Vernice::nuova(Strato::Cemento).per(0.7)),
        _ => (
            0.9,
            Vernice::nuova(if c == 0 {
                Strato::Cemento
            } else {
                Strato::Lastre
            })
            .per(0.85),
        ),
    };
    let n = (l.l / 1.3).ceil().max(1.0) as usize;
    let e0 = if l.convesso[0] && l.giro[0] > 0.5 {
        larga
    } else {
        0.0
    };
    let e1 = if l.convesso[1] && l.giro[1] > 0.5 {
        larga
    } else {
        0.0
    };
    // Base piana: attorno alla casa un piano solo, all'altezza del terreno più alto che tocca; se il terreno sale troppo,
    // lungo ogni muro la base sale diritta. Così non fa le gobbe del terreno contro il muro.
    let punto = |k: usize| -e0 + (l.l + e0 + e1) * k as f32 / n as f32;
    let suolo = |x: f32, d: f32| {
        let q = t.p(x, 0.0, d);
        (s.din.terreno)(q.x, q.z)
    };
    let piano = piano_base(casa, &(0..=n).map(punto).collect::<Vec<_>>(), larga, &suolo);
    // un po' in fuori rispetto al muro, mai sopra il manto della strada
    let y = |x: f32, d: f32| suolo(x, d) + 0.05;
    let si_puo = |k: usize| {
        let m = (punto(k) + punto(k + 1)) / 2.0;
        let q = l.a + l.u * m + l.n * larga;
        !(l.copertura(m - 0.3, m + 0.3) > l.terra(m)
            || s.altre.iter().any(|v| v.distanza(q) < 0.25)
            || (s.din.occupato)(q, y(m, larga), 0.15)
            || (s.din.occupato)(l.a + l.u * m + l.n * 0.3, y(m, 0.3), 0.1)
            || (suolo(m, 0.05) - suolo(m, larga)).abs() > larga * 0.6
            // sul ripido la base starebbe in aria come una lama: meglio niente
            || piano[k].max(piano[k + 1]) - suolo(m, larga) > 0.85)
    };
    let fatti: Vec<bool> = (0..n).map(si_puo).collect();
    for k in (0..n).filter(|k| fatti[*k]) {
        let (a, b) = (punto(k), punto(k + 1));
        let (ya, yb) = (piano[k], piano[k + 1]);
        let p = [
            t.p(a, ya - 0.015, larga),
            t.p(b, yb - 0.015, larga),
            t.p(b, yb, 0.0),
            t.p(a, ya, 0.0),
        ];
        let uv = [
            Vec2::new(a, larga),
            Vec2::new(b, larga),
            Vec2::new(b, 0.0),
            Vec2::new(a, 0.0),
        ];
        g.quattro(p, uv, &v, [0.2, 0.2, 0.5, 0.5], [0.95, 0.95, 0.6, 0.6]);
        // il fianco scende sotto il terreno
        let giu = |x: f32, y: f32| Vec3::Y * (y - suolo(x, larga) + 0.2).max(0.3);
        g.quadro([p[0] - giu(a, ya), p[1] - giu(b, yb), p[1], p[0]], &v, 0.8);
        // e si chiude dove la fascia si interrompe
        for (x, y, gira) in [(a, ya, false), (b, yb, true)] {
            let g0 = giu(x, y);
            let mut q = [
                t.p(x, y, 0.0) - g0,
                t.p(x, y, larga) - g0,
                t.p(x, y - 0.015, larga),
                t.p(x, y, 0.0),
            ];
            if gira {
                q = [q[1], q[0], q[3], q[2]];
            }
            let capo = if gira {
                k + 1 == n || !fatti[k + 1]
            } else {
                k == 0 || !fatti[k - 1]
            };
            if capo {
                g.quadro(q, &v, 0.8);
            }
        }
    }
}

/// Quota della base in ogni punto `x` lungo il muro.
fn piano_base(casa: &Casa, x: &[f32], larga: f32, suolo: &dyn Fn(f32, f32) -> f32) -> Vec<f32> {
    const TROPPO: f32 = 0.9;
    let alto = |x: f32| {
        [0.05, larga / 2.0, larga]
            .iter()
            .map(|d| suolo(x, *d))
            .fold(f32::MIN, f32::max)
            + 0.05
    };
    let [basso, cima] = casa.pianta.terra;
    if cima - basso < TROPPO {
        // il terreno davanti al muro può salire ancora un poco: si resta sopra anche lì, uguale per tutto il muro
        let y = x.iter().map(|x| alto(*x)).fold(cima + 0.05, f32::max);
        if y - basso < TROPPO + 0.25 {
            return vec![y; x.len()];
        }
    }
    // il terreno sale lungo il muro: una retta sola, la più bassa che gli sta sopra
    let q: Vec<f32> = x.iter().map(|x| alto(*x)).collect();
    let mezzo = x.iter().sum::<f32>() / x.len() as f32;
    let media = q.iter().sum::<f32>() / q.len() as f32;
    let (mut su, mut giu) = (0.0, 1e-3);
    for (x, q) in x.iter().zip(&q) {
        su += (x - mezzo) * (q - media);
        giu += (x - mezzo) * (x - mezzo);
    }
    let pende = su / giu;
    let sopra = x
        .iter()
        .zip(&q)
        .map(|(x, q)| q - pende * (x - mezzo))
        .fold(f32::MIN, f32::max);
    x.iter().map(|x| sopra + pende * (x - mezzo)).collect()
}

/// In centro tra le case non c'è prato: acciottolato fino alla strada o a metà strada con la casa di fronte.
fn lastrico(l: &Lato, t: &Telaio, s: &Sito, lungo: f32, passo: f32, g: &mut Guscio) {
    const LARGO: f32 = SELCIATO;
    let v = Vernice::nuova(Strato::Ciottoli).per(0.8);
    let guida = Vernice::nuova(Strato::Granito).per(0.85);
    let e = |k: usize| {
        if l.convesso[k] && l.giro[k] > 0.5 {
            LARGO
        } else {
            0.0
        }
    };
    let (e0, e1) = (e(0), e(1));
    let n = ((l.l + e0 + e1) / lungo).ceil().max(1.0) as usize;
    let y = |x: f32, d: f32| {
        let q = t.p(x, 0.0, d);
        (s.din.terreno)(q.x, q.z) + 0.05
    };
    // fin dove si arriva da ogni punto del muro
    let arrivo = |x: f32| {
        // sugli spigoli lo spicchio si divide a metà con il lato accanto
        let limite = if x < 0.0 {
            -x
        } else if x > l.l {
            x - l.l
        } else {
            0.0
        };
        let mut buono = 0.0;
        let mut d = 0.2;
        while d <= LARGO {
            let q = t.p(x, 0.0, d);
            let q2 = Vec2::new(q.x, q.z);
            let mio = (d * d + limite * limite).sqrt();
            let alto = y(x, d);
            if s.altre
                .iter()
                .any(|w| w.distanza(q2) < mio.min(LARGO) - 0.15)
                || (s.din.occupato)(q2, alto, 0.12)
                || (alto - l.terra(x)).abs() > 0.9
            {
                break;
            }
            buono = d;
            d += 0.4;
        }
        (buono, limite)
    };
    let xx = |k: usize| -e0 + (l.l + e0 + e1) * k as f32 / n as f32;
    let fino: Vec<(f32, f32)> = (0..=n).map(|k| arrivo(xx(k))).collect();
    for k in 0..n {
        let (a, b) = (xx(k), xx(k + 1));
        let ((fa, la), (fb, lb)) = (fino[k], fino[k + 1]);
        if fa.max(fb) < 0.3 {
            continue;
        }
        let righe = (fa.max(fb) / passo).ceil() as usize;
        for j in 0..righe {
            let (r0, r1) = (j as f32 / righe as f32, (j + 1) as f32 / righe as f32);
            // tra lo spigolo (diagonale) e il bordo
            let d = |f: f32, limite: f32, r: f32| limite.min(f) + (f - limite.min(f)) * r;
            let q = [
                (a, d(fa, la, r1)),
                (b, d(fb, lb, r1)),
                (b, d(fb, lb, r0)),
                (a, d(fa, la, r0)),
            ];
            if q[0].1 - q[3].1 < 0.02 && q[1].1 - q[2].1 < 0.02 {
                continue;
            }
            let p = q.map(|(x, d)| t.p(x, y(x, d), d));
            let ao = q.map(|(_, d)| 0.6 + 0.4 * (d / 1.2).min(1.0));
            g.quattro(p, p.map(|p| Vec2::new(p.x, p.z)), &v, [0.2; 4], ao);
            if j + 1 == righe {
                g.quadro(
                    [p[0] - Vec3::Y * 0.3, p[1] - Vec3::Y * 0.3, p[1], p[0]],
                    &guida,
                    0.8,
                );
            }
        }
    }
}

fn gradini(porta: [f32; 2], soglia: f32, l: &Lato, t: &Telaio, s: &Sito, g: &mut Guscio) {
    let m = (porta[0] + porta[1]) / 2.0;
    let terra = l.terra(m);
    let salto = soglia - terra;
    let n = ((salto - 0.03) / 0.17).ceil().clamp(0.0, 9.0) as usize;
    let v = Vernice::nuova(Strato::Granito).per(0.95);
    for k in 0..n {
        // dal più alto al più basso
        let y = soglia - 0.02 - salto * k as f32 / n as f32;
        let d = 0.42 + 0.3 * k as f32;
        let q = l.a + l.u * m + l.n * d;
        if (s.din.occupato)(q, y, 0.0) && k > 0 {
            break;
        }
        let e = 0.2 + 0.12 * k as f32;
        t.blocco(
            g,
            [porta[0] - e, porta[1] + e],
            [terra - 0.4, y],
            [0.0, d],
            &v,
            SENZA_DIETRO,
            0.9,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Chiusura {
    Muretto,
    MurettoFerro,
    Siepe,
    Rete,
    Legno,
    MuroSasso,
}

/// Recinzione attorno al giardino: segue il contorno della casa a qualche metro, si ferma a metà strada con i vicini.
fn recinto(casa: &Casa, vicino: bool, s: &Sito, g: &mut Guscio) {
    let c = &mut Caso::nuovo(casa.id() ^ 0x9e1);
    let genere = match casa.stile.famiglia {
        Famiglia::Paese => *c.scegli(&[
            Chiusura::MuroSasso,
            Chiusura::MuroSasso,
            Chiusura::Legno,
            Chiusura::Siepe,
        ]),
        Famiglia::Condominio => {
            *c.scegli(&[Chiusura::Siepe, Chiusura::Muretto, Chiusura::MurettoFerro])
        }
        _ => *c.scegli(&[
            Chiusura::Siepe,
            Chiusura::Siepe,
            Chiusura::MurettoFerro,
            Chiusura::MurettoFerro,
            Chiusura::Rete,
            Chiusura::Muretto,
        ]),
    };
    let voluta = c.tra(4.5, 9.0);
    // un punto ogni metro e mezzo circa su un contorno allargato e arrotondato
    let n = casa.pianta.lati.len();
    let mut giro: Vec<(Vec2, Vec2)> = Vec::new();
    for i in 0..n {
        let l = &casa.pianta.lati[i];
        let k = (l.l / 1.6).ceil().max(1.0) as usize;
        for j in 0..k {
            giro.push((l.punto(l.l * j as f32 / k as f32), l.n));
        }
        let m = &casa.pianta.lati[casa.pianta.dopo(i)];
        if l.convesso[1] {
            for j in 0..=3 {
                let r = l.n.lerp(m.n, j as f32 / 3.0).normalize_or(l.n);
                giro.push((l.b, r));
            }
        }
    }
    let quota = |p: Vec2| (s.din.terreno)(p.x, p.y);
    let base = casa.pianta.terra[1];
    // fin dove si può andare da ogni punto
    let fuori: Vec<Option<Vec2>> = giro
        .iter()
        .map(|(p, d)| {
            let mut buono = 0.0;
            let mut r = 1.0;
            while r <= voluta {
                let q = *p + *d * r;
                let y = quota(q);
                let largo = s
                    .altre
                    .iter()
                    .map(|v| v.distanza(q))
                    .fold(f32::MAX, f32::min);
                if largo < r + 0.4 || (s.din.occupato)(q, y, 1.0) || (y - base).abs() > 3.0 {
                    break;
                }
                buono = r;
                r += 0.5;
            }
            (buono >= 2.0).then(|| *p + *d * (buono - 0.3))
        })
        .collect();
    // il cancello sta davanti all'ingresso
    let cancello = casa.ingresso.map(|i| {
        let l = &casa.pianta.lati[i];
        (l.punto(l.l / 2.0), l.n)
    });
    let m = giro.len();
    let pietra = Vernice::nuova(Strato::Cemento).esa(0xa9a598);
    let sasso = Vernice::nuova(Strato::MuroSasso).modo(Modo::Muro);
    let ferro = Vernice::nuova(Strato::Metallo).esa(*c.scegli(&[0x2b3230, 0x3d4a42, 0x55585a]));
    let verde = Vernice::nuova(Strato::Muschio)
        .esa(*c.scegli(&[0x3c5228, 0x46602c, 0x344a2a]))
        .modo(Modo::Siepe)
        .seme(c.u32() as u8);
    let legno = Vernice::nuova(Strato::Legno).per(0.85);
    for i in 0..m {
        let (Some(a), Some(b)) = (fuori[i], fuori[(i + 1) % m]) else {
            continue;
        };
        let l = a.distance(b);
        if !(0.25..5.5).contains(&l) {
            continue;
        }
        let u = (b - a) / l;
        let d = Vec2::new(-u.y, u.x);
        let mezzo = (a + b) / 2.0;
        // non deve tagliare la casa né una strada
        if (s.din.occupato)(mezzo, quota(mezzo), 0.8) || s.altre.iter().any(|v| v.contiene(mezzo)) {
            continue;
        }
        let aperto = cancello.is_some_and(|(p, n)| {
            let k = (mezzo - p).dot(n);
            k > 0.0 && (mezzo - p - n * k).length() < 1.7
        });
        let (ya, yb) = (quota(a), quota(b));
        let mut asse = |sp: f32, giu: f32, su: f32, v: &Vernice, facce: u8| {
            // parallelepipedo che segue la pendenza
            let k = Vec3::new(d.x, 0.0, d.y) * sp;
            let (pa, pb) = (Vec3::new(a.x, ya, a.y), Vec3::new(b.x, yb, b.y));
            let (h0, h1) = (Vec3::Y * giu, Vec3::Y * su);
            let mut q = |p: [Vec3; 4], ao: f32| {
                let l = p[0].distance(p[1]);
                let h = p[1].distance(p[2]);
                let s = i as f32 * 1.6;
                g.quattro(
                    p,
                    [
                        Vec2::new(s, h),
                        Vec2::new(s + l, h),
                        Vec2::new(s + l, 0.0),
                        Vec2::new(s, 0.0),
                    ],
                    v,
                    [0.8, 0.8, 0.2, 0.2],
                    [ao * 0.65, ao * 0.65, ao, ao],
                );
            };
            if facce & 1 != 0 {
                q([pa + k + h0, pb + k + h0, pb + k + h1, pa + k + h1], 1.0);
                q([pb - k + h0, pa - k + h0, pa - k + h1, pb - k + h1], 1.0);
            }
            if facce & 2 != 0 {
                q([pa + k + h1, pb + k + h1, pb - k + h1, pa - k + h1], 1.0);
            }
            if facce & 4 != 0 {
                q([pb + k + h0, pb - k + h0, pb - k + h1, pb + k + h1], 1.0);
                q([pa - k + h0, pa + k + h0, pa + k + h1, pa - k + h1], 1.0);
            }
        };
        if aperto {
            // pilastrini e cancello di ferro
            asse(
                0.02,
                0.12,
                1.25,
                &ferro.modo(Modo::Rada).extra([95, 0, 0, 0]),
                1,
            );
            asse(0.03, 1.2, 1.27, &ferro, 3);
            for p in [a, b] {
                let y = quota(p);
                g.scatola(
                    Vec3::new(p.x, y + 0.6, p.y),
                    Vec3::new(u.x, 0.0, u.y) * 0.16,
                    Vec3::Y * 0.85,
                    Vec3::new(d.x, 0.0, d.y) * 0.16,
                    &pietra,
                    0b01_1111,
                    0.95,
                );
            }
            continue;
        }
        match genere {
            Chiusura::Siepe => asse(0.34, -0.2, 1.35, &verde, 7),
            Chiusura::Muretto => {
                asse(0.1, -0.4, 0.8, &pietra, 7);
                asse(0.14, 0.8, 0.86, &pietra.per(0.9), 7);
            }
            Chiusura::MuroSasso => asse(0.22, -0.4, 0.85, &sasso, 7),
            Chiusura::MurettoFerro | Chiusura::Rete | Chiusura::Legno => {
                let zoccolo = if genere == Chiusura::MurettoFerro {
                    0.45
                } else {
                    0.08
                };
                if genere != Chiusura::Legno {
                    asse(0.1, -0.4, zoccolo, &pietra, 7);
                }
                let v = if genere == Chiusura::Legno {
                    legno
                } else {
                    ferro
                };
                let (alto, copre) = match genere {
                    Chiusura::Legno => (1.0, 150),
                    Chiusura::Rete => (1.3, 45),
                    _ => (1.25, 85),
                };
                if vicino && genere != Chiusura::Rete {
                    let passo = if genere == Chiusura::Legno {
                        0.16
                    } else {
                        0.12
                    };
                    let k = (l / passo).round().max(1.0) as usize;
                    let r = if genere == Chiusura::Legno {
                        0.045
                    } else {
                        0.008
                    };
                    asse(0.018, alto - 0.12, alto - 0.08, &v, 3);
                    asse(0.018, zoccolo + 0.1, zoccolo + 0.14, &v, 3);
                    for j in 0..k {
                        let p = a.lerp(b, (j as f32 + 0.5) / k as f32);
                        let y = ya + (yb - ya) * (j as f32 + 0.5) / k as f32;
                        let h = (alto - zoccolo) / 2.0;
                        g.scatola(
                            Vec3::new(p.x, y + zoccolo + h, p.y),
                            Vec3::new(u.x, 0.0, u.y) * r,
                            Vec3::Y * h,
                            Vec3::new(d.x, 0.0, d.y) * 0.01,
                            &v,
                            // di taglio il ferro non si vede
                            if genere == Chiusura::Legno {
                                0b01_1111
                            } else {
                                0b00_0011
                            },
                            0.95,
                        );
                    }
                } else {
                    asse(
                        0.01,
                        zoccolo,
                        alto,
                        &v.modo(Modo::Rada).extra([copre, 0, 0, 0]),
                        1,
                    );
                }
                let p = a;
                g.scatola(
                    Vec3::new(p.x, ya + alto / 2.0, p.y),
                    Vec3::new(u.x, 0.0, u.y) * 0.03,
                    Vec3::Y * (alto / 2.0 + 0.03),
                    Vec3::new(d.x, 0.0, d.y) * 0.03,
                    &v,
                    0b01_1111,
                    0.95,
                );
            }
        }
    }
    let _ = TUTTE;
}
