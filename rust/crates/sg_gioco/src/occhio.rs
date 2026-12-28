//! Telecamera principale: creazione e inseguimento del veicolo.

use crate::guida::{Guida, Muovi, SuoloVivo};
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::math::DVec3;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use big_space::prelude::FloatingOrigin;
use sg_fisica::Suolo;
use sg_grafica::ambiente::Ambiente;
use sg_grafica::finale::Finale;
use sg_grafica::temporale::Temporale;
use sg_mondo::spazio::{Occhio, Radice, SeguiOcchio, posto};

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Vista {
    #[default]
    Dietro,
    Alta,
    Casco,
    Ruota,
}

/// Dove sta e dove guarda la telecamera (coordinate vere).
#[derive(Resource, Clone, Copy, Debug)]
pub struct Inquadratura {
    pub occhio: DVec3,
    pub guarda: DVec3,
    pub su: Vec3,
    pub fov: f32,
    /// Falso quando la telecamera la muove qualcun altro (fotografie, modalità foto).
    pub segue: bool,
}

impl Default for Inquadratura {
    fn default() -> Self {
        Self {
            occhio: DVec3::ZERO,
            guarda: DVec3::NEG_Z,
            su: Vec3::Y,
            fov: 65.0,
            segue: true,
        }
    }
}

#[derive(Component)]
pub struct LuceDelCielo;

/// Risoluzione interna scelta (1 = piena).
#[derive(Resource, Clone, Copy)]
pub struct ScalaInterna(pub f32);

pub fn crea(mut commands: Commands, radice: Res<Radice>, scala: Res<ScalaInterna>, bersaglio: Option<Res<crate::scatti::Pellicola>>) {
    let mut e = commands.spawn((
        Name::new("occhio"),
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: 65f32.to_radians(),
            near: 0.08,
            far: 60000.0,
            ..default()
        }),
        Transform::default(),
        big_space::prelude::CellCoord::default(),
        ChildOf(radice.0),
        FloatingOrigin,
        Occhio,
        Tonemapping::None,
        DebandDither::Disabled,
        Msaa::Off,
        Temporale {
            scala: scala.0,
            taglio: 0,
        },
        Bloom {
            intensity: 0.10,
            ..Bloom::NATURAL
        },
        Finale::default(),
        // l'acqua legge ciò che ha dietro; la copia la fa `sg_grafica::dietro`
        bevy::pbr::ScreenSpaceTransmission {
            steps: 0,
            quality: bevy::pbr::ScreenSpaceTransmissionQuality::Low,
        },
    ));
    if let Some(p) = bersaglio {
        e.insert(RenderTarget::Image(p.0.clone().into()));
    }
    commands.spawn((
        Name::new("sole"),
        LuceDelCielo,
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.4,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 130.0,
            first_cascade_far_bound: 11.0,
            overlap_proportion: 0.15,
            ..default()
        }
        .build(),
        Transform::default(),
        big_space::prelude::CellCoord::default(),
        ChildOf(radice.0),
    ));
}

fn segui(
    tempo: Res<Time>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    vista: Res<Vista>,
    mut inq: ResMut<Inquadratura>,
) {
    if !inq.segue {
        return;
    }
    let v = guida.sim.veicolo();
    let p = guida.posizione();
    let posa = guida.sim.posa();
    let ang = posa.rotazione[1] - v.derapata;
    let avanti = DVec3::new(-ang.sin(), 0.0, -ang.cos());
    let dt = tempo.delta_secs_f64();
    let galleria = v.in_galleria;
    let (dietro, alto) = match (*vista, galleria) {
        (Vista::Ruota, _) => (2.6, 0.55),
        (_, true) => (6.0, 2.2),
        (Vista::Alta, _) => (22.0, 10.0),
        _ => (6.2, 2.35),
    };
    let mut voluto = p - avanti * dietro + DVec3::Y * alto;
    if !galleria {
        let t = suolo.suolo.quota_suolo(voluto.x, voluto.z, voluto.y).y;
        voluto.y = voluto.y.max(t + if *vista == Vista::Ruota { 0.35 } else { 1.0 });
    }
    // un muro tra la moto e la telecamera: ci si ferma prima
    let testa = p + DVec3::Y * 1.6;
    let mut bloccata = false;
    for k in 1..=20 {
        let q = testa.lerp(voluto, k as f64 / 20.0);
        if suolo.suolo.dentro_edificio(q.x, q.z, q.y) {
            voluto = testa.lerp(voluto, ((k as f64 - 1.5) / 20.0).max(0.0));
            bloccata = true;
            break;
        }
    }
    if bloccata || galleria || inq.occhio.distance(voluto) > 60.0 {
        inq.occhio = voluto;
    } else {
        let k = 1.0 - (-dt * 6.5).exp();
        inq.occhio = inq.occhio.lerp(voluto, k);
    }
    inq.guarda = p + avanti * 4.0 + DVec3::Y * 1.1;
    // il campo visivo si allarga un po' con la velocità
    let largo = 62.0 + 14.0 * (v.velocita.abs() / 60.0).min(1.0) as f32;
    inq.fov += (largo - inq.fov) * (1.0 - (-dt as f32 * 3.0).exp());
}

fn applica(
    inq: Res<Inquadratura>,
    mut occhio: Query<(&mut Transform, &mut big_space::prelude::CellCoord, &mut Projection), (With<Occhio>, Without<LuceDelCielo>)>,
    amb: Res<Ambiente>,
    mut sole: Query<&mut Transform, With<LuceDelCielo>>,
) {
    if let Ok((mut t, mut c, mut pr)) = occhio.single_mut() {
        let (cella, scarto) = posto(inq.occhio);
        c.set_if_neq(cella);
        let dir = (inq.guarda - inq.occhio).as_vec3().normalize_or(Vec3::NEG_Z);
        *t = Transform::from_translation(scarto).looking_to(dir, inq.su);
        if let Projection::Perspective(p) = &mut *pr {
            let f = inq.fov.to_radians();
            if (p.fov - f).abs() > 1e-4 {
                p.fov = f;
            }
        }
    }
    let dir = if amb.sole.y > -0.02 { amb.sole } else { amb.luna };
    for mut t in &mut sole {
        let nuovo = Transform::default().looking_to(-dir, Vec3::Y);
        if t.rotation.angle_between(nuovo.rotation) > 0.0004 {
            *t = nuovo;
        }
    }
}

pub struct OcchioPlugin;

impl Plugin for OcchioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vista>()
            .init_resource::<Inquadratura>()
            .add_systems(Startup, crea)
            .add_systems(Update, segui.after(Muovi))
            .add_systems(PostUpdate, applica.before(SeguiOcchio));
    }
}
