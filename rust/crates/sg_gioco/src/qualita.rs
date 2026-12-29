//! Le impostazioni diventano regole, e le regole vanno a chi disegna. Qui anche il limite di FPS e la risoluzione
//! dinamica: se i fotogrammi sono lenti si abbassa la risoluzione interna, mai sotto il minimo del profilo.

use crate::occhio::LuceDelCielo;
use bevy::camera::Camera;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use sg_dati::impostazioni::{Profilo, Scala};
use sg_grafica::ambiente::{Ambiente, Meteo};
use sg_grafica::effetti::EffettiAccesi;
use sg_grafica::finale::Finale;
use sg_grafica::mosso::Mosso;
use sg_grafica::nuvole::Nuvole;
use sg_grafica::regole::Regole;
use sg_grafica::temporale::Temporale;
use sg_mondo::luci::LuciVere;
use std::time::{Duration, Instant};

/// Le scelte di chi gioca. Chi le cambia non deve fare altro: qui si vede che sono cambiate e si applicano.
pub use sg_ui::Scelte;

/// Vero nelle fotografie: niente risoluzione dinamica, niente salvataggi.
#[derive(Resource, Default)]
pub struct Prova(pub bool);

/// Il prossimo cambio d'ora o di meteo si vede subito, senza che l'occhio si abitui (uscita dalla modalità foto).
#[derive(Resource, Default)]
pub struct CieloSubito(pub bool);

/// Modalità foto a gioco fermo: risoluzione piena e campioni di Ultra.
#[derive(Resource, Default)]
pub struct QualitaFoto(pub bool);

/// Una mappa a tutto schermo copre la scena: disegnarla sarebbe lavoro buttato.
fn in_mappa(s: &sg_ui::Schermo) -> bool {
    matches!(s.pagina(), sg_ui::Pagina::Mappa | sg_ui::Pagina::Cantone)
}

fn applica(
    scelte: Res<Scelte>,
    (foto, schermo): (Res<QualitaFoto>, Option<Res<sg_ui::Schermo>>),
    mut commands: Commands,
    mut regole: ResMut<Regole>,
    mut nuvole: ResMut<Nuvole>,
    mut effetti: ResMut<EffettiAccesi>,
    mut luci: ResMut<LuciVere>,
    mut mappa: ResMut<DirectionalLightShadowMap>,
    mut sole: Query<(&mut DirectionalLight, &mut CascadeShadowConfig), With<LuceDelCielo>>,
    mut occhi: Query<(Entity, &mut Finale, &mut Mosso, Has<Bloom>), With<Camera>>,
    mut amb: ResMut<Ambiente>,
) {
    let mut nuove = Regole::di(&scelte.0.grafica);
    if foto.0 {
        nuove = nuove.per_foto(&scelte.0.grafica);
    }
    if schermo.is_some_and(|s| in_mappa(&s)) {
        nuove = nuove.coperta();
    }
    let prima = !scelte.is_changed() && *regole == nuove;
    if prima {
        return;
    }
    let r = nuove;
    regole.set_if_neq(r);
    nuvole.attive = r.nuvole;
    nuvole.passi = r.nuvole_passi;
    nuvole.riquadri = r.nuvole_riquadri;
    *effetti = EffettiAccesi {
        particelle: r.particelle,
        caduta: r.caduta,
        segni: r.segni,
    };
    luci.quante = r.luci;
    luci.raggio = r.luci_raggio;
    if mappa.size != r.ombre_lato {
        mappa.size = r.ombre_lato;
    }
    for (mut l, mut c) in &mut sole {
        l.shadow_maps_enabled = r.ombre;
        *c = CascadeShadowConfigBuilder {
            num_cascades: r.cascate,
            maximum_distance: r.ombre_lontane,
            // la fascia più fine arriva sempre oltre la moto vista da dietro: se no in Bassa la sua ombra spariva
            first_cascade_far_bound: (r.ombre_lontane * 0.085).max(14.0),
            overlap_proportion: 0.15,
            ..default()
        }
        .build();
    }
    for (e, mut f, mut m, ha) in &mut occhi {
        m.forza = if r.sfocatura {
            scelte.0.telecamera_vera().sfocatura
        } else {
            0.0
        };
        m.campioni = if r.righe > 700.0 { 12 } else { 7 };
        f.nitidezza = if r.nitidezza { 0.35 } else { 0.0 };
        f.grana = if r.grana { 1.0 } else { 0.0 };
        match (r.bagliore, ha) {
            (true, false) => {
                commands.entity(e).insert(crate::occhio::bagliore());
            }
            (false, true) => {
                commands.entity(e).remove::<Bloom>();
            }
            _ => {}
        }
    }
    amb.correzione_ev = scelte.0.grafica.luminosita;
}

