//! Persone, uccelli e barche che si vedono.

use super::mezzi::Copie;
use super::{Densita, TrafficoVivo, Vive, giocatore, sguardo};
use crate::guida::Guida;
use crate::occhio::Inquadratura;
use crate::qualita::Prova;
use crate::vita::tasselli::TasselliVivi;
use bevy::gltf::GltfAssetLabel;
use bevy::math::DVec3;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_grafica::ambiente::{Ambiente, luci_accese};
use sg_grafica::regole::Regole;
use sg_grafica::vita::{MaterialiVita, PERNO_GENTE, Segno};
use sg_mondo::spazio::{Radice, SeguiOcchio, posto};
use sg_vita::lago::{Barca, InAcqua};
use sg_vita::passanti::{FIGURE, Gente, Momento};
use sg_vita::uccelli::{Specie, Uccelli};

/// Quante mesh ci sono in `vivi.glb`, nell'ordine di `strumenti/vita/vivi.py`.
const UCCELLI: usize = FIGURE * 3;
const BARCHE: usize = UCCELLI + 4 * 2;
const SCIA: usize = BARCHE + 5 * 2;

#[derive(Resource)]
pub struct FormeVivi(Vec<Handle<Mesh>>);

impl FormeVivi {
    pub fn pronte(&self, forme: &Assets<Mesh>) -> bool {
        self.0.iter().all(|h| forme.contains(h))
    }
}

fn carica(mut commands: Commands, risorse: Res<AssetServer>) {
    let v = (0..=SCIA)
        .map(|mesh| {
            risorse
                .load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset("vita/vivi.glb"))
        })
        .collect();
    commands.insert_resource(FormeVivi(v));
}

/// Anche, ginocchia, spalle, gomiti, ombrello, ali: gli stessi numeri di `vivi.py` (assi del gioco).
pub fn perni() -> impl Iterator<Item = (usize, Vec3)> {
    let coppia = |x: f32, y: f32| [Vec3::new(-x, y, 0.0), Vec3::new(x, y, 0.0)];
    [
        coppia(0.092, 0.90),
        coppia(0.092, 0.485),
        coppia(0.21, 1.41),
        coppia(0.225, 1.13),
    ]
    .into_iter()
    .flatten()
    .chain([Vec3::ZERO])
    .chain(coppia(0.035, 0.11))
    .enumerate()
    .map(|(i, p)| (PERNO_GENTE + i, p))
}

/// Ciò che vive attorno a chi gioca.
#[derive(Resource)]
pub struct Viventi {
    pub gente: Gente,
    pub uccelli: Uccelli,
    versione: u32,
    ultimo: Option<DVec3>,
}

