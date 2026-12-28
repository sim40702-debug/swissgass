//! Modalità foto: gioco fermo, telecamera libera, obiettivo vero e scatto. Quando non ci si muove i fotogrammi si sommano
//! con i campioni di Ultra a risoluzione piena; il pannello (`sg_ui::foto`) dice quando l'immagine è pronta.

use crate::guida::{Guida, SuoloVivo};
use crate::interfaccia::Ponte;
use crate::occhio::{Inquadratura, Vista};
use crate::qualita::{CieloSubito, QualitaFoto};
use bevy::camera::RenderTarget;
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PrimaryWindow, WindowRef};
use sg_dati::impostazioni::Partita;
use sg_fisica::Suolo;
use sg_grafica::ambiente::{Ambiente, Volta};
use sg_grafica::comune::InCompilazione;
use sg_grafica::fuoco::{Fuoco, campo, focale_di};
use sg_grafica::temporale::Temporale;
use sg_mondo::pezzi::Raggi;
use sg_mondo::spazio::Occhio;
use sg_mondo::{Magazzino, Mondo};
use sg_ui::foto::Scena;
use sg_ui::tocco::Puntatore;
use sg_ui::voci::FOCALI;
use sg_ui::{Avvisi, Pagina, Richiesta, Scelte, Schermo, StatoFoto};
use std::path::{Path, PathBuf};

/// Fotogrammi che si sommano. I disegni di puntini degli shader si ripetono ogni 64: con questo numero si chiudono.
pub const FOTOGRAMMI: u32 = 64;
/// Secondi di quiete prima di cominciare a rifinire.
const QUIETE: f32 = 0.25;
/// Secondi al massimo che si aspetta il mondo che arriva.
const PAZIENZA: f32 = 10.0;
/// Metri al secondo, e con Maiusc.
const PASSO: f64 = 3.5;
const VELOCE: f64 = 28.0;
/// Quanto ci si può allontanare dal veicolo e alzare dal suolo (m).
const LONTANO: f64 = 600.0;
const ALTO: f64 = 400.0;
/// Spazio libero attorno alla telecamera.
const ARIA: f64 = 0.28;

#[derive(Default)]
enum Scatto {
    #[default]
    Niente,
    /// Si aspetta che l'immagine sia rifinita.
    Attesa,
    /// L'interfaccia è nascosta da tanti fotogrammi.
    Pulita(u32),
    /// Si disegna a parte un'immagine grande il doppio.
    Doppia {
        immagine: Handle<Image>,
        schermo: Entity,
    },
    /// La scheda video sta restituendo i punti.
    Arriva,
}

/// Quello che, se cambia, fa ricominciare la rifinitura.
#[derive(Clone, PartialEq, Debug)]
struct Chiave {
    occhio: DVec3,
    guarda: DVec3,
    su: Vec3,
    fov: f32,
    cielo: (u32, i32),
    lente: (f32, f32),
}

#[derive(Resource, Default)]
struct Studio {
    dentro: bool,
    giro: f32,
    alza: f32,
    velocita: DVec3,
    /// Ora, meteo e luminosità di quando si è entrati: uscendo tornano.
    prima: Option<(Partita, f32)>,
    lavori: usize,
    chiave: Option<Chiave>,
    fermo: f32,
    quieti: u32,
    /// Secondi passati ad aspettare che il mondo finisca di arrivare.
    attesa: f32,
    contati: u32,
    scatto: Scatto,
    misura_attesa: f32,
}

/// Direzione da giro e alzata: giro 0 = nord, cresce verso ovest, come `Veicolo::angolo`.
pub fn direzione(giro: f32, alza: f32) -> DVec3 {
    let (sg, cg) = f64::from(giro).sin_cos();
    let (sa, ca) = f64::from(alza).sin_cos();
    DVec3::new(-sg * ca, sa, -cg * ca)
}

/// Il contrario di [`direzione`].
pub fn angoli(d: DVec3) -> (f32, f32) {
    let d = d.normalize_or(DVec3::NEG_Z);
    (
        (-d.x).atan2(-d.z) as f32,
        d.y.clamp(-1.0, 1.0).asin() as f32,
    )
}

