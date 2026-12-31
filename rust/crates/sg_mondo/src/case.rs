//! Le case attorno a chi gioca, in quattro livelli di dettaglio, e le luci dei negozi.
//!
//! Ogni livello ha i suoi gruppi (una geometria per i muri e una per i vetri). Quale livello si vede lo decide lo
//! shader casa per casa (`case.wesl`): qui si costruiscono i gruppi prima che servano e si dice a ogni gruppo, con il
//! suo `MeshTag`, quali gruppi più fini sono già pronti. Così un dettaglio in ritardo non lascia mai un buco.

use crate::luci::{Lampioni, Negozio};
use crate::magazzino::Magazzino;
use crate::pezzi::Raggi;
use crate::spazio::{Occhio, PosizioneOcchio, Radice, SeguiOcchio, posto};
use bevy::camera::visibility::VisibleEntities;
use bevy::light::NotShadowCaster;
use bevy::math::{DVec2, DVec3};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_forme::edifici::casa::{Luce, Uscita};
use sg_forme::edifici::gruppo::{Dettaglio, Fonte, Mondo, costruisci};
use sg_forme::edifici::guscio::Guscio;
use sg_forme::edifici::tetto::Livello;
use sg_grafica::ambiente::{Ambiente, AmbienteGpu, luci_accese};
use sg_grafica::case::{MaterialiCase, a_mesh};
use sg_grafica::regole::Regole;
use std::collections::HashMap;

/// Lato dei gruppi e distanza a cui finisce ogni livello: gli stessi numeri di `case.wesl`.
const LATI: [f64; 4] = [62.5, 125.0, 500.0, 4000.0];
/// La qualità moltiplica le prime due.
const FINE: [f64; 4] = [60.0, 185.0, 2400.0, 8200.0];
/// Si comincia a costruire tanti metri prima (a 130 km/h sono 36 m al secondo).
const ANTICIPO: [f64; 4] = [75.0, 130.0, 300.0, 0.0];

/// Quante luci vere hanno i negozi, e fin dove.
const LUCI: usize = 12;
const RAGGIO_LUCI: f64 = 70.0;

/// Passo della scala delle distanze (lo stesso di `case.wesl`).
const PASSO_SCALA: f64 = 0.05;
/// Nelle ombre le case con tutti i dettagli arrivano solo fin qui, rispetto a quelle che si vedono (come in `case.wesl`).
const OMBRA_FINE: f64 = 0.45;
/// Primo bit della scala nel `MeshTag`: prima ci sono il livello (2) e le parti pronte (16).
const BIT_SCALA: u32 = 18;

type Chiave = (u8, i32, i32);

struct Gruppo {
    /// Geometria della neve, tenuta da parte finché non nevica.
    neve: Option<Guscio>,
    bianco: Option<Entity>,
    muri: Option<Entity>,
    vetri: Option<Entity>,
    luci: Vec<(DVec3, Luce)>,
    lavoro: Option<Task<Uscita>>,
    pronto: bool,
    tag: u32,
}

#[derive(Resource, Default)]
pub struct Case {
    gruppi: HashMap<Chiave, Gruppo>,
    mancanti: Option<usize>,
    /// [`Magazzino::confini`] all'ultimo giro.
    confini: u32,
    nevica: bool,
    /// Vetrine arrivate e non ancora nella mappa della luce a terra.
    luci_nuove: bool,
    /// `Regole::case` in passi di [`PASSO_SCALA`]: viaggia nel `MeshTag`, così lo shader usa lo stesso numero.
    scala: u32,
}

impl Case {
    /// Distanza a cui finisce un livello, con la qualità scelta.
    fn fine(&self, l: usize) -> f64 {
        if l < 2 {
            FINE[l] * self.scala as f64 * PASSO_SCALA
        } else {
            FINE[l]
        }
    }
    /// Tutte le case che servono attorno al punto attuale ci sono.
    pub fn pronte(&self) -> bool {
        self.mancanti == Some(0)
    }
}

