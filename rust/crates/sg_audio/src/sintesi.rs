//! La sintesi intera: riceve le fotografie del gioco e scrive campioni stereo. Dopo la partenza non prende memoria e
//! non aspetta nessuno: può girare nel filo della scheda audio.

use crate::base::{BLOCCO, Filtro, Livello, Tempi, curva};
use crate::colpi::{Interfaccia, Urti};
use crate::gomme::Gomme;
use crate::limite::Limite;
use crate::motori::Motori;
use crate::natura::Natura;
use crate::regia::{Fotogramma, Regia};
use crate::riverbero::Riverbero;
use crate::stato::{EventoSuono, StatoSuono, Vista, VoceMotore, Volumi};
use crate::traffico::Traffico;

/// Tutto ciò che il gioco manda al filo del suono in un fotogramma.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Messaggio {
    pub fotogramma: Fotogramma,
    pub volumi: Volumi,
    pub voce: VoceMotore,
}

/// Grandezze dello stato che si muovono con dolcezza prima di arrivare ai suoni.
#[derive(Clone, Copy, Debug, Default)]
struct Dolci {
    pronti: bool,
    valori: [Livello; 14],
}

impl Dolci {
    /// Avvicina ogni grandezza al suo valore (in circa 0,2 s) e la rimette nello stato.
    fn passa(&mut self, s: &mut StatoSuono, t: &Tempi) -> (f32, f32) {
        let mut galleria = f32::from(u8::from(s.in_galleria));
        let mut casco = f32::from(u8::from(s.vista == Vista::Casco));
        let lento = t.k(0.18);
        let svelto = t.k(0.06);
        let voci = [
            (&mut galleria, svelto),
            (&mut casco, svelto),
            (&mut s.velocita, svelto),
            (&mut s.bagnato, lento),
            (&mut s.muri_vicini, lento),
            (&mut s.pioggia, lento),
            (&mut s.vento, lento),
            (&mut s.fiume, lento),
            (&mut s.lago, lento),
            (&mut s.campane, lento),
            (&mut s.treno, lento),
            (&mut s.ambiente.citta, lento),
            (&mut s.ambiente.bosco, lento),
            (&mut s.ambiente.notte, lento),
        ];
        for (l, (x, k)) in self.valori.iter_mut().zip(voci) {
            l.verso(*x, if self.pronti { k } else { 1.0 });
            *x = l.ora;
        }
        self.pronti = true;
        (galleria, casco)
    }
}

pub(crate) struct Sintesi {
    t: Tempi,
    stato: StatoSuono,
    volumi: Volumi,
    voce: VoceMotore,
    dolci: Dolci,
    motori: Motori,
    gomme: Gomme,
    urti: Urti,
    natura: Natura,
    traffico: Traffico,
    interfaccia: Interfaccia,
    riverbero: Riverbero,
    ovatta: [Filtro; 4],
    vol_motore: Livello,
    vol_ambiente: Livello,
    vol_interfaccia: Livello,
    generale: Livello,
    /// 1 si gioca, 0 in pausa.
    corre: Livello,
    limite: Limite,
    /// È arrivato il primo messaggio.
    partita: bool,
    /// Campioni già pronti non ancora consegnati.
    pronti: [f32; BLOCCO * 2],
    letti: usize,
}

impl Sintesi {
    pub fn new(fc: f32, seme: u32) -> Self {
        let t = Tempi::new(fc);
        let v = Volumi::default();
        Self {
            t,
            stato: StatoSuono::default(),
            volumi: v,
            voce: VoceMotore::default(),
            dolci: Dolci::default(),
            motori: Motori::new(&t, seme),
            gomme: Gomme::new(&t, seme ^ 0x60),
            urti: Urti::new(&t, seme ^ 0x61),
            natura: Natura::new(&t, seme ^ 0x62),
            traffico: Traffico::new(&t, seme ^ 0x63),
            interfaccia: Interfaccia::new(&t),
            riverbero: Riverbero::new(&t),
            ovatta: [Filtro::new(&t, 1050.0, 0.62); 4],
            vol_motore: Livello::new(v.motore),
            vol_ambiente: Livello::new(v.ambiente),
            vol_interfaccia: Livello::new(v.interfaccia),
            generale: Livello::new(v.generale),
            corre: Livello::new(1.0),
            limite: Limite::new(&t),
            partita: false,
            pronti: [0.0; BLOCCO * 2],
            letti: BLOCCO * 2,
        }
    }