/// Sposta la telecamera senza entrare sotto terra né nelle case: contro un muro si scivola di lato.
pub fn muovi_libera(
    da: DVec3,
    passo: DVec3,
    suola: impl Fn(DVec3) -> f64,
    casa: impl Fn(DVec3) -> bool,
) -> DVec3 {
    let occupato = |p: DVec3| {
        [
            DVec3::ZERO,
            DVec3::X,
            DVec3::NEG_X,
            DVec3::Z,
            DVec3::NEG_Z,
            DVec3::NEG_Y,
        ]
        .iter()
        .any(|d| casa(p + *d * ARIA))
    };
    // a pezzi corti: anche veloci non si salta un muro
    let pezzi = (passo.length() / 0.4).ceil().max(1.0);
    let un_passo = passo / pezzi;
    let mut p = da;
    for _ in 0..pezzi as usize {
        // se si parte già dentro (una casa costruita attorno) si lascia uscire
        let chiuso = !occupato(p);
        let mut mosso = false;
        for v in [
            un_passo,
            DVec3::new(un_passo.x, un_passo.y, 0.0),
            DVec3::new(0.0, un_passo.y, un_passo.z),
            DVec3::new(0.0, un_passo.y, 0.0),
        ] {
            let mut q = p + v;
            q.y = q.y.max(suola(q) + ARIA);
            if !chiuso || !occupato(q) {
                p = q;
                mosso = true;
                break;
            }
        }
        if !mosso {
            break;
        }
    }
    p
}

/// Distanza (m) di ciò che si vede al centro: suolo, case, veicolo. Serve solo a scriverla: il fuoco lo misura lo shader.
fn al_centro(o: DVec3, d: DVec3, suolo: &SuoloVivo, guida: &Guida) -> f64 {
    let auto = guida.sim.veicolo().scheda.auto();
    let posa = guida.sim.posa();
    let q = posa.quaternione();
    let giro = bevy::math::DQuat::from_xyzw(q[0], q[1], q[2], q[3]).inverse();
    let mezzo = if auto {
        DVec3::new(0.95, 0.68, 2.2)
    } else {
        DVec3::new(0.38, 0.88, 1.05)
    };
    let sopra = DVec3::Y * mezzo.y;
    let (o2, d2) = (giro * (o - guida.posizione()) - sopra, giro * d);
    // raggio contro scatola
    let (mut a, mut b) = (0.0f64, f64::MAX);
    for i in 0..3 {
        let (x, y) = ((-mezzo[i] - o2[i]) / d2[i], (mezzo[i] - o2[i]) / d2[i]);
        a = a.max(x.min(y));
        b = b.min(x.max(y));
    }
    let veicolo = if a < b && a > 0.0 { a + 0.1 } else { f64::MAX };
    let mut t = 0.3;
    while t < 400.0 && t < veicolo {
        let p = o + d * t;
        if p.y < suolo.suolo.quota_suolo(p.x, p.z, p.y).y
            || suolo.suolo.dentro_edificio(p.x, p.z, p.y)
        {
            return t;
        }
        t += (t * 0.02).max(0.12);
    }
    veicolo.min(400.0)
}

