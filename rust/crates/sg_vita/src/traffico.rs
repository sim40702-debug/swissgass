//! Chi guida: veicoli che seguono le corsie, si tengono a distanza, danno la precedenza e rispettano chi gioca.
//!
//! La regola che tiene insieme tutto: per entrare in un incrocio si **prenota** ogni pezzo fino alla prossima corsia
//! dove ci si può fermare con tutta la coda, e due pezzi che si toccano non si prenotano insieme. Così nessuno resta
//! fermo in mezzo e nessuno si tocca. Precedenze e semafori decidono solo chi prenota prima.
//!
//! Passi fissi: con gli stessi ingressi il risultato è sempre lo stesso.

use crate::corsie::{Corsie, Elemento, LATO_ZONA, attrae, zona};
use crate::mezzi::{Mezzo, Misure};
use glam::{DVec2, DVec3};
use sg_forme::arredo::accesa;
use sg_forme::caso::Caso;
use std::collections::VecDeque;
use std::sync::Arc;

/// Passo della simulazione (s).
pub const PASSO: f64 = 1.0 / 30.0;
/// Fin dove vive il traffico attorno a chi gioca (m).
pub const RAGGIO: f64 = 430.0;
/// Oltre questa distanza un'auto è di pochi punti: può comparire anche davanti agli occhi.
const LONTANO: f64 = 350.0;
/// Mai più di tanti veicoli.
pub const MASSIMO: usize = 44;
/// Quanto dietro a chi precede ci si ferma.
const DISTACCO: f64 = 2.0;
const FRENATA: f64 = 2.0;

/// Il veicolo di chi gioca.
#[derive(Clone, Copy, Debug)]
pub struct Giocatore {
    pub p: DVec3,
    /// 0 = nord, come nella fisica.
    pub angolo: f64,
    pub velocita: f64,
    /// Mezza lunghezza e mezza larghezza.
    pub mezzo: [f64; 2],
}

impl Giocatore {
    fn verso(&self) -> DVec2 {
        DVec2::new(-self.angolo.sin(), -self.angolo.cos())
    }
}

/// Da dove si guarda: serve a non far comparire niente davanti agli occhi.
#[derive(Clone, Copy, Debug)]
pub struct Sguardo {
    pub p: DVec3,
    pub avanti: DVec3,
    /// Coseno di metà dell'angolo che si vede (in diagonale, con un margine).
    pub coseno: f64,
}

impl Sguardo {
    pub fn vede(&self, p: DVec3) -> bool {
        let d = p - self.p;
        let l = d.length();
        l < 12.0 || d.dot(self.avanti) > l * self.coseno
    }
}

/// Tutto ciò che il traffico deve sapere a ogni passo.
#[derive(Clone, Copy, Debug)]
pub struct Situazione {
    pub giocatore: Option<Giocatore>,
    /// Attorno a dove vive il traffico.
    pub centro: DVec3,
    pub sguardo: Option<Sguardo>,
    /// Orologio dei semafori (lo stesso che accende le lampade).
    pub tempo: f32,
    /// 0-1, da `Impostazioni.partita.traffico`.
    pub densita: f32,
    /// 0-24.
    pub ora: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Foto {
    /// Metri fatti in tutto, scarto di lato.
    fatti: f64,
    lato: f64,
}

/// Perché non si entra ancora in un incrocio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Perche {
    #[default]
    Niente,
    Semaforo,
    /// Dopo l'incrocio non c'è posto.
    Coda,
    /// Qualcuno (id) è già su un pezzo che tocca il mio.
    Occupato(u32, u32),
    /// Arriva qualcuno con la precedenza.
    Precedenza(u32, u32),
    /// Si lascia passare chi aspetta da tanto.
    Cortesia(u32),
    Giocatore,
}

/// Un veicolo in strada.
#[derive(Clone, Debug)]
pub struct Veicolo {
    pub id: u32,
    pub mezzo: Mezzo,
    pub colore: u8,
    pub velocita: f64,
    pub accelera: f64,
    /// Elementi percorsi e da percorrere; `qui` è quello dove sta il paraurti davanti.
    strada: VecDeque<u32>,
    qui: usize,
    s: f64,
    /// Ultimo elemento prenotato.
    fino: usize,
    /// Scarto dalla mezzeria della corsia, a destra (negativo = si sta superando).
    lato: f64,
    supera: bool,
    fretta: f64,
    /// Secondi fermo al cancello di un incrocio.
    attesa: f64,
    /// Secondi dietro a chi gioca che va piano.
    paziente: f64,
    fatti: f64,
    prima: Foto,
    pub frena: bool,
    fermo: f64,
    pub perche: Perche,
}

/// Dove disegnare un veicolo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Posa {
    /// A terra, a metà tra gli assi.
    pub p: DVec3,
    pub angolo: f64,
    /// In salita = positivo.
    pub pende: f64,
    /// Angolo delle ruote davanti, positivo a sinistra.
    pub sterzo: f64,
    pub fatti: f64,
    /// -1 freccia a destra, 1 a sinistra.
    pub freccia: i8,
    pub galleria: bool,
}

/// Un veicolo su un elemento: lo occupa col corpo oppure lo ha prenotato.
#[derive(Clone, Copy, Debug)]
struct Presenza {
    elemento: u32,
    chi: u32,
    /// Coda e muso in metri dall'inizio dell'elemento.
    coda: f64,
    muso: f64,
    /// Velocità lungo l'elemento.
    v: f64,
}

/// Il traffico attorno a chi gioca, su una regione.
pub struct Traffico {
    pub corsie: Arc<Corsie>,
    pub veicoli: Vec<Veicolo>,
    caso: Caso,
    prossimo: u32,
    presenze: Vec<Presenza>,
    accumulato: f64,
    voluti: usize,
    /// Corsie vicine e somma dei pesi.
    pesi: Vec<(u32, f32)>,
    centro_pesi: Option<DVec2>,
    /// Primo riempimento: si può nascere ovunque.
    vuoto: bool,
}

fn curva_oraria(ora: f32) -> f32 {
    // molta gente alle 7-8 e alle 17-18, quasi nessuno alle 3
    let g = |c: f32, l: f32| (-((ora - c) / l).powi(2)).exp();
    let giorno = 0.12
        + 0.62
            * (1.0 / (1.0 + (-(ora - 6.3) * 2.0).exp()))
            * (1.0 / (1.0 + ((ora - 21.2) * 1.1).exp()));
    (giorno + 0.26 * g(7.6, 1.0) + 0.3 * g(17.4, 1.4)).min(1.0)
}

impl Traffico {
    pub fn nuovo(corsie: Arc<Corsie>, seme: u64) -> Self {
        Self {
            corsie,
            veicoli: Vec::new(),
            caso: Caso::nuovo(seme),
            prossimo: 1,
            presenze: Vec::new(),
            accumulato: 0.0,
            voluti: 0,
            pesi: Vec::new(),
            centro_pesi: None,
            vuoto: true,
        }
    }

