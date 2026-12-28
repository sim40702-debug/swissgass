//! Modalità foto: il pannello con obiettivo, fuoco, luce e scatto. La telecamera e lo scatto li fa il gioco
//! (`sg_gioco::foto`): qui si cambiano solo le scelte e si legge [`StatoFoto`].

use crate::elementi::*;
use crate::pagine::{Attrezzi, piede_breve, radice};
use crate::stato::{Richiesta, Schermo, StatoFoto};
use crate::tasti::Azione;
use crate::tema::*;
use crate::tocco::{Ferma, Premibile, Scorre};
use crate::voci::{Voce, testo_metri};
use bevy::prelude::*;

/// Le voci del pannello che non stanno nelle impostazioni.
pub const VOCI: [Voce; 6] = [
    Voce::Focale,
    Voce::Inclinazione,
    Voce::Apertura,
    Voce::FuocoDaSolo,
    Voce::Distanza,
    Voce::Doppia,
];

/// Larghezza del pannello: il centro della scena libera è spostato di metà a sinistra.
pub const PANNELLO: f32 = 372.0;

/// La scena: si trascina per guardarsi attorno.
#[derive(Component)]
pub struct Scena;
#[derive(Component)]
pub(crate) struct Pannello;
#[derive(Component)]
pub(crate) struct Rifinita;
#[derive(Component)]
pub(crate) struct Stato;
/// Il quadratino al centro, dove si mette a fuoco.
#[derive(Component)]
pub(crate) struct Mirino;

pub(crate) fn monta(commands: &mut Commands, a: &Attrezzi) {
    let c = a.c;
    commands
        .spawn((
            radice(
                Node {
                    justify_content: JustifyContent::End,
                    ..default()
                },
                NIENTE,
            ),
            Scena,
            Premibile::solo_mouse(),
        ))
        .with_children(|p| {
            p.spawn((
                Mirino,
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    top: percent(50),
                    width: px(34),
                    height: px(34),
                    margin: UiRect::new(px(-17), px(0), px(-17), px(0)),
                    border: UiRect::all(px(1.6)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BorderColor::all(TESTO.with_alpha(0.8)),
            ));
            // i tasti, in basso a sinistra
            p.spawn((
                Pannello,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(28),
                    bottom: px(28),
                    padding: UiRect::axes(px(14), px(10)),
                    border_radius: BorderRadius::all(px(RAGGIO)),
                    ..colonna(8.0)
                },
                BackgroundColor(VELO),
            ))
            .with_children(|p| {
                piede_breve(
                    p,
                    c,
                    &[
                        ("W A S D", "muovi"),
                        ("Q", "su"),
                        ("E", "giù"),
                        ("Maiusc", "veloce"),
                    ],
                );
                piede_breve(
                    p,
                    c,
                    &[
                        ("Mouse", "trascina per guardare"),
                        ("Rotella", "focale"),
                        ("H", "nascondi tutto"),
                    ],
                );
            });
            p.spawn((
                Pannello,
                Ferma,
                Node {
                    width: px(PANNELLO),
                    height: percent(100),
                    padding: UiRect::axes(px(24), px(26)),
                    ..colonna(6.0)
                },
                BackgroundColor(FONDO),
                Entra::da(26.0, 0.0),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    width: percent(100),
                    ..riga(8.0)
                })
                .with_children(|p| {
                    p.spawn(c.testo("Modalità foto", Peso::Forte, 28.0, TESTO));
                    let k = a.nomi.nome_primo(a.tasti, Azione::Foto);
                    pulsante(
                        p,
                        c,
                        &format!("Esci ({k})"),
                        Comando::Continua,
                        Veste::Voce,
                        true,
                    );
                });
                p.spawn((
                    Node {
                        width: percent(100),
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_height: px(0),
                        overflow: Overflow::scroll_y(),
                        ..colonna(2.0)
                    },
                    Scorre,
                ))
                .with_children(|p| {
                    titoletto_stretto(p, c, "Obiettivo");
                    voce_stretta(p, c, Voce::Focale);
                    voce_stretta(p, c, Voce::Apertura);
                    voce_stretta(p, c, Voce::Inclinazione);
                    titoletto_stretto(p, c, "Fuoco");
                    voce_stretta(p, c, Voce::FuocoDaSolo);
                    voce_stretta(p, c, Voce::Distanza);
                    titoletto_stretto(p, c, "Luce");
                    voce_stretta(p, c, Voce::Ora);
                    voce_stretta(p, c, Voce::Meteo);
                    voce_stretta(p, c, Voce::Luminosita);
                    titoletto_stretto(p, c, "Fotografia");
                    voce_stretta(p, c, Voce::Doppia);
                });
                // quanto è rifinita, e lo scatto
                p.spawn(Node {
                    width: percent(100),
                    flex_shrink: 0.0,
                    ..colonna(8.0)
                })
                .with_children(|p| {
                    linea(p);
                    p.spawn((
                        Stato,
                        c.testo("", Peso::Medio, PICCOLO, TESTO_TENUE),
                        Node {
                            margin: UiRect::top(px(4)),
                            ..default()
                        },
                    ));
                    p.spawn((
                        Node {
                            width: percent(100),
                            height: px(5),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(SUPERFICIE_VIVA),
                    ))
                    .with_child((
                        Rifinita,
                        Node {
                            width: percent(0),
                            height: percent(100),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(TESTO),
                    ));
                    p.spawn(Node {
                        margin: UiRect::top(px(4)),
                        ..riga(10.0)
                    })
                    .with_children(|p| {
                        pulsante(
                            p,
                            c,
                            "Scatta",
                            Comando::Chiedi(Richiesta::Scatta),
                            Veste::Primaria,
                            true,
                        );
                        tasto(p, c, "Spazio");
                    });
                });
            });
        });
}

