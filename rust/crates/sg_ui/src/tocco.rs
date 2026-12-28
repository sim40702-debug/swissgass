//! Mouse, tastiera e gamepad sui menu. Un nodo [`Premibile`] si accende quando ci si passa sopra o quando ha il fuoco
//! della tastiera; quando lo si preme parte un messaggio [`Premuto`]. (`Interaction` di Bevy è superato e funziona solo
//! con una finestra vera: le fotografie delle schermate non ne hanno una.)

use crate::stato::{Digitando, Schermo};
use bevy::input::gamepad::GamepadButton;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, ComputedNode, ComputedStackIndex, UiGlobalTransform};
use bevy::window::PrimaryWindow;

/// Si può premere.
#[derive(Component, Clone, Copy, Debug)]
#[require(Tatto)]
pub struct Premibile {
    pub attivo: bool,
    /// Con le frecce ci si passa sopra (i cursori e le mappe non rubano le frecce).
    pub con_le_frecce: bool,
}

impl Default for Premibile {
    fn default() -> Self {
        Self {
            attivo: true,
            con_le_frecce: true,
        }
    }
}

impl Premibile {
    pub fn spento() -> Self {
        Self {
            attivo: false,
            con_le_frecce: false,
        }
    }
    pub fn solo_mouse() -> Self {
        Self {
            attivo: true,
            con_le_frecce: false,
        }
    }
}

/// Un pannello: il mouse non passa a quello che c'è sotto.
#[derive(Component, Clone, Copy, Default)]
pub struct Ferma;

/// Come è toccato adesso.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tatto {
    pub sopra: bool,
    pub giu: bool,
    pub fuoco: bool,
}

/// Contenuto che scorre con la rotella e segue il fuoco.
#[derive(Component, Clone, Copy, Default)]
pub struct Scorre;

/// Da mettere a fuoco quando la pagina si apre.
#[derive(Component, Clone, Copy, Default)]
pub struct PrimoFuoco;

#[derive(Message, Clone, Copy, Debug)]
pub struct Premuto(pub Entity);

/// Movimenti nei menu, da qualunque cosa vengano.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mossa {
    Su,
    Giu,
    Sinistra,
    Destra,
    Conferma,
    Indietro,
    SchedaPrima,
    SchedaDopo,
}

/// Il puntatore in punti veri della tela.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Puntatore {
    pub posto: Option<Vec2>,
    pub mosso: Vec2,
    pub giu: bool,
    pub appena_giu: bool,
    pub appena_su: bool,
    /// Scatti di rotella, positivi verso l'alto.
    pub rotella: f32,
    /// Il nodo che ha preso il clic: finché si tiene premuto resta lui.
    pub preso: Option<Entity>,
    /// Quello sotto il puntatore.
    pub sopra: Option<Entity>,
    /// In questo fotogramma si è premuto qualcosa di spento.
    pub a_vuoto: bool,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Fuoco {
    pub chi: Option<Entity>,
    /// Si sta navigando con tastiera o gamepad: il bordo del fuoco si vede.
    pub tastiera: bool,
}

/// Nelle fotografie il puntatore lo muove chi fotografa.
#[derive(Resource, Default)]
pub struct PuntatoreFinto(pub bool);

pub(crate) fn leggi_mouse(
    finestre: Query<&Window, With<PrimaryWindow>>,
    tasti: Res<ButtonInput<MouseButton>>,
    mut rotella: MessageReader<MouseWheel>,
    finto: Res<PuntatoreFinto>,
    mut p: ResMut<Puntatore>,
) {
    let giri: f32 = rotella
        .read()
        .map(|r| match r.unit {
            MouseScrollUnit::Line => r.y,
            MouseScrollUnit::Pixel => r.y / 60.0,
        })
        .sum();
    if finto.0 {
        return;
    }
    let posto = finestre
        .iter()
        .next()
        .and_then(Window::physical_cursor_position);
    p.mosso = match (posto, p.posto) {
        (Some(a), Some(b)) => a - b,
        _ => Vec2::ZERO,
    };
    // fuori dalla finestra con il tasto premuto si tiene l'ultimo posto: il trascinamento non salta
    if posto.is_some() || !tasti.pressed(MouseButton::Left) {
        p.posto = posto;
    }
    p.giu = tasti.pressed(MouseButton::Left);
    p.appena_giu = tasti.just_pressed(MouseButton::Left);
    p.appena_su = tasti.just_released(MouseButton::Left);
    p.rotella = giri;
}

