//! Dai progetti delle facciate ai triangoli: muri con i fori veri, spallette, cornici, davanzali, ante, balconi.

use super::facciata::{Apertura, Arco, Balcone, Facciata, Parapetto, Scuro, Tipo};
use super::guscio::{Guscio, Modo, SENZA_DIETRO, TUTTE, Telaio, Vernice, otto};
use super::insegne::MERCE;
use super::pianta::Lato;
use super::stile::{Famiglia, Oscuri, Stile};
use super::tetto::Livello;
use crate::caso::Caso;
use crate::forma::lineare;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

/// Quota della metà alta di un'apertura ad arco in funzione della distanza dal centro (0-1).
fn curva(a: &Apertura, k: f32) -> f32 {
    let r = a.larga() / 2.0;
    match a.arco {
        Arco::No => a.y[1],
        Arco::Tondo => {
            let r2 = r.min(a.y[1] - a.y[0]);
            a.y[1] - r2 + r2 * (1.0 - k * k).max(0.0).sqrt()
        }
        Arco::Ribassato => a.y[1] - r * 0.32 * k * k,
    }
}

fn segmenti(a: &Apertura) -> usize {
    match a.arco {
        Arco::No => 1,
        Arco::Tondo if a.larga() > 2.0 => 14,
        Arco::Tondo => 8,
        Arco::Ribassato => 6,
    }
}

/// Dove è sporco e dove è chiuso un punto del muro.
struct Usura<'a> {
    l: &'a Lato,
    cima: f32,
    sotto_tetto: bool,
    interno: bool,
}

impl Usura<'_> {
    fn sporco(&self, s: f32, y: f32) -> f32 {
        if self.interno {
            return 0.15;
        }
        let terra = (1.0 - (y - self.l.terra(s)) / 1.6).clamp(0.0, 1.0);
        let gronda = if self.sotto_tetto {
            0.0
        } else {
            (1.0 - (self.cima - y) / 0.8).clamp(0.0, 1.0) * 0.55
        };
        (terra * 0.85).max(gronda)
    }
    fn ao(&self, s: f32, y: f32) -> f32 {
        if self.interno {
            return 0.42;
        }
        let terra = ((y - self.l.terra(s)) / 1.4).clamp(0.0, 1.0);
        let gronda = if self.sotto_tetto {
            ((self.cima - y) / 0.9).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (0.62 + 0.38 * terra) * (0.66 + 0.34 * gronda)
    }
}

pub struct Muratore<'a> {
    pub st: &'a Stile,
    pub liv: Livello,
    pub muri: &'a mut Guscio,
    pub vetri: &'a mut Guscio,
    pub neve: &'a mut Guscio,
}

