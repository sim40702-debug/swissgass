//! La mappa a tutto schermo: la stessa pagina serve la regione ([`Atlante`]) e il cantone. Trascina, rotella, ricerca,
//! segnaposto, "Parti da qui". L'immagine si disegna in secondo piano, più larga dello schermo, e si sposta con il mouse;
//! sotto c'è sempre una veduta d'insieme, così non si vedono mai buchi.

use super::atlante::Atlante;
use super::disegno::{Quadro, immagine};
use super::ricerca::{Luogo, cerca};
use super::{Gesto, Livelli, Livello, testo_lv95};
use crate::elementi::*;
use crate::pagine::{Attrezzi, radice};
use crate::stato::*;
use crate::tema::*;
use crate::tocco::{Ferma, Fuoco, Premibile, PrimoFuoco, Puntatore, Scorre};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::ui::{ComputedNode, UiGlobalTransform};
use std::sync::Arc;

/// Quello che si legge su un punto della mappa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SchedaPunto {
    pub titolo: String,
    pub righe: Vec<String>,
    /// Perché da qui non si può partire (vuoto se si può).
    pub nota: String,
    pub si_parte: bool,
    /// Regione che bisognerebbe scaricare per partire da qui.
    pub manca: Option<String>,
}

/// Una mappa da guardare a tutto schermo.
pub trait Carta: Send + Sync {
    /// x minimo e massimo, z minimo e massimo.
    fn limiti(&self) -> [f64; 4];
    /// Punti per metro (a misura normale) oltre i quali non si ingrandisce.
    fn scala_massima(&self) -> f64;
    fn disegna(&self, q: &Quadro) -> Vec<u8>;
    fn luoghi(&self) -> &[Luogo];
    fn punto(&self, x: f64, z: f64, nome: &str) -> SchedaPunto;
    /// Riga con le coordinate sotto il puntatore.
    fn sotto(&self, x: f64, z: f64, scala: f64) -> String;
    /// Riga di spiegazione sotto la ricerca.
    fn stato(&self) -> String {
        String::new()
    }
}