type Nodo<'a> = (
    Entity,
    &'a ComputedNode,
    &'a UiGlobalTransform,
    &'a ComputedStackIndex,
    &'a InheritedVisibility,
    Option<&'a CalculatedClip>,
);

fn dentro(
    n: &(
        Entity,
        &ComputedNode,
        &UiGlobalTransform,
        &ComputedStackIndex,
        &InheritedVisibility,
        Option<&CalculatedClip>,
    ),
    p: Vec2,
) -> bool {
    n.4.get() && n.1.contains_point(*n.2, p) && n.5.is_none_or(|c| c.contains_point(p))
}

pub(crate) fn tocca(
    mut p: ResMut<Puntatore>,
    mut fuoco: ResMut<Fuoco>,
    nodi: Query<Nodo, Or<(With<Premibile>, With<Ferma>)>>,
    premibili: Query<&Premibile>,
    mut stati: Query<(Entity, &mut Tatto)>,
    mut fatti: MessageWriter<Premuto>,
) {
    let sotto = p.posto.and_then(|q| {
        nodi.iter()
            .filter(|n| dentro(n, q))
            .max_by_key(|n| n.3.0)
            .map(|n| n.0)
    });
    let vivo = |e: Entity| premibili.get(e).is_ok_and(|p| p.attivo);
    p.sopra = sotto.filter(|e| vivo(*e));
    p.a_vuoto = p.appena_giu && sotto.is_some_and(|e| premibili.get(e).is_ok_and(|p| !p.attivo));
    if p.appena_giu {
        p.preso = p.sopra;
        fuoco.tastiera = false;
    }
    if p.mosso != Vec2::ZERO
        && !p.giu
        && p.sopra
            .is_some_and(|e| premibili.get(e).is_ok_and(|p| p.con_le_frecce))
    {
        fuoco.chi = p.sopra;
        fuoco.tastiera = false;
    }
    if p.appena_su {
        if let Some(e) = p.preso
            && p.sopra == Some(e)
        {
            fatti.write(Premuto(e));
        }
        p.preso = None;
    }
    if fuoco.chi.is_some_and(|e| !vivo(e)) {
        fuoco.chi = None;
    }
    for (e, mut t) in &mut stati {
        t.set_if_neq(Tatto {
            sopra: p.sopra == Some(e) && p.preso.is_none_or(|q| q == e),
            giu: p.preso == Some(e),
            fuoco: fuoco.tastiera && fuoco.chi == Some(e),
        });
    }
}

/// La levetta conta come una freccia: parte subito e poi si ripete.
#[derive(Default)]
pub(crate) struct Levetta {
    dove: Option<Mossa>,
    attesa: f32,
}

