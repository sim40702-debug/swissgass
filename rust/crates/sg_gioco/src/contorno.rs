//! Ciò che il posto in cui si guida cambia nell'occhio di chi gioca: quota (pioggia o neve), gallerie e portici, ombra,
//! gocce sulla visiera, vista annebbiata dopo una caduta.

use crate::guida::{Guida, Muovi, SuoloVivo};
use crate::occhio::Vista;
use crate::qualita::Prova;
use bevy::prelude::*;
use sg_fisica::Suolo;
use sg_grafica::ambiente::Ambiente;
use sg_grafica::finale::Finale;
use sg_grafica::regole::Regole;

fn attorno(
    tempo: Res<Time>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    (vista, inq): (Res<Vista>, Res<crate::occhio::Inquadratura>),
    regole: Res<Regole>,
    prova: Res<Prova>,
    mut amb: ResMut<Ambiente>,
    mut finali: Query<&mut Finale>,
    mut attesa: Local<f32>,
    mut ombra: Local<f32>,
    mut gocce: Local<f32>,
) {
    let dt = tempo.delta_secs();
    let v = guida.sim.veicolo();
    let p = guida.posizione();
    if guida.attiva {
        amb.quota = p.y as f32;
        let coperto = if v.in_galleria { 1.0 } else { 0.0 };
        let k = 1.0 - (-dt * 2.2).exp();
        amb.al_coperto += (coperto - amb.al_coperto) * k;
        // in ombra di una casa? si guarda verso il sole qualche volta al secondo, non a ogni fotogramma
        *attesa -= dt;
        if *attesa <= 0.0 {
            *attesa = 0.2;
            let s = amb.sole.as_dvec3();
            *ombra = 0.0;
            if s.y > 0.02 {
                for k in 1..=14 {
                    let q = p + s * (k as f64 * 3.5) + bevy::math::DVec3::Y * 1.2;
                    if suolo.suolo.dentro_edificio(q.x, q.z, q.y) {
                        *ombra = 1.0;
                        break;
                    }
                }
            }
        }
        // l'occhio si abitua in un paio di secondi: attraversando un'ombra corta quasi non si nota
        let k = 1.0 - (-dt * 0.7).exp();
        let voluto = *ombra;
        amb.in_ombra += (voluto - amb.in_ombra) * k;
    }
    let d = guida.sim.danni();
    let danno = if d.morto { 2.0 } else { d.annebbiamento as f32 };
    // la visiera si bagna sotto la pioggia; la velocità spazza via le gocce
    let vel = v.velocita.abs() as f32;
    // fuori dal casco (modalità foto, garage) niente gocce
    let casco = *vista == Vista::Casco && (inq.segue || prova.0);
    let voluto = if casco && regole.gocce && (guida.attiva || prova.0) {
        amb.pioggia * (1.0 - (vel / 70.0).min(0.55))
    } else {
        0.0
    };
    let k = 1.0 - (-dt * if voluto > *gocce { 0.5 } else { 1.2 }).exp();
    *gocce = if casco {
        *gocce + (voluto - *gocce) * k
    } else {
        0.0
    };
    for mut f in &mut finali {
        f.danno = danno;
        f.gocce = *gocce;
        f.libero = vel;
    }
}

pub struct ContornoPlugin;

impl Plugin for ContornoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, attorno.after(Muovi));
    }
}
