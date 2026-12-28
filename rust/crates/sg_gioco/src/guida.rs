//! Il veicolo guidato: comandi, fisica a passo fisso e contatto con il mondo caricato.

use bevy::math::DVec3;
use bevy::prelude::*;
use sg_dati::coord::IdTassello;
use sg_fisica::{Comandi, IdVeicolo, PuntoStrada, Simulatore, Suolo, SuoloMondo};
use sg_mondo::magazzino::distanza;
use sg_mondo::pezzi::MarciapiediPronti;
use sg_mondo::{Magazzino, spazio::PosizioneOcchio};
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

fn tasti(tasti: Res<ButtonInput<KeyCode>>, mut guida: ResMut<Guida>) {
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
    let p = |k: &[KeyCode]| if k.iter().any(|k| tasti.pressed(*k)) { 1.0 } else { 0.0 };
    guida.comandi = Comandi {
        gas: p(&[KeyCode::ArrowUp, KeyCode::KeyW]),
        freno_davanti: p(&[KeyCode::ArrowDown, KeyCode::KeyS]),
        freno_dietro: p(&[KeyCode::Space]),
        sterzo: p(&[KeyCode::ArrowRight, KeyCode::KeyD]) - p(&[KeyCode::ArrowLeft, KeyCode::KeyA]),
        peso_dietro: p(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        peso_avanti: p(&[KeyCode::KeyE]),
    };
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
    sim.avanza(tempo.delta_secs_f64(), comandi, &suolo.suolo);
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Muovi;

pub struct GuidaPlugin;

impl Plugin for GuidaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Guida>()
            .init_resource::<SuoloVivo>()
            .add_systems(Update, (tasti, marciapiedi, avanza).chain().in_set(Muovi));
    }
}
