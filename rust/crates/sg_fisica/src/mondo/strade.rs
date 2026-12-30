//! Le strade di una regione e la ricerca di quella sotto le ruote: port di `stradaSotto`, `stradaVicina` e
//! `puntoStradaVicino` (strade.js) e di `viaPedonaleSotto` (locarno.js).

use super::griglia::{Celle, Griglia};
use crate::matematica::hypot;
use crate::suolo::PuntoStrada;
use sg_dati::formato::{Strada, Superficie, TipoStrada};

/// Lato delle celle di ricerca.
const CELLA: f64 = 40.0;
/// Carreggiate diverse che possono coprire lo stesso punto: nei dati veri sono al massimo una manciata.
const SOVRAPPOSTE: usize = 24;

/// Il risultato di una ricerca.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StradaSotto {
    /// Numero della strada nell'elenco; `None` per piazze, marciapiedi e vie pedonali.
    pub numero: Option<u32>,
    pub distanza: f64,
    pub larghezza: f64,
    pub grado: i32,
    pub y: f64,
    pub galleria: bool,
    pub ponte: bool,
    /// Dislivello dalla quota da cui si è cercato.
    pub differenza: f64,
    pub direzione: [f64; 2],
    pub superficie: Superficie,
}

/// Strada più vicina entro un raggio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StradaVicina {
    pub posizione: [f64; 3],
    /// Direzione unitaria (x, z) nel verso dei punti.
    pub direzione: [f64; 2],
    pub larghezza: f64,
    pub distanza: f64,
    pub galleria: bool,
    pub ponte: bool,
    pub indice: u32,
    /// Pezzo della strada (dal punto `segmento` al successivo) e posizione lungo il pezzo, 0-1.
    pub segmento: u32,
    pub t: f64,
}

#[derive(Clone, Debug)]
struct Info {
    /// Primo punto in [`Rete::punti`].
    inizio: u32,
    galleria: bool,
    ponte: bool,
    riempimento: bool,
    pontile: bool,
    superficie: Superficie,
    grado: i32,
}

/// Un elenco di strade pronto per le ricerche.
#[derive(Clone, Debug)]
pub struct Rete {
    strade: Vec<Info>,
    nomi: Vec<String>,
    punti: Vec<[f64; 3]>,
    /// Larghezza per punto.
    larghezze: Vec<f64>,
    /// Strada di ogni punto (il pezzo `i` va dal punto `i` al punto `i + 1`).
    di_chi: Vec<u32>,
    griglia: Griglia,
}

/// Punto di un pezzo più vicino a (x, z).
struct Vicino {
    t: f64,
    p: [f64; 2],
    verso: [f64; 2],
    lungo: f64,
}

impl Rete {
    /// `margine(larghezza massima)`: di quanto si allarga ogni pezzo nella griglia.
    pub fn new(strade: &[Strada], margine: impl Fn(f64) -> f64) -> Self {
        let mut r = Self {
            strade: Vec::with_capacity(strade.len()),
            nomi: strade.iter().map(|s| s.nome.clone()).collect(),
            punti: Vec::new(),
            larghezze: Vec::new(),
            di_chi: Vec::new(),
            griglia: Griglia::new(CELLA, &[]),
        };
        let mut pezzi = Vec::new();
        for (n, s) in strade.iter().enumerate() {
            let inizio = r.punti.len() as u32;
            r.strade.push(Info {
                inizio,
                galleria: s.galleria,
                ponte: s.ponte,
                riempimento: s.riempimento,
                pontile: s.tipo == TipoStrada::Pontile,
                superficie: s.superficie,
                grado: s.grado,
            });
            r.punti.extend_from_slice(&s.punti);
            r.larghezze
                .extend((0..s.punti.len()).map(|i| f64::from(s.larghezza_in(i))));
            r.di_chi.extend(s.punti.iter().map(|_| n as u32));
            let massima = s
                .larghezze
                .iter()
                .fold(s.larghezza, |a, &b| a.max(b))
                .into();
            let m = margine(massima);
            for (i, due) in s.punti.windows(2).enumerate() {
                let estremi =
                    |k: usize| (due[0][k].min(due[1][k]) - m, due[0][k].max(due[1][k]) + m);
                pezzi.push((inizio + i as u32, Celle::di(CELLA, estremi(0), estremi(2))));
            }
        }
        r.griglia = Griglia::new(CELLA, &pezzi);
        r
    }

    pub fn nome(&self, indice: u32) -> &str {
        self.nomi.get(indice as usize).map_or("", String::as_str)
    }

    fn vicino(&self, i: usize, x: f64, z: f64) -> Vicino {
        let (a, b) = (&self.punti[i], &self.punti[i + 1]);
        let verso = [b[0] - a[0], b[2] - a[2]];
        let lungo = verso[0] * verso[0] + verso[1] * verso[1];
        let t = if lungo > 0.0 {
            ((x - a[0]) * verso[0] + (z - a[2]) * verso[1]) / lungo
        } else {
            0.0
        };
        let t = t.clamp(0.0, 1.0);
        Vicino {
            t,
            p: [a[0] + verso[0] * t, a[2] + verso[1] * t],
            verso,
            lungo,
        }
    }
    fn quota(&self, i: usize, t: f64) -> f64 {
        let (a, b) = (self.punti[i][1], self.punti[i + 1][1]);
        a + (b - a) * t
    }

