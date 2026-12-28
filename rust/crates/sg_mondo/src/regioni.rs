//! Carica e libera le regioni mentre ci si sposta, in secondo piano.

use crate::magazzino::Magazzino;
use crate::spazio::{PosizioneOcchio, SeguiOcchio};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::AsyncComputeTaskPool;

/// Prima di tutti gli altri sistemi del mondo: chi costruisce guarda le regioni di questo fotogramma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SeguiRegioni;

/// Dove si sta per andare (partenza scelta sulla mappa): le regioni si caricano là, non dove si è adesso.
#[derive(Resource, Default)]
pub struct Meta(pub Option<[f64; 2]>);

/// Avvia in secondo piano ciò che serve attorno a un punto. Da chiamare a ogni fotogramma.
pub fn segui(mag: &Magazzino, x: f64, z: f64) {
    for l in mag.da_fare(x, z) {
        let m = mag.clone();
        AsyncComputeTaskPool::get()
            .spawn(async move { m.esegui(l) })
            .detach();
    }
}

fn aggiorna(mag: Option<Res<Magazzino>>, occhio: Res<PosizioneOcchio>, meta: Res<Meta>) {
    let Some(mag) = mag else { return };
    let [x, z] = match meta.0 {
        Some(m) => m,
        None if occhio.0 == DVec3::ZERO => return,
        None => [occhio.0.x, occhio.0.z],
    };
    segui(&mag, x, z);
}

pub struct RegioniPlugin;

impl Plugin for RegioniPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Meta>()
            .add_systems(Update, aggiorna.in_set(SeguiRegioni).before(SeguiOcchio));
    }
}
