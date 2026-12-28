//! Tasti che non sono guida: telecamera, ripartenza, mappa impennate, ora, suono, schermo intero.
//! (Guida in `guida.rs`; diagnosi in `diagnosi.rs`; menu, mappe e garage nell'interfaccia.)

use crate::guida::Guida;
use crate::occhio::Vista;
use crate::qualita::Scelte;
use crate::suono::Pausa;
use bevy::prelude::*;
use sg_grafica::ambiente::Ambiente;

/// Ore a cui salta il tasto T: mattino, mezzogiorno, tramonto, notte.
const TAPPE: [f32; 4] = [7.5, 12.5, 18.4, 22.5];

fn premuti(
    tasti: Res<ButtonInput<KeyCode>>,
    pausa: Res<Pausa>,
    mut vista: ResMut<Vista>,
    mut guida: ResMut<Guida>,
    mut scelte: ResMut<Scelte>,
    amb: Res<Ambiente>,
) {
    if tasti.just_pressed(KeyCode::F11) {
        let g = &mut scelte.0.grafica;
        g.schermo_intero = !g.schermo_intero;
    }
    if tasti.just_pressed(KeyCode::KeyM) {
        let s = &mut scelte.0.suono;
        s.muto = !s.muto;
    }
    if pausa.0 {
        return;
    }
    if tasti.just_pressed(KeyCode::KeyC) {
        *vista = match *vista {
            Vista::Dietro => Vista::Alta,
            Vista::Alta => Vista::Casco,
            Vista::Casco => Vista::Ruota,
            Vista::Ruota => Vista::Dietro,
        };
    }
    if tasti.just_pressed(KeyCode::KeyR) {
        guida.sim.riparti();
    }
    if tasti.just_pressed(KeyCode::KeyI) {
        scelte.0.partita.mappa_impennate = guida.sim.cambia_mappa_impennate();
    }
    if tasti.just_pressed(KeyCode::KeyT) {
        let dopo = TAPPE.into_iter().find(|t| *t > amb.ora + 0.05).unwrap_or(TAPPE[0]);
        scelte.0.partita.ora = dopo;
    }
}

pub struct TastiPlugin;

impl Plugin for TastiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, premuti);
    }
}
