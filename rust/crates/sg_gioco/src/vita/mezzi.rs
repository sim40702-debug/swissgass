//! I veicoli del traffico che si vedono: una mesh per modello e livello, tutte le copie con lo stesso materiale.

use super::{TrafficoVivo, Vive};
use crate::occhio::Inquadratura;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_grafica::ambiente::{Ambiente, luci_accese};
use sg_grafica::arredo::MaterialiArredo;
use sg_grafica::regole::Regole;
use sg_grafica::vita::{MaterialiVita, Segno, TavolaVita};
use sg_mondo::spazio::{Radice, SeguiOcchio, posto};
use sg_vita::mezzi::{CARROZZERIE, Mezzo, VESTITI};
use sg_vita::traffico::Posa;
use std::collections::HashMap;

/// Fin dove (m) si usa ogni livello, con i profili normali.
const VISTA: [f32; 3] = [20.0, 65.0, 520.0];

/// Le mesh di `risorse/vita/traffico.glb`: per ogni mezzo tre livelli e i vetri.
#[derive(Resource)]
pub struct FormeMezzi(Vec<Handle<Mesh>>);

impl FormeMezzi {
    pub fn pronte(&self, forme: &Assets<Mesh>) -> bool {
        self.0.iter().all(|h| forme.contains(h))
    }
}

fn carica(mut commands: Commands, risorse: Res<AssetServer>) {
    let v = (0..Mezzo::TUTTI.len() * 4)
        .map(|mesh| {
            risorse.load(
                GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset("vita/traffico.glb"),
            )
        })
        .collect();
    commands.insert_resource(FormeMezzi(v));
}

pub fn tavola() -> TavolaVita {
    let mut perni = Vec::new();
    // le ruote della coda dello snodato non girano: non ha perni
    for (m, q) in Mezzo::TUTTI
        .iter()
        .enumerate()
        .filter(|(_, q)| **q != Mezzo::Coda)
    {
        perni.extend(
            q.ruote()
                .iter()
                .enumerate()
                .map(|(i, p)| (m * 4 + 1 + i, Vec3::from(p.map(|v| v as f32)))),
        );
    }
    perni.extend(super::vivi::perni());
    TavolaVita {
        carrozzerie: CARROZZERIE,
        vestiti: VESTITI,
        perni,
    }
}

/// Un veicolo da disegnare in questo fotogramma.
pub struct Copia {
    /// Sempre lo stesso per lo stesso veicolo; i fermi hanno il bit più alto.
    pub id: u64,
    pub mezzo: Mezzo,
    pub posa: Posa,
    pub segno: Segno,
}

/// Copie semplici (persone, uccelli, barche): una mesh sola, che cambia con la distanza.
#[derive(Default)]
pub struct Copie {
    vive: HashMap<u64, Singola>,
    giro: u32,
}

struct Singola {
    e: Entity,
    mesh: AssetId<Mesh>,
    segno: u32,
    giro: u32,
}

impl Copie {
    pub fn vuota(&mut self, commands: &mut Commands) {
        for (_, s) in self.vive.drain() {
            commands.entity(s.e).despawn();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn metti(
        &mut self,
        commands: &mut Commands,
        pose: &mut Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
        radice: Entity,
        id: u64,
        mesh: &Handle<Mesh>,
        mat: &MaterialiVita,
        scia: bool,
        cella: CellCoord,
        t: Transform,
        segno: u32,
        ombra: bool,
    ) {
        let giro = self.giro;
        if let Some(s) = self.vive.get_mut(&id) {
            if s.mesh == mesh.id() {
                s.giro = giro;
                if let Ok((mut q, mut c, tag)) = pose.get_mut(s.e) {
                    q.set_if_neq(t);
                    c.set_if_neq(cella);
                    if s.segno != segno
                        && let Some(mut tag) = tag
                    {
                        *tag = MeshTag::new(segno);
                    }
                }
                s.segno = segno;
                return;
            }
            commands.entity(s.e).despawn();
        }
        let mut e = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshTag::new(segno),
            t,
            cella,
            ChildOf(radice),
        ));
        if scia {
            e.insert(MeshMaterial3d(mat.scia.clone()));
        } else {
            e.insert(MeshMaterial3d(mat.vita.clone()));
        }
        if !ombra || scia {
            e.insert(NotShadowCaster);
        }
        self.vive.insert(
            id,
            Singola {
                e: e.id(),
                mesh: mesh.id(),
                segno,
                giro,
            },
        );
    }

