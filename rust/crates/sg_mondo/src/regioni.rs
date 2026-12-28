//! Carica e libera le regioni mentre ci si sposta, in secondo piano.

use crate::magazzino::Magazzino;
use crate::spazio::{PosizioneOcchio, SeguiOcchio};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::AsyncComputeTaskPool;

/// Prima di tutti gli altri sistemi del mondo: chi costruisce guarda le regioni di questo fotogramma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SeguiRegioni;

fn aggiorna(mag: Option<Res<Magazzino>>, occhio: Res<PosizioneOcchio>) {
    let Some(mag) = mag else { return };
    if occhio.0 == DVec3::ZERO {
        return;
    }
    for l in mag.da_fare(occhio.0.x, occhio.0.z) {
        let m = mag.clone();
        AsyncComputeTaskPool::get().spawn(async move { m.esegui(l) }).detach();
    }
}

pub struct RegioniPlugin;

impl Plugin for RegioniPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, aggiorna.in_set(SeguiRegioni).before(SeguiOcchio));
    }
}
