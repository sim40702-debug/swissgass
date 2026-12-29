//! I mobili dell'interfaccia: pulsanti, interruttori, scelte, cursori, tasti. Ogni pezzo legge il suo valore da
//! [`Scelte`] e lo riscrive lì: nessuno tiene una copia.

use crate::mappa::Gesto;
use crate::stato::{Pagina, Richiesta, Scelte};
use crate::tasti::Azione;
use crate::tema::*;
use crate::tocco::{Fuoco, Mossa, Premibile, Puntatore, Tatto};
use crate::voci::{Tipo, Voce};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use sg_dati::impostazioni::Impostazioni;
use sg_fisica::IdVeicolo;

/// Cosa succede quando si preme.
#[derive(Component, Clone, Debug, PartialEq)]
pub enum Comando {
    Apri(Pagina),
    Continua,
    Indietro,
    Chiedi(Richiesta),
    /// Interruttore.
    Cambia(Voce),
    Scegli(Voce, usize),
    Riassegna(Azione, usize),
    TastiDiSempre,
    Veicolo(IdVeicolo),
    /// Avanti o indietro nell'elenco di una scelta.
    Passo(Voce, i32),
    /// Garage: parte del veicolo da colorare, e la tinta (chiave di `colori::TINTE`, vuota = quella di fabbrica).
    Parte(usize),
    Tinta(&'static str),
    Mappa(Gesto),
}

/// Aspetto di un nodo che si può premere.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Veste {
    /// Voce di un elenco: si vede solo quando ci si passa sopra.
    Voce,
    Primaria,
    Secondaria,
    /// Come `Voce`, ma già in evidenza.
    Riga,
    /// Anello attorno a un disco di colore.
    Disco,
}

/// Quello scelto tra tanti.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Scelto(pub bool);

/// Un pezzo che mostra il valore di una voce (e quale posto, per le scelte).
#[derive(Component, Clone, Copy, Debug)]
pub struct Mostra(pub Voce, pub Option<usize>);

/// Parti da muovere quando il valore cambia.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Pallino(Voce, f32);
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Pieno(Voce);
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Manico(Voce);
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct ValoreDi(pub Voce);

/// Cursore da trascinare.
#[derive(Component, Clone, Copy, Debug)]
pub struct Cursore(pub Voce);

/// Testo che spiega il nodo quando ci si passa sopra; lo mostra [`Spiegazione`].
#[derive(Component, Clone, Copy, Debug)]
pub struct Spiega(pub &'static str);
#[derive(Component, Clone, Copy, Debug)]
pub struct Spiegazione(pub &'static str);

/// Entrata di una pagina: scivola al suo posto in un attimo.
#[derive(Component, Clone, Copy, Debug)]
pub struct Entra {
    pub da: Vec2,
    pub tempo: f32,
}

impl Entra {
    pub fn da(x: f32, y: f32) -> Self {
        Self {
            da: Vec2::new(x, y),
            tempo: 0.0,
        }
    }
}

pub type Figli<'a> = ChildSpawnerCommands<'a>;

pub fn riga(spazio: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: px(spazio),
        ..default()
    }
}

pub fn colonna(spazio: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(spazio),
        ..default()
    }
}

fn premi(c: Comando, veste: Veste, premibile: Premibile, nodo: Node) -> impl Bundle {
    (
        Node {
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(RAGGIO)),
            align_items: AlignItems::Center,
            ..nodo
        },
        c,
        veste,
        premibile,
        BackgroundColor(NIENTE),
        BorderColor::all(NIENTE),
    )
}

/// Pulsante con una scritta. Spento se `attivo` è falso.
pub fn pulsante(
    p: &mut Figli,
    c: &Caratteri,
    testo: &str,
    comando: Comando,
    veste: Veste,
    attivo: bool,
) -> Entity {
    let colore = if attivo { TESTO } else { TESTO_SPENTO };
    let premibile = if attivo {
        Premibile::default()
    } else {
        Premibile::spento()
    };
    let peso = if veste == Veste::Primaria {
        Peso::Forte
    } else {
        Peso::Medio
    };
    let nodo = Node {
        padding: UiRect::axes(px(20), px(10)),
        justify_content: JustifyContent::Center,
        ..default()
    };
    p.spawn(premi(comando, veste, premibile, nodo))
        .with_child(c.testo(testo, peso, NORMALE, colore))
        .id()
}