impl Carta for Atlante {
    fn limiti(&self) -> [f64; 4] {
        self.limiti
    }
    fn scala_massima(&self) -> f64 {
        5.0
    }
    fn disegna(&self, q: &Quadro) -> Vec<u8> {
        super::disegno::disegna(self, q, true)
    }
    fn luoghi(&self) -> &[Luogo] {
        &self.ricerca
    }
    fn punto(&self, x: f64, z: f64, nome: &str) -> SchedaPunto {
        let strada = self.strada_vicina(x as f32, z as f32, 40.0).map(|s| s.0);
        let via = strada.map(|s| s.nome.to_string()).filter(|n| !n.is_empty());
        let regione = self.mag.regione_qui(x, z);
        let vicino = regione.as_ref().and_then(|r| {
            r.regione
                .localita
                .iter()
                .min_by(|a, b| {
                    (a.x - x)
                        .hypot(a.z - z)
                        .total_cmp(&(b.x - x).hypot(b.z - z))
                })
                .map(|l| l.nome.clone())
        });
        let zona = regione
            .as_ref()
            .and_then(|r| crate::hud::zona_qui(&r.regione.zone, x, z).map(String::from));
        let titolo = [
            Some(nome.to_string()).filter(|n| !n.is_empty()),
            via.clone(),
            vicino.clone(),
        ]
        .into_iter()
        .flatten()
        .next()
        .unwrap_or_else(|| "Punto sulla mappa".into());
        let mut righe = Vec::new();
        if let Some(v) = via.filter(|v| *v != titolo) {
            righe.push(format!("Strada: {v}"));
        }
        if let Some(v) = vicino.filter(|v| *v != titolo) {
            righe.push(format!("Vicino a: {v}"));
        }
        if let Some(z) = zona {
            righe.push(format!("Zona: {z}"));
        }
        righe.push(format!("Quota: {:.0} m", self.mag.quota_larga(x, z)));
        righe.push(format!("LV95: {}", testo_lv95(x, z)));
        let nota = if regione.is_none() {
            "Qui non ci sono dati."
        } else if strada.is_none() {
            "Fuori strada: si parte dalla strada più vicina."
        } else {
            ""
        };
        SchedaPunto {
            titolo,
            righe,
            nota: nota.into(),
            si_parte: regione.is_some(),
            manca: None,
        }
    }
    fn sotto(&self, x: f64, z: f64, scala: f64) -> String {
        if self.mag.regione_qui(x, z).is_none() {
            return testo_lv95(x, z);
        }
        let via = (scala > 0.25)
            .then(|| self.strada_vicina(x as f32, z as f32, 14.0))
            .flatten()
            .map(|s| {
                if s.0.nome.is_empty() {
                    "strada senza nome".to_string()
                } else {
                    s.0.nome.to_string()
                }
            })
            .map(|n| format!("   {n}"))
            .unwrap_or_default();
        format!(
            "{}   {:.0} m{via}",
            testo_lv95(x, z),
            self.mag.quota_larga(x, z)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Quale {
    #[default]
    Regione,
    Cantone,
}

/// Le mappe pronte da guardare; arrivano in secondo piano.
#[derive(Resource, Default)]
pub struct Carte {
    pub atlante: Option<Arc<Atlante>>,
    pub cantone: Option<Arc<super::cantone::Cantone>>,
    lavoro: Option<Task<Pronte>>,
    chiesto: bool,
    /// Regioni caricate quando si è fatto l'atlante.
    generazione: u32,
}

type Pronte = (
    Arc<Atlante>,
    Option<Result<Arc<super::cantone::Cantone>, String>>,
);

impl Carte {
    fn di(&self, q: Quale) -> Option<Arc<dyn Carta>> {
        match q {
            Quale::Regione => self.atlante.clone().map(|a| a as Arc<dyn Carta>),
            Quale::Cantone => self.cantone.clone().map(|a| a as Arc<dyn Carta>),
        }
    }
    pub fn pronte(&self) -> bool {
        self.chiesto && self.lavoro.is_none()
    }
}

pub(crate) fn prepara_carte(
    mag: Option<Res<sg_mondo::Magazzino>>,
    risorse: Res<super::CartellaRisorse>,
    mut carte: ResMut<Carte>,
    stato: Option<ResMut<StatoMappa>>,
) {
    let Some(mag) = mag else { return };
    let carte = &mut *carte;
    if let Some(l) = &mut carte.lavoro {
        if let Some((a, c)) = block_on(poll_once(l)) {
            carte.lavoro = None;
            carte.atlante = Some(a);
            match c {
                Some(Ok(c)) => carte.cantone = Some(c),
                Some(Err(e)) => error!("mappa del cantone: {e}"),
                None => {}
            }
            // ciò che è già disegnato non ha le regioni nuove
            if let Some(mut s) = stato {
                s.foto = None;
                s.insieme = None;
            }
        }
        return;
    }
    // si aspetta che siano arrivate tutte: rifarlo a ogni regione sarebbe lavoro buttato
    let nuova = mag.generazione();
    let serve = !carte.chiesto || carte.generazione != nuova;
    if !serve || mag.in_arrivo() > 0 || (mag.regioni().is_empty() && !mag.vuoto()) {
        return;
    }
    let (mag, dove) = (mag.clone(), risorse.0.clone());
    let (prima, cantone) = (carte.atlante.clone(), carte.cantone.clone());
    let leggi = !carte.chiesto;
    carte.chiesto = true;
    carte.generazione = nuova;
    carte.lavoro = Some(AsyncComputeTaskPool::get().spawn(async move {
        let c = leggi.then(|| super::cantone::Cantone::leggi(&dove, mag.clone()).map(Arc::new));
        let k = c
            .as_ref()
            .and_then(|c| c.as_ref().ok())
            .cloned()
            .or(cantone);
        let a = Atlante::nuovo(mag, prima.as_deref(), |x, z| {
            k.as_ref().and_then(|c| c.lago(x, z))
        });
        (Arc::new(a), c)
    }));
}

/// Un'immagine già disegnata e cosa mostra.
struct Foto {
    quadro: Quadro,
    immagine: Handle<Image>,
}

/// Stato della mappa aperta. Il centro e la scala restano finché il gioco è aperto.
#[derive(Resource)]
pub struct StatoMappa {
    quale: Quale,
    pub centro: [f64; 2],
    /// Punti veri per metro.
    pub scala: f64,
    foto: Option<Foto>,
    insieme: Option<Foto>,
    lavoro: Option<(Quadro, bool, Task<Vec<u8>>)>,
    da_quando: f32,
    pub scelto: Option<([f64; 2], SchedaPunto)>,
    pub cercato: String,
    pub scrive: bool,
    risultati: Vec<usize>,
    livelli_aperti: bool,
    /// Il pannello è da rifare.
    rifai: bool,
    trascinato: f32,
    ultimo_clic: Option<(f32, Vec2)>,
    /// La pagina è appena stata aperta: si sceglie da dove guardare appena si sa quanto è grande.
    da_centrare: bool,
}

impl Default for StatoMappa {
    fn default() -> Self {
        Self {
            quale: Quale::Regione,
            centro: [0.0; 2],
            scala: 0.2,
            foto: None,
            insieme: None,
            lavoro: None,
            da_quando: 1.0,
            scelto: None,
            cercato: String::new(),
            scrive: false,
            risultati: Vec::new(),
            livelli_aperti: false,
            rifai: true,
            trascinato: 0.0,
            ultimo_clic: None,
            da_centrare: true,
        }
    }
}

impl StatoMappa {
    // Le fotografie delle schermate non hanno mouse e tastiera: questi fanno le stesse cose.
    pub fn prova_cerca(&mut self, testo: &str) {
        self.cercato = testo.into();
        self.rifai = true;
    }
    pub fn prova_vai(&mut self, centro: [f64; 2], scala: f64) {
        self.centro = centro;
        self.scala = scala.max(1e-3);
    }
    pub fn prova_livelli(&mut self) {
        self.livelli_aperti = true;
        self.rifai = true;
    }

    /// Tutto a posto e nitido (per le fotografie).
    pub fn ferma(&self) -> bool {
        self.lavoro.is_none()
            && !self.da_centrare
            && self.insieme.is_some()
            && self
                .foto
                .as_ref()
                .is_some_and(|f| f.quadro.scala == self.scala)
    }
}

#[derive(Component)]
pub(crate) struct Superficie;
#[derive(Component)]
pub(crate) struct Strato(bool);
#[derive(Component)]
pub(crate) struct Freccia;
#[derive(Component)]
pub(crate) struct Spillo;
#[derive(Component)]
pub(crate) struct Coordinate;
#[derive(Component)]
pub(crate) struct Righello;
#[derive(Component)]
pub(crate) struct RighelloTesto;
#[derive(Component)]
pub(crate) struct Casella;
#[derive(Component)]
pub(crate) struct CasellaTesto;
#[derive(Component)]
pub(crate) struct Elenco;
#[derive(Component)]
pub(crate) struct Scheletro;
#[derive(Component)]
pub(crate) struct Aspetta;

/// Icone della mappa.
#[derive(Resource)]
pub(crate) struct Icone {
    freccia: Handle<Image>,
    spillo: Handle<Image>,
}

impl FromWorld for Icone {
    fn from_world(w: &mut World) -> Self {
        let mut i = w.resource_mut::<Assets<Image>>();
        Self {
            freccia: i.add(super::disegno::freccia()),
            spillo: i.add(super::disegno::segnaposto()),
        }
    }
}

pub(crate) fn monta(commands: &mut Commands, a: &Attrezzi) {
    monta_carta(commands, a, Quale::Regione);
}

const PANNELLO: f32 = 390.0;
const FONDO_PIENO: Color = Color::srgb(0.043, 0.055, 0.075);

pub(crate) fn monta_carta(commands: &mut Commands, a: &Attrezzi, quale: Quale) {
    let c = a.c;
    let (titolo, azione) = match quale {
        Quale::Regione => ("Mappa", crate::tasti::Azione::Mappa),
        Quale::Cantone => ("Canton Ticino", crate::tasti::Azione::Cantone),
    };
    let assoluto = Node {
        position_type: PositionType::Absolute,
        ..default()
    };
    commands.queue(move |w: &mut World| {
        let mut s = w.resource_mut::<StatoMappa>();
        let gia = s.quale == quale;
        *s = StatoMappa {
            quale,
            // la veduta d'insieme non cambia: si tiene
            insieme: if gia { s.insieme.take() } else { None },
            scrive: true,
            ..default()
        };
    });
    commands
        .spawn(radice(Node::default(), FONDO_PIENO))
        .with_children(|p| {
            // pannello
            p.spawn((
                Node {
                    width: px(PANNELLO),
                    height: percent(100),
                    padding: UiRect::axes(px(22), px(26)),
                    flex_shrink: 0.0,
                    ..colonna(12.0)
                },
                BackgroundColor(FONDO_PIENO),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    width: percent(100),
                    ..riga(8.0)
                })
                .with_children(|p| {
                    p.spawn(c.testo(titolo, Peso::Forte, 30.0, TESTO));
                    let chiudi = format!("Chiudi ({})", a.nomi.nome_primo(a.tasti, azione));
                    pulsante(p, c, &chiudi, Comando::Continua, Veste::Voce, true);
                });
                // ricerca
                p.spawn((
                    Casella,
                    Node {
                        width: percent(100),
                        height: px(46),
                        padding: UiRect::horizontal(px(14)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(RAGGIO)),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(SUPERFICIE_VIVA),
                    BorderColor::all(NIENTE),
                    Premibile::solo_mouse(),
                    Comando::Mappa(Gesto::Scrivi),
                ))
                .with_child((
                    CasellaTesto,
                    c.testo("", Peso::Medio, NORMALE, TESTO),
                    TextLayout::no_wrap(),
                ));
                if quale == Quale::Regione {
                    p.spawn(riga(6.0)).with_children(|p| {
                        for (t, l) in [("Luoghi", false), ("Livelli", true)] {
                            let e = pulsante(
                                p,
                                c,
                                t,
                                Comando::Mappa(Gesto::Linguetta(l)),
                                Veste::Voce,
                                true,
                            );
                            p.commands().entity(e).insert(Scelto(!l));
                        }
                    });
                }
                p.spawn((
                    Elenco,
                    Node {
                        width: percent(100),
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_height: px(0),
                        overflow: Overflow::scroll_y(),
                        ..colonna(2.0)
                    },
                    Scorre,
                ));
                p.spawn((
                    Scheletro,
                    Node {
                        width: percent(100),
                        flex_shrink: 0.0,
                        ..colonna(4.0)
                    },
                ));
            });
            // mappa
            p.spawn((
                Superficie,
                Premibile::solo_mouse(),
                Node {
                    flex_grow: 1.0,
                    height: percent(100),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(NIENTE),
            ))
            .with_children(|p| {
                for nitida in [false, true] {
                    p.spawn((
                        Strato(nitida),
                        ImageNode {
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        assoluto.clone(),
                    ));
                }
                p.spawn((
                    Aspetta,
                    Node {
                        left: percent(50),
                        top: percent(48),
                        ..assoluto.clone()
                    },
                    c.testo("Preparo la mappa", Peso::Medio, NORMALE, TESTO_TENUE),
                ));
                for (nodo, lato) in [(true, 34.0), (false, 46.0)] {
                    let mut e = p.spawn((
                        Visibility::Hidden,
                        Node {
                            width: px(lato),
                            height: px(lato),
                            ..assoluto.clone()
                        },
                    ));
                    if nodo {
                        e.insert((Freccia, ImageNode::default()));
                    } else {
                        e.insert((Spillo, ImageNode::default()));
                    }
                }
                // ingrandimento
                p.spawn((
                    Node {
                        right: px(20),
                        top: px(20),
                        ..Node {
                            position_type: PositionType::Absolute,
                            ..colonna(6.0)
                        }
                    },
                    Ferma,
                ))
                .with_children(|p| {
                    for (t, g) in [("+", Gesto::Piu), ("–", Gesto::Meno)] {
                        p.spawn((
                            Node {
                                width: px(44),
                                height: px(44),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(RAGGIO)),
                                ..default()
                            },
                            BackgroundColor(FONDO_PIENO),
                            BorderColor::all(NIENTE),
                            Premibile::solo_mouse(),
                            Comando::Mappa(g),
                        ))
                        .with_child(c.testo(t, Peso::Forte, 24.0, TESTO));
                    }
                });
                // righello e coordinate
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(16),
                        bottom: px(16),
                        padding: UiRect::axes(px(12), px(7)),
                        border_radius: BorderRadius::all(px(RAGGIO)),
                        ..riga(18.0)
                    },
                    BackgroundColor(FONDO_PIENO.with_alpha(0.97)),
                ))
                .with_children(|p| {
                    p.spawn(riga(8.0)).with_children(|p| {
                        p.spawn((
                            Righello,
                            Node {
                                width: px(100),
                                height: px(7),
                                border: UiRect::new(px(2), px(2), px(0), px(2)),
                                ..default()
                            },
                            BorderColor::all(TESTO),
                        ));
                        p.spawn((
                            RighelloTesto,
                            c.testo("", Peso::Medio, PICCOLO, TESTO),
                            TextLayout::no_wrap(),
                        ));
                    });
                    p.spawn((
                        Coordinate,
                        c.testo("", Peso::Medio, PICCOLO, TESTO_TENUE),
                        TextLayout::no_wrap(),
                    ));
                });
            });
        });
}

