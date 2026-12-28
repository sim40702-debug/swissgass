//! Montaggio del gioco: con finestra oppure senza (fotografie e prove).

use crate::{guida, occhio, percorsi, scatti};
use bevy::app::{PluginGroupBuilder, ScheduleRunnerPlugin};
use bevy::prelude::*;
use bevy::transform::TransformPlugin;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use sg_mondo::Magazzino;

fn base(finestra: Option<Window>) -> PluginGroupBuilder {
    let senza = finestra.is_none();
    let p = DefaultPlugins
        .build()
        .disable::<TransformPlugin>()
        .set(AssetPlugin {
            file_path: percorsi::risorse()
                .canonicalize()
                .unwrap_or_else(|_| percorsi::risorse())
                .to_string_lossy()
                .into_owned(),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: finestra,
            exit_condition: if senza {
                ExitCondition::DontExit
            } else {
                ExitCondition::OnPrimaryClosed
            },
            ..default()
        });
    if senza { p.disable::<WinitPlugin>() } else { p }
}

fn comune(app: &mut App) {
    let (magazzino, errori) = Magazzino::apri(&percorsi::dati());
    for e in &errori {
        error!("{e}");
    }
    carica_materiali(app);
    carica_natura(app);
    app.add_plugins((
        sg_grafica::GraficaPlugin,
        sg_mondo::MondoPlugin,
        guida::GuidaPlugin,
        occhio::OcchioPlugin,
        crate::veicolo::VeicoloPlugin,
    ))
    .insert_resource(magazzino);
}

/// La libreria dei materiali; se manca si parte con tinte piatte.
fn carica_materiali(app: &mut App) {
    use sg_grafica::libreria::{ImmaginiMateriali, materiali_da_file};
    let f = percorsi::risorse().join("materiali.sgm");
    let letto = sg_dati::pacchetto::leggi_valore(&f);
    match letto.map(materiali_da_file) {
        Ok(Some((c, r))) => {
            let mut immagini = app.world_mut().resource_mut::<Assets<Image>>();
            let m = ImmaginiMateriali {
                colore: immagini.add(c),
                rilievo: immagini.add(r),
            };
            app.insert_resource(m);
        }
        Ok(None) => error!("{}: strati diversi da quelli del programma", f.display()),
        Err(e) => error!("{e}"),
    }
}

/// Foglie, rametti e alberi lontani; se mancano il gioco parte senza vegetazione.
fn carica_natura(app: &mut App) {
    let f = percorsi::risorse().join("natura.sgn");
    let mut immagini = app.world_mut().resource_mut::<Assets<Image>>();
    match sg_dati::pacchetto::leggi_valore(&f).map(|v| sg_grafica::verde::natura_da_file(v, &mut immagini)) {
        Ok(Some(n)) => {
            app.insert_resource(n);
        }
        Ok(None) => error!("{}: fatto con un'altra versione delle piante", f.display()),
        Err(e) => error!("{e}"),
    }
}

/// Il gioco vero, con la finestra.
pub fn gioca() {
    let mut app = App::new();
    app.add_plugins(base(Some(Window {
        title: "Swissgass".into(),
        ..default()
    })))
    .insert_resource(occhio::ScalaInterna(0.6));
    comune(&mut app);
    app.add_systems(PostStartup, partenza).run();
}

fn partenza(mut g: ResMut<guida::Guida>, mut s: ResMut<guida::SuoloVivo>, mag: Res<Magazzino>) {
    // Piazza Grande
    guida::metti_su_strada(&mut g, &mut s, &mag, 804.0, -18.0);
}

/// Fotografie senza finestra.
pub fn fotografa(o: scatti::Opzioni) -> anyhow::Result<()> {
    let rullino = scatti::Rullino::carica(&o)?;
    let mut app = App::new();
    app.add_plugins(base(None))
        .add_plugins(ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO))
        .insert_resource(occhio::ScalaInterna(o.scala));
    comune(&mut app);
    app.insert_resource(sg_mondo::pezzi::Raggi {
        lavori: 24,
        per_fotogramma: 200,
        ..default()
    })
    .insert_resource(sg_grafica::comune::BytePerFotogramma(400_000_000))
    .insert_resource(rullino)
        .add_systems(PreStartup, scatti::prepara_pellicola)
        .add_systems(First, scatti::gira)
        .run();
    Ok(())
}
