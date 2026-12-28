//! Il mondo attorno: vento, pioggia, acqua, alberi, uccelli, grilli, campane, treno e città in lontananza.

use crate::base::{
    BLOCCO, Caso, Filtro, Impulso, Livello, Modo, Pezzo, Polo, Retta, Tempi, curva, giro, lati,
    seno,
};

/// Quanto si sente di ogni cosa, già scelto dalla miscela (0-1).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Quanto {
    /// m/s dell'aria sul pilota.
    pub corsa: f32,
    /// 0 fuori, 1 nel casco.
    pub casco: f32,
    pub vento: f32,
    pub pioggia: f32,
    pub fiume: f32,
    pub lago: f32,
    pub bosco: f32,
    pub citta: f32,
    pub uccelli: f32,
    pub grilli: f32,
    pub campane: f32,
    pub treno: f32,
}

/// Vento della corsa e del tempo.
#[derive(Clone, Debug)]
struct Vento {
    raffica: [Polo; 2],
    basso: [Filtro; 2],
    fischio: [Filtro; 2],
    forza: Livello,
    acuto: Livello,
}

/// Una goccia fa risuonare per un attimo ciò che colpisce.
#[derive(Clone, Debug)]
struct Pioggia {
    letto: [Filtro; 2],
    goccia: [Impulso; 3],
    suono: [Filtro; 3],
    forza: Livello,
}

#[derive(Clone, Debug)]
struct Acqua {
    correnti: [Filtro; 3],
    fiume: Livello,
    lago: Livello,
    /// Bolle: ognuna è un seno che sale mentre si chiude.
    bolle: [Bolla; 4],
    onda: f32,
    riva: Filtro,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bolla {
    fase: f32,
    hz: f32,
    voce: Impulso,
}

/// Le specie che cantano.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Canto {
    /// Frase che accelera e scende, con lo svolazzo finale.
    Fringuello,
    /// Due note che si ripetono.
    Cinciallegra,
    /// Note flautate, lente e varie.
    Merlo,
}

#[derive(Clone, Debug)]
struct Uccello {
    canto: Canto,
    dove: (f32, f32),
    lontano: f32,
    /// Secondi che mancano alla prossima nota.
    attesa: f32,
    nota: usize,
    note: usize,
    fase: f32,
    hz: f32,
    verso: f32,
    trillo: f32,
    voce: Impulso,
    tono: f32,
}

#[derive(Clone, Copy, Debug)]
struct Grillo {
    hz: f32,
    fase: f32,
    ritmo: f32,
    battito: f32,
    dove: (f32, f32),
    forza: f32,
}

/// Una campana di bronzo: i parziali non sono armonici (terza minore!), quelli alti si spengono prima.
#[derive(Clone, Debug)]
struct Campana {
    modi: [Modo; 12],
    /// Secondi tra un rintocco e l'altro, e quanti ne mancano.
    periodo: f32,
    manca: f32,
}

/// Rapporto con la nota, durata relativa, peso.
const PARZIALI: [(f32, f32, f32); 12] = [
    (0.5, 1.0, 0.55),
    (0.5012, 0.95, 0.25),
    (1.0, 0.6, 0.6),
    (1.003, 0.6, 0.3),
    (1.19, 0.5, 0.75),
    (1.5, 0.3, 0.3),
    (2.0, 0.35, 0.9),
    (2.005, 0.33, 0.35),
    (2.52, 0.2, 0.35),
    (3.01, 0.14, 0.4),
    (4.16, 0.09, 0.28),
    (5.43, 0.06, 0.18),
];

#[derive(Clone, Debug)]
pub(crate) struct Natura {
    t: Tempi,
    caso: Caso,
    vento: Vento,
    pioggia: Pioggia,
    acqua: Acqua,
    uccelli: [Uccello; 4],
    voci_uccelli: Livello,
    grilli: [Grillo; 4],
    voci_grilli: Livello,
    campane: [Campana; 3],
    rintocchi: Livello,
    lontano: Filtro,
    foglie: [Filtro; 2],
    fronde: Livello,
    citta: Livello,
    brusio: Filtro,
    brusio_alto: Filtro,
    treno: Livello,
    rotaie: Filtro,
    giunto: Impulso,
    cassa: Filtro,
    ritmo: f32,
    battute: u8,
}

