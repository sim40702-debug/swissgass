//! Suoni di un attimo: urti, cadute, atterraggi, strisciate, clic dell'interfaccia.

use crate::base::{BLOCCO, Caso, Filtro, Impulso, Livello, Modo, Pezzo, Tempi, giro, seno};
use crate::stato::TipoClic;

/// Modi di vibrare di telaio, cerchi e carene: Hz, secondi per spegnersi, peso.
const FERRO: [(f32, f32, f32); 9] = [
    (187.0, 0.25, 1.0),
    (331.0, 0.30, 0.8),
    (612.0, 0.35, 0.7),
    (947.0, 0.28, 0.55),
    (1423.0, 0.30, 0.45),
    (2110.0, 0.22, 0.4),
    (2873.0, 0.18, 0.3),
    (3950.0, 0.12, 0.2),
    (5230.0, 0.08, 0.12),
];

#[derive(Clone, Debug)]
pub(crate) struct Urti {
    t: Tempi,
    caso: Caso,
    /// Il tonfo: un seno grave che scende.
    tonfo: Impulso,
    fase: f32,
    nota: f32,
    /// Lo schianto: rumore.
    schianto: Impulso,
    colore: Filtro,
    ferro: [Modo; 9],
    /// Rimbalzi in arrivo: campioni che mancano e forza.
    rimbalzi: [Option<(f32, f32)>; 12],
    striscia: Livello,
    gratta: Filtro,
    a_strappi: f32,
    strappo: f32,
}

impl Urti {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        Self {
            t: *t,
            caso: Caso::new(seme),
            tonfo: Impulso::new(t, 0.003, 0.09),
            fase: 0.0,
            nota: 60.0,
            schianto: Impulso::new(t, 0.0015, 0.05),
            colore: Filtro::new(t, 1100.0, 0.5),
            ferro: FERRO.map(|(hz, t60, _)| Modo::new(t, hz, t60)),
            rimbalzi: [None; 12],
            striscia: Livello::default(),
            gratta: Filtro::new(t, 2300.0, 0.7),
            a_strappi: 0.0,
            strappo: 0.0,
        }
    }

    fn batti(&mut self, tonfo: f32, schianto: f32, ferro: f32) {
        self.tonfo.scatta(tonfo, 0.0);
        self.nota = self.nota.max(60.0 + 70.0 * tonfo.min(1.0));
        self.schianto.scatta(schianto, 0.0);
        for (m, (_, _, peso)) in self.ferro.iter_mut().zip(FERRO) {
            m.colpisci(ferro * peso * (0.6 + 0.4 * self.caso.bianco()));
        }
    }

    pub fn urto(&mut self, forza: f32) {
        self.batti(0.55 * forza, 0.45 * forza, 0.10 * forza);
        self.rimbalza(3, 0.25 * forza, 0.25);
    }

    pub fn caduta(&mut self, forza: f32) {
        self.batti(0.4 * forza, 0.35 * forza, 0.09 * forza);
        self.rimbalza(6, 0.5 * forza, 0.9);
    }

    pub fn atterraggio(&mut self, forza: f32) {
        self.batti(0.45 * forza, 0.08 * forza, 0.012 * forza);
    }

    fn rimbalza(&mut self, quanti: usize, forza: f32, entro: f32) {
        for _ in 0..quanti {
            let quando = self.caso.tra(0.06, entro);
            let f = forza * self.caso.tra(0.4, 1.0) * (1.0 - 0.6 * quando / entro);
            if let Some(posto) = self.rimbalzi.iter_mut().find(|r| r.is_none()) {
                *posto = Some((quando * self.t.fc, f));
            }
        }
    }

    pub fn rendi(&mut self, strisciata: f32, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        for i in 0..self.rimbalzi.len() {
            if let Some((manca, forza)) = self.rimbalzi[i] {
                if manca <= 0.0 {
                    self.rimbalzi[i] = None;
                    self.batti(0.3 * forza, 0.4 * forza, 0.11 * forza);
                } else {
                    self.rimbalzi[i] = Some((manca - BLOCCO as f32, forza));
                }
            }
        }
        let mut striscia = self.striscia.verso(strisciata, t.k(0.05));
        let fermo = self.tonfo.spento()
            && self.schianto.spento()
            && striscia.spenta()
            && self.ferro.iter().all(|m| m.energia() < 1e-6);
        if fermo {
            return;
        }
        self.nota += (55.0 - self.nota) * t.k(0.05);
        self.strappo = self.caso.tra(0.2, 1.0);
        let k = t.spegne(0.004);
        for i in 0..BLOCCO {
            let bianco = self.caso.bianco();
            self.fase = giro(self.fase + self.nota * t.dt);
            let mut y = seno(self.fase) * self.tonfo.avanti() * 0.75;
            y += self.colore.passa(bianco * self.schianto.avanti()).medie * 1.3;
            // la carena che gratta: rumore a strappi, con un po' di ferro che canta
            self.a_strappi = self.strappo + (self.a_strappi - self.strappo) * k;
            let gratta = self.gratta.passa(bianco).medie * striscia.avanti() * self.a_strappi;
            y += gratta * 0.30;
            let mut canto = 0.0;
            for m in &mut self.ferro {
                m.colpisci(gratta * 0.004);
                canto += m.avanti();
            }
            sinistra[i] += y + canto;
            destra[i] += y + canto * 0.8;
        }
    }
}

