//! Poligoni su griglie: riempimento, distanze, contorni.

/// Una griglia regolare di punti: colonne, righe, primo punto, passo.
#[derive(Clone, Copy, Debug)]
pub struct Maglia {
    pub colonne: usize,
    pub righe: usize,
    pub x0: f64,
    pub z0: f64,
    pub passo: f64,
}

impl Maglia {
    pub fn punti(&self) -> usize {
        self.colonne * self.righe
    }
    pub fn dove(&self, i: usize) -> (f64, f64) {
        (
            self.x0 + (i % self.colonne) as f64 * self.passo,
            self.z0 + (i / self.colonne) as f64 * self.passo,
        )
    }
}

/// Chiama `f(indice)` per ogni punto della maglia dentro al poligono (regola pari/dispari, buchi compresi).
pub fn riempi(
    maglia: &Maglia,
    contorno: &[[f64; 2]],
    buchi: &[Vec<[f64; 2]>],
    mut f: impl FnMut(usize),
) {
    if contorno.len() < 3 {
        return;
    }
    let (mut alto, mut basso) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in contorno {
        alto = alto.min(p[1]);
        basso = basso.max(p[1]);
    }
    let r0 = ((alto - maglia.z0) / maglia.passo).ceil().max(0.0) as usize;
    let r1 = ((basso - maglia.z0) / maglia.passo)
        .floor()
        .min(maglia.righe as f64 - 1.0);
    if r1 < 0.0 {
        return;
    }
    let mut tagli = Vec::new();
    for r in r0..=r1 as usize {
        let z = maglia.z0 + r as f64 * maglia.passo;
        tagli.clear();
        for anello in std::iter::once(contorno).chain(buchi.iter().map(Vec::as_slice)) {
            for (i, a) in anello.iter().enumerate() {
                let b = anello[(i + 1) % anello.len()];
                if (a[1] > z) != (b[1] > z) {
                    tagli.push(a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]));
                }
            }
        }
        tagli.sort_by(f64::total_cmp);
        for coppia in tagli.as_chunks::<2>().0.iter() {
            let c0 = ((coppia[0] - maglia.x0) / maglia.passo).ceil().max(0.0) as usize;
            let c1 = ((coppia[1] - maglia.x0) / maglia.passo)
                .floor()
                .min(maglia.colonne as f64 - 1.0);
            if c1 < 0.0 {
                continue;
            }
            for c in c0..=c1 as usize {
                f(r * maglia.colonne + c);
            }
        }
    }
}

/// Distanza (in passi della maglia) di ogni punto acceso dal punto spento più vicino; 0 nei punti spenti.
/// I bordi della maglia non contano come spenti. Due passate con vettori: l'errore è sotto il 2 %.
pub fn distanza_dal_bordo(maschera: &[bool], colonne: usize) -> Vec<f32> {
    let righe = maschera.len() / colonne;
    const LONTANO: (i32, i32) = (20_000, 20_000);
    let mut v: Vec<(i32, i32)> = maschera
        .iter()
        .map(|&dentro| if dentro { LONTANO } else { (0, 0) })
        .collect();
    let lungo = |p: (i32, i32)| p.0 as i64 * p.0 as i64 + p.1 as i64 * p.1 as i64;
    let prova = |v: &mut [(i32, i32)], qui: usize, altro: usize, dc: i32, dr: i32| {
        let q = v[altro];
        let nuovo = (q.0 + dc, q.1 + dr);
        if lungo(nuovo) < lungo(v[qui]) {
            v[qui] = nuovo;
        }
    };
    for r in 0..righe {
        for c in 0..colonne {
            let i = r * colonne + c;
            if r > 0 {
                prova(&mut v, i, i - colonne, 0, 1);
                if c > 0 {
                    prova(&mut v, i, i - colonne - 1, 1, 1);
                }
                if c + 1 < colonne {
                    prova(&mut v, i, i - colonne + 1, 1, 1);
                }
            }
            if c > 0 {
                prova(&mut v, i, i - 1, 1, 0);
            }
        }
        for c in (0..colonne - 1).rev() {
            let i = r * colonne + c;
            prova(&mut v, i, i + 1, 1, 0);
        }
    }
    for r in (0..righe).rev() {
        for c in (0..colonne).rev() {
            let i = r * colonne + c;
            if r + 1 < righe {
                prova(&mut v, i, i + colonne, 0, 1);
                if c > 0 {
                    prova(&mut v, i, i + colonne - 1, 1, 1);
                }
                if c + 1 < colonne {
                    prova(&mut v, i, i + colonne + 1, 1, 1);
                }
            }
            if c + 1 < colonne {
                prova(&mut v, i, i + 1, 1, 0);
            }
        }
        for c in 1..colonne {
            let i = r * colonne + c;
            prova(&mut v, i, i - 1, 1, 0);
        }
    }
    v.into_iter()
        .map(|p| (lungo(p) as f64).sqrt() as f32)
        .collect()
}