fn due(t: &Tempi, hz: f32, q: f32) -> [Filtro; 2] {
    [Filtro::new(t, hz, q), Filtro::new(t, hz * 1.07, q)]
}

impl Natura {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        let mut caso = Caso::new(seme);
        let canti = [
            Canto::Fringuello,
            Canto::Cinciallegra,
            Canto::Merlo,
            Canto::Cinciallegra,
        ];
        let uccelli = std::array::from_fn(|i| Uccello {
            canto: canti[i],
            dove: lati([-0.7, 0.55, 0.15, -0.3][i]),
            lontano: [1.0, 0.8, 0.9, 0.45][i],
            attesa: caso.tra(0.2, 3.0),
            nota: 0,
            note: 0,
            fase: 0.0,
            hz: 3000.0,
            verso: 0.0,
            trillo: 0.0,
            voce: Impulso::new(t, 0.004, 0.03),
            tono: caso.tra(0.94, 1.07),
        });
        let grilli = std::array::from_fn(|i| Grillo {
            hz: [4230.0, 4480.0, 4710.0, 3990.0][i],
            fase: 0.0,
            ritmo: [2.6, 3.1, 2.2, 2.85][i],
            battito: caso.tra(0.0, 1.0),
            dove: lati([-0.8, 0.35, 0.85, -0.25][i]),
            forza: [1.0, 0.7, 0.85, 0.5][i],
        });
        let campane = std::array::from_fn(|i| {
            let nota = [523.25, 440.0, 392.0][i];
            Campana {
                modi: PARZIALI.map(|(r, d, _)| Modo::new(t, nota * r, 9.0 * d)),
                periodo: [1.72, 1.93, 2.14][i],
                manca: [0.0, 0.6, 1.3][i],
            }
        });
        Self {
            t: *t,
            caso,
            vento: Vento {
                raffica: [Polo::new(t, 0.7), Polo::new(t, 0.9)],
                basso: [Filtro::default(); 2],
                fischio: [Filtro::default(); 2],
                forza: Livello::default(),
                acuto: Livello::default(),
            },
            pioggia: Pioggia {
                letto: due(t, 3200.0, 0.4),
                goccia: [Impulso::default(); 3],
                suono: [Filtro::default(); 3],
                forza: Livello::default(),
            },
            acqua: Acqua {
                correnti: [
                    Filtro::new(t, 420.0, 0.7),
                    Filtro::new(t, 1150.0, 0.8),
                    Filtro::new(t, 2900.0, 0.7),
                ],
                fiume: Livello::default(),
                lago: Livello::default(),
                bolle: [Bolla::default(); 4],
                onda: 0.0,
                riva: Filtro::new(t, 650.0, 0.6),
            },
            uccelli,
            voci_uccelli: Livello::default(),
            grilli,
            voci_grilli: Livello::default(),
            campane,
            rintocchi: Livello::default(),
            lontano: Filtro::new(t, 1800.0, 0.6),
            foglie: due(t, 3000.0, 0.5),
            fronde: Livello::default(),
            citta: Livello::default(),
            brusio: Filtro::new(t, 170.0, 0.6),
            brusio_alto: Filtro::new(t, 520.0, 0.7),
            treno: Livello::default(),
            rotaie: Filtro::new(t, 210.0, 0.6),
            giunto: Impulso::new(t, 0.002, 0.02),
            cassa: Filtro::new(t, 240.0, 1.8),
            ritmo: 0.0,
            battute: 0,
        }
    }

    /// Un rintocco della campana grande (le ore).
    pub fn rintocco(&mut self, forza: f32) {
        self.rintocchi.ora = self.rintocchi.ora.max(1e-3);
        let peso = 0.05 * forza;
        for (m, (_, _, p)) in self.campane[2].modi.iter_mut().zip(PARZIALI) {
            m.colpisci(peso * p);
        }
    }

    pub fn rendi(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        self.aria(q, sinistra, destra);
        self.piove(q, sinistra, destra);
        self.scorre(q, sinistra, destra);
        self.canta(q, sinistra, destra);
        self.suona_campane(q, sinistra, destra);
        self.sullo_sfondo(q, sinistra, destra);
    }

    fn aria(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        // il fruscio dell'aria cresce più in fretta della velocità; nel casco è più forte e più cupo
        let corsa = (q.corsa / 45.0).powf(1.7).min(2.0);
        let forza = corsa * (0.10 + 0.17 * q.casco) + q.vento * q.vento * 0.07;
        let acuto = corsa * (0.030 - 0.012 * q.casco) + q.vento * 0.012;
        let forza = self.vento.forza.verso(forza, t.k(0.08));
        let acuto = self.vento.acuto.verso(acuto, t.k(0.08));
        if forza.spenta() && acuto.spenta() {
            return;
        }
        let taglio = (160.0 + 9.0 * q.corsa) * (1.0 - 0.35 * q.casco) + 120.0 * q.vento;
        let alto = 700.0 + 26.0 * q.corsa + 250.0 * q.vento;
        for (lato, uscita) in [sinistra, destra].into_iter().enumerate() {
            // raffiche lente, diverse sui due orecchi
            let mut raffica = 0.0;
            for _ in 0..4 {
                raffica = self.vento.raffica[lato].basse(self.caso.bianco());
            }
            let raffica = (1.0 + raffica * 60.0 * (0.25 + 0.5 * q.vento)).clamp(0.45, 1.8);
            self.vento.basso[lato].accorda(&t, taglio * (0.7 + 0.3 * raffica), 0.9);
            self.vento.fischio[lato].accorda(&t, alto * raffica, 1.1);
            let (mut f, mut a) = (forza, acuto);
            for y in uscita.iter_mut() {
                let x = self.caso.bianco();
                *y += self.vento.basso[lato].passa(x).basse * f.avanti() * 4.0
                    + self.vento.fischio[lato].passa(x).medie * a.avanti() * 2.0;
            }
        }
    }

    fn piove(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        let mut forza = self.pioggia.forza.verso(q.pioggia, t.k(0.2));
        if forza.spenta() {
            return;
        }
        // sul casco ogni goccia è un "toc" vicino; fuori è un crepitio più acuto
        let c = q.casco;
        for (k, f) in self.pioggia.suono.iter_mut().enumerate() {
            let fuori = [2900.0, 3900.0, 5200.0][k];
            let casco = [880.0, 1280.0, 1750.0][k];
            f.accorda(&t, fuori + (casco - fuori) * c, 3.0 + 1.5 * c);
        }
        for g in &mut self.pioggia.goccia {
            g.accorda(&t, 0.0002, 0.0007 + 0.0012 * c);
        }
        let gocce = (15.0 + 260.0 * q.pioggia) * t.dt;
        let peso_goccia = 0.05 + 0.16 * c;
        for i in 0..BLOCCO {
            let f = forza.avanti();
            let dado = self.caso.unita() as f32;
            if dado < gocce {
                let u = dado / gocce;
                self.pioggia.goccia[(u * 2.999) as usize].scatta(giro(u * 37.0).powi(2), 0.0);
            }
            let (a, b) = (self.caso.bianco(), self.caso.bianco());
            let g = &mut self.pioggia;
            let gocce =
                [0, 1, 2].map(|k| g.suono[k].passa(g.goccia[k].avanti()).medie * peso_goccia);
            let letto = 0.055 * f;
            sinistra[i] += (g.letto[0].passa(a).medie * letto + gocce[0] + gocce[2] * 0.6) * f;
            destra[i] += (g.letto[1].passa(b).medie * letto + gocce[1] + gocce[2] * 0.6) * f;
        }
    }

    fn scorre(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        let mut fiume = self.acqua.fiume.verso(q.fiume, t.k(0.25));
        let mut lago = self.acqua.lago.verso(q.lago, t.k(0.25));
        if fiume.spenta() && lago.spenta() {
            return;
        }
        // le onde sulla riva arrivano ogni 3 secondi circa
        self.acqua.onda = giro(self.acqua.onda + t.dt_blocco * (0.31 + 0.05 * self.caso.bianco()));
        let onda = seno(self.acqua.onda).max(0.0).powi(2);
        let bolle = (22.0 * q.fiume + 3.0 * q.lago * onda) * t.dt_blocco;
        if (self.caso.unita() as f32) < bolle {
            let hz = self.caso.tra(420.0, 1500.0);
            let forza = self.caso.tra(0.2, 1.0) * 0.022;
            if let Some(b) = self.acqua.bolle.iter_mut().find(|b| b.voce.spento()) {
                b.voce = Impulso::new(&t, 0.0015, 9.0 / hz);
                b.voce.scatta(forza, 0.0);
                b.hz = hz;
            }
        }
        for b in self.acqua.bolle.iter_mut().filter(|b| !b.voce.spento()) {
            b.hz *= 1.012;
        }
        for i in 0..BLOCCO {
            let (f, l) = (fiume.avanti(), lago.avanti());
            let (a, b) = (self.caso.bianco(), self.caso.bianco());
            let w = &mut self.acqua;
            let basso = w.correnti[0].passa(a).medie * 0.09;
            let medio = w.correnti[1].passa(b).medie * 0.075;
            let alto = w.correnti[2].passa(a).medie * 0.035;
            let mut gorgo = 0.0;
            for b in &mut w.bolle {
                b.fase = giro(b.fase + b.hz * t.dt);
                gorgo += seno(b.fase) * b.voce.avanti();
            }
            let riva = w.riva.passa(b).medie * (0.012 + 0.07 * onda) * l;
            let gorgo = gorgo * f.max(l);
            sinistra[i] += (basso + medio * 0.6 + alto) * f + gorgo + riva;
            destra[i] += (basso + medio - alto) * f + gorgo * 0.7 + riva * 0.8;
        }
    }

    fn canta(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        let mut u = self.voci_uccelli.verso(q.uccelli, t.k(0.4));
        if !u.spenta() {
            let mut forze = [0.0; BLOCCO];
            forze.iter_mut().for_each(|f| *f = u.avanti());
            for uccello in &mut self.uccelli {
                uccello.rendi(&t, &mut self.caso, &forze, sinistra, destra);
            }
        }
        let g = self.voci_grilli.verso(q.grilli, t.k(0.4));
        if !g.spenta() {
            for grillo in &mut self.grilli {
                grillo.rendi(&t, &mut self.caso, g, sinistra, destra);
            }
        }
    }

    fn suona_campane(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        self.rintocchi.verso(q.campane, t.k(0.4));
        let mut attive = false;
        for c in &mut self.campane {
            if q.campane > 0.001 {
                c.manca -= t.dt_blocco;
                if c.manca <= 0.0 {
                    c.manca = c.periodo * self.caso.tra(0.985, 1.015);
                    let forza = 0.022 * q.campane * self.caso.tra(0.8, 1.0);
                    for (m, (_, _, p)) in c.modi.iter_mut().zip(PARZIALI) {
                        m.colpisci(forza * p);
                    }
                }
            }
            attive |= c.modi.iter().any(|m| m.energia() > 1e-6);
        }
        if !attive {
            return;
        }
        // da lontano gli acuti si perdono
        self.lontano.accorda(&t, 1300.0 + 5000.0 * q.campane, 0.6);
        let (a, b) = lati(0.3);
        for i in 0..BLOCCO {
            let mut y = 0.0;
            for c in &mut self.campane {
                y += c.modi.iter_mut().map(Modo::avanti).sum::<f32>();
            }
            let somma = self.lontano.passa(y).basse;
            sinistra[i] += somma * a;
            destra[i] += somma * b;
        }
    }

    fn sullo_sfondo(&mut self, q: &Quanto, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        let mut fronde = self
            .fronde
            .verso(q.bosco * (0.15 + 0.85 * q.vento) * 0.05, t.k(0.4));
        let mut citta = self.citta.verso(q.citta * 0.05, t.k(0.4));
        let mut treno = self.treno.verso(q.treno, t.k(0.4));
        if fronde.spenta() && citta.spenta() && treno.spenta() {
            return;
        }
        if q.treno > 0.001 {
            // ruote sui giunti: tu-tum … tu-tum
            self.ritmo -= t.dt_blocco;
            if self.ritmo <= 0.0 {
                self.battute = (self.battute + 1) % 4;
                self.ritmo = [0.13, 0.42, 0.13, 0.62][usize::from(self.battute)];
                self.giunto.scatta(self.caso.tra(0.7, 1.0), 0.0);
            }
        }
        for i in 0..BLOCCO {
            let (a, b) = (self.caso.bianco(), self.caso.bianco());
            let f = fronde.avanti();
            let c = citta.avanti();
            let r = treno.avanti();
            let brusio =
                (self.brusio.passa(a).basse * 2.2 + self.brusio_alto.passa(b).medie * 0.35) * c;
            let treno = (self.rotaie.passa(b).basse * 0.10
                + self.cassa.passa(self.giunto.avanti()).medie * 0.05)
                * r;
            sinistra[i] += self.foglie[0].passa(a).medie * f + brusio + treno;
            destra[i] += self.foglie[1].passa(b).medie * f + brusio + treno * 0.6;
        }
    }
}

