//! Lampioni accesi: quelli vicini sono luci vere, quelli lontani una macchia di luce nella mappa a terra.

use crate::spazio::{PosizioneOcchio, Radice, SeguiOcchio, posto};
use bevy::math::DVec3;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_dati::coord::IdTassello;
use sg_forme::lampioni::Lampione;
use sg_grafica::ambiente::{Ambiente, luci_accese};
use std::collections::HashMap;

/// Lampioni dei tasselli costruiti.
#[derive(Resource, Default)]
pub struct Lampioni {
    pub per_tassello: HashMap<IdTassello, Vec<Lampione>>,
    /// Lampade che non stanno lungo le strade: stazione, giardini (le mette `arredo`).
    pub arredo: HashMap<IdTassello, Vec<Lampione>>,
    /// Cresce quando ne arrivano o se ne vanno.
    pub versione: u32,
}

impl Lampioni {
    pub fn tutti(&self) -> impl Iterator<Item = (&IdTassello, &Vec<Lampione>)> {
        self.per_tassello.iter().chain(&self.arredo)
    }
}

/// Quante luci vere al massimo e fin dove (m): lo decide la qualità.
#[derive(Resource, Clone, Copy)]
pub struct LuciVere {
    pub quante: usize,
    pub raggio: f64,
}

impl Default for LuciVere {
    fn default() -> Self {
        Self {
            quante: 18,
            raggio: 85.0,
        }
    }
}

#[derive(Component)]
struct LuceViva;

/// Candele della lampada verso il basso.
pub fn candele(l: &Lampione) -> f32 {
    if l.neon {
        190.0
    } else if l.antico {
        330.0
    } else {
        1300.0
    }
}

pub fn colore(l: &Lampione) -> Vec3 {
    if l.neon {
        Vec3::new(0.86, 0.95, 1.0)
    } else if l.antico {
        Vec3::new(1.0, 0.70, 0.38)
    } else {
        Vec3::new(1.0, 0.80, 0.55)
    }
}

#[allow(clippy::too_many_arguments)]
fn accendi(
    mut commands: Commands,
    lampioni: Res<Lampioni>,
    quante: Res<LuciVere>,
    occhio: Res<PosizioneOcchio>,
    radice: Res<Radice>,
    amb: Res<Ambiente>,
    mut luci: Query<(Entity, &mut Transform, &mut CellCoord, &mut SpotLight), With<LuceViva>>,
) {
    let accese = luci_accese(&amb);
    let o = occhio.0;
    let mut vicini: Vec<(f64, &Lampione)> = Vec::new();
    if accese > 0.0 {
        for (id, v) in lampioni.tutti() {
            if crate::magazzino::distanza(*id, o.x, o.z) > quante.raggio {
                continue;
            }
            vicini.extend(
                v.iter()
                    .map(|l| (l.lampada.distance(glam::DVec3::from_array(o.to_array())), l))
                    .filter(|l| l.0 < quante.raggio),
            );
        }
        vicini.sort_by(|a, b| a.0.total_cmp(&b.0));
        vicini.truncate(quante.quante);
    }
    let ultimo = vicini.last().map_or(quante.raggio, |l| l.0).max(30.0);
    let mut da_mettere = vicini.iter();
    for (e, mut t, mut c, mut s) in &mut luci {
        match da_mettere.next() {
            Some((d, l)) => {
                let (nt, nc, ns) = luce(l, *d, ultimo, accese);
                *t = nt;
                c.set_if_neq(nc);
                *s = ns;
            }
            None => commands.entity(e).despawn(),
        }
    }
    for (d, l) in da_mettere {
        let (t, c, s) = luce(l, *d, ultimo, accese);
        commands.spawn((LuceViva, s, t, c, ChildOf(radice.0)));
    }
}

fn luce(l: &Lampione, d: f64, ultimo: f64, accese: f32) -> (Transform, CellCoord, SpotLight) {
    let (cella, scarto) = posto(DVec3::from_array(l.lampada.to_array()) - DVec3::Y * 0.1);
    // l'ultima della fila sfuma: quando ne arriva una più vicina non sparisce di colpo
    let sfuma = 1.0 - ((d / ultimo - 0.72) / 0.28).clamp(0.0, 1.0) as f32;
    let col = colore(l);
    (
        Transform::from_translation(scarto).looking_to(Vec3::NEG_Y, Vec3::X),
        cella,
        SpotLight {
            color: Color::linear_rgb(col.x, col.y, col.z),
            intensity: candele(l) * 4.0 * std::f32::consts::PI * accese * sfuma,
            range: if l.neon { 12.0 } else if l.antico { 17.0 } else { 26.0 },
            outer_angle: if l.antico || l.neon { 1.5 } else { 1.25 },
            inner_angle: if l.antico || l.neon { 0.9 } else { 0.55 },
            shadow_maps_enabled: false,
            ..default()
        },
    )
}

/// Mappa della luce a terra (RGBA8, lux / 40), con la stessa finestra della mappa vicina.
pub fn mappa(lampioni: &[Lampione], x0: f64, z0: f64, lato: usize, passo: f64) -> Vec<u8> {
    let mut e = vec![Vec3::ZERO; lato * lato];
    for l in lampioni {
        let alto = (l.lampada.y - l.piede.y).max(2.0);
        let raggio = alto * 2.6;
        let (cx, cz) = (l.lampada.x - x0, l.lampada.z - z0);
        let da = |v: f64| ((v - raggio) / passo).floor().max(0.0) as usize;
        let a = |v: f64| ((((v + raggio) / passo).ceil()).max(0.0) as usize).min(lato);
        for r in da(cz)..a(cz) {
            for c in da(cx)..a(cx) {
                let dx = (c as f64 + 0.5) * passo - cx;
                let dz = (r as f64 + 0.5) * passo - cz;
                let d2 = dx * dx + dz * dz;
                if d2 > raggio * raggio {
                    continue;
                }
                let k2 = d2 + alto * alto;
                let cos = alto / k2.sqrt();
                let sfuma = (1.0 - d2 / (raggio * raggio)).powi(2);
                e[r * lato + c] += colore(l) * (candele(l) as f64 * cos / k2 * sfuma) as f32;
            }
        }
    }
    e.iter()
        .flat_map(|v| {
            let q = |x: f32| (x / 40.0 * 255.0).min(255.0) as u8;
            [q(v.x), q(v.y), q(v.z), 255]
        })
        .collect()
}

pub struct LuciPlugin;

impl Plugin for LuciPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lampioni>()
            .init_resource::<LuciVere>()
            .add_systems(Update, accendi.before(SeguiOcchio));
    }
}
