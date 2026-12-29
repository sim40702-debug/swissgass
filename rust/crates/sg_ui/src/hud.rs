//! Strumenti di guida: contagiri con velocità e marcia in basso a destra, minimappa in basso a sinistra, nome della via
//! e della località che compaiono e spariscono, cadute, avvisi. Il centro dello schermo resta libero.

use crate::mappa::mini::{MiniViva, RAGGI};
use crate::quadranti::{Mini, Quadrante};
use crate::stato::{Avvisi, Pagina, Scelte, Schermo, Strumenti};
use crate::tasti::{Azione, Etichette, Tastiera};
use crate::tema::*;
use bevy::prelude::*;
use bevy::ui_render::prelude::MaterialNode;
use sg_dati::formato::{Localita, Zona};
use sg_fisica::Gravita;
use sg_mondo::Magazzino;

/// Lato degli strumenti rotondi e distanza dal bordo.
pub const LATO: f32 = 176.0;
const BORDO: f32 = 28.0;
/// Da qui i giri sono in zona rossa.
const ZONA_ROSSA: f32 = 0.86;

#[derive(Component)]
pub(crate) struct Radice;
#[derive(Component)]
pub(crate) struct Tondo;
#[derive(Component)]
pub(crate) struct Kmh;
#[derive(Component)]
pub(crate) struct Marcia;
#[derive(Component)]
pub(crate) struct Essenziale;
#[derive(Component)]
pub(crate) struct CerchioMappa;
#[derive(Component)]
pub(crate) struct Nord;
#[derive(Component)]
pub(crate) struct Impennate;

/// Scritta che compare e poi svanisce.
#[derive(Component, Default)]
pub(crate) struct Svanisce {
    resta: f32,
    opaco: f32,
}
#[derive(Component)]
pub(crate) struct Via;
#[derive(Component)]
pub(crate) struct Luogo;
#[derive(Component)]
pub(crate) struct LuogoSopra;
#[derive(Component)]
pub(crate) struct LuogoRadice;
#[derive(Component)]
pub(crate) struct CadutaRadice;
#[derive(Component)]
pub(crate) struct CadutaTitolo;
#[derive(Component)]
pub(crate) struct CadutaSotto;
#[derive(Component)]
pub(crate) struct Buio;
#[derive(Component)]
pub(crate) struct ColonnaAvvisi;
#[derive(Component)]
pub(crate) struct ProvaInCorso;