impl Uccello {
    /// Sceglie la prossima nota della frase, o la pausa prima della prossima frase.
    fn prossima(&mut self, t: &Tempi, caso: &mut Caso) {
        if self.nota >= self.note {
            self.nota = 0;
            self.note = match self.canto {
                Canto::Fringuello => 11 + (caso.unita() * 5.0) as usize,
                Canto::Cinciallegra => 2 * (3 + (caso.unita() * 4.0) as usize),
                Canto::Merlo => 4 + (caso.unita() * 5.0) as usize,
            };
            self.attesa = caso.tra(2.0, 7.5);
            return;
        }
        let u = self.nota as f32 / self.note as f32;
        let (hz, verso, trillo, durata, dopo) = match self.canto {
            Canto::Fringuello if self.nota + 2 >= self.note => (5200.0, -9000.0, 0.0, 0.05, 0.11),
            Canto::Fringuello => (5000.0 - 1900.0 * u, -14_000.0, 0.0, 0.022, 0.135 - 0.06 * u),
            Canto::Cinciallegra if self.nota.is_multiple_of(2) => (4900.0, -600.0, 0.0, 0.05, 0.15),
            Canto::Cinciallegra => (3700.0, -400.0, 0.0, 0.07, 0.21),
            Canto::Merlo => (
                caso.tra(1700.0, 2900.0),
                caso.tra(-1800.0, 1800.0),
                caso.tra(0.0, 0.03),
                caso.tra(0.06, 0.13),
                caso.tra(0.16, 0.34),
            ),
        };
        self.hz = hz * self.tono;
        self.verso = verso;
        self.trillo = trillo;
        self.voce.accorda(t, 0.006, durata);
        self.voce
            .scatta(caso.tra(0.7, 1.0) * self.lontano * 0.045, 0.0);
        self.attesa = dopo;
        self.nota += 1;
    }