impl Muratore<'_> {
    /// La parete intera con i suoi fori. `muro` cambia sotto la quota `terra`.
    pub fn parete(&mut self, f: &Facciata, l: &Lato, t: &Telaio, sotto_tetto: bool) {
        let usura = Usura {
            l,
            cima: f.cima,
            sotto_tetto,
            interno: f.indietro > 0.0,
        };
        let vicino = self.liv == Livello::Vicino;
        // un fronte lungo cambia tinta a pezzi
        let mut pezzi: Vec<([f32; 3], [f32; 3])> = Vec::new();
        for t in &f.tratti {
            let mut da = t[0];
            for (fine, m) in &f.sezioni {
                if *fine > da + 0.01 && da < t[1] - 0.01 {
                    let a = fine.min(t[1]);
                    pezzi.push(([da, a, t[2]], *m));
                    da = a;
                }
            }
            if f.sezioni.is_empty() {
                pezzi.push((*t, [1.0; 3]));
            }
        }
        for (tratto, mult) in &pezzi {
            let [s0, s1, giu] = *tratto;
            // quote delle fasce, dal basso
            let mut q: Vec<f32> = vec![giu];
            q.extend(
                f.fasce
                    .iter()
                    .copied()
                    .filter(|y| *y > giu + 0.25 && *y < f.cima - 0.25),
            );
            q.push(f.cima);
            q.dedup_by(|a, b| (*a - *b).abs() < 0.05);
            for (n, k) in q.windows(2).enumerate() {
                let (y0, y1) = (k[0], k[1]);
                let mut fori: Vec<&Apertura> = f
                    .aperture
                    .iter()
                    .filter(|a| {
                        a.mezzo() > s0 && a.mezzo() < s1 && a.y[1] > y0 + 0.02 && a.y[0] < y1 - 0.02
                    })
                    .filter(|a| {
                        vicino || a.tipo == Tipo::Loggia || a.tipo == Tipo::Vuoto && a.larga() > 1.5
                    })
                    .collect();
                fori.sort_by(|a, b| a.s[0].total_cmp(&b.s[0]));
                let primo = n == 0 && f.indietro == 0.0;
                let vern = match &self.st.terra {
                    Some(v)
                        if primo
                            || f.indietro > 0.0
                                && f.aperture.iter().any(|a| a.tipo == Tipo::Vetrina) =>
                    {
                        *v
                    }
                    _ => {
                        let v = match &self.st.attico {
                            Some(v) if n + 2 == q.len() && n > 1 => *v,
                            _ => self.st.muro,
                        };
                        v.tinta(std::array::from_fn(|i| v.tinta[i] * mult[i]))
                    }
                };
                // l'arco del portico ha l'intonaco del palazzo
                self.fascia(t, [s0, s1], [y0, y1], &fori, &vern, &usura);
            }
        }
    }

    fn fascia(
        &mut self,
        t: &Telaio,
        s: [f32; 2],
        y: [f32; 2],
        fori: &[&Apertura],
        v: &Vernice,
        u: &Usura,
    ) {
        let g = &mut *self.muri;
        let mut tessera = |s0: f32, s1: f32, y0: f32, y1: f32, colatura: [f32; 2]| {
            if s1 - s0 < 2e-3 || y1 - y0 < 2e-3 {
                return;
            }
            let p = [[s0, y0], [s1, y0], [s1, y1], [s0, y1]];
            let sp = p.map(|q| u.sporco(q[0], q[1]));
            g.quattro(
                p.map(|q| t.p(q[0], q[1], 0.0)),
                p.map(|q| Vec2::new(q[0], -q[1])),
                v,
                [
                    sp[0].max(colatura[0]),
                    sp[1].max(colatura[0]),
                    sp[2].max(colatura[1]),
                    sp[3].max(colatura[1]),
                ],
                p.map(|q| u.ao(q[0], q[1])),
            );
        };
        if fori.is_empty() {
            // un muro alto e cieco si divide: vicino a terra lo sporco sfuma
            let terra = u.l.terra((s[0] + s[1]) / 2.0) + 1.6;
            if terra > y[0] + 0.3 && terra < y[1] - 0.3 {
                tessera(s[0], s[1], y[0], terra, [0.0; 2]);
                tessera(s[0], s[1], terra, y[1], [0.0; 2]);
            } else {
                tessera(s[0], s[1], y[0], y[1], [0.0; 2]);
            }
            return;
        }
        let bassi = fori
            .iter()
            .map(|a| a.y[0].max(y[0]))
            .fold(f32::MAX, f32::min);
        let mut x = s[0];
        for a in fori {
            let (a0, a1) = (a.y[0].max(y[0]), a.y[1].min(y[1]));
            // il maschio tra due finestre, diviso all'altezza del davanzale per sfumare lo sporco
            if bassi > y[0] + 0.05 {
                tessera(x, a.s[0], y[0], bassi, [0.0; 2]);
            }
            tessera(x, a.s[0], bassi, y[1], [0.0; 2]);
            // sotto il davanzale cola l'acqua
            tessera(
                a.s[0],
                a.s[1],
                y[0],
                a0,
                [0.0, if a.davanzale { 0.62 } else { 0.0 }],
            );
            tessera(a.s[0], a.s[1], a1, y[1], [0.0; 2]);
            x = a.s[1];
        }
        if bassi > y[0] + 0.05 {
            tessera(x, s[1], y[0], bassi, [0.0; 2]);
        }
        tessera(x, s[1], bassi, y[1], [0.0; 2]);
        // i pennacchi sopra gli archi
        for a in fori.iter().filter(|a| a.arco != Arco::No) {
            let m = a.mezzo();
            let r = a.larga() / 2.0;
            let n = segmenti(a);
            for lato in [-1.0f32, 1.0] {
                let ao = u.ao(m, a.y[1]);
                let sp = u.sporco(m, a.y[1]);
                for k in 0..n / 2 {
                    let (k0, k1) = (k as f32 / (n / 2) as f32, (k + 1) as f32 / (n / 2) as f32);
                    // punti fitti verso l'imposta, dove l'arco è più ripido
                    let (e0, e1) = (
                        (k0 * std::f32::consts::FRAC_PI_2).sin(),
                        (k1 * std::f32::consts::FRAC_PI_2).sin(),
                    );
                    let p = |e: f32, y: f32| {
                        (
                            t.p(m + lato * e * r, y, 0.0),
                            Vec2::new(m + lato * e * r, -y),
                        )
                    };
                    let q = [
                        p(e0, curva(a, e0)),
                        p(e1, curva(a, e1)),
                        p(e1, a.y[1]),
                        p(e0, a.y[1]),
                    ];
                    let q = if lato > 0.0 {
                        q
                    } else {
                        [q[1], q[0], q[3], q[2]]
                    };
                    g.quattro(q.map(|v| v.0), q.map(|v| v.1), v, [sp; 4], [ao; 4]);
                }
            }
        }
    }

    /// Tutto quello che riempie un'apertura.
    pub fn apertura(&mut self, a: &Apertura, l: &Lato, t: &Telaio, muro: &Vernice, c: &mut Caso) {
        let vicino = self.liv == Livello::Vicino;
        if let Some(v) = &self.st.pannelli
            && a.pannello
        {
            // dal davanzale alla finestra di sotto, senza finire nel terreno
            let y0 = (a.pavimento - 0.3).max(l.terra(a.mezzo()) + 0.35);
            t.piano(
                self.muri,
                a.s,
                [y0, a.y[0] - 0.01],
                0.012,
                v,
                [0.1, 0.35],
                [0.95; 2],
            );
        }
        if a.tipo == Tipo::Loggia {
            return self.loggia(a, t, muro);
        }
        let spess = if a.cornice > 0.0 {
            self.st.cornici.map_or(0.04, |c| c.1)
        } else {
            0.0
        };
        if vicino {
            self.spallette(a, t, muro, if a.cornice > 0.0 { spess } else { 0.0 });
            if a.cornice > 0.0 {
                self.cornice(a, t, spess);
            }
            if a.davanzale {
                let e = if a.cornice > 0.0 {
                    a.cornice + 0.03
                } else {
                    0.07
                };
                let v = if self.st.famiglia == Famiglia::Rustico {
                    Vernice::nuova(Strato::Piode)
                } else {
                    self.pietra()
                };
                t.blocco(
                    self.muri,
                    [a.s[0] - e, a.s[1] + e],
                    [a.y[0] - 0.09, a.y[0] - 0.005],
                    [-0.02, 0.1 + spess],
                    &v,
                    SENZA_DIETRO,
                    0.95,
                );
            }
            if a.davanzale && a.scuro != Scuro::Chiuso {
                let e = if a.cornice > 0.0 { a.cornice } else { 0.05 };
                t.neve(
                    self.neve,
                    [a.s[0] - e, a.s[1] + e],
                    a.y[0] - 0.005,
                    [-0.02, 0.13 + spess],
                    0.2,
                );
            }
        } else if a.davanzale {
            t.neve(
                self.neve,
                [a.s[0] - 0.07, a.s[1] + 0.07],
                a.y[0],
                [0.0, 0.14],
                0.2,
            );
        }
        if !vicino && a.davanzale && a.cornice <= 0.0 {
            t.piano(
                self.muri,
                [a.s[0] - 0.07, a.s[1] + 0.07],
                [a.y[0] - 0.1, a.y[0]],
                0.035,
                &self.pietra(),
                [0.2; 2],
                [0.9; 2],
            );
        }
        if !vicino && a.cornice > 0.0 {
            // cornice piatta: una lastra appena davanti al muro, il vetro le sta sopra
            t.piano(
                self.muri,
                [a.s[0] - a.cornice, a.s[1] + a.cornice],
                [
                    a.y[0] - if a.davanzale { 0.1 } else { 0.0 },
                    a.y[1] + a.cornice,
                ],
                0.02,
                &self.st.rilievi,
                [0.0; 2],
                [0.95; 2],
            );
        }
        let fondo = if vicino { -a.fondo } else { 0.035 };
        match a.tipo {
            Tipo::Vuoto => {
                if !vicino && a.larga() < 1.5 {
                    t.piano(
                        self.muri,
                        a.s,
                        a.y,
                        0.03,
                        &Vernice::nuova(Strato::Cemento).per(0.05),
                        [0.0; 2],
                        [0.2; 2],
                    );
                }
                if vicino && a.seme == 1 {
                    self.campana(a, t);
                }
            }
            Tipo::Cieca => {
                let v = if a.larga() < 0.4 {
                    Vernice::nuova(Strato::Cemento).per(0.06)
                } else {
                    muro.per(0.85)
                };
                t.piano(self.muri, a.s, a.y, fondo, &v, [0.0; 2], [0.5; 2]);
            }
            Tipo::Portone | Tipo::Garage => self.porta(a, t, fondo),
            _ => self.vetro(a, t, fondo),
        }
        self.scuri(a, t, l, spess, c);
        if a.fiori && vicino {
            self.fioriera(a, t, c);
        }
    }

    /// Rientranza con la porta-finestra in fondo e la ringhiera sul filo del muro.
    fn loggia(&mut self, a: &Apertura, t: &Telaio, muro: &Vernice) {
        self.spallette(a, t, muro, 0.0);
        t.piano(
            self.muri,
            a.s,
            a.y,
            -a.fondo,
            &muro.modo(Modo::Semplice),
            [0.1; 2],
            [0.55, 0.42],
        );
        let vetro = Apertura {
            s: [a.s[0] + 0.3, a.s[1] - 0.3],
            y: [a.y[0] + 0.04, (a.y[0] + 2.25).min(a.y[1] - 0.05)],
            tipo: Tipo::PortaFinestra,
            ..*a
        };
        self.vetro(
            &Apertura {
                arco: Arco::No,
                ..vetro
            },
            t,
            0.02 - a.fondo,
        );
        let ferro = Vernice::nuova(Strato::Metallo).colore(lineare(
            [0x3a3f42, 0x6a6e72, 0x2c3a33][self.st.muro.seme as usize % 3],
        ));
        let vicino = self.liv == Livello::Vicino;
        if self.st.muro.seme.is_multiple_of(2) {
            t.blocco(
                self.muri,
                a.s,
                [a.y[0], a.y[0] + 0.95],
                [-0.1, 0.0],
                &self.st.rilievi,
                0b1_0011,
                0.95,
            );
        } else {
            ringhiera(self.muri, t, a.s, -0.04, a.y[0], 1.0, &ferro, false, vicino);
        }
    }

    fn pietra(&self) -> Vernice {
        match self.st.famiglia {
            Famiglia::Condominio | Famiglia::Uffici | Famiglia::Villa => {
                Vernice::nuova(Strato::Cemento).esa(0xb9b6ae)
            }
            _ => Vernice::nuova(Strato::Cemento).esa(0xa7a398),
        }
    }

    fn spallette(&mut self, a: &Apertura, t: &Telaio, muro: &Vernice, davanti: f32) {
        let d = -a.fondo;
        let v = if a.cornice > 0.0 {
            self.st.rilievi
        } else {
            muro.modo(Modo::Semplice)
        };
        let g = &mut *self.muri;
        let ao = [0.85, 0.5];
        let mut faccia = |p: [Vec3; 4], uv: [Vec2; 4]| {
            g.quattro(p, uv, &v, [0.05; 4], [ao[0], ao[0], ao[1], ao[1]])
        };
        let sali = [curva(a, 1.0); 2];
        // sinistra (guarda a destra) e destra
        for (s, y1, dritta) in [(a.s[0], sali[0], true), (a.s[1], sali[1], false)] {
            let q = [
                t.p(s, a.y[0], davanti),
                t.p(s, y1, davanti),
                t.p(s, y1, d),
                t.p(s, a.y[0], d),
            ];
            let uv = [
                Vec2::new(0.0, -a.y[0]),
                Vec2::new(0.0, -y1),
                Vec2::new(a.fondo, -y1),
                Vec2::new(a.fondo, -a.y[0]),
            ];
            if dritta {
                faccia([q[1], q[0], q[3], q[2]], [uv[1], uv[0], uv[3], uv[2]]);
            } else {
                faccia(q, uv);
            }
        }
        // davanzale interno o soglia
        faccia(
            [
                t.p(a.s[0], a.y[0], davanti),
                t.p(a.s[1], a.y[0], davanti),
                t.p(a.s[1], a.y[0], d),
                t.p(a.s[0], a.y[0], d),
            ],
            [
                Vec2::new(a.s[0], 0.0),
                Vec2::new(a.s[1], 0.0),
                Vec2::new(a.s[1], a.fondo),
                Vec2::new(a.s[0], a.fondo),
            ],
        );
        // architrave o intradosso dell'arco
        let n = segmenti(a);
        let m = a.mezzo();
        let r = a.larga() / 2.0;
        let e = |k: usize| {
            if n == 1 {
                return [-1.0, 1.0][k];
            }
            -(std::f32::consts::PI * k as f32 / n as f32).cos()
        };
        for k in 0..n {
            let (x0, x1) = (e(k), e(k + 1));
            let (y0, y1) = (curva(a, x0.abs()), curva(a, x1.abs()));
            faccia(
                [
                    t.p(m + x1 * r, y1, davanti),
                    t.p(m + x0 * r, y0, davanti),
                    t.p(m + x0 * r, y0, d),
                    t.p(m + x1 * r, y1, d),
                ],
                [
                    Vec2::new(x1 * r, 0.0),
                    Vec2::new(x0 * r, 0.0),
                    Vec2::new(x0 * r, a.fondo),
                    Vec2::new(x1 * r, a.fondo),
                ],
            );
        }
    }

    fn cornice(&mut self, a: &Apertura, t: &Telaio, sp: f32) {
        let v = self.st.rilievi;
        let w = a.cornice;
        let y1 = curva(a, 1.0);
        let g = &mut *self.muri;
        // montanti: fronte e fianco esterno
        for (s0, s1, facce) in [(a.s[0] - w, a.s[0], 0b1001u8), (a.s[1], a.s[1] + w, 0b0101)] {
            t.blocco(g, [s0, s1], [a.y[0], y1], [0.0, sp], &v, facce, 0.97);
        }
        if a.arco == Arco::No {
            t.blocco(
                g,
                [a.s[0] - w, a.s[1] + w],
                [y1, y1 + w],
                [0.0, sp],
                &v,
                0b1_1101,
                0.97,
            );
            if a.timpano || a.cimasa {
                // la cimasa
                let y = y1 + w;
                let e = w + 0.1;
                if a.timpano {
                    let (sx, dx) = (a.s[0] - e, a.s[1] + e);
                    t.blocco(
                        g,
                        [sx, dx],
                        [y, y + 0.08],
                        [0.0, 0.16],
                        &v,
                        SENZA_DIETRO,
                        0.95,
                    );
                    let alto = (dx - sx) * 0.2;
                    let m = a.mezzo();
                    let (p, q, r) = (
                        t.p(sx, y + 0.08, 0.1),
                        t.p(dx, y + 0.08, 0.1),
                        t.p(m, y + 0.08 + alto, 0.1),
                    );
                    g.tre([p, q, r], [Vec2::ZERO, Vec2::X, Vec2::Y], &v, 0.0, 0.9);
                    for (da, a2) in [
                        ((sx - 0.02, 0.08), (m, 0.08 + alto)),
                        ((m, 0.08 + alto), (dx + 0.02, 0.08)),
                    ] {
                        let k = |p: (f32, f32), d: f32, su: f32| t.p(p.0, y + p.1 + su, d);
                        g.quadro(
                            [
                                k(da, 0.17, 0.0),
                                k(a2, 0.17, 0.0),
                                k(a2, 0.17, 0.07),
                                k(da, 0.17, 0.07),
                            ],
                            &v,
                            0.95,
                        );
                        g.quadro(
                            [
                                k(da, 0.17, 0.07),
                                k(a2, 0.17, 0.07),
                                k(a2, 0.0, 0.07),
                                k(da, 0.0, 0.07),
                            ],
                            &v,
                            1.0,
                        );
                    }
                } else {
                    t.blocco(
                        g,
                        [a.s[0] - e, a.s[1] + e],
                        [y, y + 0.09],
                        [0.0, 0.14],
                        &v,
                        SENZA_DIETRO,
                        0.95,
                    );
                }
            }
            return;
        }
        // ghiera dell'arco
        let n = segmenti(a);
        let m = a.mezzo();
        let r = a.larga() / 2.0;
        let e = |k: usize| std::f32::consts::PI * k as f32 / n as f32;
        for k in 0..n {
            let p = |g: f32, fuori: f32| {
                let x = -g.cos();
                let y = curva(a, x.abs());
                // la direzione verso fuori: dal centro dell'arco
                let dir = Vec2::new(x * r, y - (a.y[1] - r).max(a.y[0])).normalize_or(Vec2::Y);
                (m + x * r + dir.x * fuori, y + dir.y * fuori)
            };
            let (i0, i1, o0, o1) = (p(e(k), 0.0), p(e(k + 1), 0.0), p(e(k), w), p(e(k + 1), w));
            let q = |z: (f32, f32), d: f32| t.p(z.0, z.1, d);
            g.quadro([q(i0, sp), q(i1, sp), q(o1, sp), q(o0, sp)], &v, 0.97);
            g.quadro([q(o0, sp), q(o1, sp), q(o1, 0.0), q(o0, 0.0)], &v, 0.97);
        }
    }

    fn porta(&mut self, a: &Apertura, t: &Telaio, fondo: f32) {
        let k = |v: f32| (v / 0.02).clamp(0.0, 255.0) as u8;
        let garage = a.tipo == Tipo::Garage;
        let v = Vernice::nuova(if garage {
            Strato::LegnoVerniciato
        } else {
            Strato::Legno
        })
        .colore(self.st.porta)
        .modo(if garage { Modo::Doghe } else { Modo::Porta })
        .seme(a.seme)
        .extra([k(a.larga()), k(a.y[1] - a.y[0]), 0, 0]);
        let h = a.y[1] - a.y[0];
        self.muri.quattro(
            [
                t.p(a.s[0], a.y[0], fondo),
                t.p(a.s[1], a.y[0], fondo),
                t.p(a.s[1], a.y[1], fondo),
                t.p(a.s[0], a.y[1], fondo),
            ],
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(a.larga(), 0.0),
                Vec2::new(a.larga(), h),
                Vec2::new(0.0, h),
            ],
            &v,
            [0.4, 0.4, 0.0, 0.0],
            [0.75, 0.75, 0.85, 0.85],
        );
        if garage && self.liv == Livello::Vicino {
            return;
        }
        if self.liv == Livello::Vicino {
            // soglia di pietra
            t.blocco(
                self.muri,
                [a.s[0] - 0.12, a.s[1] + 0.12],
                [a.y[0] - 0.16, a.y[0] - 0.005],
                [fondo, 0.12],
                &self.pietra(),
                SENZA_DIETRO,
                0.8,
            );
        }
    }

    /// Il vetro con la sua stanza: i conti li fa `vetro.wesl`.
    fn vetro(&mut self, a: &Apertura, t: &Telaio, fondo: f32) {
        let q = |v: f32, passo: f32| (v / passo).round().clamp(0.0, 255.0) as u8;
        let tenda = match a.scuro {
            Scuro::Tapparella(k) => otto(k),
            // per le vetrine lo stesso posto dice che cosa si vende
            _ => a.negozio.map_or(0, |n| MERCE[n as usize % MERCE.len()]),
        };
        let dati = [a.tipo as u8, tenda, q(a.stanza[0], 0.05), a.seme];
        let extra = [
            q(a.larga(), 0.05),
            q(a.y[1] - a.y[0], 0.02),
            q(a.stanza[1], 0.05),
            q(a.y[0] - a.pavimento, 0.01),
        ];
        let [r, g, b] = self.st.telaio.map(|v| otto(v.sqrt()));
        // `a` dice allo shader se l'ombra della spalletta c'è già (vicino) o va dipinta
        let col = [
            r,
            g,
            b,
            if self.liv == Livello::Vicino {
                255
            } else {
                128
            },
        ];
        self.vetri.vetro(
            [
                t.p(a.s[0], a.y[0], fondo),
                t.p(a.s[1], a.y[0], fondo),
                t.p(a.s[1], a.y[1], fondo),
                t.p(a.s[0], a.y[1], fondo),
            ],
            [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
            dati,
            extra,
            col,
        );
    }

    fn scuri(&mut self, a: &Apertura, t: &Telaio, l: &Lato, sp: f32, c: &mut Caso) {
        if self.st.oscuri == Oscuri::Nessuno
            || !a.tipo.di_vetro()
            || a.scuro == Scuro::No
            || matches!(a.scuro, Scuro::Tapparella(_))
        {
            return;
        }
        let w = a.larga() / 2.0;
        let h = a.y[1] - a.y[0];
        let k = |v: f32| (v / 0.02).clamp(0.0, 255.0) as u8;
        let v = Vernice::nuova(Strato::LegnoVerniciato)
            .colore(a.tinta_scuri.unwrap_or(self.st.colore_oscuri))
            // ogni paio ha preso il suo sole; qualcuno è stato ridipinto
            .per(match a.seme % 13 {
                0 => 1.35,
                k => 0.84 + 0.028 * k as f32,
            })
            .modo(Modo::Persiana)
            .seme(a.seme)
            .extra([k(w), k(h), 0, 0]);
        let gradi = |sinistra: bool, c: &mut Caso| match a.scuro {
            Scuro::Aperto => 180.0,
            Scuro::Chiuso => 0.0,
            Scuro::Accostato(g) => {
                (g + if sinistra { 0.0 } else { c.tra(-8.0, 8.0) }).clamp(0.0, 170.0)
            }
            Scuro::Mezzo if sinistra => 180.0,
            _ => 0.0,
        };
        for sinistra in [true, false] {
            // un'anta persa, ogni tanto
            if self.st.eta > 0.45 && a.seme % 61 == 7 && sinistra {
                continue;
            }
            let mut g: f32 = gradi(sinistra, c);
            let (cardine, segno) = if sinistra {
                (a.s[0], 1.0)
            } else {
                (a.s[1], -1.0)
            };
            // aperta: ci vuole posto sul muro
            if g > 170.0
                && (sinistra && cardine - w < 0.05 || !sinistra && cardine + w > l.l - 0.05)
            {
                g = 0.0;
            }
            if self.liv != Livello::Vicino {
                let (s0, d) = if g > 90.0 {
                    (cardine - segno * w, 0.045)
                } else {
                    (cardine + segno * w, 0.05)
                };
                let s = [s0.min(cardine), s0.max(cardine)];
                self.anta_piatta(t, s, a.y, d, &v);
                continue;
            }
            let r = g.to_radians();
            // chiusa: dentro la spalletta; aperta: contro il muro
            let davanti = if g < 5.0 { -0.05 } else { 0.03 + sp };
            let dir = t.u * (segno * r.cos()) + t.n * r.sin();
            let nn = t.u * (-segno * r.sin()) + t.n * r.cos();
            let nn = if g > 90.0 { -nn } else { nn };
            let da = t.p(cardine, 0.0, davanti + if g > 5.0 { 0.01 } else { 0.0 });
            let spes = 0.022;
            let mezzo = da + dir * (w / 2.0) + Vec3::Y * ((a.y[0] + a.y[1]) / 2.0) + nn * spes;
            // fronte con le stecche, più i quattro bordi e il retro
            let (e, f) = (dir * (w / 2.0), Vec3::Y * (h / 2.0));
            let dritta = e.cross(f).dot(nn) > 0.0;
            let e = if dritta { e } else { -e };
            // un cardine rotto: l'anta pende
            let (e, f) = if self.st.eta > 0.45 && a.seme % 53 == 11 && !sinistra {
                (e + f * 0.05, f - e * 0.05 * (h / w).powi(2))
            } else {
                (e, f)
            };
            let uv = [
                Vec2::ZERO,
                Vec2::new(w, 0.0),
                Vec2::new(w, h),
                Vec2::new(0.0, h),
            ];
            let q = [mezzo - e - f, mezzo + e - f, mezzo + e + f, mezzo - e + f];
            self.muri.quattro(
                q.map(|p| p + nn * spes),
                uv,
                &v,
                [0.15, 0.15, 0.0, 0.0],
                [0.9; 4],
            );
            if (5.0..175.0).contains(&g) {
                self.muri.quattro(
                    [q[1], q[0], q[3], q[2]].map(|p| p - nn * spes),
                    uv,
                    &v,
                    [0.15, 0.15, 0.0, 0.0],
                    [0.6; 4],
                );
            }
            if g > 170.0 {
                let s = [
                    cardine.min(cardine - segno * w),
                    cardine.max(cardine - segno * w),
                ];
                t.neve(self.neve, s, a.y[1] - 0.01, [0.0, 0.1 + sp], 0.1);
            }
            if g > 5.0 {
                let bordo = v.modo(Modo::Semplice);
                self.muri
                    .scatola(mezzo, e, f, nn * spes, &bordo, 0b01_1100, 0.8);
            }
        }
    }

    fn anta_piatta(&mut self, t: &Telaio, s: [f32; 2], y: [f32; 2], d: f32, v: &Vernice) {
        let (w, h) = (s[1] - s[0], y[1] - y[0]);
        self.muri.quattro(
            [
                t.p(s[0], y[0], d),
                t.p(s[1], y[0], d),
                t.p(s[1], y[1], d),
                t.p(s[0], y[1], d),
            ],
            [
                Vec2::ZERO,
                Vec2::new(w, 0.0),
                Vec2::new(w, h),
                Vec2::new(0.0, h),
            ],
            v,
            [0.1; 4],
            [0.9; 4],
        );
    }

    fn fioriera(&mut self, a: &Apertura, t: &Telaio, c: &mut Caso) {
        let y = a.y[0];
        let cotto = Vernice::nuova(Strato::Coppi).esa(0x8e4e36);
        t.blocco(
            self.muri,
            [a.s[0] + 0.08, a.s[1] - 0.08],
            [y, y + 0.15],
            [-0.02, 0.15],
            &cotto,
            SENZA_DIETRO,
            0.9,
        );
        let colore = *c.scegli(&[0xb8283a, 0xc8465e, 0xb03050, 0xd8d0d4]);
        let n = (a.larga() / 0.2) as usize;
        for k in 0..n {
            let s = a.s[0] + 0.14 + (a.larga() - 0.28) * k as f32 / (n.max(2) - 1) as f32;
            let r = c.tra(0.09, 0.14);
            let giu = c.tra(-0.06, 0.08);
            let v =
                Vernice::nuova(Strato::Muschio).esa(if c.capita(0.5) { 0x42602c } else { colore });
            let p = t.p(s, y + 0.17 + giu, 0.08 + c.tra(-0.03, 0.06));
            let g = c.tra(0.0, 1.5);
            let (e, f) = (t.u * g.cos() + t.n * g.sin(), t.n * g.cos() - t.u * g.sin());
            self.muri.scatola(
                p,
                e * r,
                Vec3::Y * (r * 0.8),
                -f * r,
                &v,
                if (e.cross(Vec3::Y)).dot(-f) > 0.0 {
                    0b01_1101
                } else {
                    0
                },
                0.9,
            );
        }
    }

    fn campana(&mut self, a: &Apertura, t: &Telaio) {
        let v = Vernice::nuova(Strato::Metallo).esa(0x6b5a34);
        let y = curva(a, 0.0) - 0.45;
        let c = t.p(a.mezzo(), y, -0.6);
        let r = a.larga() * 0.3;
        self.muri.tubo(c - Vec3::Y * r * 1.5, c, r, 10, &v, 0.6);
        self.muri
            .tubo(c, c + Vec3::Y * r * 0.5, r * 0.45, 8, &v, 0.6);
    }

    pub fn balcone(&mut self, b: &Balcone, t: &Telaio) {
        let vicino = self.liv == Livello::Vicino;
        let g = &mut *self.muri;
        let spesso = if b.tipo == Parapetto::Legno {
            0.09
        } else if b.mensole {
            0.12
        } else {
            0.18
        };
        let soletta = match b.tipo {
            Parapetto::Legno => Vernice::nuova(Strato::Legno).per(0.8),
            _ if b.mensole => Vernice::nuova(Strato::Cemento).esa(0xb3afa4),
            _ => self.st.rilievi,
        };
        let d = b.profondo;
        t.blocco(
            g,
            b.s,
            [b.y - spesso, b.y],
            [0.0, d],
            &soletta,
            SENZA_DIETRO,
            0.9,
        );
        if b.mensole && vicino {
            for s in [b.s[0] + 0.18, b.s[1] - 0.18] {
                let q = [
                    t.p(s, b.y - spesso, 0.0),
                    t.p(s, b.y - spesso - 0.32, 0.0),
                    t.p(s, b.y - spesso, d * 0.8),
                ];
                let e = t.u * 0.05;
                let z = [Vec2::ZERO; 3];
                g.tre([q[0] + e, q[1] + e, q[2] + e], z, &soletta, 0.0, 0.7);
                g.tre([q[0] - e, q[2] - e, q[1] - e], z, &soletta, 0.0, 0.7);
                g.quadro([q[1] - e, q[1] + e, q[2] + e, q[2] - e], &soletta, 0.6);
            }
        }
        // sul bordo della soletta e sul corrimano
        t.neve(self.neve, b.s, b.y, [d - 0.3, d + 0.03], 0.26);
        let corrimano = if b.tipo == Parapetto::Pieno {
            [d - 0.13, d + 0.04]
        } else {
            [d - 0.09, d + 0.015]
        };
        t.neve(self.neve, b.s, b.y + 1.0, corrimano, 0.13);
        let alto = 1.0;
        let (s0, s1) = (b.s[0] + 0.03, b.s[1] - 0.03);
        let dd = d - 0.04;
        match b.tipo {
            Parapetto::Pieno => {
                let v = if b.seme.is_multiple_of(3) {
                    self.st.rilievi
                } else {
                    self.st.muro.per(0.95)
                };
                t.blocco(
                    g,
                    [b.s[0], b.s[1]],
                    [b.y - 0.02, b.y + alto],
                    [d - 0.1, d],
                    &v,
                    TUTTE,
                    0.95,
                );
                for (a, z) in [(b.s[0], b.s[0] + 0.1), (b.s[1] - 0.1, b.s[1])] {
                    t.blocco(
                        g,
                        [a, z],
                        [b.y - 0.02, b.y + alto],
                        [0.0, d - 0.1],
                        &v,
                        0b01_1100,
                        0.9,
                    );
                }
                if vicino {
                    let f = Vernice::nuova(Strato::Metallo).esa(0x6a6e72);
                    t.blocco(
                        g,
                        [b.s[0] - 0.01, b.s[1] + 0.01],
                        [b.y + alto, b.y + alto + 0.03],
                        [d - 0.12, d + 0.02],
                        &f,
                        TUTTE,
                        1.0,
                    );
                }
            }
            _ => {
                let legno = b.tipo == Parapetto::Legno;
                let v = if legno {
                    Vernice::nuova(Strato::Legno).per(0.75)
                } else {
                    Vernice::nuova(Strato::Metallo).colore(lineare(
                        [0x23282b, 0x2c3a33, 0x4a4d50, 0x2a2622][b.seme as usize % 4],
                    ))
                };
                ringhiera(g, t, [s0, s1], dd, b.y, alto, &v, legno, vicino);
            }
        }
        if b.tenda {
            let righe = [0xc9a24a, 0x4d7358, 0xb8b0a0, 0x9a4a3a, 0x7a8a96][b.seme as usize % 5];
            tenda(
                g,
                t,
                b.s,
                b.y + 2.35,
                1.25,
                0.55,
                righe,
                !b.seme.is_multiple_of(3),
                vicino,
            );
        }
    }
}