/// Entra, esce, e muove la telecamera.
fn vola(
    (tempo, schermo, tasti, pad): (
        Res<Time<Real>>,
        Res<Schermo>,
        Res<ButtonInput<KeyCode>>,
        Query<&Gamepad>,
    ),
    (punta, scena, finestre): (
        Res<Puntatore>,
        Query<Entity, With<Scena>>,
        Query<&Window, With<PrimaryWindow>>,
    ),
    mag: Option<Res<Magazzino>>,
    (guida, vista): (Res<Guida>, Res<Vista>),
    mut suolo: ResMut<SuoloVivo>,
    mut raggi: ResMut<Raggi>,
    mut scelte: ResMut<Scelte>,
    mut inq: ResMut<Inquadratura>,
    (mut stato, mut subito): (ResMut<StatoFoto>, ResMut<CieloSubito>),
    mut s: ResMut<Studio>,
) {
    let s = &mut *s;
    let aperta = schermo.pagina() == Pagina::Foto;
    if aperta != s.dentro {
        s.dentro = aperta;
        if aperta {
            if *vista == Vista::Casco {
                // dagli occhi del pilota si esce: due passi dietro la moto
                let a = direzione(guida.sim.veicolo().angolo as f32, 0.0);
                inq.occhio = guida.posizione() - a * 3.6 + DVec3::Y * 1.5;
                inq.guarda = guida.posizione() + DVec3::Y * 0.9;
            }
            inq.segue = false;
            (s.giro, s.alza) = angoli(inq.guarda - inq.occhio);
            s.velocita = DVec3::ZERO;
            s.prima = Some((scelte.0.partita.clone(), scelte.0.grafica.luminosita));
            let f = &mut scelte.0.foto;
            f.focale = focale_di(inq.fov).clamp(FOCALI[0], FOCALI[1]);
            f.inclinazione = 0.0;
            // a gioco fermo le mappe di luce si cambiano di colpo, senza sfumare
            s.lavori = raggi.lavori;
            raggi.lavori = raggi.lavori.max(13);
        } else {
            raggi.lavori = s.lavori;
            if let Some((p, l)) = s.prima.take() {
                // ora e meteo scelti per la foto non restano nella partita
                subito.0 = scelte.0.partita != p;
                scelte.0.partita.ora = p.ora;
                scelte.0.partita.meteo = p.meteo;
                scelte.0.partita.ciclo = p.ciclo;
                scelte.0.grafica.luminosita = l;
            }
            inq.segue = true;
            inq.riparti = true;
            *stato = StatoFoto::default();
        }
    }
    if !aperta || !matches!(s.scatto, Scatto::Niente | Scatto::Attesa) {
        return;
    }
    let dt = tempo.delta_secs().min(0.1);
    let mut focale = scelte.0.foto.focale;

    // sguardo: trascinando, un punto dello schermo resta sotto il mouse
    let righe = finestre
        .iter()
        .next()
        .map_or(1080.0, |w| w.physical_height().max(1) as f32);
    let scena = scena.iter().next();
    if punta.giu && !punta.appena_giu && punta.preso.is_some() && punta.preso == scena {
        let k = inq.fov.to_radians() / righe;
        s.giro -= punta.mosso.x * k;
        s.alza -= punta.mosso.y * k;
    }
    if punta.rotella != 0.0 && punta.sopra == scena {
        focale *= (punta.rotella * 0.08).exp();
    }
    let premuto = |k: &[KeyCode]| {
        if tasti.any_pressed(k.iter().copied()) {
            1.0f64
        } else {
            0.0
        }
    };
    let mut v = DVec3::new(
        premuto(&[KeyCode::KeyD, KeyCode::ArrowRight])
            - premuto(&[KeyCode::KeyA, KeyCode::ArrowLeft]),
        premuto(&[KeyCode::KeyQ]) - premuto(&[KeyCode::KeyE]),
        premuto(&[KeyCode::KeyW, KeyCode::ArrowUp]) - premuto(&[KeyCode::KeyS, KeyCode::ArrowDown]),
    );
    let mut corre = tasti.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for g in &pad {
        let morta = |x: f32| if x.abs() < 0.14 { 0.0 } else { x };
        let (l, r) = (g.left_stick(), g.right_stick());
        let tira = |b| f64::from(g.get(b).unwrap_or(0.0));
        v.x += f64::from(morta(l.x));
        v.z += f64::from(morta(l.y));
        v.y += tira(GamepadButton::RightTrigger2) - tira(GamepadButton::LeftTrigger2);
        // con il teleobiettivo lo sguardo gira più piano
        let k = dt * inq.fov.to_radians() * 1.3;
        s.giro -= morta(r.x) * k;
        s.alza += morta(r.y) * k;
        let zoom = f32::from(u8::from(g.pressed(GamepadButton::RightTrigger)))
            - f32::from(u8::from(g.pressed(GamepadButton::LeftTrigger)));
        focale *= (zoom * dt * 1.1).exp();
        corre |= g.pressed(GamepadButton::LeftThumb);
    }
    s.alza = s.alza.clamp(-1.54, 1.54);
    let focale = focale.clamp(FOCALI[0], FOCALI[1]);
    if (focale - scelte.0.foto.focale).abs() > 1e-3 {
        scelte.0.foto.focale = focale;
    }

    let d = direzione(s.giro, s.alza);
    let destra = direzione(s.giro - std::f32::consts::FRAC_PI_2, 0.0);
    let voluta = (d * v.z + destra * v.x + DVec3::Y * v.y).clamp_length_max(1.0)
        * if corre { VELOCE } else { PASSO };
    s.velocita += (voluta - s.velocita) * (1.0 - (-f64::from(dt) * 10.0).exp());
    if voluta == DVec3::ZERO && s.velocita.length() < 0.02 {
        s.velocita = DVec3::ZERO;
    }
    if s.velocita != DVec3::ZERO {
        let o = inq.occhio;
        if let Some(m) = &mag
            && !suolo.suolo.pronto(o.x, o.z, 60.0)
        {
            suolo.prepara(m, o.x, o.z, 250.0);
        }
        let mut n = muovi_libera(
            o,
            s.velocita * f64::from(dt),
            |p| suolo.suolo.quota_suolo(p.x, p.z, p.y).y,
            |p| suolo.suolo.dentro_edificio(p.x, p.z, p.y),
        );
        let c = guida.posizione();
        let via = DVec3::new(n.x - c.x, 0.0, n.z - c.z);
        if via.length() > LONTANO {
            n = DVec3::new(o.x, n.y, o.z);
        }
        n.y = n.y.min(c.y + ALTO);
        inq.occhio = n;
    }
    let f = &scelte.0.foto;
    let nuovo_fov = campo(f.focale);
    let su = Quat::from_axis_angle(d.as_vec3(), f.inclinazione.to_radians()) * Vec3::Y;
    let guarda = inq.occhio + d;
    if inq.fov != nuovo_fov || inq.su != su || inq.guarda != guarda {
        inq.fov = nuovo_fov;
        inq.su = su;
        inq.guarda = guarda;
    }
    s.misura_attesa -= dt;
    if s.misura_attesa <= 0.0 {
        s.misura_attesa = 0.2;
        let m = al_centro(inq.occhio, d, &suolo, &guida) as f32;
        if (stato.al_centro - m).abs() > 0.005 {
            stato.al_centro = m;
        }
    }
}

