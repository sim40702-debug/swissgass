//! Le schermate: menu di pausa, impostazioni, comandi, attribuzioni, garage, risultato del benchmark, caricamento.
//! Quando la pagina cambia si smonta quella vecchia e si monta quella nuova; i valori li tengono aggiornati i pezzi di
//! `elementi.rs`.

use crate::colori;
use crate::elementi::*;
use crate::stato::*;
use crate::tasti::{Azione, Etichette, Tastiera};
use crate::tema::*;
use crate::tocco::{Ferma, Fuoco, Premibile, PrimoFuoco, Scorre, Tatto};
use crate::voci::gruppi;
use bevy::prelude::*;
use sg_fisica::{IdVeicolo, ORDINE};

#[derive(Component)]
pub(crate) struct PaginaAperta;

/// Azione che aspetta un tasto nuovo.
#[derive(Resource, Default)]
pub struct Attende(pub Option<(Azione, usize)>);

pub(crate) struct Attrezzi<'a> {
    pub c: &'a Caratteri,
    pub tasti: &'a Tastiera,
    pub nomi: &'a Etichette,
    pub novita: &'a Aggiornamento,
    pub risultato: &'a Risultato,
    pub monti: Handle<Image>,
    /// C'è un gamepad collegato.
    pub gamepad: bool,
}

pub(crate) fn monta(
    schermo: Res<Schermo>,
    mut prima: Local<Option<Pagina>>,
    vecchie: Query<Entity, With<PaginaAperta>>,
    (c, tasti, nomi, novita, risultato, monti): (
        Res<Caratteri>,
        Res<Tastiera>,
        Res<Etichette>,
        Res<Aggiornamento>,
        Res<Risultato>,
        Res<Monti>,
    ),
    mut fuoco: ResMut<Fuoco>,
    mut attende: ResMut<Attende>,
    pad: Query<&Gamepad>,
    mut avvisi: ResMut<Avvisi>,
    mut commands: Commands,
) {
    let p = schermo.pagina();
    if *prima == Some(p) {
        return;
    }
    let da_scheda = matches!(
        (*prima, p),
        (Some(Pagina::Impostazioni(_)), Pagina::Impostazioni(_))
    );
    *prima = Some(p);
    for e in &vecchie {
        commands.entity(e).despawn();
    }
    fuoco.chi = None;
    attende.0 = None;
    // gli avvisi della guida non restano sopra i menu
    if p != Pagina::Guida {
        avvisi.coda.clear();
    }
    let a = Attrezzi {
        c: &c,
        tasti: &tasti,
        nomi: &nomi,
        novita: &novita,
        risultato: &risultato,
        monti: monti.0.clone(),
        gamepad: !pad.is_empty(),
    };
    match p {
        Pagina::Guida => {}
        Pagina::Caricamento => caricamento(&mut commands, &a),
        Pagina::Menu => menu(&mut commands, &a),
        Pagina::Impostazioni(s) => impostazioni(&mut commands, &a, s, !da_scheda),
        Pagina::Comandi => comandi(&mut commands, &a),
        Pagina::Attribuzioni => attribuzioni(&mut commands, &a),
        Pagina::Garage => garage(&mut commands, &a),
        Pagina::Foto => crate::foto::monta(&mut commands, &a),
        Pagina::Aggiornamenti => aggiornamenti(&mut commands, &a),
        Pagina::Esito => esito(&mut commands, &a),
        Pagina::Mappa => crate::mappa::grande::monta(&mut commands, &a),
        Pagina::Cantone => crate::mappa::cantone::monta(&mut commands, &a),
    }
}

/// Radice di una pagina: copre tutto lo schermo.
pub(crate) fn radice(nodo: Node, fondo: Color) -> impl Bundle {
    (
        PaginaAperta,
        Ferma,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..nodo
        },
        BackgroundColor(fondo),
        GlobalZIndex(40),
    )
}

/// Pannello laterale scuro; il resto dello schermo lascia vedere la scena.
fn laterale(largo: f32) -> impl Bundle {
    (
        Node {
            width: px(largo),
            max_width: percent(100),
            height: percent(100),
            padding: UiRect::axes(px(40), px(34)),
            flex_shrink: 0.0,
            ..colonna(0.0)
        },
        BackgroundColor(FONDO),
        Entra::da(-26.0, 0.0),
    )
}

pub(crate) fn marchio(p: &mut Figli, c: &Caratteri, misura: f32) {
    p.spawn(Node::default()).with_children(|p| {
        p.spawn(c.testo("SWISS", Peso::Forte, misura, TESTO));
        p.spawn(c.testo("GASS", Peso::Forte, misura, ROSSO_VIVO));
    });
}

/// Titolo di una pagina.
fn titolo(p: &mut Figli, c: &Caratteri, t: &str) {
    p.spawn((
        Node {
            margin: UiRect::new(px(16), px(0), px(0), px(14)),
            ..default()
        },
        c.testo(t, Peso::Forte, TITOLO, TESTO),
    ));
}

/// Contenuto che scorre se non ci sta.
fn scorre() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            ..colonna(0.0)
        },
        Scorre,
    )
}