// ------------------------------------------------------------------------------------------------------ gesti

fn aperta(s: &Schermo) -> bool {
    matches!(s.pagina(), Pagina::Mappa | Pagina::Cantone)
}

/// Scala minima (tutta la mappa nello schermo) e massima, in punti veri per metro.
fn scale(c: &dyn Carta, misura: Vec2, punto: f32) -> [f64; 2] {
    let [x0, x1, z0, z1] = c.limiti();
    let tutta = (f64::from(misura.x) / (x1 - x0)).min(f64::from(misura.y) / (z1 - z0));
    [tutta * 0.92, c.scala_massima() * f64::from(punto)]
}

fn limita(s: &mut StatoMappa, c: &dyn Carta, misura: Vec2, punto: f32) {
    let [min, max] = scale(c, misura, punto);
    s.scala = s.scala.clamp(min.min(max), max);
    let [x0, x1, z0, z1] = c.limiti();
    s.centro = [s.centro[0].clamp(x0, x1), s.centro[1].clamp(z0, z1)];
}

/// Ingrandisce tenendo fermo il punto `sotto` (in punti veri dal centro della mappa).
pub fn ingrandisci(centro: [f64; 2], scala: f64, nuova: f64, sotto: Vec2) -> [f64; 2] {
    let k = 1.0 / scala - 1.0 / nuova;
    [
        centro[0] + f64::from(sotto.x) * k,
        centro[1] + f64::from(sotto.y) * k,
    ]
}