/// Lente sulla telecamera e somma dei fotogrammi quando è tutto fermo.
fn rifinisci(
    tempo: Res<Time<Real>>,
    scelte: Res<Scelte>,
    inq: Res<Inquadratura>,
    (volta, amb): (Res<Volta>, Res<Ambiente>),
    (mondo, mappe, acque, case, compila): (
        Res<Mondo>,
        Res<sg_mondo::mappe::MappeVive>,
        Res<sg_mondo::acque::Acque>,
        Res<sg_mondo::case::Case>,
        Res<InCompilazione>,
    ),
    mut qualita: ResMut<QualitaFoto>,
    mut stato: ResMut<StatoFoto>,
    mut s: ResMut<Studio>,
    mut occhi: Query<(Entity, &mut Temporale, Option<&mut Fuoco>, &Projection), With<Occhio>>,
    mut commands: Commands,
) {
    let s = &mut *s;
    if !s.dentro {
        if qualita.0 {
            qualita.0 = false;
        }
        for (e, mut t, f, _) in &mut occhi {
            if t.fermo != 0 {
                t.fermo = 0;
            }
            if f.is_some() {
                commands.entity(e).remove::<Fuoco>();
            }
        }
        (s.chiave, s.contati, s.fermo) = (None, 0, 0.0);
        return;
    }
    let f = &scelte.0.foto;
    let distanza = if f.fuoco_da_solo { 0.0 } else { f.distanza };
    let k = Chiave {
        occhio: inq.occhio,
        guarda: inq.guarda,
        su: inq.su,
        fov: inq.fov,
        cielo: (volta.versione, (amb.ev * 200.0) as i32),
        lente: (f.apertura, distanza),
    };
    // il mondo sta ancora arrivando: sommare adesso lascerebbe fantasmi
    let quieto = volta.a_posto(&amb)
        && mondo.pronto()
        && mappe.pronte()
        && acque.pronte()
        && case.pronte()
        && compila.quanti() == 0;
    let dt = tempo.delta_secs().min(0.2);
    if s.chiave.as_ref() != Some(&k) || scelte.is_changed() {
        s.chiave = Some(k);
        s.fermo = 0.0;
        s.quieti = 0;
        s.contati = 0;
        s.attesa = 0.0;
    } else if quieto || s.attesa > PAZIENZA || s.contati > 0 {
        // quello che arriva a rifinitura cominciata è lontano: non vale la pena ricominciare
        s.fermo += dt;
        s.quieti += 1;
    } else {
        s.attesa += dt;
    }
    let fermo = s.fermo >= QUIETE && s.quieti > 4 || matches!(s.scatto, Scatto::Doppia { .. });
    if qualita.0 != fermo {
        qualita.0 = fermo;
    } else if fermo {
        s.contati = (s.contati + 1).min(FOTOGRAMMI);
    }
    for (e, mut t, fuoco, proiezione) in &mut occhi {
        if t.fermo != s.contati {
            t.fermo = s.contati;
        }
        let vicino = match proiezione {
            Projection::Perspective(p) => p.near,
            _ => 0.08,
        };
        let nuovo = Fuoco {
            focale: f.focale,
            apertura: f.apertura,
            distanza,
            campioni: if fermo { 200 } else { 20 },
            fermo,
            vicino,
        };
        match fuoco {
            Some(mut x) => {
                x.set_if_neq(nuovo);
            }
            None => {
                commands.entity(e).insert(nuovo);
            }
        }
    }
    let parte = s.contati as f32 / FOTOGRAMMI as f32;
    let scatto = match &s.scatto {
        Scatto::Niente => None,
        Scatto::Arriva => Some(1.0),
        _ => Some(parte),
    };
    if stato.rifinita != parte || stato.scatto != scatto {
        stato.rifinita = parte;
        stato.scatto = scatto;
    }
    if s.contati >= FOTOGRAMMI && matches!(s.scatto, Scatto::Niente) {
        // finita: ridisegnare a tutta velocità la stessa immagine scalda per niente
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

/// La cartella Immagini di chi gioca, con dentro la nostra.
pub fn cartella_foto() -> PathBuf {
    if let Some(c) = std::env::var_os("SG_FOTO") {
        return c.into();
    }
    let var = |v: &str| {
        std::env::var_os(v)
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
    };
    let casa = var(if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    });
    let mut prove = Vec::new();
    if cfg!(target_os = "windows") {
        // con OneDrive acceso Windows sposta lì la cartella Immagini
        if let Some(o) = var("OneDrive") {
            prove.extend(["Pictures", "Immagini", "Bilder", "Images"].map(|n| o.join(n)));
        }
    } else if let Some(c) = &casa {
        let dove = var("XDG_CONFIG_HOME").unwrap_or_else(|| c.join(".config"));
        prove.extend(
            std::fs::read_to_string(dove.join("user-dirs.dirs"))
                .ok()
                .and_then(|t| immagini_xdg(&t, c)),
        );
    }
    if let Some(c) = &casa {
        prove.extend(["Pictures", "Immagini", "Bilder", "Images"].map(|n| c.join(n)));
    }
    prove
        .into_iter()
        .find(|p| p.is_dir())
        .or(casa)
        .unwrap_or_else(sg_dati::impostazioni::cartella)
        .join("Swissgass")
}

/// `XDG_PICTURES_DIR="$HOME/Immagini"` → la cartella.
fn immagini_xdg(testo: &str, casa: &Path) -> Option<PathBuf> {
    let r = testo
        .lines()
        .find_map(|r| r.trim().strip_prefix("XDG_PICTURES_DIR="))?
        .trim_matches('"');
    Some(match r.strip_prefix("$HOME") {
        Some(p) => casa.join(p.trim_start_matches('/')),
        None => r.into(),
    })
}

/// Il primo nome libero: "Swissgass Locarno 001.png".
pub fn nome_libero(cartella: &Path, luogo: &str) -> PathBuf {
    let pulito: String = luogo
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\''))
        .collect();
    let luogo = if pulito.trim().is_empty() {
        "Ticino"
    } else {
        pulito.trim()
    };
    (1..)
        .map(|n| cartella.join(format!("Swissgass {luogo} {n:03}.png")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| cartella.join("Swissgass.png"))
}