    /// Via chi in questo fotogramma non è stato messo.
    pub fn finite(&mut self, commands: &mut Commands) {
        let giro = self.giro;
        self.vive.retain(|_, s| {
            let resta = s.giro == giro;
            if !resta {
                commands.entity(s.e).despawn();
            }
            resta
        });
        self.giro = self.giro.wrapping_add(1);
    }
}

struct Disegno {
    corpo: Entity,
    vetri: Option<Entity>,
    livello: u8,
    segno: Segno,
}

/// Chi disegna i veicoli: quelli in moto e quelli fermi usano due liste separate, così i fermi non si toccano mai.
#[derive(Default)]
pub struct Mostra {
    vivi: HashMap<u64, Disegno>,
}

pub struct Attrezzi<'a> {
    pub forme: &'a FormeMezzi,
    pub vita: &'a MaterialiVita,
    pub vetro: &'a MaterialiArredo,
    pub radice: Entity,
    pub occhio: DVec3,
    pub k: f32,
}

impl Mostra {
    pub fn vuota(&mut self, commands: &mut Commands) {
        for (_, d) in self.vivi.drain() {
            d.via(commands);
        }
    }

    pub fn disegna(
        &mut self,
        commands: &mut Commands,
        a: &Attrezzi,
        copie: impl Iterator<Item = Copia>,
        pose: &mut Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
    ) {
        let mut visti = std::collections::HashSet::with_capacity(self.vivi.len() + 4);
        for c in copie {
            let p = DVec3::from_array(c.posa.p.to_array());
            let dist = p.distance(a.occhio) as f32 / a.k;
            let vecchio = self.vivi.get(&c.id).map(|q| q.livello);
            // un po' di inerzia: non si cambia avanti e indietro
            let resta = |l: usize| {
                if vecchio.is_some_and(|q| usize::from(q) <= l) {
                    1.1
                } else {
                    1.0
                }
            };
            let Some(l) = VISTA
                .iter()
                .enumerate()
                .position(|(l, fine)| dist < fine * resta(l))
            else {
                continue;
            };
            visti.insert(c.id);
            let (cella, scarto) = posto(p);
            let t = Transform::from_translation(scarto).with_rotation(
                Quat::from_rotation_y(c.posa.angolo as f32)
                    * Quat::from_rotation_x(c.posa.pende as f32),
            );
            if let Some(d) = self.vivi.get_mut(&c.id)
                && usize::from(d.livello) == l
            {
                for e in [Some(d.corpo), d.vetri].into_iter().flatten() {
                    if let Ok((mut q, mut w, tag)) = pose.get_mut(e) {
                        q.set_if_neq(t);
                        w.set_if_neq(cella);
                        if d.segno != c.segno
                            && let Some(mut tag) = tag
                        {
                            *tag = MeshTag::new(c.segno.0);
                        }
                    }
                }
                d.segno = c.segno;
                continue;
            }
            if let Some(d) = self.vivi.remove(&c.id) {
                d.via(commands);
            }
            let base = c.mezzo as usize * 4;
            let mut e = commands.spawn((
                Mesh3d(a.forme.0[base + l].clone()),
                MeshMaterial3d(a.vita.vita.clone()),
                MeshTag::new(c.segno.0),
                t,
                cella,
                ChildOf(a.radice),
            ));
            if l == 2 {
                e.insert(NotShadowCaster);
            }
            let corpo = e.id();
            let con_vetri = l == 0
                && !matches!(
                    c.mezzo,
                    Mezzo::Camion | Mezzo::Bus | Mezzo::Coda | Mezzo::Scooter
                );
            let vetri = con_vetri.then(|| {
                commands
                    .spawn((
                        Mesh3d(a.forme.0[base + 3].clone()),
                        MeshMaterial3d(a.vetro.vetro.clone()),
                        t,
                        cella,
                        ChildOf(a.radice),
                        NotShadowCaster,
                    ))
                    .id()
            });
            self.vivi.insert(
                c.id,
                Disegno {
                    corpo,
                    vetri,
                    livello: l as u8,
                    segno: c.segno,
                },
            );
        }
        self.vivi.retain(|id, d| {
            let resta = visti.contains(id);
            if !resta {
                d.via(commands);
            }
            resta
        });
    }
}

impl Disegno {
    fn via(&self, commands: &mut Commands) {
        for e in [Some(self.corpo), self.vetri].into_iter().flatten() {
            commands.entity(e).despawn();
        }
    }
}

