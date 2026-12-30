//! L'arredo attorno a chi gioca: oggetti ripetuti, stazione, gallerie, ferrovie, funivie, semafori accesi.
//!
//! Per ogni tassello un lavoro in secondo piano dà l'elenco degli oggetti e le geometrie uniche. Gli oggetti ripetuti
//! usano una geometria per modello e livello, condivisa da tutte le copie (la scheda video le disegna insieme); il
//! livello lo decide la distanza, oggetto per oggetto. Le geometrie uniche si accendono e si spengono per distanza.

use crate::luci::Lampioni;
use crate::magazzino::{Magazzino, distanza};
use crate::pezzi::{Raggi, a_mesh};
use crate::spazio::{PosizioneOcchio, Radice, SeguiOcchio, posto};
use bevy::light::NotShadowCaster;
use bevy::math::{DVec2, DVec3};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use big_space::prelude::CellCoord;
use sg_dati::coord::IdTassello;
use sg_forme::arredo::opere::{self, Linea};
use sg_forme::arredo::stazione::{self, Opera};
use sg_forme::arredo::{Modello, Oggetto, accesa, posti, strada};
use sg_forme::forma::{Forma, Pennello};
use sg_forme::lampioni::Lampione;
use sg_forme::rete::sul_segmento;
use sg_forme::strade::Attorno;
use sg_forme::strato::Strato;
use sg_grafica::ambiente::{Ambiente, luci_accese};
use sg_grafica::arredo::{MaterialiArredo, TavolaInCorso};
use sg_grafica::regole::Regole;
use std::collections::HashMap;

/// Fin dove si preparano i tasselli (m).
const RAGGIO: f64 = 1150.0;
/// Fin dove si vedono le dighe.
const RAGGIO_DIGHE: f64 = 8000.0;
/// Quanti semafori illuminano davvero la strada, e fin dove.
const LUCI: usize = 8;
const RAGGIO_LUCI: f64 = 55.0;
/// Fin dove si muovono funivie e funicolari.
const RAGGIO_LINEE: f64 = 3000.0;

struct Fatto {
    oggetti: Vec<Oggetto>,
    opere: Vec<(Opera, usize)>,
    lampade: Vec<Lampione>,
}

/// Una copia nel mondo: le sue entità, se è abbastanza vicina.
struct Copia {
    o: Oggetto,
    livello: u8,
    entita: Vec<Entity>,
}

struct OperaViva {
    min: DVec3,
    max: DVec3,
    da: f32,
    a: f32,
    entita: Vec<Entity>,
    accesa: bool,
}

#[derive(Default)]
struct Posto {
    lavoro: Option<Task<Fatto>>,
    copie: Vec<Copia>,
    opere: Vec<OperaViva>,
}

type Forme = HashMap<(Modello, u8), (Option<Mesh>, Option<Mesh>, usize)>;
/// Solido, vetro, triangoli.
type Pronta = (Option<Handle<Mesh>>, Option<Handle<Mesh>>, usize);

#[derive(Resource, Default)]
pub struct ArredoVivo {
    tasselli: HashMap<IdTassello, Posto>,
    modelli: Option<Task<Forme>>,
    grezzi: Forme,
    pronti: HashMap<(Modello, u8), Pronta>,
    aloni: HashMap<Modello, Handle<Mesh>>,
    /// Funivie e funicolari delle regioni caricate, e la generazione con cui si sono contate.
    linee: Vec<Linea>,
    /// Tasselli con una diga, e di quale generazione di regioni.
    dighe: Vec<IdTassello>,
    dighe_di: Option<u32>,
    linee_di: Option<u32>,
    vetture: Vec<Copia>,
    mancanti: Option<usize>,
    /// L'ultimo giro ha ancora cambiato qualcosa.
    mosso: bool,
}

impl ArredoVivo {
    pub fn pronto(&self) -> bool {
        self.mancanti == Some(0) && !self.mosso
    }
}

/// Triangoli di un pezzo, per i conti di `SG_CONTI`: 0 oggetti, 1 opere, 2 vetri, 3 chiarori.
#[derive(Component)]
struct Triangoli(u8, usize);

