//! Il veicolo guidato: comandi, fisica a passo fisso e contatto con il mondo caricato.

use crate::vita::urti::{self, Ostacoli};
use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_dati::coord::IdTassello;
use sg_fisica::mondo::{RegionePronta, TasselloPronto};
use sg_fisica::{Comandi, IdVeicolo, PuntoStrada, Simulatore, Suolo, SuoloMondo};
use sg_mondo::magazzino::distanza;
use sg_mondo::pezzi::MarciapiediPronti;
use sg_mondo::{Magazzino, spazio::PosizioneOcchio};
use sg_ui::{Azione, Tastiera};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

/// Fin dove si preparano i tasselli per la fisica, e quando si tolgono (m).
const TASSELLI: f64 = 700.0;
const VIA: f64 = 1300.0;
/// Entro questa distanza la fisica deve avere tutto: se manca qualcosa si aspetta.
const SUBITO: f64 = 150.0;

/// Una regione o un tassello pronti per la fisica, preparati in secondo piano.
enum Arrivo {
    Regione(usize, RegionePronta),
    Tassello(IdTassello, Option<TasselloPronto>),
}

/// Il mondo come lo vede la fisica.
#[derive(Resource)]
pub struct SuoloVivo {
    pub suolo: SuoloMondo,
    /// Tasselli messi, o che non si riescono a leggere (non si riprova a ogni fotogramma).
    caricati: HashSet<IdTassello>,
    /// Regioni del magazzino e il loro numero nella fisica.
    regioni: HashMap<usize, u16>,
    lavori: Vec<Task<Arrivo>>,
    in_corso: HashSet<Result<IdTassello, usize>>,
    /// Quante volte si è dovuto aspettare il disco mentre si guidava: dovrebbe restare zero.
    pub attese: u32,
}

/// La regola di appoggio di Locarno (la moto sta sull'asfalto che si vede) anche nelle altre regioni. Nella 0.18.0 non era
/// così: fuori da Locarno le ruote in salita stanno a scala, con salti fino a due metri. Cambia la guida: si accende solo
/// con il consenso di chi gioca (vedi `docs/DECISIONI.md`).
const APPOGGIO_PRECISO_OVUNQUE: bool = false;

impl Default for SuoloVivo {
    fn default() -> Self {
        let mut suolo = SuoloMondo::new();
        suolo.imposta_appoggio_preciso(APPOGGIO_PRECISO_OVUNQUE);
        Self {
            suolo,
            caricati: HashSet::new(),
            regioni: HashMap::new(),
            lavori: Vec::new(),
            in_corso: HashSet::new(),
            attese: 0,
        }
    }
}

/// I tasselli che esistono entro `raggio` dal punto, dal più vicino.
fn attorno(mag: &Magazzino, x: f64, z: f64, raggio: f64) -> Vec<IdTassello> {
    let a = IdTassello::che_contiene(x - raggio, z - raggio);
    let b = IdTassello::che_contiene(x + raggio, z + raggio);
    let mut v: Vec<IdTassello> = (a.iz..=b.iz)
        .flat_map(|iz| (a.ix..=b.ix).map(move |ix| IdTassello::new(ix, iz)))
        .filter(|id| distanza(*id, x, z) < raggio && mag.esiste(*id))
        .collect();
    v.sort_by(|a, b| distanza(*a, x, z).total_cmp(&distanza(*b, x, z)));
    v
}

impl SuoloVivo {
    fn metti(&mut self, a: Arrivo) {
        match a {
            Arrivo::Regione(n, r) => {
                self.in_corso.remove(&Err(n));
                if let Entry::Vacant(v) = self.regioni.entry(n) {
                    v.insert(self.suolo.metti_regione(r));
                }
            }
            Arrivo::Tassello(id, t) => {
                self.in_corso.remove(&Ok(id));
                if self.caricati.insert(id)
                    && let Some(t) = t
                {
                    self.suolo.metti_tassello(id, t);
                }
            }
        }
    }