/// Riga in fondo con i tasti che servono qui.
fn piede(p: &mut Figli, c: &Caratteri, voci: &[(&str, &str)]) {
    p.spawn(Node {
        margin: UiRect::new(px(16), px(0), px(18), px(0)),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|p| piede_breve(p, c, voci));
}

/// Tasti e a cosa servono, in fila.
pub(crate) fn piede_breve(p: &mut Figli, c: &Caratteri, voci: &[(&str, &str)]) {
    p.spawn(riga(22.0)).with_children(|p| {
        for (k, t) in voci {
            p.spawn(riga(8.0)).with_children(|p| {
                tasto(p, c, k);
                p.spawn(c.testo(*t, Peso::Medio, PICCOLO, TESTO_TENUE));
            });
        }
    });
}

// ------------------------------------------------------------------------------------------------------ menu

fn menu(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    let tasto = |x: Azione| a.nomi.nome_primo(a.tasti, x);
    commands
        .spawn(radice(Node::default(), Color::BLACK.with_alpha(0.35)))
        .with_children(|p| {
            p.spawn(laterale(440.0)).with_children(|p| {
                p.spawn(Node {
                    margin: UiRect::new(px(16), px(0), px(0), px(22)),
                    ..colonna(0.0)
                })
                .with_children(|p| marchio(p, c, TITOLO));
                p.spawn(scorre()).with_children(|p| {
                    let primo = voce_menu(p, c, "Continua", "Esc", Comando::Continua, true);
                    p.commands().entity(primo).insert(PrimoFuoco);
                    stacco(p);
                    let apri = Comando::Apri;
                    voce_menu(
                        p,
                        c,
                        "Mappa",
                        &tasto(Azione::Mappa),
                        apri(Pagina::Mappa),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Ticino",
                        &tasto(Azione::Cantone),
                        apri(Pagina::Cantone),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Garage",
                        &tasto(Azione::Garage),
                        apri(Pagina::Garage),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Impostazioni",
                        "",
                        apri(Pagina::Impostazioni(Scheda::Grafica)),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Modalità foto",
                        &tasto(Azione::Foto),
                        apri(Pagina::Foto),
                        true,
                    );
                    // il cielo si cambia al volo: dietro il menu si vede subito
                    p.spawn(Node {
                        width: percent(100),
                        padding: UiRect::new(px(6), px(6), px(10), px(4)),
                        ..colonna(0.0)
                    })
                    .with_children(|p| {
                        voce_stretta(p, c, crate::voci::Voce::Ora);
                        voce_stretta(p, c, crate::voci::Voce::Meteo);
                    });
                    stacco(p);
                    voce_menu(
                        p,
                        c,
                        "Benchmark",
                        "3 minuti",
                        Comando::Chiedi(Richiesta::Benchmark),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Misura della scheda video",
                        "5 minuti",
                        Comando::Chiedi(Richiesta::MisuraScheda),
                        true,
                    );
                    voce_menu(
                        p,
                        c,
                        "Comandi",
                        &tasto(Azione::Comandi),
                        apri(Pagina::Comandi),
                        true,
                    );
                    voce_menu(p, c, "Attribuzioni", "", apri(Pagina::Attribuzioni), true);
                    voce_menu(
                        p,
                        c,
                        "Aggiornamenti",
                        &a.novita.nota(),
                        apri(Pagina::Aggiornamenti),
                        true,
                    );
                    stacco(p);
                    voce_menu(p, c, "Esci", "", Comando::Chiedi(Richiesta::Esci), true);
                });
                p.spawn(Node {
                    margin: UiRect::new(px(16), px(16), px(16), px(0)),
                    justify_content: JustifyContent::SpaceBetween,
                    ..riga(0.0)
                })
                .with_children(|p| {
                    p.spawn(c.testo(
                        concat!("Versione ", env!("CARGO_PKG_VERSION")),
                        Peso::Medio,
                        PICCOLO,
                        TESTO_TENUE,
                    ));
                });
            });
        });
}

fn stacco(p: &mut Figli) {
    p.spawn(Node {
        width: percent(100),
        padding: UiRect::axes(px(16), px(9)),
        ..default()
    })
    .with_children(linea);
}

// ------------------------------------------------------------------------------------------------------ impostazioni

fn impostazioni(commands: &mut Commands, a: &Attrezzi, s: Scheda, entra: bool) {
    let c = a.c;
    commands.spawn(radice(Node::default(), NIENTE)).with_children(|p| {
        let mut pannello = p.spawn(laterale(1040.0));
        if !entra {
            pannello.insert(Entra { da: Vec2::ZERO, tempo: 1.0 });
        }
        pannello.with_children(|p| {
            titolo(p, c, "Impostazioni");
            p.spawn(Node {
                margin: UiRect::new(px(2), px(0), px(0), px(6)),
                flex_wrap: FlexWrap::Wrap,
                ..riga(6.0)
            })
            .with_children(|p| {
                for t in Scheda::TUTTE {
                    let e = pulsante(p, c, t.nome(), Comando::Apri(Pagina::Impostazioni(t)), Veste::Voce, true);
                    p.commands().entity(e).insert(Scelto(t == s));
                }
            });
            p.spawn(scorre()).with_children(|p| {
                if s == Scheda::Tasti {
                    righe_tasti(p, a);
                }
                for g in gruppi(s) {
                    titoletto(p, c, g.titolo);
                    if g.fitto {
                        p.spawn(Node {
                            width: percent(100),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            justify_content: JustifyContent::SpaceBetween,
                            row_gap: px(2),
                            ..default()
                        })
                        .with_children(|p| {
                            for v in &g.voci {
                                voce_fitta(p, c, *v);
                            }
                        });
                        let fermo = "Passa sopra un effetto per sapere cosa fa. Quelli spenti non costano niente.";
                        p.spawn((
                            Node {
                                margin: UiRect::axes(px(16), px(8)),
                                ..default()
                            },
                            c.testo(fermo, Peso::Medio, PICCOLO, TESTO_TENUE),
                            Spiegazione(fermo),
                        ));
                    } else {
                        for v in &g.voci {
                            voce(p, c, *v);
                        }
                    }
                }
            });
            piede(p, c, &[("Esc", "indietro"), ("Q", "scheda prima"), ("E", "scheda dopo")]);
        });
    });
}

/// Il nome del tasto dentro la sua casella.
#[derive(Component, Clone, Copy)]
pub(crate) struct NomeTasto(Azione, usize);

fn righe_tasti(p: &mut Figli, a: &Attrezzi) {
    let c = a.c;
    for (i, x) in Azione::TUTTE.into_iter().enumerate() {
        if i == 0 {
            titoletto(p, c, "Guida");
        } else if i == Azione::DI_GUIDA {
            titoletto(p, c, "Schermate e altro");
        }
        p.spawn(Node {
            width: percent(100),
            padding: UiRect::axes(px(16), px(4)),
            justify_content: JustifyContent::SpaceBetween,
            ..riga(24.0)
        })
        .with_children(|p| {
            p.spawn(colonna(1.0)).with_children(|p| {
                p.spawn(c.testo(x.nome(), Peso::Medio, NORMALE, TESTO));
                p.spawn(c.testo(x.spiegazione(), Peso::Medio, PICCOLO, TESTO_TENUE));
            });
            p.spawn(Node {
                flex_shrink: 0.0,
                ..riga(8.0)
            })
            .with_children(|p| {
                for posto in 0..2 {
                    p.spawn((
                        Node {
                            width: px(180),
                            height: px(42),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(RAGGIO)),
                            ..default()
                        },
                        BackgroundColor(SUPERFICIE),
                        BorderColor::all(NIENTE),
                        Veste::Secondaria,
                        Premibile::default(),
                        Comando::Riassegna(x, posto),
                    ))
                    .with_child((
                        c.testo("", Peso::Medio, 17.0, TESTO),
                        TextLayout::no_wrap(),
                        NomeTasto(x, posto),
                    ));
                }
            });
        });
    }
    p.spawn(Node {
        margin: UiRect::new(px(16), px(0), px(22), px(8)),
        ..default()
    })
    .with_children(|p| {
        pulsante(
            p,
            c,
            "Rimetti i tasti di sempre",
            Comando::TastiDiSempre,
            Veste::Secondaria,
            true,
        );
    });
}