/// Prepara il luogo di un tassello (strade, quote, case, alberi, lampioni) e lo passa a `f`. Legge i tasselli dal disco se
/// servono: da chiamare in secondo piano.
pub fn con_luogo<R>(
    mag: &Magazzino,
    id: IdTassello,
    f: impl FnOnce(&posti::Luogo) -> R,
) -> Option<R> {
    let reg = mag.regione_di(id)?;
    let vic = mag.vicinato(id);
    let terreno = |x: f64, z: f64| vic.quota(x, z);
    let edificio = |x: f64, z: f64, y: f64| vic.dentro_edificio(x, z, y);
    let urbano = |x: f64, z: f64| reg.regione.urbano.qui(x, z).0;
    let att = Attorno {
        terreno: &terreno,
        edificio: &edificio,
        urbano: &urbano,
    };
    let (ax, az) = id.angolo();
    let (mut alberi, mut lati) = (Vec::new(), Vec::new());
    if let Some(t) = vic.centro() {
        alberi.extend(
            t.dati.alberi.iter().map(|a| {
                glam::DVec2::new(ax + f64::from(a.x) / 100.0, az + f64::from(a.z) / 100.0)
            }),
        );
        for e in t.dati.edifici.iter().filter(|e| !e.solo_urti) {
            let c: Vec<_> = e
                .contorno
                .iter()
                .map(|p| {
                    glam::DVec2::new(ax + f64::from(p[0]) / 100.0, az + f64::from(p[1]) / 100.0)
                })
                .collect();
            lati.extend(posti::facciate(&c));
        }
    }
    let lampioni = sg_forme::lampioni::posti(&reg.rete, id, &att);
    Some(f(&posti::Luogo {
        rete: &reg.rete,
        id,
        att: &att,
        alberi: &alberi,
        lampioni: &lampioni,
        facciate: &lati,
    }))
}

fn lavora(mag: &Magazzino, id: IdTassello) -> Fatto {
    let mut f = Fatto {
        oggetti: Vec::new(),
        opere: Vec::new(),
        lampade: Vec::new(),
    };
    con_luogo(mag, id, |l| riempi(l, &mut f));
    f
}

fn riempi(l: &posti::Luogo, f: &mut Fatto) {
    let id = l.id;
    f.oggetti = posti::oggetti(l);
    let (pali, fili) = posti::linee(l);
    f.oggetti.extend(pali);
    // i lampioni dei giardini fanno luce come gli altri
    f.lampade.extend(
        f.oggetti
            .iter()
            .filter(|o| o.modello == Modello::LampioneParco)
            .map(|o| Lampione {
                piede: o.p,
                lampada: o.p + glam::DVec3::Y * f64::from(strada::LAMPADA_PARCO),
                verso: glam::DVec2::X,
                antico: true,
                neon: false,
            }),
    );
    let mut opere = opere::opere(l.rete, id, l.att.terreno, l.att.edificio, &fili);
    opere.extend(opere::nomi(l.rete, id, &f.oggetti));
    if let Some(s) = &l.rete.regione.stazione
        && stazione::tassello(s) == Some(id)
    {
        let c = stazione::costruisci(l.rete, s, id, l.att.terreno);
        opere.extend(c.opere);
        f.oggetti.extend(c.oggetti);
        f.lampade.extend(c.lampade);
    }
    f.opere = opere
        .into_iter()
        .map(|o| {
            let n = (o.solido.indici.len() + o.vetro.indici.len()) / 3;
            (o, n)
        })
        .collect();
}

/// Tutti i modelli a tutti i livelli (una volta sola, in secondo piano).
fn costruisci_modelli() -> Forme {
    let mut v = HashMap::new();
    for m in Modello::TUTTI {
        for l in 0..3u8 {
            let p = m.costruisci(l);
            let n = (p.solido.indici.len() + p.vetro.indici.len()) / 3;
            let mesh = |f: Forma| (!f.vuota()).then(|| a_mesh(f));
            v.insert((*m, l), (mesh(p.solido), mesh(p.vetro), n));
        }
    }
    v
}