/// Riga di un menu, larga quanto l'elenco, con una nota piccola a destra (per esempio il tasto).
pub fn voce_menu(
    p: &mut Figli,
    c: &Caratteri,
    testo: &str,
    nota: &str,
    comando: Comando,
    attivo: bool,
) -> Entity {
    let premibile = if attivo {
        Premibile::default()
    } else {
        Premibile::spento()
    };
    let nodo = Node {
        width: percent(100),
        padding: UiRect::axes(px(16), px(9)),
        justify_content: JustifyContent::SpaceBetween,
        column_gap: px(20),
        ..default()
    };
    p.spawn(premi(comando, Veste::Voce, premibile, nodo))
        .with_children(|p| {
            p.spawn(c.testo(
                testo,
                Peso::Medio,
                21.0,
                if attivo { TESTO } else { TESTO_SPENTO },
            ));
            if !nota.is_empty() {
                p.spawn(c.testo(
                    nota,
                    Peso::Medio,
                    PICCOLO,
                    if attivo { TESTO_TENUE } else { TESTO_SPENTO },
                ));
            }
        })
        .id()
}

/// La voce si può cambiare con le scelte di adesso?
pub fn attiva(v: Voce, i: &Impostazioni) -> bool {
    match v {
        Voce::ScalaFissa => Voce::ScalaDinamica.leggi(i) < 0.5,
        Voce::Distanza => !i.foto.fuoco_da_solo && i.foto.apertura > 0.0,
        Voce::FuocoDaSolo => i.foto.apertura > 0.0,
        Voce::MappaRuota | Voce::MappaZoom => {
            !i.schermata.essenziale && !i.schermata.nascondi_mappa
        }
        Voce::Minimappa => !i.schermata.essenziale,
        Voce::Campo | Voce::Vibrazione => !i.schermata.meno_movimento,
        Voce::Sfocatura => {
            !i.schermata.meno_movimento
                && i.grafica
                    .acceso(sg_dati::impostazioni::Effetto::SfocaturaMovimento)
        }
        _ => true,
    }
}

/// Riga di impostazione: nome e spiegazione a sinistra, comando a destra (sotto, se è una scelta tra tante).
pub fn voce(p: &mut Figli, c: &Caratteri, v: Voce) {
    match v.tipo() {
        Tipo::Interruttore => {
            let nodo = Node {
                width: percent(100),
                padding: UiRect::axes(px(14), px(9)),
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(24),
                ..default()
            };
            p.spawn((
                premi(Comando::Cambia(v), Veste::Voce, Premibile::default(), nodo),
                Mostra(v, None),
            ))
            .with_children(|p| {
                nome_e_spiegazione(p, c, v);
                interruttore(p, v);
            });
        }
        Tipo::Cursore { .. } => {
            p.spawn(Node {
                width: percent(100),
                padding: UiRect::axes(px(16), px(11)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(24),
                ..default()
            })
            .with_children(|p| {
                nome_e_spiegazione(p, c, v);
                cursore(p, c, v);
            });
        }
        Tipo::Scelta(elenco) => {
            p.spawn(Node {
                width: percent(100),
                padding: UiRect::axes(px(16), px(11)),
                ..colonna(12.0)
            })
            .with_children(|p| {
                nome_e_spiegazione(p, c, v);
                p.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: px(8),
                    ..riga(8.0)
                })
                .with_children(|p| {
                    for (i, t) in elenco.iter().enumerate() {
                        let nodo = Node {
                            padding: UiRect::axes(px(14), px(8)),
                            min_width: px(56),
                            justify_content: JustifyContent::Center,
                            ..default()
                        };
                        p.spawn((
                            premi(
                                Comando::Scegli(v, i),
                                Veste::Secondaria,
                                Premibile::default(),
                                nodo,
                            ),
                            Mostra(v, Some(i)),
                            Scelto::default(),
                        ))
                        .with_child(c.testo(*t, Peso::Medio, 17.0, TESTO));
                    }
                });
            });
        }
    }
}