    /// Manca qualcosa entro `raggio` dal punto?
    fn manca(&self, mag: &Magazzino, x: f64, z: f64, raggio: f64) -> bool {
        attorno(mag, x, z, raggio).into_iter().any(|id| {
            !self.caricati.contains(&id)
                || mag
                    .padrone(id)
                    .is_some_and(|n| !self.regioni.contains_key(&n))
        })
    }

    /// Carica subito tutto ciò che serve attorno a un punto (avvio, spostamenti).
    pub fn prepara(&mut self, mag: &Magazzino, x: f64, z: f64, raggio: f64) {
        for id in attorno(mag, x, z, raggio) {
            if let Some(n) = mag.padrone(id)
                && !self.regioni.contains_key(&n)
                && let Some(r) = mag.carica(n)
            {
                self.metti(Arrivo::Regione(n, RegionePronta::nuova(&r.regione)));
            }
            if !self.caricati.contains(&id) {
                let t = mag.tassello(id).map(|t| TasselloPronto::nuovo(id, &t.dati));
                self.metti(Arrivo::Tassello(id, t));
            }
        }
    }

    /// Da chiamare a ogni fotogramma: prepara in secondo piano ciò che sta davanti, toglie ciò che è lontano.
    pub fn segui(&mut self, mag: &Magazzino, x: f64, z: f64) {
        let bacino = AsyncComputeTaskPool::get();
        let mut arrivi = Vec::new();
        self.lavori.retain_mut(|t| match block_on(poll_once(t)) {
            Some(a) => {
                arrivi.push(a);
                false
            }
            None => true,
        });
        for a in arrivi {
            self.metti(a);
        }
        // regioni: le stesse del magazzino
        let vive = mag.regioni();
        for r in vive.iter() {
            if !self.regioni.contains_key(&r.numero) && self.in_corso.insert(Err(r.numero)) {
                let r = r.clone();
                self.lavori.push(bacino.spawn(async move {
                    Arrivo::Regione(r.numero, RegionePronta::nuova(&r.regione))
                }));
            }
        }
        let suolo = &mut self.suolo;
        self.regioni.retain(|n, posto| {
            let resta = vive.iter().any(|r| r.numero == *n);
            if !resta {
                // liberare tante strade dura: non nel fotogramma
                let vecchia = suolo.scarica_regione(*posto);
                bacino.spawn(async move { drop(vecchia) }).detach();
            }
            resta
        });
        // tasselli
        for id in attorno(mag, x, z, TASSELLI) {
            if self.in_corso.len() >= 4 {
                break;
            }
            if !self.caricati.contains(&id) && self.in_corso.insert(Ok(id)) {
                let m = mag.clone();
                self.lavori.push(bacino.spawn(async move {
                    Arrivo::Tassello(
                        id,
                        m.tassello(id).map(|t| TasselloPronto::nuovo(id, &t.dati)),
                    )
                }));
            }
        }
        self.caricati.retain(|id| {
            let resta = distanza(*id, x, z) < VIA;
            if !resta {
                suolo.scarica_tassello(*id);
            }
            resta
        });
        if self.manca(mag, x, z, SUBITO) {
            self.attese += 1;
            self.prepara(mag, x, z, SUBITO);
        }
    }

    /// Mette (o toglie, se vuoti) i marciapiedi costruiti di un tassello.
    pub fn marciapiedi(&mut self, id: IdTassello, piani: &[[DVec3; 3]]) {
        let chiave = ((id.ix as u32 as u64) << 32) | id.iz as u32 as u64;
        self.suolo.togli_marciapiedi(chiave);
        if piani.is_empty() {
            return;
        }
        let vertici: Vec<[f64; 3]> = piani.iter().flatten().map(|v| v.to_array()).collect();
        let indici: Vec<u32> = (0..vertici.len() as u32).collect();
        self.suolo.aggiungi_marciapiedi(chiave, &vertici, &indici);
    }