/// Quadrati del chiarore: `luci` = posizione, colore x centinaia di candele, luce del semaforo (-1 = lampione).
fn quadrati(luci: &[(Vec3, Vec3, f32)]) -> Mesh {
    let mut f = Forma::default();
    for (p, c, q) in luci {
        let pen = Pennello::nuovo(Strato::Bianco).tinto(c.to_array()).con(*q);
        let i = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| f.vertice(*p, Vec3::Y, Vec2::new(x, y), &pen, 1.0));
        f.indici.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    a_mesh(f)
}

/// Le luci di un modello di semaforo: posizione locale, colore, quale luce, candele.
fn luci_semaforo(m: Modello) -> Vec<(Vec3, Vec3, u8, f32)> {
    let colori = [
        Vec3::new(1.0, 0.05, 0.02),
        Vec3::new(1.0, 0.45, 0.03),
        Vec3::new(0.05, 1.0, 0.4),
    ];
    let mut v = Vec::new();
    let mut lanterna = |c: Vec3, passo: f32, candele: f32| {
        for (k, col) in colori.iter().enumerate() {
            v.push((
                c + Vec3::new(0.0, passo * (1.0 - k as f32), -0.18),
                *col,
                k as u8,
                candele,
            ));
        }
    };
    match m {
        Modello::Semaforo | Modello::SemaforoPedoni => {
            lanterna(strada::LANTERNA, strada::PASSO_LUCI, 220.0)
        }
        Modello::SemaforoBraccio | Modello::SemaforoBraccioPedoni => {
            lanterna(strada::LANTERNA, strada::PASSO_LUCI, 220.0);
            lanterna(strada::LANTERNA_ALTA, 0.385, 420.0);
        }
        _ => {}
    }
    v
}

/// Il livello per la distanza `d`, con un po' di inerzia attorno a quello che c'è già.
fn livello(m: Modello, d: f32, k: f32, attuale: u8) -> u8 {
    for (l, fine) in m.vista().iter().enumerate() {
        let f = fine * k * if attuale as usize <= l { 1.08 } else { 1.0 };
        if d < f {
            return l as u8;
        }
    }
    255
}

fn trasforma(o: &Oggetto) -> (CellCoord, Transform) {
    let (c, s) = posto(DVec3::from_array(o.p.to_array()));
    let r = Quat::from_rotation_y(o.angolo) * Quat::from_rotation_x(o.pende);
    (c, Transform::from_translation(s).with_rotation(r))
}

/// Ciò che serve per mettere una copia nel mondo.
struct Bottega<'a> {
    radice: Entity,
    mat: &'a MaterialiArredo,
    forme: &'a mut Assets<Mesh>,
    grezzi: &'a mut Forme,
    pronti: &'a mut HashMap<(Modello, u8), Pronta>,
    aloni: &'a mut HashMap<Modello, Handle<Mesh>>,
}