pub(crate) fn leggi_mosse(
    tempo: Res<Time<Real>>,
    tasti: Res<ButtonInput<KeyCode>>,
    pad: Query<&Gamepad>,
    schermo: Res<Schermo>,
    digitando: Res<Digitando>,
    mut lev: Local<Levetta>,
    mut mosse: MessageWriter<Mossa>,
) {
    if schermo.in_guida() {
        return;
    }
    // in modalità foto frecce, levette e barra muovono la macchina fotografica: al pannello restano Tab, Invio e la croce
    let foto = schermo.pagina() == crate::stato::Pagina::Foto;
    let mut di = |k: KeyCode, m: Mossa| {
        if tasti.just_pressed(k) && !(foto && k != KeyCode::Enter && k != KeyCode::NumpadEnter) {
            mosse.write(m);
        }
    };
    di(KeyCode::ArrowUp, Mossa::Su);
    di(KeyCode::ArrowDown, Mossa::Giu);
    di(KeyCode::Enter, Mossa::Conferma);
    di(KeyCode::NumpadEnter, Mossa::Conferma);
    if !digitando.0 {
        di(KeyCode::ArrowLeft, Mossa::Sinistra);
        di(KeyCode::ArrowRight, Mossa::Destra);
        di(KeyCode::Space, Mossa::Conferma);
        di(KeyCode::KeyQ, Mossa::SchedaPrima);
        di(KeyCode::KeyE, Mossa::SchedaDopo);
        if tasti.just_pressed(KeyCode::Tab) {
            let indietro = tasti.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
            mosse.write(if indietro { Mossa::Su } else { Mossa::Giu });
        }
    }
    let mut spinta = Vec2::ZERO;
    for g in &pad {
        for (b, m) in [
            (GamepadButton::DPadUp, Mossa::Su),
            (GamepadButton::DPadDown, Mossa::Giu),
            (GamepadButton::DPadLeft, Mossa::Sinistra),
            (GamepadButton::DPadRight, Mossa::Destra),
            (GamepadButton::South, Mossa::Conferma),
            (GamepadButton::East, Mossa::Indietro),
            (GamepadButton::LeftTrigger, Mossa::SchedaPrima),
            (GamepadButton::RightTrigger, Mossa::SchedaDopo),
        ] {
            if g.just_pressed(b) {
                mosse.write(m);
            }
        }
        if !foto {
            spinta += g.left_stick();
        }
    }
    let dove = if spinta.length() < 0.55 {
        None
    } else if spinta.x.abs() > spinta.y.abs() {
        Some(if spinta.x > 0.0 {
            Mossa::Destra
        } else {
            Mossa::Sinistra
        })
    } else {
        Some(if spinta.y > 0.0 {
            Mossa::Su
        } else {
            Mossa::Giu
        })
    };
    lev.attesa -= tempo.delta_secs();
    if let Some(m) = dove
        && (lev.dove != dove || lev.attesa <= 0.0)
    {
        lev.attesa = if lev.dove == dove { 0.12 } else { 0.38 };
        mosse.write(m);
    }
    lev.dove = dove;
}