pub(crate) fn mostra_tasti(
    t: Res<Tastiera>,
    e: Res<Etichette>,
    attende: Res<Attende>,
    nuovi: Query<(), Added<NomeTasto>>,
    mut nomi: Query<(&NomeTasto, &mut Text, &mut TextColor)>,
) {
    if !t.is_changed() && !attende.is_changed() && nuovi.is_empty() {
        return;
    }
    for (n, mut testo, mut colore) in &mut nomi {
        let (s, c) = if attende.0 == Some((n.0, n.1)) {
            ("Premi un tasto".to_string(), GIALLO)
        } else {
            match t.tasti(n.0)[n.1] {
                Some(k) => (e.nome(k), TESTO),
                None => ("—".into(), TESTO_SPENTO),
            }
        };
        testo.0 = s;
        colore.0 = c;
    }
}

// ------------------------------------------------------------------------------------------------------ comandi

/// Bottoni del gamepad (nomi Xbox; tra parentesi quelli PlayStation dove cambiano) e a cosa servono.
const GAMEPAD: &[(&[&str], &str)] = &[
    (&["RT"], "Gas"),
    (&["LT"], "Freno davanti"),
    (&["A (croce)"], "Freno dietro; nei menu: conferma"),
    (&["Levetta sinistra"], "Sterzo; nei menu: ci si sposta"),
    (
        &["Levetta destra"],
        "Peso del pilota: indietro impenna, avanti stoppie",
    ),
    (
        &["RB", "LB"],
        "Peso indietro, peso in avanti; nelle impostazioni: cambia scheda",
    ),
    (
        &["Y (triangolo)"],
        "Cambia telecamera; in modalità foto: scatta",
    ),
    (
        &["X (quadrato)"],
        "Mappa impennate; in modalità foto: nascondi il pannello",
    ),
    (&["B (cerchio)"], "Nei menu: indietro"),
    (&["Select"], "Torna sulla strada"),
    (&["Start"], "Apre e chiude il menu"),
];

fn elenco_gamepad(p: &mut Figli, c: &Caratteri) {
    titoletto(p, c, "Con il gamepad");
    for (bottoni, cosa) in GAMEPAD {
        p.spawn(Node {
            width: percent(100),
            padding: UiRect::axes(px(16), px(5)),
            ..riga(24.0)
        })
        .with_children(|p| {
            p.spawn(Node {
                width: px(250),
                flex_shrink: 0.0,
                ..riga(6.0)
            })
            .with_children(|p| {
                for b in *bottoni {
                    tasto(p, c, b);
                }
            });
            p.spawn(c.testo(*cosa, Peso::Medio, NORMALE, TESTO));
        });
    }
}