impl Bottega<'_> {
    fn aggiorna(&mut self, commands: &mut Commands, c: &mut Copia, nuovo: u8) {
        for e in c.entita.drain(..) {
            commands.entity(e).despawn();
        }
        c.livello = nuovo;
        if nuovo == 255 {
            return;
        }
        let k = (c.o.modello, nuovo);
        let p = self
            .pronti
            .entry(k)
            .or_insert_with(|| {
                let (s, v, n) = self.grezzi.remove(&k).unwrap_or_default();
                (
                    s.map(|m| self.forme.add(m)),
                    v.map(|m| self.forme.add(m)),
                    n,
                )
            })
            .clone();
        let (cella, t) = trasforma(&c.o);
        let base = (cella, t, ChildOf(self.radice), MeshTag::new(c.o.tag()));
        if let Some(m) = p.0 {
            let mut e = commands.spawn((
                Mesh3d(m),
                MeshMaterial3d(self.mat.arredo.clone()),
                base.clone(),
                Triangoli(0, p.2),
            ));
            if nuovo >= c.o.modello.ombra() {
                e.insert(NotShadowCaster);
            }
            c.entita.push(e.id());
        }
        if let Some(m) = p.1 {
            c.entita.push(
                commands
                    .spawn((
                        Mesh3d(m),
                        MeshMaterial3d(self.mat.vetro.clone()),
                        base.clone(),
                        NotShadowCaster,
                        Triangoli(2, 0),
                    ))
                    .id(),
            );
        }
        let luci = luci_semaforo(c.o.modello);
        if !luci.is_empty() {
            let m = self
                .aloni
                .entry(c.o.modello)
                .or_insert_with(|| {
                    let v: Vec<_> = luci
                        .iter()
                        .map(|(p, c, q, cd)| (*p, *c * *cd / 100.0, f32::from(*q)))
                        .collect();
                    self.forme.add(quadrati(&v))
                })
                .clone();
            c.entita.push(
                commands
                    .spawn((
                        Mesh3d(m),
                        MeshMaterial3d(self.mat.alone.clone()),
                        base,
                        NotShadowCaster,
                        bevy::camera::visibility::NoFrustumCulling,
                        Triangoli(3, luci.len() * 2),
                    ))
                    .id(),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn aggiorna(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    mat: Option<Res<MaterialiArredo>>,
    tavola: Option<Res<TavolaInCorso>>,
    raggi: Res<Raggi>,
    regole: Res<Regole>,
    occhio: Res<PosizioneOcchio>,
    radice: Res<Radice>,
    amb: Res<Ambiente>,
    mut vivo: ResMut<ArredoVivo>,
    mut forme: ResMut<Assets<Mesh>>,
    mut lampioni: ResMut<Lampioni>,
    mut dove: Query<(&mut Transform, &mut CellCoord)>,
    mut visibili: Query<&mut Visibility>,
) {
    let _orologio = crate::Orologio::di("arredo");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let vivo = &mut *vivo;
    let o = occhio.0;
    vivo.mosso = false;
    // 0. i modelli
    if vivo.pronti.is_empty() && vivo.grezzi.is_empty() {
        let t = vivo.modelli.get_or_insert_with(|| {
            AsyncComputeTaskPool::get().spawn(async { costruisci_modelli() })
        });
        match block_on(poll_once(t)) {
            Some(f) => {
                vivo.grezzi = f;
                vivo.modelli = None;
            }
            None => return,
        }
    }
    // 1. lavori finiti
    let (mut in_corso, mut finiti) = (0, 0);
    for (id, p) in &mut vivo.tasselli {
        let Some(t) = &mut p.lavoro else { continue };
        if finiti >= raggi.per_fotogramma {
            in_corso += 1;
            continue;
        }
        let Some(f) = block_on(poll_once(t)) else {
            in_corso += 1;
            continue;
        };
        finiti += 1;
        vivo.mosso = true;
        p.lavoro = None;
        p.copie = f
            .oggetti
            .into_iter()
            .map(|o| Copia {
                o,
                livello: 255,
                entita: Vec::new(),
            })
            .collect();
        let (ax, az) = id.angolo();
        let angolo = DVec3::new(ax, 0.0, az);
        let (cella, scarto) = posto(angolo);
        for (q, n) in f.opere {
            let mut entita = Vec::new();
            let base = (
                Transform::from_translation(scarto),
                cella,
                ChildOf(radice.0),
                Visibility::Hidden,
            );
            if !q.solido.vuota() {
                let mut e = commands.spawn((
                    Mesh3d(forme.add(a_mesh(q.solido))),
                    MeshMaterial3d(mat.arredo.clone()),
                    base.clone(),
                    Triangoli(1, n),
                ));
                if !q.ombra {
                    e.insert(NotShadowCaster);
                }
                entita.push(e.id());
            }
            if !q.vetro.vuota() {
                entita.push(
                    commands
                        .spawn((
                            Mesh3d(forme.add(a_mesh(q.vetro))),
                            MeshMaterial3d(mat.vetro.clone()),
                            base,
                            NotShadowCaster,
                            Triangoli(2, 0),
                        ))
                        .id(),
                );
            }
            p.opere.push(OperaViva {
                min: angolo + q.min.as_dvec3(),
                max: angolo + q.max.as_dvec3(),
                da: q.da,
                a: q.a,
                entita,
                accesa: false,
            });
        }
        lampioni.arredo.insert(*id, f.lampade);
        lampioni.versione += 1;
    }
    // 2. tasselli che servono
    let centro = IdTassello::che_contiene(o.x, o.z);
    let mut voglie: Vec<(f64, IdTassello)> = Vec::new();
    for z in -3..=3 {
        for x in -3..=3 {
            let id = IdTassello::new(centro.ix + x, centro.iz + z);
            let d = distanza(id, o.x, o.z);
            if mag.viva(id) && d < RAGGIO {
                voglie.push((d, id));
            }
        }
    }
    // una diga si vede da tutta la valle: il suo tassello si costruisce da molto più lontano
    if vivo.dighe_di != Some(mag.generazione()) {
        vivo.dighe_di = Some(mag.generazione());
        vivo.dighe = mag
            .regioni()
            .iter()
            .flat_map(|r| r.regione.dighe.iter().filter_map(opere::centro_diga))
            .collect();
        vivo.dighe.sort_unstable();
        vivo.dighe.dedup();
    }
    for id in &vivo.dighe {
        let d = distanza(*id, o.x, o.z);
        if mag.viva(*id) && (RAGGIO..RAGGIO_DIGHE).contains(&d) {
            voglie.push((d, *id));
        }
    }
    voglie.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut mancanti = mag.in_arrivo();
    for (_, id) in &voglie {
        if vivo.tasselli.contains_key(id) {
            continue;
        }
        if in_corso >= raggi.lavori {
            mancanti += 1;
            continue;
        }
        in_corso += 1;
        let (m, id) = (mag.clone(), *id);
        let lavoro = AsyncComputeTaskPool::get().spawn(async move { lavora(&m, id) });
        vivo.tasselli.insert(
            id,
            Posto {
                lavoro: Some(lavoro),
                ..default()
            },
        );
    }
    // la tavola delle figure deve essere arrivata
    let tavola = tavola.is_some_and(|t| t.pronta());
    vivo.mancanti = Some(mancanti + in_corso + usize::from(!tavola));
    let dighe = std::mem::take(&mut vivo.dighe);
    vivo.tasselli.retain(|id, p| {
        let raggio = if dighe.contains(id) {
            RAGGIO_DIGHE
        } else {
            RAGGIO
        };
        let tieni = distanza(*id, o.x, o.z) < raggio + 200.0;
        if !tieni {
            for e in p
                .copie
                .iter()
                .flat_map(|c| &c.entita)
                .chain(p.opere.iter().flat_map(|q| &q.entita))
            {
                commands.entity(*e).despawn();
            }
            lampioni.arredo.remove(id);
            lampioni.versione += 1;
        }
        tieni
    });
    vivo.dighe = dighe;
    // 3. livelli
    let k = regole.case;
    let mut b = Bottega {
        radice: radice.0,
        mat: &mat,
        forme: &mut forme,
        grezzi: &mut vivo.grezzi,
        pronti: &mut vivo.pronti,
        aloni: &mut vivo.aloni,
    };
    let mut resta = if raggi.per_fotogramma > 50 {
        usize::MAX
    } else {
        24
    };
    for (id, p) in &mut vivo.tasselli {
        // la vista più lunga è quella dei treni
        if distanza(*id, o.x, o.z) < 850.0 * f64::from(k.max(1.0)) {
            for c in &mut p.copie {
                let d = c.o.p.distance(glam::DVec3::from_array(o.to_array())) as f32;
                let l = livello(c.o.modello, d, k, c.livello);
                if l != c.livello && resta > 0 {
                    resta -= 1;
                    vivo.mosso = true;
                    b.aggiorna(&mut commands, c, l);
                }
            }
        }
        for q in &mut p.opere {
            let d = (o - o.clamp(q.min, q.max)).length() as f32;
            let inerzia = if q.accesa { 1.05 } else { 1.0 };
            let si = d >= q.da * k / inerzia && d < q.a * k * inerzia;
            if si != q.accesa {
                q.accesa = si;
                vivo.mosso = true;
                for e in &q.entita {
                    let voluta = if si {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    if let Ok(mut v) = visibili.get_mut(*e) {
                        *v = voluta;
                    } else {
                        commands.entity(*e).insert(voluta);
                    }
                }
            }
        }
    }
    // 4. funivie e funicolari
    if vivo.linee_di != Some(mag.generazione()) {
        vivo.linee_di = Some(mag.generazione());
        // la stessa funivia può stare in due regioni: è di quella che ha il suo punto di mezzo
        vivo.linee = mag
            .regioni()
            .iter()
            .flat_map(|r| {
                let n = r.numero;
                opere::linee_mobili(&r.rete)
                    .into_iter()
                    .map(move |l| (n, l))
            })
            .filter(|(n, l)| {
                let v = &l.vie[0];
                v.get(v.len() / 2).is_some_and(|p| mag.e_di(*n, p.x, p.z))
            })
            .map(|(_, l)| l)
            .collect();
    }
    let vicine: Vec<Oggetto> = vivo
        .linee
        .iter()
        .filter(|l| l.distanza_da(o.x, o.z) < RAGGIO_LINEE)
        .flat_map(|l| l.vetture(f64::from(amb.tempo) + 200.0))
        .collect();
    while vivo.vetture.len() > vicine.len() {
        if let Some(mut c) = vivo.vetture.pop() {
            b.aggiorna(&mut commands, &mut c, 255);
        }
    }
    for (i, q) in vicine.into_iter().enumerate() {
        if i == vivo.vetture.len() {
            vivo.vetture.push(Copia {
                o: q,
                livello: 255,
                entita: Vec::new(),
            });
        }
        let c = &mut vivo.vetture[i];
        let cambia = c.o.modello != q.modello;
        c.o = q;
        let d = q.p.distance(glam::DVec3::from_array(o.to_array())) as f32;
        let l = livello(q.modello, d, k, c.livello);
        if l != c.livello || cambia {
            b.aggiorna(&mut commands, c, l);
        } else {
            let (cella, t) = trasforma(&q);
            for e in &c.entita {
                if let Ok((mut v, mut w)) = dove.get_mut(*e) {
                    *v = t;
                    w.set_if_neq(cella);
                }
            }
        }
    }
}

/// Luce vera dei semafori più vicini: di notte colora il palo e l'asfalto bagnato.
#[derive(Component)]
struct LuceSemaforo;

fn prepara(mut commands: Commands, radice: Res<Radice>) {
    for _ in 0..LUCI {
        commands.spawn((
            Name::new("luce di semaforo"),
            LuceSemaforo,
            PointLight {
                intensity: 0.0,
                range: 11.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            CellCoord::default(),
            ChildOf(radice.0),
            Visibility::Hidden,
        ));
    }
}

fn semafori(
    vivo: Res<ArredoVivo>,
    amb: Res<Ambiente>,
    occhio: Res<PosizioneOcchio>,
    mut luci: Query<
        (
            &mut PointLight,
            &mut Transform,
            &mut CellCoord,
            &mut Visibility,
        ),
        With<LuceSemaforo>,
    >,
) {
    let accese = luci_accese(&amb);
    let o = glam::DVec3::from_array(occhio.0.to_array());
    let mut v: Vec<(f64, DVec3, Vec3, f32)> = Vec::new();
    if accese > 0.0 {
        for (id, p) in &vivo.tasselli {
            if distanza(*id, o.x, o.z) > RAGGIO_LUCI {
                continue;
            }
            for c in &p.copie {
                let d = c.o.p.distance(o);
                if d > RAGGIO_LUCI {
                    continue;
                }
                let r = Quat::from_rotation_y(c.o.angolo);
                for (q, col, luce, cd) in luci_semaforo(c.o.modello) {
                    if accesa(luce, amb.tempo, (c.o.tag() >> 16) as f32 / 65535.0) {
                        let q = DVec3::from_array(c.o.p.to_array())
                            + (r * (q - Vec3::Z * 0.15)).as_dvec3();
                        v.push((d, q, col, cd * 0.2));
                    }
                }
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let mut v = v.into_iter();
    for (mut l, mut t, mut c, mut vis) in &mut luci {
        let Some((d, p, col, cd)) = v.next() else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let (cella, scarto) = posto(p);
        c.set_if_neq(cella);
        t.translation = scarto;
        l.color = Color::linear_rgb(col.x, col.y, col.z);
        let f = (1.0 - ((d / RAGGIO_LUCI - 0.7) / 0.3).clamp(0.0, 1.0)) as f32;
        l.intensity = cd * 4.0 * std::f32::consts::PI * accese * f;
    }
}

/// Il chiarore dei lampioni nella nebbia: una geometria sola per tutti quelli attorno, rifatta di rado.
#[derive(Component)]
struct Chiarore;

#[allow(clippy::too_many_arguments)]
fn chiarore(
    mut commands: Commands,
    lampioni: Res<Lampioni>,
    amb: Res<Ambiente>,
    occhio: Res<PosizioneOcchio>,
    radice: Res<Radice>,
    mat: Option<Res<MaterialiArredo>>,
    vecchio: Query<Entity, With<Chiarore>>,
    mut forme: ResMut<Assets<Mesh>>,
    mut fatto: Local<Option<(u32, DVec3)>>,
) {
    let Some(mat) = mat else { return };
    let serve = luci_accese(&amb) > 0.0 && (amb.adesso.bruma > 0.0004 || amb.pioggia > 0.05);
    if !serve {
        if fatto.take().is_some() {
            for e in &vecchio {
                commands.entity(e).despawn();
            }
        }
        return;
    }
    let o = occhio.0;
    if fatto.is_some_and(|(v, p)| v == lampioni.versione && p.distance(o) < 90.0) {
        return;
    }
    *fatto = Some((lampioni.versione, o));
    for e in &vecchio {
        commands.entity(e).despawn();
    }
    let v: Vec<_> = lampioni
        .tutti()
        .filter(|(id, _)| distanza(**id, o.x, o.z) < 520.0)
        .flat_map(|(_, l)| l)
        .map(|l| (l, DVec3::from_array(l.lampada.to_array())))
        .filter(|(_, p)| p.distance(o) < 520.0)
        .map(|(l, p)| {
            (
                (p - o).as_vec3() - Vec3::Y * 0.12,
                crate::luci::colore(l) * crate::luci::candele(l) / 100.0,
                -1.0,
            )
        })
        .collect();
    if v.is_empty() {
        return;
    }
    let (cella, scarto) = posto(o);
    commands.spawn((
        Chiarore,
        Mesh3d(forme.add(quadrati(&v))),
        MeshMaterial3d(mat.alone.clone()),
        Transform::from_translation(scarto),
        cella,
        ChildOf(radice.0),
        NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
        Triangoli(3, v.len() * 2),
    ));
}

/// Oltre questa distanza da tutti gli imbocchi (m) da dentro la galleria non si disegna il mondo di fuori. È più di quanto si
/// vede della galleria stessa: chi guida non vede sparire né tornare niente.
pub const SEPOLTO: f64 = 1200.0;

/// I capi delle gallerie che non proseguono in un'altra galleria.
pub fn imbocchi_di(strade: &[sg_dati::formato::Strada]) -> Vec<DVec3> {
    let mut capi: HashMap<[i64; 2], (u32, DVec3)> = HashMap::new();
    for s in strade.iter().filter(|s| s.galleria) {
        for p in [s.punti.first(), s.punti.last()].into_iter().flatten() {
            let k = [(p[0] * 2.0).round() as i64, (p[2] * 2.0).round() as i64];
            capi.entry(k).or_insert((0, DVec3::from_array(*p))).0 += 1;
        }
    }
    // un capo in comune tra due tronconi sta in mezzo alla galleria; nel dubbio (arrotondamenti) vale come imbocco
    capi.into_values()
        .filter(|c| c.0 == 1)
        .map(|c| c.1)
        .collect()
}

/// Dentro una galleria l'occhio si abitua al buio e non piove: lo dice la strada più vicina.
fn al_coperto(
    mag: Option<Res<Magazzino>>,
    occhio: Res<PosizioneOcchio>,
    tempo: Res<Time>,
    mut amb: ResMut<Ambiente>,
    mut prima: Local<DVec3>,
    mut imbocchi: Local<HashMap<usize, Vec<DVec3>>>,
) {
    let Some(mag) = mag else { return };
    let o = occhio.0;
    let mut dentro = false;
    let mut lontani = false;
    if let Some(r) = mag.regione_qui(o.x, o.z) {
        let rete = &r.rete;
        rete.vicini(o.x, o.z, |s, i| {
            let st = &rete.regione.strade[s as usize];
            if dentro || !st.galleria {
                return;
            }
            let (a, b) = rete.segmento(s, i);
            let (t, d) = sul_segmento(glam::DVec2::new(o.x, o.z), a, b);
            let y = a.y + (b.y - a.y) * t;
            dentro = d < f64::from(st.larghezza_in(i as usize)) / 2.0 + 1.2
                && o.y > y - 0.5
                && o.y < y + opere::ALTA;
        });
        if dentro {
            lontani = imbocchi
                .entry(r.numero)
                .or_insert_with(|| imbocchi_di(&rete.regione.strade))
                .iter()
                .all(|p| p.distance(o) > SEPOLTO);
        }
    }
    // all'imbocco sopra la testa non c'è ancora la montagna
    let dentro = dentro && f64::from(mag.quota_larga(o.x, o.z)) > o.y + 1.0;
    let voluto = if dentro { 1.0 } else { 0.0 };
    let sepolto = dentro && lontani;
    if amb.sepolto != sepolto {
        amb.sepolto = sepolto;
    }
    let salto = DVec2::new(prima.x - o.x, prima.z - o.z).length() > 25.0;
    *prima = o;
    if salto {
        // cambio di inquadratura: subito a regime
        if (amb.al_coperto - voluto).abs() > 0.5 {
            amb.al_coperto = voluto;
            amb.a_regime();
        }
        return;
    }
    let k = 1.0 - (-tempo.delta_secs() * 2.5).exp();
    amb.al_coperto += (voluto - amb.al_coperto) * k;
    if (amb.al_coperto - voluto).abs() < 0.004 {
        amb.al_coperto = voluto;
    }
}

/// Con la variabile `SG_CONTI` scrive quanti disegni e triangoli di arredo ci sono nell'inquadratura.
fn conta(
    vivo: Res<ArredoVivo>,
    pezzi: Query<(&Triangoli, &ViewVisibility, Option<&Mesh3d>)>,
    mut fermo: Local<u32>,
    mut vuole: Local<Option<bool>>,
) {
    if !*vuole.get_or_insert_with(|| std::env::var("SG_CONTI").is_ok()) {
        return;
    }
    *fermo = if vivo.pronto() && pezzi.iter().any(|p| p.1.get()) {
        *fermo + 1
    } else {
        0
    };
    if *fermo != 4 {
        return;
    }
    let mut v = [[0usize; 3]; 4];
    let mut forme: [std::collections::HashSet<AssetId<Mesh>>; 4] = Default::default();
    for (t, _, m) in pezzi.iter().filter(|p| p.1.get()) {
        let k = &mut v[t.0 as usize];
        k[0] += 1;
        k[2] += t.1;
        if let Some(m) = m {
            forme[t.0 as usize].insert(m.id());
        }
    }
    for (k, f) in v.iter_mut().zip(&forme) {
        k[1] = f.len();
    }
    println!(
        "arredo nell'inquadratura (copie, geometrie diverse, triangoli) oggetti {:?} opere {:?} vetri {:?} chiarori {:?}; copie nel mondo {}",
        v[0],
        v[1],
        v[2],
        v[3],
        vivo.tasselli.values().map(|p| p.copie.len()).sum::<usize>()
    );
    // chi pesa di più
    let mut per: HashMap<(Modello, u8), [usize; 2]> = HashMap::new();
    for c in vivo.tasselli.values().flat_map(|p| &p.copie) {
        if let Some(Ok((t, v, _))) = c.entita.first().map(|e| pezzi.get(*e))
            && v.get()
        {
            let k = per.entry((c.o.modello, c.livello)).or_default();
            k[0] += 1;
            k[1] += t.1;
        }
    }
    let mut per: Vec<_> = per.into_iter().collect();
    per.sort_by_key(|p| std::cmp::Reverse(p.1[1]));
    println!(
        "  i più pesanti (modello, livello, copie, triangoli): {:?}",
        &per[..per.len().min(9)]
    );
}

pub struct ArredoPlugin;

impl Plugin for ArredoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArredoVivo>()
            .add_systems(Startup, prepara)
            .add_systems(
                Update,
                (aggiorna, semafori, chiarore, al_coperto, conta)
                    .chain()
                    .before(SeguiOcchio),
            );
    }
}
