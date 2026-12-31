//! Pannello di diagnosi (tasto F) e raccolta dei tempi: processore, scheda video per passaggio, memoria, mondo caricato.

use crate::qualita::{Dinamica, Scelte};
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use sg_grafica::effetti::Particelle;
use sg_grafica::regole::Regole;
use sg_mondo::Mondo;
use std::collections::VecDeque;

/// Tempi degli ultimi fotogrammi in millisecondi.
#[derive(Resource, Default)]
pub struct Tempi {
    ultimi: VecDeque<f32>,
}

impl Tempi {
    pub fn percentile(&self, p: f32) -> f32 {
        let mut v: Vec<f32> = self.ultimi.iter().copied().collect();
        percentile(&mut v, p)
    }
    pub fn media(&self) -> f32 {
        self.ultimi.iter().sum::<f32>() / self.ultimi.len().max(1) as f32
    }
}

/// Percentile `p` (0-1) di un elenco di tempi.
pub fn percentile(v: &mut [f32], p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() as f32 * p).ceil() as usize).clamp(1, v.len()) - 1]
}

fn raccogli(tempo: Res<Time<Real>>, mut t: ResMut<Tempi>) {
    t.ultimi.push_back(tempo.delta_secs() * 1000.0);
    if t.ultimi.len() > 300 {
        t.ultimi.pop_front();
    }
}

/// Quanto lavora il processore in ogni fotogramma: il gioco, e la preparazione del disegno (che va in parallelo).
#[derive(Resource, Clone, Default)]
pub struct Processore(std::sync::Arc<[std::sync::atomic::AtomicU32; 2]>);

#[derive(Resource, Default)]
struct Partenza(Option<std::time::Instant>);

impl Processore {
    /// (gioco, disegno) in ms, ammorbiditi.
    pub fn ms(&self) -> (f32, f32) {
        let v = |i: usize| f32::from_bits(self.0[i].load(std::sync::atomic::Ordering::Relaxed));
        (v(0), v(1))
    }
    fn segna(&self, i: usize, da: Option<std::time::Instant>) {
        let Some(da) = da else { return };
        let ms = da.elapsed().as_secs_f32() * 1000.0;
        let o = std::sync::atomic::Ordering::Relaxed;
        let prima = f32::from_bits(self.0[i].load(o));
        self.0[i].store((prima + (ms - prima) * 0.05).to_bits(), o);
    }
}

/// Memoria del processo in MB, letta dal sistema; `None` dove non si sa.
#[allow(unsafe_code)]
pub fn memoria() -> Option<f32> {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pagine: f32 = s.split_whitespace().nth(1)?.parse().ok()?;
        Some(pagine * 4096.0 / 1e6)
    }
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Contatori {
            cb: u32,
            guasti: u32,
            picco: usize,
            uso: usize,
            altri: [usize; 6],
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> isize;
            fn K32GetProcessMemoryInfo(p: isize, c: *mut Contatori, n: u32) -> i32;
        }
        let mut c = Contatori {
            cb: size_of::<Contatori>() as u32,
            ..Default::default()
        };
        // SAFETY: la struttura ha la forma di PROCESS_MEMORY_COUNTERS e la sua misura è dichiarata in `cb`
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        (ok != 0).then_some(c.uso as f32 / 1e6)
    }
    #[cfg(target_os = "macos")]
    {
        let o = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()?;
        String::from_utf8(o.stdout)
            .ok()?
            .trim()
            .parse::<f32>()
            .ok()
            .map(|k| k * 1024.0 / 1e6)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    None
}

/// Memoria chiesta alla scheda video: (usata, riservata) in MB e le voci più grandi. `None` dove il sistema non lo dice.
pub fn memoria_video(d: &RenderDevice) -> Option<(f32, f32, Vec<(String, f32)>)> {
    let r = d.wgpu_device().generate_allocator_report()?;
    let mb = |b: u64| b as f32 / 1e6;
    let mut voci: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    for a in &r.allocations {
        *voci.entry(a.name.to_string()).or_default() += a.size;
    }
    let mut v: Vec<(String, f32)> = voci.into_iter().map(|(n, b)| (n, mb(b))).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    Some((mb(r.total_allocated_bytes), mb(r.total_reserved_bytes), v))
}