fn cambia_scala(
    s: &mut StatoMappa,
    c: &dyn Carta,
    fattore: f64,
    sotto: Vec2,
    misura: Vec2,
    punto: f32,
) {
    let [min, max] = scale(c, misura, punto);
    let nuova = (s.scala * fattore).clamp(min.min(max), max);
    s.centro = ingrandisci(s.centro, s.scala, nuova, sotto);
    s.scala = nuova;
    s.da_quando = 0.0;
    limita(s, c, misura, punto);
}

fn parti(
    s: &StatoMappa,
    scelte: &mut Scelte,
    schermo: &mut Schermo,
    avvisi: &mut Avvisi,
    chiedi: &mut MessageWriter<Richiesta>,
) {
    let Some(([x, z], scheda)) = &s.scelto else {
        return;
    };
    if !scheda.si_parte {
        return;
    }
    chiedi.write(Richiesta::Parti { x: *x, z: *z });
    let (e, n) = sg_dati::coord::a_lv95(*x, *z);
    let p = &mut scelte.0.partita;
    p.partenza = Some([e.round(), n.round()]);
    p.nome_partenza.clone_from(&scheda.titolo);
    avvisi.di(format!("Partenza: {}", scheda.titolo));
    schermo.apri(Pagina::Guida);
}

pub(crate) fn tocca_mappa(
    tempo: Res<Time<Real>>,
    p: Res<Puntatore>,
    tela: Res<Tela>,
    carte: Res<Carte>,
    strumenti: Res<Strumenti>,
    pad: Query<&Gamepad>,
    sup: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<Superficie>>,
    mut s: ResMut<StatoMappa>,
    mut schermo: ResMut<Schermo>,
    mut scelte: ResMut<Scelte>,
    mut avvisi: ResMut<Avvisi>,
    mut chiedi: MessageWriter<Richiesta>,
) {
    if !aperta(&schermo) {
        return;
    }
    let (Ok((e, nodo, posto)), Some(carta)) = (sup.single(), carte.di(s.quale)) else {
        return;
    };
    let misura = nodo.size();
    if misura.min_element() < 8.0 {
        return;
    }
    let s = &mut *s;
    s.da_quando += tempo.delta_secs();
    let k = tela.scala;
    if s.da_centrare {
        s.da_centrare = false;
        s.rifai = true;
        let [x, _, z] = strumenti.posizione;
        match s.quale {
            Quale::Regione => {
                s.centro = [x, z];
                s.scala = 0.2 * f64::from(k);
            }
            Quale::Cantone => {
                let [x0, x1, z0, z1] = carta.limiti();
                s.centro = [(x0 + x1) / 2.0, (z0 + z1) / 2.0];
                s.scala = 0.0;
                s.scelto = Some(([x, z], carta.punto(x, z, "")));
            }
        }
        limita(s, &*carta, misura, k);
    }
    // gamepad: levetta destra sposta, grilletti ingrandiscono, X sceglie il centro
    let dt = tempo.delta_secs().min(0.1);
    for g in &pad {
        let l = g.right_stick();
        let tira = |b| g.get(b).unwrap_or(0.0);
        let z = tira(GamepadButton::RightTrigger2) - tira(GamepadButton::LeftTrigger2);
        if l.length() > 0.15 {
            let passo = f64::from(dt * 900.0 * k) / s.scala;
            s.centro[0] += f64::from(l.x) * passo;
            s.centro[1] -= f64::from(l.y) * passo;
            limita(s, &*carta, misura, k);
        }
        if z.abs() > 0.08 {
            cambia_scala(
                s,
                &*carta,
                f64::from(z * dt * 1.6).exp(),
                Vec2::ZERO,
                misura,
                k,
            );
        }
        if g.just_pressed(GamepadButton::West) {
            let [x, z] = s.centro;
            s.scelto = Some(([x, z], carta.punto(x, z, "")));
            s.rifai = true;
        }
    }
    let dal_centro = p.posto.map(|q| q - posto.translation);
    // un clic veloce può cominciare e finire nello stesso fotogramma: allora `preso` è già vuoto
    if p.appena_giu && p.sopra == Some(e) {
        s.trascinato = 0.0;
        s.scrive = false;
    } else if p.preso == Some(e) && p.giu {
        s.trascinato += p.mosso.abs().element_sum();
        s.centro[0] -= f64::from(p.mosso.x) / s.scala;
        s.centro[1] -= f64::from(p.mosso.y) / s.scala;
        limita(s, &*carta, misura, k);
    }
    let Some(q) = dal_centro else { return };
    if p.rotella != 0.0 && p.sopra == Some(e) {
        cambia_scala(s, &*carta, f64::from(p.rotella * 0.22).exp(), q, misura, k);
    }
    // lasciato senza aver trascinato: è un clic
    if p.appena_su && p.sopra == Some(e) && s.trascinato < 6.0 * k {
        let adesso = tempo.elapsed_secs();
        let doppio = s
            .ultimo_clic
            .is_some_and(|(t, d)| adesso - t < 0.5 && d.distance(q) < 8.0 * k);
        s.ultimo_clic = Some((adesso, q));
        if !doppio {
            let x = s.centro[0] + f64::from(q.x) / s.scala;
            let z = s.centro[1] + f64::from(q.y) / s.scala;
            s.scelto = Some(([x, z], carta.punto(x, z, "")));
            s.rifai = true;
        } else {
            parti(s, &mut scelte, &mut schermo, &mut avvisi, &mut chiedi);
        }
    }
    if p.appena_su {
        s.trascinato = f32::MAX;
    }
}

