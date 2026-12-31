//! Benchmark a un clic e misura della scheda video.
//!
//! Due usi: `Percorso` guida da solo per Locarno e misura ciò che si sente giocando; `Misura` tiene ferma la telecamera e
//! prova risoluzioni ed effetti uno alla volta, per sapere quanti millisecondi costa ognuno su questo computer.
//! Il risultato è un file di testo (e uno JSON) nella cartella personale, da mandare a chi sviluppa.

use crate::diagnosi::{memoria, memoria_video, passaggi, percentile};
use crate::guida::{Guida, SuoloVivo, metti_su_strada};
use crate::occhio::{Inquadratura, Vista};
use crate::qualita::Scelte;
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use serde::Serialize;
use sg_dati::impostazioni::{Effetto, Impostazioni, Profilo, Scala};
use sg_grafica::ambiente::Ambiente;
use sg_grafica::comune::InCompilazione;
use sg_mondo::percorso::{Grafo, PilotaAutomatico};
use sg_mondo::{Magazzino, Mondo};
use std::path::PathBuf;

/// Tappe del giro: Piazza Grande, lungolago, stazione, salita verso Orselina.
const GIRO: [[f64; 2]; 6] = [
    [804.0, -18.0],
    [1247.0, 70.0],
    [1200.0, -131.0],
    [1170.0, -360.0],
    [786.0, -944.0],
    [551.0, -1102.0],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Percorso,
    Misura,
}