/// Salvataggi finiti in secondo piano: il file, o perché non è riuscito.
#[derive(Resource, Default)]
struct Salvate(Vec<bevy::tasks::Task<Result<PathBuf, String>>>);

fn arrivata(
    foto: On<ScreenshotCaptured>,
    mut s: ResMut<Studio>,
    mut salvate: ResMut<Salvate>,
    luogo: Res<Luogo>,
) {
    s.scatto = Scatto::Niente;
    s.contati = s.contati.min(FOTOGRAMMI);
    let (immagine, luogo) = (foto.image.clone(), luogo.0.clone());
    salvate
        .0
        .push(bevy::tasks::AsyncComputeTaskPool::get().spawn(async move {
            let c = cartella_foto();
            std::fs::create_dir_all(&c).map_err(|e| format!("{}: {e}", c.display()))?;
            let f = nome_libero(&c, &luogo);
            let i = immagine.try_into_dynamic().map_err(|e| e.to_string())?;
            i.to_rgb8()
                .save(&f)
                .map_err(|e| format!("{}: {e}", f.display()))?;
            Ok(f)
        }));
}

/// Dove si sta fotografando, per il nome del file.
#[derive(Resource, Default)]
struct Luogo(String);

/// Misura dello scatto doppio: due volte la finestra, ma mai oltre quello che regge la scheda (8192 per lato, 24 milioni di
/// punti).
pub fn misura_doppia(m: UVec2) -> UVec2 {
    let v = m.as_vec2().max(Vec2::ONE);
    let k = 2f32
        .min(8192.0 / v.max_element())
        .min((24.0e6 / (v.x * v.y)).sqrt())
        .max(1.0);
    (v * k).as_uvec2()
}