pub(crate) fn crea(
    mut commands: Commands,
    c: Res<Caratteri>,
    mut q: ResMut<Assets<Quadrante>>,
    mut m: ResMut<Assets<Mini>>,
) {
    let assoluto = |n: Node| Node {
        position_type: PositionType::Absolute,
        ..n
    };
    let pillola = Node {
        padding: UiRect::axes(px(14), px(7)),
        border_radius: BorderRadius::all(px(RAGGIO)),
        ..default()
    };
    commands
        .spawn((
            Name::new("strumenti"),
            Radice,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            // contagiri, velocità, marcia
            p.spawn((
                Tondo,
                assoluto(Node {
                    right: px(BORDO),
                    bottom: px(BORDO),
                    width: px(LATO),
                    height: px(LATO),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                }),
                MaterialNode(q.add(Quadrante::default())),
            ))
            .with_children(|p| {
                p.spawn((
                    Kmh,
                    c.testo("0", Peso::Forte, 58.0, TESTO),
                    TextLayout::no_wrap(),
                    Node {
                        margin: UiRect::top(px(42)),
                        ..default()
                    },
                ));
                p.spawn((
                    c.testo("km/h", Peso::Medio, 14.0, TESTO_TENUE),
                    Node {
                        margin: UiRect::top(px(-9)),
                        ..default()
                    },
                ));
                p.spawn((
                    Marcia,
                    c.testo("1", Peso::Forte, 30.0, TESTO),
                    assoluto(Node {
                        bottom: px(8),
                        ..default()
                    }),
                ));
            });
            p.spawn((
                Impennate,
                Visibility::Hidden,
                assoluto(Node {
                    right: px(BORDO),
                    width: px(LATO),
                    bottom: px(BORDO + LATO + 8.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                }),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(11), px(5)),
                        border_radius: BorderRadius::all(px(RAGGIO)),
                        ..default()
                    },
                    BackgroundColor(VELO),
                ))
                .with_child((
                    c.testo("MAPPA IMPENNATE", Peso::Forte, 14.0, GIALLO),
                    TextLayout::no_wrap(),
                ));
            });

            // versione essenziale: solo numeri
            p.spawn((
                Essenziale,
                Visibility::Hidden,
                assoluto(Node {
                    right: px(BORDO),
                    bottom: px(BORDO),
                    align_items: AlignItems::Baseline,
                    column_gap: px(8),
                    padding: UiRect::axes(px(14), px(2)),
                    border_radius: BorderRadius::all(px(RAGGIO)),
                    ..default()
                }),
                BackgroundColor(VELO),
            ))
            .with_children(|p| {
                p.spawn((Marcia, c.testo("1", Peso::Forte, 28.0, TESTO_TENUE)));
                p.spawn((
                    Kmh,
                    c.testo("0", Peso::Forte, 40.0, TESTO),
                    TextLayout::no_wrap(),
                ));
                p.spawn(c.testo("km/h", Peso::Medio, 15.0, TESTO_TENUE));
            });

            // minimappa
            p.spawn((
                CerchioMappa,
                assoluto(Node {
                    left: px(BORDO),
                    bottom: px(BORDO),
                    width: px(LATO),
                    height: px(LATO),
                    ..default()
                }),
                MaterialNode(m.add(Mini::default())),
            ))
            .with_children(|p| {
                p.spawn((
                    Nord,
                    assoluto(Node {
                        width: px(20),
                        height: px(20),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    }),
                    BackgroundColor(ROSSO),
                ))
                .with_child(c.testo("N", Peso::Forte, 13.0, TESTO));
            });

            // nome della via
            p.spawn((
                Via,
                Svanisce::default(),
                assoluto(Node {
                    left: px(BORDO + LATO + 16.0),
                    bottom: px(BORDO + 6.0),
                    ..pillola.clone()
                }),
                BackgroundColor(NIENTE),
            ))
            .with_child((c.testo("", Peso::Forte, 21.0, TESTO), TextLayout::no_wrap()));

            // località e zona
            p.spawn(assoluto(Node {
                width: percent(100),
                top: px(BORDO),
                justify_content: JustifyContent::Center,
                ..default()
            }))
            .with_children(|p| {
                p.spawn((
                    LuogoRadice,
                    Svanisce::default(),
                    Node {
                        padding: UiRect::new(px(26), px(26), px(9), px(11)),
                        border_radius: BorderRadius::all(px(RAGGIO)),
                        align_items: AlignItems::Center,
                        ..crate::elementi::colonna(0.0)
                    },
                    BackgroundColor(NIENTE),
                ))
                .with_children(|p| {
                    p.spawn((LuogoSopra, c.testo("", Peso::Medio, PICCOLO, TESTO_TENUE)));
                    p.spawn((Luogo, c.testo("", Peso::Forte, TITOLO, TESTO)));
                });
            });

            // benchmark
            p.spawn((
                ProvaInCorso,
                Visibility::Hidden,
                assoluto(Node {
                    left: px(BORDO),
                    top: px(BORDO),
                    ..pillola
                }),
                BackgroundColor(VELO),
            ))
            .with_child(c.testo("", Peso::Medio, NORMALE, TESTO));
        });

    // avvisi: si vedono anche sopra i menu
    commands.spawn((
        Name::new("avvisi"),
        ColonnaAvvisi,
        assoluto(Node {
            width: percent(100),
            top: px(BORDO),
            align_items: AlignItems::Center,
            ..crate::elementi::colonna(8.0)
        }),
        GlobalZIndex(60),
    ));

    // cadute: sopra gli strumenti
    commands
        .spawn((
            Name::new("cadute"),
            CadutaRadice,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: UiRect::top(percent(17)),
                align_items: AlignItems::Center,
                ..crate::elementi::colonna(8.0)
            },
            Buio,
            BackgroundColor(NIENTE),
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    padding: UiRect::new(px(32), px(32), px(14), px(18)),
                    border_radius: BorderRadius::all(px(RAGGIO)),
                    align_items: AlignItems::Center,
                    ..crate::elementi::colonna(4.0)
                },
                BackgroundColor(VELO),
            ))
            .with_children(|p| {
                p.spawn((CadutaTitolo, c.testo("", Peso::Forte, 34.0, TESTO)));
                p.spawn((CadutaSotto, c.testo("", Peso::Medio, 20.0, TESTO_TENUE)));
            });
        });
}