    /// Si ricomincia da una strada vuota (cambio di posto).
    pub fn svuota(&mut self) {
        self.veicoli.clear();
        self.centro_pesi = None;
        self.vuoto = true;
    }

    /// Si passa alla rete di un'altra regione: chi ha una corsia uguale anche di là continua, gli altri spariscono.
    pub fn cambia_rete(&mut self, nuove: Arc<Corsie>) {
        let vecchie = std::mem::replace(&mut self.corsie, nuove.clone());
        self.centro_pesi = None;
        self.presenze.clear();
        self.veicoli.retain_mut(|v| {
            let (p, d, m) = (v.muso(&vecchie), v.direzione(&vecchie), v.mezzo.misure());
            let (zx, zz) = zona(p.x, p.z);
            let trovata = (-1..=1)
                .flat_map(|a| (-1..=1).map(move |b| (zx + a, zz + b)))
                .find_map(|z| {
                    nuove.zone.get(&z)?.iter().find_map(|i| {
                        let e = &nuove.elementi[*i as usize];
                        let (s, lato, y) = e.proietta(p)?;
                        let buona =
                            lato.abs() < 1.0 && y.abs() < 2.0 && e.direzione(s).dot(d) > 0.95;
                        (buona && e.capiente(m.lungo) && s > m.lungo && s < e.lungo - 2.0)
                            .then_some((*i, s))
                    })
                });
            if let Some((i, s)) = trovata {
                v.strada = VecDeque::from([i]);
                (v.qui, v.fino, v.s) = (0, 0, s);
                v.perche = Perche::Niente;
            }
            trovata.is_some()
        });
    }

    /// Fa passare `dt` secondi. Ritorna quanto si è tra l'ultimo passo e il prossimo (0-1), per [`Self::posa`].
    pub fn avanza(&mut self, dt: f64, q: &Situazione) -> f64 {
        self.accumulato = (self.accumulato + dt).min(PASSO * 4.0);
        while self.accumulato >= PASSO {
            self.accumulato -= PASSO;
            self.passo(q);
        }
        self.accumulato / PASSO
    }

    /// Riempie subito le strade e le lascia girare un poco: all'inizio e dopo uno spostamento.
    pub fn prepara(&mut self, q: &Situazione, secondi: f64) {
        for _ in 0..(secondi / PASSO) as usize {
            self.passo(q);
        }
    }

    pub fn passo(&mut self, q: &Situazione) {
        if q.densita <= 0.0 {
            self.veicoli.clear();
            self.vuoto = true;
            return;
        }
        self.popola(q);
        self.segna();
        let rete = self.corsie.clone();
        for i in 0..self.veicoli.len() {
            self.prenota(i, &rete, q);
        }
        for i in 0..self.veicoli.len() {
            self.guida(i, &rete, q);
        }
    }

    // ------------------------------------------------------------------------------------------------ nascere, sparire

    fn popola(&mut self, q: &Situazione) {
        let c = DVec2::new(q.centro.x, q.centro.z);
        // salto lontano: si ricomincia
        if self.centro_pesi.is_some_and(|p| p.distance(c) > RAGGIO) {
            self.svuota();
        }
        if self.centro_pesi.is_none_or(|p| p.distance(c) > 60.0) {
            self.centro_pesi = Some(c);
            self.pesa(c);
        }
        let km_pesati: f32 = self.pesi.iter().map(|p| p.1).sum();
        self.voluti =
            ((km_pesati * q.densita * 1.15 * curva_oraria(q.ora)).round() as usize).min(MASSIMO);
        let rete = self.corsie.clone();
        let fuori = |v: &Veicolo| {
            let p = v.muso(&rete);
            let d = p.distance(q.centro);
            let visto = q.sguardo.is_some_and(|s| s.vede(p));
            // alla fine delle strade che si conoscono si esce di scena
            let fine = v.qui + 1 == v.strada.len()
                && v.s > rete.elementi[v.strada[v.qui] as usize].lungo - 3.0;
            d > RAGGIO + 60.0
                || (d > RAGGIO - 60.0 && !visto)
                || ((v.fermo > 150.0 || fine) && (!visto || d > LONTANO))
        };
        self.veicoli.retain(|v| !fuori(v));
        if self.pesi.is_empty() {
            return;
        }
        let manca = self.voluti.saturating_sub(self.veicoli.len());
        let prove = if self.vuoto { manca * 6 } else { manca.min(3) };
        for _ in 0..prove {
            if self.veicoli.len() >= self.voluti {
                break;
            }
            self.nasce(q, km_pesati);
        }
        self.vuoto = false;
    }

    /// Le corsie attorno e quanto pesano (chilometri per attrazione).
    fn pesa(&mut self, c: DVec2) {
        let n = (RAGGIO / LATO_ZONA).ceil() as i32;
        let (zx, zz) = zona(c.x, c.y);
        let mut v: Vec<u32> = Vec::new();
        for ix in zx - n..=zx + n {
            for iz in zz - n..=zz + n {
                v.extend(self.corsie.zone.get(&(ix, iz)).into_iter().flatten());
            }
        }
        v.sort_unstable();
        v.dedup();
        self.pesi = v
            .into_iter()
            .map(|i| {
                let e = &self.corsie.elementi[i as usize];
                // conta solo il pezzo dentro il cerchio
                let k = (e.lungo / 20.0).ceil().max(1.0) as usize;
                let dentro = (0..k)
                    .filter(|j| {
                        let p = e.punto(e.lungo * (*j as f64 + 0.5) / k as f64);
                        DVec2::new(p.x, p.z).distance(c) < RAGGIO
                    })
                    .count();
                (
                    i,
                    (e.lungo * dentro as f64 / k as f64 / 1000.0) as f32 * attrae(e.tipo),
                )
            })
            .filter(|p| p.1 > 0.0)
            .collect();
    }

