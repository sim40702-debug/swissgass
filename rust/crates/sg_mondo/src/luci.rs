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
    /// Vetrine accese, per gruppo di case.
    pub negozi: HashMap<(i32, i32), Vec<Negozio>>,
    /// Lampade che non stanno lungo le strade: stazione, giardini (le mette `arredo`).
    pub arredo: HashMap<IdTassello, Vec<Lampione>>,
    /// Cresce quando ne arrivano o se ne vanno.
    pub versione: u32,
}

/// Una vetrina accesa: la sua luce cade sul marciapiede e sta nella mappa a terra.
#[derive(Clone, Copy, Debug)]
pub struct Negozio {
    pub p: DVec3,
    /// Verso la strada.
    pub fuori: Vec2,
    pub larga: f32,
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
        1700.0
    } else {
        3600.0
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
        Transform::from_translation(scarto).looking_to(
            // un po' verso la carreggiata, come i lampioni veri
            Vec3::new(l.verso.x as f32 * 0.35, -1.0, l.verso.y as f32 * 0.35),
            Vec3::new(-l.verso.y as f32, 0.0, l.verso.x as f32),
        ),
        cella,
        SpotLight {
            color: Color::linear_rgb(col.x, col.y, col.z),
            intensity: candele(l) * 4.0 * std::f32::consts::PI * accese * sfuma,
            range: if l.neon {
                12.0
            } else if l.antico {
                24.0
            } else {
                34.0
            },
            outer_angle: if l.antico || l.neon { 1.5 } else { 1.25 },
            inner_angle: if l.antico || l.neon { 0.9 } else { 0.55 },
            shadow_maps_enabled: false,
            ..default()
        },
    )
}

/// Lux sul marciapiede appena fuori da una vetrina.
const LUX_VETRINA: f32 = 65.0;
/// Fin dove arriva la luce di una vetrina (m).
const FINO_VETRINA: f64 = 9.0;

/// Mappa della luce a terra (RGBA8, lux / 40; `a` = vetrine, lux / 80), con la stessa finestra della mappa vicina.
pub fn mappa(
    lampioni: &[Lampione],
    negozi: &[Negozio],
    x0: f64,
    z0: f64,
    lato: usize,
    passo: f64,
) -> Vec<u8> {
    let mut e = vec![Vec3::ZERO; lato * lato];
    let mut vetrine = vec![0f32; lato * lato];
    for n in negozi {
        let (cx, cz) = (n.p.x - x0, n.p.z - z0);
        let raggio = FINO_VETRINA + n.larga as f64 / 2.0;
        let da = |v: f64| ((v - raggio) / passo).floor().max(0.0) as usize;
        let a = |v: f64| (((v + raggio) / passo).ceil().max(0.0) as usize).min(lato);
        for r in da(cz)..a(cz) {
            for c in da(cx)..a(cx) {
                let d = Vec2::new(
                    ((c as f64 + 0.5) * passo - cx) as f32,
                    ((r as f64 + 0.5) * passo - cz) as f32,
                );
                // davanti alla vetrina, che sta poco dietro il punto
                let davanti = d.dot(n.fuori) + 0.7;
                let lato_ = (d.perp_dot(n.fuori).abs() - n.larga / 2.0).max(0.0);
                if davanti < -1.0 {
                    continue;
                }
                let q = davanti.max(0.0);
                let largo = (1.0 - lato_ / (1.0 + q * 0.9)).clamp(0.0, 1.0);
                let sfuma = (1.0 - q / FINO_VETRINA as f32).max(0.0);
                let k = LUX_VETRINA * largo * sfuma * sfuma / (1.0 + q * q * 0.12);
                let v = &mut vetrine[r * lato + c];
                *v = v.max(k);
            }
        }
    }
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
        .zip(&vetrine)
        .flat_map(|(v, n)| {
            let q = |x: f32| (x / 40.0 * 255.0).min(255.0) as u8;
            [q(v.x), q(v.y), q(v.z), q(n / 2.0)]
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
