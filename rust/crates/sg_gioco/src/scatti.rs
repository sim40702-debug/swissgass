//! Fotografie automatiche senza finestra: le stesse inquadrature della 0.18.0 (`tools/grafica/inquadrature.json`).

use crate::guida::{Guida, SuoloVivo, metti_su_strada};
use crate::occhio::Inquadratura;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde::Deserialize;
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
}

#[derive(Deserialize, Clone, Debug)]
struct Cam {
    #[serde(default)]
    assoluto: bool,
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
    cam: Cam,
}

#[derive(Deserialize)]
struct Elenco {
    inquadrature: Vec<Voce>,
}

#[derive(Resource)]
pub struct Rullino {
    voci: Vec<Voce>,
    cartella: PathBuf,
    misura: UVec2,
    attesa: u32,
    attuale: usize,
    contati: u32,
    in_corso: bool,
    inizio: std::time::Instant,
}

fn leggi(p: &Path) -> anyhow::Result<Vec<Voce>> {
    let testo =
        std::fs::read_to_string(p).map_err(|e| anyhow::anyhow!("non riesco a leggere {}: {e}", p.display()))?;
    Ok(serde_json::from_str::<Elenco>(&testo)?.inquadrature)
}

impl Rullino {
    pub fn carica(o: &Opzioni) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&o.cartella)?;
        let mut tutte = leggi(&o.inquadrature)?;
        // inquadrature nuove della versione Rust, accanto a questo programma nella repository
        let nuove = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../strumenti/sg_prove/inquadrature.json");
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
            voci,
            cartella: o.cartella.clone(),
            misura: o.misura,
            attesa: o.attesa,
            attuale: 0,
            contati: 0,
            in_corso: false,
            inizio: std::time::Instant::now(),
        })
    }
}

#[derive(Resource)]
pub struct Pellicola(pub Handle<Image>);

pub fn prepara_pellicola(mut commands: Commands, mut immagini: ResMut<Assets<Image>>, r: Res<Rullino>) {
    let i = Image::new_target_texture(r.misura.x, r.misura.y, TextureFormat::Rgba8UnormSrgb, None);
    commands.insert_resource(Pellicola(immagini.add(i)));
}

/// Chiede la fotografia e la salva in PNG.
fn scatta(commands: &mut Commands, pellicola: &Pellicola, percorso: PathBuf) {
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
                rullino.attuale += 1;
                rullino.contati = 0;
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
    (mappe, acque, veicolo, case, arredo): (
        Res<MappeVive>,
        Res<sg_mondo::acque::Acque>,
        Res<crate::veicolo::VeicoloPronto>,
        Res<sg_mondo::case::Case>,
        Res<sg_mondo::arredo::ArredoVivo>,
    ),
    mut tmp: Query<(&mut Temporale, &mut Camera)>,
    mut detto: Local<f32>,
    (compila, scala): (Res<sg_grafica::comune::InCompilazione>, Res<crate::occhio::ScalaInterna>),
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
        amb.meteo = Meteo::da_chiave(&s.meteo).unwrap_or_default();
        // le scene con la neve della 0.18.0 sono in pianura: lì il meteo realistico era spento
        amb.realistico = !s.meteo.starts_with("neve");
        guida.attiva = false;
        let Some(q) = metti_su_strada(&mut guida, &mut suolo, &mag, s.x, s.z) else {
            error!("{}: nessuna strada vicina", s.id);
            r.attuale += 1;
            return;
        };
        let m = DVec3::from(q.posizione);
        let ang = guida.sim.veicolo().angolo;
        let c = &s.cam;
        if c.assoluto {
            inq.occhio = m + DVec3::new(c.dx, c.dy, c.dz);
            inq.guarda = m + DVec3::new(c.gx, c.gy, c.gz);
        } else {
            let a = ang + c.ang.to_radians();
            let avanti = DVec3::new(-ang.sin(), 0.0, -ang.cos());
            inq.occhio = m + DVec3::new(a.sin() * c.dist, c.alt, a.cos() * c.dist);
            inq.guarda = m + avanti * c.guarda_avanti + DVec3::Y * c.guarda_alt;
        }
        inq.fov = 65.0;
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
    let pronto = mondo.pronto() && mappe.pronte() && acque.pronte() && veicolo.0 && case.pronte() && arredo.pronto();
    if !pronto && r.contati < 20_000 {
        r.contati = 2;
        nuvole.subito = 2;
        let ora = r.inizio.elapsed().as_secs_f32();
        if ora - *detto > 5.0 {
            *detto = ora;
            println!("{:.0} s: {} pezzi in corso, {} da fare, mappe {}", ora, mondo.in_corso, mondo.mancanti, mappe.stato());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        return;
    }
    if std::env::var("SG_TEMPI").is_ok() {
        println!("fotogramma {} a {:.1} s", r.contati, r.inizio.elapsed().as_secs_f32());
    }
    for (mut t, _) in &mut tmp {
        if t.scala != scala.0 {
            t.scala = scala.0;
            t.taglio += 1;
        }
    }
    // i programmi della scheda video si compilano la prima volta che servono: finché mancano la foto sarebbe bucata
    if compila.quanti() > 0 && r.contati < 5000 {
        r.contati = r.contati.min(5);
        nuvole.subito = 2;
        for (mut t, _) in &mut tmp {
            t.taglio += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        return;
    }
    if r.contati > r.attesa {
        r.in_corso = true;
        let percorso = r.cartella.join(format!("{}.png", s.id));
        scatta(&mut commands, &p, percorso);
    }
}