    fn nasce(&mut self, q: &Situazione, totale: f32) {
        let mut t = self.caso.uno() * totale;
        let mut scelto = self.pesi[self.pesi.len() - 1].0;
        for (i, p) in &self.pesi {
            t -= p;
            if t < 0.0 {
                scelto = *i;
                break;
            }
        }
        let rete = self.corsie.clone();
        let e = &rete.elementi[scelto as usize];
        let buio = f32::from(!(6.0..21.5).contains(&q.ora));
        let mezzo = Mezzo::a_caso(&mut self.caso, e.pesanti, buio);
        let m = mezzo.misure();
        if !e.capiente(m.lungo) {
            return;
        }
        let s = m.lungo + 1.0 + (e.lungo - m.lungo - 2.0) * f64::from(self.caso.uno());
        let p = e.punto(s);
        let d = p.distance(q.centro);
        let visto = q.sguardo.is_some_and(|g| g.vede(p));
        let giocatore = q.giocatore.map_or(f64::MAX, |g| g.p.distance(p));
        let buona = if self.vuoto {
            giocatore > 18.0 && d < RAGGIO
        } else {
            d < RAGGIO && (d > LONTANO || (!visto && d > 160.0))
        };
        let v = e.limite_a(s) * 0.85;
        let libero = |o: &Veicolo| {
            o.strada.get(o.qui) != Some(&scelto) || {
                let (a, b) = (o.s - o.mezzo.misure().lungo, o.s);
                s < a - 4.0 - v * 1.4 || s - m.lungo > b + 4.0 + o.velocita * 1.4
            }
        };
        if !buona || !self.veicoli.iter().all(libero) {
            return;
        }
        // chi ha già prenotato l'incrocio dopo questa corsia deve trovarla libera
        let prenotata =
            |o: &Veicolo| (o.qui..o.fino).any(|k| o.strada[k] == scelto && (k > o.qui || o.s < s));
        if self.veicoli.iter().any(prenotata) {
            return;
        }
        // qualcuno sta già arrivando qui da un incrocio, o ha ancora la coda qui
        let occupato = |o: &Presenza| {
            o.elemento == scelto
                && (o.muso <= 0.0 && s < m.lungo + 25.0
                    || o.muso > 0.0 && s > o.coda - 4.0 - v * 1.4 && s - m.lungo < o.muso + 4.0)
        };
        if self.presenze.iter().any(occupato) {
            return;
        }
        let colore = mezzo.colore(&mut self.caso);
        let id = self.prossimo;
        self.prossimo += 1;
        self.veicoli.push(Veicolo {
            id,
            mezzo,
            colore,
            velocita: v.min(self.liberi_davanti(&rete, scelto, s, v)),
            accelera: 0.0,
            strada: VecDeque::from([scelto]),
            qui: 0,
            s,
            fino: 0,
            lato: 0.0,
            supera: false,
            fretta: m.fretta * f64::from(self.caso.tra(0.9, 1.08)),
            attesa: 0.0,
            paziente: 0.0,
            fatti: 0.0,
            prima: Foto::default(),
            frena: false,
            fermo: 0.0,
            perche: Perche::Niente,
        });
    }

    /// Velocità con cui si può nascere senza dover inchiodare alla fine della corsia.
    fn liberi_davanti(&self, rete: &Corsie, e: u32, s: f64, v: f64) -> f64 {
        let resta = (rete.elementi[e as usize].lungo - s - 1.0).max(0.0);
        v.min((2.0 * FRENATA * 0.8 * resta).sqrt())
    }

    // ------------------------------------------------------------------------------------------------ chi c'è dove

    /// Rifà l'elenco di chi occupa o ha prenotato ogni elemento.
    fn segna(&mut self) {
        self.presenze.clear();
        for (i, v) in self.veicoli.iter().enumerate() {
            v.presenze(&self.corsie, i as u32, &mut self.presenze);
        }
        self.presenze.sort_unstable_by_key(|p| (p.elemento, p.chi));
    }

    fn su(&self, elemento: u32) -> &[Presenza] {
        let a = self.presenze.partition_point(|p| p.elemento < elemento);
        let b = self.presenze.partition_point(|p| p.elemento <= elemento);
        &self.presenze[a..b]
    }

    // ------------------------------------------------------------------------------------------------ incroci

    fn prenota(&mut self, i: usize, rete: &Corsie, q: &Situazione) {
        self.allunga(i, rete);
        // l'incrocio era prenotato, ma adesso arriva chi gioca: finché si riesce a fermarsi si rinuncia
        if let Some(g) = &q.giocatore {
            let v = &self.veicoli[i];
            let lungo = v.mezzo.misure().lungo;
            let mut resta = -v.s;
            for k in v.qui..v.fino {
                let e = &rete.elementi[v.strada[k] as usize];
                resta += e.lungo;
                if e.capiente(lungo) {
                    let fila: Vec<u32> = v.strada.range(k + 1..=v.fino).copied().collect();
                    if resta > v.velocita * v.velocita / 6.0 + 1.0
                        && passa_chi_gioca(v, g, &fila, rete, resta)
                    {
                        self.veicoli[i].fino = k;
                    }
                    break;
                }
            }
        }
        let v = &self.veicoli[i];
        let m = v.mezzo.misure();
        let resta = v.al_cancello(rete);
        if v.fino + 1 >= v.strada.len() {
            return;
        }
        // si decide quando comincerebbe la frenata, con un secondo di margine
        let decide = v.velocita * v.velocita / (2.0 * FRENATA * 0.8) + v.velocita * 1.3 + 6.0;
        if resta > decide {
            return;
        }
        // decide solo il primo della fila
        let sua = v.strada[v.fino];
        let mio_muso = rete.elementi[sua as usize].lungo - resta;
        if self.su(sua).iter().any(|p| {
            p.chi as usize != i
                && p.muso > mio_muso
                && self.veicoli[p.chi as usize].strada[self.veicoli[p.chi as usize].fino] == sua
        }) {
            return;
        }
        let corsia = &rete.elementi[sua as usize];
        if let Some(fase) = corsia.semaforo
            && !accesa(2, q.tempo, fase)
        {
            // col giallo passa solo chi non riesce più a fermarsi bene
            let giallo = !accesa(0, q.tempo, fase) && accesa(1, q.tempo, fase);
            if !giallo || resta > v.velocita * v.velocita / (2.0 * 3.2) {
                self.veicoli[i].perche = Perche::Semaforo;
                return;
            }
        }
        // la fila di pezzi fino alla prossima corsia capiente
        let mut fila: Vec<u32> = Vec::with_capacity(6);
        let mut buona = false;
        for k in v.fino + 1..v.strada.len() {
            let e = &rete.elementi[v.strada[k] as usize];
            fila.push(v.strada[k]);
            if e.capiente(m.lungo) || e.dopo.is_empty() {
                buona = true;
                break;
            }
        }
        if !buona && fila.len() < 14 {
            return;
        }
        let nuovo = v.fino + fila.len();
        let attesa = v.attesa;
        let perche = self.libera(i, &fila, rete, q, resta, attesa);
        self.veicoli[i].perche = perche;
        if perche == Perche::Niente {
            let v = &mut self.veicoli[i];
            v.fino = nuovo;
            v.attesa = 0.0;
            // la prenotazione vale subito per chi viene dopo in questo passo
            let v = &self.veicoli[i];
            let mut mie = Vec::with_capacity(8);
            v.presenze(rete, i as u32, &mut mie);
            self.presenze.retain(|p| p.chi != i as u32);
            for p in mie {
                let k = self
                    .presenze
                    .partition_point(|o| (o.elemento, o.chi) < (p.elemento, p.chi));
                self.presenze.insert(k, p);
            }
        }
    }

