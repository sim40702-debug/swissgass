//! Scheletro pesato di un contorno: i lati si spostano verso l'interno, ognuno con la sua velocità, e lasciano le falde
//! del tetto. Un lato fermo (velocità 0) è un timpano. Il tempo di arrivo di un punto è la sua altezza divisa la pendenza.
//!
//! I casi con più eventi nello stesso istante (rettangoli, piante a L) si evitano spostando i punti di un paio di
//! millimetri. Se qualcosa non torna (l'area delle falde deve essere quella del contorno) si risponde `None` e chi
//! chiama usa un tetto più semplice: mai un buco.

use crate::caso::Caso;
use glam::DVec2;

/// La falda di un lato: contorno in pianta e tempo di ogni punto.
#[derive(Clone, Debug)]
pub struct Falda {
    pub lato: usize,
    pub punti: Vec<(DVec2, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Scheletro {
    pub falde: Vec<Falda>,
    /// Contorni piatti rimasti in cima quando ci si ferma prima della fine.
    pub cime: Vec<Vec<DVec2>>,
    /// Spigoli tra due falde: punti con il loro tempo e i due lati.
    pub spigoli: Vec<([(DVec2, f64); 2], [usize; 2])>,
    pub tempo: f64,
}

struct Nodo {
    p: DVec2,
    t: f64,
    v: DVec2,
    /// Lato che arriva e lato che parte.
    da: usize,
    a: usize,
    punto: usize,
}

struct Arco {
    punti: [usize; 2],
    lati: [usize; 2],
}

struct Conti {
    norm: Vec<DVec2>,
    dir: Vec<DVec2>,
    primo: Vec<DVec2>,
    vel: Vec<f64>,
    punti: Vec<(DVec2, f64)>,
    archi: Vec<Arco>,
}

impl Conti {
    fn velocita(&self, da: usize, a: usize) -> Option<DVec2> {
        let (n, m) = (self.norm[da], self.norm[a]);
        let det = n.perp_dot(m);
        let (w, z) = (self.vel[da], self.vel[a]);
        if det.abs() < 1e-7 {
            return (n.dot(m) > 0.0 && (w - z).abs() < 1e-6).then(|| n * w);
        }
        Some(DVec2::new(w * m.y - z * n.y, n.x * z - m.x * w) / det)
    }
    fn nodo(&mut self, p: DVec2, t: f64, da: usize, a: usize) -> Option<Nodo> {
        self.punti.push((p, t));
        Some(Nodo {
            p,
            t,
            v: self.velocita(da, a)?,
            da,
            a,
            punto: self.punti.len() - 1,
        })
    }
    fn chiudi(&mut self, n: &Nodo, punto: usize) {
        self.archi.push(Arco {
            punti: [n.punto, punto],
            lati: [n.da, n.a],
        });
    }
}

fn area(p: &[DVec2]) -> f64 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f64>()
        / 2.0
}

enum Evento {
    Lato {
        giro: usize,
        nodo: usize,
    },
    Taglio {
        giro: usize,
        nodo: usize,
        contro: usize,
    },
}

/// `contorno` semplice e in senso positivo (area > 0 in x, z). `vel[i]` = velocità del lato dal punto i al punto i + 1.
pub fn scheletro(contorno: &[DVec2], vel: &[f64], fermo: f64) -> Option<Scheletro> {
    let n = contorno.len();
    if n < 3 || vel.len() != n || area(contorno) < 0.5 {
        return None;
    }
    let mut c = Caso::nuovo((contorno[0].x * 100.0) as i64 as u64 ^ ((n as u64) << 40));
    let mut trema = || c.tra(-0.0016, 0.0016) as f64;
    let p: Vec<DVec2> = contorno
        .iter()
        .map(|q| *q + DVec2::new(trema(), trema()))
        .collect();
    let dir: Vec<DVec2> = (0..n)
        .map(|i| (p[(i + 1) % n] - p[i]).normalize_or(DVec2::X))
        .collect();
    let mut k = Conti {
        norm: dir.iter().map(|d| DVec2::new(-d.y, d.x)).collect(),
        dir,
        primo: p.clone(),
        vel: vel.to_vec(),
        punti: Vec::with_capacity(n * 3),
        archi: Vec::with_capacity(n * 3),
    };
    let mut primo_giro = Vec::with_capacity(n);
    for (i, q) in p.iter().enumerate() {
        primo_giro.push(k.nodo(*q, 0.0, (i + n - 1) % n, i)?);
    }
    let mut giri = vec![primo_giro];
    let mut ora = 0.0;
    let qui = |a: &Nodo, t: f64| a.p + a.v * (t - a.t);
    for _ in 0..n * 6 {
        giri.retain(|g| !g.is_empty());
        if giri.is_empty() {
            break;
        }
        let mut primo: Option<(f64, Evento)> = None;
        for (gi, g) in giri.iter().enumerate() {
            let m = g.len();
            for i in 0..m {
                let (a, b) = (&g[i], &g[(i + 1) % m]);
                let d = k.dir[a.a];
                let lungo = (qui(b, ora) - qui(a, ora)).dot(d);
                let cala = (b.v - a.v).dot(d);
                if cala < -1e-9 {
                    let t = ora + (lungo / -cala).max(0.0);
                    if primo.as_ref().is_none_or(|e| t < e.0) {
                        primo = Some((t, Evento::Lato { giro: gi, nodo: i }));
                    }
                }
                // punto rientrante: può andare a sbattere contro un altro lato e dividere il contorno
                if m > 3 && k.dir[a.da].perp_dot(k.dir[a.a]) < -1e-6 {
                    for j in 0..m {
                        let (x, y) = (&g[j], &g[(j + 1) % m]);
                        let e = x.a;
                        if j == i || (j + 1) % m == i || e == a.da || e == a.a {
                            continue;
                        }
                        let verso = a.v.dot(k.norm[e]) - k.vel[e];
                        if verso > -1e-9 {
                            continue;
                        }
                        let dist = (qui(a, ora) - k.primo[e]).dot(k.norm[e]) - k.vel[e] * ora;
                        if dist < -1e-4 {
                            continue;
                        }
                        let t = ora + dist.max(0.0) / -verso;
                        if primo.as_ref().is_some_and(|q| t >= q.0) {
                            continue;
                        }
                        let q = qui(a, t);
                        let (s0, s1) =
                            ((q - qui(x, t)).dot(k.dir[e]), (qui(y, t) - q).dot(k.dir[e]));
                        if s0 > -1e-4 && s1 > -1e-4 {
                            primo = Some((
                                t,
                                Evento::Taglio {
                                    giro: gi,
                                    nodo: i,
                                    contro: j,
                                },
                            ));
                        }
                    }
                }
            }
        }
        let (t, evento) = primo?;
        if t > fermo {
            break;
        }
        ora = t;
        let (gi, mut nuovi) = match evento {
            Evento::Lato { giro, nodo } => {
                let mut g = std::mem::take(&mut giri[giro]);
                let m = g.len();
                let (i, j) = (nodo, (nodo + 1) % m);
                let q = (qui(&g[i], t) + qui(&g[j], t)) / 2.0;
                let nuovo = k.nodo(q, t, g[i].da, g[j].a);
                let punto = k.punti.len() - 1;
                k.chiudi(&g[i], punto);
                k.chiudi(&g[j], punto);
                if m == 3 {
                    // resta un solo altro nodo: il colmo va da qui a lui
                    let altro = &g[3 - i - j];
                    let r = qui(altro, t);
                    k.punti.push((r, t));
                    let fine = k.punti.len() - 1;
                    k.chiudi(altro, fine);
                    k.archi.push(Arco {
                        punti: [punto, fine],
                        lati: [altro.da, altro.a],
                    });
                    (giro, vec![])
                } else {
                    g[i] = nuovo?;
                    g.remove(j);
                    (giro, vec![g])
                }
            }
            Evento::Taglio { giro, nodo, contro } => {
                let mut g = std::mem::take(&mut giri[giro]);
                g.rotate_left(nodo);
                let m = g.len();
                let j = (contro + m - nodo) % m;
                let e = g[j].a;
                let q = qui(&g[0], t);
                let destro = k.nodo(q, t, e, g[0].a)?;
                let mut sinistro = k.nodo(q, t, g[0].da, e)?;
                // lo stesso posto deve essere lo stesso punto
                sinistro.punto = destro.punto;
                k.chiudi(&g[0], destro.punto);
                let resto = g.split_off(j + 1);
                let mut uno = vec![destro];
                uno.extend(g.into_iter().skip(1));
                let mut due = vec![sinistro];
                due.extend(resto);
                (giro, vec![uno, due])
            }
        };
        // un giro di due nodi è già un colmo
        nuovi.retain(|g| {
            if g.len() > 2 {
                return true;
            }
            if let [a, b] = &g[..] {
                k.punti.push((qui(a, t), t));
                let x = k.punti.len() - 1;
                k.punti.push((qui(b, t), t));
                let y = x + 1;
                k.chiudi(a, x);
                k.chiudi(b, y);
                k.archi.push(Arco {
                    punti: [x, y],
                    lati: [a.da, a.a],
                });
            }
            false
        });
        giri.swap_remove(gi);
        giri.extend(nuovi);
    }
    giri.retain(|g| !g.is_empty());
    let mut ris = Scheletro {
        tempo: ora,
        ..Default::default()
    };
    if !giri.is_empty() {
        if !fermo.is_finite() {
            return None;
        }
        ris.tempo = fermo;
        for g in &giri {
            let da = k.punti.len();
            for a in g {
                k.punti.push((qui(a, fermo), fermo));
            }
            for (i, a) in g.iter().enumerate() {
                k.chiudi(a, da + i);
                k.archi.push(Arco {
                    punti: [da + i, da + (i + 1) % g.len()],
                    lati: [a.a, usize::MAX],
                });
            }
            ris.cime.push(g.iter().map(|a| qui(a, fermo)).collect());
        }
    }
    // le falde: si parte dalla fine del lato e si seguono gli archi fino al suo inizio
    let mut per_lato: Vec<Vec<[usize; 2]>> = vec![Vec::new(); n];
    for a in &k.archi {
        for l in a.lati {
            if l < n {
                per_lato[l].push(a.punti);
            }
        }
    }
    let mut somma = ris.cime.iter().map(|c| area(c)).sum::<f64>();
    for (i, archi) in per_lato.iter_mut().enumerate() {
        let fine = i;
        let mut punti = vec![k.punti[i], k.punti[(i + 1) % n]];
        let mut adesso = (i + 1) % n;
        while adesso != fine {
            let j = archi.iter().position(|a| a.contains(&adesso))?;
            let a = archi.swap_remove(j);
            adesso = if a[0] == adesso { a[1] } else { a[0] };
            punti.push(k.punti[adesso]);
        }
        punti.pop();
        punti.dedup_by(|a, b| a.0.distance(b.0) < 1e-3 && (a.1 - b.1).abs() < 1e-2);
        if vel[i] > 0.0 {
            let pianta: Vec<DVec2> = punti.iter().map(|q| q.0).collect();
            let a = area(&pianta);
            if a < -0.05 {
                return None;
            }
            somma += a;
        }
        ris.falde.push(Falda { lato: i, punti });
    }
    ris.spigoli = k
        .archi
        .iter()
        .filter(|a| a.lati[1] < n && k.punti[a.punti[0]].0.distance(k.punti[a.punti[1]].0) > 0.05)
        .map(|a| (a.punti.map(|i| k.punti[i]), a.lati))
        .collect();
    let voluta = area(&p);
    ((somma - voluta).abs() < 0.02 * voluta + 0.05).then_some(ris)
}

#[cfg(test)]
mod prove {
    use super::*;