/// Tiene solo i gruppi di punti accesi (vicini di lato) con almeno `minimo` punti.
pub fn togli_piccoli(maschera: &mut [bool], colonne: usize, minimo: usize) {
    let mut visti = vec![false; maschera.len()];
    let mut pila = Vec::new();
    let mut gruppo = Vec::new();
    for seme in 0..maschera.len() {
        if !maschera[seme] || visti[seme] {
            continue;
        }
        gruppo.clear();
        visti[seme] = true;
        pila.push(seme);
        while let Some(i) = pila.pop() {
            gruppo.push(i);
            let c = i % colonne;
            let vicini = [
                (c > 0).then(|| i - 1),
                (c + 1 < colonne).then_some(i + 1),
                i.checked_sub(colonne),
                Some(i + colonne).filter(|&j| j < maschera.len()),
            ];
            for j in vicini.into_iter().flatten() {
                if maschera[j] && !visti[j] {
                    visti[j] = true;
                    pila.push(j);
                }
            }
        }
        if gruppo.len() < minimo {
            for &i in &gruppo {
                maschera[i] = false;
            }
        }
    }
}

pub fn area(anello: &[[f64; 2]]) -> f64 {
    let n = anello.len();
    (0..n)
        .map(|i| {
            let (a, b) = (anello[i], anello[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

pub fn dentro(anello: &[[f64; 2]], x: f64, z: f64) -> bool {
    let n = anello.len();
    let mut si = false;
    for i in 0..n {
        let (a, b) = (anello[i], anello[(i + 1) % n]);
        if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
            si = !si;
        }
    }
    si
}

/// Contorni della zona dove `campo(indice) < 0`, come anelli chiusi (marching squares con interpolazione).
/// Fuori dalla maglia il campo vale "terra", quindi gli anelli si chiudono lungo il bordo.
pub fn contorni(maglia: &Maglia, campo: impl Fn(usize) -> f64) -> Vec<Vec<[f64; 2]>> {
    use std::collections::BTreeMap;
    let (w, h) = (maglia.colonne as i64, maglia.righe as i64);
    let valore = |c: i64, r: i64| {
        if c < 0 || r < 0 || c >= w || r >= h {
            1.0
        } else {
            campo((r * w + c) as usize)
        }
    };
    // un lato della cella ha un nome unico: (colonna, riga, verticale?)
    type Lato = (i64, i64, bool);
    let mut dopo: BTreeMap<Lato, Vec<Lato>> = BTreeMap::new();
    for r in -1..h {
        for c in -1..w {
            let v = [
                valore(c, r),
                valore(c + 1, r),
                valore(c + 1, r + 1),
                valore(c, r + 1),
            ];
            let codice = (0..4).fold(0, |k, i| k | (usize::from(v[i] < 0.0) << i));
            if codice == 0 || codice == 15 {
                continue;
            }
            let (n, e, s, o) = (
                (c, r, false),
                (c + 1, r, true),
                (c, r + 1, false),
                (c, r, true),
            );
            // l'acqua resta sempre dalla stessa parte del verso di percorrenza
            let segmenti: &[(Lato, Lato)] = &match codice {
                1 => vec![(o, n)],
                2 => vec![(n, e)],
                3 => vec![(o, e)],
                4 => vec![(e, s)],
                5 => vec![(o, n), (e, s)],
                6 => vec![(n, s)],
                7 => vec![(o, s)],
                8 => vec![(s, o)],
                9 => vec![(s, n)],
                10 => vec![(n, e), (s, o)],
                11 => vec![(s, e)],
                12 => vec![(e, o)],
                13 => vec![(e, n)],
                _ => vec![(n, o)],
            };
            for &(a, b) in segmenti {
                dopo.entry(a).or_default().push(b);
            }
        }
    }
    let punto = |l: Lato| {
        let (c, r, verticale) = l;
        let (a, b) = (
            valore(c, r),
            if verticale {
                valore(c, r + 1)
            } else {
                valore(c + 1, r)
            },
        );
        let t = if a == b {
            0.5
        } else {
            (a / (a - b)).clamp(0.0, 1.0)
        };
        let (dx, dz) = if verticale { (0.0, t) } else { (t, 0.0) };
        [
            maglia.x0 + (c as f64 + dx).clamp(0.0, w as f64 - 1.0) * maglia.passo,
            maglia.z0 + (r as f64 + dz).clamp(0.0, h as f64 - 1.0) * maglia.passo,
        ]
    };
    let mut anelli = Vec::new();
    while let Some((&inizio, _)) = dopo.first_key_value() {
        let mut anello = Vec::new();
        let mut qui = inizio;
        while let Some(uscite) = dopo.get_mut(&qui) {
            let prossimo = uscite.pop();
            if uscite.is_empty() {
                dopo.remove(&qui);
            }
            anello.push(punto(qui));
            match prossimo {
                Some(p) if p != inizio => qui = p,
                _ => break,
            }
        }
        anello.dedup();
        if anello.len() >= 3 {
            anelli.push(anello);
        }
    }
    anelli
}

/// Douglas-Peucker su un anello chiuso: toglie i punti che spostano il contorno di meno di `scarto` metri.
pub fn semplifica(anello: &[[f64; 2]], scarto: f64) -> Vec<[f64; 2]> {
    let n = anello.len();
    if n < 5 {
        return anello.to_vec();
    }
    let d2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let opposto = (1..n)
        .max_by(|&i, &j| d2(anello[0], anello[i]).total_cmp(&d2(anello[0], anello[j])))
        .unwrap_or(n / 2);
    let mut tieni = vec![false; n + 1];
    tieni[0] = true;
    tieni[opposto] = true;
    let mut pila = vec![(0usize, opposto), (opposto, n)];
    while let Some((a, b)) = pila.pop() {
        let (pa, pb) = (anello[a], anello[b % n]);
        let l = d2(pa, pb);
        let mut peggio = (0.0, 0);
        for (i, p) in anello.iter().enumerate().take(b).skip(a + 1) {
            let t = if l > 0.0 {
                (((p[0] - pa[0]) * (pb[0] - pa[0]) + (p[1] - pa[1]) * (pb[1] - pa[1])) / l)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
            let d = d2(*p, q);
            if d > peggio.0 {
                peggio = (d, i);
            }
        }
        if peggio.0 > scarto * scarto {
            tieni[peggio.1] = true;
            pila.push((a, peggio.1));
            pila.push((peggio.1, b));
        }
    }
    (0..n).filter(|&i| tieni[i]).map(|i| anello[i]).collect()
}

#[cfg(test)]
mod prove {
    use super::*;

    const MAGLIA: Maglia = Maglia {
        colonne: 60,
        righe: 50,
        x0: -20.0,
        z0: 10.0,
        passo: 2.0,
    };

    #[test]
    fn riempimento_con_un_buco() {
        let quadrato =
            |a: f64, b: f64| vec![[a, a + 30.0], [b, a + 30.0], [b, b + 30.0], [a, b + 30.0]];
        let mut quanti = 0;
        riempi(
            &MAGLIA,
            &quadrato(1.0, 41.0),
            &[quadrato(11.0, 21.0)],
            |i| {
                let (x, z) = MAGLIA.dove(i);
                assert!(x > 1.0 && x < 41.0 && z > 31.0 && z < 71.0);
                assert!(!(x > 11.0 && x < 21.0 && z > 41.0 && z < 51.0));
                quanti += 1;
            },
        );
        assert_eq!(quanti, 20 * 20 - 5 * 5);
    }

    #[test]
    fn contorno_di_un_lago_con_un_isola() {
        let campo = |i: usize| {
            let (x, z) = MAGLIA.dove(i);
            let d = (x - 40.0).hypot(z - 60.0);
            (8.0 - d).max(d - 30.0)
        };
        let mut anelli = contorni(&MAGLIA, campo);
        anelli.sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
        assert_eq!(anelli.len(), 2);
        let pi = std::f64::consts::PI;
        assert!((area(&anelli[0]).abs() / (pi * 900.0) - 1.0).abs() < 0.03);
        assert!((area(&anelli[1]).abs() / (pi * 64.0) - 1.0).abs() < 0.06);
        assert!(
            area(&anelli[0]) * area(&anelli[1]) < 0.0,
            "l'isola gira al contrario"
        );
        let s = semplifica(&anelli[0], 0.5);
        assert!(s.len() < anelli[0].len() / 2);
        assert!((area(&s) / area(&anelli[0]) - 1.0).abs() < 0.03);
        let maschera: Vec<bool> = (0..MAGLIA.punti()).map(|i| campo(i) < 0.0).collect();
        let d = distanza_dal_bordo(&maschera, MAGLIA.colonne);
        for (i, d) in d.iter().enumerate() {
            assert!((*d as f64 * 2.0 - (-campo(i)).max(0.0)).abs() < 3.0);
        }
    }
}