/// Quale dei rettangoli (centro, metà misura) si raggiunge da `da` andando in una direzione: il più vicino, ma chi sta
/// di lato conta come più lontano.
pub fn vicino(da: (Vec2, Vec2), dir: Vec2, altri: &[(Vec2, Vec2)]) -> Option<usize> {
    let lato = Vec2::new(dir.y.abs(), dir.x.abs());
    altri
        .iter()
        .enumerate()
        .filter_map(|(i, (c, m))| {
            let d = *c - da.0;
            let avanti = d.dot(dir);
            if avanti <= 1.0 {
                return None;
            }
            // spazio vuoto lungo la direzione e di traverso
            let vuoto = (avanti - (m.dot(dir.abs()) + da.1.dot(dir.abs()))).max(0.0);
            let traverso = (d.dot(lato).abs() - (m.dot(lato) + da.1.dot(lato))).max(0.0);
            // chi è già accanto (stessa riga) non si raggiunge andando su o giù
            if vuoto <= 0.0 && traverso > 0.0 {
                return None;
            }
            // di lato si resta sulla riga: in diagonale si va solo verso qualcosa di lontano (un altro pannello)
            if dir.x != 0.0 && traverso > vuoto {
                return None;
            }
            Some((i, vuoto + traverso * 3.0 + d.dot(lato).abs() * 0.12))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

/// Sposta il fuoco con le frecce e fa partire il nodo con la conferma.
pub(crate) fn naviga(
    mut mosse: MessageReader<Mossa>,
    mut fuoco: ResMut<Fuoco>,
    nodi: Query<(
        Entity,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        &Premibile,
        Has<crate::elementi::Cursore>,
    )>,
    primi: Query<Entity, With<PrimoFuoco>>,
    digitando: Res<Digitando>,
    mut fatti: MessageWriter<Premuto>,
) {
    for m in mosse.read() {
        let dir = match m {
            Mossa::Su => Vec2::NEG_Y,
            Mossa::Giu => Vec2::Y,
            Mossa::Sinistra => Vec2::NEG_X,
            Mossa::Destra => Vec2::X,
            Mossa::Conferma => {
                if let Some(e) = fuoco.chi
                    && fuoco.tastiera
                {
                    fatti.write(Premuto(e));
                } else if !digitando.0 {
                    fuoco.tastiera = true;
                }
                continue;
            }
            _ => continue,
        };
        let v: Vec<_> = nodi
            .iter()
            .filter(|n| n.3.get() && n.4.attivo && n.4.con_le_frecce)
            .collect();
        let qui = fuoco.chi.and_then(|e| v.iter().find(|n| n.0 == e));
        // sul cursore sinistra e destra cambiano il valore
        if qui.is_some_and(|n| n.5) && dir.x != 0.0 {
            fuoco.tastiera = true;
            continue;
        }
        let rett = |n: &(
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            &Premibile,
            bool,
        )| { (n.2.translation, n.1.size() * 0.5) };
        fuoco.chi = match qui {
            Some(n) => {
                let altri: Vec<_> = v.iter().filter(|x| x.0 != n.0).collect();
                let r: Vec<_> = altri.iter().map(|x| rett(x)).collect();
                vicino(rett(n), dir, &r).map_or(Some(n.0), |i| Some(altri[i].0))
            }
            // senza un primo indicato: quello più in alto, poi quello più a sinistra
            None => primi.iter().next().or_else(|| {
                let posto = |n: &Entity| {
                    let t = v
                        .iter()
                        .find(|x| x.0 == *n)
                        .map_or(Vec2::ZERO, |x| x.2.translation);
                    (t.y as i32 / 8, t.x as i32)
                };
                v.iter().map(|n| n.0).min_by_key(posto)
            }),
        };
        fuoco.tastiera = true;
    }
}

/// Rotella sui contenuti che scorrono, e scorrimento che segue il fuoco della tastiera.
pub(crate) fn scorri(
    p: Res<Puntatore>,
    fuoco: Res<Fuoco>,
    mut contenuti: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            &mut ScrollPosition,
        ),
        With<Scorre>,
    >,
    nodi: Query<(&ComputedNode, &UiGlobalTransform)>,
    padri: Query<&ChildOf>,
    mut prima: Local<Option<Entity>>,
) {
    let limita = |n: &ComputedNode, v: f32| {
        let fuori = (n.content_size.y - n.size().y).max(0.0) * n.inverse_scale_factor;
        v.clamp(0.0, fuori)
    };
    if p.rotella != 0.0
        && let Some(q) = p.posto
    {
        for (n, t, vis, mut s) in &mut contenuti {
            if vis.get() && n.contains_point(*t, q) {
                let nuovo = limita(n, s.0.y - p.rotella * 72.0);
                if nuovo != s.0.y {
                    s.0.y = nuovo;
                }
            }
        }
    }
    let nuovo = fuoco.chi.filter(|_| fuoco.tastiera);
    if *prima == nuovo {
        return;
    }
    *prima = nuovo;
    let Some(e) = nuovo else { return };
    let Ok((ne, te)) = nodi.get(e) else { return };
    for su in padri.iter_ancestors(e) {
        let Ok((n, t, _, mut s)) = contenuti.get_mut(su) else {
            continue;
        };
        let k = n.inverse_scale_factor;
        let (sopra, sotto) = (
            te.translation.y - ne.size().y / 2.0 - (t.translation.y - n.size().y / 2.0),
            te.translation.y + ne.size().y / 2.0 - (t.translation.y + n.size().y / 2.0),
        );
        let margine = 24.0;
        let sposta = if sopra * k < margine {
            sopra * k - margine
        } else if sotto * k > -margine {
            sotto * k + margine
        } else {
            0.0
        };
        if sposta != 0.0 {
            s.0.y = limita(n, s.0.y + sposta);
        }
    }
}

/// Barra sottile a destra dei contenuti che non ci stanno.
#[derive(Component)]
pub(crate) struct Barra;

pub(crate) fn barre(
    contenuti: Query<(Entity, &ComputedNode, &ScrollPosition, Option<&Children>), With<Scorre>>,
    mut barre: Query<(&mut Node, &mut BackgroundColor), With<Barra>>,
    mut commands: Commands,
) {
    for (e, n, s, figli) in &contenuti {
        let barra = figli.and_then(|f| f.iter().find(|f| barre.contains(*f)));
        let Some(barra) = barra else {
            commands.entity(e).with_child((
                Barra,
                bevy::ui::IgnoreScroll(BVec2::TRUE),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    width: px(4),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
            continue;
        };
        let Ok((mut b, mut c)) = barre.get_mut(barra) else {
            continue;
        };
        let (vede, tutto) = (n.size().y, n.content_size.y);
        let serve = tutto > vede + 2.0 && vede > 0.0;
        c.set_if_neq(BackgroundColor(if serve {
            crate::tema::SUPERFICIE_VIVA
        } else {
            Color::NONE
        }));
        if !serve {
            if b.height != px(0) {
                (b.top, b.height) = (px(0), px(0));
            }
            continue;
        }
        let k = n.inverse_scale_factor;
        let nuovo = (px(s.0.y * vede / tutto), px(vede * k * vede / tutto));
        if (b.top, b.height) != nuovo {
            (b.top, b.height) = nuovo;
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn frecce_tra_le_righe() {
        let m = Vec2::new(50.0, 10.0);
        // due colonne, due righe
        let r = [
            (Vec2::new(0.0, 0.0), m),
            (Vec2::new(120.0, 0.0), m),
            (Vec2::new(0.0, 30.0), m),
            (Vec2::new(120.0, 30.0), m),
        ];
        let altri = |i: usize| -> Vec<_> {
            r.iter()
                .enumerate()
                .filter(|x| x.0 != i)
                .map(|x| *x.1)
                .collect()
        };
        // dalla prima: destra = 1, giù = 2 (negli elenchi senza la prima: 0 e 1)
        assert_eq!(vicino(r[0], Vec2::X, &altri(0)), Some(0));
        assert_eq!(vicino(r[0], Vec2::Y, &altri(0)), Some(1));
        assert_eq!(vicino(r[0], Vec2::NEG_Y, &altri(0)), None);
        assert_eq!(vicino(r[3], Vec2::NEG_X, &altri(3)), Some(2));
    }

    #[test]
    fn di_lato_si_resta_sulla_riga() {
        let m = Vec2::new(40.0, 16.0);
        let qui = (Vec2::new(0.0, 42.0), m);
        // il vicino in alto a destra no, il pannello lontano sì
        assert_eq!(vicino(qui, Vec2::X, &[(Vec2::new(82.0, 0.0), m)]), None);
        assert_eq!(
            vicino(qui, Vec2::X, &[(Vec2::new(900.0, 400.0), m)]),
            Some(0)
        );
    }

    #[test]
    fn preferisce_chi_sta_davanti() {
        let m = Vec2::splat(10.0);
        let altri = [(Vec2::new(200.0, 40.0), m), (Vec2::new(5.0, 90.0), m)];
        assert_eq!(vicino((Vec2::ZERO, m), Vec2::Y, &altri), Some(1));
    }
}
