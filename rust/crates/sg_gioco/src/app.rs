//! Montaggio del gioco: con finestra oppure senza (fotografie e prove).

use crate::{guida, occhio, percorsi, scatti};
use bevy::app::{
    PluginGroupBuilder, ScheduleRunnerPlugin, TaskPoolOptions, TaskPoolPlugin,
    TaskPoolThreadAssignmentPolicy,
};
use bevy::prelude::*;
use bevy::transform::TransformPlugin;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use sg_dati::impostazioni::Impostazioni;
use sg_mondo::Magazzino;

pub(crate) fn base(finestra: Option<Window>) -> PluginGroupBuilder {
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
        .set(TaskPoolPlugin {
            task_pool_options: TaskPoolOptions {
                // almeno due per costruire il mondo in secondo piano, anche sui processori piccoli
                async_compute: TaskPoolThreadAssignmentPolicy {
                    min_threads: if senza { 4 } else { 2 },
                    max_threads: 6,
                    percent: 0.35,
                    on_thread_spawn: None,
                    on_thread_destroy: None,
                },
                ..default()
            },
        })
        .set(bevy::render::RenderPlugin {
            render_creation: bevy::render::settings::RenderCreation::Automatic(Box::new(
                bevy::render::settings::WgpuSettings {
                    // blocchi piccoli: su una grafica integrata la memoria della scheda è quella del computer
                    memory_hints: bevy::render::settings::MemoryHints::MemoryUsage,
                    ..default()
                },
            )),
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
    let (magazzino, errori) = Magazzino::apri_da(&percorsi::cartelle_dati());
    for e in &errori {
        error!("{e}");
    }
    app.insert_resource(crate::interfaccia::DatiRovinati(
        errori.iter().filter_map(|e| e.file()).collect(),
    ));
    carica_materiali(app);
    carica_natura(app);
    app.add_plugins((
        sg_grafica::GraficaPlugin,
        sg_mondo::MondoPlugin,
        guida::GuidaPlugin,
        occhio::OcchioPlugin,
        crate::veicolo::VeicoloPlugin,
        crate::qualita::QualitaPlugin,
        crate::sbuffi::SbuffiPlugin,
        crate::diagnosi::DiagnosiPlugin,
        crate::conti::ContiPlugin,
        crate::contorno::ContornoPlugin,
        crate::benchmark::BenchmarkPlugin,
        crate::vita::VitaPlugin,
    ))
    .insert_resource(magazzino);
}

/// La libreria dei materiali; se manca si parte con tinte piatte.
fn carica_materiali(app: &mut App) {
    use sg_grafica::libreria::{ImmaginiMateriali, materiali_da_file};
    // quelli pieni se ci sono (si scaricano a parte), altrimenti quelli dell'installatore
    let f = ["materiali.sgm", "materiali_base.sgm"]
        .map(|n| percorsi::risorse().join(n))
        .into_iter()
        .find(|f| f.is_file())
        .unwrap_or_else(|| percorsi::risorse().join("materiali_base.sgm"));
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
    match sg_dati::pacchetto::leggi_valore(&f)
        .map(|v| sg_grafica::verde::natura_da_file(v, &mut immagini))
    {
        Ok(Some(n)) => {
            app.insert_resource(n);
        }
        Ok(None) => error!("{}: fatto con un'altra versione delle piante", f.display()),
        Err(e) => error!("{e}"),
    }
}

/// Tutto il gioco senza scheda video: per misurare quanto lavora il processore e quanta memoria usa il mondo.
pub fn senza_scheda() -> App {
    use bevy::render::RenderPlugin;
    use bevy::render::settings::{RenderCreation, WgpuSettings};
    let mut app = App::new();
    app.add_plugins(base(None).set(RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: None,
            ..default()
        })),
        ..default()
    }))
    .insert_resource(occhio::ScalaInterna(0.6));
    comune(&mut app);
    app
}

/// Il gioco vero, con la finestra.
pub fn gioca(prova: Option<crate::benchmark::Tipo>) {
    let mut app = App::new();
    app.add_plugins(base(Some(Window {
        title: "Swissgass".into(),
        resolution: bevy::window::WindowResolution::new(1280, 800),
        // si mostra quando c'è già qualcosa da vedere: niente lampo chiaro
        visible: false,
        ..default()
    })))
    .insert_resource(occhio::ScalaInterna(0.6))
    .insert_resource(crate::qualita::Scelte(Impostazioni::all_avvio()));
    comune(&mut app);
    app.add_plugins((
        crate::suono::SuonoPlugin,
        crate::tasti::TastiPlugin,
        crate::interfaccia::PontePlugin,
        crate::aggiornamenti::AggiornamentiPlugin,
        crate::regioni::RegioniPlugin,
    ))
    .insert_resource(crate::interfaccia::schermo_iniziale())
    .insert_resource(crate::benchmark::Benchmark::all_avvio(prova))
    .insert_resource(ClearColor(sg_ui::tema::FONDO.with_alpha(1.0)))
    .add_systems(PostStartup, partenza)
    .add_systems(Update, mostra_finestra)
    .run();
}

/// La finestra nasce nascosta e compare con il primo disegno già pronto.
fn mostra_finestra(mut f: Query<&mut Window>, mut n: Local<u32>) {
    if *n > 3 {
        return;
    }
    *n += 1;
    if *n == 3 {
        for mut w in &mut f {
            w.visible = true;
        }
    }
}

fn partenza(
    mut g: ResMut<guida::Guida>,
    mut s: ResMut<guida::SuoloVivo>,
    mag: Res<Magazzino>,
    scelte: Res<crate::qualita::Scelte>,
) {
    if let Some(id) = sg_fisica::IdVeicolo::da_sigla(&scelte.0.partita.veicolo) {
        g.sim.cambia_veicolo(id);
    }
    g.sim
        .imposta_mappa_impennate(scelte.0.partita.mappa_impennate);
    // l'ultima partenza scelta, altrimenti Piazza Grande
    let salvata = scelte
        .0
        .partita
        .partenza
        .map(|[e, n]| sg_dati::coord::da_lv95(e, n));
    let messa = salvata.and_then(|(x, z)| guida::metti_su_strada(&mut g, &mut s, &mag, x, z));
    if messa.is_none() {
        guida::metti_su_strada(&mut g, &mut s, &mag, 804.0, -18.0);
    }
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
        lavori: 600,
        per_fotogramma: 800,
        ..default()
    })
    .insert_resource(sg_grafica::comune::BytePerFotogramma(400_000_000))
    .insert_resource(rullino)
    .insert_resource(crate::qualita::Prova(true))
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_nanos(33_333_333),
    ))
    .insert_resource(crate::qualita::Scelte(o.scelte.clone()));
    if o.strumenti {
        app.add_plugins(crate::interfaccia::PontePlugin);
    }
    app.add_systems(PreStartup, scatti::prepara_pellicola)
        .add_systems(First, scatti::gira)
        .run();
    Ok(())
}
