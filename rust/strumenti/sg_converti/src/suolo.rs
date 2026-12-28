//! Maschere del suolo per cella da 4 m: bosco, uso del suolo, imbocchi delle gallerie.

use crate::acque::segna_vicini;
use crate::asfalto::campiona;
use crate::forme::{Maglia, riempi};
use crate::griglia::Griglia;
use sg_dati::coord::IdTassello;
use sg_dati::formato::{MASCHERA_LATO, PASSO_QUOTE, Regione, Uso};

/// Griglia del bosco dei dati (0 o 1 per punto), con la stessa forma del terreno originale.
pub struct Bosco {
    pub colonne: usize,
    pub righe: usize,
    pub passo: f64,
    pub x0: f64,
    pub z0: f64,
    pub valori: Vec<u8>,
}

impl Bosco {
    /// Quanto bosco c'è attorno al punto, da 0 a 255 (media dei quattro punti vicini: il margine del bosco è sfumato).
    pub fn qui(&self, x: f64, z: f64) -> u8 {
        let u = ((x - self.x0) / self.passo).clamp(0.0, self.colonne as f64 - 1.001);
        let v = ((z - self.z0) / self.passo).clamp(0.0, self.righe as f64 - 1.001);
        let (c, r) = (u as usize, v as usize);
        // arrotondato al milionesimo: due regioni contano da origini diverse, il risultato deve essere lo stesso
        let frazione = |v: f64| (v * 1e6).round() / 1e6;
        let (fx, fz) = (frazione(u - c as f64), frazione(v - r as f64));
        let q = |c: usize, r: usize| f64::from(self.valori[r * self.colonne + c].min(1));
        let sopra = q(c, r) * (1.0 - fx) + q(c + 1, r) * fx;
        let sotto = q(c, r + 1) * (1.0 - fx) + q(c + 1, r + 1) * fx;
        ((sopra * (1.0 - fz) + sotto * fz) * 255.0).round() as u8
    }
}

/// Maschere di tutta la regione, una casella per cella da 4 m.
pub struct Suolo {
    pub maglia: Maglia,
    pub bosco: Vec<u8>,
    pub uso: Vec<u8>,
    pub fori: Vec<bool>,
}

fn uso_di(tipo: &str) -> Option<Uso> {
    Some(match tipo {
        "parco" => Uso::Parco,
        "prato" => Uso::Prato,
        "sport" => Uso::Sport,
        "cimitero" => Uso::Cimitero,
        "residenziale" => Uso::Residenziale,
        "commerciale" => Uso::Commerciale,
        "industriale" => Uso::Industriale,
        _ => return None,
    })
}

/// Oltre questa pendenza (45 gradi), senza bosco, è roccia: la stessa soglia dei colori calcolati della 0.18.0.
const PENDENZA_ROCCIA: f64 = 1.0;

impl Suolo {
    pub fn calcola(
        vere: &Griglia,
        appoggiate: &Griglia,
        regione: &Regione,
        bosco: Option<&Bosco>,
    ) -> Self {
        let maglia = Maglia {
            colonne: vere.colonne - 1,
            righe: vere.righe - 1,
            x0: vere.x0 + PASSO_QUOTE / 2.0,
            z0: vere.z0 + PASSO_QUOTE / 2.0,
            passo: PASSO_QUOTE,
        };
        let n = maglia.punti();
        let mut alberi: Vec<u8> = match bosco {
            Some(b) => (0..n)
                .map(|i| {
                    let (x, z) = maglia.dove(i);
                    b.qui(x, z)
                })
                .collect(),
            None => vec![0; n],
        };
        let mut uso = vec![Uso::Naturale as u8; n];
        // dal meno al più importante: chi viene dopo copre chi viene prima
        for tipo in ["residenziale", "industriale", "commerciale"] {
            aree(&maglia, regione, tipo, &mut uso);
        }
        let metri = |i: usize| vere.quote[i] as f64 / crate::griglia::UNITA;
        for i in 0..n {
            let (c, r) = (i % maglia.colonne, i / maglia.colonne);
            let k = r * vere.colonne + c;
            let (no, ne, so, se) = (
                metri(k),
                metri(k + 1),
                metri(k + vere.colonne),
                metri(k + vere.colonne + 1),
            );
            let gx = (ne + se - no - so) / (2.0 * PASSO_QUOTE);
            let gz = (so + se - no - ne) / (2.0 * PASSO_QUOTE);
            // nei quartieri un gradino ripido è un muro o una terrazza, non roccia
            if gx.hypot(gz) > PENDENZA_ROCCIA && alberi[i] < 128 && uso[i] == Uso::Naturale as u8 {
                uso[i] = Uso::Roccia as u8;
            }
        }
        for tipo in ["prato", "parco", "cimitero", "sport"] {
            aree(&maglia, regione, tipo, &mut uso);
        }
        for f in regione.fiumi.iter().filter(|f| f.larghezza >= 6.0) {
            for p in f.punti.windows(2) {
                segna_vicini(&maglia, p[0], p[1], f.larghezza as f64 / 2.0, |i| {
                    uso[i] = Uso::Acqua as u8;
                });
            }
        }
        for s in &regione.specchi {
            riempi(&maglia, &s.contorno, &s.buchi, |i| {
                uso[i] = Uso::Acqua as u8
            });
        }
        for (a, u) in alberi.iter_mut().zip(&uso) {
            if *u == Uso::Acqua as u8 {
                *a = 0;
            }
        }
        for p in &regione.piazze {
            for t in p.indici.as_chunks::<3>().0.iter() {
                let v = [t[0], t[1], t[2]].map(|k| {
                    let q = p.vertici[k as usize];
                    [q[0], q[2]]
                });
                riempi(&maglia, &v, &[], |i| uso[i] = Uso::Piazza as u8);
            }
        }
        Self {
            fori: imbocchi(&maglia, appoggiate, regione),
            maglia,
            bosco: alberi,
            uso,
        }
    }