/// Tempi della scheda video per passaggio, in ms, dal più caro. Vuoto se la scheda non li sa misurare.
pub fn passaggi(d: &DiagnosticsStore) -> Vec<(String, f32)> {
    let mut v: Vec<(String, f32)> = d
        .iter()
        .filter_map(|d| {
            let p = d.path().as_str();
            let nome = p.strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?;
            Some((nome.to_string(), d.smoothed()? as f32))
        })
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// Per ogni passata: migliaia di vertici, di triangoli che arrivano sullo schermo e di punti colorati (dove la scheda sa contarli).
pub fn scrivi_passate(chi: &str, d: &DiagnosticsStore) {
    let mut m: std::collections::BTreeMap<String, [f64; 3]> = default();
    for x in d.iter() {
        let p = x.path().as_str();
        let Some((nome, che)) = p.strip_prefix("render/").and_then(|p| p.rsplit_once('/')) else {
            continue;
        };
        let k = match che {
            "vertex_shader_invocations" => 0,
            "clipper_primitives_out" => 1,
            "fragment_shader_invocations" => 2,
            _ => continue,
        };
        m.entry(nome.into()).or_default()[k] = x.value().unwrap_or(0.0) / 1000.0;
    }
    let mut tutti = 0.0;
    for (n, [v, t, f]) in m.iter().filter(|x| x.1[0] >= 1.0) {
        println!("PASSATA {chi} {n}: vertici {v:.0}k triangoli {t:.0}k punti {f:.0}k");
        tutti += v;
    }
    println!("PASSATA {chi} in tutto: vertici {tutti:.0}k");
}

#[derive(Component)]
struct Pannello;

#[derive(Resource, Default)]
pub struct Aperto(pub bool);

fn crea(mut commands: Commands) {
    commands.spawn((
        Pannello,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
        Node {
            position_type: PositionType::Absolute,
            left: px(8),
            top: px(8),
            padding: UiRect::all(px(8)),
            ..default()
        },
        GlobalZIndex(900),
        Visibility::Hidden,
    ));
}

#[allow(clippy::too_many_arguments)]
fn scrivi(
    (tasti, tastiera, digitando): (
        Res<ButtonInput<KeyCode>>,
        Res<sg_ui::Tastiera>,
        Res<sg_ui::Digitando>,
    ),
    tempo: Res<Time<Real>>,
    mut aperto: ResMut<Aperto>,
    tempi: Res<Tempi>,
    d: Res<DiagnosticsStore>,
    regole: Res<Regole>,
    dinamica: Res<Dinamica>,
    mondo: Res<Mondo>,
    part: Res<Particelle>,
    (scheda, dispositivo): (Option<Res<RenderAdapterInfo>>, Option<Res<RenderDevice>>),
    _scelte: Res<Scelte>,
    mut testo: Query<(&mut Text, &mut Visibility), With<Pannello>>,
    finestre: Query<&Window>,
    mut attesa: Local<f32>,
) {
    if tastiera.appena(&tasti, sg_ui::Azione::Diagnosi) && !digitando.0 {
        aperto.0 = !aperto.0;
        *attesa = 0.0;
    }
    let Ok((mut t, mut v)) = testo.single_mut() else {
        return;
    };
    v.set_if_neq(if aperto.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if !aperto.0 {
        return;
    }
    *attesa -= tempo.delta_secs();
    if *attesa > 0.0 {
        return;
    }
    *attesa = 0.5;
    use std::fmt::Write;
    let mut s = String::new();
    let media = tempi.media();
    let _ = writeln!(
        s,
        "{:.0} FPS   {media:.1} ms   99° {:.1} ms   peggiore {:.1} ms",
        1000.0 / media.max(0.01),
        tempi.percentile(0.99),
        tempi.percentile(1.0)
    );
    let alto = finestre.iter().next().map_or(0, |w| w.physical_height());
    let _ = writeln!(
        s,
        "{}   interna {:.0} righe su {alto}",
        regole.profilo.nome(),
        alto as f32 * dinamica.scala
    );
    if let Some(i) = &scheda {
        let _ = writeln!(s, "{} ({:?})", i.name, i.backend);
    }
    let p = passaggi(&d);
    if p.is_empty() {
        let _ = writeln!(s, "scheda video: tempi non disponibili");
    } else {
        let _ = writeln!(
            s,
            "scheda video {:.1} ms",
            p.iter().map(|p| p.1).sum::<f32>()
        );
        for (n, ms) in p.iter().take(12) {
            let _ = writeln!(s, "  {ms:5.2}  {n}");
        }
    }
    if let Some(m) = memoria() {
        let _ = write!(s, "memoria {m:.0} MB");
    }
    match dispositivo.as_ref().and_then(|d| memoria_video(d)) {
        Some((usata, riservata, _)) => {
            let _ = writeln!(s, "   video {usata:.0} MB (riservati {riservata:.0})");
        }
        None => s.push('\n'),
    }
    let _ = write!(
        s,
        "pezzi in arrivo {} + {}   particelle {}",
        mondo.in_corso,
        mondo.mancanti,
        part.quante()
    );
    t.0 = s;
}

pub struct DiagnosiPlugin;

impl Plugin for DiagnosiPlugin {
    fn build(&self, app: &mut App) {
        // con `SG_CONTI` i contatori della scheda li usa la vegetazione: due insieme non si possono
        if std::env::var("SG_CONTI").is_err() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        let p = Processore::default();
        if let Some(r) = app.get_sub_app_mut(bevy::render::RenderApp) {
            use bevy::render::{Render, RenderSystems};
            r.insert_resource(p.clone())
                .init_resource::<Partenza>()
                .add_systems(
                    Render,
                    (
                        (|mut t: ResMut<Partenza>| t.0 = Some(std::time::Instant::now()))
                            .before(RenderSystems::ExtractCommands),
                        // fin qui prepara; poi consegna alla scheda, e lì può anche aspettarla
                        (|t: Res<Partenza>, p: Res<Processore>| p.segna(1, t.0))
                            .after(RenderSystems::Prepare)
                            .before(RenderSystems::Render),
                    ),
                );
        }
        app.insert_resource(p)
            .init_resource::<Partenza>()
            .add_systems(First, |mut t: ResMut<Partenza>| {
                t.0 = Some(std::time::Instant::now());
            })
            .add_systems(Last, |t: Res<Partenza>, p: Res<Processore>| p.segna(0, t.0))
            .init_resource::<Tempi>()
            .init_resource::<Aperto>()
            .init_resource::<sg_ui::Digitando>()
            .add_systems(Startup, crea)
            .add_systems(Update, (raccogli, scrivi));
    }
}
