//! Modello del motore: ogni scoppio è un impulso di gas che corre nei tubi, rimbalza alle estremità e passa dal
//! silenziatore. Attorno: aspirazione, valvole, catena, ingranaggi, turbo. I numeri di ogni veicolo sono in `carte.rs`.

use crate::base::{
    BLOCCO, Caso, Filtro, Impulso, Livello, Pezzo, Polo, Retta, Ritardo, Tempi, curva, giro,
    morbido, seno,
};
use crate::carte::{Carta, carta};
use crate::regia::Colpo;
use sg_fisica::{IdVeicolo, Scheda};

/// Ciò che serve al motore in un blocco.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Comandi {
    pub giri: f32,
    pub gas: f32,
    pub velocita: f32,
    pub cambio: bool,
    /// 0 = non brucia (spento o mentre gira il motorino d'avviamento).
    pub combustione: f32,
    /// Quanto si sentono le vibrazioni attraverso la moto (di più nel casco).
    pub vibrazione: f32,
}

#[derive(Clone, Debug)]
struct Tubo {
    ritardo: Ritardo,
    lungo: f32,
    smorza: Polo,
}

impl Tubo {
    fn new(t: &Tempi) -> Self {
        Self {
            ritardo: Ritardo::new((0.02 * t.fc) as usize),
            lungo: 1.0,
            smorza: Polo::default(),
        }
    }
    fn accorda(&mut self, t: &Tempi, secondi: f32, smorza: f32) {
        self.ritardo.vuota();
        self.lungo = (secondi * t.fc).max(1.0);
        self.smorza = Polo::new(t, smorza);
    }
    /// L'onda torna indietro capovolta, come da una bocca aperta.
    #[inline]
    fn passa(&mut self, x: f32, riflesso: f32) -> f32 {
        let y = x - riflesso * self.smorza.basse(self.ritardo.leggi_tra(self.lungo - 1.0));
        self.ritardo.scrivi(y);
        y
    }
}

const TUBI: usize = 4;
const CILINDRI: usize = 6;

#[derive(Clone, Debug)]
pub(crate) struct Motore {
    t: Tempi,
    caso: Caso,
    carta: &'static Carta,
    scheda: &'static Scheda,
    /// Posto nel ciclo di due giri (0-1).
    fase: f64,
    giri: Livello,
    gas: Livello,
    forza: Livello,
    /// Forza dell'ultimo scoppio di ogni cilindro.
    scoppio: [f32; CILINDRI],
    impulsi: [Impulso; TUBI],
    tubi: [Tubo; TUBI],
    linea: Tubo,
    uscite: [Tubo; 2],
    corpo: [Filtro; 3],
    silenziatore: Filtro,
    grave: Polo,
    // soffio dei gas
    turbolenza: Filtro,
    portata: Polo,
    // aspirazione
    respiro: Impulso,
    cassa: Filtro,
    // meccanica
    valvola: Impulso,
    ticchettio: Filtro,
    innesto: Impulso,
    ferro: Filtro,
    fase_catena: f32,
    fase_denti: f32,
    fruscio: Filtro,
    /// Pesi che cambiano con il gas: si interpolano dentro il blocco.
    pesi: [Livello; 8],
    // andatura
    passeggio: Polo,
    al_limite: bool,
    fase_limite: f32,
    taglio_cambio: Livello,
    cambio_prima: bool,
    // turbo
    turbina: Livello,
    fase_fischio: f32,
    gas_prima: f32,
    sfiato: Impulso,
    valvola_aria: Filtro,
    fase_sfiato: f32,
    aria: Filtro,
    // scoppiettii
    attesa: [Option<(f32, f32)>; 16],
    botto: Impulso,
    colore_botto: Filtro,
    colpo: Impulso,
}