fn comandi(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn(radice(Node::default(), Color::BLACK.with_alpha(0.35)))
        .with_children(|p| {
            p.spawn(laterale(860.0)).with_children(|p| {
                titolo(p, c, "Comandi");
                p.spawn(scorre()).with_children(|p| {
                    // con un gamepad in mano interessa prima quello
                    if a.gamepad {
                        elenco_gamepad(p, c);
                    }
                    for (i, x) in Azione::TUTTE.into_iter().enumerate() {
                        if i == 0 {
                            titoletto(p, c, "Guida");
                        } else if i == Azione::DI_GUIDA {
                            titoletto(p, c, "Schermate e altro");
                        }
                        p.spawn(Node {
                            width: percent(100),
                            padding: UiRect::axes(px(16), px(5)),
                            ..riga(24.0)
                        })
                        .with_children(|p| {
                            p.spawn(Node {
                                width: px(250),
                                flex_shrink: 0.0,
                                ..riga(6.0)
                            })
                            .with_children(|p| {
                                for k in a.tasti.tasti(x).into_iter().flatten() {
                                    tasto(p, c, &a.nomi.nome(k));
                                }
                            });
                            p.spawn(colonna(0.0)).with_children(|p| {
                                p.spawn(c.testo(x.nome(), Peso::Medio, NORMALE, TESTO));
                                p.spawn(c.testo(
                                    x.spiegazione(),
                                    Peso::Medio,
                                    PICCOLO,
                                    TESTO_TENUE,
                                ));
                            });
                        });
                    }
                    if !a.gamepad {
                        elenco_gamepad(p, c);
                    }
                });
                p.spawn(Node {
                    margin: UiRect::new(px(16), px(0), px(18), px(0)),
                    ..riga(10.0)
                })
                .with_children(|p| {
                    let e = pulsante(p, c, "Chiudi", Comando::Indietro, Veste::Primaria, true);
                    p.commands().entity(e).insert(PrimoFuoco);
                    let tasti = Comando::Apri(Pagina::Impostazioni(Scheda::Tasti));
                    pulsante(p, c, "Cambia i tasti", tasti, Veste::Secondaria, true);
                });
            });
        });
}

// ------------------------------------------------------------------------------------------------------ attribuzioni

const FONTI: &[(&str, &[&str])] = &[
    (
        "Strade, case, boschi, acque, nomi",
        &[
            "© OpenStreetMap contributors",
            "Dati con licenza ODbL 1.0: openstreetmap.org/copyright",
        ],
    ),
    (
        "Montagne, quote, fotografie aeree",
        &[
            "© swisstopo, Ufficio federale di topografia",
            "Dati geografici liberi: swisstopo.admin.ch",
        ],
    ),
    (
        "Materiali delle superfici",
        &[
            "Poly Haven (polyhaven.com) e ambientCG (ambientcg.com), licenza CC0",
            "Autori e pagine di ogni materiale: file ASSET_LICENZE.md",
        ],
    ),
    (
        "Caratteri",
        &[
            "Inter Display, The Inter Project Authors, SIL Open Font License 1.1",
            "Liberation Serif, Red Hat, SIL Open Font License 1.1",
        ],
    ),
    (
        "Programma",
        &["Motore Bevy (bevy.org) e librerie Rust libere, licenze MIT e Apache 2.0"],
    ),
];

fn attribuzioni(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn(radice(Node::default(), Color::BLACK.with_alpha(0.35)))
        .with_children(|p| {
            p.spawn(laterale(860.0)).with_children(|p| {
                titolo(p, c, "Attribuzioni");
                p.spawn(scorre()).with_children(|p| {
                    for (t, righe) in FONTI {
                        titoletto(p, c, t);
                        for (i, r) in righe.iter().enumerate() {
                            let (m, k) = if i == 0 {
                                (NORMALE, TESTO)
                            } else {
                                (PICCOLO, TESTO_TENUE)
                            };
                            p.spawn((
                                Node {
                                    margin: UiRect::axes(px(16), px(2)),
                                    ..default()
                                },
                                c.testo(*r, Peso::Medio, m, k),
                            ));
                        }
                    }
                });
                p.spawn(Node {
                    margin: UiRect::new(px(16), px(0), px(18), px(0)),
                    ..default()
                })
                .with_children(|p| {
                    let e = pulsante(p, c, "Chiudi", Comando::Indietro, Veste::Primaria, true);
                    p.commands().entity(e).insert(PrimoFuoco);
                });
            });
        });
}

// ------------------------------------------------------------------------------------------------------ risultato