    /// Il punto sta oltre il primo o l'ultimo punto della strada, misurato lungo il pezzo `i`?
    fn oltre_la_fine(&self, i: usize, x: f64, z: f64) -> bool {
        const FILO: f64 = 1e-3;
        let s = self.di_chi[i];
        let primo = i == self.strade[s as usize].inizio as usize;
        let ultimo = self.di_chi.get(i + 2) != Some(&s);
        let (a, b) = (&self.punti[i], &self.punti[i + 1]);
        let verso = [b[0] - a[0], b[2] - a[2]];
        let lungo = verso[0] * verso[0] + verso[1] * verso[1];
        let t = (x - a[0]) * verso[0] + (z - a[2]) * verso[1];
        (primo && t < -FILO) || (ultimo && t > lungo + FILO)
    }

    /// La carreggiata sotto il punto. Se ce ne sono due (ponte sopra una strada) quella più vicina a `y`.
    ///
    /// `dettaglio` (regione di Locarno): tra i pezzi della stessa strada vale il più vicino e dove due carreggiate si
    /// sovrappongono le quote si raccordano. Nelle altre regioni vale il primo pezzo trovato, come nella 0.18.0.
    ///
    /// `imbocchi`: agli imbocchi di ponti e gallerie in pendenza vale la strada che passa davvero sotto il punto. A Locarno è spento:
    /// lì la guida deve restare identica alla 0.18.0.
    pub fn sotto(
        &self,
        x: f64,
        z: f64,
        y: f64,
        dettaglio: bool,
        imbocchi: bool,
    ) -> Option<StradaSotto> {
        let (cx, cz) = self.griglia.cella_di(x, z);
        let mut migliore: Option<StradaSotto> = None;
        // per ogni carreggiata sullo stesso piano: numero, distanza, quota, grado
        let mut sovrapposte = [(0u32, 0.0f64, 0.0f64, 0i32); SOVRAPPOSTE];
        let mut quante = 0;
        // il pezzo scelto finisce prima del punto: lo copre solo con la sua testa rotonda
        let mut migliore_testa = false;
        for ix in cx - 1..=cx + 1 {
            for iz in cz - 1..=cz + 1 {
                for &pezzo in self.griglia.voci((ix, iz)) {
                    let i = pezzo as usize;
                    let q = self.vicino(i, x, z);
                    let larghezza = self.larghezze[i].max(self.larghezze[i + 1]);
                    let (dx, dz) = (x - q.p[0], z - q.p[1]);
                    let raggio = larghezza / 2.0 + 0.5;
                    // scarto veloce (con un filo di margine), poi il conto preciso
                    if dx * dx + dz * dz > raggio * raggio + 1e-6 {
                        continue;
                    }
                    let distanza = hypot(dx, dz);
                    if distanza > raggio {
                        continue;
                    }
                    let s = self.di_chi[i];
                    let info = &self.strade[s as usize];
                    let quota = self.quota(i, q.t);
                    let differenza = (quota - y).abs();
                    if dettaglio && !info.galleria && !info.ponte && differenza < 1.5 {
                        match sovrapposte[..quante].iter_mut().find(|c| c.0 == s) {
                            Some(c) if distanza < c.1 => *c = (s, distanza, quota, info.grado),
                            Some(_) => {}
                            None if quante < SOVRAPPOSTE => {
                                sovrapposte[quante] = (s, distanza, quota, info.grado);
                                quante += 1;
                            }
                            None => {}
                        }
                    }
                    let testa = imbocchi && self.oltre_la_fine(i, x, z);
                    let meglio = migliore.as_ref().is_none_or(|m| {
                        // due strade sullo stesso piano (incrocio): vale la più importante
                        let stesso_piano = differenza < 1.5 && m.differenza < 1.5;
                        // Imbocco di un ponte o di una galleria in pendenza: la strada che lì finisce sporge piatta di qualche metro e, se è più
                        // importante, li coprirebbe con un gradino. Vale quella che passa davvero sotto il punto.
                        if stesso_piano
                            && imbocchi
                            && m.numero != Some(s)
                            && (info.ponte || info.galleria || m.ponte || m.galleria)
                            && testa != migliore_testa
                        {
                            return migliore_testa;
                        }
                        if stesso_piano && dettaglio && m.numero == Some(s) {
                            distanza < m.distanza
                        } else if stesso_piano {
                            info.grado < m.grado
                        } else {
                            differenza < m.differenza
                        }
                    });
                    if meglio {
                        migliore_testa = testa;
                        migliore = Some(StradaSotto {
                            numero: Some(s),
                            distanza,
                            larghezza,
                            grado: info.grado,
                            y: quota,
                            galleria: info.galleria,
                            ponte: info.ponte,
                            differenza,
                            direzione: q.verso,
                            superficie: info.superficie,
                        });
                    }
                }
            }
        }
        if let Some(m) = &mut migliore
            && quante > 1
            && m.differenza < 1.5
            && !m.galleria
            && !m.ponte
        {
            // una laterale che sale entra nella carreggiata principale: sul bordo le due quote si raccordano in 1,5 m
            let altra = sovrapposte[..quante]
                .iter()
                .filter(|c| Some(c.0) != m.numero)
                .min_by_key(|c| c.3);
            if let Some(altra) = altra {
                let peso = ((m.larghezza / 2.0 + 0.5 - m.distanza) / 1.5).clamp(0.0, 1.0);
                m.y = altra.2 + (m.y - altra.2) * peso;
                m.differenza = (m.y - y).abs();
            }
        }
        migliore
    }

