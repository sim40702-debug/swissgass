//! Eco e riverbero: rimbalzi vicini (case, pareti) più una rete di otto ritardi che si parlano (FDN).

use crate::base::{BLOCCO, Livello, Pezzo, Polo, Ritardo, Tempi};

/// Ritardi della rete in millisecondi: senza rapporti semplici tra loro, così non si sente una nota.
const RETE: [f32; 8] = [23.3, 27.1, 31.9, 36.7, 41.3, 47.9, 53.3, 61.7];
/// Primi rimbalzi: millisecondi, peso a sinistra, peso a destra.
const RIMBALZI: [(f32, f32, f32); 6] = [
    (17.0, 0.55, 0.15),
    (23.5, 0.12, 0.50),
    (34.0, 0.38, 0.12),
    (43.0, 0.10, 0.34),
    (59.0, 0.22, 0.10),
    (74.0, 0.08, 0.20),
];

#[derive(Clone, Debug)]
pub(crate) struct Riverbero {
    t: Tempi,
    rete: [Ritardo; 8],
    lunghi: [usize; 8],
    smorza: [Polo; 8],
    tiene: [f32; 8],
    primi: Ritardo,
    dove_primi: [usize; 6],
    /// Quanto entra nella rete e quanto si sentono i rimbalzi.
    manda: Livello,
    primo: Livello,
    /// Secondi per spegnersi di 60 dB.
    coda: Livello,
    /// Secondi di silenzio dopo cui la rete si ferma.
    dorme: f32,
}

impl Riverbero {
    pub fn new(t: &Tempi) -> Self {
        let campioni = |ms: f32| (ms * 0.001 * t.fc) as usize;
        Self {
            t: *t,
            rete: RETE.map(|ms| Ritardo::new(campioni(ms))),
            lunghi: RETE.map(campioni),
            smorza: [Polo::new(t, 4000.0); 8],
            tiene: [0.0; 8],
            primi: Ritardo::new(campioni(80.0)),
            dove_primi: RIMBALZI.map(|r| campioni(r.0)),
            manda: Livello::default(),
            primo: Livello::default(),
            coda: Livello::new(0.5),
            dorme: 0.0,
        }
    }

    /// `galleria` e `muri` 0-1. Aggiunge l'eco di `entra` ai due canali.
    pub fn rendi(
        &mut self,
        entra: &Pezzo,
        galleria: f32,
        muri: f32,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        let t = self.t;
        let fuori = 1.0 - galleria;
        let muri = muri * fuori;
        let mut manda = self.manda.verso(0.42 * galleria + 0.16 * muri, t.k(0.12));
        let mut primo = self.primo.verso(0.60 * galleria + 0.55 * muri, t.k(0.12));
        self.coda.verso(2.6 * galleria + 0.55 * fuori, t.k(0.2));
        if manda.spenta() && primo.spenta() {
            self.dorme -= t.dt_blocco;
            if self.dorme <= 0.0 {
                self.dorme = 0.0;
                return;
            }
        } else {
            self.dorme = 4.0;
        }
        // cemento: 2,6 s, un po' cupo; tra le case: mezzo secondo
        let taglio = 3600.0 + 1500.0 * fuori;
        for k in 0..8 {
            self.smorza[k].accorda(&t, taglio);
            self.tiene[k] = 0.001f32.powf(self.lunghi[k] as f32 * t.dt / self.coda.ora.max(0.1));
        }
        for i in 0..BLOCCO {
            let (m, p) = (manda.avanti(), primo.avanti());
            self.primi.scrivi(entra[i]);
            let (mut a, mut b) = (0.0, 0.0);
            for (r, &dove) in RIMBALZI.iter().zip(&self.dove_primi) {
                let y = self.primi.leggi(dove);
                a += y * r.1;
                b += y * r.2;
            }
            let mut x = [0.0f32; 8];
            for k in 0..8 {
                x[k] = self.smorza[k].basse(self.rete[k].leggi(self.lunghi[k] - 1)) * self.tiene[k];
            }
            // specchio di Householder: mescola tutto con tutto senza aggiungere energia
            let media = x.iter().sum::<f32>() * 0.25;
            let dentro = entra[i] * m;
            for k in 0..8 {
                let verso = if k & 1 == 0 { dentro } else { -dentro };
                self.rete[k].scrivi(x[k] - media + verso);
            }
            sinistra[i] += a * p + (x[0] - x[3] + x[4] - x[7]) * 0.5;
            destra[i] += b * p + (x[1] - x[2] + x[5] - x[6]) * 0.5;
        }
    }
}
