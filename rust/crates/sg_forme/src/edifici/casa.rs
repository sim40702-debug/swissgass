//! Una casa intera: si progetta una volta (stile, piani, facciate, tetto) e si disegna al livello di dettaglio che serve.
//! Contorno e quote sono quelli della fisica: la moto urta il muro che si vede.

use super::facciata::{
    self, Facciata, Insegna, PORTICO_ALTO, PORTICO_PROFONDO, Piano, Regole, Tipo, campate_portico,
    vernice_lontana,
};
use super::guscio::{Guscio, Modo, SENZA_DIETRO, TUTTE, Telaio, Vernice};
use super::insegne;
use super::luoghi::Paese;
use super::monumenti::{self, Monumento};
use super::muri::{Muratore, tenda};
use super::pianta::{Dintorni, Lato, Pianta, Vicina};
use super::stile::{Famiglia, FormaTetto, Indizi, Stile};
use super::tetto::{self, Copertura, Livello, Tetto, Voluto};
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};
use sg_dati::formato::Edificio;

/// Una luce vera da accendere di notte.
#[derive(Clone, Copy, Debug)]
pub struct Luce {
    pub p: Vec3,
    /// Colore lineare.
    pub colore: [f32; 3],
    /// Lumen.
    pub forza: f32,
    pub raggio: f32,
    /// Verso della strada e larghezza della vetrina, per la luce che cade a terra.
    pub fuori: Vec2,
    pub larga: f32,
    /// Quanto più in fuori esce la luce rispetto alla lampada (gli archi di un portico).
    pub esce: f32,
}

/// Dove finisce una casa disegnata.
#[derive(Default)]
pub struct Uscita {
    pub muri: Guscio,
    pub vetri: Guscio,
    /// Neve su davanzali, balconi, cornicioni e falde: si disegna solo quando serve.
    pub neve: Guscio,
    pub luci: Vec<Luce>,
}

pub struct Casa {
    pub stile: Stile,
    pub pianta: Pianta,
    pub piani: Vec<Piano>,
    pub facciate: Vec<Facciata>,
    pub tetto: Option<Tetto>,
    pub cima: f32,
    pub ingresso: Option<usize>,
    id: u64,
    punta: f32,
    zona: u8,
    densita: f32,
    /// Angolo più alto di ogni lato di un rudere.
    genere: u8,
}

/// Tutto quello che serve sapere di una casa e del posto.
pub struct Sito<'a> {
    pub dati: &'a Edificio,
    /// Contorno in metri nel riferimento del gruppo.
    pub contorno: &'a [Vec2],
    pub altre: &'a [&'a Vicina],
    pub din: &'a Dintorni<'a>,
    pub paese: &'a Paese,
    pub densita: f32,
    pub zona: u8,
    pub monumento: Option<Monumento>,
}

/// Quali lati hanno il timpano.
fn timpani(p: &Pianta, st: &Stile, cima: f32, traverso: bool, id: u64) -> Vec<bool> {
    let n = p.lati.len();
    let mut v = vec![false; n];
    if st.tetto == FormaTetto::Padiglione && st.famiglia != Famiglia::Chiesa {
        // attaccata a un'altra casa: lì il tetto non scende
        for (i, l) in p.lati.iter().enumerate() {
            v[i] = l.attaccato(cima - 0.8) > 0.6
                && l.giro[0] > 0.5
                && l.giro[1] > 0.5
                && l.convesso == [true, true];
        }
    } else {
        let asse = if traverso {
            Vec2::new(-p.asse.y, p.asse.x)
        } else {
            p.asse
        };
        let quadra = p.mezzi.x / p.mezzi.y.max(0.1) < 1.12 && id.is_multiple_of(2) && !traverso;
        let asse = if quadra {
            Vec2::new(-asse.y, asse.x)
        } else {
            asse
        };
        for (i, l) in p.lati.iter().enumerate() {
            if l.convesso != [true, true] || l.giro[0] < 0.6 || l.giro[1] < 0.6 {
                continue;
            }
            let (a, b) = (p.lati[p.prima(i)].l, p.lati[p.dopo(i)].l);
            let testata = l.n.dot(asse).abs() > 0.8;
            // la testa di un'ala: corta, tra due lati più lunghi
            let ala = n > 4 && l.l < 11.0 && l.l < a.min(b) * 1.15;
            v[i] = testata && (n <= 5 || l.l < 13.0) || ala;
        }
    }
    // due timpani di fila non si possono fare, e almeno un lato deve avere la gronda
    for i in 0..n {
        if v[i] && v[(i + 1) % n] {
            let j = (i + 1) % n;
            if p.lati[i].l < p.lati[j].l {
                v[j] = false
            } else {
                v[i] = false
            }
        }
    }
    if v.iter().filter(|t| !**t).count() < 2 {
        v.fill(false);
    }
    v
}