impl Default for Viventi {
    fn default() -> Self {
        Self {
            gente: Gente::nuova(5),
            uccelli: Uccelli::default(),
            versione: 0,
            ultimo: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn vivono(
    tempo: Res<Time>,
    d: Res<Densita>,
    guida: Res<Guida>,
    inq: Res<Inquadratura>,
    prova: Res<Prova>,
    amb: Res<Ambiente>,
    vivo: Res<TrafficoVivo>,
    tasselli: Res<TasselliVivi>,
    mut v: ResMut<Viventi>,
) {
    if d.0 <= 0.0 {
        if v.ultimo.is_some() {
            *v = Viventi::default();
        }
        return;
    }
    let _conta = super::tempi::conta();
    let v = &mut *v;
    let centro = if prova.0 {
        inq.occhio
    } else {
        guida.posizione()
    };
    let salto = v.ultimo.is_none_or(|u| u.distance(centro) > 120.0);
    v.ultimo = Some(centro);
    let arrivati = v.versione != tasselli.versione;
    if arrivati {
        v.versione = tasselli.versione;
        for id in &tasselli.tolti {
            v.gente.togli(*id);
        }
        let mut piazze = Vec::new();
        for (id, t) in tasselli.pronti() {
            v.gente.metti(id, t.sentieri.clone());
            piazze.extend_from_slice(&t.piazze);
        }
        v.uccelli.piazze(piazze);
    }
    // nelle fotografie si aspettano tutti i tasselli: a ogni arrivo si riempie da capo
    if salto || (prova.0 && arrivati) {
        v.gente.svuota();
        v.uccelli.svuota();
        v.uccelli.piazze(
            tasselli
                .pronti()
                .flat_map(|(_, t)| t.piazze.iter().copied())
                .collect(),
        );
    }
    let g = giocatore(&guida);
    let c = glam::DVec3::from_array(centro.to_array());
    let dt = tempo.delta_secs_f64().min(0.1);
    v.gente.avanza(
        dt,
        &Momento {
            centro: c,
            sguardo: Some(sguardo(&inq)),
            giocatore: Some(g),
            densita: d.0,
            ora: amb.ora,
            pioggia: amb.pioggia,
        },
    );
    let lago = vivo.lago.as_deref();
    let acque = lago.and_then(|l| l.acque.as_ref());
    v.uccelli
        .avanza(dt, c, Some(&g), acque, lago.map_or(0.0, |l| l.quota));
}

/// Solo per le fotografie: ogni figura, uccello e barca in fila, in pose diverse.
fn in_fila(
    commands: &mut Commands,
    copie: &mut Copie,
    pose: &mut Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
    radice: Entity,
    vita: &MaterialiVita,
    forme: &FormeVivi,
    p: DVec3,
) {
    let mut metti =
        |id: usize, mesh: usize, x: f64, y: f64, z: f64, giro: f32, scala: Vec3, segno: Segno| {
            let (cella, mut t) = trasforma(
                glam::DVec3::new(p.x + x, p.y + y, p.z + z),
                Quat::from_rotation_y(giro),
                1.0,
            );
            t.scale = scala;
            copie.metti(
                commands,
                pose,
                radice,
                id as u64,
                &forme.0[mesh],
                vita,
                mesh == SCIA,
                cella,
                t,
                segno.0,
                true,
            );
        };
    for i in 0..FIGURE {
        let passo = if i == 0 { 0.0 } else { 1.0 };
        let s = Segno::persona(
            i as u8 * 3,
            9 + i as u8,
            i as u8,
            i as f32 / 8.0,
            passo,
            (i % 3 == 2).then_some(i as u8),
        );
        metti(
            i,
            i * 3,
            -3.6 + i as f64 * 1.05,
            0.0,
            -5.5,
            2.4 - i as f32 * 0.5,
            Vec3::ONE,
            s,
        );
    }
    for i in 0..9 {
        let (fase, apre) = if i % 3 == 0 {
            (0.0, 0.0)
        } else {
            (i as f32 * 0.31, 1.0)
        };
        let mesh = UCCELLI + i / 3 * 2;
        metti(
            20 + i,
            mesh,
            -2.2 + i as f64 * 0.55,
            if i % 3 == 0 { 0.0 } else { 0.55 },
            -3.0,
            2.2,
            Vec3::ONE,
            Segno::uccello(fase, apre),
        );
    }
    for (i, z) in [-60.0, -24.0, -26.0, -20.0, -26.0].into_iter().enumerate() {
        let x = [0.0, -14.0, -5.0, 5.0, 14.0][i];
        metti(
            40 + i,
            BARCHE + i * 2,
            x,
            0.0,
            z,
            2.0,
            Vec3::ONE,
            Segno::mezzo(5, 3, false, false, 0, 0.0, 1.0, 0.0),
        );
    }
    metti(
        50,
        SCIA,
        0.0,
        0.05,
        -60.0,
        2.0,
        Vec3::new(28.0, 1.0, 28.0),
        Segno(255),
    );
    copie.finite(commands);
}

/// Fin dove si vedono le barche, e da dove sono fatte di poco.
const VISTA_BARCHE: f64 = 3500.0;

fn trasforma(p: glam::DVec3, giro: Quat, scala: f32) -> (CellCoord, Transform) {
    let (cella, scarto) = posto(DVec3::from_array(p.to_array()));
    (
        cella,
        Transform::from_translation(scarto)
            .with_rotation(giro)
            .with_scale(Vec3::splat(scala)),
    )
}

#[allow(clippy::too_many_arguments)]
fn disegna(
    mut commands: Commands,
    d: Res<Densita>,
    v: Res<Viventi>,
    (vetrina, guida): (Res<super::vetrina::Vetrina>, Res<Guida>),
    vivo: Res<TrafficoVivo>,
    amb: Res<Ambiente>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    (vita, forme): (Option<Res<MaterialiVita>>, Option<Res<FormeVivi>>),
    mut copie: Local<Copie>,
    mut pose: Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
) {
    let (Some(vita), Some(forme)) = (vita, forme) else {
        return;
    };
    if vetrina.0.as_deref() == Some("vivi") {
        in_fila(
            &mut commands,
            &mut copie,
            &mut pose,
            radice.0,
            &vita,
            &forme,
            guida.posizione(),
        );
        return;
    }
    if d.0 <= 0.0 || v.ultimo.is_none() {
        copie.vuota(&mut commands);
        return;
    }
    let _conta = super::tempi::conta();
    let o = glam::DVec3::from_array(inq.occhio.to_array());
    let k = f64::from(regole.case);
    let mut metti =
        |id: u64, mesh: usize, (cella, t): (CellCoord, Transform), segno: u32, ombra: bool| {
            copie.metti(
                &mut commands,
                &mut pose,
                radice.0,
                id,
                &forme.0[mesh],
                &vita,
                mesh == SCIA,
                cella,
                t,
                segno,
                ombra,
            );
        };
    for p in &v.gente.persone {
        let dist = p.p.distance(o) / k;
        if dist > 170.0 {
            continue;
        }
        let l = if dist < 11.0 {
            0
        } else if dist < 38.0 {
            1
        } else {
            2
        };
        let s = Segno::persona(
            p.sopra,
            p.sotto,
            p.testa,
            p.fase as f32,
            p.ampiezza() as f32,
            p.ombrello.filter(|_| amb.pioggia > 0.05),
        );
        metti(
            1 << 40 | u64::from(p.id),
            usize::from(p.figura) * 3 + l,
            trasforma(p.p, Quat::from_rotation_y(p.angolo as f32), p.alta as f32),
            s.0,
            l < 2,
        );
    }
    let notte = luci_accese(&amb);
    // di notte e con la pioggia forte gli uccelli dormono
    if notte < 0.5 && amb.pioggia < 0.6 {
        for (i, u) in v
            .uccelli
            .tutti(glam::DVec3::from_array(
                v.ultimo.unwrap_or_default().to_array(),
            ))
            .into_iter()
            .enumerate()
        {
            let dist = u.p.distance(o) / k;
            let (fine, vicino, scala) = match u.specie {
                Specie::Piccione => (110.0, 14.0, 1.0),
                Specie::Gabbiano => (320.0, 30.0, 1.0),
                Specie::Germano => (140.0, 18.0, 1.0),
                Specie::Stormo => (700.0, 1.0, 1.35),
            };
            if dist > fine {
                continue;
            }
            let giro = Quat::from_rotation_y(u.angolo as f32)
                * Quat::from_rotation_x(u.pende as f32)
                * Quat::from_rotation_z(u.piega as f32);
            // l'origine è a terra sotto il corpo; il germano galleggia un poco dentro l'acqua
            let giu = if u.specie == Specie::Germano {
                0.045
            } else {
                0.0
            };
            let mesh = UCCELLI + u.specie as usize * 2 + usize::from(dist > vicino);
            metti(
                2 << 40 | i as u64,
                mesh,
                trasforma(u.p - glam::DVec3::Y * giu, giro, scala),
                Segno::uccello(u.fase as f32, u.apre as f32).0,
                dist < 25.0,
            );
        }
    }
    if let Some(l) = &vivo.lago {
        let t = f64::from(amb.tempo);
        let onda = 0.35 + amb.vento;
        let mut barca = |id: u64, b: &InAcqua| {
            let dist = b.p.distance(o);
            if dist
                > (if b.barca == Barca::Battello {
                    VISTA_BARCHE
                } else {
                    900.0
                }) * k
            {
                return;
            }
            let f = (id % 97) as f32;
            let te = amb.tempo;
            let piccola = if b.barca == Barca::Battello {
                0.12
            } else {
                1.0
            };
            // dondolano; la vela in corsa sbanda, il motoscafo alza la prua
            let rolla = (te * 1.1 + f).sin() * 0.030 * onda * piccola
                + if b.barca == Barca::Vela && b.velocita > 0.5 {
                    0.16
                } else {
                    0.0
                };
            let beccheggia = (te * 0.83 + f * 1.7).sin() * 0.022 * onda * piccola
                + if b.barca == Barca::Motoscafo && b.velocita > 3.0 {
                    0.075
                } else {
                    0.0
                };
            let giro = Quat::from_rotation_y(b.angolo as f32)
                * Quat::from_rotation_x(beccheggia)
                * Quat::from_rotation_z(rolla);
            let modello = if b.barca == Barca::Vela && b.velocita < 0.5 {
                4
            } else {
                b.barca as usize
            };
            let mesh = BARCHE + modello * 2 + usize::from(dist > b.barca.lunga() * 9.0 * k);
            let mut p = b.p;
            p.y += f64::from((te * 0.9 + f * 2.3).sin() * 0.03 * onda * piccola);
            metti(
                3 << 40 | id,
                mesh,
                trasforma(p, giro, 1.0),
                Segno::mezzo(
                    b.colore,
                    (id % 16) as u8,
                    b.velocita > 0.1 && notte > 0.3,
                    false,
                    0,
                    0.0,
                    1.0,
                    0.0,
                )
                .0,
                dist < 120.0,
            );
            if b.velocita > 0.6 && b.barca != Barca::Vela {
                let forza = (b.velocita / 7.0).min(1.0);
                let lunga = b.barca.lunga() as f32;
                let (cella, mut q) = trasforma(
                    b.p + glam::DVec3::Y * 0.05,
                    Quat::from_rotation_y(b.angolo as f32),
                    1.0,
                );
                q.scale = Vec3::new(lunga, 1.0, lunga);
                metti(
                    4 << 40 | id,
                    SCIA,
                    (cella, q),
                    (forza * 255.0) as u32,
                    false,
                );
            }
        };
        for (i, b) in l.in_moto(t, o, VISTA_BARCHE * k, notte > 0.5) {
            barca(u64::from(i), &b);
        }
        for (i, b) in l.ormeggiate.iter().enumerate() {
            if (b.p.x - o.x).abs() < 900.0 * k {
                barca(1 << 20 | i as u64, b);
            }
        }
    }
    copie.finite(&mut commands);
}

pub struct ViviPlugin;

impl Plugin for ViviPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Viventi>()
            .add_systems(Startup, carica)
            .add_systems(
                Update,
                (vivono.in_set(Vive), disegna.after(Vive))
                    .chain()
                    .before(SeguiOcchio),
            );
    }
}
