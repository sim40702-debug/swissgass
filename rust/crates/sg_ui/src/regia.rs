//! Mette insieme i pezzi: ordine dei sistemi, tasti che valgono ovunque, comandi dei pulsanti, pausa, puntatore.

use crate::elementi::{self, Comando, cambia};
use crate::mappa::{self, grande::StatoMappa};
use crate::pagine::{self, Attende};
use crate::stato::*;
use crate::tasti::{Azione, Etichette, Tastiera, assegnabile};
use crate::tema::{self, Caratteri, Tela};
use crate::tocco::{self, Mossa, Premuto};
use crate::voci::{Tipo, Voce};
use crate::{colori, foto, hud, quadranti};
use bevy::input::ButtonState;
use bevy::input::gamepad::GamepadButton;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};

/// Quando lavora l'interfaccia dentro `Update`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Interfaccia {
    /// Mouse, tasti, pulsanti: qui cambiano pagina e scelte.
    Comandi,
    /// Numeri, mappe, aspetto.
    Disegno,
}

pub struct InterfacciaPlugin;

/// I tasti salvati diventano quelli in uso, anche quando si cambia file o si rimettono quelli di sempre.
fn segui_tasti(scelte: Res<Scelte>, mut t: ResMut<Tastiera>) {
    if scelte.is_changed() {
        t.set_if_neq(Tastiera::da_impostazioni(&scelte.0.tasti));
    }
}

fn impara_etichette(mut tasti: MessageReader<KeyboardInput>, mut e: ResMut<Etichette>) {
    for t in tasti.read() {
        if let (ButtonState::Pressed, Key::Character(c)) = (t.state, &t.logical_key) {
            e.bypass_change_detection().impara(t.key_code, c);
        }
    }
}

/// Il prossimo tasto premuto va all'azione che aspetta.
fn riassegna(
    mut tasti: MessageReader<KeyboardInput>,
    mut attende: ResMut<Attende>,
    mut scelte: ResMut<Scelte>,
    mut t: ResMut<Tastiera>,
    mut avvisi: ResMut<Avvisi>,
    e: Res<Etichette>,
    mut in_attesa: Local<bool>,
) {
    let Some((azione, posto)) = attende.0 else {
        *in_attesa = false;
        tasti.clear();
        return;
    };
    // il tasto che ha premuto il pulsante (Invio) non è la risposta
    if !*in_attesa {
        *in_attesa = true;
        tasti.clear();
        return;
    }
    for k in tasti
        .read()
        .filter(|k| k.state == ButtonState::Pressed && !k.repeat)
    {
        if k.key_code == KeyCode::Escape {
            attende.0 = None;
            break;
        }
        if !assegnabile(k.key_code) {
            avvisi.di("Questo tasto non si può usare");
            continue;
        }
        if let Some(altra) = t.assegna(azione, posto, k.key_code) {
            avvisi.di(format!("{} tolto a «{}»", e.nome(k.key_code), altra.nome()));
        }
        scelte.0.tasti = t.in_impostazioni();
        attende.0 = None;
        break;
    }
}