/// Una nota breve dell'interfaccia.
#[derive(Clone, Copy, Debug, Default)]
struct Nota {
    fase: f32,
    hz: f32,
    /// Campioni che mancano alla partenza.
    attesa: f32,
    forza: f32,
    voce: Impulso,
}

/// Clic e conferme: tocchi corti e morbidi, sempre udibili anche in pausa.
#[derive(Clone, Debug)]
pub(crate) struct Interfaccia {
    t: Tempi,
    note: [Nota; 6],
    prossima: usize,
}

impl Interfaccia {
    pub fn new(t: &Tempi) -> Self {
        Self {
            t: *t,
            note: [Nota::default(); 6],
            prossima: 0,
        }
    }

    pub fn clic(&mut self, tipo: TipoClic) {
        match tipo {
            TipoClic::Passa => self.nota(1250.0, 0.0, 0.05, 0.012),
            TipoClic::Conferma => {
                self.nota(880.0, 0.0, 0.10, 0.03);
                self.nota(1318.5, 0.055, 0.10, 0.05);
            }
            TipoClic::Indietro => {
                self.nota(880.0, 0.0, 0.08, 0.03);
                self.nota(587.3, 0.055, 0.08, 0.05);
            }
            TipoClic::Errore => {
                self.nota(233.0, 0.0, 0.12, 0.05);
                self.nota(207.0, 0.11, 0.12, 0.07);
            }
        }
    }

    fn nota(&mut self, hz: f32, dopo: f32, forza: f32, durata: f32) {
        // si prende un posto libero; se suonano tutti, il clic in più si perde
        let n = self.note.len();
        for k in 0..n {
            let i = (self.prossima + k) % n;
            let nota = &mut self.note[i];
            if nota.voce.spento() && nota.forza == 0.0 {
                *nota = Nota {
                    fase: 0.0,
                    hz,
                    attesa: dopo * self.t.fc,
                    forza,
                    voce: Impulso::new(&self.t, 0.0015, durata),
                };
                self.prossima = i + 1;
                return;
            }
        }
    }

    pub fn rendi(&mut self, uscita: &mut Pezzo) {
        for nota in &mut self.note {
            if nota.forza == 0.0 && nota.voce.spento() {
                continue;
            }
            for y in uscita.iter_mut() {
                nota.attesa -= 1.0;
                if nota.attesa <= 0.0 && nota.forza > 0.0 {
                    nota.voce.scatta(nota.forza, 0.0);
                    nota.forza = 0.0;
                }
                nota.fase = giro(nota.fase + nota.hz * self.t.dt);
                *y += (seno(nota.fase) + 0.2 * seno(nota.fase * 2.0)) * nota.voce.avanti();
            }
        }
    }
}