/// Pulsanti ed elenco della mappa.
pub(crate) fn gesti(
    mut premuti: MessageReader<crate::tocco::Premuto>,
    comandi: Query<&Comando>,
    carte: Res<Carte>,
    tela: Res<Tela>,
    strumenti: Res<Strumenti>,
    sup: Query<&ComputedNode, With<Superficie>>,
    mut s: ResMut<StatoMappa>,
    mut schermo: ResMut<Schermo>,
    mut scelte: ResMut<Scelte>,
    mut avvisi: ResMut<Avvisi>,
    mut chiedi: MessageWriter<Richiesta>,
) {
    for p in premuti.read() {
        let Ok(Comando::Mappa(g)) = comandi.get(p.0) else {
            continue;
        };
        let (Ok(nodo), Some(carta)) = (sup.single(), carte.di(s.quale)) else {
            continue;
        };
        let (misura, k) = (nodo.size(), tela.scala);
        let s = &mut *s;
        s.scrive = *g == Gesto::Scrivi;
        match g {
            Gesto::Piu => cambia_scala(s, &*carta, 1.7, Vec2::ZERO, misura, k),
            Gesto::Meno => cambia_scala(s, &*carta, 1.0 / 1.7, Vec2::ZERO, misura, k),
            Gesto::Scrivi => {}
            Gesto::DoveSono => {
                let [x, _, z] = strumenti.posizione;
                s.centro = [x, z];
                let da_vicino = if s.quale == Quale::Cantone { 0.03 } else { 0.4 };
                s.scala = s.scala.max(da_vicino * f64::from(k));
                s.scelto = Some(([x, z], carta.punto(x, z, "")));
                s.da_quando = 0.0;
                s.rifai = true;
                limita(s, &*carta, misura, k);
            }
            Gesto::Parti => parti(s, &mut scelte, &mut schermo, &mut avvisi, &mut chiedi),
            Gesto::Risultato(i) => vai_a(s, &*carta, *i, misura, k),
            Gesto::Linguetta(l) => {
                s.livelli_aperti = *l;
                s.rifai = true;
            }
            Gesto::Livello(l) => {
                let spenti = &mut scelte.0.schermata.livelli_spenti;
                let n = spenti.len();
                spenti.retain(|x| x != l.chiave());
                if spenti.len() == n {
                    spenti.push(l.chiave().into());
                }
            }
        }
    }
}

fn vai_a(s: &mut StatoMappa, carta: &dyn Carta, i: usize, misura: Vec2, k: f32) {
    let Some(l) = carta.luoghi().get(i) else {
        return;
    };
    s.centro = [l.x, l.z];
    s.scala = l.scala * f64::from(k);
    s.scelto = Some(([l.x, l.z], carta.punto(l.x, l.z, &l.nome)));
    s.da_quando = 1.0;
    s.rifai = true;
    limita(s, carta, misura, k);
}

/// Testo battuto nella casella della ricerca.
pub(crate) fn scrivi(
    mut tasti: MessageReader<KeyboardInput>,
    schermo: Res<Schermo>,
    fuoco: Res<Fuoco>,
    carte: Res<Carte>,
    tela: Res<Tela>,
    sup: Query<&ComputedNode, With<Superficie>>,
    mut s: ResMut<StatoMappa>,
    mut tenuto: Local<Option<KeyCode>>,
) {
    if !aperta(&schermo) || !s.scrive {
        tasti.clear();
        *tenuto = None;
        return;
    }
    for t in tasti.read().filter(|t| t.state == ButtonState::Pressed) {
        // il tasto che ha aperto la mappa, tenuto premuto, continua a ripetersi: non è testo da cercare
        if !t.repeat {
            *tenuto = Some(t.key_code);
        } else if *tenuto != Some(t.key_code) {
            continue;
        }
        match &t.logical_key {
            Key::Backspace => {
                s.cercato.pop();
            }
            Key::Enter => {
                // se le frecce hanno già scelto un risultato ci pensa il fuoco
                let scelto = fuoco.tastiera && fuoco.chi.is_some();
                let primo = s
                    .risultati
                    .first()
                    .copied()
                    .filter(|_| !scelto && !s.cercato.is_empty());
                if let (Some(i), Ok(n), Some(c)) = (primo, sup.single(), carte.di(s.quale)) {
                    vai_a(&mut s, &*c, i, n.size(), tela.scala);
                }
                continue;
            }
            _ => {
                let Some(testo) = &t.text else { continue };
                let buono: String = testo.chars().filter(|c| !c.is_control()).collect();
                if buono.is_empty() || s.cercato.chars().count() > 40 {
                    continue;
                }
                s.cercato.push_str(&buono);
            }
        }
        s.livelli_aperti = false;
        s.rifai = true;
    }
}