/// Cosa dire sotto la barra.
pub fn testo_stato(s: &StatoFoto) -> String {
    match s.scatto {
        Some(p) => format!("Scatto in corso: {:.0} %", p * 100.0),
        None if s.rifinita >= 1.0 => "Immagine pronta".into(),
        None if s.rifinita > 0.0 => format!("Rifinisco l'immagine: {:.0} %", s.rifinita * 100.0),
        None => "Quando stai fermo l'immagine si rifinisce".into(),
    }
}

pub(crate) fn aggiorna(
    schermo: Res<Schermo>,
    s: Res<StatoFoto>,
    scelte: Res<crate::stato::Scelte>,
    mut pannelli: Query<&mut Visibility, (With<Pannello>, Without<Mirino>)>,
    mut mirini: Query<&mut Visibility, With<Mirino>>,
    mut barre: Query<&mut Node, With<Rifinita>>,
    mut testi: Query<&mut Text, With<Stato>>,
    mut valori: Query<(&ValoreDi, &mut Text), Without<Stato>>,
) {
    if schermo.pagina() != crate::stato::Pagina::Foto {
        return;
    }
    let v = |si: bool| {
        if si {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let si = !s.nascosto && !s.pulita;
    for mut x in &mut pannelli {
        x.set_if_neq(v(si));
    }
    let f = &scelte.0.foto;
    for mut x in &mut mirini {
        x.set_if_neq(v(si
            && f.fuoco_da_solo
            && f.apertura > 0.0
            && s.scatto.is_none()));
    }
    let parte = s.scatto.unwrap_or(s.rifinita);
    for mut n in &mut barre {
        let l = percent(parte.clamp(0.0, 1.0) * 100.0);
        if n.width != l {
            n.width = l;
        }
    }
    let t = testo_stato(&s);
    for mut x in &mut testi {
        if x.0 != t {
            x.0.clone_from(&t);
        }
    }
    // con il fuoco automatico il cursore della distanza mostra quella vera
    if f.fuoco_da_solo && s.al_centro > 0.0 {
        let t = testo_metri(s.al_centro.min(crate::voci::DISTANZE[1]));
        for (q, mut x) in &mut valori {
            if q.0 == Voce::Distanza && x.0 != t {
                x.0.clone_from(&t);
            }
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn si_dice_sempre_a_che_punto_e() {
        let mut s = StatoFoto::default();
        assert!(testo_stato(&s).starts_with("Quando stai fermo"));
        s.rifinita = 0.5;
        assert_eq!(testo_stato(&s), "Rifinisco l'immagine: 50 %");
        s.rifinita = 1.0;
        assert_eq!(testo_stato(&s), "Immagine pronta");
        s.scatto = Some(0.25);
        assert_eq!(testo_stato(&s), "Scatto in corso: 25 %");
    }
}