/// Esc e i tasti che aprono le schermate.
fn tasti_ovunque(
    tasti: Res<ButtonInput<KeyCode>>,
    pad: Query<&Gamepad>,
    t: Res<Tastiera>,
    digitando: Res<Digitando>,
    strumenti: Res<Strumenti>,
    mut mosse: MessageReader<Mossa>,
    mut schermo: ResMut<Schermo>,
) {
    let (mut indietro, mut scheda) = (false, 0i32);
    for m in mosse.read() {
        match m {
            Mossa::Indietro => indietro = true,
            Mossa::SchedaPrima => scheda -= 1,
            Mossa::SchedaDopo => scheda += 1,
            _ => {}
        }
    }
    // durante il caricamento e il benchmark non si apre niente
    if schermo.pagina() == Pagina::Caricamento || strumenti.prova.is_some() {
        return;
    }
    let avvio = pad.iter().any(|g| g.just_pressed(GamepadButton::Start));
    if tasti.just_pressed(KeyCode::Escape) || indietro || avvio {
        if schermo.in_guida() {
            schermo.apri(Pagina::Menu);
        } else if avvio {
            schermo.apri(Pagina::Guida);
        } else {
            schermo.indietro();
        }
        return;
    }
    if digitando.0 {
        return;
    }
    for (a, p) in [
        (Azione::Mappa, Pagina::Mappa),
        (Azione::Cantone, Pagina::Cantone),
        (Azione::Garage, Pagina::Garage),
        (Azione::Foto, Pagina::Foto),
        (Azione::Comandi, Pagina::Comandi),
    ] {
        if t.appena(&tasti, a) {
            if schermo.pagina() == p {
                schermo.apri(Pagina::Guida);
            } else if matches!(schermo.pagina(), Pagina::Guida | Pagina::Menu) {
                schermo.apri(p);
            } else if matches!(
                schermo.pagina(),
                Pagina::Mappa | Pagina::Cantone | Pagina::Garage | Pagina::Comandi
            ) {
                schermo.scambia(p);
            }
        }
    }
    if let Pagina::Impostazioni(s) = schermo.pagina()
        && scheda != 0
    {
        let n = Scheda::TUTTE.len() as i32;
        let i = Scheda::TUTTE.iter().position(|x| *x == s).unwrap_or(0) as i32;
        schermo.apri(Pagina::Impostazioni(
            Scheda::TUTTE[(i + scheda).rem_euclid(n) as usize],
        ));
    }
}

/// Tasti della modalità foto: scatto e pannello nascosto. (Il movimento lo legge il gioco.)
fn tasti_foto(
    tasti: Res<ButtonInput<KeyCode>>,
    pad: Query<&Gamepad>,
    schermo: Res<Schermo>,
    mut s: ResMut<StatoFoto>,
    mut chiedi: MessageWriter<Richiesta>,
) {
    if schermo.pagina() != Pagina::Foto {
        if s.nascosto {
            s.nascosto = false;
        }
        return;
    }
    let pad = |b: GamepadButton| pad.iter().any(|g| g.just_pressed(b));
    if tasti.just_pressed(KeyCode::KeyH) || pad(GamepadButton::West) {
        s.nascosto = !s.nascosto;
    }
    if tasti.just_pressed(KeyCode::Space) || pad(GamepadButton::North) {
        chiedi.write(Richiesta::Scatta);
    }
}

/// Un suono solo per fotogramma, il più importante.
fn suona(
    schermo: Res<Schermo>,
    p: Res<tocco::Puntatore>,
    fuoco: Res<tocco::Fuoco>,
    mut premuti: MessageReader<Premuto>,
    comandi: Query<&Comando>,
    mut suoni: MessageWriter<Suonino>,
    mut prima: Local<(Option<Pagina>, usize, Option<Entity>)>,
) {
    let adesso = (
        Some(schermo.pagina()),
        schermo.profondita(),
        fuoco.chi.or(p.sopra),
    );
    let (pagina, profonda, su) = std::mem::replace(&mut *prima, adesso);
    let premuto = premuti.read().last().and_then(|e| comandi.get(e.0).ok());
    if pagina.is_none() || pagina == Some(Pagina::Caricamento) {
        return;
    }
    let cambiata = pagina != adesso.0;
    let suono = if p.a_vuoto {
        Suonino::Errore
    } else if cambiata && adesso.1 < profonda
        || matches!(premuto, Some(Comando::Indietro | Comando::Continua))
    {
        Suonino::Indietro
    } else if cambiata || premuto.is_some() {
        Suonino::Conferma
    } else if adesso.2.is_some() && adesso.2 != su {
        Suonino::Passa
    } else {
        return;
    };
    suoni.write(suono);
}

