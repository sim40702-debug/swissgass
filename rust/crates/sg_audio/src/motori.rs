//! Il motore del veicolo di chi gioca: sceglie la voce, gestisce avviamento, spegnimento e cambio di veicolo.

use crate::base::{BLOCCO, Caso, Filtro, Livello, Pezzo, Tempi, curva, giro, seno};
use crate::motore::{Comandi, Motore};
use crate::oggi::{ColpiOggi, VoceOggi};
use crate::regia::Colpo;
use crate::stato::{StatoSuono, Vista, VoceMotore};
use sg_fisica::IdVeicolo;

/// Secondi di motorino d'avviamento prima che il motore prenda.
const MOTORINO: f32 = 0.75;
/// Dopo questo tempo i giri sono di nuovo quelli del gioco.
const AVVIATO: f32 = 1.9;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Accensione {
    Spento,
    /// Secondi dall'inizio.
    Avvia(f32),
    Acceso,
}

/// Quanto pesano le due voci.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Miscela {
    oggi: f32,
    modello: f32,
}

/// Quale voce suona per un veicolo.
fn miscela(id: IdVeicolo, voce: VoceMotore) -> Miscela {
    let (oggi, modello) = match (voce, id) {
        (VoceMotore::Oggi, _) | (VoceMotore::Predefinita, IdVeicolo::Sm450) => (1.0, 0.0),
        // la voce ricca della SM 450 è quella di oggi con sotto il corpo del modello
        (VoceMotore::Ricca, IdVeicolo::Sm450) => (0.83, 1.0),
        _ => (0.0, 1.0),
    };
    Miscela { oggi, modello }
}

#[derive(Clone, Debug)]
pub(crate) struct Motori {
    t: Tempi,
    oggi: VoceOggi,
    colpi: ColpiOggi,
    /// Risonanze in più della voce ricca.
    corpo: [Filtro; 2],
    modello: Motore,
    caso: Caso,
    /// Veicolo e voce che stanno suonando.
    montato: Option<(IdVeicolo, VoceMotore)>,
    /// Dissolvenza quando si cambia veicolo o voce.
    apertura: Livello,
    accensione: Accensione,
    marcia: u8,
    /// Secondi che mancano alla fine di un cambio di marcia visto solo dal numero della marcia.
    cambio: f32,
    fase_motorino: f32,
    fase_compressione: f32,
    motorino: Livello,
    giri_spento: Livello,
}