/// Un pezzo di prova: dove, con quali scelte, per quanto.
#[derive(Clone, Debug)]
struct Passo {
    nome: String,
    scelte: Impostazioni,
    guida: bool,
    posto: [f64; 2],
    ora: f32,
    meteo: &'static str,
    secondi: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Esito {
    pub nome: String,
    pub profilo: String,
    pub fps: f32,
    pub media_ms: f32,
    pub p99_ms: f32,
    pub peggiore_ms: f32,
    /// Fotogrammi oltre 50 ms.
    pub blocchi: usize,
    pub scheda_ms: f32,
    /// Processore: il gioco, e la preparazione del disegno.
    pub gioco_ms: f32,
    pub disegno_ms: f32,
    /// I sistemi con il fotogramma più lento.
    pub lenti: Vec<(String, f32)>,
    pub passaggi: Vec<(String, f32)>,
    pub memoria_mb: f32,
    pub fotogrammi: usize,
}

#[derive(Serialize, Default)]
struct Rapporto {
    versione: &'static str,
    tipo: String,
    scheda: String,
    driver: String,
    sistema: String,
    processori: usize,
    finestra: [u32; 2],
    software: bool,
    /// Secondi dall'avvio del programma a quando il mondo è pronto da guidare.
    avvio_s: f32,
    video_mb: Option<f32>,
    esiti: Vec<Esito>,
}

pub(crate) struct InCorso {
    tipo: Tipo,
    passi: Vec<Passo>,
    quale: usize,
    /// Secondi dall'inizio del passo; negativi = si aspetta che tutto sia caricato e stabile.
    tempo: f32,
    tempi: Vec<f32>,
    /// Secondi veri passati dall'apertura del programma a quando si può guidare (solo se si parte da riga di comando).
    avvio: Option<f32>,
    prima: Impostazioni,
    vista: Vista,
    esiti: Vec<Esito>,
}

#[derive(Resource, Default)]
pub struct Benchmark {
    corso: Option<InCorso>,
    /// Chi vuole farlo partire scrive qui.
    pub richiesto: Option<Tipo>,
    /// Alla fine si chiude il gioco (avvio da riga di comando).
    pub poi_esci: bool,
    /// File, testo completo (da copiare) e numeri dell'ultima misura.
    pub ultimo: Option<(PathBuf, String, Vec<Esito>)>,
}

impl Benchmark {
    /// Da far partire appena il gioco è pronto (avvio da riga di comando): alla fine si chiude tutto.
    pub fn all_avvio(richiesto: Option<Tipo>) -> Self {
        Self {
            richiesto,
            poi_esci: richiesto.is_some(),
            ..default()
        }
    }
    pub fn in_corso(&self) -> bool {
        self.corso.is_some()
    }
    /// Testo da mostrare mentre gira.
    pub fn avanzamento(&self) -> Option<String> {
        let c = self.corso.as_ref()?;
        Some(format!(
            "Prova {} di {}: {}",
            c.quale + 1,
            c.passi.len(),
            c.passi.get(c.quale)?.nome
        ))
    }
}

fn passi(tipo: Tipo, base: &Impostazioni) -> Vec<Passo> {
    let mut v = Vec::new();
    let mut fermo = base.clone();
    fermo.grafica.limite_fps = 0;
    fermo.grafica.sincronia = false;
    match tipo {
        Tipo::Percorso => {
            for (nome, ora, meteo) in [
                ("Giro di Locarno, giorno", 15.0, "sereno"),
                (
                    "Giro di Locarno, notte con pioggia",
                    22.0,
                    "pioggia_intensa",
                ),
            ] {
                v.push(Passo {
                    nome: nome.into(),
                    scelte: fermo.clone(),
                    guida: true,
                    posto: GIRO[0],
                    ora,
                    meteo,
                    secondi: 75.0,
                });
            }
        }
        Tipo::Misura => {
            let p = |nome: String, scelte: Impostazioni, posto: [f64; 2], ora: f32, meteo| Passo {
                nome,
                scelte,
                guida: false,
                posto,
                ora,
                meteo,
                secondi: 4.0,
            };
            let mut portatile = fermo.clone();
            portatile.grafica.profilo = Some(Profilo::UltraPortatile);
            portatile.grafica.effetti.clear();
            for righe in [0.45, 0.6, 0.75, 1.0] {
                let mut s = portatile.clone();
                s.grafica.scala = Scala::Fissa(righe);
                v.push(p(
                    format!("Lungolago, risoluzione interna {:.0} %", righe * 100.0),
                    s,
                    GIRO[1],
                    15.0,
                    "sereno",
                ));
            }
            portatile.grafica.scala = Scala::Fissa(0.55);
            for pr in Profilo::TUTTI {
                let mut s = portatile.clone();
                s.grafica.profilo = Some(pr);
                v.push(p(
                    format!("Piazza Grande, {}", pr.nome()),
                    s,
                    GIRO[0],
                    15.0,
                    "sereno",
                ));
            }
            for (posto, ora, meteo) in [
                (GIRO[1], 15.0, "sereno"),
                (GIRO[3], 22.0, "pioggia_intensa"),
            ] {
                v.push(p(
                    format!("Tutto acceso ({meteo})"),
                    portatile.clone(),
                    posto,
                    ora,
                    meteo,
                ));
                for e in Effetto::TUTTI {
                    let mut s = portatile.clone();
                    s.grafica.imposta(e, false);
                    v.push(p(
                        format!("Senza: {} ({meteo})", e.nome()),
                        s,
                        posto,
                        ora,
                        meteo,
                    ));
                }
            }
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn gira(
    tempo: Res<Time<Real>>,
    mut b: ResMut<Benchmark>,
    mut scelte: ResMut<Scelte>,
    mut guida: ResMut<Guida>,
    mut suolo: ResMut<SuoloVivo>,
    mag: Option<Res<Magazzino>>,
    mondo: Res<Mondo>,
    case: Res<sg_mondo::case::Case>,
    compila: Res<InCompilazione>,
    mut amb: ResMut<Ambiente>,
    (mut vista, mut inq): (ResMut<Vista>, ResMut<Inquadratura>),
    (d, cpu): (Res<DiagnosticsStore>, Res<crate::diagnosi::Processore>),
    (scheda, dispositivo): (Option<Res<RenderAdapterInfo>>, Option<Res<RenderDevice>>),
    finestre: Query<&Window>,
    mut esci: MessageWriter<AppExit>,
) {
    let Some(mag) = mag else { return };
    if let Some(tipo) = b.richiesto.take()
        && b.corso.is_none()
    {
        b.corso = Some(InCorso {
            tipo,
            passi: passi(tipo, &scelte.0),
            quale: 0,
            tempo: f32::NEG_INFINITY,
            tempi: Vec::new(),
            avvio: None,
            prima: scelte.0.clone(),
            vista: *vista,
            esiti: Vec::new(),
        });
    }
    let Some(mut c) = b.corso.take() else { return };
    let dt = tempo.delta_secs();
    let Some(p) = c.passi.get(c.quale).cloned() else {
        // finito: si rimette tutto com'era e si scrive il rapporto
        scelte.0 = c.prima.clone();
        *vista = c.vista;
        guida.automatico = None;
        inq.segue = true;
        let video = dispositivo
            .as_ref()
            .and_then(|d| memoria_video(d))
            .map(|v| v.0);
        let r = rapporto(
            &c,
            scheda.as_deref(),
            video,
            finestre.iter().next(),
            b.poi_esci,
        );
        match scrivi(&r) {
            Ok(f) => {
                println!("{}", f.display());
                b.ultimo = Some((f, in_testo(&r), c.esiti));
            }
            Err(e) => {
                error!("rapporto non salvato: {e}");
                b.ultimo = Some((PathBuf::new(), in_testo(&r), c.esiti));
            }
        }
        if b.poi_esci {
            esci.write(AppExit::Success);
        }
        return;
    };
    if c.tempo == f32::NEG_INFINITY {
        scelte.0 = p.scelte.clone();
        scelte.0.partita.ora = p.ora;
        scelte.0.partita.meteo = p.meteo.into();
        scelte.0.partita.ciclo = false;
        amb.ora = p.ora;
        amb.meteo = sg_grafica::ambiente::Meteo::da_chiave(p.meteo).unwrap_or_default();
        amb.a_regime();
        *vista = Vista::Dietro;
        guida.automatico = None;
        metti_su_strada(&mut guida, &mut suolo, &mag, p.posto[0], p.posto[1]);
        inq.riparti = true;
        if p.guida {
            let punti = Grafo::nuovo(&mag).giro(&GIRO);
            guida.automatico = Some(PilotaAutomatico::nuovo(punti, 50.0 / 3.6 * 1.3));
        }
        c.tempo = -1.5;
        c.tempi.clear();
        sg_mondo::peggiori();
    } else if c.tempo < 0.0 {
        // si parte a contare quando il mondo c'è e i programmi della scheda sono pronti
        let pronto = mondo.pronto() && case.pronte() && compila.quanti() == 0;
        if p.guida && !pronto {
            guida.sim.imposta_velocita(0.0);
        }
        c.tempo = if pronto {
            (c.tempo + dt.min(0.1)).min(0.0)
        } else {
            -1.5
        };
        if c.tempo >= 0.0 {
            sg_mondo::peggiori();
        }
        if pronto && c.avvio.is_none() {
            c.avvio = Some(tempo.elapsed_secs());
        }
    } else {
        c.tempo += dt;
        c.tempi.push(dt * 1000.0);
        let arrivato = p.guida
            && guida
                .automatico
                .as_ref()
                .is_some_and(PilotaAutomatico::finito);
        if c.tempo >= p.secondi || arrivato {
            c.esiti.push(esito(&p, &mut c.tempi, &d, cpu.ms()));
            c.quale += 1;
            c.tempo = f32::NEG_INFINITY;
        }
    }
    b.corso = Some(c);
}

fn esito(p: &Passo, tempi: &mut [f32], d: &DiagnosticsStore, cpu: (f32, f32)) -> Esito {
    let media = tempi.iter().sum::<f32>() / tempi.len().max(1) as f32;
    let pass = passaggi(d);
    Esito {
        nome: p.nome.clone(),
        profilo: p.scelte.grafica.profilo().nome().into(),
        fps: 1000.0 / media.max(0.001),
        media_ms: media,
        p99_ms: percentile(tempi, 0.99),
        peggiore_ms: percentile(tempi, 1.0),
        blocchi: tempi.iter().filter(|t| **t > 50.0).count(),
        scheda_ms: pass.iter().map(|p| p.1).sum(),
        gioco_ms: cpu.0,
        disegno_ms: cpu.1,
        lenti: sg_mondo::peggiori()
            .into_iter()
            .take(5)
            .map(|(n, ms)| (n.to_string(), ms))
            .collect(),
        passaggi: pass,
        memoria_mb: memoria().unwrap_or(0.0),
        fotogrammi: tempi.len(),
    }
}

fn rapporto(
    c: &InCorso,
    scheda: Option<&RenderAdapterInfo>,
    video: Option<f32>,
    f: Option<&Window>,
    da_riga: bool,
) -> Rapporto {
    let nome = scheda.map(|s| s.name.clone()).unwrap_or_default();
    Rapporto {
        versione: env!("CARGO_PKG_VERSION"),
        tipo: format!("{:?}", c.tipo),
        software: nome.to_lowercase().contains("llvmpipe") || nome.contains("Basic Render"),
        driver: scheda
            .map(|s| format!("{:?} {} {}", s.backend, s.driver, s.driver_info))
            .unwrap_or_default(),
        scheda: nome,
        sistema: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        processori: std::thread::available_parallelism().map_or(0, usize::from),
        finestra: f
            .map(|f| [f.physical_width(), f.physical_height()])
            .unwrap_or_default(),
        avvio_s: if da_riga {
            c.avvio.unwrap_or_default()
        } else {
            0.0
        },
        video_mb: video,
        esiti: c.esiti.clone(),
    }
}

fn in_testo(r: &Rapporto) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "Swissgass {}: {}", r.versione, r.tipo);
    let _ = writeln!(s, "scheda: {} ({})", r.scheda, r.driver);
    let _ = writeln!(
        s,
        "sistema: {}, {} processori, finestra {} x {}",
        r.sistema, r.processori, r.finestra[0], r.finestra[1]
    );
    if r.avvio_s > 0.0 {
        let _ = writeln!(s, "pronto da guidare dopo {:.1} s dall'avvio", r.avvio_s);
    }
    if let Some(v) = r.video_mb {
        let _ = writeln!(s, "memoria della grafica: {v:.0} MB");
    }
    if r.software {
        let _ = writeln!(
            s,
            "ATTENZIONE: disegna il processore, non una scheda video. Questi tempi non dicono niente del gioco vero."
        );
    }
    for e in &r.esiti {
        let _ = writeln!(
            s,
            "\n{} [{}]\n  {:.1} FPS   media {:.1} ms   99° {:.1} ms   peggiore {:.1} ms   oltre 50 ms: {}   scheda {:.1} ms   processore {:.1} + {:.1} ms   memoria {:.0} MB",
            e.nome,
            e.profilo,
            e.fps,
            e.media_ms,
            e.p99_ms,
            e.peggiore_ms,
            e.blocchi,
            e.scheda_ms,
            e.gioco_ms,
            e.disegno_ms,
            e.memoria_mb
        );
        if !e.lenti.is_empty() {
            let v: Vec<String> = e
                .lenti
                .iter()
                .map(|(n, ms)| format!("{n} {ms:.0}"))
                .collect();
            let _ = writeln!(
                s,
                "    sistemi col fotogramma più lento (ms): {}",
                v.join(", ")
            );
        }
        for (n, ms) in &e.passaggi {
            let _ = writeln!(s, "    {ms:6.2} ms  {n}");
        }
    }
    s
}

fn scrivi(r: &Rapporto) -> anyhow::Result<PathBuf> {
    let c = sg_dati::impostazioni::cartella();
    std::fs::create_dir_all(&c)?;
    let ora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let f = c.join(format!("benchmark_{}_{ora}.txt", r.tipo.to_lowercase()));
    std::fs::write(&f, in_testo(r))?;
    std::fs::write(f.with_extension("json"), serde_json::to_string_pretty(r)?)?;
    Ok(f)
}

pub struct BenchmarkPlugin;

impl Plugin for BenchmarkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Benchmark>()
            .add_systems(PreUpdate, gira);
    }
}