fn nome_e_spiegazione(p: &mut Figli, c: &Caratteri, v: Voce) {
    p.spawn(Node {
        flex_shrink: 1.0,
        flex_grow: 1.0,
        ..colonna(3.0)
    })
    .with_children(|p| {
        p.spawn((
            c.testo(v.nome(), Peso::Medio, NORMALE, TESTO),
            Mostra(v, None),
        ));
        p.spawn(c.testo(v.spiegazione(), Peso::Medio, PICCOLO, TESTO_TENUE));
    });
}

/// Interruttore piccolo, per le griglie fitte: la spiegazione appare in fondo quando ci si passa sopra.
pub fn voce_fitta(p: &mut Figli, c: &Caratteri, v: Voce) {
    let nodo = Node {
        width: percent(49.4),
        padding: UiRect::axes(px(14), px(7)),
        justify_content: JustifyContent::SpaceBetween,
        column_gap: px(12),
        ..default()
    };
    p.spawn((
        premi(Comando::Cambia(v), Veste::Voce, Premibile::default(), nodo),
        Mostra(v, None),
        Spiega(v.spiegazione()),
    ))
    .with_children(|p| {
        p.spawn(c.testo(v.nome(), Peso::Medio, 17.0, TESTO));
        interruttore(p, v);
    });
}

const LEVA: [f32; 2] = [46.0, 26.0];
/// Interruttore spento.
pub const LEVA_SPENTA: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

fn interruttore(p: &mut Figli, v: Voce) {
    p.spawn((
        Node {
            width: px(LEVA[0]),
            height: px(LEVA[1]),
            flex_shrink: 0.0,
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(LEVA_SPENTA),
        Pallino(v, -1.0),
    ))
    .with_child((
        Node {
            position_type: PositionType::Absolute,
            width: px(LEVA[1] - 6.0),
            height: px(LEVA[1] - 6.0),
            top: px(3),
            left: px(3),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(TESTO),
    ));
}

const LARGO_CURSORE: f32 = 280.0;

fn cursore(p: &mut Figli, c: &Caratteri, v: Voce) {
    p.spawn(Node {
        flex_shrink: 0.0,
        ..riga(16.0)
    })
    .with_children(|p| {
        guida(p, v, px(LARGO_CURSORE));
        p.spawn(Node {
            width: px(88),
            justify_content: JustifyContent::End,
            ..default()
        })
        .with_child((
            c.testo("", Peso::Medio, NORMALE, TESTO),
            TextLayout::no_wrap(),
            ValoreDi(v),
        ));
    });
}

/// La barra di un cursore con il suo manico.
fn guida(p: &mut Figli, v: Voce, largo: Val) {
    p.spawn((
        Node {
            width: largo,
            height: px(34),
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            padding: UiRect::horizontal(px(10)),
            border_radius: BorderRadius::all(px(RAGGIO)),
            ..default()
        },
        Cursore(v),
        Mostra(v, None),
        Premibile::default(),
        BorderColor::all(NIENTE),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: percent(100),
                height: px(6),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(SUPERFICIE_VIVA),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    height: percent(100),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(ROSSO),
                Pieno(v),
            ));
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(20),
                    height: px(20),
                    top: px(-7),
                    margin: UiRect::left(px(-10)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(TESTO),
                Manico(v),
            ));
        });
    });
}

