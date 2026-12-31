//! Fotografie automatiche senza finestra: le stesse inquadrature della 0.18.0 (`tools/grafica/inquadrature.json`).

use crate::guida::{Guida, SuoloVivo, metti_su_strada};
use crate::occhio::{Inquadratura, Vista};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde::Deserialize;
use sg_fisica::Comandi;
use sg_grafica::ambiente::{Ambiente, Meteo, Volta};
use sg_grafica::nuvole::Nuvole;
use sg_grafica::temporale::Temporale;
use sg_mondo::mappe::MappeVive;
use sg_mondo::{Magazzino, Mondo};
use std::path::{Path, PathBuf};

/// Opzioni della riga di comando.
#[derive(Clone, Debug)]
pub struct Opzioni {
    pub inquadrature: PathBuf,
    pub quali: Vec<String>,
    pub cartella: PathBuf,
    pub misura: UVec2,
    pub scala: f32,
    pub attesa: u32,
    /// Profilo ed effetti con cui fotografare.
    pub scelte: sg_dati::impostazioni::Impostazioni,
    /// Con gli strumenti di guida sopra la scena.
    pub strumenti: bool,
    /// Traffico e passanti in tutte le inquadrature che non lo dicono da sé.
    pub vita: Option<f32>,
    /// Come in modalità foto: focale (mm), numero f, distanza di fuoco (m, 0 = automatica).
    pub obiettivo: Option<[f32; 3]>,
    /// Con questa pagina dell'interfaccia aperta (serve `strumenti`).
    pub pagina: Option<sg_ui::Pagina>,
}

#[derive(Deserialize, Clone, Debug, Default)]
struct Cam {
    #[serde(default)]
    assoluto: bool,
    /// Come `assoluto`, ma dal centro del mondo invece che dalla moto.
    #[serde(default)]
    mondo: bool,
    #[serde(default)]
    dist: f64,
    #[serde(default)]
    alt: f64,
    #[serde(default)]
    ang: f64,
    #[serde(default, rename = "guardaAvanti")]
    guarda_avanti: f64,
    #[serde(default, rename = "guardaAlt")]
    guarda_alt: f64,
    #[serde(default)]
    dx: f64,
    #[serde(default)]
    dy: f64,
    #[serde(default)]
    dz: f64,
    #[serde(default)]
    gx: f64,
    #[serde(default)]
    gy: f64,
    #[serde(default)]
    gz: f64,
}

#[derive(Deserialize, Clone, Debug)]
struct Voce {
    id: String,
    x: f64,
    z: f64,
    ora: f32,
    meteo: String,
    #[serde(default)]
    cam: Cam,
    /// Fotografia in movimento: si guida per qualche secondo e si scatta senza fermarsi.
    #[serde(default)]
    moto: Option<Corsa>,
    /// Traffico, passanti e tutto il resto, 0-1; senza, il mondo è vuoto come nella 0.18.0.
    #[serde(default)]
    vita: Option<f32>,
    /// Modelli in fila davanti all'occhio (vedi `vita::vetrina`).
    #[serde(default)]
    mostra: Option<String>,
}

/// Comandi tenuti fissi per una fotografia in movimento.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Corsa {
    kmh: f64,
    secondi: f32,
    gas: f64,
    freno: f64,
    freno_dietro: f64,
    sterzo: f64,
    peso_dietro: f64,
    /// `dietro`, `alta`, `casco`, `ruota`; vuoto = la telecamera dell'inquadratura, che segue la moto da ferma.
    vista: String,
    /// Sequenza: quante fotografie, una ogni `ogni` fotogrammi (30 al secondo).
    film: u32,
    ogni: u32,
    /// Invece dei comandi fissi guida il pilota automatico fino a qui.
    verso: Option<[f64; 2]>,
}

#[derive(Deserialize)]
struct Elenco {
    inquadrature: Vec<Voce>,
}