/// Che genere di scheda video è (lo stesso elenco di wgpu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenereScheda {
    Dedicata,
    Integrata,
    Virtuale,
    Nessuna,
}

impl GenereScheda {
    pub fn di(i: &RenderAdapterInfo) -> Self {
        match format!("{:?}", i.device_type).as_str() {
            "DiscreteGpu" => Self::Dedicata,
            "IntegratedGpu" => Self::Integrata,
            "VirtualGpu" => Self::Virtuale,
            _ => Self::Nessuna,
        }
    }
}

/// Il profilo per questo computer. Sulle schede integrate si parte da Ultra portatile: il benchmark o la risoluzione
/// dinamica dicono poi se regge.
pub fn profilo_adatto(nome: &str, tipo: GenereScheda) -> Profilo {
    let n = nome.to_lowercase();
    match tipo {
        GenereScheda::Dedicata => {
            // le schede da 8 GB in su della serie 40 e pari
            let forte = [
                "rtx 40", "rtx 50", "rtx 3080", "rtx 3090", "rx 78", "rx 79", "rx 90", "rx 69",
                "rx 68",
            ];
            if forte.iter().any(|f| n.contains(f)) {
                Profilo::Ultra
            } else {
                Profilo::Alta
            }
        }
        GenereScheda::Integrata | GenereScheda::Virtuale => {
            // le integrate Intel prima delle Xe (UHD, HD) hanno un quarto della potenza
            if n.contains("uhd") || n.contains("hd graphics") {
                Profilo::Bassa
            } else {
                Profilo::UltraPortatile
            }
        }
        GenereScheda::Nessuna => Profilo::Bassa,
    }
}

/// Al primo avvio si sceglie da soli, e la scelta si salva.
fn primo_avvio(
    scheda: Option<Res<RenderAdapterInfo>>,
    prova: Res<Prova>,
    mut scelte: ResMut<Scelte>,
) {
    if prova.0 || scelte.0.grafica.profilo.is_some() {
        return;
    }
    if let Some(i) = scheda {
        let p = profilo_adatto(&i.name, GenereScheda::di(&i));
        info!("primo avvio su {}: profilo {}", i.name, p.nome());
        scelte.0.grafica.profilo = Some(p);
    }
}

/// Ora, meteo e stagione scelti (solo quando cambiano nelle impostazioni).
fn momento(
    scelte: Res<Scelte>,
    prova: Res<Prova>,
    pausa: Res<sg_ui::Pausa>,
    mut subito: ResMut<CieloSubito>,
    mut amb: ResMut<Ambiente>,
    mut prima: Local<Option<(f32, String, bool, bool, u32)>>,
) {
    if prova.0 {
        return;
    }
    let p = &scelte.0.partita;
    let ora = (p.ora, p.meteo.clone(), p.ciclo, p.realistico, p.mese);
    if prima.as_ref() == Some(&ora) {
        return;
    }
    if prima.as_ref().is_none_or(|v| v.0 != p.ora) {
        amb.ora = p.ora;
    }
    amb.meteo = Meteo::da_chiave(&p.meteo).unwrap_or_default();
    amb.ciclo = p.ciclo;
    amb.realistico = p.realistico;
    amb.giorno = if p.mese == 8 {
        235.0
    } else {
        (p.mese as f32 - 0.5) * 30.44
    };
    // all'avvio, e quando si sceglie dal menu a gioco fermo, si vede subito com'è
    let subito = prima.is_none() || pausa.0 || std::mem::take(&mut subito.0);
    *prima = Some(ora);
    if subito {
        amb.a_regime();
    }
}

/// Finestra, sincronia, schermo intero.
fn finestra(scelte: Res<Scelte>, mut f: Query<&mut Window, With<PrimaryWindow>>) {
    if !scelte.is_changed() {
        return;
    }
    let g = &scelte.0.grafica;
    for mut w in &mut f {
        let modo = if g.schermo_intero {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if w.mode != modo {
            w.mode = modo;
        }
        let p = if g.sincronia {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        };
        if w.present_mode != p {
            w.present_mode = p;
        }
    }
}

/// Risoluzione interna di adesso.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Dinamica {
    pub scala: f32,
    media: f32,
    da_quando: f32,
}

impl Default for Dinamica {
    fn default() -> Self {
        Self {
            scala: 0.6,
            media: 0.0,
            da_quando: 0.0,
        }
    }
}