fn esito(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn(radice(Node::default(), Color::BLACK.with_alpha(0.35)))
        .with_children(|p| {
            p.spawn(laterale(980.0)).with_children(|p| {
                titolo(p, c, "Risultato");
                let colonne = |p: &mut Figli, v: [String; 5], k: Color, peso: Peso| {
                    p.spawn(Node {
                        width: percent(100),
                        padding: UiRect::axes(px(16), px(7)),
                        ..riga(10.0)
                    })
                    .with_children(|p| {
                        for (i, t) in v.into_iter().enumerate() {
                            p.spawn(Node {
                                width: px(if i == 0 { 440 } else { 100 }),
                                flex_shrink: 0.0,
                                justify_content: if i == 0 {
                                    JustifyContent::Start
                                } else {
                                    JustifyContent::End
                                },
                                ..default()
                            })
                            .with_child(c.testo(t, peso, 17.0, k));
                        }
                    });
                };
                let testa = ["Prova", "FPS", "Media", "Lenti (99°)", "Blocchi"].map(String::from);
                colonne(p, testa, TESTO_TENUE, Peso::Medio);
                p.spawn(scorre()).with_children(|p| {
                    for r in &a.risultato.righe {
                        linea(p);
                        let v = [
                            r.nome.clone(),
                            format!("{:.0}", r.fps),
                            format!("{:.1} ms", r.media_ms),
                            format!("{:.1} ms", r.p99_ms),
                            r.blocchi.to_string(),
                        ];
                        colonne(p, v, TESTO, Peso::Medio);
                    }
                });
                let dove = if a.risultato.file.is_empty() {
                    "Il file con tutti i numeri non si è potuto salvare.".to_string()
                } else {
                    format!(
                        "Tutti i numeri, da mandare a chi sviluppa il gioco:\n{}",
                        a.risultato.file
                    )
                };
                p.spawn((
                    Node {
                        margin: UiRect::axes(px(16), px(16)),
                        ..default()
                    },
                    c.testo(dove, Peso::Medio, PICCOLO, TESTO_TENUE),
                ));
                p.spawn(Node {
                    margin: UiRect::left(px(16)),
                    ..riga(12.0)
                })
                .with_children(|p| {
                    let e = pulsante(
                        p,
                        c,
                        "Torna a guidare",
                        Comando::Continua,
                        Veste::Primaria,
                        true,
                    );
                    p.commands().entity(e).insert(PrimoFuoco);
                    pulsante(
                        p,
                        c,
                        "Copia il risultato",
                        Comando::Chiedi(Richiesta::CopiaRisultato),
                        Veste::Secondaria,
                        true,
                    );
                });
            });
        });
}

// ------------------------------------------------------------------------------------------------------ aggiornamenti

#[derive(Component)]
pub(crate) struct CorpoAggiornamenti;

fn aggiornamenti(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn(radice(Node::default(), Color::BLACK.with_alpha(0.35)))
        .with_children(|p| {
            p.spawn(laterale(760.0)).with_children(|p| {
                titolo(p, c, "Aggiornamenti");
                p.spawn((
                    Node {
                        margin: UiRect::new(px(16), px(16), px(0), px(18)),
                        ..default()
                    },
                    c.testo(
                        concat!("Questa è la versione ", env!("CARGO_PKG_VERSION"), "."),
                        Peso::Medio,
                        NORMALE,
                        TESTO_TENUE,
                    ),
                ));
                p.spawn(scorre()).with_child((
                    CorpoAggiornamenti,
                    Node {
                        width: percent(100),
                        padding: UiRect::axes(px(16), px(0)),
                        ..colonna(16.0)
                    },
                ));
                p.spawn(Node {
                    margin: UiRect::new(px(16), px(0), px(18), px(0)),
                    ..default()
                })
                .with_children(|p| {
                    let e = pulsante(p, c, "Indietro", Comando::Indietro, Veste::Secondaria, true);
                    p.commands().entity(e).insert(PrimoFuoco);
                });
            });
        });
}