impl Motore {
    pub fn new(t: &Tempi, id: IdVeicolo, seme: u32) -> Self {
        let mut m = Self {
            t: *t,
            caso: Caso::new(seme),
            carta: carta(id),
            scheda: id.scheda(),
            fase: 0.0,
            giri: Livello::new(id.scheda().minimo as f32),
            gas: Livello::default(),
            forza: Livello::default(),
            scoppio: [0.0; CILINDRI],
            impulsi: [Impulso::default(); TUBI],
            tubi: std::array::from_fn(|_| Tubo::new(t)),
            linea: Tubo::new(t),
            uscite: std::array::from_fn(|_| Tubo::new(t)),
            corpo: [Filtro::default(); 3],
            silenziatore: Filtro::new(t, 1000.0, 0.7),
            grave: Polo::default(),
            turbolenza: Filtro::new(t, 1500.0, 0.6),
            portata: Polo::new(t, 200.0),
            respiro: Impulso::default(),
            cassa: Filtro::default(),
            valvola: Impulso::new(t, 0.00012, 0.0009),
            ticchettio: Filtro::new(t, 3400.0, 1.5),
            innesto: Impulso::new(t, 0.0004, 0.012),
            ferro: Filtro::new(t, 950.0, 2.5),
            fase_catena: 0.0,
            fase_denti: 0.0,
            fruscio: Filtro::new(t, 1000.0, 2.0),
            pesi: [Livello::default(); 8],
            passeggio: Polo::new(t, 2.5),
            al_limite: false,
            fase_limite: 0.0,
            taglio_cambio: Livello::new(1.0),
            cambio_prima: false,
            turbina: Livello::default(),
            fase_fischio: 0.0,
            gas_prima: 0.0,
            sfiato: Impulso::new(t, 0.02, 0.13),
            valvola_aria: Filtro::new(t, 1800.0, 1.2),
            fase_sfiato: 0.0,
            aria: Filtro::new(t, 5000.0, 1.5),
            attesa: [None; 16],
            botto: Impulso::new(t, 0.0012, 0.02),
            colore_botto: Filtro::new(t, 420.0, 0.8),
            colpo: Impulso::new(t, 0.0008, 0.006),
        };
        m.cambia(id);
        m
    }

    /// Monta il motore di un altro veicolo. Da chiamare quando non si sente: svuota i tubi.
    pub fn cambia(&mut self, id: IdVeicolo) {
        let (c, t) = (carta(id), self.t);
        self.carta = c;
        self.scheda = id.scheda();
        for (tubo, &lungo) in self.tubi.iter_mut().zip(c.tubi) {
            tubo.accorda(&t, lungo, c.smorza);
        }
        self.linea.accorda(&t, c.linea.0, c.smorza * 0.8);
        self.uscite[0].accorda(&t, c.uscite.0, 2500.0);
        self.uscite[1].accorda(&t, c.uscite.1, 2500.0);
        for (f, r) in self.corpo.iter_mut().zip(&c.corpo) {
            *f = Filtro::new(&t, r.0, r.1);
        }
        self.grave = Polo::new(&t, c.bocca);
        self.cassa = Filtro::new(&t, c.aspirazione.0, c.aspirazione.1);
        self.impulsi = [Impulso::default(); TUBI];
        self.scoppio = [0.0; CILINDRI];
        self.turbina = Livello::default();
        self.gas_prima = 0.0;
        self.attesa = [None; 16];
        self.al_limite = false;
        // la saturazione divide per questo peso: non deve mai partire da zero
        self.pesi[0] = Livello::new(1.0);
    }

    /// Uno scoppiettio deciso dalla regia.
    pub fn aggiungi(&mut self, c: &Colpo) {
        if let Some(posto) = self.attesa.iter_mut().find(|a| a.is_none()) {
            *posto = Some((
                c.ritardo as f32 * self.t.fc,
                c.forza as f32 * self.carta.scoppiettio,
            ));
        }
    }

    /// Il colpo dell'innesto di una marcia.
    pub fn innesta(&mut self) {
        self.innesto
            .scatta(self.carta.meccanica * 0.10 + 0.012, 0.0);
    }