impl Casa {
    pub fn progetta(s: &Sito) -> Option<Self> {
        let e = s.dati;
        if e.solo_urti {
            return None;
        }
        let pianta = Pianta::nuova(s.contorno, &e.portici, s.altre, s.din, e.base + 0.5)?;
        let mut cima = e.cima;
        let alta = cima - pianta.terra[1].min(cima - 1.0);
        let indizi = Indizi {
            area: pianta.area,
            alta,
            densita: s.densita,
            zona: s.zona,
            quota: e.base,
        };
        let mut stile = Stile::di(e, &indizi, s.paese);
        if let Some(m) = s.monumento {
            monumenti::vesti(&mut stile, m);
        }
        // un tetto a falde su un edificio enorme non si è mai visto
        if stile.tetto != FormaTetto::Piatto
            && !e.misurato
            && pianta.mezzi.y > 11.0
            && s.monumento.is_none()
            && stile.famiglia != Famiglia::Chiesa
        {
            stile.tetto = FormaTetto::Piatto;
        }
        let ingresso = facciata::ingresso(&pianta, &stile, cima);
        // il pavimento del piano terra: un gradino sopra il terreno davanti alla porta
        let portico = pianta
            .lati
            .iter()
            .filter_map(|l| l.portico)
            .fold(f32::MAX, f32::min);
        let c = &mut Caso::nuovo(e.id ^ 0x77);
        let terra = if portico < f32::MAX {
            stile.alto_terra = PORTICO_ALTO;
            portico
        } else {
            let davanti = ingresso.map_or(pianta.terra[1], |i| {
                let l = &pianta.lati[i];
                l.terra(l.l / 2.0)
            });
            let gradino = match stile.famiglia {
                Famiglia::Villa | Famiglia::Condominio => c.tra(0.15, 0.7),
                Famiglia::Garage | Famiglia::Capannone => 0.03,
                Famiglia::Rustico => 0.12,
                _ if stile.negozi => 0.06,
                _ => c.tra(0.12, 0.35),
            };
            davanti + gradino
        };
        if stile.famiglia == Famiglia::Rudere {
            cima = cima.max(terra + 0.8);
        }
        let mut piani = facciata::piani(&stile, terra, pianta.terra[0], cima);
        if portico < f32::MAX && piani.last().is_some_and(|p| p.numero > 0) {
            // sopra il portico i piani si dividono quello che resta
            let su: Vec<usize> = (0..piani.len()).filter(|i| piani[*i].numero > 0).collect();
            let y0 = portico + PORTICO_ALTO;
            let h = (cima - y0) / su.len() as f32;
            for p in &mut piani {
                if p.numero == 0 {
                    p.y[1] = y0;
                } else if p.numero > 0 {
                    p.y = [y0 + h * (p.numero - 1) as f32, y0 + h * p.numero as f32];
                }
            }
        }
        let regole = Regole {
            stile: &stile,
            pianta: &pianta,
            piani: &piani,
            cima,
            id: e.id,
            ingresso,
            monumento: s.monumento,
        };
        let mut facciate = Vec::new();
        for (i, l) in pianta.lati.iter().enumerate() {
            if l.l < 0.25 || l.portico.is_none() && l.nascosto(cima) {
                continue;
            }
            facciate.extend(regole.lato(i));
        }
        let falde = stile.tetto != FormaTetto::Piatto
            && !matches!(stile.famiglia, Famiglia::Rudere | Famiglia::Campanile)
            && e.punta <= 0.0;
        let tetto = falde.then(|| {
            Tetto::a_falde(
                &pianta,
                &Voluto {
                    timpani: timpani(&pianta, &stile, cima, e.colmo_traverso, e.id),
                    cima,
                    pendenza: stile.pendenza,
                    alzata: (e.misurato && e.alzata > 0.0).then_some(e.alzata),
                    massima: match stile.famiglia {
                        Famiglia::Chiesa => 7.0,
                        Famiglia::Rustico => 4.2,
                        _ => 4.8,
                    },
                    gronda: stile.gronda,
                    sporto: stile.sporto,
                },
            )
        });
        Some(Self {
            stile,
            pianta,
            piani,
            facciate,
            tetto,
            cima,
            ingresso,
            id: e.id,
            punta: e.punta,
            zona: s.zona,
            densita: s.densita,
            genere: e.genere,
        })
    }

    fn telaio(&self, f: &Facciata) -> Telaio {
        let l = &self.pianta.lati[f.lato];
        Telaio::nuovo(l.a - l.n * f.indietro, l.u, l.n)
    }

    pub fn disegna(&self, liv: Livello, s: &Sito, out: &mut Uscita) {
        if let Some(m) = s.monumento {
            monumenti::volumi(m, self, liv, out);
        }
        match self.stile.famiglia {
            Famiglia::Rudere => return self.rudere(liv, out),
            Famiglia::Campanile => self.punta(liv, out),
            _ => {}
        }
        if liv == Livello::Lontano {
            return self.lontano(out);
        }
        for f in &self.facciate {
            let l = &self.pianta.lati[f.lato];
            let t = self.telaio(f);
            let c = &mut Caso::nuovo(self.id ^ (f.lato as u64 * 131 + 5));
            // il muro in fondo al portico è illuminato dalle lanterne
            let mut interno = self.stile.clone();
            interno.muro = interno.muro.notte(80.0);
            interno.terra = interno.terra.map(|v| v.notte(80.0));
            interno.rilievi = interno.rilievi.notte(80.0);
            let mut m = Muratore {
                st: if f.indietro > 0.0 {
                    &interno
                } else {
                    &self.stile
                },
                liv,
                muri: &mut out.muri,
                vetri: &mut out.vetri,
                neve: &mut out.neve,
            };
            m.parete(f, l, &t, self.tetto.is_some());
            for a in &f.aperture {
                m.apertura(a, l, &t, &self.stile.muro, c);
            }
            for b in &f.balconi {
                m.balcone(b, &t);
            }
            for i in &f.insegne {
                self.insegna(i, f, &t, liv, out);
            }
            super::vita::vita(self, f, l, &t, liv, &mut out.muri);
            if f.indietro == 0.0 {
                self.fasce(f, l, &t, liv, &mut out.muri, &mut out.neve);
                if l.portico.is_some() {
                    self.portico(f, l, &t, liv, s, out);
                }
                self.sopra_la_gronda(l, &t, liv, &mut out.muri);
            }
        }
        self.copri(liv, s, out);
        super::attacco::attacco(self, liv, s, out);
        if liv == Livello::Vicino {
            self.pluviali(&mut out.muri);
        }
    }