fn origine(k: Chiave) -> DVec2 {
    DVec2::new(k.1 as f64, k.2 as f64) * LATI[k.0 as usize]
}

/// Distanza in pianta dal quadrato del gruppo.
fn distanza(k: Chiave, o: DVec3) -> f64 {
    let (a, l) = (origine(k), LATI[k.0 as usize]);
    let d = |v: f64, m: f64| (m - v).max(v - m - l).max(0.0);
    d(o.x, a.x).hypot(d(o.z, a.y))
}

/// Il gruppo tocca almeno un tassello con dei dati, e la sua regione è caricata? `None` = non c'è niente.
fn esiste(mag: &Magazzino, k: Chiave) -> Option<bool> {
    let a = origine(k);
    let t = IdTassello::che_contiene(a.x + 0.1, a.y + 0.1);
    let largo = (LATI[k.0 as usize] / LATO_TASSELLO).ceil() as i32;
    (0..largo * largo)
        .map(|i| IdTassello::new(t.ix + i % largo, t.iz + i / largo))
        .find(|id| mag.esiste(*id))
        .map(|id| mag.viva(id))
}

fn lavora(mag: &Magazzino, k: Chiave) -> Uscita {
    let o = origine(k);
    let lato = LATI[k.0 as usize];
    let primo = IdTassello::che_contiene(o.x + 0.1, o.y + 0.1);
    let Some(reg) = (0..8)
        .flat_map(|z| (0..8).map(move |x| IdTassello::new(primo.ix + x, primo.iz + z)))
        .find_map(|id| mag.regione_di(id))
    else {
        return Uscita::default();
    };
    let sagome = k.0 == 3;
    // le sagome non guardano le case attorno: bastano i tasselli del gruppo
    let bordo = if sagome { 0 } else { 1 };
    let largo = (lato / LATO_TASSELLO).ceil() as i32;
    let tasselli: Vec<_> = (-bordo..largo + bordo)
        .flat_map(|z| {
            (-bordo..largo + bordo).map(move |x| IdTassello::new(primo.ix + x, primo.iz + z))
        })
        .filter_map(|id| mag.tassello(id))
        .collect();
    let fonti: Vec<Fonte> = tasselli
        .iter()
        .map(|t| Fonte {
            id: t.id,
            edifici: &t.dati.edifici,
        })
        .collect();
    let fini: HashMap<IdTassello, usize> = tasselli
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id, i))
        .collect();
    let terreno = |x: f64, z: f64| {
        let id = IdTassello::che_contiene(x, z);
        match fini.get(&id) {
            Some(i) => {
                let (a, b) = id.angolo();
                tasselli[*i].dati.quote.altezza(x - a, z - b)
            }
            None => mag.quota_larga(x, z) as f64,
        }
    };
    let m = Mondo {
        fonti: &fonti,
        terreno: &terreno,
        rete: &reg.rete,
        urbano: &reg.regione.urbano,
        paesi: &reg.paesi,
    };
    let dettaglio = match k.0 {
        0 => Dettaglio::Casa(Livello::Vicino),
        1 => Dettaglio::Casa(Livello::Medio),
        2 => Dettaglio::Casa(Livello::Lontano),
        _ => Dettaglio::Sagoma,
    };
    let mut u = costruisci(&m, o, lato, dettaglio);
    for g in [&mut u.muri, &mut u.vetri, &mut u.neve] {
        g.salda();
    }
    u
}

/// Il gruppo di case (62,5 m, dettaglio pieno) che contiene il punto, con la sua origine: per gli esempi.
pub fn gruppo_vicino(mag: &Magazzino, x: f64, z: f64) -> (DVec2, Uscita) {
    let k = (
        0,
        (x / LATI[0]).floor() as i32,
        (z / LATI[0]).floor() as i32,
    );
    (origine(k), lavora(mag, k))
}