    pub fn ricevi(&mut self, m: &Messaggio) {
        if !self.partita {
            // i volumi scelti valgono dal primo campione, senza dissolvenza da quelli predefiniti
            self.partita = true;
            let v = m.volumi;
            self.vol_motore.ora = v.motore * v.motore;
            self.vol_ambiente.ora = v.ambiente * v.ambiente;
            self.vol_interfaccia.ora = v.interfaccia * v.interfaccia;
            self.generale.ora = if v.muto { 0.0 } else { v.generale * v.generale };
        }
        self.stato = m.fotogramma.stato;
        self.volumi = m.volumi;
        self.voce = m.voce;
        for c in m.fotogramma.colpi.iter().flatten() {
            self.motori.aggiungi(c);
        }
        for e in self.stato.eventi.iter() {
            match e {
                EventoSuono::Urto { forza } => self.urti.urto(forza),
                EventoSuono::Caduta { forza } => self.urti.caduta(forza),
                EventoSuono::Atterraggio { forza } => self.urti.atterraggio(forza),
                EventoSuono::Rintocco { forza } => self.natura.rintocco(forza),
                EventoSuono::Clic(tipo) => self.interfaccia.clic(tipo),
            }
        }
    }

    /// Riempie `uscita` (sinistra, destra, sinistra…). Il risultato non dipende da quanti campioni si chiedono per volta.
    pub fn rendi(&mut self, uscita: &mut [f32]) {
        for y in uscita {
            if self.letti >= self.pronti.len() {
                self.blocco();
                self.letti = 0;
            }
            *y = self.pronti[self.letti];
            self.letti += 1;
        }
    }

    fn blocco(&mut self) {
        let t = self.t;
        let mut s = self.stato;
        let (galleria, casco) = self.dolci.passa(&mut s, &t);
        let v = self.volumi;
        // l'orecchio sente il volume in modo circa quadratico: a metà cursore suona "metà"
        let k = t.k(0.03);
        let mut vol_motore = self.vol_motore.verso(v.motore * v.motore, k);
        let mut vol_ambiente = self.vol_ambiente.verso(v.ambiente * v.ambiente, k);
        let mut vol_interfaccia = self.vol_interfaccia.verso(v.interfaccia * v.interfaccia, k);
        let generale = if v.muto { 0.0 } else { v.generale * v.generale };
        let mut generale = self.generale.verso(generale, k);
        let mut corre = self.corre.verso(if s.pausa { 0.0 } else { 1.0 }, t.k(0.05));

        let (mut l, mut r) = ([0.0; BLOCCO], [0.0; BLOCCO]);
        if !(s.pausa && corre.v < 1e-4) {
            let (mut ml, mut mr) = ([0.0; BLOCCO], [0.0; BLOCCO]);
            self.motori.rendi(&s, self.voce, &mut ml, &mut mr);
            // vicino: gomme, urti, traffico (fa eco); lontano e aria: natura
            let (mut vl, mut vr) = ([0.0; BLOCCO], [0.0; BLOCCO]);
            self.gomme.rendi(&s, &mut vl, &mut vr);
            self.urti.rendi(s.strisciata, &mut vl, &mut vr);
            self.traffico
                .rendi(&s.traffico, s.bagnato, &mut vl, &mut vr);
            let (mut nl, mut nr) = ([0.0; BLOCCO], [0.0; BLOCCO]);
            let quanto = quanto(&s, galleria, casco);
            self.natura.rendi(&quanto, &mut nl, &mut nr);

            let mut eco = [0.0; BLOCCO];
            for i in 0..BLOCCO {
                let (m, a) = (vol_motore.avanti(), vol_ambiente.avanti());
                for x in [&mut ml[i], &mut mr[i]] {
                    *x *= m;
                }
                for x in [&mut vl[i], &mut vr[i], &mut nl[i], &mut nr[i]] {
                    *x *= a;
                }
                eco[i] = 0.5 * (ml[i] + mr[i] + vl[i] + vr[i]);
                l[i] = ml[i] + vl[i];
                r[i] = mr[i] + vr[i];
            }
            self.riverbero
                .rendi(&eco, galleria, s.muri_vicini, &mut l, &mut r);
            if casco > 1e-4 {
                // imbottitura e tappi: via gli acuti, il resto un po' più piano (due filtri in fila)
                for i in 0..BLOCCO {
                    for (canale, y) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                        let sordo = self.ovatta[canale].passa(*y).basse;
                        let sordo = 0.85
                            * (0.45 * sordo + 0.55 * self.ovatta[canale + 2].passa(sordo).basse);
                        *y += (sordo + 0.05 * *y - *y) * casco;
                    }
                }
            }
            for i in 0..BLOCCO {
                let c = corre.avanti();
                l[i] = (l[i] + nl[i]) * c;
                r[i] = (r[i] + nr[i]) * c;
            }
        }
        let mut clic = [0.0; BLOCCO];
        self.interfaccia.rendi(&mut clic);
        for i in 0..BLOCCO {
            let (g, c) = (generale.avanti(), clic[i] * vol_interfaccia.avanti());
            l[i] = (l[i] + c) * g;
            r[i] = (r[i] + c) * g;
        }
        self.limite.rendi(&mut l, &mut r);
        for i in 0..BLOCCO {
            self.pronti[i * 2] = l[i];
            self.pronti[i * 2 + 1] = r[i];
        }
    }
}

