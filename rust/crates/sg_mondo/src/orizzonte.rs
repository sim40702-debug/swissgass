//! Montagne oltre le regioni caricate: la maglia larga di tutto il cantone, a blocchi.
//!
//! Dove c'è una regione caricata l'orizzonte scende sotto il suo terreno. Quando una regione arriva o se ne va si rifanno in
//! secondo piano solo i blocchi che la toccano; il terreno della regione resta finché l'ultimo blocco non è cambiato, così
//! non si vede mai un buco.

use crate::magazzino::{Magazzino, su_maglia};
use crate::pezzi::Mondo;
use crate::spazio::{Radice, posto};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_dati::formato::Orizzonte;
use sg_grafica::materiali::Materiali;
use std::collections::HashMap;

/// Celle per lato di un blocco: quelli fuori dalla vista non si disegnano.
const N: usize = 64;
/// Blocchi scambiati a ogni fotogramma.
const PER_FOTOGRAMMA: usize = 6;

type Blocco = (usize, usize);
type Aree = Vec<[f64; 4]>;

#[derive(Resource, Default)]
pub struct Orizzonti {
    blocchi: HashMap<Blocco, Entity>,
    /// Aree sotto cui l'orizzonte è sceso.
    coperte: Aree,
    lavoro: Option<(Aree, Task<Vec<(Blocco, Option<Mesh>)>>)>,
    /// Blocchi pronti da scambiare, e le aree con cui sono fatti.
    resto: Vec<(Blocco, Option<Mesh>)>,
    nuove: Option<Aree>,
    fatto: bool,
}

impl Orizzonti {
    /// Aree dove l'orizzonte non c'è, o può non esserci in qualche blocco: lì il terreno delle regioni deve restare.
    pub fn libere(&self) -> Aree {
        let mut v = self.coperte.clone();
        v.extend(self.nuove.iter().flatten());
        v.extend(self.lavoro.iter().flat_map(|l| &l.0));
        v
    }
}

fn blocco(o: &Orizzonte, aree: &Aree, (bc, br): Blocco) -> Option<Mesh> {
    let (c, r) = (o.colonne as usize, o.righe as usize);
    let (nc, nr) = (N.min(c - 1 - bc), N.min(r - 1 - br));
    let p = o.passo as f64;
    let (ax, az) = (o.x0 + bc as f64 * p, o.z0 + br as f64 * p);
    let mut ind = Vec::new();
    for j in 0..nr {
        for i in 0..nc {
            let (x, z) = (ax + (i as f64 + 0.5) * p, az + (j as f64 + 0.5) * p);
            // celle tutte dentro una regione caricata: non servono
            let m = p * 2.0;
            if aree
                .iter()
                .any(|a| x > a[0] + m && x < a[1] - m && z > a[2] + m && z < a[3] - m)
                || su_maglia(o, x, z) <= 0.0
            {
                continue;
            }
            let k = |i: usize, j: usize| (j * (nc + 1) + i) as u32;
            let (no, ne, so, se) = (k(i, j), k(i + 1, j), k(i, j + 1), k(i + 1, j + 1));
            ind.extend_from_slice(&[no, so, ne, ne, so, se]);
        }
    }
    if ind.is_empty() {
        return None;
    }
    let mut pos = Vec::with_capacity((nc + 1) * (nr + 1));
    let mut nor = Vec::with_capacity(pos.capacity());
    for j in 0..=nr {
        for i in 0..=nc {
            let (x, z) = (ax + i as f64 * p, az + j as f64 * p);
            let y = su_maglia(o, x, z);
            let dx = su_maglia(o, x + p, z) - su_maglia(o, x - p, z);
            let dz = su_maglia(o, x, z + p) - su_maglia(o, x, z - p);
            // sotto le regioni caricate la maglia larga scende: non spunta mai da quella fine
            let dentro = aree
                .iter()
                .any(|a| x > a[0] && x < a[1] && z > a[2] && z < a[3]);
            pos.push([
                (i as f64 * p) as f32,
                if dentro { y - 60.0 } else { y },
                (j as f64 * p) as f32,
            ]);
            nor.push(Vec3::new(-dx, 2.0 * p as f32, -dz).normalize().to_array());
        }
    }
    let n = pos.len();
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; n])
        .with_inserted_indices(Indices::U32(ind)),
    )
}