    fn libera(
        &self,
        i: usize,
        fila: &[u32],
        rete: &Corsie,
        q: &Situazione,
        resta: f64,
        attesa: f64,
    ) -> Perche {
        let v = &self.veicoli[i];
        let m = v.mezzo.misure();
        let io = i as u32;
        // 1. posto in fondo
        let ultima = fila[fila.len() - 1];
        let fine = &rete.elementi[ultima as usize];
        if !fine.dopo.is_empty() {
            let mut spazio = fine.lungo;
            let mut in_arrivo = 0.0;
            for p in self.su(ultima).iter().filter(|p| p.chi != io) {
                if p.muso > 0.0 {
                    spazio = spazio.min(p.coda + p.v * 1.5);
                } else {
                    in_arrivo += p.muso - p.coda + DISTACCO + 0.5;
                }
            }
            if spazio - in_arrivo < m.lungo + DISTACCO {
                return Perche::Coda;
            }
        }
        // su un pezzo di passaggio qualcuno aspetta ancora di sapere se può andare avanti: non lo si chiude dietro
        for e in &fila[..fila.len() - 1] {
            let fermo = |p: &Presenza| {
                let o = &self.veicoli[p.chi as usize];
                p.chi != io
                    && p.muso > 0.0
                    && o.strada[o.fino] == *e
                    && !rete.elementi[*e as usize].dopo.is_empty()
            };
            if self.su(*e).iter().any(fermo) {
                return Perche::Coda;
            }
        }
        // 2. pezzi che si toccano con altri
        let mut da_qui = resta;
        for e in fila {
            let el = &rete.elementi[*e as usize];
            for c in &el.conflitti {
                let fine_altro = f64::from(c.fine_altro);
                let conta = |j: usize| {
                    !c.solo_pesanti || v.mezzo.pesante() || self.veicoli[j].mezzo.pesante()
                };
                for p in self.su(c.altro) {
                    let largo = if v.mezzo.pesante() || self.veicoli[p.chi as usize].mezzo.pesante()
                    {
                        2.0
                    } else {
                        0.0
                    };
                    if p.chi != io && p.coda < fine_altro + largo && conta(p.chi as usize) {
                        return Perche::Occupato(self.veicoli[p.chi as usize].id, c.altro);
                    }
                }
                // cortesia: chi aspetta da tanto passa prima di chi arriva adesso (se si riesce ancora a fermarsi)
                let gia = matches!(v.perche, Perche::Cortesia(_));
                if gia || resta > v.velocita * v.velocita / (2.0 * FRENATA) {
                    for (j, o) in self.veicoli.iter().enumerate() {
                        let aspetta_me = matches!(o.perche, Perche::Occupato(q, _) if q == v.id);
                        if j != i
                            && !aspetta_me
                            && o.attesa > 10.0
                            && (attesa < 9.0 || o.attesa > attesa + 20.0)
                            && o.vuole_passare(c.altro, rete)
                            && conta(j)
                        {
                            return Perche::Cortesia(o.id);
                        }
                    }
                }
                if !c.cedo {
                    continue;
                }
                // chi arriva con la precedenza
                let metri = da_qui + f64::from(c.fine_mio) + m.lungo;
                let mio_tempo = tempo_per(metri, v.velocita, 1.5, el.limite_a(0.0).max(5.0));
                for (j, o) in self.veicoli.iter().enumerate() {
                    if j != i
                        && self.arriva(
                            i,
                            j,
                            o,
                            c.altro,
                            f64::from(c.inizio_altro),
                            rete,
                            q.tempo,
                            mio_tempo,
                            attesa,
                        )
                    {
                        return Perche::Precedenza(o.id, c.altro);
                    }
                }
            }
            da_qui += el.lungo;
        }
        // 3. chi gioca passa di qui nei prossimi secondi
        if let Some(g) = &q.giocatore
            && passa_chi_gioca(v, g, fila, rete, resta)
        {
            return Perche::Giocatore;
        }
        Perche::Niente
    }

    /// Il veicolo `o` arriverà su `elemento` prima che io abbia finito, e devo aspettarlo?
    fn arriva(
        &self,
        i: usize,
        j: usize,
        o: &Veicolo,
        elemento: u32,
        inizio: f64,
        rete: &Corsie,
        tempo: f32,
        mio_tempo: f64,
        attesa: f64,
    ) -> bool {
        let mut d = rete.elementi[o.strada[o.qui] as usize].lungo - o.s;
        if d > 140.0 {
            return false;
        }
        for k in o.qui + 1..o.strada.len() {
            if o.strada[k] == elemento {
                // fermo al rosso, o fermo da meno di me: non conta
                let cancello = &rete.elementi[o.strada[o.fino] as usize];
                if k > o.fino && cancello.semaforo.is_some_and(|f| !accesa(2, tempo, f)) {
                    return false;
                }
                if k > o.fino
                    && o.velocita < 0.4
                    && (o.attesa == 0.0 || (attesa, j) > (o.attesa, i))
                {
                    return false;
                }
                if o.perche == Perche::Cortesia(self.veicoli[i].id) {
                    return false;
                }
                // chi aspetta da molto si accontenta di un varco più piccolo
                let margine = if attesa > 8.0 { -0.8 } else { 1.0 };
                return (d + inizio) / o.velocita.max(2.5) < mio_tempo + margine;
            }
            d += rete.elementi[o.strada[k] as usize].lungo;
            if d > 140.0 {
                return false;
            }
        }
        false
    }

    /// Sceglie dove andare finché c'è strada nota davanti.
    fn allunga(&mut self, i: usize, rete: &Corsie) {
        let v = &mut self.veicoli[i];
        let m = v.mezzo.misure();
        loop {
            // servono: la fila fino alla corsia capiente dopo quella prenotata, e un poco di vista
            let avanti: f64 = (v.qui..v.strada.len())
                .map(|k| rete.elementi[v.strada[k] as usize].lungo)
                .sum::<f64>()
                - v.s;
            let ultima = &rete.elementi[v.strada[v.strada.len() - 1] as usize];
            let capiente = ultima.capiente(m.lungo);
            if ultima.dopo.is_empty()
                || (avanti > 90.0 && capiente && v.strada.len() > v.fino + 1)
                || v.strada.len() > v.qui + 40
            {
                break;
            }
            // dove si va: meglio non ripassare di qui (in rotonda al massimo un giro) e non infilare un camion nei vicoli
            let voglia = |d: &(u32, f32)| {
                let giro = v.strada.iter().rev().take(24).any(|p| *p == d.0)
                    || !porta_altrove(rete, d.0, &v.strada, m.lungo, 9);
                let stretto = v.mezzo.pesante() && !rete.elementi[d.0 as usize].pesanti;
                d.1 * if giro { 1e-4 } else { 1.0 } * if stretto { 1e-2 } else { 1.0 }
            };
            let pesi: Vec<f32> = ultima.dopo.iter().map(voglia).collect();
            let k = self.caso.pesato(&pesi);
            v.strada.push_back(ultima.dopo[k].0);
        }
        // si dimentica ciò che la coda ha lasciato
        while v.qui > 0 {
            let dietro: f64 = v.s
                + (1..v.qui)
                    .map(|k| rete.elementi[v.strada[k] as usize].lungo)
                    .sum::<f64>();
            if dietro < m.lungo + 6.0 {
                break;
            }
            v.strada.pop_front();
            v.qui -= 1;
            v.fino -= 1;
        }
    }