    /// Regioni e tasselli tenuti adesso.
    pub fn quanti(&self) -> (usize, usize) {
        (self.regioni.len(), self.caricati.len())
    }
}

#[derive(Resource)]
pub struct Guida {
    pub sim: Simulatore,
    pub comandi: Comandi,
    /// Falso durante le fotografie e i menu.
    pub attiva: bool,
    /// Se c'è, guida lui e non la tastiera (benchmark, prove in movimento).
    /// Comandi tenuti fissi dalle prove.
    pub fissi: Option<Comandi>,
    pub automatico: Option<sg_mondo::percorso::PilotaAutomatico>,
}

impl Default for Guida {
    fn default() -> Self {
        Self {
            sim: Simulatore::new(IdVeicolo::Sm450, 1),
            comandi: Comandi::default(),
            attiva: true,
            automatico: None,
            fissi: None,
        }
    }
}

impl Guida {
    pub fn posizione(&self) -> DVec3 {
        DVec3::from(self.sim.posa().posizione)
    }
}

/// Mette il veicolo sulla strada più vicina al punto.
pub fn metti_su_strada(
    guida: &mut Guida,
    suolo: &mut SuoloVivo,
    mag: &Magazzino,
    x: f64,
    z: f64,
) -> Option<PuntoStrada> {
    suolo.prepara(mag, x, z, 400.0);
    let p = suolo.suolo.punto_strada_vicino(x, z)?;
    suolo.prepara(mag, p.posizione[0], p.posizione[2], 400.0);
    guida.sim.posiziona(p);
    Some(p)
}

fn tasti(
    pad: Query<&Gamepad>,
    tasti: Res<ButtonInput<KeyCode>>,
    tastiera: Res<Tastiera>,
    mut guida: ResMut<Guida>,
) {
    if let Some(c) = guida.fissi {
        guida.comandi = c;
        return;
    }
    if let Some(a) = &mut guida.bypass_change_detection().automatico {
        let mut a = std::mem::take(a);
        let v = guida.sim.veicolo();
        let c = a.guida(guida.posizione(), v.angolo, v.velocita);
        guida.automatico = Some(a);
        guida.comandi = Comandi {
            gas: c.gas,
            freno_davanti: c.freno,
            sterzo: c.sterzo,
            ..Comandi::default()
        };
        return;
    }
    let da_pad = pad
        .iter()
        .map(comandi_pad)
        .find(|c| *c != Comandi::default());
    let p = |a: Azione| {
        if tastiera.premuto(&tasti, a) {
            1.0
        } else {
            0.0
        }
    };
    guida.comandi = Comandi {
        gas: p(Azione::Gas),
        freno_davanti: p(Azione::Freno),
        freno_dietro: p(Azione::FrenoDietro),
        sterzo: p(Azione::Destra) - p(Azione::Sinistra),
        peso_dietro: p(Azione::PesoDietro),
        peso_avanti: p(Azione::PesoAvanti),
    };
    if let Some(c) = da_pad {
        // tastiera e gamepad insieme: vale chi preme di più
        let k = &mut guida.comandi;
        k.gas = k.gas.max(c.gas);
        k.freno_davanti = k.freno_davanti.max(c.freno_davanti);
        k.freno_dietro = k.freno_dietro.max(c.freno_dietro);
        k.peso_dietro = k.peso_dietro.max(c.peso_dietro);
        k.peso_avanti = k.peso_avanti.max(c.peso_avanti);
        if c.sterzo.abs() > k.sterzo.abs() {
            k.sterzo = c.sterzo;
        }
    }
}

/// Levetta analogica: zona morta al centro, poi una curva dolce per le correzioni piccole.
fn levetta(v: f32) -> f64 {
    const MORTA: f32 = 0.12;
    let a = ((v.abs() - MORTA) / (0.96 - MORTA)).clamp(0.0, 1.0);
    f64::from((a * 0.55 + a * a * a * 0.45) * v.signum())
}