/// Sintesi fuori linea: per le prove, i confronti e i file WAV. Lo stesso seme dà gli stessi campioni.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuoriLinea {
    /// Campioni al secondo.
    pub frequenza: u32,
    pub seme: u32,
    /// Secondi tra due fotogrammi del gioco.
    pub fotogramma: f64,
    pub volumi: Volumi,
    pub voce: VoceMotore,
}

impl Default for FuoriLinea {
    fn default() -> Self {
        Self {
            frequenza: 48_000,
            seme: 1,
            fotogramma: 1.0 / 60.0,
            volumi: Volumi::default(),
            voce: VoceMotore::default(),
        }
    }
}

impl FuoriLinea {
    /// Ritardo del limitatore finale, in campioni.
    pub const RITARDO: usize = Limite::RITARDO;

    /// `durata` secondi di suono stereo (sinistra, destra, sinistra…); `stato` riceve il tempo di ogni fotogramma.
    pub fn sintetizza(&self, mut stato: impl FnMut(f64) -> StatoSuono, durata: f64) -> Vec<f32> {
        let fc = f64::from(self.frequenza.max(8000));
        let passo = self.fotogramma.max(1e-3);
        let totale = (durata.max(0.0) * fc) as usize;
        let mut sintesi = Sintesi::new(fc as f32, self.seme);
        let mut regia = Regia::new(self.seme);
        let mut uscita = vec![0.0; totale * 2];
        let mut n = 0;
        let mut fatti = 0;
        while fatti < totale {
            let tempo = n as f64 * passo;
            let fotogramma = regia.fotogramma(&stato(tempo), if n == 0 { 0.0 } else { passo });
            sintesi.ricevi(&Messaggio {
                fotogramma,
                volumi: self.volumi.pulito(),
                voce: self.voce,
            });
            n += 1;
            let fine = ((n as f64 * passo * fc).round() as usize).min(totale);
            sintesi.rendi(&mut uscita[fatti * 2..fine * 2]);
            fatti = fine;
        }
        uscita
    }
}

/// `durata` secondi di suono stereo a 48 kHz con le impostazioni predefinite.
pub fn sintetizza(stato: impl FnMut(f64) -> StatoSuono, durata: f64) -> Vec<f32> {
    FuoriLinea::default().sintetizza(stato, durata)
}

/// Quanto si sente di ogni cosa della natura: in galleria l'aperto sparisce, nel casco si attenua.
pub(crate) fn quanto(s: &StatoSuono, galleria: f32, casco: f32) -> crate::natura::Quanto {
    let aperto = 1.0 - galleria;
    let fuori = aperto * (1.0 - 0.6 * casco);
    let (uccelli, grilli) = crate::natura::animali(
        s.ambiente.bosco,
        s.ambiente.citta,
        s.ambiente.notte,
        s.pioggia,
    );
    // con la moto lanciata il vento copre tutto il resto
    let v = s.velocita.abs();
    let coperto = 1.0 - 0.85 * curva(v, 8.0, 35.0);
    crate::natura::Quanto {
        corsa: v,
        casco,
        vento: s.vento * aperto,
        pioggia: s.pioggia * aperto,
        fiume: s.fiume * fuori,
        lago: s.lago * fuori,
        bosco: s.ambiente.bosco * fuori,
        citta: s.ambiente.citta * fuori,
        uccelli: uccelli * fuori * coperto,
        grilli: grilli * fuori * coperto,
        campane: s.campane * fuori,
        treno: s.treno * fuori,
    }
}
