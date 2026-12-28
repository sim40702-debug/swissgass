//! Solo per le fotografie: tutti i modelli in fila davanti all'occhio, anche senza mondo (`"mostra"` in inquadrature.json).

use super::mezzi::{Attrezzi, Copia, FormeMezzi, Mostra};
use crate::guida::Guida;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_grafica::arredo::MaterialiArredo;
use sg_grafica::vita::{MaterialiVita, Segno};
use sg_mondo::spazio::{Radice, SeguiOcchio};
use sg_vita::mezzi::Mezzo;
use sg_vita::traffico::Posa;

/// Che cosa mettere in fila: `mezzi0`, `mezzi1`, `mezzi2` (il numero è il livello).
#[derive(Resource, Default)]
pub struct Vetrina(pub Option<String>);

fn fila(
    mut commands: Commands,
    v: Res<Vetrina>,
    guida: Res<Guida>,
    radice: Res<Radice>,
    (vetro, vita, forme): (
        Option<Res<MaterialiArredo>>,
        Option<Res<MaterialiVita>>,
        Option<Res<FormeMezzi>>,
    ),
    mut mostra: Local<Mostra>,
    mut pose: Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
) {
    let (Some(vetro), Some(vita), Some(forme)) = (vetro, vita, forme) else {
        return;
    };
    let Some(livello) =
        v.0.as_deref()
            .and_then(|q| q.strip_prefix("mezzi"))
            .and_then(|n| n.parse::<usize>().ok())
    else {
        mostra.vuota(&mut commands);
        return;
    };
    let p = guida.posizione();
    // la distanza finta sceglie il livello
    let k = [1000.0, 1.0, 0.45][livello.min(2)];
    let a = Attrezzi {
        forme: &forme,
        vita: &vita,
        vetro: &vetro,
        radice: radice.0,
        occhio: p + bevy::math::DVec3::Y * 32.0,
        k,
    };
    let colori = [8u8, 0, 6, 2, 14, 16, 23, 19, 23];
    let copie = Mezzo::TUTTI.iter().enumerate().map(|(i, m)| {
        let posa = Posa {
            p: glam::DVec3::new(p.x - 12.0 + i as f64 * 3.5, p.y, p.z - 14.0),
            angolo: if i % 2 == 0 {
                std::f64::consts::PI + 0.6
            } else {
                0.6
            },
            ..Posa::default()
        };
        let segno = Segno::mezzo(colori[i], i as u8, true, i % 4 == 1, 1, 0.1, 0.3, 0.35);
        Copia {
            id: i as u64,
            mezzo: *m,
            posa,
            segno,
        }
    });
    mostra.disegna(&mut commands, &a, copie, &mut pose);
}

pub struct VetrinaPlugin;

impl Plugin for VetrinaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vetrina>()
            .add_systems(Update, fila.before(SeguiOcchio));
    }
}