/// Grilletto destro gas, sinistro freno davanti, A (croce) freno dietro, levetta sinistra sterzo, levetta destra il peso
/// del pilota (indietro impenna, avanti stoppie), anche con i dorsali.
fn comandi_pad(g: &Gamepad) -> Comandi {
    let grilletto =
        |b: GamepadButton| f64::from(((g.get(b).unwrap_or(0.0) - 0.04) / 0.94).clamp(0.0, 1.0));
    let premuto = |b: GamepadButton| if g.pressed(b) { 1.0 } else { 0.0 };
    let peso = levetta(g.get(GamepadAxis::RightStickY).unwrap_or(0.0));
    Comandi {
        gas: grilletto(GamepadButton::RightTrigger2),
        freno_davanti: grilletto(GamepadButton::LeftTrigger2),
        freno_dietro: premuto(GamepadButton::South),
        sterzo: levetta(g.get(GamepadAxis::LeftStickX).unwrap_or(0.0)),
        peso_dietro: premuto(GamepadButton::RightTrigger).max(-peso.min(0.0)),
        peso_avanti: premuto(GamepadButton::LeftTrigger).max(peso.max(0.0)),
    }
}

fn marciapiedi(mut arrivi: MessageReader<MarciapiediPronti>, mut suolo: ResMut<SuoloVivo>) {
    for m in arrivi.read() {
        suolo.marciapiedi(m.id, &m.piani);
    }
}

fn avanza(
    tempo: Res<Time>,
    mag: Option<Res<Magazzino>>,
    occhio: Res<PosizioneOcchio>,
    mut guida: ResMut<Guida>,
    mut suolo: ResMut<SuoloVivo>,
    ostacoli: Option<Res<Ostacoli>>,
) {
    let _orologio = sg_mondo::Orologio::di("fisica");
    let Some(mag) = mag else { return };
    if !guida.attiva {
        return;
    }
    let p = guida.posizione();
    let _ = occhio;
    suolo.segui(&mag, p.x, p.z);
    let Guida { sim, comandi, .. } = &mut *guida;
    let dt = tempo.delta_secs_f64();
    match ostacoli.filter(|o| !o.0.is_empty()) {
        // nessuno vicino: la fisica vede il mondo di sempre
        None => {
            sim.avanza(dt, comandi, &suolo.suolo);
        }
        Some(o) => {
            let mezzo = urti::ingombro(sim);
            let mondo = urti::ConOstacoli::nuovo(&suolo.suolo, &o.0, sim, mezzo);
            sim.avanza(dt, comandi, &mondo);
            urti::appoggia(sim, &o.0, mezzo);
        }
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Muovi;

pub struct GuidaPlugin;

impl Plugin for GuidaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Guida>()
            .init_resource::<SuoloVivo>()
            .init_resource::<Tastiera>()
            .add_systems(Update, (tasti, marciapiedi, avanza).chain().in_set(Muovi));
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn levetta_ferma_al_centro_e_piena_in_fondo() {
        assert_eq!(levetta(0.05), 0.0);
        assert_eq!(levetta(-0.1), 0.0);
        assert!((levetta(1.0) - 1.0).abs() < 1e-6 && (levetta(-1.0) + 1.0).abs() < 1e-6);
        // a metà corsa meno di metà sterzo: le correzioni piccole sono fini
        assert!(levetta(0.5) > 0.15 && levetta(0.5) < 0.4);
    }

    #[test]
    fn gamepad_analogico() {
        let mut g = Gamepad::default();
        assert_eq!(comandi_pad(&g), Comandi::default());
        g.analog_mut().set(GamepadButton::RightTrigger2, 0.5);
        g.analog_mut().set(GamepadAxis::RightStickY, -1.0);
        let c = comandi_pad(&g);
        assert!((c.gas - 0.489).abs() < 0.01, "{}", c.gas);
        assert!((c.peso_dietro - 1.0).abs() < 1e-6 && c.peso_avanti == 0.0);
    }
}