/// Il corpo della pagina segue lo stato: cerco, c'è, scarico, pronta.
pub(crate) fn aggiorna_aggiornamenti(
    stato: Res<Aggiornamento>,
    c: Res<Caratteri>,
    corpo: Query<(Entity, Has<Children>), With<CorpoAggiornamenti>>,
    mut commands: Commands,
) {
    let Ok((e, pieno)) = corpo.single() else {
        return;
    };
    if pieno && !stato.is_changed() {
        return;
    }
    use Aggiornamento as A;
    let c = &*c;
    commands
        .entity(e)
        .despawn_children()
        .with_children(|p| {
            let grande = |p: &mut Figli, t: String| {
                p.spawn(c.testo(t, Peso::Forte, GRANDE, TESTO));
            };
            let detto = |p: &mut Figli, t: String, k: Color| {
                p.spawn(c.testo(t, Peso::Medio, NORMALE, k));
            };
            let bottoni = |p: &mut Figli, v: &[(&str, Richiesta, Veste)]| {
                p.spawn(riga(12.0)).with_children(|p| {
                    for (t, r, veste) in v {
                        pulsante(p, c, t, Comando::Chiedi(r.clone()), *veste, true);
                    }
                });
            };
            let cerca = (
                "Cerca aggiornamenti",
                Richiesta::CercaAggiornamenti,
                Veste::Primaria,
            );
            match &*stato {
                A::Fermo => bottoni(p, &[cerca]),
                A::Cerco => detto(p, "Cerco versioni nuove…".into(), TESTO_TENUE),
                A::Niente(t) => {
                    detto(p, t.clone(), TESTO);
                    bottoni(
                        p,
                        &[(
                            "Cerca di nuovo",
                            Richiesta::CercaAggiornamenti,
                            Veste::Secondaria,
                        )],
                    );
                }
                A::Nuova {
                    versione,
                    note,
                    megabyte,
                    a_mano,
                } => {
                    grande(p, format!("C'è la versione {versione}"));
                    if !note.is_empty() {
                        detto(p, note.clone(), TESTO_TENUE);
                    }
                    if a_mano.is_empty() {
                        detto(
                            p,
                            format!(
                                "Sono {megabyte} MB. Prima di installarla te lo chiedo ancora: per ora puoi continuare a guidare."
                            ),
                            TESTO,
                        );
                        bottoni(
                            p,
                            &[(
                                "Scarica",
                                Richiesta::ScaricaAggiornamento,
                                Veste::Primaria,
                            )],
                        );
                    } else {
                        detto(p, a_mano.clone(), TESTO);
                        bottoni(
                            p,
                            &[(
                                "Apri la pagina",
                                Richiesta::PaginaVersioni,
                                Veste::Primaria,
                            )],
                        );
                    }
                }
                A::Scarico(n) => {
                    detto(p, format!("Scarico: {n} %"), TESTO);
                    p.spawn((
                        Node {
                            width: percent(100),
                            height: px(6),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(SUPERFICIE_VIVA),
                    ))
                    .with_child((
                        Node {
                            width: percent(f32::from(*n)),
                            height: percent(100),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(ROSSO),
                    ));
                    detto(p, "Puoi chiudere questa pagina e guidare.".into(), TESTO_TENUE);
                }
                A::Pronta(v) => {
                    grande(p, format!("La versione {v} è pronta"));
                    detto(
                        p,
                        "Il file è arrivato intero e controllato. Installandola il gioco si chiude e si riapre da solo. Le tue \
                         impostazioni restano."
                            .into(),
                        TESTO,
                    );
                    bottoni(
                        p,
                        &[(
                            "Installa e riapri",
                            Richiesta::InstallaAggiornamento,
                            Veste::Primaria,
                        )],
                    );
                }
                A::Installo => detto(p, "Installo…".into(), TESTO),
                A::Errore(t) => {
                    detto(p, t.clone(), ROSSO_VIVO);
                    bottoni(
                        p,
                        &[
                            (
                                "Riprova",
                                Richiesta::CercaAggiornamenti,
                                Veste::Primaria,
                            ),
                            (
                                "Apri la pagina",
                                Richiesta::PaginaVersioni,
                                Veste::Secondaria,
                            ),
                        ],
                    );
                }
            }
        });
}

// ------------------------------------------------------------------------------------------------------ garage

#[derive(Component)]
pub(crate) struct SchedaVeicolo;
#[derive(Component)]
pub(crate) struct ScenaGarage;

/// Le barre per confrontare i veicoli, da 0 a 10 (stesse formule della 0.18.0).
pub fn barre(id: IdVeicolo) -> [(&'static str, f64); 5] {
    let s = id.scheda();
    let b = |v: f64| v.clamp(1.0, 10.0);
    [
        ("Accelerazione", b(s.accelerazione_max() - 1.0)),
        ("Velocità", b(s.vmax / 30.0)),
        ("Agilità", b((s.agilita - 1.2) * 8.0)),
        ("Frenata", b((s.frenata - 6.0) * 2.0)),
        ("Fuoristrada", b(s.fuoristrada / 10.0)),
    ]
}

fn garage(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn((
            radice(
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::End,
                    ..default()
                },
                NIENTE,
            ),
            // trascinando sulla scena si gira attorno al veicolo
            ScenaGarage,
            Premibile::solo_mouse(),
        ))
        .with_children(|p| {
            p.spawn((laterale(440.0), Ferma)).with_children(|p| {
                titolo(p, c, "Garage");
                p.spawn(scorre()).with_children(|p| {
                    for id in ORDINE {
                        let s = id.scheda();
                        p.spawn((
                            Node {
                                width: percent(100),
                                padding: UiRect::axes(px(16), px(10)),
                                margin: UiRect::bottom(px(4)),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(RAGGIO)),
                                ..colonna(1.0)
                            },
                            BackgroundColor(NIENTE),
                            BorderColor::all(NIENTE),
                            Veste::Voce,
                            Premibile::default(),
                            Scelto::default(),
                            Comando::Veicolo(id),
                        ))
                        .with_children(|p| {
                            p.spawn(c.testo(s.nome, Peso::Forte, 20.0, TESTO));
                            p.spawn(c.testo(
                                s.categoria,
                                Peso::Medio,
                                PICCOLO,
                                TESTO.with_alpha(0.72),
                            ));
                        });
                    }
                });
                piede(p, c, &[("Invio", "scegli"), ("Esc", "chiudi")]);
            });
            // scheda del veicolo scelto, in basso a destra
            p.spawn((
                Ferma,
                SchedaVeicolo,
                Node {
                    width: px(500),
                    margin: UiRect::all(px(34)),
                    padding: UiRect::axes(px(28), px(24)),
                    border_radius: BorderRadius::all(px(12)),
                    ..colonna(12.0)
                },
                BackgroundColor(FONDO),
                Entra::da(0.0, 22.0),
            ));
        });
}

/// Parte del veicolo che si sta colorando.
#[derive(Resource, Default)]
pub struct ParteScelta(pub usize);

/// Riempie la scheda quando cambia il veicolo e segna le tinte scelte.
pub(crate) fn aggiorna_garage(
    s: Res<Strumenti>,
    c: Res<Caratteri>,
    scelte: Res<Scelte>,
    tingibili: Res<Tingibili>,
    mut parte: ResMut<ParteScelta>,
    schede: Query<(Entity, Has<Children>), With<SchedaVeicolo>>,
    mut voci: Query<(&Comando, &mut Scelto)>,
    mut prima: Local<Option<(IdVeicolo, Tingibili)>>,
    mut commands: Commands,
) {
    let Ok((e, piena)) = schede.single() else {
        return;
    };
    let Some(id) = s.veicolo else { return };
    if parte.0 >= tingibili.0.len() && parte.0 > 0 {
        parte.0 = 0;
    }
    let tinta = tingibili
        .0
        .get(parte.0)
        .and_then(|p| colori::scelta(&scelte.0, id.scheda().sigla, p))
        .map_or("", |t| t.chiave);
    for (com, mut sc) in &mut voci {
        let si = match com {
            Comando::Veicolo(v) => *v == id,
            Comando::Parte(n) => *n == parte.0,
            Comando::Tinta(t) => *t == tinta,
            _ => continue,
        };
        sc.set_if_neq(Scelto(si));
    }
    let adesso = (id, tingibili.clone());
    if piena && prima.as_ref() == Some(&adesso) {
        return;
    }
    *prima = Some(adesso);
    let k = id.scheda();
    commands.entity(e).despawn_children().with_children(|p| {
        p.spawn(colonna(2.0)).with_children(|p| {
            p.spawn(c.testo(k.nome, Peso::Forte, 30.0, TESTO));
            p.spawn(c.testo(k.motore, Peso::Medio, NORMALE, TESTO_TENUE));
        });
        p.spawn(riga(36.0)).with_children(|p| {
            for (v, u) in [(k.cv, "CV"), (k.kg, "kg"), (k.vmax, "km/h")] {
                p.spawn(Node {
                    align_items: AlignItems::Baseline,
                    ..riga(6.0)
                })
                .with_children(|p| {
                    p.spawn(c.testo(format!("{v:.0}"), Peso::Forte, GRANDE, TESTO));
                    p.spawn(c.testo(u, Peso::Medio, PICCOLO, TESTO_TENUE));
                });
            }
        });
        for (nome, v) in barre(id) {
            p.spawn(riga(14.0)).with_children(|p| {
                p.spawn(Node {
                    width: px(120),
                    ..default()
                })
                .with_child(c.testo(nome, Peso::Medio, 16.0, TESTO));
                p.spawn((
                    Node {
                        flex_grow: 1.0,
                        height: px(6),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(SUPERFICIE_VIVA),
                ))
                .with_child((
                    Node {
                        width: percent(v * 10.0),
                        height: percent(100),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(TESTO),
                ));
            });
        }
        if tingibili.0.is_empty() {
            return;
        }
        p.spawn((
            Node {
                margin: UiRect::top(px(10)),
                ..default()
            },
            c.testo("COLORI", Peso::Forte, 13.0, TESTO_TENUE),
        ));
        p.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            ..riga(6.0)
        })
        .with_children(|p| {
            for (n, chiave) in tingibili.0.iter().enumerate() {
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(12), px(6)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(RAGGIO)),
                        ..default()
                    },
                    BackgroundColor(SUPERFICIE),
                    BorderColor::all(NIENTE),
                    Veste::Secondaria,
                    Premibile::default(),
                    Scelto(n == parte.0),
                    Comando::Parte(n),
                ))
                .with_child(c.testo(
                    colori::nome_parte(chiave),
                    Peso::Medio,
                    16.0,
                    TESTO,
                ));
            }
        });
        p.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(4),
            ..riga(4.0)
        })
        .with_children(|p| {
            let disco = |p: &mut Figli, chiave: &'static str, colore: Option<[u8; 3]>| {
                p.spawn((
                    Node {
                        width: px(42),
                        height: px(42),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::MAX,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(NIENTE),
                    BorderColor::all(NIENTE),
                    Veste::Disco,
                    Premibile::default(),
                    Scelto(chiave == tinta),
                    Comando::Tinta(chiave),
                ))
                .with_children(|p| {
                    let [r, g, b] = colore.unwrap_or([13, 16, 22]);
                    p.spawn((
                        Node {
                            width: px(32),
                            height: px(32),
                            border: UiRect::all(px(1.3)),
                            border_radius: BorderRadius::MAX,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb_u8(r, g, b)),
                        BorderColor::all(LINEA),
                    ))
                    .with_children(|p| {
                        if colore.is_none() {
                            // il colore di fabbrica
                            p.spawn(c.testo("×", Peso::Forte, 20.0, TESTO_TENUE));
                        }
                    });
                });
            };
            disco(p, "", None);
            for t in &colori::TINTE {
                disco(p, t.chiave, Some(t.colore));
            }
        });
    });
}