fn scrivi(t: &mut Text, s: &str) {
    if t.0 != s {
        t.0 = s.into();
    }
}

/// Quali strumenti si vedono adesso.
pub(crate) fn chi_si_vede(
    schermo: Res<Schermo>,
    scelte: Res<Scelte>,
    s: Res<Strumenti>,
    mut nodi: ParamSet<(
        Query<&mut Visibility, With<Radice>>,
        Query<&mut Visibility, With<Tondo>>,
        Query<&mut Visibility, With<Essenziale>>,
        Query<&mut Visibility, With<CerchioMappa>>,
        Query<&mut Visibility, With<Impennate>>,
        Query<&mut Visibility, With<ProvaInCorso>>,
        Query<&mut Node, With<Via>>,
    )>,
) {
    let v = |si: bool| {
        if si {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let h = &scelte.0.schermata;
    let prova = s.prova.is_some();
    // con un menu aperto gli strumenti si tolgono di mezzo
    let guida = schermo.in_guida();
    let mappa = !h.essenziale && !h.nascondi_mappa && !prova;
    for mut x in &mut nodi.p0() {
        x.set_if_neq(v(guida));
    }
    for mut x in &mut nodi.p1() {
        x.set_if_neq(v(!h.essenziale && !prova));
    }
    for mut x in &mut nodi.p2() {
        x.set_if_neq(v(h.essenziale && !prova));
    }
    for mut x in &mut nodi.p3() {
        x.set_if_neq(v(mappa));
    }
    for mut x in &mut nodi.p4() {
        x.set_if_neq(v(s.mappa_impennate && !h.essenziale && !prova));
    }
    for mut x in &mut nodi.p5() {
        x.set_if_neq(v(prova));
    }
    for mut n in &mut nodi.p6() {
        let da = px(if mappa { BORDO + LATO + 16.0 } else { BORDO });
        if n.left != da {
            n.left = da;
        }
    }
}

/// Quanto alzare gli strumenti perché non finiscano sugli specchi, che dal casco occupano 0,58 altezze per lato e il quinto
/// più basso dell'immagine.
fn sopra_gli_specchi(misura: Vec2, ingombro: f32) -> f32 {
    if misura.x / 2.0 - misura.y * 0.58 < ingombro {
        misura.y * 0.2
    } else {
        0.0
    }
}

/// Dal casco il manubrio è largo quasi quanto lo schermo: gli strumenti si stringono negli angoli e il nome della via sale
/// sopra la mappa.
pub(crate) fn dal_casco(
    s: Res<Strumenti>,
    radice: Query<&ComputedNode, With<Radice>>,
    mut tondi: Query<(&mut UiTransform, Has<Tondo>), Or<(With<Tondo>, With<CerchioMappa>)>>,
    mut via: Query<&mut Node, With<Via>>,
) {
    let k = if s.casco { 0.84 } else { 1.0 };
    let verso_angolo = LATO * (1.0 - k) / 2.0;
    // in una finestra stretta gli specchi arrivano fin lì: si sta sopra
    let misura = radice.iter().next().map_or(Vec2::new(1920.0, 1080.0), |n| {
        n.size() * n.inverse_scale_factor()
    });
    let sale = if s.casco {
        sopra_gli_specchi(misura, BORDO + LATO * k)
    } else {
        0.0
    };
    for (mut t, destra) in &mut tondi {
        let x = if destra { verso_angolo } else { -verso_angolo };
        t.set_if_neq(UiTransform {
            translation: Val2::px(x, verso_angolo - sale),
            scale: Vec2::splat(k),
            ..default()
        });
    }
    let (sinistra, sotto) = if s.casco {
        (BORDO, BORDO + LATO * k + 10.0 + sale)
    } else {
        (BORDO + LATO + 16.0, BORDO + 6.0)
    };
    for mut n in &mut via {
        if n.left != px(sinistra) || n.bottom != px(sotto) {
            n.left = px(sinistra);
            n.bottom = px(sotto);
        }
    }
}

pub(crate) fn numeri(
    tempo: Res<Time<Real>>,
    s: Res<Strumenti>,
    mut attesa: Local<f32>,
    mut giri: Local<f32>,
    mut testi: ParamSet<(
        Query<&mut Text, With<Kmh>>,
        Query<&mut Text, With<Marcia>>,
        Query<(&Children, &ProvaInCorso)>,
        Query<&mut Text>,
    )>,
    tondi: Query<&MaterialNode<Quadrante>, With<Tondo>>,
    mut quadranti: ResMut<Assets<Quadrante>>,
) {
    let dt = tempo.delta_secs();
    // la lancetta segue in fretta ma senza scatti
    *giri += (s.giri.clamp(0.0, 1.0) - *giri) * (1.0 - (-dt * 30.0).exp());
    let colore = |c: Color| c.to_linear().to_vec4();
    let limitatore = if s.giri > 0.985 { 1.0 } else { 0.0 };
    for m in &tondi {
        let nuovo = Vec4::new(*giri, ZONA_ROSSA, 1.0, limitatore);
        if quadranti
            .get(&m.0)
            .is_some_and(|q| q.dati.a.abs_diff_eq(nuovo, 5e-4))
        {
            continue;
        }
        if let Some(mut q) = quadranti.get_mut(&m.0) {
            q.dati.a = nuovo;
            q.dati.chiaro = colore(TESTO);
            q.dati.rosso = colore(ROSSO_VIVO);
        }
    }
    // i numeri dieci volte al secondo: più spesso non si leggono
    *attesa -= dt;
    if *attesa > 0.0 {
        return;
    }
    *attesa = 0.1;
    let kmh = format!("{:.0}", s.kmh.abs());
    for mut t in &mut testi.p0() {
        scrivi(&mut t, &kmh);
    }
    for mut t in &mut testi.p1() {
        scrivi(&mut t, &s.marcia);
    }
    if let Some(p) = &s.prova {
        let figli: Vec<Entity> = testi.p2().iter().flat_map(|f| f.0.iter()).collect();
        for f in figli {
            if let Ok(mut t) = testi.p3().get_mut(f) {
                scrivi(&mut t, p);
            }
        }
    }
}

/// La minimappa segue il veicolo.
pub(crate) fn gira_mappa(
    s: Res<Strumenti>,
    scelte: Res<Scelte>,
    viva: Res<MiniViva>,
    cerchi: Query<&MaterialNode<Mini>, With<CerchioMappa>>,
    mut mini: ResMut<Assets<Mini>>,
    mut nord: Query<&mut Node, With<Nord>>,
) {
    let h = &scelte.0.schermata;
    if h.essenziale || h.nascondi_mappa {
        return;
    }
    let ang = s.angolo as f32;
    let (mappa, freccia) = if h.mappa_ruota {
        (ang, 0.0)
    } else {
        (0.0, -ang)
    };
    let raggio = RAGGI[usize::from(h.mappa_zoom).min(RAGGI.len() - 1)];
    for m in &cerchi {
        let Some(mut m) = mini.get_mut(&m.0) else {
            continue;
        };
        let terra = crate::mappa::tavolozza::Tavolozza::di(s.notte > 0.5).terra_colore();
        m.dati.fondo = terra.to_linear().to_vec4();
        m.dati.freccia = Vec4::new(0.03, 0.16, 0.85, 1.0);
        m.dati.b = Vec4::new(freccia, 1.0, 0.0, 0.0);
        if let Some(v) = &viva.pronta {
            let c = |p: f64, q: f64| ((p - q) / v.lato + 0.5) as f32;
            m.dati.a = Vec4::new(
                c(s.posizione[0], v.centro[0]),
                c(s.posizione[2], v.centro[1]),
                (raggio / v.lato) as f32,
                mappa,
            );
            m.dati.b.z = 1.0;
            if m.mappa != v.immagine {
                m.mappa = v.immagine.clone();
            }
        }
    }
    let r = LATO / 2.0 - 13.0;
    for mut n in &mut nord {
        n.left = px(LATO / 2.0 + mappa.sin() * r - 10.0);
        n.top = px(LATO / 2.0 - mappa.cos() * r - 10.0);
    }
}

// ------------------------------------------------------------------------------------------------- via e località

/// Un contorno contiene il punto (regola pari e dispari).
pub fn dentro(c: &[[f64; 2]], x: f64, z: f64) -> bool {
    let mut si = false;
    let mut j = c.len().wrapping_sub(1);
    for i in 0..c.len() {
        let ([xi, zi], [xj, zj]) = (c[i], c[j]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            si = !si;
        }
        j = i;
    }
    si
}

pub fn zona_qui(zone: &[Zona], x: f64, z: f64) -> Option<&str> {
    zone.iter()
        .find(|q| dentro(&q.contorno, x, z))
        .map(|q| q.nome.as_str())
}

/// La città o il paese che "comanda" in un punto: il più vicino in rapporto alla sua grandezza.
pub fn localita_qui(tutte: &[Localita], x: f64, z: f64) -> Option<&str> {
    tutte
        .iter()
        .filter_map(|l| {
            let raggio = match l.tipo.as_str() {
                "city" => 2200.0,
                "town" => 1700.0,
                "village" => 1100.0,
                _ => return None,
            };
            Some((l.nome.as_str(), (l.x - x).hypot(l.z - z) / raggio))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|l| l.1 < 1.6)
        .map(|l| l.0)
}

/// Cosa si è già annunciato.
#[derive(Resource, Default)]
pub(crate) struct Annunciati {
    via: String,
    /// Via su cui si è adesso e da quanto: agli incroci non si annuncia ogni strada attraversata.
    candidata: (String, f32),
    luogo: String,
    zona: String,
    attesa: f32,
    /// Secondi dall'ultimo annuncio di località: due confini vicini non fanno ping-pong.
    fermo: f32,
}

pub(crate) fn annuncia(
    tempo: Res<Time<Real>>,
    schermo: Res<Schermo>,
    s: Res<Strumenti>,
    mag: Option<Res<Magazzino>>,
    mut a: ResMut<Annunciati>,
    mut vie: Query<(&mut Svanisce, &Children), (With<Via>, Without<LuogoRadice>)>,
    mut cartello: Query<&mut Svanisce, With<LuogoRadice>>,
    mut luoghi: Query<(&mut Text, Has<Luogo>), Or<(With<Luogo>, With<LuogoSopra>)>>,
    mut testi: Query<&mut Text, (Without<Luogo>, Without<LuogoSopra>)>,
) {
    if !schermo.in_guida() || s.prova.is_some() {
        return;
    }
    let dt = tempo.delta_secs();
    let nome = if !s.su_strada {
        "Fuori strada"
    } else if s.strada.is_empty() {
        "Strada senza nome"
    } else {
        s.strada.as_str()
    };
    if a.candidata.0 != nome {
        a.candidata = (nome.into(), 0.0);
    }
    a.candidata.1 += dt;
    // un pezzetto di strada senza nome tra due vie non è una notizia
    let quanto = if s.su_strada && !s.strada.is_empty() {
        0.35
    } else {
        1.2
    };
    if a.candidata.1 > quanto && a.via != nome {
        a.via = nome.into();
        for (mut v, figli) in &mut vie {
            v.resta = 4.5;
            for f in figli {
                if let Ok(mut t) = testi.get_mut(*f) {
                    scrivi(&mut t, nome);
                }
            }
        }
    }
    a.fermo += dt;
    a.attesa -= dt;
    if a.attesa > 0.0 {
        return;
    }
    a.attesa = 0.25;
    let Some(mag) = mag else { return };
    let [x, _, z] = s.posizione;
    let Some(r) = mag.regione_qui(x, z) else {
        return;
    };
    let luogo = localita_qui(&r.regione.localita, x, z).unwrap_or_default();
    let zona = zona_qui(&r.regione.zone, x, z).unwrap_or_default();
    let nuovo_luogo = luogo != a.luogo && !luogo.is_empty() && a.fermo > 6.0;
    let nuova_zona = zona != a.zona && !zona.is_empty();
    if !nuovo_luogo && !nuova_zona {
        return;
    }
    a.fermo = 0.0;
    a.zona = zona.into();
    a.luogo = luogo.into();
    let (titolo, sopra) = if luogo.is_empty() {
        (zona, "")
    } else {
        (luogo, zona)
    };
    for mut v in &mut cartello {
        v.resta = 3.6;
    }
    for (mut t, grande) in &mut luoghi {
        scrivi(&mut t, if grande { titolo } else { sopra });
    }
}

/// Fa comparire e svanire le scritte con il loro fondo.
pub(crate) fn svanisci(
    tempo: Res<Time<Real>>,
    mut scritte: Query<(
        &mut Svanisce,
        &mut BackgroundColor,
        &Children,
        Has<LuogoRadice>,
    )>,
    mut colori: Query<&mut TextColor>,
    mut colonna: Query<&mut Node, With<ColonnaAvvisi>>,
) {
    let dt = tempo.delta_secs().min(0.05);
    for (mut s, mut fondo, figli, luogo) in &mut scritte {
        let prima = s.opaco;
        s.resta = (s.resta - dt).max(0.0);
        let voluto = if s.resta > 0.0 { 1.0 } else { 0.0 };
        let passo = dt / if voluto > prima { 0.18 } else { 0.6 };
        s.opaco = prima + (voluto - prima).clamp(-passo, passo);
        if luogo {
            // gli avvisi si spostano sotto il nome della località
            let su = px(if s.opaco > 0.0 { BORDO + 96.0 } else { BORDO });
            for mut n in &mut colonna {
                if n.top != su {
                    n.top = su;
                }
            }
        }
        if s.opaco == prima && prima == 0.0 && !s.is_added() {
            continue;
        }
        let o = s.opaco;
        fondo.set_if_neq(BackgroundColor(VELO.with_alpha(VELO.alpha() * o)));
        for f in figli {
            if let Ok(mut c) = colori.get_mut(*f) {
                let nuovo = c.0.with_alpha(o);
                c.set_if_neq(TextColor(nuovo));
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------- cadute e avvisi

/// Titolo e seconda riga di una caduta.
pub fn testo_caduta(c: &crate::stato::Caduta) -> (String, String) {
    match c.gravita {
        Gravita::Leggera => (c.motivo.clone(), String::new()),
        Gravita::Ferito => (
            c.motivo.clone(),
            format!("{:.0} km/h: sei ferito, la vista è annebbiata", c.kmh),
        ),
        Gravita::Morto => (
            "Sei morto".into(),
            format!("{}, a {:.0} km/h", c.motivo, c.kmh),
        ),
    }
}

pub(crate) fn cadute(
    schermo: Res<Schermo>,
    s: Res<Strumenti>,
    mut radice: Query<(&mut Visibility, &mut BackgroundColor), With<CadutaRadice>>,
    mut titolo: Query<&mut Text, (With<CadutaTitolo>, Without<CadutaSotto>)>,
    mut sotto: Query<(&mut Text, &mut Node), (With<CadutaSotto>, Without<CadutaTitolo>)>,
) {
    let c = s
        .caduta
        .as_ref()
        .filter(|_| schermo.in_guida() && s.prova.is_none());
    for (mut v, mut b) in &mut radice {
        v.set_if_neq(if c.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let morto = c.is_some_and(|c| c.gravita == Gravita::Morto);
        b.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(if morto {
            0.97
        } else {
            0.0
        })));
    }
    if let Some(c) = c {
        let (a, b) = testo_caduta(c);
        for mut t in &mut titolo {
            scrivi(&mut t, &a);
        }
        for (mut t, mut n) in &mut sotto {
            scrivi(&mut t, &b);
            n.display = if b.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
        }
    }
}

/// Un avviso sullo schermo.
#[derive(Component)]
pub(crate) struct Avviso(String);

const DURATA_AVVISO: f32 = 2.6;

pub(crate) fn avvisi(
    tempo: Res<Time<Real>>,
    c: Res<Caratteri>,
    foto: Res<crate::stato::StatoFoto>,
    mut a: ResMut<Avvisi>,
    colonna: Query<Entity, With<ColonnaAvvisi>>,
    mut vista: Query<&mut Visibility, With<ColonnaAvvisi>>,
    vivi: Query<(Entity, &Avviso)>,
    mut commands: Commands,
) {
    for mut v in &mut vista {
        v.set_if_neq(if foto.pulita {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if foto.pulita || a.coda.is_empty() && vivi.is_empty() {
        return;
    }
    let dt = tempo.delta_secs().min(0.25);
    for v in &mut a.bypass_change_detection().coda {
        v.1 += dt;
    }
    a.bypass_change_detection()
        .coda
        .retain(|v| v.1 < DURATA_AVVISO);
    for (e, v) in &vivi {
        if !a.coda.iter().any(|x| x.0 == v.0) {
            commands.entity(e).despawn();
        }
    }
    let Ok(col) = colonna.single() else { return };
    for (t, _) in &a.coda {
        if vivi.iter().any(|v| v.1.0 == *t) {
            continue;
        }
        commands.entity(col).with_children(|p| {
            p.spawn((
                Avviso(t.clone()),
                Node {
                    padding: UiRect::axes(px(18), px(9)),
                    border: UiRect::all(px(1.3)),
                    border_radius: BorderRadius::all(px(RAGGIO)),
                    ..default()
                },
                BackgroundColor(VELO),
                // sopra i menu, scuri come lui, il bordo lo stacca
                BorderColor::all(LINEA),
                crate::elementi::Entra::da(0.0, -18.0),
            ))
            .with_child(c.testo(t.clone(), Peso::Medio, NORMALE, TESTO));
        });
    }
}

/// Alla prima partenza si ricorda come si apre il menu.
pub(crate) fn benvenuto(
    schermo: Res<Schermo>,
    t: Res<Tastiera>,
    e: Res<Etichette>,
    s: Res<Strumenti>,
    mut a: ResMut<Avvisi>,
    mut fatto: Local<bool>,
) {
    if !*fatto && schermo.pagina() == Pagina::Guida && s.veicolo.is_some() {
        *fatto = true;
        if s.prova.is_none() {
            a.di(format!(
                "Esc: menu    {}: comandi",
                e.nome_primo(&t, Azione::Comandi)
            ));
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::stato::Caduta;

    fn l(nome: &str, tipo: &str, x: f64) -> Localita {
        Localita {
            nome: nome.into(),
            tipo: tipo.into(),
            x,
            z: 0.0,
        }
    }

    #[test]
    fn strumenti_e_specchi() {
        let largo = BORDO + LATO * 0.84;
        assert_eq!(sopra_gli_specchi(Vec2::new(1920.0, 1080.0), largo), 0.0);
        assert_eq!(sopra_gli_specchi(Vec2::new(2560.0, 1080.0), largo), 0.0);
        assert!(sopra_gli_specchi(Vec2::new(1440.0, 1080.0), largo) > 200.0);
    }

    #[test]
    fn comanda_il_posto_piu_grande() {
        let v = [
            l("Locarno", "city", 0.0),
            l("Solduno", "suburb", 900.0),
            l("Losone", "village", 3000.0),
        ];
        assert_eq!(
            localita_qui(&v, 1000.0, 0.0),
            Some("Locarno"),
            "i quartieri non contano"
        );
        assert_eq!(localita_qui(&v, 2500.0, 0.0), Some("Losone"));
        assert_eq!(localita_qui(&v, 9000.0, 0.0), None);
    }

    #[test]
    fn punto_nel_contorno() {
        let q = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(dentro(&q, 5.0, 5.0));
        assert!(!dentro(&q, 15.0, 5.0));
        assert!(!dentro(&[], 0.0, 0.0));
    }

    #[test]
    fn scritte_delle_cadute() {
        let c = |kmh, gravita| Caduta {
            motivo: "Hai perso aderenza in curva".into(),
            kmh,
            gravita,
        };
        assert_eq!(testo_caduta(&c(20.0, Gravita::Leggera)).1, "");
        assert!(
            testo_caduta(&c(52.4, Gravita::Ferito))
                .1
                .starts_with("52 km/h")
        );
        assert_eq!(testo_caduta(&c(92.0, Gravita::Morto)).0, "Sei morto");
    }
}