/// I gruppi che servono, con la loro urgenza. Quelli di una regione non ancora caricata arriveranno con lei.
fn elenca(mag: &Magazzino, case: &Case, o: DVec3) -> Vec<(Chiave, f64)> {
    let mut v = Vec::new();
    for (l, lato) in LATI.iter().enumerate() {
        let massimo = case.fine(l) * 1.08 + ANTICIPO[l];
        let n = (massimo / lato).ceil() as i32;
        let (cx, cz) = ((o.x / lato).floor() as i32, (o.z / lato).floor() as i32);
        for z in cz - n..=cz + n {
            for x in cx - n..=cx + n {
                let k = (l as u8, x, z);
                let d = distanza(k, o);
                // chi c'è già resta un po' più a lungo: niente avanti e indietro
                let resta = if case.gruppi.contains_key(&k) {
                    lato * 0.4
                } else {
                    0.0
                };
                if d > massimo + resta {
                    continue;
                }
                if esiste(mag, k) != Some(true) {
                    continue;
                }
                // prima i livelli larghi vicini, poi i dettagli: subito qualcosa da vedere
                v.push((k, d + [120.0, 0.0, 40.0, 2500.0][l]));
            }
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn aggiorna(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    mat: Option<Res<MaterialiCase>>,
    raggi: Res<Raggi>,
    occhio: Res<PosizioneOcchio>,
    radice: Res<Radice>,
    mut case: ResMut<Case>,
    mut forme: ResMut<Assets<Mesh>>,
    (regole, mut lampioni, gpu): (Res<Regole>, ResMut<Lampioni>, Res<AmbienteGpu>),
    mut visibili: Query<&mut Visibility>,
) {
    let _orologio = crate::Orologio::di("case");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let case = &mut *case;
    case.scala = (f64::from(regole.case) / PASSO_SCALA)
        .round()
        .clamp(1.0, 200.0) as u32;
    // una regione aggiunta adesso: le sagome lontane a cavallo del vecchio bordo sono incomplete
    if case.confini != mag.confini() {
        case.confini = mag.confini();
        case.gruppi.retain(|k, g| {
            if k.0 < 3 {
                return true;
            }
            for e in [g.muri, g.vetri, g.bianco].into_iter().flatten() {
                commands.entity(e).despawn();
            }
            false
        });
    }
    // 1. lavori finiti
    let (mut finiti, mut in_corso) = (0, 0);
    for (k, g) in &mut case.gruppi {
        let Some(t) = &mut g.lavoro else { continue };
        if finiti >= raggi.per_fotogramma {
            in_corso += 1;
            continue;
        }
        let Some(u) = block_on(poll_once(t)) else {
            in_corso += 1;
            continue;
        };
        finiti += 1;
        g.lavoro = None;
        g.pronto = true;
        let o = origine(*k);
        let (cella, scarto) = posto(DVec3::new(o.x, 0.0, o.y));
        g.luci = u
            .luci
            .iter()
            .map(|l| (DVec3::new(o.x, 0.0, o.y) + l.p.as_dvec3(), *l))
            .collect();
        if k.0 == 1 && !g.luci.is_empty() {
            let v = g
                .luci
                .iter()
                .map(|(p, l)| Negozio {
                    p: *p + DVec3::new(l.fuori.x as f64, 0.0, l.fuori.y as f64) * l.esce as f64,
                    fuori: l.fuori,
                    larga: l.larga,
                })
                .collect();
            lampioni.negozi.insert((k.1, k.2), v);
            case.luci_nuove = true;
        }
        let base = (
            Transform::from_translation(scarto),
            cella,
            ChildOf(radice.0),
            MeshTag::new(k.0 as u32),
        );
        g.tag = k.0 as u32;
        g.neve = (!u.neve.vuoto()).then_some(u.neve);
        if !u.muri.vuoto() {
            let mut e = commands.spawn((
                Triangoli(k.0, u.muri.triangoli()),
                Mesh3d(forme.add(a_mesh(u.muri))),
                MeshMaterial3d(mat.muri.clone()),
                base.clone(),
            ));
            if k.0 > 1 {
                e.insert(NotShadowCaster);
            } else {
                e.insert(FaOmbra);
                if !regole.ombre_case {
                    e.insert(NotShadowCaster);
                }
            }
            g.muri = Some(e.id());
        }
        if !u.vetri.vuoto() {
            g.vetri = Some(
                commands
                    .spawn((
                        Triangoli(k.0, u.vetri.triangoli()),
                        Mesh3d(forme.add(a_mesh(u.vetri))),
                        MeshMaterial3d(mat.vetri.clone()),
                        base,
                        NotShadowCaster,
                    ))
                    .id(),
            );
        }
    }
    // la neve sulle sporgenze va alla scheda video solo se può esserci: nevica o si è molto in alto
    let nevica = gpu.suolo.z > 0.01 || occhio.0.y as f32 > gpu.nuvole.w - 300.0;
    if nevica != case.nevica {
        case.nevica = nevica;
        for g in case.gruppi.values() {
            if let Some(e) = g.bianco
                && let Ok(mut v) = visibili.get_mut(e)
            {
                v.set_if_neq(if nevica {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
    if nevica {
        for (k, g) in &mut case.gruppi {
            let Some(n) = g.neve.take() else { continue };
            let o = origine(*k);
            let (cella, scarto) = posto(DVec3::new(o.x, 0.0, o.y));
            let e = commands.spawn((
                Triangoli(k.0, n.triangoli()),
                Mesh3d(forme.add(a_mesh(n))),
                MeshMaterial3d(mat.muri.clone()),
                Transform::from_translation(scarto),
                cella,
                ChildOf(radice.0),
                MeshTag::new(g.tag),
                NotShadowCaster,
            ));
            g.bianco = Some(e.id());
        }
    }
    // 2. che cosa serve
    let mut voglie = elenca(&mag, case, occhio.0);
    voglie.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut mancanti = mag.in_arrivo();
    for (k, _) in &voglie {
        if case.gruppi.contains_key(k) {
            continue;
        }
        if in_corso >= raggi.lavori {
            mancanti += 1;
            continue;
        }
        in_corso += 1;
        let (m, q) = (mag.clone(), *k);
        case.gruppi.insert(
            *k,
            Gruppo {
                neve: None,
                bianco: None,
                muri: None,
                vetri: None,
                luci: Vec::new(),
                lavoro: Some(AsyncComputeTaskPool::get().spawn(async move { lavora(&m, q) })),
                pronto: false,
                tag: u32::MAX,
            },
        );
    }
    case.mancanti = Some(mancanti + in_corso);
    // la mappa della luce a terra si rifà una volta sola, quando ci sono tutte
    if case.luci_nuove && mancanti + in_corso == 0 {
        case.luci_nuove = false;
        lampioni.versione += 1;
    }
    // 3. via quello che non serve
    let servono: std::collections::HashSet<Chiave> = voglie.iter().map(|v| v.0).collect();
    case.gruppi.retain(|k, g| {
        let tieni = servono.contains(k);
        if !tieni {
            for e in [g.muri, g.vetri, g.bianco].into_iter().flatten() {
                commands.entity(e).despawn();
            }
            if k.0 == 1 {
                lampioni.negozi.remove(&(k.1, k.2));
            }
        }
        tieni
    });
    // 4. a ogni gruppo quali gruppi più fini ci sono
    let mut nuovi = Vec::new();
    for (k, g) in &case.gruppi {
        if !g.pronto {
            continue;
        }
        // il quadrato è diviso in n x n parti; ognuna può contenere più gruppi del livello più fine
        let n = if k.0 == 1 { 2 } else { 4 };
        let sotto_lato = if k.0 == 0 {
            LATI[0]
        } else {
            LATI[k.0 as usize - 1]
        };
        let parte = (LATI[k.0 as usize] / sotto_lato).round() as i32 / n;
        let mut tag = k.0 as u32 | case.scala << BIT_SCALA;
        for i in 0..if k.0 == 0 { 0 } else { n * n } {
            let (x, z) = ((k.1 * n + i % n) * parte, (k.2 * n + i / n) * parte);
            let c_e = |a: i32| {
                let sotto = (k.0 - 1, x + a % parte, z + a / parte);
                match case.gruppi.get(&sotto) {
                    Some(s) => s.pronto,
                    // fuori dai dati non c'è niente da aspettare
                    None => esiste(&mag, sotto).is_none(),
                }
            };
            // almeno un gruppo vero, e nessuno che manca
            if (0..parte * parte).all(c_e)
                && (0..parte * parte).any(|a| {
                    case.gruppi
                        .contains_key(&(k.0 - 1, x + a % parte, z + a / parte))
                })
            {
                tag |= 1 << (2 + i);
            }
        }
        if tag != g.tag {
            nuovi.push((*k, tag));
        }
    }
    for (k, tag) in nuovi {
        if let Some(g) = case.gruppi.get_mut(&k) {
            g.tag = tag;
            for e in [g.muri, g.vetri, g.bianco].into_iter().flatten() {
                commands.entity(e).insert(MeshTag::new(tag));
            }
        }
    }
    // 5. un gruppo costruito in anticipo, o tutto dentro la distanza del livello più fine, non ha niente da disegnare
    for (k, g) in &case.gruppi {
        if !g.pronto {
            continue;
        }
        let l = LATI[k.0 as usize];
        let c = origine(*k) + l / 2.0 - DVec2::new(occhio.0.x, occhio.0.z);
        let lontano = (c.abs() + l / 2.0).length();
        let quanti = if k.0 == 1 { 4 } else { 16 };
        // la casa può sporgere dal gruppo, il suo centro no
        let presto = distanza(*k, occhio.0) > case.fine(k.0 as usize) * 1.07 + 1.0;
        let tutto = k.0 > 0
            && g.tag >> 2 & 0xffff == (1 << quanti) - 1
            && lontano
                < case.fine(k.0 as usize - 1) * if k.0 == 1 { OMBRA_FINE } else { 1.0 } * 0.92;
        for e in [g.muri, g.vetri, g.bianco.filter(|_| nevica)]
            .into_iter()
            .flatten()
        {
            if let Ok(mut v) = visibili.get_mut(e) {
                v.set_if_neq(if tutto || presto {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        }
    }
}

/// Triangoli di un pezzo, per i conti di `SG_CONTI`.
#[derive(Component)]
struct Triangoli(u8, usize);

/// Con la variabile `SG_CONTI` scrive quanti disegni e triangoli di case vede la telecamera (ombre escluse).
fn conta(
    case: Res<Case>,
    pezzi: Query<&Triangoli>,
    occhi: Query<&VisibleEntities, With<Occhio>>,
    mut fermo: Local<u32>,
    mut vuole: Local<Option<bool>>,
) {
    if !*vuole.get_or_insert_with(|| std::env::var("SG_CONTI").is_ok()) {
        return;
    }
    let mut v = [[0usize; 2]; 4];
    for t in occhi
        .iter()
        .flat_map(|o| o.entities.values().flatten())
        .filter_map(|e| pezzi.get(*e).ok())
    {
        v[t.0 as usize][0] += 1;
        v[t.0 as usize][1] += t.1;
    }
    let somma = v.iter().fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]]);
    *fermo = if case.pronte() && somma[0] > 0 {
        *fermo + 1
    } else {
        0
    };
    if *fermo == 5 {
        println!(
            "case viste (disegni, triangoli): vicino {:?} medio {:?} lontano {:?} sagome {:?}, in tutto {somma:?}",
            v[0], v[1], v[2], v[3]
        );
    }
}

/// Le luci vere dei negozi: sempre le stesse entità, spostate sulle vetrine più vicine.
#[derive(Component)]
struct LuceNegozio(Option<DVec3>);

fn prepara_luci(mut commands: Commands, radice: Res<Radice>) {
    for _ in 0..LUCI {
        commands.spawn((
            Name::new("luce di negozio"),
            LuceNegozio(None),
            PointLight {
                intensity: 0.0,
                range: 9.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            big_space::prelude::CellCoord::default(),
            ChildOf(radice.0),
            Visibility::Hidden,
        ));
    }
}

/// Muri vicini: fanno ombra, se chi gioca non l'ha spenta.
#[derive(Component)]
struct FaOmbra;

fn ombre(
    regole: Res<Regole>,
    case: Res<Case>,
    occhio: Res<PosizioneOcchio>,
    muri: Query<Has<NotShadowCaster>, With<FaOmbra>>,
    mut commands: Commands,
) {
    for (k, g) in &case.gruppi {
        let Some((e, spenta)) = g.muri.and_then(|e| Some((e, muri.get(e).ok()?))) else {
            continue;
        };
        let limite = if k.0 == 0 {
            case.fine(0) * OMBRA_FINE
        } else {
            f64::MAX
        };
        let fa = regole.ombre_case && distanza(*k, occhio.0) < limite * 1.07 + 1.0;
        if fa && spenta {
            commands.entity(e).remove::<NotShadowCaster>();
        } else if !fa && !spenta {
            commands.entity(e).insert(NotShadowCaster);
        }
    }
}

fn accendi(
    case: Res<Case>,
    (amb, regole): (Res<Ambiente>, Res<Regole>),
    occhio: Res<PosizioneOcchio>,
    mut luci: Query<(
        &mut LuceNegozio,
        &mut PointLight,
        &mut Transform,
        &mut big_space::prelude::CellCoord,
        &mut Visibility,
    )>,
) {
    let accese = luci_accese(&amb);
    if accese <= 0.0 {
        for (mut n, _, _, _, mut v) in &mut luci {
            if n.0.is_some() {
                n.0 = None;
            }
            v.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let mut vicine: Vec<(f64, DVec3, Luce)> = case
        .gruppi
        .iter()
        .filter(|(k, _)| k.0 == 1)
        .flat_map(|(_, g)| g.luci.iter())
        .map(|(p, l)| (p.distance(occhio.0), *p, *l))
        .filter(|l| l.0 < RAGGIO_LUCI)
        .collect();
    vicine.sort_by(|a, b| a.0.total_cmp(&b.0));
    vicine.truncate(LUCI.min(regole.luci / 3));
    // chi è già acceso resta dov'è: si spostano solo le luci libere
    let gia: Vec<DVec3> = luci.iter().filter_map(|l| l.0.0).collect();
    let mut nuove: Vec<_> = vicine.iter().filter(|v| !gia.contains(&v.1)).collect();
    for (mut n, mut luce, mut t, mut cella, mut vis) in &mut luci {
        let mia = n.0.and_then(|p| vicine.iter().find(|v| v.1 == p));
        let v = match mia {
            Some(v) => v,
            None => match nuove.pop() {
                Some(v) => {
                    n.0 = Some(v.1);
                    let (c, s) = posto(v.1);
                    cella.set_if_neq(c);
                    t.translation = s;
                    v
                }
                None => {
                    n.0 = None;
                    vis.set_if_neq(Visibility::Hidden);
                    continue;
                }
            },
        };
        vis.set_if_neq(Visibility::Inherited);
        // si spegne piano verso il limite: nessuna luce che appare di colpo
        let f = (1.0 - ((v.0 - RAGGIO_LUCI * 0.7) / (RAGGIO_LUCI * 0.3)).clamp(0.0, 1.0)) as f32;
        let [r, g, b] = v.2.colore;
        luce.color = Color::linear_rgb(r, g, b);
        luce.intensity = v.2.forza * f * accese;
        luce.range = v.2.raggio;
    }
}

pub struct CasePlugin;

impl Plugin for CasePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Case>()
            .add_systems(Startup, prepara_luci)
            .add_systems(
                Update,
                (aggiorna, ombre, accendi, conta)
                    .chain()
                    .before(SeguiOcchio),
            );
    }
}