/// Rifà l'elenco e la scheda del punto quando cambia qualcosa.
pub(crate) fn pannello(
    c: Res<Caratteri>,
    carte: Res<Carte>,
    schermo: Res<Schermo>,
    scelte: Res<Scelte>,
    regioni: Res<Regioni>,
    mut chiedi: MessageWriter<Richiesta>,
    mut arrivate: Local<usize>,
    mut s: ResMut<StatoMappa>,
    elenco: Query<Entity, With<Elenco>>,
    scheda: Query<Entity, With<Scheletro>>,
    mut linguette: Query<(&Comando, &mut Scelto)>,
    mut scorrimento: Query<&mut ScrollPosition, With<Elenco>>,
    mut commands: Commands,
) {
    if schermo.is_changed() && schermo.pagina() == Pagina::Cantone {
        chiedi.write(Richiesta::ElencoRegioni);
    }
    // lo scaricamento va avanti: cambia solo la scheda di una regione che manca
    if regioni.is_changed() {
        let n = regioni
            .stati
            .values()
            .filter(|r| **r == StatoRegione::Arrivata)
            .count();
        if std::mem::replace(&mut *arrivate, n) != n {
            // una regione in più: il suo riquadro diventa blu e da lì ora si parte
            (s.foto, s.insieme, s.rifai) = (None, None, true);
            let nuova = s.scelto.as_ref().and_then(|(p, t)| {
                let carta = carte.di(s.quale)?;
                Some((*p, carta.punto(p[0], p[1], &t.titolo)))
            });
            if nuova.is_some() {
                s.scelto = nuova;
            }
        }
        if s.scelto.as_ref().is_some_and(|x| x.1.manca.is_some()) {
            s.rifai = true;
        }
    }
    if !aperta(&schermo) || !s.rifai && !(scelte.is_changed() && s.livelli_aperti) {
        return;
    }
    let (Ok(e), Ok(sch), Some(carta)) = (elenco.single(), scheda.single(), carte.di(s.quale))
    else {
        return;
    };
    s.rifai = false;
    for (com, mut sc) in &mut linguette {
        if let Comando::Mappa(Gesto::Linguetta(l)) = com {
            sc.set_if_neq(Scelto(*l == s.livelli_aperti));
        }
    }
    let luoghi = carta.luoghi();
    let nuovi = cerca(luoghi, &s.cercato, 40);
    if nuovi != s.risultati {
        s.risultati = nuovi;
        for mut p in &mut scorrimento {
            p.0 = Vec2::ZERO;
        }
    }
    let accesi = Livelli::senza(&scelte.0.schermata.livelli_spenti);
    commands.entity(e).despawn_children().with_children(|p| {
        let nodo = Node {
            width: percent(100),
            padding: UiRect::axes(px(12), px(7)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(RAGGIO)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(12),
            flex_shrink: 0.0,
            ..default()
        };
        let base = |com: Comando| {
            (
                nodo.clone(),
                Veste::Voce,
                Premibile::default(),
                BackgroundColor(NIENTE),
                BorderColor::all(NIENTE),
                com,
            )
        };
        if s.livelli_aperti {
            for l in Livello::TUTTI {
                let si = accesi.acceso(l);
                p.spawn(base(Comando::Mappa(Gesto::Livello(l))))
                    .with_children(|p| {
                        p.spawn(c.testo(
                            l.nome(),
                            Peso::Medio,
                            17.0,
                            if si { TESTO } else { TESTO_TENUE },
                        ));
                        levetta(p, si);
                    });
            }
            return;
        }
        for (n, i) in s.risultati.iter().enumerate() {
            let l = &luoghi[*i];
            let mut r = p.spawn(base(Comando::Mappa(Gesto::Risultato(*i))));
            r.with_children(|p| {
                p.spawn((
                    Node {
                        flex_shrink: 1.0,
                        ..default()
                    },
                    c.testo(l.nome.as_str(), Peso::Medio, 17.0, TESTO),
                ));
                p.spawn((
                    c.testo(l.genere, Peso::Medio, 14.0, TESTO_TENUE),
                    TextLayout::no_wrap(),
                ));
            });
            if n == 0 {
                r.insert(PrimoFuoco);
            }
        }
        if s.risultati.is_empty() {
            p.spawn((
                Node {
                    margin: UiRect::all(px(12)),
                    ..default()
                },
                c.testo("Nessun risultato", Peso::Medio, 17.0, TESTO_TENUE),
            ));
        }
    });
    commands.entity(sch).despawn_children().with_children(|p| {
        linea(p);
        p.spawn(Node {
            height: px(6),
            ..default()
        });
        match &s.scelto {
            Some((_, t)) => {
                p.spawn(c.testo(t.titolo.as_str(), Peso::Forte, 21.0, TESTO));
                for r in &t.righe {
                    p.spawn(c.testo(r.as_str(), Peso::Medio, 16.0, TESTO_TENUE));
                }
                if !t.nota.is_empty() {
                    p.spawn(c.testo(t.nota.as_str(), Peso::Medio, 16.0, GIALLO));
                }
                if let Some(id) = &t.manca {
                    let (detto, tasto) = match regioni.stati.get(id) {
                        Some(r) => r.racconto(),
                        None if regioni.nota.is_empty() => (
                            "Questa regione non è su questo computer e non è ancora pubblicata."
                                .into(),
                            None,
                        ),
                        None => (regioni.nota.clone(), None),
                    };
                    p.spawn(c.testo(detto, Peso::Medio, 16.0, GIALLO));
                    if let Some((nome, scarica)) = tasto {
                        let r = if scarica {
                            Richiesta::ScaricaRegione(id.clone())
                        } else {
                            Richiesta::FermaRegione(id.clone())
                        };
                        p.spawn(Node {
                            margin: UiRect::top(px(6)),
                            ..default()
                        })
                        .with_children(|p| {
                            pulsante(p, &c, nome, Comando::Chiedi(r), Veste::Primaria, true);
                        });
                    }
                }
            }
            None => {
                p.spawn(c.testo(
                    "Clicca sulla mappa o cerca un luogo.",
                    Peso::Medio,
                    16.0,
                    TESTO_TENUE,
                ));
            }
        }
        let stato = carta.stato();
        if !stato.is_empty() {
            p.spawn(c.testo(stato, Peso::Medio, 14.0, TESTO_TENUE));
        }
        p.spawn(Node {
            margin: UiRect::top(px(10)),
            ..riga(8.0)
        })
        .with_children(|p| {
            let si = s.scelto.as_ref().is_some_and(|x| x.1.si_parte);
            pulsante(
                p,
                &c,
                "Parti da qui",
                Comando::Mappa(Gesto::Parti),
                Veste::Primaria,
                si,
            );
            pulsante(
                p,
                &c,
                "Dove sono",
                Comando::Mappa(Gesto::DoveSono),
                Veste::Secondaria,
                true,
            );
        });
    });
}

/// Interruttore disegnato, senza legame con le impostazioni.
fn levetta(p: &mut Figli, si: bool) {
    p.spawn((
        Node {
            width: px(38),
            height: px(22),
            flex_shrink: 0.0,
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(if si { TESTO } else { LEVA_SPENTA }),
    ))
    .with_child((
        Node {
            position_type: PositionType::Absolute,
            width: px(16),
            height: px(16),
            top: px(3),
            left: px(if si { 19 } else { 3 }),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(if si { FONDO_PIENO } else { TESTO }),
    ));
}

// ------------------------------------------------------------------------------------------------------ disegno

/// Quanto l'immagine è più larga dello schermo per lato, secondo quanto è grande lo schermo: 9 milioni di punti al massimo.
pub fn margine(misura: Vec2) -> f32 {
    let k = (9.0e6 / (misura.x * misura.y).max(1.0)).sqrt();
    ((k - 1.0) / 2.0).clamp(0.08, 0.35)
}

/// L'immagine che c'è va ancora bene? Falso anche quando ci si avvicina al suo bordo: si ridisegna prima di arrivarci.
fn va_bene(f: &Quadro, voluto: &Quadro, misura: Vec2) -> bool {
    let resta = |c: usize, meta: f32, larga: u32| {
        let spostato = ((voluto.centro[c] - f.centro[c]) * f.scala).abs() as f32;
        larga as f32 / 2.0 - spostato > meta + (larga as f32 / 2.0 - meta) * 0.4
    };
    f.scala == voluto.scala
        && f.notte == voluto.notte
        && f.livelli == voluto.livelli
        && f.punto == voluto.punto
        && resta(0, misura.x / 2.0, f.largo)
        && resta(1, misura.y / 2.0, f.alto)
}

pub(crate) fn disegna_mappa(
    schermo: Res<Schermo>,
    carte: Res<Carte>,
    tela: Res<Tela>,
    strumenti: Res<Strumenti>,
    scelte: Res<Scelte>,
    p: Res<Puntatore>,
    sup: Query<&ComputedNode, With<Superficie>>,
    mut s: ResMut<StatoMappa>,
    mut immagini: ResMut<Assets<Image>>,
    mut strati: Query<(&Strato, &mut Node, &mut ImageNode)>,
    mut aspetta: Query<&mut Visibility, With<Aspetta>>,
) {
    let s = &mut *s;
    if !aperta(&schermo) {
        // a mappa chiusa la grande si butta via: sono decine di megabyte sulla scheda video
        if s.foto.is_some() {
            s.foto = None;
            s.lavoro = None;
        }
        return;
    }
    let (Ok(nodo), Some(carta)) = (sup.single(), carte.di(s.quale)) else {
        return;
    };
    let misura = nodo.size();
    if misura.min_element() < 8.0 || s.da_centrare {
        return;
    }
    if let Some((_, _, l)) = &mut s.lavoro
        && let Some(dati) = block_on(poll_once(l))
        && let Some((quadro, insieme, _)) = s.lavoro.take()
    {
        let i = immagini.add(immagine(quadro.largo, quadro.alto, dati));
        let f = Some(Foto {
            quadro,
            immagine: i,
        });
        if insieme {
            s.insieme = f;
        } else {
            s.foto = f;
        }
    }
    let notte = s.quale == Quale::Regione && strumenti.notte > 0.5;
    let livelli = Livelli::senza(&scelte.0.schermata.livelli_spenti);
    let m = 1.0 + 2.0 * margine(misura);
    let voluto = Quadro {
        centro: s.centro,
        scala: s.scala,
        largo: (misura.x * m) as u32,
        alto: (misura.y * m) as u32,
        notte,
        punto: tela.scala,
        livelli,
        nomi: true,
        evita: Some([strumenti.posizione[0] as f32, strumenti.posizione[2] as f32]),
    };
    if s.lavoro.is_none() {
        let [x0, x1, z0, z1] = carta.limiti();
        // la veduta d'insieme: piccola e senza scritte, sta sempre sotto
        let k = 1500.0 / (x1 - x0).max(z1 - z0);
        let insieme = Quadro {
            centro: [(x0 + x1) / 2.0, (z0 + z1) / 2.0],
            scala: k,
            largo: ((x1 - x0) * k) as u32,
            alto: ((z1 - z0) * k) as u32,
            notte,
            punto: 0.8,
            livelli,
            nomi: false,
            evita: None,
        };
        let manca = s.insieme.as_ref().is_none_or(|f| f.quadro != insieme);
        let fermo = s.da_quando > 0.16 || s.foto.is_none();
        let da_fare = if manca {
            Some((insieme, true))
        } else if fermo
            && !p.giu
            && s.foto
                .as_ref()
                .is_none_or(|f| !va_bene(&f.quadro, &voluto, misura))
            || p.giu
                && s.foto.as_ref().is_some_and(|f| {
                    f.quadro.scala == voluto.scala && !va_bene(&f.quadro, &voluto, misura)
                })
        {
            Some((voluto, false))
        } else {
            None
        };
        if let Some((q, insieme)) = da_fare {
            let (c, k) = (carta.clone(), q.clone());
            s.lavoro = Some((
                q,
                insieme,
                AsyncComputeTaskPool::get().spawn(async move {
                    let inizio = std::time::Instant::now();
                    let dati = c.disegna(&k);
                    debug!(
                        "mappa {}x{} a {:.3} punti/m in {:.0} ms",
                        k.largo,
                        k.alto,
                        k.scala,
                        inizio.elapsed().as_secs_f32() * 1000.0
                    );
                    dati
                }),
            ));
        }
    }
    // le immagini al loro posto, in punti veri
    let k = tela.scala;
    for (strato, mut n, mut i) in &mut strati {
        let f = if strato.0 { &s.foto } else { &s.insieme };
        // l'immagine nitida di prima, se troppo ingrandita o rimpicciolita, è peggio della veduta d'insieme
        let f = f
            .as_ref()
            .filter(|f| !strato.0 || (0.3..3.5).contains(&(s.scala / f.quadro.scala)));
        let Some(f) = f else {
            if i.color.alpha() > 0.0 {
                i.color = Color::NONE;
            }
            continue;
        };
        if i.image != f.immagine {
            i.image = f.immagine.clone();
        }
        if i.color != Color::WHITE {
            i.color = Color::WHITE;
        }
        let r = s.scala / f.quadro.scala;
        let (l, a) = (f64::from(f.quadro.largo) * r, f64::from(f.quadro.alto) * r);
        let x = (f.quadro.centro[0] - s.centro[0]) * s.scala + f64::from(misura.x) / 2.0 - l / 2.0;
        let y = (f.quadro.centro[1] - s.centro[1]) * s.scala + f64::from(misura.y) / 2.0 - a / 2.0;
        let v = |v: f64| px((v / f64::from(k)) as f32);
        let nuovo = (v(x.round()), v(y.round()), v(l), v(a));
        if (n.left, n.top, n.width, n.height) != nuovo {
            (n.left, n.top, n.width, n.height) = nuovo;
        }
    }
    for mut v in &mut aspetta {
        v.set_if_neq(if s.insieme.is_none() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Lunghezza "tonda" del righello (metri) che sta in `largo` punti.
pub fn tondo(scala: f64, largo: f64) -> f64 {
    [
        10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 50_000.0,
    ]
    .into_iter()
    .rfind(|m| m * scala <= largo)
    .unwrap_or(10.0)
}

/// Freccia, segnaposto, righello, coordinate, casella della ricerca.
pub(crate) fn sopra_la_mappa(
    tempo: Res<Time<Real>>,
    schermo: Res<Schermo>,
    s: Res<StatoMappa>,
    carte: Res<Carte>,
    tela: Res<Tela>,
    strumenti: Res<Strumenti>,
    icone: Res<Icone>,
    p: Res<Puntatore>,
    sup: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<Superficie>>,
    mut segni: Query<
        (
            &mut Node,
            &mut Visibility,
            &mut ImageNode,
            &mut UiTransform,
            Has<Freccia>,
        ),
        Or<(With<Freccia>, With<Spillo>)>,
    >,
    mut righello: Query<&mut Node, (With<Righello>, Without<Freccia>, Without<Spillo>)>,
    mut testi: ParamSet<(
        Query<&mut Text, With<RighelloTesto>>,
        Query<&mut Text, With<Coordinate>>,
        Query<(&mut Text, &mut TextColor), With<CasellaTesto>>,
    )>,
    mut casella: Query<&mut BorderColor, With<Casella>>,
    mut attesa: Local<f32>,
) {
    if !aperta(&schermo) {
        return;
    }
    let Ok((sopra, nodo, posto)) = sup.single() else {
        return;
    };
    let (misura, k) = (nodo.size(), tela.scala);
    for (mut n, mut v, mut i, mut t, freccia) in &mut segni {
        let dove = if freccia {
            Some([strumenti.posizione[0], strumenti.posizione[2]])
        } else {
            s.scelto.as_ref().map(|x| x.0)
        };
        let Some([x, z]) = dove.filter(|_| s.insieme.is_some()) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        v.set_if_neq(Visibility::Inherited);
        let icona = if freccia {
            &icone.freccia
        } else {
            &icone.spillo
        };
        if i.image != *icona {
            i.image = icona.clone();
        }
        let x = ((x - s.centro[0]) * s.scala) as f32 + misura.x / 2.0;
        let y = ((z - s.centro[1]) * s.scala) as f32 + misura.y / 2.0;
        // il segnaposto tocca il punto con la punta, la freccia ci sta sopra
        let (dx, dy) = if freccia { (17.0, 17.0) } else { (23.0, 44.0) };
        let nuovo = (px(x / k - dx), px(y / k - dy));
        if (n.left, n.top) != nuovo {
            (n.left, n.top) = nuovo;
        }
        if freccia {
            let r = Rot2::radians(-strumenti.angolo as f32);
            if t.rotation != r {
                t.rotation = r;
            }
        }
    }
    let punti = s.scala / f64::from(k);
    let m = tondo(punti, 150.0);
    for mut n in &mut righello {
        let l = px((m * punti) as f32);
        if n.width != l {
            n.width = l;
        }
    }
    let scrivi = |t: &mut Text, v: String| {
        if t.0 != v {
            t.0 = v;
        }
    };
    for mut t in &mut testi.p0() {
        scrivi(
            &mut t,
            if m >= 1000.0 {
                format!("{:.0} km", m / 1000.0)
            } else {
                format!("{m:.0} m")
            },
        );
    }
    for mut b in &mut casella {
        b.set_if_neq(BorderColor::all(if s.scrive { TESTO } else { NIENTE }));
    }
    let lampeggia = s.scrive && tempo.elapsed_secs().fract() < 0.55;
    for (mut t, mut c) in &mut testi.p2() {
        let vuota = s.cercato.is_empty();
        let v = match (vuota, lampeggia) {
            (true, _) => "Cerca paese, strada, luogo".to_string(),
            (false, true) => format!("{}|", s.cercato),
            (false, false) => format!("{} ", s.cercato),
        };
        scrivi(&mut t, v);
        c.set_if_neq(TextColor(if vuota { TESTO_TENUE } else { TESTO }));
    }
    // le coordinate dieci volte al secondo: cercare la strada sotto il puntatore costa
    *attesa -= tempo.delta_secs();
    if *attesa > 0.0 {
        return;
    }
    *attesa = 0.1;
    let Some(carta) = carte.di(s.quale) else {
        return;
    };
    let testo = match p.posto.filter(|_| p.sopra == Some(sopra)) {
        Some(q) => {
            let d = q - posto.translation;
            let x = s.centro[0] + f64::from(d.x) / s.scala;
            let z = s.centro[1] + f64::from(d.y) / s.scala;
            carta.sotto(x, z, punti)
        }
        None => "Trascina, rotella per ingrandire, doppio clic per partire".into(),
    };
    for mut t in &mut testi.p1() {
        scrivi(&mut t, testo.clone());
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn il_punto_sotto_il_mouse_resta_fermo() {
        let (centro, scala, sotto) = ([500.0, -300.0], 0.2, Vec2::new(240.0, -90.0));
        let mondo = |c: [f64; 2], s: f64| [c[0] + 240.0 / s, c[1] - 90.0 / s];
        let nuovo = ingrandisci(centro, scala, 0.65, sotto);
        let (a, b) = (mondo(centro, scala), mondo(nuovo, 0.65));
        assert!((a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    }

    #[test]
    fn righello() {
        assert_eq!(tondo(0.2, 150.0), 500.0);
        assert_eq!(tondo(5.0, 150.0), 20.0);
        assert_eq!(tondo(0.001, 150.0), 50_000.0);
        assert_eq!(tondo(100.0, 150.0), 10.0);
    }

    #[test]
    fn ridisegna_prima_del_bordo() {
        let misura = Vec2::new(1000.0, 800.0);
        let q = |x: f64| Quadro {
            centro: [x, 0.0],
            scala: 0.5,
            largo: 1600,
            alto: 1280,
            notte: false,
            punto: 1.0,
            livelli: Livelli::default(),
            nomi: true,
            evita: None,
        };
        // 300 punti di margine: fino a 180 va bene, poi si prepara la nuova
        assert!(va_bene(&q(0.0), &q(300.0), misura));
        assert!(!va_bene(&q(0.0), &q(400.0), misura));
        let mut notte = q(0.0);
        notte.notte = true;
        assert!(!va_bene(&q(0.0), &notte, misura));
    }

    #[test]
    fn immagine_non_troppo_grande() {
        for (l, a) in [(1530.0, 1080.0), (3060.0, 2160.0), (900.0, 720.0)] {
            let m = 1.0 + 2.0 * margine(Vec2::new(l, a));
            assert!(l * a * m * m < 10.5e6, "{l}x{a}");
        }
    }
}