fn scatta(
    mut commands: Commands,
    mut richieste: MessageReader<Richiesta>,
    scelte: Res<Scelte>,
    inq: Res<Inquadratura>,
    mag: Option<Res<Magazzino>>,
    finestre: Query<&Window, With<PrimaryWindow>>,
    mut immagini: ResMut<Assets<Image>>,
    occhi: Query<Entity, With<Occhio>>,
    mut stato: ResMut<StatoFoto>,
    mut luogo: ResMut<Luogo>,
    mut rimettere: ResMut<DaRimettere>,
    mut s: ResMut<Studio>,
) {
    let chiesto = richieste.read().any(|r| *r == Richiesta::Scatta);
    let s = &mut *s;
    let Ok(occhio) = occhi.single() else { return };
    if !s.dentro {
        if let Scatto::Doppia { schermo, .. } = &s.scatto {
            rimettere.0 = Some((occhio, *schermo, 0));
        }
        s.scatto = Scatto::Niente;
        return;
    }
    if chiesto && matches!(s.scatto, Scatto::Niente) {
        let p = inq.occhio;
        luogo.0 = mag
            .as_ref()
            .and_then(|m| m.regione_qui(p.x, p.z))
            .and_then(|r| sg_ui::hud::localita_qui(&r.regione.localita, p.x, p.z).map(String::from))
            .unwrap_or_default();
        let finestra = finestre.iter().next().map(Window::physical_size);
        match finestra {
            Some(m) if scelte.0.foto.doppia => {
                let m = misura_doppia(m);
                let i = immagini.add(Image::new_target_texture(
                    m.x,
                    m.y,
                    TextureFormat::Rgba8UnormSrgb,
                    None,
                ));
                // la scena va sull'immagine grande; sulla finestra resta solo l'interfaccia con l'avanzamento
                commands
                    .entity(occhio)
                    .remove::<IsDefaultUiCamera>()
                    .insert(RenderTarget::Image(i.clone().into()));
                let schermo = commands
                    .spawn((
                        Camera2d,
                        IsDefaultUiCamera,
                        Camera {
                            order: 1,
                            clear_color: ClearColorConfig::Custom(Color::BLACK),
                            ..default()
                        },
                    ))
                    .id();
                // intanto sotto il pannello si vede l'immagine che si forma
                commands.spawn((
                    Anteprima,
                    ImageNode::new(i.clone()),
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    GlobalZIndex(-100),
                ));
                s.contati = 0;
                s.scatto = Scatto::Doppia {
                    immagine: i,
                    schermo,
                };
            }
            _ => s.scatto = Scatto::Attesa,
        }
        return;
    }
    match &mut s.scatto {
        Scatto::Niente | Scatto::Arriva => {}
        Scatto::Attesa => {
            if s.contati >= FOTOGRAMMI {
                stato.pulita = true;
                s.scatto = Scatto::Pulita(0);
            }
        }
        Scatto::Pulita(n) => {
            *n += 1;
            // due fotogrammi: l'interfaccia deve essere sparita anche dalla finestra
            if *n >= 3 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(arrivata);
                s.scatto = Scatto::Arriva;
            }
        }
        Scatto::Doppia { immagine, schermo } => {
            if s.contati >= FOTOGRAMMI {
                commands
                    .spawn(Screenshot::image(immagine.clone()))
                    .observe(arrivata);
                let e = *schermo;
                s.scatto = Scatto::Arriva;
                s.contati = 0;
                // la fotografia si prende alla fine di questo fotogramma, il cambio di bersaglio vale dal prossimo
                rimettere.0 = Some((occhio, e, 2));
            }
        }
    }
}

