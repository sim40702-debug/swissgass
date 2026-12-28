//! Origine mobile: il mondo è diviso in celle da 1024 m e il disegno è sempre riferito alla cella della telecamera.
//! Così a 80 km da Locarno le posizioni sono precise come in Piazza Grande.
//!
//! 1024 m è un multiplo di tutte le misure con cui si ripetono i materiali vicini: quando l'origine salta da una cella
//! all'altra le immagini a terra non si spostano di un millimetro.

use bevy::math::DVec3;
use bevy::prelude::*;
use big_space::prelude::*;
use sg_grafica::ambiente::AmbienteGpu;
use sg_grafica::comune::AggiornaAmbiente;

pub const LATO_CELLA: f32 = 1024.0;

/// La radice del mondo: tutto ciò che ha una posizione nel mondo è suo figlio.
#[derive(Resource, Clone, Copy)]
pub struct Radice(pub Entity);

/// La telecamera principale (quella attorno a cui si carica il mondo).
#[derive(Component)]
pub struct Occhio;

/// Posizione vera (f64) dell'occhio, aggiornata a ogni fotogramma.
#[derive(Resource, Default, Clone, Copy)]
pub struct PosizioneOcchio(pub DVec3);

/// Cella e scarto per una posizione vera.
pub fn posto(p: DVec3) -> (CellCoord, Vec3) {
    let l = LATO_CELLA as f64;
    // big_space misura gli scarti dal centro della cella: si arrotonda, non si tronca
    let c = (p / l).round();
    (
        CellCoord::new(
            c.x as GridPrecision,
            c.y as GridPrecision,
            c.z as GridPrecision,
        ),
        (p - c * l).as_vec3(),
    )
}

/// Posizione vera da cella e scarto.
pub fn vera(c: &CellCoord, t: Vec3) -> DVec3 {
    DVec3::new(c.x as f64, c.y as f64, c.z as f64) * LATO_CELLA as f64 + t.as_dvec3()
}

fn prepara(mut commands: Commands) {
    let r = commands
        .spawn((
            Name::new("mondo"),
            Visibility::default(),
            BigSpaceRootBundle {
                grid: Grid::new(LATO_CELLA, 0.0),
                ..default()
            },
        ))
        .id();
    commands.insert_resource(Radice(r));
}

fn segui(
    occhio: Query<(&CellCoord, &Transform), With<Occhio>>,
    mut pos: ResMut<PosizioneOcchio>,
    gpu: Option<ResMut<AmbienteGpu>>,
    vero: Option<ResMut<sg_grafica::effetti::OcchioVero>>,
) {
    let Ok((c, t)) = occhio.single() else { return };
    pos.0 = vera(c, t.translation);
    if let Some(mut v) = vero {
        v.0 = pos.0;
    }
    if let Some(mut g) = gpu {
        let o = DVec3::new(c.x as f64, c.y as f64, c.z as f64) * LATO_CELLA as f64;
        g.origine.x = o.x as f32;
        g.origine.y = o.y as f32;
        g.origine.z = o.z as f32;
    }
}

/// Chi muove la telecamera sta prima di questo insieme (in `Update` o `PostUpdate`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SeguiOcchio;

pub struct SpazioPlugin;

impl Plugin for SpazioPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BigSpaceDefaultPlugins)
            // La telecamera va messa al suo posto PRIMA che si calcolino le posizioni di disegno: dopo, tutto il resto
            // sarebbe avanti di un fotogramma (mezzo metro a 60 km/h) e la moto tremerebbe.
            .configure_sets(
                PostUpdate,
                SeguiOcchio
                    .before(BigSpaceSystems::Init)
                    .before(TransformSystems::Propagate),
            )
            .init_resource::<PosizioneOcchio>()
            .add_systems(PreStartup, prepara)
            .add_systems(
                PostUpdate,
                segui.in_set(SeguiOcchio).before(AggiornaAmbiente),
            );
    }
}