/// Trascinando sulla scena la telecamera gira attorno al veicolo; da sola gira piano.
pub(crate) fn gira_garage(
    tempo: Res<Time<Real>>,
    schermo: Res<Schermo>,
    p: Res<crate::tocco::Puntatore>,
    scena: Query<&Tatto, With<ScenaGarage>>,
    mut v: ResMut<VistaGarage>,
) {
    let attiva = schermo.pagina() == Pagina::Garage;
    if !attiva {
        if v.attiva {
            v.attiva = false;
        }
        return;
    }
    let preso = scena.iter().any(|t| t.giu);
    let passo = if preso {
        -p.mosso.x * 0.006
    } else {
        tempo.delta_secs().min(0.05) * 0.12
    };
    v.attiva = true;
    v.angolo = (v.angolo + passo).rem_euclid(std::f32::consts::TAU);
}

// ------------------------------------------------------------------------------------------------------ caricamento

#[derive(Component)]
pub(crate) struct BarraCarica;
#[derive(Component)]
pub(crate) struct TestoCarica;
#[derive(Component)]
pub(crate) struct Percento;
#[derive(Component)]
pub(crate) struct ErroreCarica;

/// Profili di monti per lo sfondo del caricamento.
#[derive(Resource)]
pub(crate) struct Monti(pub Handle<Image>);

impl FromWorld for Monti {
    fn from_world(w: &mut World) -> Self {
        Self(
            w.resource_mut::<Assets<Image>>()
                .add(crate::mappa::disegno::monti(1600, 420)),
        )
    }
}