    /// Zoccolo, marcapiani, cantonali, cornicione.
    fn fasce(
        &self,
        f: &Facciata,
        l: &Lato,
        t: &Telaio,
        liv: Livello,
        g: &mut Guscio,
        neve: &mut Guscio,
    ) {
        let st = &self.stile;
        let vicino = liv == Livello::Vicino;
        let esce = |k: usize, d: f32| if l.convesso[k] { d } else { 0.0 };
        // i pezzi di fascia non passano davanti alle aperture
        let mut striscia =
            |g: &mut Guscio, y: [f32; 2], d: f32, v: &Vernice, facce: u8, ao: f32| {
                // sotto la gronda la neve non arriva
                let imbianca = d > 0.04
                    && y[1] > l.terra_max() + 2.0
                    && !(self.tetto.is_some() && y[1] > self.cima - 1.0);
                for tr in &f.tratti {
                    if tr[2] > y[0] + 0.3 && tr[2] > y[1] - 0.1 {
                        continue;
                    }
                    let (mut x, fine) = (
                        if tr[0] < 0.01 { -esce(0, d) } else { tr[0] },
                        if tr[1] > l.l - 0.01 {
                            l.l + esce(1, d)
                        } else {
                            tr[1]
                        },
                    );
                    let mut buchi: Vec<[f32; 2]> = f
                        .aperture
                        .iter()
                        .filter(|a| {
                            a.y[0] < y[1] - 0.02
                                && a.y[1] > y[0] + 0.02
                                && a.mezzo() > tr[0]
                                && a.mezzo() < tr[1]
                        })
                        .map(|a| [a.s[0] - a.cornice, a.s[1] + a.cornice])
                        .collect();
                    buchi.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    for b in buchi {
                        t.blocco(g, [x, b[0]], y, [0.0, d], v, facce, ao);
                        if imbianca {
                            t.neve(neve, [x, b[0]], y[1], [0.0, d], 0.1 + d * 0.35);
                        }
                        x = b[1].max(x);
                    }
                    t.blocco(g, [x, fine], y, [0.0, d], v, facce, ao);
                    if imbianca {
                        t.neve(neve, [x, fine], y[1], [0.0, d], 0.1 + d * 0.35);
                    }
                }
            };
        if st.zoccolo_alto > 0.0 {
            let (min, max) = (l.terra_min(), l.terra_max());
            let v = st.zoccolo;
            let cima = |y: f32| (y + st.zoccolo_alto).min(self.cima - 0.4);
            if max - min < 0.9 {
                striscia(
                    g,
                    [min - 0.6, cima(max)],
                    0.035,
                    &v,
                    if vicino { 0b1_1101 } else { 1 },
                    0.72,
                );
            } else {
                // in salita lo zoccolo segue il terreno, a pezzi
                let n = (l.l / 2.0).ceil().max(1.0) as usize;
                for k in 0..n {
                    let (a, b) = (l.l * k as f32 / n as f32, l.l * (k + 1) as f32 / n as f32);
                    let m = (a + b) / 2.0;
                    if f.aperture
                        .iter()
                        .any(|q| q.s[1] > a && q.s[0] < b && q.y[0] < cima(l.terra(m)))
                    {
                        continue;
                    }
                    let (ya, yb) = (l.terra(a), l.terra(b));
                    let q = [
                        t.p(a, ya - 0.6, 0.035),
                        t.p(b, yb - 0.6, 0.035),
                        t.p(b, cima(yb), 0.035),
                        t.p(a, cima(ya), 0.035),
                    ];
                    g.quattro(
                        q,
                        [
                            Vec2::new(a, 0.6 - ya),
                            Vec2::new(b, 0.6 - yb),
                            Vec2::new(b, -cima(yb)),
                            Vec2::new(a, -cima(ya)),
                        ],
                        &v,
                        [0.9, 0.9, 0.35, 0.35],
                        [0.6, 0.6, 0.85, 0.85],
                    );
                    if vicino {
                        let (u, w) = (t.p(b, cima(yb), 0.0), t.p(a, cima(ya), 0.0));
                        g.quadro([q[3], q[2], u, w], &v, 0.9);
                    }
                }
            }
        }
        let facce = if vicino { SENZA_DIETRO } else { 0b11_0001 };
        if st.marcapiano {
            // da lontano basta il fronte
            let facce = if vicino { SENZA_DIETRO } else { 1 };
            for p in self.piani.iter().filter(|p| p.numero > 0) {
                // sotto il primo piano la fascia è più ricca
                let (h, d) = if p.numero == 1 {
                    (0.26, 0.09)
                } else {
                    (0.14, 0.045)
                };
                if p.numero > 1 && st.famiglia != Famiglia::Palazzo {
                    continue;
                }
                striscia(g, [p.y[0] - h, p.y[0] - 0.01], d, &st.rilievi, facce, 0.93);
            }
        }
        if st.cornicione && l.attaccato(self.cima - 0.6) < 0.6 {
            striscia(
                g,
                [self.cima - 0.52, self.cima - 0.28],
                0.09,
                &st.rilievi,
                facce,
                0.8,
            );
            striscia(
                g,
                [self.cima - 0.28, self.cima - 0.02],
                if self.tetto.is_some() { 0.24 } else { 0.32 },
                &st.rilievi,
                facce,
                0.75,
            );
        }
        // la trave su cui poggiano i travetti: tra una testa e l'altra il muro non si vede più a gradini
        let gronda = self
            .tetto
            .as_ref()
            .is_some_and(|t| t.bordi.iter().any(|b| b.gronda && b.lato == f.lato));
        if st.travetti && gronda && l.attaccato(self.cima - 0.6) < 0.6 {
            let legno = self.copertura().sotto;
            striscia(
                g,
                [self.cima - 0.24, self.cima + 0.02],
                0.08,
                &legno,
                facce,
                0.6,
            );
        }
        if st.cantonali {
            let da = f
                .fasce
                .iter()
                .copied()
                .find(|y| *y > l.terra_max() + 0.4)
                .unwrap_or(l.terra_max());
            let da = if l.portico.is_some() {
                l.portico.map_or(da, |y| y + PORTICO_ALTO)
            } else {
                l.terra_max().min(da) + st.zoccolo_alto
            };
            let v = st.rilievi.modo(Modo::Bugnato);
            for (k, s) in [(0, [0.0, 0.42]), (1, [l.l - 0.42, l.l])] {
                if l.convesso[k] && l.giro[k] > 0.7 && l.l > 3.0 && l.copertura(s[0], s[1]) < da {
                    let s = if k == 0 {
                        [-0.03, s[1]]
                    } else {
                        [s[0], s[1] + 0.03]
                    };
                    let libero = f
                        .aperture
                        .iter()
                        .all(|a| a.s[1] + a.cornice < s[0] || a.s[0] - a.cornice > s[1]);
                    if libero {
                        t.blocco(
                            g,
                            s,
                            [da, self.cima - 0.05],
                            [0.0, 0.03],
                            &v,
                            if vicino { 0b00_1101 } else { 1 },
                            0.95,
                        );
                    }
                }
            }
        }
    }

