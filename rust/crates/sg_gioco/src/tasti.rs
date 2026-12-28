//! Tasti che non sono guida: telecamera, ripartenza, mappa impennate, ora, suono, schermo intero.
//! (Guida in `guida.rs`; diagnosi in `diagnosi.rs`; menu, mappe e garage in `sg_ui`, che tiene
//! anche l'elenco dei tasti: si cambiano dalle impostazioni.)

use crate::guida::Guida;
use crate::occhio::Vista;
use crate::qualita::Scelte;
use crate::suono::Pausa;
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;
use sg_grafica::ambiente::Ambiente;
use sg_ui::{Azione, Digitando, Tastiera};

/// Ore a cui salta il tasto T: mattino, mezzogiorno, tramonto, notte.
const TAPPE: [f32; 4] = [7.5, 12.5, 18.4, 22.5];

fn premuti(
    tasti: Res<ButtonInput<KeyCode>>,
    (tastiera, digitando, pad): (Res<Tastiera>, Res<Digitando>, Query<&Gamepad>),
    pausa: Res<Pausa>,
    mut vista: ResMut<Vista>,
    mut guida: ResMut<Guida>,
    mut scelte: ResMut<Scelte>,
    amb: Res<Ambiente>,
) {
    if digitando.0 {
        return;
    }
    let appena = |a: Azione| tastiera.appena(&tasti, a);
    if appena(Azione::SchermoIntero) {
        let g = &mut scelte.0.grafica;
        g.schermo_intero = !g.schermo_intero;
    }
    if appena(Azione::Muto) {
        let s = &mut scelte.0.suono;
        s.muto = !s.muto;
    }
    if pausa.0 {
        return;
    }
    let bottone = |b: GamepadButton| pad.iter().any(|g| g.just_pressed(b));
    if appena(Azione::Telecamera) || bottone(GamepadButton::North) {
        *vista = match *vista {
            Vista::Dietro => Vista::Alta,
            Vista::Alta => Vista::Casco,
            Vista::Casco => Vista::Ruota,
            Vista::Ruota => Vista::Dietro,
        };
    }
    if appena(Azione::Riparti) || bottone(GamepadButton::Select) {
        guida.sim.riparti();
    }
    if appena(Azione::Impennate) || bottone(GamepadButton::West) {
        scelte.0.partita.mappa_impennate = guida.sim.cambia_mappa_impennate();
    }
    if appena(Azione::Ora) {
        let dopo = TAPPE
            .into_iter()
            .find(|t| *t > amb.ora + 0.05)
            .unwrap_or(TAPPE[0]);
        scelte.0.partita.ora = dopo;
    }
    if appena(Azione::Meteo) {
        // in tondo tra quelli scelti a mano: «Automatico» sta solo nelle impostazioni
        let v = sg_ui::voci::Voce::Meteo;
        let quanti = sg_grafica::ambiente::Meteo::TUTTI.len() - 1;
        let dopo = (v.leggi(&scelte.0) as usize + 1) % quanti;
        v.scrivi(&mut scelte.0, dopo as f32);
    }
}

pub struct TastiPlugin;

impl Plugin for TastiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, premuti);
    }
}