    /// Scrive un blocco nei due canali. Con `fasi` il motore gira a tempo con quelle (voce ricca della SM 450).
    pub fn rendi(
        &mut self,
        comandi: &Comandi,
        fasi: Option<&Pezzo>,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        let (c, t, s) = (self.carta, self.t, self.scheda);
        let (minimo, limite) = (s.minimo as f32, s.limitatore as f32);

        // --- limitatore: a gas aperto toglie la scintilla a raffiche
        if comandi.giri > limite * 0.99 && comandi.gas > 0.5 {
            self.al_limite = true;
        } else if comandi.giri < limite * 0.975 || comandi.gas < 0.4 {
            self.al_limite = false;
        }
        self.fase_limite = if self.al_limite {
            giro(self.fase_limite + 13.0 * t.dt_blocco)
        } else {
            0.0
        };
        let senza_scintilla = self.al_limite && self.fase_limite > 0.5;

        // --- cambio
        if comandi.cambio && !self.cambio_prima {
            self.innesta();
        }
        self.cambio_prima = comandi.cambio;
        let passa = if comandi.cambio {
            1.0 - c.taglio_cambio
        } else {
            1.0
        };
        self.taglio_cambio.verso(passa, t.k(0.006));

        // --- giri e carico
        let alto = ((comandi.giri - minimo) / (limite - minimo)).clamp(0.0, 1.0);
        let calmo = 1.0 - curva(alto, 0.0, 0.18);
        let onda = self.passeggio.basse(self.caso.bianco());
        let tremolio = onda * 0.5 * c.irregolare.0 * calmo * comandi.combustione;
        let caduta_giri = if senza_scintilla { 0.975 } else { 1.0 };
        let mut giri = self
            .giri
            .verso(comandi.giri * (1.0 + tremolio) * caduta_giri, t.k(0.03));
        let gas = self.gas.verso(comandi.gas, t.k(0.035)).v;
        let mut forza = self.forza.verso(comandi.combustione, t.k(0.03));
        let rilascio = curva(alto, 0.2, 0.5) * (1.0 - curva(gas, 0.03, 0.2));
        let ciclo = 120.0 / giri.v.max(60.0);
        for i in &mut self.impulsi[..c.tubi.len()] {
            i.accorda(&t, c.attacco, c.durata.0 + c.durata.1 * ciclo);
        }
        self.respiro.accorda(&t, 0.0012, 0.0015 + 0.06 * ciclo);
        let taglio = c.silenziatore.0 + c.silenziatore.1 * gas + c.silenziatore.2 * alto;
        self.silenziatore.accorda(&t, taglio, 0.75);
        self.turbolenza.accorda(&t, taglio.max(700.0) * 1.3, 0.6);
        let irregolare = c.irregolare.1
            + (c.irregolare.0 - c.irregolare.1) * calmo.max(rilascio)
            + if rilascio > 0.5 {
                c.borbottio * 0.4
            } else {
                0.0
            };
        // al minimo gli scoppi sono piccoli; in rilascio il motore pompa soltanto e sono ancora più deboli
        let a_vuoto = 0.28 + 0.32 * calmo;
        let carico = (a_vuoto + (1.0 - a_vuoto) * gas)
            * self.taglio_cambio.ora
            * if senza_scintilla { 0.08 } else { 1.0 };
        let grinta = 0.4 + c.grinta * (0.25 + 0.75 * gas);
        let turbo = self.turbo(gas, alto, comandi);

        // --- trasmissione
        let v = comandi.velocita.abs();
        let passo_catena = v * c.trasmissione.0 * t.dt;
        let peso_catena = c.trasmissione.1 * 0.011 * curva(v, 1.0, 30.0) * (0.5 + 0.5 * gas);
        self.fruscio
            .accorda(&t, (v * c.trasmissione.0 * 1.5).clamp(200.0, 4000.0), 1.6);
        let passo_denti = giri.v / 60.0 * c.ingranaggi.0 * t.dt;
        let peso_denti = c.ingranaggi.1 * 0.008 * (0.3 + 0.7 * gas) * curva(alto, 0.02, 0.6);
        let peso_valvole = c.meccanica * (0.012 + 0.02 * alto);
        let peso_soffio = c.turbolenza * (0.25 + 0.75 * gas) * (0.4 + 0.6 * alto);
        let peso_aspirazione = c.aspirazione.2 * (0.15 + 0.85 * gas * gas);

        let peso_vibrazione = c.vibrazione * comandi.vibrazione * 0.05 * (0.4 + 0.6 * gas);
        let mete = [
            grinta,
            peso_soffio,
            peso_aspirazione,
            peso_catena,
            peso_denti,
            peso_vibrazione,
            turbo.fischio,
            turbo.soffoca,
        ];
        let mut pesi = [Retta::default(); 8];
        for ((retta, livello), meta) in pesi.iter_mut().zip(&mut self.pesi).zip(mete) {
            *retta = livello.verso(meta, 1.0);
        }

        for i in 0..BLOCCO {
            let g = giri.avanti().max(0.0);
            let f = forza.avanti();
            let [
                grinta,
                peso_soffio,
                peso_aspirazione,
                peso_catena,
                peso_denti,
                peso_vibrazione,
                fischio,
                soffoca,
            ] = pesi.each_mut().map(Retta::avanti);
            let passo = g * t.dt / 120.0;
            let prima = self.fase as f32;
            self.fase = match fasi {
                // lo scoppio cade dove il dente di sega fa il salto
                Some(fasi) => f64::from(giro(fasi[i] + 0.5)),
                None => (self.fase + f64::from(passo)).fract(),
            };
            let adesso = self.fase as f32;

            // --- scoppi
            let mut spinta = 0.0;
            for (n, &quando) in c.scoppi.iter().enumerate() {
                let (a, b) = (giro(prima - quando), giro(adesso - quando));
                if b < a && a - b > 0.5 {
                    // è passato di qui tra il campione prima e questo
                    let resto = (b / passo.max(1e-7)).min(1.0);
                    let caso = self.caso.bianco();
                    let mut x = carico * (1.0 + irregolare * caso);
                    if rilascio > 0.3 && self.caso.unita() < f64::from(c.borbottio) * 0.05 {
                        x += 0.5 * c.borbottio;
                    }
                    self.scoppio[n] = x * f;
                    self.impulsi[usize::from(c.tubo_di[n])].scatta(x * f, resto);
                    self.valvola.scatta(1.0 + 0.3 * caso, resto);
                    self.respiro.scatta(f, resto);
                }
                // il pistone che risale spinge fuori il resto dei gas in un quarto di ciclo
                let u = (b - 0.03) * 3.4;
                if u > 0.0 && u < 1.0 {
                    let q = 4.0 * u * (1.0 - u);
                    spinta += q * q * self.scoppio[n];
                }
            }
            for posto in &mut self.attesa {
                if let Some((manca, quanto)) = posto {
                    *manca -= 1.0;
                    if *manca <= 0.0 {
                        self.botto.scatta(*quanto, 0.0);
                        self.colpo.scatta(*quanto, 0.0);
                        *posto = None;
                    }
                }
            }
            let bianco = self.caso.bianco();
            let botto = self.botto.avanti();

            // --- scarico
            let quota = c.spinta * spinta / c.tubi.len() as f32;
            let mut y = 0.0;
            for (tubo, impulso) in self
                .tubi
                .iter_mut()
                .zip(&mut self.impulsi)
                .take(c.tubi.len())
            {
                y += tubo.passa(impulso.avanti() + quota, c.riflesso);
            }
            y = self.linea.passa(y + 1.2 * self.colpo.avanti(), c.linea.1);
            y = morbido(self.grave.alte(y) * grinta) / grinta;
            let portata = self.portata.basse(y.abs());
            y += self.turbolenza.passa(bianco).medie * portata * peso_soffio * 3.0;
            let mut z = y * 0.6;
            for (f, r) in self.corpo.iter_mut().zip(&c.corpo) {
                z += f.passa(y).medie * r.2;
            }
            z = self.silenziatore.passa(z).basse;
            z += self.colore_botto.passa(bianco * botto).medie * 2.2;
            z += soffoca * z;

            // --- aspirazione
            z += self.cassa.passa(self.respiro.avanti()).medie * peso_aspirazione * f;

            // --- meccanica
            let mut m = self
                .ticchettio
                .passa(self.valvola.avanti() * (0.6 + 0.4 * bianco))
                .medie
                * peso_valvole;
            m += self
                .ferro
                .passa(self.innesto.avanti() * (1.0 + bianco))
                .medie
                * 2.0;
            self.fase_denti = giro(self.fase_denti + passo_denti);
            m += seno(self.fase_denti) * peso_denti * f;
            self.fase_catena = giro(self.fase_catena + passo_catena);
            let catena = seno(self.fase_catena) + 0.5 * seno(self.fase_catena * 2.0);
            m += (catena * 0.4 + self.fruscio.passa(bianco).medie * 1.5) * peso_catena;
            m += seno(adesso * 2.0) * peso_vibrazione * f;

            // --- turbo
            if c.turbo {
                self.fase_fischio = giro(self.fase_fischio + turbo.nota * t.dt);
                m += (seno(self.fase_fischio) * 0.5 + self.aria.passa(bianco).medie) * fischio;
                self.fase_sfiato = giro(self.fase_sfiato + turbo.frullo * t.dt);
                let frullo = 0.6 + 0.4 * seno(self.fase_sfiato);
                m += self.valvola_aria.passa(bianco).medie * self.sfiato.avanti() * frullo * 0.35;
            }

            let (a, b) = (
                self.uscite[0].passa(z, c.uscite.2),
                self.uscite[1].passa(z, c.uscite.2),
            );
            sinistra[i] = (a * 0.22 + m) * c.volume;
            destra[i] = (b * 0.22 + m) * c.volume;
        }
    }