#[derive(Resource)]
pub struct Rullino {
    obiettivo: Option<[f32; 3]>,
    pagina: Option<sg_ui::Pagina>,
    voci: Vec<Voce>,
    cartella: PathBuf,
    misura: UVec2,
    attesa: u32,
    veicolo: sg_fisica::IdVeicolo,
    vita: Option<f32>,
    attuale: usize,
    contati: u32,
    in_corso: bool,
    inizio: std::time::Instant,
    /// Quando è stato disegnato il fotogramma 8 di questa scena: da lì si misura il tempo medio.
    ottavo: std::time::Instant,
}

fn leggi(p: &Path) -> anyhow::Result<Vec<Voce>> {
    let testo = std::fs::read_to_string(p)
        .map_err(|e| anyhow::anyhow!("non riesco a leggere {}: {e}", p.display()))?;
    Ok(serde_json::from_str::<Elenco>(&testo)?.inquadrature)
}

impl Rullino {
    pub fn carica(o: &Opzioni) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&o.cartella)?;
        let mut tutte = leggi(&o.inquadrature)?;
        // inquadrature nuove della versione Rust, accanto a questo programma nella repository
        let nuove = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../strumenti/sg_prove/inquadrature.json");
        if nuove.is_file() {
            tutte.extend(leggi(&nuove)?);
        }
        let voci: Vec<Voce> = if o.quali.is_empty() {
            tutte
        } else {
            o.quali
                .iter()
                .map(|q| {
                    tutte
                        .iter()
                        .find(|v| &v.id == q)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("inquadratura sconosciuta: {q}"))
                })
                .collect::<anyhow::Result<_>>()?
        };
        Ok(Self {
            obiettivo: o.obiettivo,
            pagina: o.pagina,
            voci,
            cartella: o.cartella.clone(),
            misura: o.misura,
            attesa: o.attesa,
            veicolo: sg_fisica::IdVeicolo::da_sigla(&o.scelte.partita.veicolo)
                .unwrap_or(sg_fisica::IdVeicolo::Sm450),
            vita: o.vita,
            attuale: 0,
            contati: 0,
            in_corso: false,
            inizio: std::time::Instant::now(),
            ottavo: std::time::Instant::now(),
        })
    }
}

#[derive(Resource)]
pub struct Pellicola(pub Handle<Image>);

pub fn prepara_pellicola(
    mut commands: Commands,
    mut immagini: ResMut<Assets<Image>>,
    r: Res<Rullino>,
) {
    let i = Image::new_target_texture(r.misura.x, r.misura.y, TextureFormat::Rgba8UnormSrgb, None);
    commands.insert_resource(Pellicola(immagini.add(i)));
}

/// Chiede la fotografia e la salva in PNG.
/// `ultima`: dopo questa si passa all'inquadratura seguente.
fn scatta(commands: &mut Commands, pellicola: &Pellicola, percorso: PathBuf, ultima: bool) {
    commands
        .spawn(Screenshot::image(pellicola.0.clone()))
        .observe(
            move |foto: On<ScreenshotCaptured>, mut rullino: ResMut<Rullino>| {
                match foto.image.clone().try_into_dynamic() {
                    Ok(img) => {
                        if let Err(e) = img.to_rgb8().save(&percorso) {
                            error!("non riesco a salvare {}: {e}", percorso.display());
                        }
                    }
                    Err(e) => error!("fotografia non leggibile: {e}"),
                }
                println!(
                    "{} fatta a {:.1} s",
                    percorso.display(),
                    rullino.inizio.elapsed().as_secs_f32()
                );
                rullino.in_corso = false;
                if ultima {
                    rullino.attuale += 1;
                    rullino.contati = 0;
                }
            },
        );
}