/// Ringhiera su tre lati; da lontano pannelli radi.
fn ringhiera(
    g: &mut Guscio,
    t: &Telaio,
    s: [f32; 2],
    d: f32,
    y: f32,
    alto: f32,
    v: &Vernice,
    legno: bool,
    vicino: bool,
) {
    let r = if legno { 0.045 } else { 0.018 };
    let mut tratto = |a: Vec3, b: Vec3, n: Vec3| {
        let l = a.distance(b);
        if l < 0.08 {
            return;
        }
        let u = (b - a) / l;
        if !vicino {
            let rada = v
                .modo(Modo::Rada)
                .extra([if legno { 170 } else { 90 }, 0, 0, 0]);
            let q = [
                a + Vec3::Y * 0.06,
                b + Vec3::Y * 0.06,
                b + Vec3::Y * alto,
                a + Vec3::Y * alto,
            ];
            g.quadro(q, &rada, 0.9);
            g.quadro([q[1], q[0], q[3], q[2]], &rada, 0.9);
            return;
        }
        for (h, m) in [(alto, r * 1.2), (0.09, r * 0.8)] {
            let da = g.posizioni.len();
            g.scatola(
                (a + b) / 2.0 + Vec3::Y * h,
                u * (l / 2.0),
                Vec3::Y * m,
                n * (r * 1.2),
                v,
                0b11_0011,
                1.0,
            );
            g.sottile(da, a + Vec3::Y * h, u);
        }
        let n_sbarre = (l / if legno { 0.17 } else { 0.155 }).round().max(1.0) as usize;
        for k in 0..=n_sbarre {
            let p = a + u * (l * k as f32 / n_sbarre as f32);
            let w = if legno { 0.03 } else { 0.0075 };
            let mezzo = p + Vec3::Y * (alto / 2.0 + 0.04);
            // due facce a spigolo bastano per il ferro sottile; il legno ha anche il retro
            let (x, z) = (u * w, n * w);
            let c = [mezzo + x - z * 0.6, mezzo + z, mezzo - x - z * 0.6];
            let h = Vec3::Y * (alto / 2.0 - 0.04);
            let da = g.posizioni.len();
            for i in 0..if legno { 3 } else { 2 } {
                let (p, q) = (c[(i + 1) % 3], c[i]);
                g.quadro([p - h, q - h, q + h, p + h], v, 0.95);
            }
            g.sottile(da, mezzo, Vec3::Y);
        }
    };
    let p = |s: f32, d: f32| t.p(s, y, d);
    tratto(p(s[0], d), p(s[1], d), t.n);
    tratto(p(s[0], 0.0), p(s[0], d), -t.u);
    tratto(p(s[1], d), p(s[1], 0.0), t.u);
}