/// I blocchi da rifare quando le aree passano da `prima` a `dopo`; la prima volta tutti.
fn da_rifare(o: &Orizzonte, prima: &Aree, dopo: &Aree, tutti: bool) -> Vec<Blocco> {
    let cambiate: Vec<&[f64; 4]> = prima
        .iter()
        .filter(|a| !dopo.contains(a))
        .chain(dopo.iter().filter(|a| !prima.contains(a)))
        .collect();
    let p = o.passo as f64;
    let lato = N as f64 * p;
    (0..o.righe as usize - 1)
        .step_by(N)
        .flat_map(|br| {
            (0..o.colonne as usize - 1)
                .step_by(N)
                .map(move |bc| (bc, br))
        })
        .filter(|(bc, br)| {
            let (x, z) = (o.x0 + *bc as f64 * p, o.z0 + *br as f64 * p);
            tutti
                || cambiate
                    .iter()
                    .any(|a| x <= a[1] && x + lato >= a[0] && z <= a[3] && z + lato >= a[2])
        })
        .collect()
}

pub(crate) fn aggiorna(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    radice: Res<Radice>,
    mat: Option<Res<Materiali>>,
    mut mondo: ResMut<Mondo>,
    mut orizzonti: ResMut<Orizzonti>,
    mut forme: ResMut<Assets<Mesh>>,
) {
    let _orologio = crate::Orologio::di("orizzonte");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let Some(o) = mag.orizzonte() else {
        mondo.orizzonte = true;
        return;
    };
    if o.colonne < 2 || o.righe < 2 {
        mondo.orizzonte = true;
        return;
    }
    let q = &mut *orizzonti;
    if let Some((aree, t)) = &mut q.lavoro
        && let Some(v) = block_on(poll_once(t))
    {
        q.nuove = Some(std::mem::take(aree));
        q.resto = v;
        q.lavoro = None;
    }
    if q.nuove.is_some() {
        // la prima volta tutti insieme: non c'è ancora niente da vedere
        let quanti = if q.fatto { PER_FOTOGRAMMA } else { usize::MAX };
        for (k, forma) in q.resto.split_off(q.resto.len().saturating_sub(quanti)) {
            if let Some(e) = q.blocchi.remove(&k) {
                commands.entity(e).despawn();
            }
            let Some(m) = forma else { continue };
            let p = o.passo as f64;
            let (cella, scarto) = posto(DVec3::new(
                o.x0 + k.0 as f64 * p,
                0.0,
                o.z0 + k.1 as f64 * p,
            ));
            let e = commands.spawn((
                Mesh3d(forme.add(m)),
                MeshMaterial3d(mat.terreno.clone()),
                Transform::from_translation(scarto),
                cella,
                ChildOf(radice.0),
                MeshTag::new(0),
                NotShadowCaster,
            ));
            q.blocchi.insert(k, e.id());
        }
        if q.resto.is_empty() {
            q.coperte = q.nuove.take().unwrap_or_default();
            q.fatto = true;
        }
    }
    let vive = mag.regioni();
    let volute: Aree = vive
        .iter()
        .map(|r| r.regione.area)
        .filter(|a| mondo.largo_pronto(a))
        .collect();
    let fermo = q.lavoro.is_none() && q.nuove.is_none();
    if fermo && (!q.fatto || volute != q.coperte) {
        let quali = da_rifare(&o, &q.coperte, &volute, !q.fatto);
        let (o, aree) = (o.clone(), volute.clone());
        q.lavoro = Some((
            volute,
            AsyncComputeTaskPool::get().spawn(async move {
                quali
                    .into_iter()
                    .map(|k| (k, blocco(&o, &aree, k)))
                    .collect()
            }),
        ));
    }
    mondo.orizzonte = q.fatto && q.lavoro.is_none() && q.nuove.is_none();
}

pub struct OrizzontePlugin;

impl Plugin for OrizzontePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Orizzonti>()
            .add_systems(Update, aggiorna.after(crate::pezzi::aggiorna));
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn si_rifanno_solo_i_blocchi_toccati() {
        let (c, r) = (257, 257);
        let o = Orizzonte {
            colonne: c,
            righe: r,
            passo: 100.0,
            base: 100.0,
            scala: 1.0,
            quote: vec![50; (c * r) as usize],
            ..Default::default()
        };
        let a = [1000.0, 12000.0, 1000.0, 12000.0];
        assert_eq!(da_rifare(&o, &vec![], &vec![], true).len(), 16);
        assert_eq!(da_rifare(&o, &vec![a], &vec![a], false).len(), 0);
        assert_eq!(da_rifare(&o, &vec![], &vec![a], false).len(), 4);
        // dentro l'area l'orizzonte non si disegna, fuori resta com'era
        assert!(blocco(&o, &vec![[-1000.0, 9000.0, -1000.0, 9000.0]], (0, 0)).is_none());
        assert!(blocco(&o, &vec![a], (64, 64)).is_some());
        assert!(blocco(&o, &vec![a], (192, 192)).is_some());
    }
}