fn disegna(
    mut commands: Commands,
    vivo: Res<TrafficoVivo>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    radice: Res<Radice>,
    (vetro, vita, forme): (
        Option<Res<MaterialiArredo>>,
        Option<Res<MaterialiVita>>,
        Option<Res<FormeMezzi>>,
    ),
    mut mostra: Local<Mostra>,
    mut pose: Query<(&mut Transform, &mut CellCoord, Option<&mut MeshTag>)>,
) {
    let (Some(vetro), Some(vita), Some(forme)) = (vetro, vita, forme) else {
        return;
    };
    let Some(t) = &vivo.traffico else {
        mostra.vuota(&mut commands);
        return;
    };
    let _conta = super::tempi::conta();
    let a = Attrezzi {
        forme: &forme,
        vita: &vita,
        vetro: &vetro,
        radice: radice.0,
        occhio: inq.occhio,
        k: regole.case,
    };
    let copie = t.veicoli.iter().map(|v| {
        let p = t.posa(v, vivo.tra);
        let segno = Segno::mezzo(
            v.colore,
            (v.id % 16) as u8,
            true,
            v.frena,
            p.freccia,
            p.fatti,
            v.mezzo.misure().raggio_ruota,
            p.sterzo,
        );
        Copia {
            id: u64::from(v.id),
            mezzo: v.mezzo,
            posa: p,
            segno,
        }
    });
    mostra.disegna(&mut commands, &a, copie, &mut pose);
}

/// Fari veri delle auto più vicine: di notte e in galleria illuminano la strada.
#[derive(Component)]
struct Faro;

/// Fin dove un faro conta (m dall'occhio).
const RAGGIO_FARI: f64 = 70.0;

fn fari(
    mut commands: Commands,
    vivo: Res<TrafficoVivo>,
    inq: Res<Inquadratura>,
    regole: Res<Regole>,
    amb: Res<Ambiente>,
    radice: Res<Radice>,
    mut luci: Query<(Entity, &mut Transform, &mut CellCoord, &mut SpotLight), With<Faro>>,
) {
    let _conta = super::tempi::conta();
    let buio = luci_accese(&amb).max(amb.al_coperto);
    let mut vicini: Vec<(f64, DVec3, Quat, f32)> = Vec::new();
    if buio > 0.01
        && let Some(t) = &vivo.traffico
    {
        for v in &t.veicoli {
            let p = t.posa(v, vivo.tra);
            let d = DVec3::from_array(p.p.to_array()).distance(inq.occhio);
            if d < RAGGIO_FARI {
                let m = v.mezzo.misure();
                let giro =
                    Quat::from_rotation_y(p.angolo as f32) * Quat::from_rotation_x(p.pende as f32);
                let locale = Vec3::new(0.0, 0.68, -(m.passo / 2.0 + m.sbalzo) as f32 - 0.05);
                vicini.push((
                    d,
                    DVec3::from_array(p.p.to_array()) + (giro * locale).as_dvec3(),
                    giro,
                    1.0,
                ));
            }
        }
        vicini.sort_by(|a, b| a.0.total_cmp(&b.0));
        vicini.truncate((regole.luci / 8).clamp(1, 6));
    }
    let ultimo = vicini.last().map_or(RAGGIO_FARI, |l| l.0).max(25.0);
    let mut resto = vicini.iter();
    let metti = |(d, p, giro, _): &(f64, DVec3, Quat, f32)| {
        let (cella, scarto) = posto(*p);
        // un filo in basso, come gli anabbaglianti; l'ultimo della fila sfuma
        let t = Transform::from_translation(scarto)
            .with_rotation(*giro * Quat::from_rotation_x(-0.055));
        let sfuma = 1.0 - ((d / ultimo.max(1.0) - 0.75) / 0.25).clamp(0.0, 1.0) as f32 * 0.9;
        let s = SpotLight {
            color: Color::linear_rgb(1.0, 0.95, 0.86),
            intensity: 11_000.0 * 4.0 * std::f32::consts::PI * buio * sfuma,
            range: 38.0,
            outer_angle: 0.62,
            inner_angle: 0.12,
            shadow_maps_enabled: false,
            ..default()
        };
        (t, cella, s)
    };
    for (e, mut t, mut c, mut s) in &mut luci {
        match resto.next() {
            Some(q) => {
                let (a, b, n) = metti(q);
                *t = a;
                c.set_if_neq(b);
                *s = n;
            }
            None => commands.entity(e).despawn(),
        }
    }
    for q in resto {
        let (t, c, s) = metti(q);
        commands.spawn((Faro, s, t, c, ChildOf(radice.0)));
    }
}

pub struct MezziPlugin;

impl Plugin for MezziPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(tavola())
            .add_systems(Startup, carica)
            .add_systems(Update, (disegna, fari).after(Vive).before(SeguiOcchio));
    }
}