fn dinamica(
    tempo: Res<Time<Real>>,
    scelte: Res<Scelte>,
    regole: Res<Regole>,
    prova: Res<Prova>,
    carico: Option<Res<sg_ui::Avanzamento>>,
    (foto, schermo): (Res<QualitaFoto>, Option<Res<sg_ui::Schermo>>),
    mut d: ResMut<Dinamica>,
    mut occhi: Query<(&mut Temporale, &Camera)>,
) {
    if prova.0 {
        return;
    }
    if carico.is_some_and(|c| !c.finito) || schermo.is_some_and(|s| in_mappa(&s)) {
        // la scena è coperta dal caricamento o da una mappa: si disegna piccolissima
        for (mut t, _) in &mut occhi {
            if t.scala != 0.1 {
                t.scala = 0.1;
            }
        }
        d.media = 0.0;
        return;
    }
    if foto.0 {
        for (mut t, _) in &mut occhi {
            if t.scala != 1.0 {
                t.scala = 1.0;
            }
        }
        // i tempi di adesso non dicono niente del gioco
        d.media = 0.0;
        return;
    }
    let dt = tempo.delta_secs();
    if dt <= 0.0 || dt > 0.5 {
        // troppo lento per misurare, ma piccolissima come durante il caricamento non deve restare
        for (mut t, _) in &mut occhi {
            if t.scala <= 0.1 {
                t.scala = d.scala.clamp(0.3, 1.0);
            }
        }
        return;
    }
    d.media = if d.media == 0.0 {
        dt
    } else {
        d.media + (dt - d.media) * (dt * 3.0).min(0.5)
    };
    d.da_quando += dt;
    for (mut t, cam) in &mut occhi {
        let Some(m) = cam.physical_viewport_size() else {
            continue;
        };
        let righe = m.y.max(1) as f32;
        let (voluta, minima) = (
            (regole.righe / righe).clamp(0.3, 1.0),
            (regole.righe_minime / righe).clamp(0.3, 1.0),
        );
        let scala = match scelte.0.grafica.scala {
            Scala::Fissa(s) => s.clamp(0.3, 1.0),
            Scala::Dinamica => {
                if d.scala < minima || d.scala > 1.0 {
                    d.scala = voluta;
                }
                let limite = scelte.0.grafica.limite_fps;
                let fps = if limite > 0 {
                    regole.fps.min(limite as f32)
                } else {
                    regole.fps
                };
                let obiettivo = 1.0 / fps;
                // si cambia poco e di rado: un cambio di risoluzione non si deve vedere
                if d.da_quando > 0.6 {
                    let rapporto = d.media / obiettivo;
                    let nuova = if rapporto > 1.06 {
                        d.scala * (1.0 / rapporto).sqrt().max(0.9)
                    } else if rapporto < 0.82 {
                        // sale fino al voluto; oltre, solo se c'è molto margine
                        let tetto = if rapporto < 0.6 { 1.0 } else { voluta };
                        (d.scala * 1.04).min(tetto.max(d.scala))
                    } else {
                        d.scala
                    }
                    .clamp(minima, 1.0);
                    if (nuova - d.scala).abs() > 0.004 {
                        d.scala = nuova;
                        d.da_quando = 0.0;
                    }
                }
                d.scala
            }
        };
        if (t.scala - scala).abs() > 0.002 {
            t.scala = scala;
        }
    }
}

/// Limite di FPS: si aspetta alla fine del fotogramma. Dormire scalda meno che girare a vuoto; l'ultimo millisecondo si
/// aspetta sveglio, perché il sonno del sistema non è preciso.
fn limita(scelte: Res<Scelte>, prova: Res<Prova>, mut prossimo: Local<Option<Instant>>) {
    let l = scelte.0.grafica.limite_fps;
    if l == 0 || prova.0 {
        *prossimo = None;
        return;
    }
    let passo = Duration::from_secs_f64(1.0 / f64::from(l));
    let adesso = Instant::now();
    let fine = prossimo.unwrap_or(adesso);
    if fine > adesso {
        let resta = fine - adesso;
        if resta > Duration::from_micros(1500) {
            std::thread::sleep(resta - Duration::from_micros(1200));
        }
        while Instant::now() < fine {
            std::hint::spin_loop();
        }
        *prossimo = Some(fine + passo);
    } else {
        // in ritardo: non si recupera, si riparte da adesso
        *prossimo = Some(adesso + passo);
    }
}