/// L'immagine doppia che si forma, mostrata nella finestra.
#[derive(Component)]
struct Anteprima;

/// Telecamera da riportare sulla finestra tra qualche fotogramma.
#[derive(Resource, Default)]
struct DaRimettere(Option<(Entity, Entity, u8)>);

fn rimetti(
    mut r: ResMut<DaRimettere>,
    anteprime: Query<Entity, With<Anteprima>>,
    mut commands: Commands,
) {
    let Some((occhio, schermo, n)) = r.0 else {
        return;
    };
    if n > 0 {
        r.0 = Some((occhio, schermo, n - 1));
        return;
    }
    r.0 = None;
    commands.entity(schermo).despawn();
    for a in &anteprime {
        commands.entity(a).despawn();
    }
    commands
        .entity(occhio)
        .insert((RenderTarget::Window(WindowRef::Primary), IsDefaultUiCamera));
}

/// Il percorso come lo si legge volentieri: dalla cartella personale in giù.
fn breve(f: &Path) -> String {
    ["HOME", "USERPROFILE"]
        .iter()
        .filter_map(std::env::var_os)
        .find_map(|c| f.strip_prefix(c).ok().map(|p| p.display().to_string()))
        .unwrap_or_else(|| f.display().to_string())
}

/// Dice com'è andata e rimette il pannello.
fn conferma(
    mut salvate: ResMut<Salvate>,
    mut stato: ResMut<StatoFoto>,
    s: Res<Studio>,
    mut avvisi: ResMut<Avvisi>,
) {
    if stato.pulita && !matches!(s.scatto, Scatto::Pulita(_) | Scatto::Arriva) {
        stato.pulita = false;
    }
    salvate.0.retain_mut(|t| {
        let Some(r) = bevy::tasks::block_on(bevy::tasks::poll_once(t)) else {
            return true;
        };
        match r {
            Ok(f) => {
                info!("fotografia: {}", f.display());
                avvisi.di(format!("Salvata: {}", breve(&f)));
            }
            Err(e) => {
                error!("fotografia non salvata: {e}");
                avvisi.di(format!("Fotografia non salvata. {e}"));
            }
        }
        false
    });
}

pub struct FotoPlugin;