    // ------------------------------------------------------------------------------------------------ guidare

    fn guida(&mut self, i: usize, rete: &Corsie, q: &Situazione) {
        let v = &self.veicoli[i];
        let m = v.mezzo.misure();
        let vel = v.velocita;
        let vista = (vel * vel / (2.0 * FRENATA) + vel * 2.0 + 14.0).min(130.0);
        // 1. quanto si può andare
        let e = &rete.elementi[v.strada[v.qui] as usize];
        let mut voluta = e.limite_a(v.s);
        let mut d = e.lungo - v.s;
        // 2. ostacoli: (distanza dal muso, velocità, distacco voluto)
        let mut ostacoli: [(f64, f64, f64); 4] = [(f64::MAX, 0.0, DISTACCO); 4];
        // il cancello: fine di ciò che è prenotato
        let cancello = v.al_cancello(rete);
        let deve_fermarsi = v.fino + 1 < v.strada.len()
            || !rete.elementi[v.strada[v.fino] as usize].dopo.is_empty();
        if deve_fermarsi {
            ostacoli[0] = (cancello, 0.0, 0.7);
        }
        // passaggi pedonali con semaforo a metà corsia
        for k in v.qui..=v.fino {
            let el = &rete.elementi[v.strada[k] as usize];
            let base = if k == v.qui { -v.s } else { d - 0.0 };
            for (s, fase) in &el.passaggi {
                let resta = base + s;
                let rosso = accesa(0, q.tempo, *fase);
                let giallo = accesa(1, q.tempo, *fase) && !accesa(2, q.tempo, *fase);
                if resta > 0.0
                    && resta < ostacoli[0].0
                    && (rosso || giallo && resta > vel * vel / 6.4)
                {
                    ostacoli[0] = (resta, 0.0, 0.7);
                }
            }
            if k > v.qui {
                d += el.lungo;
            }
            if d > vista {
                break;
            }
        }
        // 3. chi precede, elemento per elemento
        let mut inizio = -v.s;
        let mut davanti = (f64::MAX, 0.0);
        for k in v.qui..v.strada.len() {
            let n = v.strada[k];
            let el = &rete.elementi[n as usize];
            for p in self.su(n) {
                if p.chi as usize != i && p.muso > 0.0 && p.muso > -inizio {
                    let gap = inizio + p.coda;
                    if gap < davanti.0 {
                        davanti = (gap, p.v);
                    }
                }
            }
            // chi parte dalla stessa corsia per un'altra svolta: finché le due curve sono vicine è davanti a me
            if !el.corsia && k > 0 {
                let prima = &rete.elementi[v.strada[k - 1] as usize];
                for (f, _) in prima.dopo.iter().filter(|f| f.0 != n) {
                    for p in self.su(*f) {
                        if p.chi as usize == i || p.muso <= 0.0 || p.muso < -inizio {
                            continue;
                        }
                        let coda = p.coda.max(0.0);
                        let a = rete.elementi[*f as usize].punto(coda);
                        if p.coda < 0.0
                            || el
                                .proietta(a)
                                .is_some_and(|r| r.1.abs() < (m.largo + 2.0) / 2.0 + 0.15)
                        {
                            let gap = inizio + p.coda;
                            if gap < davanti.0 {
                                davanti = (gap, p.v);
                            }
                        }
                    }
                }
            }
            if k > v.qui {
                let v0 = el.limite_a(0.0);
                voluta = voluta.min((v0 * v0 + 2.0 * 1.4 * inizio.max(0.0)).sqrt());
            }
            inizio += el.lungo;
            if inizio > vista {
                break;
            }
        }
        ostacoli[1] = (davanti.0, davanti.1, DISTACCO);
        // 4. chi gioca
        let mut lato_voluto = 0.0;
        let mut supera = false;
        let mut paziente = 0.0;
        if let Some(g) = &q.giocatore
            && let Some((gap, scarto, vg)) = self.trova_giocatore(v, rete, g, vista)
        {
            let ingombro = m.largo / 2.0 + g.mezzo[1];
            let mut di_lato = (scarto - v.lato).abs();
            if g.velocita > 2.0 && g.verso().dot(v.direzione(rete)).abs() < 0.85 {
                // attraversa: conta dove sarà quando ci arrivo io
                let t = gap.max(0.0) / vel.max(2.0) + 0.3;
                let f = g.verso() * (g.velocita * t);
                let poi = Giocatore {
                    p: g.p + DVec3::new(f.x, 0.0, f.y),
                    ..*g
                };
                di_lato = if gap < 0.5 {
                    f64::MAX // il muso è già passato: via di qui
                } else {
                    self.trova_giocatore(v, rete, &poi, vista)
                        .map_or(f64::MAX, |r| (r.1 - v.lato).abs())
                };
            }
            if di_lato < ingombro + 0.45 && gap > -m.lungo - g.mezzo[0] {
                // davanti a me; se è già di fianco si va piano e basta
                if gap > -0.5 {
                    // da fermo resta lo spazio per uscire di lato
                    ostacoli[2] = (gap, vg, if vg < 2.0 && !v.supera { 6.5 } else { 2.0 });
                } else if di_lato < ingombro + 0.1 {
                    ostacoli[2] = (0.0, 0.0, 1.0);
                }
            }
            // si passa oltre chi va piano, se dall'altra parte non arriva nessuno
            let piano = vg < voluta * 0.55 && vg > -1.0;
            let vicino = gap < 28.0 && gap > -(m.lungo + 2.0 * g.mezzo[0] + 3.0);
            if piano && vicino {
                paziente = v.paziente + PASSO;
                let serve = scarto - ingombro - 0.95;
                let pazienza = if vg < 1.0 { 1.2 } else { 2.5 };
                if serve >= -0.05 && scarto > 0.0 {
                    supera = true; // c'è posto senza spostarsi
                } else if scarto < 0.0 && scarto + ingombro + 0.55 < e.destra - m.largo / 2.0 {
                    // sta verso il centro della strada: si passa piano a destra
                    supera = true;
                    lato_voluto = (scarto + ingombro + 0.55).max(0.0);
                } else if (v.supera || paziente > pazienza)
                    && self.puo_superare(i, rete, gap, serve, vg, m)
                {
                    supera = true;
                    lato_voluto = serve;
                }
                if supera && gap < 14.0 {
                    voluta = voluta.min(vg.max(0.0) + 8.0);
                }
            }
        }
        // chi gioca sta per tagliarmi la strada
        if let Some(g) = &q.giocatore
            && g.velocita > 1.5
        {
            let d = g.verso();
            if d.dot(v.direzione(rete)) < 0.9 {
                for t in [0.5, 1.0, 1.6] {
                    let f = d * (g.velocita * t);
                    let poi = Giocatore {
                        p: g.p + DVec3::new(f.x, 0.0, f.y),
                        ..*g
                    };
                    if let Some((gap, scarto, vg)) = self.trova_giocatore(v, rete, &poi, vista)
                        && (scarto - v.lato).abs() < m.largo / 2.0 + g.mezzo[1] + 0.5
                        // chi è già in mezzo si toglie, non si ferma
                        && gap > vel * vel / 12.0 + 0.8
                        && gap < vel * t + 6.0
                    {
                        ostacoli[3] = (gap, vg.clamp(-3.0, 3.0), 1.5);
                        break;
                    }
                }
            }
        }
        // 5. accelerazione: il modello del guidatore intelligente
        voluta = (voluta * v.fretta).max(1.0);
        let spinta = m.spinta;
        let mut a = spinta * (1.0 - (vel / voluta).powi(4));
        let tempo = if m.lungo > 7.0 { 1.6 } else { 1.25 };
        let mut minimo = f64::MAX;
        for (n, (gap, vo, distacco)) in ostacoli.iter().enumerate() {
            if *gap == f64::MAX {
                continue;
            }
            let t = if n == 0 { 0.35 } else { tempo };
            let g = (gap - distacco).max(0.05);
            let s = (vel * t + vel * (vel - vo) / (2.0 * (spinta * FRENATA).sqrt())).max(0.0);
            a = a.min(spinta * (1.0 - (vel / voluta).powi(4) - (s / g).powi(2)));
            if gap - distacco < 0.05 && vel > *vo {
                a = a.min(-3.0);
            }
            minimo = minimo.min(gap - 0.3 + vo.max(0.0) * PASSO);
        }
        let limite = if ostacoli[2].0 < 25.0 { 8.5 } else { 6.5 };
        a = a.clamp(-limite, spinta);
        let mut nuova = (vel + a * PASSO).max(0.0);
        // da quasi fermi non si striscia in avanti di un millimetro alla volta
        if nuova < 0.12 && a < 0.25 {
            nuova = 0.0;
        }
        // rete di sicurezza: mai dentro chi precede
        if minimo < nuova * PASSO {
            nuova = (minimo / PASSO).max(0.0);
        }
        let fermo_al_cancello = nuova < 0.4 && cancello < 4.0 && deve_fermarsi;
        // --- si scrive
        let v = &mut self.veicoli[i];
        v.prima = Foto {
            fatti: v.fatti,
            lato: v.lato,
        };
        v.accelera += ((nuova - vel) / PASSO - v.accelera) * 0.3;
        v.frena = v.accelera < -0.55 || nuova < 0.05;
        v.velocita = nuova;
        v.supera = supera;
        v.paziente = paziente;
        v.attesa = if fermo_al_cancello {
            v.attesa + PASSO
        } else {
            0.0
        };
        v.fermo = if nuova < 0.05 { v.fermo + PASSO } else { 0.0 };
        // di lato ci si sposta solo andando avanti
        let passo = nuova * PASSO;
        let d = (lato_voluto - v.lato).clamp(-0.42 * passo, 0.42 * passo);
        v.lato += if (lato_voluto - v.lato).abs() < 0.4 {
            d * 0.6
        } else {
            d
        };
        v.s += passo;
        v.fatti += passo;
        while v.s > rete.elementi[v.strada[v.qui] as usize].lungo
            && v.qui + 1 < v.strada.len()
            && v.qui < v.fino
        {
            v.s -= rete.elementi[v.strada[v.qui] as usize].lungo;
            v.qui += 1;
        }
    }