/// Voce per i pannelli stretti: nome e valore sopra, comando sotto. Le scelte lunghe si scorrono con due frecce.
pub fn voce_stretta(p: &mut Figli, c: &Caratteri, v: Voce) {
    let nome = |p: &mut Figli| {
        p.spawn((c.testo(v.nome(), Peso::Medio, 17.0, TESTO), Mostra(v, None)));
    };
    let sopra = Node {
        width: percent(100),
        justify_content: JustifyContent::SpaceBetween,
        ..riga(8.0)
    };
    match v.tipo() {
        Tipo::Interruttore => {
            let nodo = Node {
                width: percent(100),
                padding: UiRect::axes(px(8), px(6)),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            };
            p.spawn((
                premi(Comando::Cambia(v), Veste::Voce, Premibile::default(), nodo),
                Mostra(v, None),
            ))
            .with_children(|p| {
                nome(p);
                interruttore(p, v);
            });
        }
        Tipo::Cursore { .. } => {
            p.spawn(Node {
                width: percent(100),
                ..colonna(0.0)
            })
            .with_children(|p| {
                p.spawn(Node {
                    padding: UiRect::new(px(10), px(10), px(6), px(0)),
                    ..sopra
                })
                .with_children(|p| {
                    nome(p);
                    p.spawn((
                        c.testo("", Peso::Medio, 17.0, TESTO_TENUE),
                        TextLayout::no_wrap(),
                        ValoreDi(v),
                    ));
                });
                guida(p, v, percent(100));
            });
        }
        Tipo::Scelta(_) => {
            p.spawn(Node {
                padding: UiRect::new(px(10), px(2), px(6), px(6)),
                ..sopra
            })
            .with_children(|p| {
                nome(p);
                p.spawn(riga(2.0)).with_children(|p| {
                    for (t, passo) in [("‹", -1), ("›", 1)] {
                        if passo == 1 {
                            p.spawn(Node {
                                width: px(150),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_child((
                                c.testo("", Peso::Medio, 16.0, TESTO_TENUE),
                                TextLayout::no_wrap(),
                                ValoreDi(v),
                            ));
                        }
                        let nodo = Node {
                            width: px(34),
                            height: px(34),
                            justify_content: JustifyContent::Center,
                            ..default()
                        };
                        p.spawn(premi(
                            Comando::Passo(v, passo),
                            Veste::Secondaria,
                            Premibile::default(),
                            nodo,
                        ))
                        .with_child(c.testo(t, Peso::Forte, 20.0, TESTO));
                    }
                });
            });
        }
    }
}

pub fn titoletto_stretto(p: &mut Figli, c: &Caratteri, t: &str) {
    p.spawn((
        Node {
            margin: UiRect::new(px(10), px(10), px(12), px(2)),
            ..default()
        },
        c.testo(t.to_uppercase(), Peso::Forte, 13.0, TESTO_TENUE),
    ));
}

/// Un tasto della tastiera disegnato.
pub fn tasto(p: &mut Figli, c: &Caratteri, nome: &str) {
    p.spawn((
        Node {
            padding: UiRect::axes(px(9), px(3)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(5)),
            min_width: px(30),
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(SUPERFICIE_VIVA),
        BorderColor::all(LINEA),
    ))
    .with_child((
        c.testo(nome, Peso::Medio, PICCOLO, TESTO),
        TextLayout::no_wrap(),
    ));
}

/// Titolo di un gruppo.
pub fn titoletto(p: &mut Figli, c: &Caratteri, t: &str) {
    p.spawn((
        Node {
            margin: UiRect::new(px(16), px(16), px(20), px(6)),
            ..default()
        },
        c.testo(t.to_uppercase(), Peso::Forte, 14.0, TESTO_TENUE),
    ));
}

pub fn linea(p: &mut Figli) {
    p.spawn((
        Node {
            width: percent(100),
            // un punto anche sugli schermi piccoli, dove le misure si riducono
            height: px(1.3),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(LINEA),
    ));
}

// ------------------------------------------------------------------------------------------------------ sistemi

fn verso(a: Color, b: Color, k: f32) -> Color {
    let (x, y) = (a.to_srgba(), b.to_srgba());
    let d = (x - y)
        .to_f32_array()
        .iter()
        .fold(0f32, |m, v| m.max(v.abs()));
    if d < 0.004 {
        b
    } else {
        Color::Srgba(x + (y - x) * k)
    }
}

/// Colori di fondo e bordo secondo come il nodo è toccato: cambiano in un decimo di secondo.
pub(crate) fn vesti(
    tempo: Res<Time<Real>>,
    mut nodi: Query<(
        &Tatto,
        &Premibile,
        Option<&Veste>,
        Option<&Scelto>,
        Option<&mut BackgroundColor>,
        &mut BorderColor,
    )>,
) {
    let k = 1.0 - (-tempo.delta_secs() * 22.0).exp();
    for (t, p, veste, scelto, fondo, mut bordo) in &mut nodi {
        let vivo = (t.sopra || t.fuoco) && p.attivo;
        if let (Some(veste), Some(mut fondo)) = (veste, fondo) {
            let scelto = scelto.is_some_and(|s| s.0);
            let voluto = match (veste, vivo) {
                (Veste::Disco, _) if scelto => TESTO,
                (Veste::Disco, false) => NIENTE,
                (Veste::Disco, true) => TESTO_SPENTO,
                _ if scelto => {
                    if vivo {
                        ROSSO_VIVO
                    } else {
                        ROSSO
                    }
                }
                (Veste::Voce, false) => NIENTE,
                (Veste::Voce, true) => SUPERFICIE_VIVA,
                (Veste::Primaria, _) if !p.attivo => SUPERFICIE,
                (Veste::Primaria, false) => ROSSO,
                (Veste::Primaria, true) => ROSSO_VIVO,
                (Veste::Secondaria | Veste::Riga, false) => SUPERFICIE,
                (Veste::Secondaria | Veste::Riga, true) => SUPERFICIE_VIVA,
            };
            // premuto: subito, così si sente la risposta
            let c = if t.giu {
                voluto
            } else {
                verso(fondo.0, voluto, k)
            };
            fondo.set_if_neq(BackgroundColor(c));
        }
        let b = if t.fuoco { TESTO } else { NIENTE };
        bordo.set_if_neq(BorderColor::all(b));
    }
}

/// Riporta nei pezzi i valori di adesso.
pub(crate) fn aggiorna_valori(
    scelte: Res<Scelte>,
    nuovi: Query<(), Added<Mostra>>,
    mut mostra: Query<(
        &Mostra,
        Option<&mut Scelto>,
        Option<&mut Premibile>,
        Option<&mut TextColor>,
    )>,
    mut pieni: Query<(&Pieno, &mut Node), Without<Manico>>,
    mut manici: Query<(&Manico, &mut Node, &mut BackgroundColor), Without<Pieno>>,
    mut valori: Query<(&ValoreDi, &mut Text)>,
) {
    if !scelte.is_changed() && nuovi.is_empty() {
        return;
    }
    let i = &scelte.0;
    for (m, scelto, premibile, colore) in &mut mostra {
        let v = m.0.leggi(i);
        let si = attiva(m.0, i);
        if let (Some(mut s), Some(posto)) = (scelto, m.1) {
            s.set_if_neq(Scelto(v as usize == posto));
        }
        if let Some(mut p) = premibile
            && p.attivo != si
        {
            p.attivo = si;
            p.con_le_frecce = si;
        }
        if let Some(mut c) = colore {
            c.set_if_neq(TextColor(if si { TESTO } else { TESTO_SPENTO }));
        }
    }
    let parte = |v: Voce| match v.tipo() {
        Tipo::Cursore { min, max, .. } => (v.leggi(i) - min) / (max - min) * 100.0,
        _ => 0.0,
    };
    for (p, mut n) in &mut pieni {
        n.width = percent(if attiva(p.0, i) { parte(p.0) } else { 0.0 });
    }
    for (m, mut n, mut c) in &mut manici {
        n.left = percent(parte(m.0));
        c.0 = if attiva(m.0, i) { TESTO } else { TESTO_SPENTO };
    }
    for (v, mut t) in &mut valori {
        t.0 = v.0.testo(v.0.leggi(i));
    }
}

/// Le levette degli interruttori scorrono al nuovo posto.
pub(crate) fn muovi_levette(
    tempo: Res<Time<Real>>,
    scelte: Res<Scelte>,
    mut leve: Query<(&mut Pallino, &mut BackgroundColor, &Children)>,
    mut nodi: Query<(&mut Node, &mut BackgroundColor), Without<Pallino>>,
) {
    let k = 1.0 - (-tempo.delta_secs() * 20.0).exp();
    for (mut p, mut c, figli) in &mut leve {
        let voluto = if p.0.leggi(&scelte.0) > 0.5 { 1.0 } else { 0.0 };
        if p.1 == voluto {
            continue;
        }
        let t = if p.1 < 0.0 || (voluto - p.1).abs() < 0.01 {
            voluto
        } else {
            p.1 + (voluto - p.1) * k
        };
        p.1 = t;
        c.0 = verso(LEVA_SPENTA, TESTO, t);
        for f in figli {
            if let Ok((mut n, mut c)) = nodi.get_mut(*f) {
                n.left = px(3.0 + (LEVA[0] - LEVA[1]) * t);
                c.0 = verso(TESTO, FONDO.with_alpha(1.0), t);
            }
        }
    }
}

/// Trascinamento dei cursori e frecce sinistra / destra su quello a fuoco.
pub(crate) fn trascina(
    p: Res<Puntatore>,
    fuoco: Res<Fuoco>,
    mut mosse: MessageReader<Mossa>,
    cursori: Query<(&Cursore, &ComputedNode, &UiGlobalTransform, &Premibile)>,
    mut scelte: ResMut<Scelte>,
) {
    let mut nuovo: Option<(Voce, f32)> = None;
    if p.giu
        && let Some(q) = p.posto
        && let Some((c, n, t, vivo)) = p.preso.and_then(|e| cursori.get(e).ok())
        && vivo.attivo
        && let Tipo::Cursore { min, max, .. } = c.0.tipo()
    {
        let dentro = n.size().x
            - n.padding.min_inset.x
            - n.padding.max_inset.x
            - n.border.min_inset.x
            - n.border.max_inset.x;
        let x = (q.x - t.translation.x) / dentro.max(1.0) + 0.5;
        nuovo = Some((c.0, min + (max - min) * x.clamp(0.0, 1.0)));
    }
    for m in mosse.read() {
        let verso = match m {
            Mossa::Sinistra => -1.0,
            Mossa::Destra => 1.0,
            _ => continue,
        };
        if fuoco.tastiera
            && let Some((c, _, _, vivo)) = fuoco.chi.and_then(|e| cursori.get(e).ok())
            && vivo.attivo
            && let Tipo::Cursore { passo, .. } = c.0.tipo()
        {
            nuovo = Some((c.0, c.0.leggi(&scelte.0) + verso * passo));
        }
    }
    if let Some((v, x)) = nuovo {
        cambia(&mut scelte, v, x);
    }
}

/// Scrive una voce solo se cambia davvero: chi guarda `Scelte` non deve lavorare per niente.
pub(crate) fn cambia(scelte: &mut ResMut<Scelte>, v: Voce, x: f32) {
    let mut nuove = scelte.0.clone();
    v.scrivi(&mut nuove, x);
    if nuove != scelte.0 {
        scelte.0 = nuove;
    }
}

pub(crate) fn spiega(
    p: Res<Puntatore>,
    fuoco: Res<Fuoco>,
    con: Query<&Spiega>,
    mut testi: Query<(&Spiegazione, &mut Text)>,
) {
    let chi = if fuoco.tastiera { fuoco.chi } else { p.sopra };
    let s = chi.and_then(|e| con.get(e).ok()).map(|s| s.0);
    for (normale, mut t) in &mut testi {
        let v = s.unwrap_or(normale.0);
        if t.0 != v {
            t.0 = v.into();
        }
    }
}

pub(crate) fn entra(
    tempo: Res<Time<Real>>,
    scelte: Res<Scelte>,
    mut nodi: Query<(&mut Entra, &mut UiTransform)>,
) {
    for (mut e, mut t) in &mut nodi {
        if e.tempo >= 1.0 {
            continue;
        }
        e.tempo = if scelte.0.schermata.meno_movimento {
            1.0
        } else {
            (e.tempo + tempo.delta_secs().min(0.05) / 0.18).min(1.0)
        };
        let k = (1.0 - e.tempo).powi(3);
        t.translation = Val2::px(e.da.x * k, e.da.y * k);
    }
}
