//! Fotografie dell'interfaccia da sola: menu, impostazioni, mappe, strumenti con dati finti. Il mondo 3D non si carica
//! (solo i dati delle mappe): si guarda ogni schermata in pochi secondi, a qualunque risoluzione.

use crate::percorsi;
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use sg_dati::impostazioni::Impostazioni;
use sg_fisica::{Gravita, IdVeicolo};
use sg_mondo::Magazzino;
use sg_ui::mappa::grande::{Carte, StatoMappa};
use sg_ui::{
    Avanzamento, Avvisi, Caduta, Pagina, RigaEsito, Risultato, Scelte, Scheda, Schermo, Strumenti,
};
use std::path::PathBuf;

pub struct Opzioni {
    pub cartella: PathBuf,
    pub quali: Vec<String>,
    pub misura: UVec2,
    /// Immagine da mettere dietro (per esempio una fotografia del gioco).
    pub sfondo: Option<PathBuf>,
}

/// Tinta di prova dietro agli strumenti: le scritte si devono leggere su tutte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scena {
    Giorno,
    Neve,
    Notte,
}

struct Prova {
    nome: &'static str,
    pagina: Pagina,
    scena: Scena,
    prepara: fn(&mut Banco),
}

/// Quello che una prova può cambiare prima della fotografia.
struct Banco<'a> {
    s: &'a mut Strumenti,
    i: &'a mut Impostazioni,
    avvisi: &'a mut Avvisi,
    foto: &'a mut sg_ui::StatoFoto,
    carico: &'a mut Avanzamento,
    novita: &'a mut sg_ui::Aggiornamento,
    regioni: &'a mut sg_ui::Regioni,
    /// Gesti da fare sulla mappa quando è aperta.
    poi: Vec<Poi>,
}