    /// Chi gioca lungo la mia strada: distanza dal mio muso alla sua coda, scarto a destra, velocità nel mio verso.
    fn trova_giocatore(
        &self,
        v: &Veicolo,
        rete: &Corsie,
        g: &Giocatore,
        vista: f64,
    ) -> Option<(f64, f64, f64)> {
        let muso = v.muso(rete);
        if g.p.distance(muso) > vista + 15.0 {
            return None;
        }
        let mut inizio = -v.s;
        // anche appena dietro il muso, per chi è di fianco
        let da = v.qui.saturating_sub(1);
        if da < v.qui {
            inizio -= rete.elementi[v.strada[da] as usize].lungo;
        }
        let mut m: Option<(f64, f64, f64)> = None;
        for k in da..v.strada.len() {
            let e = &rete.elementi[v.strada[k] as usize];
            if e.origine.distance(g.p) < e.lungo + 8.0
                && let Some((s, lato, y)) = e.proietta(g.p)
                && y.abs() < 3.0
                && lato.abs() < 7.0
                && m.is_none_or(|q| lato.abs() < q.1.abs())
                && !(s <= 0.0 && k == da)
            {
                let d = e.direzione(s);
                let lungo =
                    g.verso().dot(d).abs() * g.mezzo[0] + g.verso().perp_dot(d).abs() * g.mezzo[1];
                m = Some((inizio + s - lungo, lato, g.verso().dot(d) * g.velocita));
            }
            inizio += e.lungo;
            if inizio > vista {
                break;
            }
        }
        // chi viene verso di me di lato: tra un attimo sarà nella mia corsia
        m
    }

    fn puo_superare(
        &self,
        i: usize,
        rete: &Corsie,
        gap: f64,
        serve: f64,
        vg: f64,
        m: Misure,
    ) -> bool {
        let v = &self.veicoli[i];
        let e = &rete.elementi[v.strada[v.qui] as usize];
        if !e.corsia || e.stretta || e.sinistra + serve < m.largo / 2.0 + 0.15 {
            return false;
        }
        // spazio che serve: fino a oltre chi gioca e rientro
        let veloce = v.velocita.max(vg.max(0.0) + 5.5);
        let strada = (gap.max(0.0) + m.lungo + 14.0) * veloce / (veloce - vg.max(0.0)).max(2.0);
        if v.supera {
            return true;
        }
        if v.s + strada > e.lungo || strada > 130.0 {
            return false;
        }
        // si deve vedere avanti: niente curve strette
        let d0 = e.direzione(v.s);
        if (1..=6).any(|k| {
            e.direzione((v.s + strada * f64::from(k) / 6.0).min(e.lungo))
                .dot(d0)
                < 0.93
        }) {
            return false;
        }
        let Some(r) = e.rovescio else {
            // senso unico: la corsia accanto deve essere libera
            let (q, p) = (v.direzione(rete), v.muso(rete));
            return self.veicoli.iter().enumerate().all(|(j, o)| {
                let d = o.muso(rete) - p;
                j == i
                    || d.length() > 45.0
                    || q.dot(DVec2::new(d.x, d.z)) > 30.0
                    || d.length() > 25.0 && o.velocita < v.velocita
            });
        };
        // chi viene di fronte, sulla corsia opposta o in arrivo
        let (q, p) = (v.direzione(rete), v.muso(rete));
        let tempo = strada / veloce;
        let _ = r;
        self.veicoli.iter().enumerate().all(|(j, o)| {
            let d = o.muso(rete) - p;
            let av = q.dot(DVec2::new(d.x, d.z));
            j == i
                || av < -8.0
                || o.direzione(rete).dot(q) > 0.3
                || av > strada + 12.0 + o.velocita * tempo
        })
    }

