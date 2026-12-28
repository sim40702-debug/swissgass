//! Montagne oltre le regioni aperte: la maglia larga di tutto il cantone, disegnata una volta sola.

use crate::magazzino::{Magazzino, su_maglia};
use crate::spazio::{Radice, posto};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use sg_grafica::materiali::Materiali;

fn prepara(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    radice: Res<Radice>,
    mat: Option<Res<Materiali>>,
    mut forme: ResMut<Assets<Mesh>>,
    mut fatto: Local<bool>,
) {
    let (Some(mag), Some(mat), false) = (mag, mat, *fatto) else {
        return;
    };
    *fatto = true;
    let Some(o) = mag.orizzonte() else { return };
    let (c, r) = (o.colonne as usize, o.righe as usize);
    let aree: Vec<[f64; 4]> = mag.regioni().iter().map(|r| r.regione.area).collect();
    // riquadri da 64 celle: quelli fuori dalla vista non si disegnano
    const N: usize = 64;
    for br in (0..r - 1).step_by(N) {
        for bc in (0..c - 1).step_by(N) {
            let (nc, nr) = (N.min(c - 1 - bc), N.min(r - 1 - br));
            let ax = o.x0 + bc as f64 * o.passo as f64;
            let az = o.z0 + br as f64 * o.passo as f64;
            let mut pos = Vec::with_capacity((nc + 1) * (nr + 1));
            let mut nor = Vec::with_capacity(pos.capacity());
            let p = o.passo as f64;
            for j in 0..=nr {
                for i in 0..=nc {
                    let (x, z) = (ax + i as f64 * p, az + j as f64 * p);
                    let y = su_maglia(&o, x, z);
                    let dx = su_maglia(&o, x + p, z) - su_maglia(&o, x - p, z);
                    let dz = su_maglia(&o, x, z + p) - su_maglia(&o, x, z - p);
                    // sotto le regioni aperte la maglia larga scende: non spunta mai da quella fine
                    let dentro = aree
                        .iter()
                        .any(|a| x > a[0] && x < a[1] && z > a[2] && z < a[3]);
                    pos.push([(i as f64 * p) as f32, if dentro { y - 60.0 } else { y }, (j as f64 * p) as f32]);
                    nor.push(Vec3::new(-dx, 2.0 * p as f32, -dz).normalize().to_array());
                }
            }
            let mut ind = Vec::new();
            for j in 0..nr {
                for i in 0..nc {
                    let (x, z) = (ax + (i as f64 + 0.5) * p, az + (j as f64 + 0.5) * p);
                    // celle tutte dentro una regione aperta: non servono
                    let m = p * 2.0;
                    if aree
                        .iter()
                        .any(|a| x > a[0] + m && x < a[1] - m && z > a[2] + m && z < a[3] - m)
                        || su_maglia(&o, x, z) <= 0.0
                    {
                        continue;
                    }
                    let k = |i: usize, j: usize| (j * (nc + 1) + i) as u32;
                    let (no, ne, so, se) = (k(i, j), k(i + 1, j), k(i, j + 1), k(i + 1, j + 1));
                    ind.extend_from_slice(&[no, so, ne, ne, so, se]);
                }
            }
            if ind.is_empty() {
                continue;
            }
            let n = pos.len();
            let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; n])
                .with_inserted_indices(Indices::U32(ind));
            let (cella, scarto) = posto(DVec3::new(ax, 0.0, az));
            commands.spawn((
                Mesh3d(forme.add(m)),
                MeshMaterial3d(mat.terreno.clone()),
                Transform::from_translation(scarto),
                cella,
                ChildOf(radice.0),
                MeshTag::new(0),
                NotShadowCaster,
            ));
        }
    }
}

pub struct OrizzontePlugin;

impl Plugin for OrizzontePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, prepara);
    }
}
