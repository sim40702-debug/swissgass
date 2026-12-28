//! Griglia di ricerca: per ogni cella quadrata l'elenco di ciò che la tocca, in un solo blocco di memoria.

/// Celle coperte da un rettangolo, estremi compresi.
#[derive(Clone, Copy, Debug)]
pub struct Celle {
    pub x0: i32,
    pub x1: i32,
    pub z0: i32,
    pub z1: i32,
}

impl Celle {
    pub fn di(cella: f64, x: (f64, f64), z: (f64, f64)) -> Self {
        let n = |v: f64| (v / cella).floor() as i32;
        Self {
            x0: n(x.0),
            x1: n(x.1),
            z0: n(z.0),
            z1: n(z.1),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Griglia {
    cella: f64,
    x0: i32,
    z0: i32,
    nx: i32,
    nz: i32,
    /// Dove comincia ogni cella in `voci` (una in più alla fine).
    inizio: Vec<u32>,
    voci: Vec<u32>,
}

impl Griglia {
    /// `oggetti` = (numero, celle toccate). Dentro una cella resta l'ordine in cui sono dati.
    pub fn new(cella: f64, oggetti: &[(u32, Celle)]) -> Self {
        let mut vuota = Self {
            cella,
            x0: 0,
            z0: 0,
            nx: 0,
            nz: 0,
            inizio: vec![0],
            voci: Vec::new(),
        };
        let Some(&(_, primo)) = oggetti.first() else {
            return vuota;
        };
        let t = oggetti.iter().fold(primo, |t, (_, c)| Celle {
            x0: t.x0.min(c.x0),
            x1: t.x1.max(c.x1),
            z0: t.z0.min(c.z0),
            z1: t.z1.max(c.z1),
        });
        (vuota.x0, vuota.z0) = (t.x0, t.z0);
        (vuota.nx, vuota.nz) = (t.x1 - t.x0 + 1, t.z1 - t.z0 + 1);
        let mut g = vuota;
        let posti = |g: &Self, c: &Celle| {
            let (x0, z0, nx) = (g.x0, g.z0, g.nx);
            let (cx, cz) = (c.x0 - x0..=c.x1 - x0, c.z0 - z0..=c.z1 - z0);
            cz.flat_map(move |r| cx.clone().map(move |q| (r * nx + q) as usize))
        };
        // prima si conta, poi si riempie
        let mut inizio = vec![0u32; (g.nx * g.nz) as usize + 1];
        for (_, c) in oggetti {
            for k in posti(&g, c) {
                inizio[k + 1] += 1;
            }
        }
        for k in 1..inizio.len() {
            inizio[k] += inizio[k - 1];
        }
        let mut libero = inizio.clone();
        g.voci = vec![0; inizio.last().copied().unwrap_or(0) as usize];
        for (n, c) in oggetti {
            for k in posti(&g, c) {
                g.voci[libero[k] as usize] = *n;
                libero[k] += 1;
            }
        }
        g.inizio = inizio;
        g
    }

    /// Cella che contiene il punto.
    pub fn cella_di(&self, x: f64, z: f64) -> (i32, i32) {
        (
            (x / self.cella).floor() as i32,
            (z / self.cella).floor() as i32,
        )
    }
    pub fn voci(&self, (cx, cz): (i32, i32)) -> &[u32] {
        let (q, r) = (cx - self.x0, cz - self.z0);
        if q < 0 || r < 0 || q >= self.nx || r >= self.nz {
            return &[];
        }
        let k = (r * self.nx + q) as usize;
        &self.voci[self.inizio[k] as usize..self.inizio[k + 1] as usize]
    }
    pub fn qui(&self, x: f64, z: f64) -> &[u32] {
        self.voci(self.cella_di(x, z))
    }
}