/// Fa quello che dicono i pulsanti premuti.
fn esegui(
    mut premuti: MessageReader<Premuto>,
    comandi: Query<&Comando>,
    (strumenti, tingibili, mut parte): (
        Res<Strumenti>,
        Res<Tingibili>,
        ResMut<pagine::ParteScelta>,
    ),
    mut schermo: ResMut<Schermo>,
    mut scelte: ResMut<Scelte>,
    mut attende: ResMut<Attende>,
    mut chiedi: MessageWriter<Richiesta>,
) {
    for p in premuti.read() {
        let Ok(c) = comandi.get(p.0) else { continue };
        match c.clone() {
            Comando::Apri(p) => schermo.apri(p),
            Comando::Continua => schermo.apri(Pagina::Guida),
            Comando::Indietro => schermo.indietro(),
            Comando::Chiedi(r) => {
                if matches!(r, Richiesta::Benchmark | Richiesta::MisuraScheda) {
                    schermo.apri(Pagina::Guida);
                }
                chiedi.write(r);
            }
            Comando::Cambia(v) => {
                let x = 1.0 - v.leggi(&scelte.0);
                cambia(&mut scelte, v, x);
            }
            Comando::Scegli(v, i) => cambia(&mut scelte, v, i as f32),
            Comando::Riassegna(a, posto) => attende.0 = Some((a, posto)),
            Comando::TastiDiSempre => scelte.0.tasti.clear(),
            Comando::Veicolo(id) => {
                let s = id.scheda().sigla;
                if scelte.0.partita.veicolo != s {
                    scelte.0.partita.veicolo = s.into();
                }
                chiedi.write(Richiesta::CambiaVeicolo(id));
            }
            Comando::Passo(v, passo) => {
                // le scelte girano in tondo
                if let Tipo::Scelta(e) = v.tipo() {
                    let n = e.len() as i32;
                    let x = (v.leggi(&scelte.0) as i32 + passo).rem_euclid(n);
                    cambia(&mut scelte, v, x as f32);
                }
            }
            Comando::Parte(n) => parte.0 = n,
            Comando::Tinta(t) => {
                if let (Some(id), Some(p)) = (strumenti.veicolo, tingibili.0.get(parte.0)) {
                    colori::scegli(&mut scelte.0, id.scheda().sigla, p, t);
                }
            }
            Comando::Mappa(_) => {}
        }
    }
}

/// Pausa quando c'è qualcosa sopra il gioco; il puntatore si vede solo allora.
fn pausa(
    schermo: Res<Schermo>,
    attende: Res<Attende>,
    mappa: Res<StatoMappa>,
    foto: Res<StatoFoto>,
    carico: Res<Avanzamento>,
    mut pausa: ResMut<Pausa>,
    mut digitando: ResMut<Digitando>,
    mut finestre: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let fermo = !schermo.in_guida();
    pausa.set_if_neq(Pausa(fermo));
    let in_mappa = matches!(schermo.pagina(), Pagina::Mappa | Pagina::Cantone);
    digitando.set_if_neq(Digitando(attende.0.is_some() || (in_mappa && mappa.scrive)));
    let carica = schermo.pagina() == Pagina::Caricamento && carico.errore.is_none();
    let si_vede = fermo && !carica && !foto.nascosto;
    for mut c in &mut finestre {
        if c.visible != si_vede {
            c.visible = si_vede;
        }
    }
}

/// Tasto Muto, ora e meteo: un avviso dice com'è andata.
fn racconta_scelte(
    scelte: Res<Scelte>,
    schermo: Res<Schermo>,
    mut avvisi: ResMut<Avvisi>,
    mut prima: Local<Option<[f32; 3]>>,
    mut in_foto: Local<bool>,
) {
    let v = [Voce::Muto, Voce::Ora, Voce::Meteo].map(|v| v.leggi(&scelte.0));
    // uscendo dalla modalità foto torna l'ora di prima: non è una novità da raccontare
    let foto = std::mem::replace(&mut *in_foto, schermo.pagina() == Pagina::Foto);
    let p = prima.replace(v).unwrap_or(v);
    if foto || !schermo.in_guida() {
        return;
    }
    if p[0] != v[0] {
        avvisi.di(if v[0] > 0.5 {
            "Suono spento"
        } else {
            "Suono acceso"
        });
    }
    if p[1] != v[1] {
        avvisi.di(format!("Ore {}", crate::voci::testo_ora(v[1])));
    }
    if p[2] != v[2] {
        avvisi.di(Voce::Meteo.testo(v[2]));
    }
}