    /// Il muro tra la gronda e la falda: i timpani e i lati alti.
    fn sopra_la_gronda(&self, l: &Lato, t: &Telaio, liv: Livello, g: &mut Guscio) {
        let Some(tetto) = &self.tetto else { return };
        let p = tetto.profilo(l.a, l.b);
        let v = if self.stile.famiglia == Famiglia::Rustico {
            self.stile.muro.modo(Modo::Muro)
        } else {
            self.stile.muro
        };
        let mut colmo: Option<(f32, f32)> = None;
        for k in p.windows(2) {
            let ((s0, y0), (s1, y1)) = (k[0], k[1]);
            let (y0, y1) = (y0.max(self.cima), y1.max(self.cima));
            if y0 - self.cima < 0.02 && y1 - self.cima < 0.02 {
                continue;
            }
            for (s, y) in [(s0, y0), (s1, y1)] {
                if colmo.is_none_or(|c| y > c.1) {
                    colmo = Some((s, y));
                }
            }
            let q = [
                t.p(s0, self.cima, 0.0),
                t.p(s1, self.cima, 0.0),
                t.p(s1, y1 + 0.02, 0.0),
                t.p(s0, y0 + 0.02, 0.0),
            ];
            let uv = [
                Vec2::new(s0, -self.cima),
                Vec2::new(s1, -self.cima),
                Vec2::new(s1, -y1),
                Vec2::new(s0, -y0),
            ];
            g.quattro(q, uv, &v, [0.0, 0.0, 0.3, 0.3], [0.95, 0.95, 0.7, 0.7]);
        }
        // l'occhio del sottotetto
        if let Some((s, y)) = colmo
            && liv == Livello::Vicino
            && y - self.cima > 1.7
            && l.copertura(s - 0.5, s + 0.5) < self.cima
            && matches!(
                self.stile.famiglia,
                Famiglia::Paese | Famiglia::Villa | Famiglia::Rustico | Famiglia::Popolare
            )
        {
            let nero = Vernice::nuova(Strato::Cemento).per(0.05);
            let y0 = self.cima + 0.35;
            let m = Vernice::nuova(Strato::Legno).per(0.7).modo(Modo::Doghe);
            t.piano(
                g,
                [s - 0.3, s + 0.3],
                [y0, y0 + 0.6],
                0.012,
                &nero,
                [0.0; 2],
                [0.3; 2],
            );
            t.piano(
                g,
                [s - 0.26, s + 0.26],
                [y0 + 0.04, y0 + 0.56],
                0.02,
                &m,
                [0.0; 2],
                [0.6; 2],
            );
        }
    }

    fn copri(&self, liv: Livello, s: &Sito, out: &mut Uscita) {
        let g = &mut out.muri;
        let st = &self.stile;
        if let Some(t) = &self.tetto {
            let c = self.copertura();
            tetto::disegna(g, t, &c, liv);
            tetto::neve(&mut out.neve, t, c.spesso);
            if liv == Livello::Vicino {
                super::sopra::falde(self, t, g, &mut out.vetri);
            } else {
                super::sopra::comignoli_soli(self, t, g);
            }
            return;
        }
        if st.famiglia == Famiglia::Campanile {
            return;
        }
        let lamiera = st.famiglia == Famiglia::Capannone;
        let sopra = Vernice::nuova(if lamiera {
            Strato::Lamiera
        } else {
            Strato::TettoPiatto
        })
        .colore(if lamiera {
            [0.36, 0.37, 0.38]
        } else {
            st.colore_tetto.map(|v| v.clamp(0.1, 0.3))
        })
        .modo(Modo::Tetto);
        let sopra = if lamiera {
            sopra
        } else {
            sopra.colore(st.colore_piatto)
        };
        let copertina = if st.famiglia == Famiglia::Palazzo {
            st.rilievi
        } else {
            Vernice::nuova(Strato::Metallo).esa(0x8e9296)
        };
        let q = tetto::piatto(
            g,
            &self.pianta,
            self.cima,
            if self.pianta.area < 60.0 { 0.12 } else { 0.5 },
            &st.muro.modo(Modo::Semplice),
            &sopra,
            &copertina,
            liv,
        );
        super::sopra::piatto(self, q, g, liv, s);
    }

    pub fn copertura(&self) -> Copertura {
        let st = &self.stile;
        let pietra = st.coperto == Strato::Piode;
        let legno = Vernice::nuova(Strato::Legno).per(if st.famiglia == Famiglia::Villa {
            0.9
        } else {
            0.55
        });
        let bordo = if pietra {
            Vernice::nuova(Strato::Piode).per(0.8)
        } else {
            Vernice::nuova(Strato::Coppi)
                .colore(st.colore_tetto)
                .per(0.8)
        };
        let mut c = Copertura::nuova(
            st.coperto,
            st.colore_tetto,
            if st.famiglia == Famiglia::Condominio {
                st.rilievi
            } else {
                legno
            },
            bordo,
        );
        c.travetti = st.travetti;
        if pietra {
            c.canale = None;
            c.colmi = false;
            c.spesso = 0.14;
        }
        if st.famiglia == Famiglia::Garage {
            c.spesso = 0.1;
        }
        c
    }

    fn pluviali(&self, g: &mut Guscio) {
        let st = &self.stile;
        if st.coperto == Strato::Piode && self.tetto.is_some()
            || matches!(st.famiglia, Famiglia::Campanile | Famiglia::Garage)
        {
            return;
        }
        let v = Vernice::nuova(Strato::Metallo).esa(if self.id.is_multiple_of(3) {
            0x6f7478
        } else {
            0x7a5a48
        });
        let mut messi = 0;
        for f in self.facciate.iter().filter(|f| f.indietro == 0.0) {
            let l = &self.pianta.lati[f.lato];
            // dove finisce una casa della fila
            for (s, _) in f.sezioni.iter().take(f.sezioni.len().saturating_sub(1)) {
                let t = self.telaio(f);
                let giu = l.portico.map_or(l.terra(*s) - 0.05, |y| y + PORTICO_ALTO);
                g.tubo(
                    t.p(*s, self.cima - 0.3, 0.09),
                    t.p(*s, giu, 0.09),
                    0.045,
                    6,
                    &v,
                    0.9,
                );
            }
            if l.l < 4.0 || l.portico.is_some() || messi >= 4 || !(l.convesso[0] && l.giro[0] > 0.5)
            {
                continue;
            }
            let s = if st.cantonali { 0.56 } else { 0.16 };
            if l.copertura(0.0, 1.0) > l.terra(s)
                || f.aperture.iter().any(|a| a.s[0] - a.cornice < s + 0.1)
                || f.tratti.len() > 1
            {
                continue;
            }
            let t = self.telaio(f);
            let d = 0.1 + if st.cornicione { 0.0 } else { -0.02 };
            let y1 = self.cima - if st.cornicione { 0.5 } else { 0.35 };
            g.tubo(
                t.p(s, y1, d),
                t.p(s, l.terra(s) - 0.05, d),
                0.045,
                6,
                &v,
                0.9,
            );
            if self.tetto.is_some() {
                g.tubo(
                    t.p(s, self.cima - 0.02, st.gronda),
                    t.p(s, y1, d),
                    0.045,
                    6,
                    &v,
                    0.8,
                );
            }
            messi += 1;
        }
    }