    /// Via pedonale o pontile sotto il punto: (numero, risultato). Vale per l'elenco delle pedonali.
    pub fn pedonale_sotto(&self, x: f64, z: f64, y: f64) -> Option<(u32, StradaSotto)> {
        let mut migliore: Option<(u32, StradaSotto, bool)> = None;
        for &pezzo in self.griglia.qui(x, z) {
            let i = pezzo as usize;
            let q = self.vicino(i, x, z);
            if q.lungo == 0.0 {
                continue;
            }
            let larghezza = self.larghezze[i] + (self.larghezze[i + 1] - self.larghezze[i]) * q.t;
            let distanza = hypot(x - q.p[0], z - q.p[1]);
            if distanza > larghezza / 2.0 + 0.1 {
                continue;
            }
            let s = self.di_chi[i];
            let info = &self.strade[s as usize];
            let quota = self.quota(i, q.t);
            let differenza = (quota - y).abs();
            // dove due vie si toccano vale quella con il centro più vicino, e la passeggiata vince sui pontili che ci si
            // attaccano; una via a un'altra altezza non conta
            if let Some((_, m, pontile)) = &migliore {
                if differenza > 1.5 && m.differenza < 1.5 {
                    continue;
                }
                let altro_piano = m.differenza > 1.5 && differenza < 1.5;
                let peggio = if *pontile == info.pontile {
                    distanza >= m.distanza
                } else {
                    info.pontile
                };
                if !altro_piano && peggio {
                    continue;
                }
            }
            migliore = Some((
                s,
                StradaSotto {
                    numero: None,
                    distanza,
                    larghezza,
                    grado: i32::MAX,
                    y: quota,
                    galleria: false,
                    ponte: false,
                    differenza,
                    direzione: q.verso,
                    superficie: info.superficie,
                },
                info.pontile,
            ));
        }
        migliore.map(|(s, m, _)| (s, m))
    }

    /// Punto dei dati più vicino, per la partenza e il tasto R. Non si riparte sugli spartitraffico.
    /// (Come nella 0.18.0 si può ripartire dentro una galleria.)
    pub fn punto_vicino(&self, x: f64, z: f64) -> Option<PuntoStrada> {
        let mut migliore = None;
        let mut minima = f64::INFINITY;
        for (n, s) in self.strade.iter().enumerate() {
            if s.riempimento {
                continue;
            }
            let fine = self
                .strade
                .get(n + 1)
                .map_or(self.punti.len(), |d| d.inizio as usize);
            for due in self.punti[s.inizio as usize..fine].windows(2) {
                let (a, b) = (due[0], due[1]);
                let distanza = hypot(a[0] - x, a[2] - z);
                if distanza < minima {
                    minima = distanza;
                    migliore = Some(PuntoStrada {
                        posizione: a,
                        direzione: [b[0] - a[0], b[2] - a[2]],
                    });
                }
            }
        }
        migliore
    }

    /// Strada più vicina entro `raggio` metri.
    pub fn vicina(&self, x: f64, z: f64, raggio: f64) -> Option<StradaVicina> {
        let celle = (raggio / CELLA).ceil() as i32;
        let (cx, cz) = self.griglia.cella_di(x, z);
        let mut migliore: Option<StradaVicina> = None;
        for ix in cx - celle..=cx + celle {
            for iz in cz - celle..=cz + celle {
                for &pezzo in self.griglia.voci((ix, iz)) {
                    let i = pezzo as usize;
                    let q = self.vicino(i, x, z);
                    let distanza = hypot(x - q.p[0], z - q.p[1]);
                    if distanza > raggio || migliore.is_some_and(|m| distanza >= m.distanza) {
                        continue;
                    }
                    let s = self.di_chi[i];
                    let info = &self.strade[s as usize];
                    let lunghezza = if q.lungo > 0.0 { q.lungo.sqrt() } else { 1.0 };
                    migliore = Some(StradaVicina {
                        posizione: [q.p[0], self.quota(i, q.t), q.p[1]],
                        direzione: [q.verso[0] / lunghezza, q.verso[1] / lunghezza],
                        larghezza: self.larghezze[i].max(self.larghezze[i + 1]),
                        distanza,
                        galleria: info.galleria,
                        ponte: info.ponte,
                        indice: s,
                        segmento: pezzo - info.inizio,
                        t: q.t,
                    });
                }
            }
        }
        migliore
    }
}
