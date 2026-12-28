//! Il veicolo guidato: comandi, fisica a passo fisso e contatto con il mondo caricato.

use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton};
use bevy::math::DVec3;
use bevy::prelude::*;
use sg_dati::coord::IdTassello;
use sg_fisica::{Comandi, IdVeicolo, PuntoStrada, Simulatore, Suolo, SuoloMondo};
use crate::vita::urti::{self, Ostacoli};
use sg_mondo::magazzino::distanza;
use sg_mondo::pezzi::MarciapiediPronti;
use sg_mondo::{Magazzino, spazio::PosizioneOcchio};
use sg_ui::{Azione, Tastiera};
use std::collections::HashSet;

/// Il mondo come lo vede la fisica.
#[derive(Resource)]
pub struct SuoloVivo {
    pub suolo: SuoloMondo,
    caricati: HashSet<IdTassello>,
    regioni: usize,
}

impl Default for SuoloVivo {
    fn default() -> Self {
        Self {
            suolo: SuoloMondo::new(),
            caricati: HashSet::new(),
            regioni: 0,
        }
    }
}

impl SuoloVivo {
    /// Carica subito tutto ciò che serve attorno a un punto (avvio, spostamenti).
    pub fn prepara(&mut self, mag: &Magazzino, x: f64, z: f64, raggio: f64) {
        while self.regioni < mag.regioni().len() {
            self.suolo.carica_regione(&mag.regioni()[self.regioni].regione);
            self.regioni += 1;
        }
        let c = IdTassello::che_contiene(x, z);
        for dz in -2..=2 {
            for dx in -2..=2 {
                let id = IdTassello::new(c.ix + dx, c.iz + dz);
                if distanza(id, x, z) < raggio
                    && !self.caricati.contains(&id)
                    && let Some(t) = mag.tassello(id)
                {
                    self.suolo.carica_tassello(id, &t.dati);
                    self.caricati.insert(id);
                }
            }
        }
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
pub fn metti_su_strada(guida: &mut Guida, suolo: &mut SuoloVivo, mag: &Magazzino, x: f64, z: f64) -> Option<PuntoStrada> {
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
        guida.comandi = Comandi { gas: c.gas, freno_davanti: c.freno, sterzo: c.sterzo, ..Comandi::default() };
        return;
    }
    let da_pad = pad.iter().map(comandi_pad).find(|c| *c != Comandi::default());
    let p = |a: Azione| if tastiera.premuto(&tasti, a) { 1.0 } else { 0.0 };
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
    let grilletto = |b: GamepadButton| f64::from(((g.get(b).unwrap_or(0.0) - 0.04) / 0.94).clamp(0.0, 1.0));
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
        let chiave = ((m.id.ix as u32 as u64) << 32) | m.id.iz as u32 as u64;
        suolo.suolo.togli_marciapiedi(chiave);
        if m.piani.is_empty() {
            continue;
        }
        let vertici: Vec<[f64; 3]> = m.piani.iter().flatten().map(|v| v.to_array()).collect();
        let indici: Vec<u32> = (0..vertici.len() as u32).collect();
        suolo.suolo.aggiungi_marciapiedi(chiave, &vertici, &indici);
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
    let Some(mag) = mag else { return };
    if !guida.attiva {
        return;
    }
    let p = guida.posizione();
    let _ = occhio;
    if !suolo.suolo.pronto(p.x, p.z, 150.0) {
        suolo.prepara(&mag, p.x, p.z, 400.0);
    }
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