    // ------------------------------------------------------------------------------------------------ guardare

    /// Dove disegnare un veicolo, `t` tra l'ultimo passo e il prossimo.
    pub fn posa(&self, v: &Veicolo, t: f64) -> Posa {
        // si disegna tra il passo prima e questo: sempre un poco indietro, mai a scatti
        let indietro = (v.fatti - v.prima.fatti) * (1.0 - t);
        let lato = v.prima.lato + (v.lato - v.prima.lato) * t;
        v.posa(&self.corsie, indietro, lato)
    }

    /// Sagoma piena di ogni veicolo vicino, per gli urti.
    pub fn sagome(&self) -> impl Iterator<Item = (&Veicolo, Sagoma)> {
        self.veicoli.iter().map(|v| (v, v.sagoma(&self.corsie)))
    }
}

/// Chi gioca, andando come va, passerà sui pezzi `fila` prima che `v` li abbia lasciati?
fn passa_chi_gioca(v: &Veicolo, g: &Giocatore, fila: &[u32], rete: &Corsie, resta: f64) -> bool {
    let m = v.mezzo.misure();
    let muso = v.muso(rete);
    let lontano = g.p.distance(muso);
    let av = v.direzione(rete);
    let r = DVec2::new(g.p.x - muso.x, g.p.z - muso.z);
    let dietro = r.dot(av) < 0.0 && g.verso().dot(av) > 0.5;
    if lontano < 30.0 + g.velocita.abs() * 7.0 && !dietro {
        let d = g.verso() * g.velocita;
        // quanto ci metto a togliermi di mezzo, con un margine
        let metri = resta
            + fila
                .iter()
                .map(|e| &rete.elementi[*e as usize])
                .filter(|e| !e.corsia)
                .map(|e| e.lungo)
                .sum::<f64>()
            + m.lungo;
        let lenta = fila
            .iter()
            .map(|e| rete.elementi[*e as usize].limite_a(rete.elementi[*e as usize].lungo / 2.0))
            .fold(7.0, f64::min)
            .max(2.5);
        let esco = resta / v.velocita.max(5.0)
            + tempo_per(metri - resta, v.velocita.min(lenta), 1.0, lenta)
            + 2.2;
        let passi = (esco / 0.3).clamp(4.0, 26.0) as u32;
        for k in 0..=passi {
            let t = f64::from(k) * 0.3;
            let f = DVec3::new(g.p.x + d.x * t, g.p.y, g.p.z + d.y * t);
            for e in fila
                .iter()
                .map(|e| &rete.elementi[*e as usize])
                .filter(|e| !e.corsia)
            {
                if e.origine.distance(f) < e.lungo + 6.0
                    && let Some((_, lato, y)) = e.proietta(f)
                    && lato.abs() < m.largo / 2.0 + 1.3
                    && y.abs() < 3.0
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Da `e` si arriva a una corsia dove fermarsi che non sia una di quelle già in programma? Se no si gira in tondo e ci si
/// ritrova dietro a chi aspetta noi.
fn porta_altrove(rete: &Corsie, e: u32, strada: &VecDeque<u32>, lungo: f64, passi: u8) -> bool {
    let q = &rete.elementi[e as usize];
    if q.capiente(lungo) || q.dopo.is_empty() {
        return !strada.contains(&e);
    }
    passi > 0
        && q.dopo
            .iter()
            .any(|d| porta_altrove(rete, d.0, strada, lungo, passi - 1))
}

/// Tempo per fare `metri` partendo a `v` e accelerando fino a `massima`.
fn tempo_per(metri: f64, v: f64, a: f64, massima: f64) -> f64 {
    let v = v.min(massima);
    let d1 = (massima * massima - v * v) / (2.0 * a);
    if metri < d1 {
        ((v * v + 2.0 * a * metri).sqrt() - v) / a
    } else {
        (massima - v) / a + (metri - d1) / massima
    }
}

/// Rettangolo in pianta con la sua altezza.
#[derive(Clone, Copy, Debug)]
pub struct Sagoma {
    pub centro: DVec3,
    /// Direzione in avanti (x, z).
    pub avanti: DVec2,
    pub mezza_lunga: f64,
    pub mezza_larga: f64,
    pub alta: f64,
    /// Velocità in avanti.
    pub velocita: f64,
}

impl Sagoma {
    pub fn angoli(&self) -> [DVec2; 4] {
        let (c, a) = (DVec2::new(self.centro.x, self.centro.z), self.avanti);
        let d = DVec2::new(-a.y, a.x);
        [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)]
            .map(|(k, l)| c + a * (self.mezza_lunga * k) + d * (self.mezza_larga * l))
    }
    /// Il punto è dentro, con un margine davanti e di lato?
    pub fn contiene(&self, x: f64, y: f64, z: f64, lungo: f64, largo: f64) -> bool {
        let r = DVec2::new(x - self.centro.x, z - self.centro.z);
        r.dot(self.avanti).abs() < self.mezza_lunga + lungo
            && r.perp_dot(self.avanti).abs() < self.mezza_larga + largo
            && y > self.centro.y - 1.0
            && y < self.centro.y + self.alta
    }
    /// Più piccola di `m` metri per lato: gli spigoli veri sono arrotondati.
    pub fn stretta(mut self, m: f64) -> Self {
        self.mezza_lunga -= m;
        self.mezza_larga -= m;
        self
    }
    /// Si toccano in pianta? (assi separatori)
    pub fn tocca(&self, o: &Self) -> bool {
        if (self.centro.y - o.centro.y).abs() > 3.0 {
            return false;
        }
        let (p, q) = (self.angoli(), o.angoli());
        [self.avanti, self.avanti.perp(), o.avanti, o.avanti.perp()]
            .iter()
            .all(|asse| {
                let lim = |v: &[DVec2; 4]| {
                    v.iter().fold((f64::MAX, f64::MIN), |m, k| {
                        (m.0.min(k.dot(*asse)), m.1.max(k.dot(*asse)))
                    })
                };
                let (a, b) = (lim(&p), lim(&q));
                a.1 > b.0 && b.1 > a.0
            })
    }
}

impl Veicolo {
    /// È fermo al cancello, il semaforo e la coda glielo permettono, e il suo prossimo passo è `elemento`?
    fn vuole_passare(&self, elemento: u32, rete: &Corsie) -> bool {
        let m = self.mezzo.misure().lungo;
        // chi è lungo trova posto solo se gli altri glielo lasciano
        let coda = self.perche == Perche::Coda && self.attesa < 20.0;
        !(coda
            || matches!(
                self.perche,
                Perche::Semaforo | Perche::Giocatore | Perche::Niente
            ))
            && self
                .strada
                .iter()
                .skip(self.fino + 1)
                .take_while(|e| !rete.elementi[**e as usize].capiente(m))
                .any(|e| *e == elemento)
    }

    /// Metri dal muso alla fine di ciò che è prenotato.
    fn al_cancello(&self, rete: &Corsie) -> f64 {
        (self.qui..=self.fino)
            .map(|k| rete.elementi[self.strada[k] as usize].lungo)
            .sum::<f64>()
            - self.s
    }

    /// Punto della sua strada a `d` metri dal muso (negativo = dietro), e se è in galleria.
    fn lungo_la_strada<'a>(&self, rete: &'a Corsie, d: f64) -> (DVec3, DVec2, &'a Elemento) {
        let mut k = self.qui;
        let mut s = self.s + d;
        while s < 0.0 && k > 0 {
            k -= 1;
            s += rete.elementi[self.strada[k] as usize].lungo;
        }
        loop {
            let e = &rete.elementi[self.strada[k] as usize];
            if s > e.lungo && k + 1 < self.strada.len() {
                s -= e.lungo;
                k += 1;
                continue;
            }
            let dir = e.direzione(s);
            let mut p = e.punto(s);
            if s < 0.0 {
                p += DVec3::new(dir.x, 0.0, dir.y) * s;
            }
            return (p, dir, e);
        }
    }

    pub fn muso(&self, rete: &Corsie) -> DVec3 {
        rete.elementi[self.strada[self.qui] as usize].punto(self.s)
    }
    fn direzione(&self, rete: &Corsie) -> DVec2 {
        rete.elementi[self.strada[self.qui] as usize].direzione(self.s)
    }

    fn posa(&self, rete: &Corsie, indietro: f64, lato: f64) -> Posa {
        let m = self.mezzo.misure();
        let (mut a, da, e) = self.lungo_la_strada(rete, -indietro - m.sbalzo);
        let (mut b, db, _) = self.lungo_la_strada(rete, -indietro - m.sbalzo - m.passo);
        // lo scarto di lato arriva alle ruote dietro un passo più tardi
        let gira = (lato - self.prima.lato).clamp(-0.05, 0.05);
        a += DVec3::new(-da.y, 0.0, da.x) * lato;
        b += DVec3::new(-db.y, 0.0, db.x) * (lato - gira * 4.0);
        let d = a - b;
        let piano = d.x.hypot(d.z).max(0.01);
        let angolo = (-d.x).atan2(-d.z);
        // le ruote davanti guardano dove va la strada
        let (_, dc, _) = self.lungo_la_strada(rete, -indietro - m.sbalzo + 1.0);
        let ruote = (-dc.x).atan2(-dc.y);
        let sterzo = (ruote - angolo + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        Posa {
            p: (a + b) * 0.5,
            angolo,
            pende: (d.y / piano).atan(),
            sterzo: sterzo.clamp(-0.6, 0.6),
            fatti: self.fatti - indietro,
            freccia: self.freccia(rete),
            galleria: e.galleria,
        }
    }

    fn sagoma(&self, rete: &Corsie) -> Sagoma {
        let m = self.mezzo.misure();
        let p = self.posa(rete, 0.0, self.lato);
        let avanti = DVec2::new(-p.angolo.sin(), -p.angolo.cos());
        let a_centro = m.lungo / 2.0 - m.sbalzo - m.passo / 2.0;
        Sagoma {
            centro: p.p - DVec3::new(avanti.x, 0.0, avanti.y) * a_centro,
            avanti,
            mezza_lunga: m.lungo / 2.0,
            mezza_larga: m.largo / 2.0,
            alta: m.alto,
            velocita: self.velocita,
        }
    }

    fn freccia(&self, rete: &Corsie) -> i8 {
        if self.supera && self.lato < -0.3 {
            return 1;
        }
        let mut d = -self.s;
        for k in self.qui..self.strada.len() {
            let e = &rete.elementi[self.strada[k] as usize];
            if e.svolta != 0 && !e.corsia {
                return e.svolta;
            }
            d += e.lungo;
            if d > (self.velocita * 3.2).max(22.0) {
                break;
            }
        }
        0
    }

    fn presenze(&self, rete: &Corsie, chi: u32, fuori: &mut Vec<Presenza>) {
        let lungo = self.mezzo.misure().lungo;
        // dalla coda al muso
        let mut inizio = -self.s;
        let mut k = self.qui;
        loop {
            let e = self.strada[k];
            fuori.push(Presenza {
                elemento: e,
                chi,
                coda: -inizio - lungo,
                muso: -inizio,
                v: self.velocita,
            });
            if k == 0 || inizio < -lungo {
                break;
            }
            k -= 1;
            inizio -= rete.elementi[self.strada[k] as usize].lungo;
        }
        let mut inizio = -self.s;
        for k in self.qui..self.fino {
            inizio += rete.elementi[self.strada[k] as usize].lungo;
            fuori.push(Presenza {
                elemento: self.strada[k + 1],
                chi,
                coda: -inizio - lungo,
                muso: -inizio,
                v: self.velocita,
            });
        }
        // chi supera è anche sulla corsia di chi viene di fronte
        let e = &rete.elementi[self.strada[self.qui] as usize];
        if self.lato < -0.8
            && let Some(r) = e.rovescio
        {
            let l = rete.elementi[r as usize].lungo;
            let coda = (l * (1.0 - self.s / e.lungo.max(1.0))).max(0.0);
            fuori.push(Presenza {
                elemento: r,
                chi,
                coda,
                muso: coda + lungo,
                v: 0.0,
            });
        }
    }
}

impl Veicolo {
    pub fn da_quanto_fermo(&self) -> f64 {
        self.fermo
    }
    /// La strada davanti, pezzo per pezzo (prove).
    pub fn spiega(&self, rete: &Corsie) -> Vec<String> {
        self.strada
            .iter()
            .enumerate()
            .take(self.fino + 9)
            .map(|(k, i)| {
                let e = &rete.elementi[*i as usize];
                let segno = if k == self.qui { ">" } else if k <= self.fino { "=" } else { " " };
                format!(
                    "{segno} {i} {:?} lungo {:.1} corsia {} stretta {} tornante {} limite {:.0}-{:.0} da {:.0?} a {:.0?}",
                    e.tipo, e.lungo, e.corsia, e.stretta, e.tornante(), e.limite_a(0.0) * 3.6, e.limite_a(e.lungo) * 3.6, e.punto(0.0), e.punto(e.lungo)
                )
            })
            .collect()
    }
    /// Per capire dove si è fermato (prove).
    pub fn stato(&self) -> String {
        format!(
            "{:?} {:?} qui {} fino {} di {} s {:.1} attesa {:.0} strada {:?}",
            self.mezzo,
            self.perche,
            self.qui,
            self.fino,
            self.strada.len(),
            self.s,
            self.attesa,
            self.strada
        )
    }
}