/// Tenda da sole tesa: telo, mantovana e fianchi.
pub fn tenda(
    g: &mut Guscio,
    t: &Telaio,
    s: [f32; 2],
    y: f32,
    fuori: f32,
    scende: f32,
    colore: u32,
    righe: bool,
    vicino: bool,
) {
    let v = Vernice::nuova(Strato::Tessuto).esa(colore).modo(if righe {
        Modo::Righe
    } else {
        Modo::Semplice
    });
    let (a, b) = (s[0] + 0.05, s[1] - 0.05);
    let q = [
        t.p(a, y - scende, fuori),
        t.p(b, y - scende, fuori),
        t.p(b, y, 0.03),
        t.p(a, y, 0.03),
    ];
    let l = b - a;
    let uv = [
        Vec2::new(0.0, 1.2),
        Vec2::new(l, 1.2),
        Vec2::new(l, 0.0),
        Vec2::ZERO,
    ];
    g.quattro(q, uv, &v, [0.2, 0.2, 0.05, 0.05], [1.0; 4]);
    g.quattro(
        // il rovescio sta due centimetri sotto: nello stesso posto le due facce si contenderebbero lo schermo
        [q[1], q[0], q[3], q[2]].map(|p| p - Vec3::Y * 0.02),
        [uv[1], uv[0], uv[3], uv[2]],
        &v.per(0.55),
        [0.0; 4],
        [0.6; 4],
    );
    let m = [q[0] - Vec3::Y * 0.2, q[1] - Vec3::Y * 0.2, q[1], q[0]];
    g.quattro(
        m,
        [
            Vec2::new(0.0, 0.2),
            Vec2::new(l, 0.2),
            Vec2::new(l, 0.0),
            Vec2::ZERO,
        ],
        &v,
        [0.1; 4],
        [1.0; 4],
    );
    if vicino {
        let ferro = Vernice::nuova(Strato::Metallo).esa(0x8a8d90);
        g.tubo(q[0], q[1], 0.02, 5, &ferro, 1.0);
        for x in [a + 0.04, b - 0.04] {
            g.tubo(
                t.p(x, y - scende * 0.9, 0.03),
                t.p(x, y - scende, fuori),
                0.012,
                4,
                &ferro,
                0.8,
            );
        }
    }
}