    fn v(p: &[(f64, f64)]) -> Vec<DVec2> {
        p.iter().map(|q| DVec2::new(q.0, q.1)).collect()
    }

    #[test]
    fn rettangolo_a_padiglione_e_a_due_falde() {
        let r = v(&[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]);
        let s = scheletro(&r, &[1.0; 4], f64::INFINITY).unwrap();
        assert!((s.tempo - 4.0).abs() < 0.01, "{}", s.tempo);
        assert_eq!(s.falde.len(), 4);
        // due falde: i lati corti sono timpani
        let s = scheletro(&r, &[1.0, 0.0, 1.0, 0.0], f64::INFINITY).unwrap();
        assert!((s.tempo - 4.0).abs() < 0.01);
        let lunga = |l: usize| {
            let p: Vec<DVec2> = s.falde[l].punti.iter().map(|q| q.0).collect();
            area(&p)
        };
        assert!((lunga(0) - 48.0).abs() < 0.2 && (lunga(2) - 48.0).abs() < 0.2);
    }

    #[test]
    fn quadrato_triangolo_e_l() {
        for r in [
            v(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]),
            v(&[(0.0, 0.0), (10.0, 0.0), (3.0, 7.0)]),
            v(&[
                (0.0, 0.0),
                (20.0, 0.0),
                (20.0, 8.0),
                (8.0, 8.0),
                (8.0, 18.0),
                (0.0, 18.0),
            ]),
            v(&[
                (0.0, 0.0),
                (20.0, 0.0),
                (20.0, 18.0),
                (13.0, 18.0),
                (13.0, 7.0),
                (7.0, 7.0),
                (7.0, 18.0),
                (0.0, 18.0),
            ]),
        ] {
            let s = scheletro(&r, &vec![1.0; r.len()], f64::INFINITY).unwrap();
            assert_eq!(s.falde.len(), r.len());
        }
    }

    #[test]
    fn ci_si_puo_fermare_prima() {
        let r = v(&[(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)]);
        let s = scheletro(&r, &[1.0; 4], 3.0).unwrap();
        assert_eq!(s.cime.len(), 1);
        assert!((area(&s.cime[0]) - 24.0 * 14.0).abs() < 1.0);
    }

    #[test]
    fn contorni_a_caso() {
        // stelle irregolari: quasi tutte devono riuscire, e nessuna deve bloccarsi
        let mut c = Caso::nuovo(5);
        let mut riusciti = 0;
        for _ in 0..400 {
            let n = 5 + c.intero(12);
            let r: Vec<DVec2> = (0..n)
                .map(|i| {
                    let a = i as f64 / n as f64 * std::f64::consts::TAU;
                    let l = c.tra(5.0, 12.0) as f64;
                    DVec2::new(a.cos(), a.sin()) * l
                })
                .collect();
            if scheletro(&r, &vec![1.0; n], f64::INFINITY).is_some() {
                riusciti += 1;
            }
        }
        assert!(riusciti > 370, "{riusciti}");
    }
}