    fn rendi(
        &mut self,
        t: &Tempi,
        caso: &mut Caso,
        forze: &Pezzo,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        self.attesa -= t.dt_blocco;
        if self.attesa <= 0.0 {
            self.prossima(t, caso);
        }
        if self.voce.spento() {
            return;
        }
        self.hz = (self.hz + self.verso * t.dt_blocco).clamp(1200.0, 8000.0);
        for i in 0..BLOCCO {
            let vibra = 1.0 + self.trillo * seno(self.attesa * 28.0);
            self.fase = giro(self.fase + self.hz * vibra * t.dt);
            let y = seno(self.fase) * self.voce.avanti() * forze[i];
            sinistra[i] += y * self.dove.0;
            destra[i] += y * self.dove.1;
        }
    }
}

impl Grillo {
    fn rendi(
        &mut self,
        t: &Tempi,
        caso: &mut Caso,
        mut forza: Retta,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        let passo = self.ritmo * (1.0 + 0.1 * caso.bianco()) * t.dt;
        for i in 0..BLOCCO {
            let f = forza.avanti();
            self.battito = giro(self.battito + passo);
            // ogni verso: tre sfregamenti di ali ravvicinati, poi silenzio
            let ala = self.battito * self.ritmo.recip() * 32.0;
            if ala < 3.0 {
                self.fase = giro(self.fase + self.hz * t.dt);
                let u = giro(ala);
                let busta = (4.0 * u * (1.0 - u)).powi(2);
                let y = seno(self.fase) * busta * f * self.forza * 0.018;
                sinistra[i] += y * self.dove.0;
                destra[i] += y * self.dove.1;
            }
        }
    }
}

/// Peso degli uccelli e dei grilli secondo l'ora e il tempo.
pub(crate) fn animali(bosco: f32, citta: f32, notte: f32, pioggia: f32) -> (f32, f32) {
    let verde = (0.35 + 0.65 * bosco) * (1.0 - 0.7 * citta) * (1.0 - curva(pioggia, 0.05, 0.5));
    (
        verde * (1.0 - curva(notte, 0.2, 0.7)),
        verde * curva(notte, 0.4, 0.9),
    )
}