    /// Turbina: prende giri con il carico, fischia, e chiudendo il gas la valvola sfiata.
    fn turbo(&mut self, gas: f32, alto: f32, comandi: &Comandi) -> Turbo {
        if !self.carta.turbo {
            return Turbo::default();
        }
        let t = self.t;
        let voluta = comandi.gas * curva(alto, 0.02, 0.4) * comandi.combustione;
        let tau = if voluta > self.turbina.ora { 0.45 } else { 0.7 };
        self.turbina.verso(voluta, t.k(tau));
        let p = self.turbina.ora;
        // il gas si è chiuso (rilascio o cambio di marcia) con la turbina in pressione
        let chiuso = comandi.gas < 0.3 || comandi.cambio;
        if chiuso && self.gas_prima > 0.6 && p > 0.3 {
            self.sfiato.scatta(p, 0.0);
            self.gas_prima = 0.0;
        } else if comandi.gas > 0.6 && !comandi.cambio {
            self.gas_prima = comandi.gas;
        }
        self.valvola_aria.accorda(&t, 1100.0 + 1700.0 * p, 1.1);
        self.aria.accorda(&t, 3500.0 + 4000.0 * p, 2.0);
        Turbo {
            nota: 2800.0 + 5200.0 * p,
            fischio: 0.020 * p * p * (0.5 + 0.5 * gas),
            frullo: 16.0 + 10.0 * p,
            soffoca: -0.15 * p,
        }
    }
}

/// Il turbo in un blocco.
#[derive(Clone, Copy, Debug, Default)]
struct Turbo {
    nota: f32,
    fischio: f32,
    frullo: f32,
    /// La turbina si mangia parte del rumore di scarico.
    soffoca: f32,
}