impl Plugin for FotoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Studio>()
            .init_resource::<Salvate>()
            .init_resource::<Luogo>()
            .init_resource::<DaRimettere>()
            .add_systems(
                Update,
                (rimetti, vola, scatta, rifinisci, conferma)
                    .chain()
                    .in_set(Ponte),
            );
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn angoli_andata_e_ritorno() {
        for (g, a) in [(0.0, 0.0), (1.2, 0.4), (-2.9, -1.1)] {
            let (g2, a2) = angoli(direzione(g, a));
            assert!((g - g2).abs() < 1e-5 && (a - a2).abs() < 1e-5);
        }
        // giro 0 guarda a nord (-z), girando verso ovest si va verso -x
        assert!(direzione(0.0, 0.0).distance(DVec3::NEG_Z) < 1e-9);
        assert!(direzione(0.5, 0.0).x < 0.0);
    }

    #[test]
    fn non_si_va_sotto_terra() {
        // un pendio che sale verso est
        let suola = |p: DVec3| 100.0 + p.x * 0.5;
        let p = muovi_libera(
            DVec3::new(0.0, 101.0, 0.0),
            DVec3::new(10.0, -5.0, 0.0),
            suola,
            |_| false,
        );
        assert!((p.x - 10.0).abs() < 1e-9);
        assert!((p.y - 105.0 - ARIA).abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn contro_un_muro_si_scivola() {
        let casa = |p: DVec3| p.x > 2.0 && p.x < 12.0 && p.y < 10.0;
        let p = muovi_libera(
            DVec3::new(0.0, 2.0, 0.0),
            DVec3::new(20.0, 0.0, 20.0),
            |_| 0.0,
            casa,
        );
        assert!(p.x < 2.0 && p.x > 1.0, "fermo davanti al muro: {p:?}");
        assert!((p.z - 20.0).abs() < 1e-6, "ma lungo il muro si va: {p:?}");
        // da sopra il tetto non ci si cala dentro
        let p = muovi_libera(
            DVec3::new(5.0, 14.0, 0.0),
            DVec3::new(0.0, -8.0, 0.0),
            |_| 0.0,
            casa,
        );
        assert!(p.y > 10.0, "{p:?}");
        // chi si trova già dentro può uscire
        let p = muovi_libera(
            DVec3::new(5.0, 2.0, 0.0),
            DVec3::new(-6.0, 0.0, 0.0),
            |_| 0.0,
            casa,
        );
        assert!((p.x + 1.0).abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn cartella_immagini_di_linux() {
        let t = "# commento\nXDG_DESKTOP_DIR=\"$HOME/Scrivania\"\nXDG_PICTURES_DIR=\"$HOME/Immagini\"\n";
        assert_eq!(
            immagini_xdg(t, Path::new("/home/a")),
            Some("/home/a/Immagini".into())
        );
        assert_eq!(
            immagini_xdg("XDG_PICTURES_DIR=\"/dati/foto\"", Path::new("/home/a")),
            Some("/dati/foto".into())
        );
        assert_eq!(immagini_xdg("", Path::new("/home/a")), None);
    }

    #[test]
    fn nomi_dei_file() {
        let c = std::env::temp_dir().join(format!("sg_foto_{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let a = nome_libero(&c, "Brione (Verzasca)/..");
        assert_eq!(a.file_name().unwrap(), "Swissgass Brione Verzasca 001.png");
        std::fs::write(&a, "x").unwrap();
        assert!(
            nome_libero(&c, "Brione (Verzasca)").ends_with("Swissgass Brione Verzasca 002.png")
        );
        assert!(nome_libero(&c, "").ends_with("Swissgass Ticino 001.png"));
        std::fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn doppia_dentro_i_limiti() {
        assert_eq!(
            misura_doppia(UVec2::new(1920, 1080)),
            UVec2::new(3840, 2160)
        );
        let m = misura_doppia(UVec2::new(5120, 2880));
        assert!(
            m.x <= 8192 && u64::from(m.x) * u64::from(m.y) <= 24_100_000,
            "{m}"
        );
    }
}