impl Motori {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        Self {
            t: *t,
            oggi: VoceOggi::new(t),
            colpi: ColpiOggi::new(t, seme),
            corpo: [Filtro::new(t, 88.0, 0.9), Filtro::new(t, 235.0, 1.1)],
            modello: Motore::new(t, IdVeicolo::Sm450, seme ^ 0x5147),
            caso: Caso::new(seme ^ 0x77),
            montato: None,
            apertura: Livello::new(1.0),
            accensione: Accensione::Acceso,
            marcia: 1,
            cambio: 0.0,
            fase_motorino: 0.0,
            fase_compressione: 0.0,
            motorino: Livello::default(),
            giri_spento: Livello::default(),
        }
    }

    pub fn aggiungi(&mut self, colpo: &Colpo) {
        match self.montato {
            Some((id, voce)) if miscela(id, voce).oggi == 0.0 => self.modello.aggiungi(colpo),
            _ => self.colpi.aggiungi(colpo),
        }
    }

    /// Riempie i due canali con il motore.
    pub fn rendi(
        &mut self,
        s: &StatoSuono,
        voce: VoceMotore,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        let t = self.t;
        let voluto = (s.veicolo, voce);
        if self.montato.is_none() && !s.motore_acceso {
            self.accensione = Accensione::Spento;
        }
        // cambiando veicolo prima si sfuma quello che suona, poi si monta l'altro; il primo parte già aperto
        let montato = match self.montato {
            Some(m) if m == voluto || self.apertura.ora > 0.004 => m,
            _ => {
                self.modello.cambia(s.veicolo);
                self.montato = Some(voluto);
                self.marcia = s.marcia;
                voluto
            }
        };
        let aperto = if montato == voluto { 1.0 } else { 0.0 };
        let mut apertura = self.apertura.verso(aperto, t.k(0.02));

        let (giri, gas, combustione, gira) = self.accendi(s);
        let scheda = montato.0.scheda();
        let quale = miscela(montato.0, montato.1);

        // --- cambio di marcia
        if s.marcia != self.marcia {
            if s.marcia > self.marcia && s.gas > 0.3 {
                self.cambio = 0.07;
            }
            self.marcia = s.marcia;
            if quale.modello > 0.0 {
                self.modello.innesta();
            }
        }
        self.cambio = (self.cambio - t.dt_blocco).max(0.0);

        let mut fasi = [0.0; BLOCCO];
        if quale.oggi > 0.0 {
            self.oggi.imposta(
                giri.into(),
                gas.into(),
                f64::from(scheda.cilindri),
                combustione > 0.5,
            );
            self.oggi.rendi(sinistra, &mut fasi);
            self.colpi.rendi(sinistra);
            if quale.modello > 0.0 {
                // più corpo: due campane larghe nei bassi, il resto dello spettro non si tocca
                for x in sinistra.iter_mut() {
                    *x = quale.oggi
                        * (*x
                            + 0.42 * self.corpo[0].passa(*x).medie
                            + 0.36 * self.corpo[1].passa(*x).medie);
                }
            }
            *destra = *sinistra;
        }
        if quale.modello > 0.0 {
            let comandi = Comandi {
                giri,
                gas,
                velocita: s.velocita,
                cambio: s.cambio_in_corso || self.cambio > 0.0,
                combustione,
                vibrazione: if s.vista == Vista::Casco { 1.0 } else { 0.3 },
            };
            let (mut a, mut b) = ([0.0; BLOCCO], [0.0; BLOCCO]);
            let guida = (quale.oggi > 0.0).then_some(&fasi);
            self.modello.rendi(&comandi, guida, &mut a, &mut b);
            for i in 0..BLOCCO {
                sinistra[i] += a[i];
                destra[i] += b[i];
            }
        }
        for i in 0..BLOCCO {
            let k = apertura.avanti();
            sinistra[i] *= k;
            destra[i] *= k;
        }
        self.motorino(gira, sinistra, destra);
    }

    /// Giri, gas, combustione (0-1) e se gira il motorino d'avviamento.
    fn accendi(&mut self, s: &StatoSuono) -> (f32, f32, f32, bool) {
        let minimo = s.veicolo.scheda().minimo as f32;
        self.accensione = match self.accensione {
            _ if !s.motore_acceso => Accensione::Spento,
            Accensione::Spento => Accensione::Avvia(0.0),
            Accensione::Avvia(t) if t < AVVIATO => Accensione::Avvia(t + self.t.dt_blocco),
            _ => Accensione::Acceso,
        };
        match self.accensione {
            Accensione::Spento => {
                self.giri_spento.verso(0.0, self.t.k(0.3));
                (self.giri_spento.ora, 0.0, 0.0, false)
            }
            Accensione::Avvia(t) if t < MOTORINO => (260.0, 0.0, 0.0, true),
            Accensione::Avvia(t) => {
                // prende, sale oltre il minimo e si assesta
                let dopo = t - MOTORINO;
                let sale = 300.0 + (minimo * 1.55 - 300.0) * curva(dopo, 0.0, 0.22);
                let assesta = curva(dopo, 0.3, AVVIATO - MOTORINO);
                self.giri_spento.ora = s.giri;
                (
                    sale + (s.giri - sale) * assesta,
                    s.gas.max(0.45 * (1.0 - assesta)),
                    1.0,
                    false,
                )
            }
            Accensione::Acceso => {
                self.giri_spento.ora = s.giri;
                (s.giri, s.gas, 1.0, false)
            }
        }
    }

    /// Il motorino elettrico che trascina il motore: sforza a ogni compressione.
    fn motorino(&mut self, gira: bool, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let mut forza = self.motorino.verso(
            if gira { 1.0 } else { 0.0 },
            self.t.k(if gira { 0.03 } else { 0.05 }),
        );
        if forza.spenta() {
            return;
        }
        for (a, b) in sinistra.iter_mut().zip(destra.iter_mut()) {
            self.fase_compressione = giro(self.fase_compressione + 6.5 * self.t.dt);
            let sforzo = seno(self.fase_compressione);
            self.fase_motorino = giro(self.fase_motorino + (330.0 - 60.0 * sforzo) * self.t.dt);
            let f = self.fase_motorino;
            let y =
                seno(f) + 0.6 * seno(f * 2.0) + 0.35 * seno(f * 5.0) + 0.25 * self.caso.bianco();
            let y = y * forza.avanti() * (0.75 + 0.25 * sforzo) * 0.022;
            *a += y;
            *b += y;
        }
    }
}