    fn insegna(&self, i: &Insegna, f: &Facciata, t: &Telaio, liv: Livello, out: &mut Uscita) {
        let v = &insegne::INSEGNE[i.numero as usize % insegne::INSEGNE.len()];
        let n = (i.numero as usize % insegne::INSEGNE.len()) as u8;
        // il pannello è largo quanto serve al testo, senza uscire dal negozio
        let alta = i.y[1] - i.y[0];
        let posto = i.s[1] - i.s[0];
        let larga = (alta * insegne::RAPPORTO * (v.larghezza() + 0.12)).min(posto);
        let m = (i.s[0] + i.s[1]) / 2.0;
        let alta = (larga / (insegne::RAPPORTO * (v.larghezza() + 0.12))).min(alta);
        let y0 = i.y[0] + (i.y[1] - i.y[0] - alta) / 2.0;
        let s = [m - larga / 2.0, m + larga / 2.0];
        let parte = (v.larghezza() + 0.12).min(1.0) / 2.0;
        let d = if v.lettere { 0.04 } else { 0.12 };
        let [r, gg, b] = v.fondo_colore();
        if !v.lettere {
            // cassonetto
            let c = Vernice::nuova(Strato::Metallo).esa(0x3a3d40);
            t.blocco(
                &mut out.muri,
                s,
                [y0, y0 + alta],
                [0.0, d - 0.005],
                &c,
                SENZA_DIETRO,
                0.9,
            );
        }
        if !v.lettere {
            t.neve(&mut out.neve, s, y0 + alta, [0.0, d + 0.02], 0.15);
        }
        let dati = [insegne::TIPO_INSEGNA, n, v.lettere as u8, i.numero];
        let extra = [
            (larga / 0.05).min(255.0) as u8,
            (alta / 0.02) as u8,
            v.acceso as u8,
            0,
        ];
        let u = |k: f32| 0.5 + k * parte;
        if !v.lettere || liv == Livello::Vicino || self.zona >= 2 {
            out.vetri.vetro(
                [
                    t.p(s[0], y0, d),
                    t.p(s[1], y0, d),
                    t.p(s[1], y0 + alta, d),
                    t.p(s[0], y0 + alta, d),
                ],
                [
                    Vec2::new(u(-1.0), 0.0),
                    Vec2::new(u(1.0), 0.0),
                    Vec2::new(u(1.0), 1.0),
                    Vec2::new(u(-1.0), 1.0),
                ],
                dati,
                extra,
                [r, gg, b, 255],
            );
        }
        if i.tenda {
            tenda(
                &mut out.muri,
                t,
                [i.s[0], i.s[1]],
                y0 - 0.06,
                1.15,
                0.5,
                v.tenda,
                i.numero & 4 != 0,
                liv == Livello::Vicino,
            );
        }
        if i.bandiera && liv == Livello::Vicino {
            // insegna a bandiera, perpendicolare al muro
            let ferro = Vernice::nuova(Strato::Metallo).esa(0x2c2f32);
            let y = i.y[1] + 0.25;
            let (h, w) = (0.55, 0.55);
            let a = i.s[1] - 0.3;
            t.blocco(
                &mut out.muri,
                [a - 0.05, a + 0.05],
                [y, y + h],
                [0.25, 0.25 + w],
                &ferro,
                TUTTE,
                1.0,
            );
            t.blocco(
                &mut out.muri,
                [a - 0.015, a + 0.015],
                [y + h * 0.5, y + h * 0.5 + 0.03],
                [0.0, 0.25],
                &ferro,
                SENZA_DIETRO,
                1.0,
            );
            for segno in [1.0f32, -1.0] {
                let s = a + 0.052 * segno;
                let (d0, d1) = if segno > 0.0 {
                    (0.27 + w - 0.04, 0.27)
                } else {
                    (0.27, 0.27 + w - 0.04)
                };
                out.vetri.vetro(
                    [
                        t.p(s, y + 0.02, d0),
                        t.p(s, y + 0.02, d1),
                        t.p(s, y + h - 0.02, d1),
                        t.p(s, y + h - 0.02, d0),
                    ],
                    [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                    [insegne::TIPO_BANDIERA, n, v.simbolo as u8, i.numero],
                    [10, 25, v.acceso as u8, 0],
                    [r, gg, b, 255],
                );
            }
        }
        // sotto i portici bastano le lanterne; le altre servono anche lontano, per la luce a terra
        if f.indietro == 0.0 {
            // bassa e corta: non deve arrivare alle finestre dei piani alti
            let (y, d) = (y0 - 1.7, 1.2);
            let caldo = [1.0, 0.8, 0.55];
            out.luci.push(Luce {
                p: t.p(m, y, d),
                colore: caldo,
                forza: 850.0,
                raggio: 5.5,
                fuori: Vec2::new(t.n.x, t.n.z),
                larga: posto,
                esce: 0.0,
            });
        }
    }

    /// Volte a crociera, pavimento, retro degli archi, fianchi.
    fn portico(
        &self,
        f: &Facciata,
        l: &Lato,
        t: &Telaio,
        liv: Livello,
        _s: &Sito,
        out: &mut Uscita,
    ) {
        let Some(y) = l.portico else { return };
        let g = &mut out.muri;
        let vicino = liv == Livello::Vicino;
        let pavimento = Vernice::nuova(Strato::Granito).per(0.85).notte(70.0);
        let p = |s: f32, d: f32| t.p(s, y + 0.015, d);
        let q = [
            p(0.0, 0.02),
            p(l.l, 0.02),
            p(l.l, -PORTICO_PROFONDO),
            p(0.0, -PORTICO_PROFONDO),
        ];
        let uv = [
            Vec2::new(0.0, 0.0),
            Vec2::new(l.l, 0.0),
            Vec2::new(l.l, 3.2),
            Vec2::new(0.0, 3.2),
        ];
        g.quattro(q, uv, &pavimento, [0.1; 4], [0.75, 0.75, 0.45, 0.45]);
        // gradino verso la piazza
        g.quadro(
            [
                t.p(0.0, y - 0.4, 0.02),
                t.p(l.l, y - 0.4, 0.02),
                p(l.l, 0.02),
                p(0.0, 0.02),
            ],
            &pavimento,
            0.7,
        );
        // l'altra faccia degli archi, vista da dentro
        let dentro = Telaio::nuovo(l.b - l.n * 0.7, -l.u, -l.n);
        let muro = self.stile.muro.modo(Modo::Semplice).per(0.95).notte(80.0);
        let specchio = Facciata {
            tratti: vec![[0.0, l.l, y - 0.3]],
            cima: y + PORTICO_ALTO,
            fasce: vec![],
            aperture: f
                .aperture
                .iter()
                .filter(|a| a.tipo == Tipo::Vuoto)
                .map(|a| facciata::Apertura {
                    s: [l.l - a.s[1], l.l - a.s[0]],
                    ..*a
                })
                .collect(),
            indietro: 0.7,
            ..f.clone()
        };
        let mut st = self.stile.clone();
        st.muro = muro;
        st.terra = None;
        Muratore {
            st: &st,
            liv,
            muri: g,
            vetri: &mut out.vetri,
            neve: &mut out.neve,
        }
        .parete(&specchio, l, &dentro, false);
        // volte
        let n = campate_portico(l.l);
        let passo = l.l / n as f32;
        let (ns, nd) = if vicino { (8, 6) } else { (4, 2) };
        let (d0, d1) = (0.7, PORTICO_PROFONDO);
        for k in 0..n {
            let s0 = passo * k as f32;
            let alto = |i: usize, j: usize| {
                let a = (i as f32 / ns as f32 * 2.0 - 1.0).abs();
                let b = (j as f32 / nd as f32 * 2.0 - 1.0).abs();
                y + 2.85
                    + 1.08
                        * (1.0 - a * a)
                            .max(0.0)
                            .sqrt()
                            .max((1.0 - b * b).max(0.0).sqrt())
            };
            let punto = |i: usize, j: usize| {
                t.p(
                    s0 + passo * i as f32 / ns as f32,
                    alto(i, j),
                    -d0 - (d1 - d0) * j as f32 / nd as f32,
                )
            };
            for i in 0..ns {
                for j in 0..nd {
                    // da sotto: antiorario visto dal basso
                    let q = [
                        punto(i, j),
                        punto(i, j + 1),
                        punto(i + 1, j + 1),
                        punto(i + 1, j),
                    ];
                    let q = if (q[1] - q[0]).cross(q[3] - q[0]).y < 0.0 {
                        q
                    } else {
                        [q[0], q[3], q[2], q[1]]
                    };
                    g.quadro(q, &muro, 0.5);
                }
            }
        }
        // il fianco verso una casa senza portico è già disegnato da lei; se il lato è libero c'è l'arco laterale
        {
            let mut k = 0;
            while k < n {
                let c = t.p(passo * (k as f32 + 0.5), y + 3.2, -1.9);
                out.luci.push(Luce {
                    p: c,
                    colore: [1.0, 0.76, 0.48],
                    forza: 1300.0,
                    raggio: 8.0,
                    fuori: l.n,
                    larga: passo * 2.0,
                    esce: 1.7,
                });
                k += 2;
                if !vicino {
                    continue;
                }
                // lanterna appesa
                let ferro = Vernice::nuova(Strato::Metallo).esa(0x1e2022);
                out.muri
                    .tubo(c + Vec3::Y * 0.7, c + Vec3::Y * 0.16, 0.012, 4, &ferro, 0.7);
                out.muri.scatola(
                    c + Vec3::Y * 0.17,
                    t.u * 0.13,
                    Vec3::Y * 0.02,
                    t.n * 0.13,
                    &ferro,
                    TUTTE,
                    0.8,
                );
                for g in 0..4 {
                    let a = g as f32 * std::f32::consts::FRAC_PI_2;
                    let (e, f) = (t.u * a.cos() + t.n * a.sin(), t.n * a.cos() - t.u * a.sin());
                    let q = [c + f * 0.1 + e * 0.1, c + f * 0.1 - e * 0.1];
                    let q = if (q[1] - q[0]).cross(Vec3::Y).dot(f) > 0.0 {
                        q
                    } else {
                        [q[1], q[0]]
                    };
                    out.vetri.vetro(
                        [
                            q[0] - Vec3::Y * 0.14,
                            q[1] - Vec3::Y * 0.14,
                            q[1] + Vec3::Y * 0.14,
                            q[0] + Vec3::Y * 0.14,
                        ],
                        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                        [insegne::TIPO_LAMPADA, 0, 0, 0],
                        [4, 14, 1, 0],
                        [255, 200, 130, 255],
                    );
                }
            }
        }
    }

    /// Muri sbrecciati senza tetto, visti da fuori e da dentro.
    fn rudere(&self, liv: Livello, out: &mut Uscita) {
        let g = &mut out.muri;
        let v = self.stile.muro;
        let spesso = 0.45;
        for (i, l) in self.pianta.lati.iter().enumerate() {
            let c = &mut Caso::nuovo(self.id ^ i as u64);
            let n = if liv == Livello::Lontano {
                1
            } else {
                (l.l / 0.9).ceil().max(1.0) as usize
            };
            let t = Telaio::nuovo(l.a, l.u, l.n);
            let alto = |k: usize, c: &mut Caso| {
                let s = l.l * k as f32 / n as f32;
                (self.cima - c.uno().powi(2) * 1.1).max(l.terra(s) + 0.25)
            };
            // gli spigoli combaciano con il lato vicino
            let spigolo = |q: Vec2| {
                self.cima - Caso::da_posto((q.x * 10.0) as i64, (q.y * 10.0) as i64, 1).uno() * 0.5
            };
            let mut prima = spigolo(l.a);
            for k in 0..n {
                let (s0, s1) = (l.l * k as f32 / n as f32, l.l * (k + 1) as f32 / n as f32);
                let dopo = if k + 1 == n {
                    spigolo(l.b)
                } else {
                    alto(k + 1, c)
                };
                let (g0, g1) = (l.terra(s0) - 0.6, l.terra(s1) - 0.6);
                let uv = |s: f32, y: f32| Vec2::new(s, -y);
                let p = [
                    t.p(s0, g0, 0.0),
                    t.p(s1, g1, 0.0),
                    t.p(s1, dopo, 0.0),
                    t.p(s0, prima, 0.0),
                ];
                let z = [uv(s0, g0), uv(s1, g1), uv(s1, dopo), uv(s0, prima)];
                g.quattro(p, z, &v, [0.8, 0.8, 0.4, 0.4], [0.6, 0.6, 1.0, 1.0]);
                let d = -spesso;
                let q = [
                    t.p(s1, g1, d),
                    t.p(s0, g0, d),
                    t.p(s0, prima, d),
                    t.p(s1, dopo, d),
                ];
                g.quattro(
                    q,
                    [z[1], z[0], z[3], z[2]],
                    &v,
                    [0.8, 0.8, 0.4, 0.4],
                    [0.45, 0.45, 0.9, 0.9],
                );
                g.quadro([p[3], p[2], q[3], q[2]], &v, 1.0);
                prima = dopo;
            }
        }
    }

    /// Guglia di un campanile o di una torre.
    fn punta(&self, liv: Livello, out: &mut Uscita) {
        let alta = if self.punta > 0.0 {
            self.punta
        } else {
            (self.pianta.area.sqrt() * 1.15).clamp(1.8, 9.0)
        };
        let g = &mut out.muri;
        let c = self.copertura();
        let cima = Vec3::new(self.pianta.centro.x, self.cima + alta, self.pianta.centro.y);
        let orlo = tetto::rientra(&self.pianta, -0.35);
        let n = orlo.len();
        for i in 0..n {
            let l = &self.pianta.lati[i];
            let (a, b) = (orlo[i], orlo[(i + 1) % n]);
            let (a, b) = (
                Vec3::new(a.x, self.cima, a.y),
                Vec3::new(b.x, self.cima, b.y),
            );
            let w = a.distance(b);
            let h = cima.distance((a + b) / 2.0);
            g.tre(
                [a, b, cima],
                [Vec2::new(0.0, h), Vec2::new(w, h), Vec2::new(w / 2.0, 0.0)],
                &c.sopra,
                0.0,
                1.0,
            );
            if liv == Livello::Vicino {
                let (e, f) = (
                    Vec3::new(l.a.x, self.cima, l.a.y),
                    Vec3::new(l.b.x, self.cima, l.b.y),
                );
                g.quadro([b, a, e, f], &self.stile.rilievi, 0.6);
            }
        }
        if liv != Livello::Lontano {
            let ferro = Vernice::nuova(Strato::Metallo).esa(0x4a4338);
            g.tubo(
                cima - Vec3::Y * 0.2,
                cima + Vec3::Y * 1.3,
                0.035,
                5,
                &ferro,
                1.0,
            );
            let u = Vec3::new(self.pianta.asse.x, 0.0, self.pianta.asse.y);
            g.tubo(
                cima + Vec3::Y * 0.9 - u * 0.35,
                cima + Vec3::Y * 0.9 + u * 0.35,
                0.03,
                5,
                &ferro,
                1.0,
            );
        }
    }

    /// Volume e tetto, con le finestre disegnate dallo shader.
    fn lontano(&self, out: &mut Uscita) {
        let g = &mut out.muri;
        for f in self.facciate.iter().filter(|f| f.indietro == 0.0) {
            let l = &self.pianta.lati[f.lato];
            let t = self.telaio(f);
            let terra = l.terra(l.l / 2.0);
            let y0 = self
                .piani
                .iter()
                .find(|p| p.numero == 0)
                .map_or(terra, |p| p.y[0])
                .max(terra);
            let finestre = f.campate > 0
                && f.piani > 0
                && !matches!(self.stile.famiglia, Famiglia::Chiesa | Famiglia::Garage);
            // il muro scende molto sotto terra: da lontano il terreno ha meno punti
            let giu = l.terra_min() - 4.0;
            if finestre {
                let v = vernice_lontana(f, &self.stile, &self.stile.muro);
                let (n, k) = (f.campate as f32, f.piani as f32);
                let alto = (self.cima - y0) / k;
                // sotto il piano terra i piani sono negativi: lo shader lì non mette finestre
                let sotto = (giu - y0) / alto;
                let mut da = 0.0;
                let intera = [(l.l, [1.0f32; 3])];
                let sezioni = if f.sezioni.is_empty() {
                    &intera[..]
                } else {
                    &f.sezioni
                };
                for (fine, m) in sezioni {
                    let v = v.tinta(std::array::from_fn(|i| v.tinta[i] * m[i]));
                    let (u0, u1) = (n * da / l.l, n * fine / l.l);
                    g.quattro(
                        [
                            t.p(da, giu, 0.0),
                            t.p(*fine, giu, 0.0),
                            t.p(*fine, self.cima, 0.0),
                            t.p(da, self.cima, 0.0),
                        ],
                        [
                            Vec2::new(u0, sotto),
                            Vec2::new(u1, sotto),
                            Vec2::new(u1, k),
                            Vec2::new(u0, k),
                        ],
                        &v,
                        // qui lo sporco porta la larghezza di una campata e l'occlusione l'altezza di un piano
                        [(l.l / n / 12.0).min(1.0); 4],
                        [(alto / 8.0).min(1.0); 4],
                    );
                    da = *fine;
                }
            } else {
                t.piano(
                    g,
                    [0.0, l.l],
                    [giu, self.cima],
                    0.0,
                    &self.stile.muro,
                    [0.6, 0.1],
                    [0.8, 0.95],
                );
            }
            self.sopra_la_gronda(l, &t, Livello::Lontano, g);
        }
        match &self.tetto {
            Some(t) => tetto::disegna(g, t, &self.copertura(), Livello::Lontano),
            None if self.stile.famiglia != Famiglia::Campanile => {
                let sopra = Vernice::nuova(Strato::TettoPiatto)
                    .colore(self.stile.colore_piatto)
                    .modo(Modo::Tetto);
                tetto::piatto(
                    g,
                    &self.pianta,
                    self.cima,
                    0.0,
                    &self.stile.muro,
                    &sopra,
                    &sopra,
                    Livello::Lontano,
                );
            }
            None => {}
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }
    /// Case con giardino: fuori dal centro.
    pub fn con_giardino(&self) -> bool {
        matches!(
            self.stile.famiglia,
            Famiglia::Villa | Famiglia::Paese | Famiglia::Condominio | Famiglia::Popolare
        ) && matches!(self.zona, 0 | 1)
            && self.densita < 0.3
            && self.genere == 0
    }
}

#[cfg(test)]
mod prove {
    use super::super::luoghi::Paesi;
    use super::super::pianta::prove::deserto;
    use super::*;

    fn quadro(x: f32, z: f32, l: f32, a: f32) -> Vec<Vec2> {
        vec![
            Vec2::new(x, z),
            Vec2::new(x + l, z),
            Vec2::new(x + l, z + a),
            Vec2::new(x, z + a),
        ]
    }

    /// Una casa in un deserto piatto, con le vicine date, per ogni seme.
    fn prova(e: &Edificio, c: &[Vec2], altre: &[&Vicina], zona: u8, f: impl Fn(&Casa, &Sito)) {
        let paesi = Paesi::nuovi(&[]);
        let din = deserto();
        let s = Sito {
            dati: e,
            contorno: c,
            altre,
            din: &din,
            paese: paesi.qui(0.0, 0.0),
            densita: 0.3,
            zona,
            monumento: None,
        };
        if let Some(casa) = Casa::progetta(&s) {
            f(&casa, &s);
        }
    }

    #[test]
    fn ogni_genere_a_ogni_livello() {
        for id in 0..240u64 {
            let (l, a) = (5.0 + (id % 11) as f32 * 3.0, 4.0 + (id % 7) as f32 * 2.0);
            let e = Edificio {
                id: id * 7919,
                base: -0.5,
                cima: 3.0 + (id % 13) as f32 * 1.6,
                genere: if id % 9 == 0 { (id / 9 % 4) as u8 } else { 0 },
                stile: if id % 5 == 0 { 1 + (id % 2) as u8 } else { 0 },
                tegole: id % 2 == 0,
                ..Default::default()
            };
            prova(&e, &quadro(0.0, 0.0, l, a), &[], (id % 5) as u8, |c, s| {
                let mut prima = usize::MAX;
                for liv in [Livello::Vicino, Livello::Medio, Livello::Lontano] {
                    let mut u = Uscita::default();
                    c.disegna(liv, s, &mut u);
                    u.muri.controlla().unwrap();
                    u.vetri.controlla().unwrap();
                    let n = u.muri.triangoli() + u.vetri.triangoli();
                    assert!(n > 0 && n <= prima, "{id} {liv:?}: {n} dopo {prima}");
                    prima = n;
                }
            });
        }
    }

    #[test]
    fn niente_finestre_nei_muri_in_comune() {
        let v = Vicina::nuova(quadro(14.0, 0.0, 10.0, 12.0), -0.5, 40.0);
        for id in 0..60 {
            let e = Edificio {
                id,
                base: -0.5,
                cima: 13.0,
                tegole: true,
                ..Default::default()
            };
            prova(&e, &quadro(0.0, 0.0, 14.0, 12.0), &[&v], 2, |c, _| {
                assert!(c.facciate.iter().all(|f| c.pianta.lati[f.lato].n.x < 0.9));
                assert!(c.facciate.iter().any(|f| !f.aperture.is_empty()));
            });
        }
    }

    #[test]
    fn lo_shader_non_scambia_vetri_e_insegne_per_neve() {
        // muri, neve e vetri usano lo stesso vertice (`case.wesl`): solo la neve si abbassa quando non nevica
        let neve = |d: &[u8; 4]| d[0] == Strato::Neve as u8 && d[1] == Modo::Neve as u8;
        let shader = include_str!("../../../sg_grafica/src/shaders/case.wesl");
        let riga = format!(
            "if v.dati.x == {}u && v.dati.y == {}u {{",
            Strato::Neve as u8,
            Modo::Neve as u8
        );
        assert!(
            shader.contains(&riga),
            "case.wesl riconosce la neve in un altro modo"
        );
        let din = Dintorni {
            strada: &|_, _| Some(2.0),
            ..deserto()
        };
        let paesi = Paesi::nuovi(&[]);
        let (mut insegne, mut undici) = (0, 0);
        for id in 0..400 {
            let e = Edificio {
                id,
                base: -0.5,
                cima: 13.0,
                tegole: true,
                ..Default::default()
            };
            let c = quadro(0.0, 0.0, 22.0, 14.0);
            let s = Sito {
                dati: &e,
                contorno: &c,
                altre: &[],
                din: &din,
                paese: paesi.qui(0.0, 0.0),
                densita: 0.4,
                zona: 2,
                monumento: None,
            };
            let Some(casa) = Casa::progetta(&s) else {
                continue;
            };
            for liv in [Livello::Vicino, Livello::Medio] {
                let mut u = Uscita::default();
                casa.disegna(liv, &s, &mut u);
                assert!(u.vetri.dati.iter().all(|d| !neve(d)));
                assert!(u.neve.dati.iter().all(neve));
                insegne += u
                    .vetri
                    .dati
                    .iter()
                    .filter(|d| d[0] == insegne::TIPO_INSEGNA)
                    .count();
                undici += u
                    .vetri
                    .dati
                    .iter()
                    .filter(|d| d[1] == Modo::Neve as u8)
                    .count();
            }
        }
        // la prova conta solo se il caso che sbagliava c'è davvero
        assert!(insegne > 0 && undici > 0, "{insegne} {undici}");
    }

    #[test]
    fn sotto_il_portico_si_passa() {
        // lato 2 = sud (z = 12), pavimento a 0,1: gli archi devono lasciare libere le campate della fisica
        let e = Edificio {
            id: 5,
            base: -0.5,
            cima: 15.0,
            tegole: true,
            portici: vec![(2, 0.1)],
            ..Default::default()
        };
        prova(&e, &quadro(0.0, 0.0, 17.0, 12.0), &[], 2, |c, _| {
            let f = c
                .facciate
                .iter()
                .find(|f| c.pianta.lati[f.lato].portico.is_some() && f.indietro == 0.0)
                .unwrap();
            let archi: Vec<_> = f
                .aperture
                .iter()
                .filter(|a| a.tipo == Tipo::Vuoto)
                .collect();
            assert_eq!(archi.len(), campate_portico(17.0));
            for a in archi {
                assert!(a.y[0] < 0.1 && a.y[1] > 3.7 && a.larga() > 3.0);
            }
            assert!(c.facciate.iter().any(|f| f.indietro == PORTICO_PROFONDO));
        });
    }
}