impl Plugin for InterfacciaPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(quadranti::QuadrantiPlugin)
            .init_resource::<Caratteri>()
            .init_resource::<pagine::Monti>()
            .init_resource::<mappa::grande::Icone>()
            .init_resource::<Tela>()
            .init_resource::<Scelte>()
            .init_resource::<Pausa>()
            .init_resource::<Digitando>()
            .init_resource::<Schermo>()
            .init_resource::<Strumenti>()
            .init_resource::<Avanzamento>()
            .init_resource::<Risultato>()
            .init_resource::<VistaGarage>()
            .init_resource::<StatoFoto>()
            .init_resource::<Tingibili>()
            .init_resource::<pagine::ParteScelta>()
            .init_resource::<Avvisi>()
            .init_resource::<Tastiera>()
            .init_resource::<Etichette>()
            .init_resource::<Attende>()
            .init_resource::<Aggiornamento>()
            .init_resource::<Regioni>()
            .init_resource::<tocco::Puntatore>()
            .init_resource::<tocco::PuntatoreFinto>()
            .init_resource::<tocco::Fuoco>()
            .init_resource::<hud::Annunciati>()
            .init_resource::<mappa::CartellaRisorse>()
            .init_resource::<mappa::grande::Carte>()
            .init_resource::<StatoMappa>()
            .init_resource::<mappa::mini::MiniViva>()
            .add_message::<Premuto>()
            .add_message::<Mossa>()
            .add_message::<Richiesta>()
            .add_message::<Suonino>()
            .configure_sets(Update, (Interfaccia::Comandi, Interfaccia::Disegno).chain())
            .add_systems(Startup, hud::crea)
            .add_systems(
                PreUpdate,
                (tema::scala, segui_tasti).after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (
                    impara_etichette,
                    tocco::leggi_mouse,
                    tocco::tocca,
                    tocco::leggi_mosse,
                    riassegna,
                    tasti_ovunque,
                    tasti_foto,
                    tocco::naviga,
                    elementi::trascina,
                    mappa::grande::scrivi,
                    mappa::grande::tocca_mappa,
                    mappa::grande::gesti,
                    esegui,
                    pagine::avanza_caricamento,
                    pagine::gira_garage,
                    (pausa, suona, pagine::monta).chain(),
                )
                    .chain()
                    .in_set(Interfaccia::Comandi),
            )
            .add_systems(
                Update,
                (
                    (hud::benvenuto, racconta_scelte, hud::avvisi).chain(),
                    hud::chi_si_vede,
                    hud::numeri,
                    hud::dal_casco,
                    (
                        mappa::grande::prepara_carte,
                        mappa::mini::disegna_mini,
                        hud::gira_mappa,
                    )
                        .chain(),
                    (hud::annuncia, hud::svanisci).chain(),
                    hud::cadute,
                    (
                        mappa::grande::pannello,
                        mappa::grande::disegna_mappa,
                        mappa::grande::sopra_la_mappa,
                    )
                        .chain(),
                    pagine::aggiorna_garage,
                    foto::aggiorna.after(elementi::aggiorna_valori),
                    pagine::mostra_tasti,
                    pagine::aggiorna_aggiornamenti,
                    (
                        elementi::aggiorna_valori,
                        elementi::muovi_levette,
                        elementi::vesti,
                    )
                        .chain(),
                    elementi::spiega,
                    elementi::entra,
                    (tocco::scorri, tocco::barre).chain(),
                )
                    .in_set(Interfaccia::Disegno),
            );
    }
}