/// Dove si salvano, e l'ultimo errore da raccontare.
#[derive(Resource, Clone)]
pub struct Salvataggio {
    pub file: std::path::PathBuf,
    errore: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl Salvataggio {
    pub fn in_file(file: std::path::PathBuf) -> Self {
        Self {
            file,
            errore: std::sync::Arc::default(),
        }
    }
}

/// Perché non si è potuto scrivere, per chi gioca.
pub fn perche_non_scrive(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::StorageFull | K::QuotaExceeded => "il disco è pieno. Libera un po' di spazio",
        K::PermissionDenied | K::ReadOnlyFilesystem => "la cartella non si può scrivere",
        _ => "il disco non risponde",
    }
}

fn racconta_errori(s: Res<Salvataggio>, avvisi: Option<ResMut<sg_ui::Avvisi>>) {
    let e = s
        .errore
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let (Some(e), Some(mut a)) = (e, avvisi) {
        a.di(format!("Impostazioni non salvate: {e}"));
    }
}

/// Salva poco dopo l'ultimo cambio, non a ogni scatto di un cursore.
fn salva(
    tempo: Res<Time<Real>>,
    dove: Res<Salvataggio>,
    scelte: Res<Scelte>,
    prova: Res<Prova>,
    mut attesa: Local<Option<f32>>,
) {
    if prova.0 {
        return;
    }
    if scelte.is_changed() && !scelte.is_added() {
        *attesa = Some(1.0);
    }
    if let Some(a) = &mut *attesa {
        *a -= tempo.delta_secs();
        if *a <= 0.0 {
            *attesa = None;
            let (i, dove) = (scelte.0.clone(), dove.clone());
            bevy::tasks::IoTaskPool::get()
                .spawn(async move {
                    if let Err(e) = i.scrivi(&dove.file) {
                        warn!("impostazioni non salvate: {e}");
                        *dove
                            .errore
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some(perche_non_scrive(&e).into());
                    }
                })
                .detach();
        }
    }
}

pub struct QualitaPlugin;

impl Plugin for QualitaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scelte>()
            .init_resource::<Prova>()
            .insert_resource(Salvataggio::in_file(sg_dati::impostazioni::file()))
            .init_resource::<sg_ui::Pausa>()
            .init_resource::<Dinamica>()
            .init_resource::<QualitaFoto>()
            .init_resource::<CieloSubito>()
            .add_systems(
                PreUpdate,
                (primo_avvio, (applica, momento, finestra)).chain(),
            )
            .add_systems(Last, (dinamica, salva, racconta_errori, limita).chain());
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn se_non_si_salva_lo_dice_e_continua() {
        use std::io::{Error, ErrorKind};
        assert!(perche_non_scrive(&Error::from(ErrorKind::StorageFull)).contains("disco è pieno"));
        // al posto della cartella c'è un file: scrivere non può riuscire
        let f = std::env::temp_dir().join(format!("sg_salva_{}", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Salvataggio::in_file(f.join("impostazioni.json")))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(400),
            ))
            .init_resource::<Scelte>()
            .init_resource::<Prova>()
            .init_resource::<sg_ui::Avvisi>()
            .add_systems(Update, (salva, racconta_errori).chain());
        app.update();
        app.world_mut().resource_mut::<Scelte>().0.suono.muto = true;
        for _ in 0..200 {
            app.update();
            std::thread::sleep(Duration::from_millis(2));
            if app.world().resource::<sg_ui::Avvisi>().ultimo().is_some() {
                break;
            }
        }
        let a = app.world().resource::<sg_ui::Avvisi>();
        assert!(
            a.ultimo()
                .is_some_and(|t| t.starts_with("Impostazioni non salvate"))
        );
        assert!(
            app.world().resource::<Scelte>().0.suono.muto,
            "la scelta vale lo stesso"
        );
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn profilo_per_scheda() {
        let d = GenereScheda::Dedicata;
        let i = GenereScheda::Integrata;
        assert_eq!(
            profilo_adatto("NVIDIA GeForce RTX 4060 Laptop GPU", d),
            Profilo::Ultra
        );
        assert_eq!(profilo_adatto("NVIDIA GeForce GTX 1660", d), Profilo::Alta);
        assert_eq!(
            profilo_adatto("Intel(R) Graphics", i),
            Profilo::UltraPortatile
        );
        assert_eq!(profilo_adatto("Apple M1", i), Profilo::UltraPortatile);
        assert_eq!(
            profilo_adatto("Intel(R) UHD Graphics 620", i),
            Profilo::Bassa
        );
        assert_eq!(
            profilo_adatto("llvmpipe (LLVM 18)", GenereScheda::Nessuna),
            Profilo::Bassa
        );
    }
}