#[derive(Clone, Debug)]
enum Poi {
    Cerca(&'static str),
    Vai([f64; 2], f64),
    /// Sceglie un punto sulla mappa del Ticino.
    Punto([f64; 2]),
    Livelli,
}

const PIAZZA_GRANDE: [f64; 2] = [804.0, -18.0];

fn niente(_: &mut Banco) {}

fn caduta(b: &mut Banco, motivo: &str, kmh: f64, gravita: Gravita) {
    b.s.caduta = Some(Caduta {
        motivo: motivo.into(),
        kmh,
        gravita,
    });
}

fn prove() -> Vec<Prova> {
    use Pagina as P;
    let p = |nome, pagina, prepara| Prova {
        nome,
        pagina,
        scena: Scena::Giorno,
        prepara,
    };
    let su = |nome, scena, prepara| Prova {
        nome,
        pagina: P::Guida,
        scena,
        prepara,
    };
    vec![
        su("hud", Scena::Giorno, niente),
        su("hud_neve", Scena::Neve, |b| {
            b.s.giri = 0.95;
            b.s.kmh = 187.0;
            b.s.marcia = "6".into();
            b.s.mappa_impennate = true;
            b.avvisi.di("Ore 12:30");
        }),
        su("hud_notte", Scena::Notte, |b| {
            b.s.notte = 1.0;
            b.i.schermata.mappa_ruota = false;
            b.i.schermata.mappa_zoom = 3;
        }),
        su("hud_essenziale", Scena::Neve, |b| {
            b.i.schermata.essenziale = true
        }),
        su("hud_senza_mappa", Scena::Giorno, |b| {
            b.i.schermata.nascondi_mappa = true
        }),
        su("caduta", Scena::Neve, |b| {
            caduta(b, "Hai perso aderenza in curva", 22.0, Gravita::Leggera)
        }),
        su("ferito", Scena::Giorno, |b| {
            caduta(b, "Derapata troppo veloce: highside", 54.0, Gravita::Ferito)
        }),
        su("morto", Scena::Giorno, |b| {
            caduta(b, "Sei finito contro un edificio", 97.0, Gravita::Morto)
        }),
        p("caricamento", P::Caricamento, niente),
        p("caricamento_errore", P::Caricamento, |b| {
            b.carico.errore = Some(
                "Mancano i dati del mondo. Scarica di nuovo il gioco e installalo da capo: le tue impostazioni restano.".into(),
            );
        }),
        p("aggiornamenti", P::Aggiornamenti, |b| {
            *b.novita = sg_ui::Aggiornamento::Nuova {
                versione: "0.20.0".into(),
                note: "Novità\nTreni sulla linea del Gottardo\nPiù paesi con il loro cartello"
                    .into(),
                megabyte: 412,
                a_mano: String::new(),
            };
        }),
        p("aggiornamenti_niente", P::Aggiornamenti, |b| {
            *b.novita = sg_ui::Aggiornamento::Niente(
                "Non ci sono ancora versioni pubblicate di questo gioco.".into(),
            );
        }),
        p("menu", P::Menu, niente),
        p("grafica", P::Impostazioni(Scheda::Grafica), niente),
        p("suono", P::Impostazioni(Scheda::Suono), niente),
        p("telecamera", P::Impostazioni(Scheda::Telecamera), niente),
        p("meteo", P::Impostazioni(Scheda::Meteo), |b| {
            b.i.partita.meteo = "neve_leggera".into()
        }),
        p("strumenti", P::Impostazioni(Scheda::Schermo), niente),
        p("tasti", P::Impostazioni(Scheda::Tasti), niente),
        p("scritte_grandi", P::Impostazioni(Scheda::Suono), |b| {
            b.i.schermata.scritte = 1.0
        }),
        p("comandi", P::Comandi, niente),
        p("attribuzioni", P::Attribuzioni, niente),
        p("garage", P::Garage, |b| {
            sg_ui::colori::scegli(b.i, "sm450", "carena", "azzurro");
        }),
        p("foto", P::Foto, |b| {
            b.foto.rifinita = 0.63;
            b.foto.al_centro = 4.23;
        }),
        p("foto_manuale", P::Foto, |b| {
            b.foto.rifinita = 1.0;
            b.i.foto.fuoco_da_solo = false;
            b.i.foto.focale = 85.0;
        }),
        su("hud_casco", Scena::Giorno, |b| b.s.casco = true),
        p("esito", P::Esito, niente),
        p("mappa", P::Mappa, niente),
        p("mappa_citta", P::Mappa, |b| {
            b.poi.push(Poi::Vai(PIAZZA_GRANDE, 1.6));
        }),
        p("mappa_vicina", P::Mappa, |b| {
            b.poi.push(Poi::Vai(PIAZZA_GRANDE, 4.0));
        }),
        p("mappa_cerca", P::Mappa, |b| {
            b.poi.push(Poi::Cerca("ver"));
        }),
        p("mappa_notte", P::Mappa, |b| {
            b.s.notte = 1.0;
            b.poi.push(Poi::Vai(PIAZZA_GRANDE, 0.7));
            b.poi.push(Poi::Livelli);
        }),
        p("mappa_lontana", P::Mappa, |b| {
            b.poi.push(Poi::Vai([2000.0, 2000.0], 0.06));
        }),
        p("cantone", P::Cantone, niente),
        p("cantone_scarica", P::Cantone, |b| {
            b.regioni
                .stati
                .insert("R_2712_1106".into(), sg_ui::StatoRegione::Scarico(43));
            b.poi.push(Poi::Punto([18_121.0, -2852.0]));
        }),
        p("cantone_vicino", P::Cantone, |b| {
            b.poi.push(Poi::Vai([10_000.0, 14_000.0], 0.05));
        }),
    ]
}

#[derive(Resource)]
struct Rullino {
    prove: Vec<Prova>,
    cartella: PathBuf,
    pellicola: Handle<Image>,
    quale: usize,
    fotogrammi: u32,
    poi: Vec<Poi>,
    in_corso: bool,
    sfondo: Option<Handle<Image>>,
    inizio: std::time::Instant,
}

#[derive(Component)]
struct Fondale;

fn tinta(s: Scena) -> Image {
    // cielo, monti e strada ridotti a tre fasce sfumate
    let [alto, mezzo, basso]: [[f32; 3]; 3] = match s {
        Scena::Giorno => [
            [112.0, 158.0, 214.0],
            [156.0, 176.0, 152.0],
            [104.0, 104.0, 104.0],
        ],
        Scena::Neve => [
            [222.0, 228.0, 236.0],
            [240.0, 243.0, 247.0],
            [250.0, 251.0, 253.0],
        ],
        Scena::Notte => [[6.0, 9.0, 18.0], [16.0, 20.0, 26.0], [34.0, 30.0, 24.0]],
    };
    let dati: Vec<u8> = (0..64)
        .flat_map(|i| {
            let t = i as f32 / 63.0;
            let (a, b, k) = if t < 0.5 {
                (alto, mezzo, t * 2.0)
            } else {
                (mezzo, basso, t * 2.0 - 1.0)
            };
            let c = [0, 1, 2].map(|n| (a[n] + (b[n] - a[n]) * k) as u8);
            [c[0], c[1], c[2], 255]
        })
        .collect();
    Image::new(
        Extent3d {
            width: 1,
            height: 64,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        dati,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

fn prepara(mut commands: Commands, r: Res<Rullino>) {
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        RenderTarget::Image(r.pellicola.clone().into()),
    ));
    commands.spawn((
        Fondale,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode {
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        GlobalZIndex(-10),
    ));
}

fn parti_finte() -> sg_ui::Tingibili {
    sg_ui::Tingibili(
        ["carena", "telaio", "grafica", "sella", "cerchi", "forcella"]
            .map(String::from)
            .to_vec(),
    )
}

fn normali() -> Strumenti {
    Strumenti {
        kmh: 64.0,
        marcia: "3".into(),
        giri: 0.58,
        su_strada: true,
        strada: "Via della Stazione".into(),
        posizione: [PIAZZA_GRANDE[0], 205.0, PIAZZA_GRANDE[1]],
        angolo: -1.1,
        veicolo: Some(IdVeicolo::Sm450),
        ora: 14.5,
        ..default()
    }
}

fn gira(
    mut commands: Commands,
    mut r: ResMut<Rullino>,
    mut immagini: ResMut<Assets<Image>>,
    mut fondali: Query<&mut ImageNode, With<Fondale>>,
    (mut s, mut scelte, mut schermo, mut mappa, mut avvisi, mut foto): (
        ResMut<Strumenti>,
        ResMut<Scelte>,
        ResMut<Schermo>,
        ResMut<StatoMappa>,
        ResMut<Avvisi>,
        ResMut<sg_ui::StatoFoto>,
    ),
    (mut a, mut novita, mut regioni): (
        ResMut<Avanzamento>,
        ResMut<sg_ui::Aggiornamento>,
        ResMut<sg_ui::Regioni>,
    ),
    carte: Res<Carte>,
    mut esci: MessageWriter<AppExit>,
) {
    if r.in_corso {
        return;
    }
    // la prima volta si aspettano i dati delle mappe
    if !carte.pronte() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        return;
    }
    let Some(p) = r.prove.get(r.quale) else {
        esci.write(AppExit::Success);
        return;
    };
    let (nome, pagina, scena, prepara) = (p.nome, p.pagina, p.scena, p.prepara);
    if r.fotogrammi == 0 {
        *s = normali();
        *foto = default();
        scelte.0 = Impostazioni::default();
        schermo.apri(Pagina::Guida);
        *a = Avanzamento {
            parte: 0.63,
            testo: "Costruisco strade, case e monti".into(),
            finito: false,
            secondi: 12.0,
            errore: None,
        };
        let mut b = Banco {
            s: &mut s,
            i: &mut scelte.0,
            avvisi: &mut avvisi,
            foto: &mut foto,
            carico: &mut a,
            novita: &mut novita,
            regioni: &mut regioni,
            poi: Vec::new(),
        };
        prepara(&mut b);
        r.poi = b.poi;
        let i = match &r.sfondo {
            Some(i) if scena == Scena::Giorno => i.clone(),
            _ => immagini.add(tinta(scena)),
        };
        for mut f in &mut fondali {
            f.image = i.clone();
        }
    }
    r.fotogrammi += 1;
    let n = r.fotogrammi;
    if n == 2 {
        schermo.apri(pagina);
    }
    // i gesti sulla mappa quando la pagina c'è già
    if n == 8 {
        for g in std::mem::take(&mut r.poi) {
            match g {
                Poi::Cerca(t) => mappa.prova_cerca(t),
                Poi::Vai(c, scala) => mappa.prova_vai(c, scala),
                Poi::Punto(c) => {
                    if let Some(k) = &carte.cantone {
                        use sg_ui::mappa::grande::Carta;
                        mappa.scelto = Some((c, k.punto(c[0], c[1], "")));
                        mappa.prova_cerca("");
                    }
                }
                Poi::Livelli => mappa.prova_livelli(),
            }
        }
    }
    let in_mappa = matches!(pagina, Pagina::Mappa | Pagina::Cantone);
    let attesa = if pagina == Pagina::Guida { 40 } else { 30 };
    if n < attesa || (in_mappa && !mappa.ferma() && n < 4000) {
        if in_mappa {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return;
    }
    r.in_corso = true;
    let file = r.cartella.join(format!("{nome}.png"));
    commands
        .spawn(Screenshot::image(r.pellicola.clone()))
        .observe(
            move |foto: On<ScreenshotCaptured>, mut r: ResMut<Rullino>| {
                match foto.image.clone().try_into_dynamic() {
                    Ok(i) => {
                        if let Err(e) = i.to_rgb8().save(&file) {
                            error!("non riesco a salvare {}: {e}", file.display());
                        }
                    }
                    Err(e) => error!("fotografia non leggibile: {e}"),
                }
                println!(
                    "{} fatta a {:.1} s",
                    file.display(),
                    r.inizio.elapsed().as_secs_f32()
                );
                r.in_corso = false;
                r.quale += 1;
                r.fotogrammi = 0;
            },
        );
}

/// Quello che il gioco farebbe, ridotto a pochi numeri: la velocità segue il gas, la partenza sposta il punto.
fn gioco_finto(
    tempo: Res<Time<Real>>,
    tasti: Res<ButtonInput<KeyCode>>,
    t: Res<sg_ui::Tastiera>,
    pausa: Res<sg_ui::Pausa>,
    mut richieste: MessageReader<sg_ui::Richiesta>,
    mut s: ResMut<Strumenti>,
    mut esci: MessageWriter<AppExit>,
) {
    for r in richieste.read() {
        info!("{r:?}");
        match r {
            sg_ui::Richiesta::Parti { x, z } => s.posizione = [*x, 200.0, *z],
            sg_ui::Richiesta::CambiaVeicolo(id) => s.veicolo = Some(*id),
            sg_ui::Richiesta::Esci => {
                esci.write(AppExit::Success);
            }
            _ => {}
        }
    }
    if pausa.0 {
        return;
    }
    let dt = tempo.delta_secs().min(0.1);
    let gas = if t.premuto(&tasti, sg_ui::Azione::Gas) {
        1.0
    } else {
        -0.5
    };
    s.kmh = (s.kmh + gas * dt * 25.0).clamp(0.0, 180.0);
    s.giri = (s.kmh / 180.0).min(1.0);
    let v = f64::from(s.kmh / 3.6 * dt);
    let (sin, cos) = s.angolo.sin_cos();
    s.posizione[0] -= sin * v;
    s.posizione[2] -= cos * v;
}

/// L'interfaccia vera in una finestra, senza il mondo 3D: per provare mouse e tasti in fretta.
pub fn a_mano() {
    let mut app = App::new();
    app.add_plugins(crate::app::base(Some(Window {
        title: "Swissgass: prova dell'interfaccia".into(),
        ..default()
    })));
    let (magazzino, _) = Magazzino::apri_da(&percorsi::cartelle_dati());
    // qui non c'è il mondo che carica da sé
    magazzino.prepara(804.0, -18.0);
    app.insert_resource(magazzino)
        .insert_resource(sg_ui::mappa::CartellaRisorse(percorsi::risorse()))
        .add_plugins(sg_ui::InterfacciaPlugin)
        .insert_resource(normali())
        .insert_resource(parti_finte())
        .add_systems(Startup, |mut c: Commands| {
            c.spawn((Camera2d, IsDefaultUiCamera));
        })
        .add_systems(
            Update,
            gioco_finto
                .after(sg_ui::Interfaccia::Comandi)
                .before(sg_ui::Interfaccia::Disegno),
        )
        .run();
}

pub fn fotografa(o: Opzioni) -> anyhow::Result<()> {
    std::fs::create_dir_all(&o.cartella)?;
    let mut scelte = prove();
    if !o.quali.is_empty() {
        if let Some(q) = o
            .quali
            .iter()
            .find(|q| !scelte.iter().any(|p| p.nome == **q))
        {
            anyhow::bail!("schermata sconosciuta: {q}");
        }
        scelte.retain(|p| o.quali.iter().any(|q| q == p.nome));
    }
    let mut app = App::new();
    app.add_plugins(crate::app::base(None))
        .add_plugins(ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(33),
        ));
    let (magazzino, errori) = Magazzino::apri_da(&percorsi::cartelle_dati());
    for e in &errori {
        error!("{e}");
    }
    let sfondo = o.sfondo.map(|f| -> anyhow::Result<Image> {
        let dati = std::fs::read(&f).map_err(|e| anyhow::anyhow!("{}: {e}", f.display()))?;
        let tipo = f
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_string();
        Ok(Image::from_buffer(
            &dati,
            ImageType::Extension(&tipo),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            default(),
        )?)
    });
    let mut immagini = app.world_mut().resource_mut::<Assets<Image>>();
    let pellicola = immagini.add(Image::new_target_texture(
        o.misura.x,
        o.misura.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let sfondo = sfondo.transpose()?.map(|i| immagini.add(i));
    // qui non c'è il mondo che carica da sé
    magazzino.prepara(804.0, -18.0);
    app.insert_resource(magazzino)
        .insert_resource(sg_ui::mappa::CartellaRisorse(percorsi::risorse()))
        .insert_resource(sg_ui::tocco::PuntatoreFinto(true))
        .insert_resource(parti_finte())
        .insert_resource(Risultato {
            testo: String::new(),
            file: "/home/io/.config/Swissgass/benchmark_percorso_1766930000.txt".into(),
            righe: [
                ("Giro di Locarno, giorno", 41.2f32, 24.3f32, 36.0f32, 2usize),
                ("Giro di Locarno, notte con pioggia", 34.8, 28.7, 44.1, 5),
            ]
            .map(|(n, fps, media_ms, p99_ms, blocchi)| RigaEsito {
                nome: n.into(),
                fps,
                media_ms,
                p99_ms,
                blocchi,
            })
            .to_vec(),
        })
        .add_plugins(sg_ui::InterfacciaPlugin)
        .insert_resource(Rullino {
            prove: scelte,
            cartella: o.cartella,
            pellicola,
            quale: 0,
            fotogrammi: 0,
            poi: Vec::new(),
            in_corso: false,
            sfondo,
            inizio: std::time::Instant::now(),
        })
        .add_systems(Startup, prepara)
        .add_systems(First, gira)
        .run();
    Ok(())
}

#[cfg(test)]
mod prove {
    //! L'interfaccia vera, senza finestra e senza scheda video, usata solo con un gamepad finto.

    use super::*;
    use bevy::input::gamepad::{GamepadButton as B, RawGamepadButtonChangedEvent, RawGamepadEvent};
    use bevy::render::RenderPlugin;
    use bevy::render::settings::{RenderCreation, WgpuSettings};
    use sg_ui::tocco::Fuoco;
    use sg_ui::{Richiesta, Suonino};

    #[derive(Resource, Default)]
    struct Sentite(Vec<Richiesta>, Vec<Suonino>);

    struct Prova {
        app: App,
        pad: Entity,
    }

    impl Prova {
        fn nuova() -> Self {
            Self::con(|_| {})
        }
        fn con(prepara: impl FnOnce(&mut App)) -> Self {
            Self::grande(UVec2::new(1920, 1080), prepara)
        }
        fn grande(misura: UVec2, prepara: impl FnOnce(&mut App)) -> Self {
            let mut app = App::new();
            app.add_plugins(crate::app::base(None).set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    backends: None,
                    ..default()
                })),
                ..default()
            }))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(33),
            ))
            .insert_resource(sg_ui::tocco::PuntatoreFinto(true))
            .insert_resource(parti_finte())
            .insert_resource(normali())
            .init_resource::<Sentite>()
            .add_plugins(sg_ui::InterfacciaPlugin)
            .add_systems(
                Last,
                |mut r: MessageReader<Richiesta>,
                 mut s: MessageReader<Suonino>,
                 mut v: ResMut<Sentite>| {
                    v.0.extend(r.read().cloned());
                    v.1.extend(s.read().copied());
                },
            );
            let i = app
                .world_mut()
                .resource_mut::<Assets<Image>>()
                .add(Image::new_target_texture(
                    misura.x,
                    misura.y,
                    TextureFormat::Rgba8UnormSrgb,
                    None,
                ));
            app.world_mut()
                .spawn((Camera2d, IsDefaultUiCamera, RenderTarget::Image(i.into())));
            let pad = app.world_mut().spawn(Gamepad::default()).id();
            prepara(&mut app);
            app.finish();
            app.cleanup();
            let mut p = Self { app, pad };
            p.gira(4);
            p
        }
        fn gira(&mut self, n: usize) {
            for _ in 0..n {
                self.app.update();
            }
        }
        fn preme(&mut self, b: B) {
            for valore in [1.0, 0.0] {
                self.app.world_mut().write_message(RawGamepadEvent::Button(
                    RawGamepadButtonChangedEvent::new(self.pad, b, valore),
                ));
                self.gira(2);
            }
        }
        fn pagina(&self) -> Pagina {
            self.app.world().resource::<Schermo>().pagina()
        }
        fn scelte(&self) -> &Impostazioni {
            &self.app.world().resource::<Scelte>().0
        }
        fn fuoco_su(&self, si: impl Fn(&sg_ui::elementi::Comando) -> bool) -> bool {
            let w = self.app.world();
            let chi = w.resource::<Fuoco>().chi;
            chi.and_then(|e| w.get::<sg_ui::elementi::Comando>(e))
                .is_some_and(si)
        }
        /// Scende nel menu finché il fuoco sta sul comando voluto e lo preme.
        fn scegli(&mut self, c: &sg_ui::elementi::Comando) {
            self.scendi(c);
            self.preme(B::South);
        }
        fn scendi(&mut self, c: &sg_ui::elementi::Comando) {
            for _ in 0..40 {
                let w = self.app.world();
                let chi = w.resource::<Fuoco>().chi;
                if chi.and_then(|e| w.get::<sg_ui::elementi::Comando>(e)) == Some(c) {
                    return;
                }
                self.preme(B::DPadDown);
            }
            panic!("con il gamepad non si arriva a {c:?}");
        }
    }

    #[test]
    fn tutte_le_pagine_con_il_gamepad() {
        use sg_ui::elementi::Comando as C;
        let mut p = Prova::nuova();
        for pagina in [
            Pagina::Mappa,
            Pagina::Cantone,
            Pagina::Garage,
            Pagina::Impostazioni(Scheda::Grafica),
            Pagina::Foto,
            Pagina::Comandi,
            Pagina::Attribuzioni,
            Pagina::Aggiornamenti,
        ] {
            p.preme(B::Start);
            assert_eq!(p.pagina(), Pagina::Menu);
            p.scegli(&C::Apri(pagina));
            assert_eq!(p.pagina(), pagina);
            p.preme(B::East);
            assert_eq!(p.pagina(), Pagina::Menu, "B torna indietro da {pagina:?}");
            p.preme(B::Start);
            assert_eq!(p.pagina(), Pagina::Guida);
        }
        let s = p.app.world().resource::<Sentite>();
        assert!(
            s.1.contains(&Suonino::Passa)
                && s.1.contains(&Suonino::Conferma)
                && s.1.contains(&Suonino::Indietro)
        );
    }

    #[test]
    fn impostazioni_con_il_gamepad() {
        use sg_ui::elementi::Comando as C;
        use sg_ui::voci::Voce;
        let mut p = Prova::nuova();
        p.preme(B::Start);
        p.scegli(&C::Apri(Pagina::Impostazioni(Scheda::Grafica)));
        // un effetto si spegne, il dorsale cambia scheda, la croce muove un cursore
        let e = Voce::Effetto(sg_dati::impostazioni::Effetto::Nuvole);
        // gli effetti stanno su due colonne: Nuvole è a destra di Riflessi
        p.scendi(&C::Cambia(Voce::Effetto(
            sg_dati::impostazioni::Effetto::Riflessi,
        )));
        p.preme(B::DPadRight);
        assert!(p.fuoco_su(|c| *c == C::Cambia(e)));
        p.preme(B::South);
        assert!(
            !p.scelte()
                .grafica
                .acceso(sg_dati::impostazioni::Effetto::Nuvole)
        );
        p.preme(B::RightTrigger);
        assert_eq!(p.pagina(), Pagina::Impostazioni(Scheda::Suono));
        for _ in 0..30 {
            let w = p.app.world();
            let chi = w.resource::<Fuoco>().chi;
            if chi
                .and_then(|e| w.get::<sg_ui::elementi::Cursore>(e))
                .is_some_and(|c| c.0 == Voce::Generale)
            {
                break;
            }
            p.preme(B::DPadDown);
        }
        p.preme(B::DPadLeft);
        assert!(
            (p.scelte().suono.generale - 0.75).abs() < 1e-4,
            "{}",
            p.scelte().suono.generale
        );
    }

    #[test]
    fn garage_con_il_gamepad() {
        use sg_ui::elementi::Comando as C;
        let mut p = Prova::nuova();
        p.preme(B::Start);
        p.scegli(&C::Apri(Pagina::Garage));
        p.scegli(&C::Veicolo(IdVeicolo::Naked890));
        assert_eq!(p.scelte().partita.veicolo, "naked890");
        assert!(
            p.app
                .world()
                .resource::<Sentite>()
                .0
                .contains(&Richiesta::CambiaVeicolo(IdVeicolo::Naked890))
        );
        // dall'elenco si passa alla scheda dei colori e si sceglie una tinta
        p.preme(B::DPadRight);
        for _ in 0..12 {
            let w = p.app.world();
            let chi = w.resource::<Fuoco>().chi;
            if chi
                .and_then(|e| w.get::<C>(e))
                .is_some_and(|c| matches!(c, C::Tinta("nero")))
            {
                p.preme(B::South);
                break;
            }
            // giù fino ai dischi, poi di lato
            let ai_dischi = p.fuoco_su(|c| matches!(c, C::Tinta(_)));
            p.preme(if ai_dischi { B::DPadRight } else { B::DPadDown });
        }
        assert_eq!(p.scelte().garage.len(), 1, "{:?}", p.scelte().garage);
    }

    /// Un sito di dati finto su questo computer: il manifesto e una regione, intera o rovinata per strada.
    fn sito_finto(manifesto: String, dati: Vec<u8>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let righe: Vec<String> = BufReader::new(c.try_clone().unwrap())
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|r| !r.is_empty())
                    .collect();
                let corpo = if righe[0].contains("manifesto.json") {
                    manifesto.as_bytes()
                } else {
                    &dati
                };
                let n = corpo.len();
                let _ = write!(
                    c,
                    "HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n"
                );
                let _ = c.write_all(corpo);
            }
        });
        base
    }

    /// La mappa del Ticino aperta su Bellinzona, che non è su questo computer.
    fn a_bellinzona(nome: &str, sito: Option<bool>, liberi: u64) -> (Prova, std::path::PathBuf) {
        use sg_dati::scarico::{Manifesto, Opzioni};
        let c = std::env::temp_dir().join(format!("sg_gioco_{nome}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(c.join("su")).unwrap();
        let f = c.join("R_2712_1106.sgr");
        let t = (
            sg_dati::coord::IdTassello::new(0, 0),
            true,
            Default::default(),
        );
        sg_dati::pacchetto::scrivi(&f, &Default::default(), &[t]).unwrap();
        let mut dati = std::fs::read(&f).unwrap();
        let m = Manifesto {
            file: vec![Manifesto::voce_di(&f).unwrap()],
        };
        let sito = match sito {
            // nessuno risponde a questo indirizzo
            None => "http://127.0.0.1:1".into(),
            Some(buono) => {
                if !buono {
                    let n = dati.len() / 2;
                    dati[n] ^= 0x55;
                }
                sito_finto(serde_json::to_string(&m).unwrap(), dati)
            }
        };
        let fonte = crate::regioni::Fonte {
            sito,
            cartella: c.join("giu"),
            opzioni: Opzioni {
                attesa: std::time::Duration::from_millis(1),
                tentativi: 2,
                liberi: if liberi == 0 {
                    |_| Some(0)
                } else {
                    |_| Some(u64::MAX)
                },
                ..Default::default()
            },
        };
        let mut p = Prova::con(|app| {
            app.insert_resource(Magazzino::apri(&c.join("su")).0)
                .insert_resource(sg_ui::mappa::CartellaRisorse(percorsi::risorse()))
                .insert_resource(fonte)
                .add_plugins(crate::regioni::RegioniPlugin);
        });
        p.aspetta("le mappe", |p| {
            p.app.world().resource::<Carte>().cantone.is_some()
        });
        p.app
            .world_mut()
            .resource_mut::<Schermo>()
            .apri(Pagina::Cantone);
        p.gira(3);
        let punto = {
            use sg_ui::mappa::grande::Carta;
            let k = p.app.world().resource::<Carte>().cantone.clone().unwrap();
            k.punto(18_121.0, -2852.0, "")
        };
        let mut s = p.app.world_mut().resource_mut::<StatoMappa>();
        s.scelto = Some(([18_121.0, -2852.0], punto));
        s.prova_cerca("");
        (p, c)
    }

    impl Prova {
        fn aspetta(&mut self, cosa: &str, si: impl Fn(&Self) -> bool) {
            for _ in 0..3000 {
                self.gira(1);
                if si(self) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("aspettato troppo: {cosa}");
        }
        fn si_legge(&mut self, t: &str) -> bool {
            let mut q = self.app.world_mut().query::<&Text>();
            q.iter(self.app.world()).any(|x| x.0.contains(t))
        }
        fn aspetta_scritta(&mut self, t: &str) {
            for _ in 0..3000 {
                self.gira(1);
                if self.si_legge(t) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("non si legge «{t}»");
        }
        /// Il gioco va avanti: si torna a guidare e il menu si apre ancora.
        fn continua(&mut self) {
            self.preme(B::Start);
            assert_eq!(self.pagina(), Pagina::Guida);
            self.preme(B::Start);
            assert_eq!(self.pagina(), Pagina::Menu);
        }
        fn scarica_regione(&mut self) {
            self.aspetta_scritta("si può scaricare");
            self.app
                .world_mut()
                .write_message(Richiesta::ScaricaRegione("R_2712_1106".into()));
        }
    }

    /// Ogni scritta che si vede: testo, rettangolo, e se sta in un elenco che scorre (lì sotto può uscire).
    fn scritte(w: &mut World) -> Vec<(String, Rect, Option<Rect>)> {
        let mut q = w.query::<(
            Entity,
            &Text,
            &ComputedNode,
            &bevy::ui::UiGlobalTransform,
            &InheritedVisibility,
        )>();
        let mut v = Vec::new();
        for (e, t, n, g, vis) in q.iter(w) {
            if !vis.get() || t.0.trim().is_empty() || n.size().min_element() < 1.0 {
                continue;
            }
            let r = Rect::from_center_size(g.translation, n.size());
            let mut taglio = None;
            let mut su = e;
            while let Some(p) = w.get::<ChildOf>(su) {
                su = p.parent();
                if let (Some(nodo), Some(n), Some(g)) = (
                    w.get::<Node>(su),
                    w.get::<ComputedNode>(su),
                    w.get::<bevy::ui::UiGlobalTransform>(su),
                ) && (nodo.overflow.x != OverflowAxis::Visible
                    || nodo.overflow.y != OverflowAxis::Visible)
                {
                    taglio = Some(Rect::from_center_size(g.translation, n.size()));
                    break;
                }
            }
            v.push((t.0.clone(), r, taglio));
        }
        v
    }

    /// Scritte fuori dallo schermo, tagliate di lato o una sopra l'altra.
    fn difetti(w: &mut World, misura: UVec2) -> Vec<String> {
        let schermo = Rect::from_corners(Vec2::ZERO, misura.as_vec2()).inflate(1.0);
        let v = scritte(w);
        let mut d = Vec::new();
        let mut dentro = Vec::new();
        for (t, r, taglio) in &v {
            let limite = match taglio {
                // in un elenco conta solo la larghezza; quello che è scorso via non si guarda
                Some(c) => {
                    if r.max.y > c.max.y + 1.0 || r.min.y < c.min.y - 1.0 {
                        continue;
                    }
                    c.inflate(1.0)
                }
                None => schermo,
            };
            if !limite.contains(r.min) || !limite.contains(r.max) {
                d.push(format!("«{t}» esce: {r:?} da {limite:?}"));
            }
            dentro.push((t, r));
        }
        for (k, (a, ra)) in dentro.iter().enumerate() {
            for (b, rb) in &dentro[k + 1..] {
                let i = ra.intersect(**rb);
                // «km/h» sta apposta nello spazio vuoto sotto le cifre della velocità
                let voluto = *b == "km/h" || *a == "km/h";
                if !voluto && i.width() > 3.0 && i.height() > 3.0 {
                    d.push(format!("«{a}» sopra «{b}»"));
                }
            }
        }
        d
    }

    #[test]
    fn nessuna_scritta_tagliata_o_sovrapposta() {
        let mut tutti = Vec::new();
        for (x, y) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            for scritte_grandi in [0.0, 1.0] {
                let misura = UVec2::new(x, y);
                let mut p = Prova::grande(misura, |app| {
                    app.insert_resource(Risultato {
                        testo: String::new(),
                        file: "/home/chi_gioca/.config/Swissgass/benchmark_percorso_1767000000.txt"
                            .into(),
                        righe: (0..9)
                            .map(|n| sg_ui::RigaEsito {
                                nome: format!("Locarno sotto la pioggia di notte {n}"),
                                fps: 112.4,
                                media_ms: 8.9,
                                p99_ms: 21.4,
                                blocchi: 3,
                            })
                            .collect(),
                    });
                });
                p.app
                    .world_mut()
                    .resource_mut::<Scelte>()
                    .0
                    .schermata
                    .scritte = scritte_grandi;
                let mut pagine = vec![
                    Pagina::Guida,
                    Pagina::Caricamento,
                    Pagina::Menu,
                    Pagina::Garage,
                    Pagina::Foto,
                    Pagina::Comandi,
                    Pagina::Attribuzioni,
                    Pagina::Aggiornamenti,
                    Pagina::Esito,
                    Pagina::Mappa,
                    Pagina::Cantone,
                ];
                pagine.extend(Scheda::TUTTE.map(Pagina::Impostazioni));
                for pagina in pagine {
                    p.app.world_mut().resource_mut::<Schermo>().apri(pagina);
                    p.gira(12);
                    for d in difetti(p.app.world_mut(), misura) {
                        tutti.push(format!("{x}x{y} scritte +{scritte_grandi} {pagina:?}: {d}"));
                    }
                }
            }
        }
        assert!(
            tutti.is_empty(),
            "{} difetti:\n{}",
            tutti.len(),
            tutti.join("\n")
        );
    }

    /// Tutte le voci premibili di ogni pagina si raggiungono con le frecce o la croce del gamepad.
    #[test]
    fn ogni_voce_si_raggiunge() {
        use sg_ui::tocco::Premibile;
        let mut p = Prova::grande(UVec2::new(1280, 720), |_| {});
        let mut pagine = vec![
            Pagina::Menu,
            Pagina::Garage,
            Pagina::Foto,
            Pagina::Comandi,
            Pagina::Attribuzioni,
            Pagina::Aggiornamenti,
            Pagina::Esito,
            Pagina::Mappa,
            Pagina::Cantone,
        ];
        pagine.extend(Scheda::TUTTE.map(Pagina::Impostazioni));
        let mut mancano = Vec::new();
        for pagina in pagine {
            p.app.world_mut().resource_mut::<Schermo>().apri(pagina);
            p.gira(6);
            let voci: Vec<Entity> = {
                let w = p.app.world_mut();
                let mut q = w.query::<(Entity, &Premibile, &InheritedVisibility)>();
                q.iter(w)
                    .filter(|v| v.1.attivo && v.1.con_le_frecce && v.2.get())
                    .map(|v| v.0)
                    .collect()
            };
            // si visita tutto quello che si può raggiungere, una mossa alla volta
            let mut visti = std::collections::HashSet::new();
            p.preme(B::DPadDown);
            let mut da_fare: Vec<Entity> =
                p.app.world().resource::<Fuoco>().chi.into_iter().collect();
            while let Some(e) = da_fare.pop() {
                if !visti.insert(e) {
                    continue;
                }
                let cursore = p.app.world().get::<sg_ui::elementi::Cursore>(e).is_some();
                for b in [B::DPadDown, B::DPadUp, B::DPadLeft, B::DPadRight] {
                    if cursore && matches!(b, B::DPadLeft | B::DPadRight) {
                        continue;
                    }
                    {
                        let mut f = p.app.world_mut().resource_mut::<Fuoco>();
                        f.chi = Some(e);
                        f.tastiera = true;
                    }
                    p.gira(1);
                    p.preme(b);
                    da_fare.extend(p.app.world().resource::<Fuoco>().chi);
                }
            }
            for v in voci.iter().filter(|v| !visti.contains(*v)) {
                let c = p.app.world().get::<sg_ui::elementi::Comando>(*v);
                mancano.push(format!("{pagina:?}: {c:?}"));
            }
        }
        assert!(
            mancano.is_empty(),
            "non si raggiungono:\n{}",
            mancano.join("\n")
        );
    }

    #[test]
    fn senza_internet_lo_dice_e_continua() {
        let (mut p, c) = a_bellinzona("rete", None, 1);
        p.aspetta_scritta("Non riesco a collegarmi a internet");
        p.continua();
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn disco_pieno_lo_dice_e_continua() {
        let (mut p, c) = a_bellinzona("pieno", Some(true), 0);
        p.scarica_regione();
        p.aspetta_scritta("Sul disco non c'è abbastanza posto");
        assert!(p.si_legge("Riprova"));
        p.continua();
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn file_rovinato_lo_dice_e_continua() {
        let (mut p, c) = a_bellinzona("rovinato", Some(false), 1);
        p.scarica_regione();
        p.aspetta_scritta("è arrivato rovinato e l'ho buttato");
        assert!(p.app.world().resource::<Magazzino>().vuoto(), "non si usa");
        assert_eq!(
            std::fs::read_dir(c.join("giu")).unwrap().count(),
            0,
            "non resta"
        );
        p.continua();
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn una_regione_buona_arriva() {
        let (mut p, c) = a_bellinzona("buona", Some(true), 1);
        p.scarica_regione();
        p.aspetta("la regione", |p| {
            !p.app.world().resource::<Magazzino>().vuoto()
        });
        assert!(c.join("giu/R_2712_1106.sgr").is_file());
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn dati_installati_rovinati_all_avvio() {
        use sg_ui::elementi::Comando as C;
        let c = std::env::temp_dir().join(format!("sg_avvio_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let t = (
            sg_dati::coord::IdTassello::new(0, 0),
            true,
            Default::default(),
        );
        sg_dati::pacchetto::scrivi(&c.join("buona.sgr"), &Default::default(), &[t]).unwrap();
        let d = std::fs::read(c.join("buona.sgr")).unwrap();
        std::fs::write(c.join("rotta.sgr"), &d[..d.len() / 2]).unwrap();
        let (mag, errori) = Magazzino::apri(&c);
        let rotti = errori.iter().filter_map(|e| e.file()).collect();
        let mut p = Prova::con(|app| {
            app.insert_resource(mag)
                .insert_resource(crate::interfaccia::DatiRovinati(rotti))
                .insert_resource(crate::interfaccia::schermo_iniziale())
                .add_systems(Startup, crate::interfaccia::dati_rovinati);
        });
        assert_eq!(p.pagina(), Pagina::Caricamento);
        p.aspetta_scritta("rovinata o manca (rotta.sgr");
        // «Esci» e, accanto, «Vai avanti lo stesso»
        for b in [B::DPadDown, B::DPadRight] {
            p.preme(b);
        }
        assert!(p.fuoco_su(|c| *c == C::Continua));
        p.preme(B::South);
        assert_eq!(p.pagina(), Pagina::Guida, "si può andare avanti lo stesso");
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn foto_con_il_gamepad() {
        let mut p = Prova::nuova();
        p.app
            .world_mut()
            .resource_mut::<Schermo>()
            .apri(Pagina::Foto);
        p.gira(3);
        p.preme(B::North);
        assert!(
            p.app
                .world()
                .resource::<Sentite>()
                .0
                .contains(&Richiesta::Scatta)
        );
        p.preme(B::West);
        assert!(p.app.world().resource::<sg_ui::StatoFoto>().nascosto);
        p.preme(B::East);
        assert!(
            !p.app.world().resource::<sg_ui::StatoFoto>().nascosto,
            "uscendo il pannello torna"
        );
    }
}