#[allow(clippy::too_many_arguments)]
pub fn gira(
    mut commands: Commands,
    mut r: ResMut<Rullino>,
    p: Res<Pellicola>,
    mut amb: ResMut<Ambiente>,
    mut volta: ResMut<Volta>,
    mut nuvole: ResMut<Nuvole>,
    mut guida: ResMut<Guida>,
    mut suolo: ResMut<SuoloVivo>,
    mag: Res<Magazzino>,
    mut inq: ResMut<Inquadratura>,
    mondo: Res<Mondo>,
    (mappe, acque, veicolo, case, arredo, verde, conti, diagnosi): (
        Res<MappeVive>,
        Res<sg_mondo::acque::Acque>,
        Res<crate::veicolo::VeicoloPronto>,
        Res<sg_mondo::case::Case>,
        Res<sg_mondo::arredo::ArredoVivo>,
        Res<sg_mondo::verde::VerdeVivo>,
        Res<sg_grafica::verde::ContiVerde>,
        Res<bevy::diagnostic::DiagnosticsStore>,
    ),
    (mut tmp, occhi): (
        Query<(&mut Temporale, &mut Camera)>,
        Query<Entity, With<Temporale>>,
    ),
    (mut detto, mut vista, mut schermo, mut vita, mut vetrina, traffico): (
        Local<f32>,
        ResMut<Vista>,
        Option<ResMut<sg_ui::Schermo>>,
        ResMut<crate::vita::VitaDellaFoto>,
        ResMut<crate::vita::vetrina::Vetrina>,
        Res<crate::vita::TrafficoVivo>,
    ),
    (compila, scala, mut sole, dispositivo): (
        Res<sg_grafica::comune::InCompilazione>,
        Res<crate::occhio::ScalaInterna>,
        Query<&mut DirectionalLight, With<crate::occhio::LuceDelCielo>>,
        Option<Res<bevy::render::renderer::RenderDevice>>,
    ),
    mut esci: MessageWriter<AppExit>,
) {
    if r.in_corso {
        return;
    }
    let Some(s) = r.voci.get(r.attuale).cloned() else {
        esci.write(AppExit::Success);
        return;
    };
    if r.contati == 0 {
        amb.ora = s.ora;
        vita.0 = s.vita.or(r.vita);
        vetrina.0 = s.mostra.clone();
        amb.meteo = Meteo::da_chiave(&s.meteo).unwrap_or_default();
        // le scene con la neve della 0.18.0 sono in pianura: lì il meteo realistico era spento
        amb.realistico = !s.meteo.starts_with("neve");
        guida.attiva = false;
        // ogni foto comincia con una moto intera: niente ferite della scena di prima
        guida.sim = sg_fisica::Simulatore::new(r.veicolo, 1);
        let trovata = metti_su_strada(&mut guida, &mut suolo, &mag, s.x, s.z);
        let q = match trovata {
            Some(q) => q,
            // senza dati si fotografa solo il cielo: serve a regolare nuvole e luce in pochi secondi
            None if mag.vuoto() => sg_fisica::PuntoStrada {
                posizione: [s.x, 205.0, s.z],
                direzione: [0.0, -1.0],
            },
            None => {
                error!("{}: nessuna strada vicina", s.id);
                r.attuale += 1;
                return;
            }
        };
        if trovata.is_none() {
            guida.sim.posiziona(q);
        }
        let m = DVec3::from(q.posizione);
        let ang = guida.sim.veicolo().angolo;
        let c = &s.cam;
        if c.assoluto || c.mondo {
            let m = if c.mondo { DVec3::ZERO } else { m };
            inq.occhio = m + DVec3::new(c.dx, c.dy, c.dz);
            inq.guarda = m + DVec3::new(c.gx, c.gy, c.gz);
        } else {
            let a = ang + c.ang.to_radians();
            let avanti = DVec3::new(-ang.sin(), 0.0, -ang.cos());
            inq.occhio = m + DVec3::new(a.sin() * c.dist, c.alt, a.cos() * c.dist);
            inq.guarda = m + avanti * c.guarda_avanti + DVec3::Y * c.guarda_alt;
        }
        println!(
            "{}: veicolo {:.0} {:.0} occhio {:.0} {:.0}",
            s.id, m.x, m.z, inq.occhio.x, inq.occhio.z
        );
        inq.fov = r.obiettivo.map_or(65.0, |o| sg_grafica::fuoco::campo(o[0]));
        guida.fissi = None;
        guida.automatico = None;
        if let Some(c) = &s.moto {
            *vista = match c.vista.as_str() {
                "alta" => Vista::Alta,
                "casco" => Vista::Casco,
                "ruota" => Vista::Ruota,
                _ => Vista::Dietro,
            };
        }
        inq.segue = false;
        inq.su = Vec3::Y;
        amb.quota = inq.occhio.y as f32;
        amb.a_regime();
        volta.calcola_ora(&amb);
        nuvole.subito = 3;
        for (mut t, mut c) in &mut tmp {
            t.taglio += 1;
            // finché manca qualcosa si disegna piccolissimo: si fa prima. (Spegnere la telecamera no: Bevy perderebbe
            // i cambi di visibilità avvenuti nel frattempo.)
            t.scala = 0.08;
            c.is_active = true;
        }
        r.contati = 1;
        return;
    }
    r.contati += 1;
    // il mondo e le mappe devono essere pronti, poi l'upscaling si riempie
    let pronto = mondo.pronto()
        && mappe.pronte()
        && acque.pronte()
        && veicolo.0
        && case.pronte()
        && arredo.pronto()
        && verde.pronto()
        && traffico.pronto();
    // una volta partiti non ci si ferma più: muovendosi c'è sempre qualcosa che arriva, come nel gioco
    let in_corsa = s.moto.is_some() && r.contati > 6;
    if !pronto && !in_corsa && r.contati < 20_000 {
        r.contati = 2;
        nuvole.subito = 2;
        // senza ombre finché si carica: con il disegno fatto dal processore costano più di tutto il resto
        for mut l in &mut sole {
            l.shadow_maps_enabled = false;
        }
        let ora = r.inizio.elapsed().as_secs_f32();
        if ora - *detto > 5.0 {
            *detto = ora;
            println!(
                "{ora:.0} s: {} pezzi in corso, {} da fare, mappe {}, acque {}, veicolo {}, case {}, {}",
                mondo.in_corso,
                mondo.mancanti,
                mappe.stato(),
                acque.pronte(),
                veicolo.0,
                case.pronte(),
                verde.stato()
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        return;
    }
    if let Some([focale, apertura, distanza]) = r.obiettivo {
        for e in &occhi {
            commands.entity(e).insert(sg_grafica::fuoco::Fuoco {
                focale,
                apertura,
                distanza,
                campioni: 200,
                fermo: true,
                vicino: 0.08,
            });
        }
        for (mut t, _) in &mut tmp {
            t.fermo = r.contati.saturating_sub(12);
        }
    }
    if r.contati == 5
        && let (Some(p), Some(s)) = (r.pagina, &mut schermo)
    {
        s.apri(p);
    }
    if std::env::var("SG_TEMPI").is_ok() {
        println!(
            "fotogramma {} a {:.1} s",
            r.contati,
            r.inizio.elapsed().as_secs_f32()
        );
    }
    for mut l in &mut sole {
        if !l.shadow_maps_enabled {
            l.shadow_maps_enabled = true;
        }
    }
    for (mut t, _) in &mut tmp {
        if t.scala != scala.0 {
            t.scala = scala.0;
            t.taglio += 1;
        }
    }
    // i programmi della scheda video si compilano la prima volta che servono: finché mancano la foto sarebbe bucata
    if compila.rotti() {
        error!("un programma della scheda video è sbagliato: la foto non si può fare");
        esci.write(AppExit::error());
        return;
    }
    if compila.quanti() > 0 && !in_corsa && r.contati < 5000 {
        r.contati = r.contati.min(5);
        nuvole.subito = 2;
        for (mut t, _) in &mut tmp {
            t.taglio += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        return;
    }
    let mut attesa = r.attesa;
    if let Some(c) = &s.moto {
        // 30 fotogrammi al secondo di tempo del gioco, qualunque sia il tempo vero
        // gli ultimi 20 si disegnano davvero (scie, fumo, telecamera); quelli prima solo la fisica
        let tutti = (c.secondi * 30.0) as u32;
        let disegnati = tutti.min(20);
        attesa = 6 + disegnati;
        if r.contati == 6 {
            guida.sim.imposta_velocita(c.kmh / 3.6);
            guida.fissi = Some(Comandi {
                gas: c.gas,
                freno_davanti: c.freno,
                freno_dietro: c.freno_dietro,
                sterzo: c.sterzo,
                peso_dietro: c.peso_dietro,
                peso_avanti: 0.0,
            });
            let Guida {
                sim,
                fissi: Some(com),
                ..
            } = &mut *guida
            else {
                return;
            };
            for _ in disegnati..tutti {
                sim.avanza(1.0 / 30.0, com, &suolo.suolo);
            }
            guida.attiva = true;
            if let Some(v) = c.verso {
                let p = guida.posizione();
                let punti = sg_mondo::percorso::Grafo::nuovo(&mag).giro(&[[p.x, p.z], v]);
                guida.automatico = Some(sg_mondo::percorso::PilotaAutomatico::nuovo(
                    punti,
                    c.kmh / 3.6,
                ));
                guida.fissi = None;
            }
            inq.segue = !c.vista.is_empty();
        }
    }
    if let Some(c) = s.moto.as_ref().filter(|c| c.film > 0)
        && r.contati > 14
    {
        let n = r.contati - 14;
        if n.is_multiple_of(c.ogni.max(1)) {
            r.in_corso = true;
            let k = n / c.ogni.max(1);
            let percorso = r.cartella.join(format!("{}_{k:03}.png", s.id));
            scatta(&mut commands, &p, percorso, k >= c.film);
        }
        return;
    }
    if r.contati == 8 {
        r.ottavo = std::time::Instant::now();
        crate::vita::tempi::leggi();
    }
    if r.contati > attesa {
        if r.contati > 10 {
            let ms = r.ottavo.elapsed().as_secs_f32() * 1000.0 / (r.contati - 8) as f32;
            println!("{}: {ms:.1} ms a fotogramma", s.id);
            if vita.0.is_some() {
                let n = f64::from(r.contati - 8);
                println!(
                    "{}: vita {:.3} ms di processore a fotogramma, {} mezzi",
                    s.id,
                    crate::vita::tempi::leggi() / n,
                    traffico.traffico.as_ref().map_or(0, |t| t.veicoli.len())
                );
            }
            if let Some((usata, riservata, voci)) = dispositivo
                .as_ref()
                .and_then(|d| crate::diagnosi::memoria_video(d))
            {
                let cosa: Vec<String> = voci
                    .iter()
                    .take(14)
                    .map(|(n, m)| format!("{n} {m:.0}"))
                    .collect();
                println!(
                    "{}: memoria video {usata:.0} MB (riservati {riservata:.0}): {}",
                    s.id,
                    cosa.join(", ")
                );
            }
        }
        r.in_corso = true;
        // con `SG_PASSATE`: vertici e triangoli davvero elaborati dalla scheda, passata per passata
        if std::env::var("SG_PASSATE").is_ok() {
            crate::diagnosi::scrivi_passate(&s.id, &diagnosi);
        }
        if std::env::var("SG_CONTI").is_ok()
            && let Ok(c) = conti.0.lock()
        {
            println!("{}: {:?}", s.id, *c);
        }
        let percorso = r.cartella.join(format!("{}.png", s.id));
        scatta(&mut commands, &p, percorso, true);
    }
}