fn caricamento(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn(radice(
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..colonna(0.0)
            },
            FONDO.with_alpha(1.0),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    bottom: px(0),
                    width: percent(100),
                    aspect_ratio: Some(1600.0 / 420.0),
                    ..default()
                },
                ImageNode::new(a.monti.clone()),
            ));
            marchio(p, c, 76.0);
            p.spawn(c.testo(
                "Tutto il Canton Ticino, strade e montagne vere",
                Peso::Medio,
                20.0,
                TESTO_TENUE,
            ));
            p.spawn((
                Node {
                    width: px(460),
                    height: px(6),
                    margin: UiRect::new(px(0), px(0), px(56), px(14)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(SUPERFICIE_VIVA),
            ))
            .with_child((
                BarraCarica,
                Node {
                    width: percent(0),
                    height: percent(100),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(ROSSO),
            ));
            p.spawn(Node {
                width: px(460),
                justify_content: JustifyContent::SpaceBetween,
                ..riga(0.0)
            })
            .with_children(|p| {
                p.spawn((TestoCarica, c.testo("", Peso::Medio, 17.0, TESTO)));
                p.spawn((Percento, c.testo("0 %", Peso::Medio, 17.0, TESTO_TENUE)));
            });
            // resta nascosto finché va tutto bene
            p.spawn((
                ErroreCarica,
                Node {
                    display: Display::None,
                    width: px(620),
                    margin: UiRect::top(px(26)),
                    align_items: AlignItems::Center,
                    ..colonna(18.0)
                },
            ))
            .with_children(|p| {
                p.spawn((
                    c.testo("", Peso::Medio, 19.0, ROSSO_VIVO),
                    TextLayout::justify(Justify::Center),
                ));
                p.spawn(riga(12.0)).with_children(|p| {
                    pulsante(
                        p,
                        c,
                        "Esci",
                        Comando::Chiedi(Richiesta::Esci),
                        Veste::Primaria,
                        true,
                    );
                    pulsante(
                        p,
                        c,
                        "Vai avanti lo stesso",
                        Comando::Continua,
                        Veste::Secondaria,
                        true,
                    );
                });
            });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(34),
                    right: px(34),
                    ..default()
                },
                c.testo(
                    concat!("Versione ", env!("CARGO_PKG_VERSION")),
                    Peso::Medio,
                    PICCOLO,
                    TESTO_TENUE,
                ),
            ));
            p.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: px(34),
                ..riga(28.0)
            })
            .with_children(|p| {
                let k = |x: Azione| a.nomi.nome_primo(a.tasti, x);
                let guida = [Azione::Gas, Azione::Sinistra, Azione::Freno, Azione::Destra]
                    .map(k)
                    .join(" ");
                for (t, n) in [
                    (guida, "guida"),
                    (k(Azione::Telecamera), "telecamera"),
                    (k(Azione::Mappa), "mappa"),
                    (k(Azione::Garage), "garage"),
                    ("Esc".into(), "menu"),
                ] {
                    p.spawn(riga(8.0)).with_children(|p| {
                        tasto(p, c, &t);
                        p.spawn(c.testo(n, Peso::Medio, PICCOLO, TESTO_TENUE));
                    });
                }
            });
        });
}

pub(crate) fn avanza_caricamento(
    a: Res<Avanzamento>,
    tempo: Res<Time<Real>>,
    mut schermo: ResMut<Schermo>,
    mut visto: Local<f32>,
    mut barra: Query<(&mut Node, &mut BackgroundColor), With<BarraCarica>>,
    mut errore: Query<(&mut Node, &Children), (With<ErroreCarica>, Without<BarraCarica>)>,
    mut testi: ParamSet<(
        Query<&mut Text, With<TestoCarica>>,
        Query<&mut Text, With<Percento>>,
        Query<&mut Text>,
    )>,
) {
    if schermo.pagina() != Pagina::Caricamento {
        *visto = 0.0;
        return;
    }
    // la barra non torna mai indietro e raggiunge piano il punto vero
    let k = 1.0 - (-tempo.delta_secs() * 9.0).exp();
    *visto = visto.max(*visto + (a.parte.clamp(0.0, 1.0) - *visto) * k);
    for (mut n, mut b) in &mut barra {
        n.width = percent(*visto * 100.0);
        b.set_if_neq(BackgroundColor(if a.errore.is_some() {
            TESTO_SPENTO
        } else {
            ROSSO
        }));
    }
    if let Some(e) = &a.errore {
        for (mut n, figli) in &mut errore {
            n.display = Display::Flex;
            for f in figli.iter() {
                if let Ok(mut t) = testi.p2().get_mut(f)
                    && t.0 != *e
                {
                    t.0.clone_from(e);
                }
            }
        }
    }
    for mut t in &mut testi.p0() {
        if t.0 != a.testo {
            t.0.clone_from(&a.testo);
        }
    }
    let p = format!("{:.0} %   {:.0} s", *visto * 100.0, a.secondi);
    for mut t in &mut testi.p1() {
        if t.0 != p {
            t.0.clone_from(&p);
        }
    }
    if a.finito {
        schermo.apri(Pagina::Guida);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn barre_tra_uno_e_dieci() {
        for id in ORDINE {
            for (n, v) in barre(id) {
                assert!((1.0..=10.0).contains(&v), "{n} di {id:?}: {v}");
            }
        }
        // la sportiva è la più veloce, l'enduro la migliore fuori strada
        assert_eq!(barre(IdVeicolo::Sport1000)[1].1, 10.0);
        assert!(barre(IdVeicolo::Enduro450)[4].1 > barre(IdVeicolo::Sport1000)[4].1);
    }
}