    /// Bosco, uso e fori di un tassello.
    pub fn tassello(&self, id: IdTassello) -> (Vec<u8>, Vec<u8>, Vec<u16>) {
        let (x, z) = id.angolo();
        let c0 = ((x - self.maglia.x0) / PASSO_QUOTE).round() as usize;
        let r0 = ((z - self.maglia.z0) / PASSO_QUOTE).round() as usize;
        let mut ris = (Vec::new(), Vec::new(), Vec::new());
        for r in 0..MASCHERA_LATO {
            let i = (r0 + r) * self.maglia.colonne + c0;
            ris.0.extend_from_slice(&self.bosco[i..i + MASCHERA_LATO]);
            ris.1.extend_from_slice(&self.uso[i..i + MASCHERA_LATO]);
            for c in 0..MASCHERA_LATO {
                if self.fori[i + c] {
                    ris.2.push((r * MASCHERA_LATO + c) as u16);
                }
            }
        }
        ris
    }
}

fn aree(maglia: &Maglia, regione: &Regione, tipo: &str, uso: &mut [u8]) {
    let Some(codice) = uso_di(tipo) else {
        return;
    };
    for a in regione.aree.iter().filter(|a| a.tipo == tipo) {
        riempi(maglia, &a.contorno, &a.buchi, |i| uso[i] = codice as u8);
    }
}

/// Altezza della volta di una galleria normale (metri).
const VOLTA: f64 = 5.0;

/// Celle dove la superficie del terreno taglia il tubo di una galleria (tra il fondo stradale e la volta).
fn imbocchi(maglia: &Maglia, terreno: &Griglia, regione: &Regione) -> Vec<bool> {
    let mut fori = vec![false; maglia.punti()];
    for s in regione.strade.iter().filter(|s| s.galleria) {
        let volta = if s.volta > 0.0 { s.volta as f64 } else { VOLTA };
        campiona(s, |x, y, z| {
            let (Some((c, r, _, _)), Some(t)) = (terreno.cella(x, z), terreno.altezza(x, z)) else {
                return;
            };
            if t > y - 0.1 && t < y + volta {
                fori[r * maglia.colonne + c] = true;
            }
        });
    }
    fori
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_dati::formato::{Area, Strada};

    #[test]
    fn uso_del_suolo_e_imbocchi() {
        let n = 126;
        // piano a 100 m fino a x = 250, poi una parete ripida
        let metri: Vec<f32> = (0..n * n)
            .map(|i| 100.0 + (((i % n) as f32 * 4.0 - 250.0) * 1.5).max(0.0))
            .collect();
        let g = Griglia::da_metri(n, n, 0.0, 0.0, &metri).unwrap();
        let quadrato = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        let area = |tipo: &str, a, b| Area {
            tipo: tipo.into(),
            contorno: quadrato(a, b),
            ..Default::default()
        };
        let regione = Regione {
            aree: vec![
                area("sport", 40.0, 80.0),
                area("prato", 0.0, 200.0),
                area("residenziale", 0.0, 240.0),
            ],
            strade: vec![Strada {
                galleria: true,
                larghezza: 6.0,
                punti: vec![[240.0, 100.0, 300.0], [400.0, 100.0, 300.0]],
                ..Default::default()
            }],
            ..Default::default()
        };
        let s = Suolo::calcola(&g, &g, &regione, None);
        let (_, uso, fori) = s.tassello(IdTassello::new(0, 0));
        let qui = |x: usize, z: usize| uso[z / 4 * MASCHERA_LATO + x / 4];
        assert_eq!(qui(60, 60), Uso::Sport as u8);
        assert_eq!(qui(120, 60), Uso::Prato as u8);
        assert_eq!(qui(220, 60), Uso::Residenziale as u8);
        assert_eq!(qui(300, 60), Uso::Roccia as u8);
        assert_eq!(qui(244, 300), Uso::Naturale as u8);
        assert!(!fori.is_empty() && fori.len() < 20);
        assert!(fori.iter().all(|&k| {
            let c = k as usize % MASCHERA_LATO;
            (60..=64).contains(&c)
        }));
    }
}
