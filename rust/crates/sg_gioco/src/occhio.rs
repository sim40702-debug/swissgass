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
use sg_grafica::mosso::Mosso;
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
    /// Al prossimo giro la telecamera va subito al suo posto dietro al veicolo, senza arrivarci piano.
    pub riparti: bool,
}

impl Default for Inquadratura {
    fn default() -> Self {
        Self {
            occhio: DVec3::ZERO,
            guarda: DVec3::NEG_Z,
            su: Vec3::Y,
            fov: 65.0,
            segue: true,
            riparti: false,
        }
    }
}

#[derive(Component)]
pub struct LuceDelCielo;

/// Risoluzione interna scelta (1 = piena).
#[derive(Resource, Clone, Copy)]
pub struct ScalaInterna(pub f32);

pub fn bagliore() -> Bloom {
    Bloom {
        intensity: 0.10,
        ..Bloom::NATURAL
    }
}

/// Fin dove si vede, m.
const LONTANO: f32 = 60000.0;

pub fn crea(
    mut commands: Commands,
    radice: Res<Radice>,
    scala: Res<ScalaInterna>,
    bersaglio: Option<Res<crate::scatti::Pellicola>>,
) {
    let mut e = commands.spawn((
        Name::new("occhio"),
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: 65f32.to_radians(),
            near: 0.08,
            far: LONTANO,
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
            ..default()
        },
        bagliore(),
        (
            Finale::default(),
            Mosso {
                forza: 0.0,
                campioni: 8,
                dt: 0.0,
            },
        ),
        // l'acqua legge ciò che ha dietro; la copia la fa `sg_grafica::dietro`
        bevy::pbr::ScreenSpaceTransmission {
            steps: 0,
            quality: bevy::pbr::ScreenSpaceTransmissionQuality::Low,
        },
    ));
    e.insert(IsDefaultUiCamera);
    if let Some(p) = bersaglio {
        e.insert(RenderTarget::Image(p.0.clone().into()));
    }
    commands.spawn((
        Name::new("sole"),
        LuceDelCielo,
        // vede anche le geometrie che servono solo a fare ombra
        bevy::camera::visibility::RenderLayers::from_layers(&[0, crate::veicolo::STRATO_OMBRE]),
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

/// Scossoni della strada e del motore: due rumori lisci, sempre diversi, mai a scatti.
fn trema(t: f32, k: f32) -> f32 {
    (t * 1.7 * k).sin() * 0.5 + (t * 2.9 * k + 1.3).sin() * 0.3 + (t * 5.3 * k + 4.1).sin() * 0.2
}

fn segui(
    tempo: Res<Time>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    vista: Res<Vista>,
    scelte: Res<crate::qualita::Scelte>,
    modello: Res<crate::modello::Modello>,
    mut inq: ResMut<Inquadratura>,
    mut stretta: Local<Option<Vista>>,
) {
    if !inq.segue {
        return;
    }
    let v = guida.sim.veicolo();
    let p = guida.posizione();
    let posa = guida.sim.posa();
    let q = posa.quaternione();
    let giro = Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32);
    let ang = if v.scheda.carreggiata > 0.0 {
        v.direzione
    } else {
        v.angolo
    };
    let avanti = DVec3::new(-ang.sin(), 0.0, -ang.cos());
    let dt = tempo.delta_secs_f64();
    let t = tempo.elapsed_secs_wrapped();
    let galleria = v.in_galleria;
    let tel = scelte.0.telecamera_vera();
    let vel = v.velocita.abs() as f32;
    let corsa = (vel / 60.0).min(1.0);
    let cambiata = *stretta != Some(*vista);
    *stretta = Some(*vista);
    let mut ripartito = guida.sim.eventi().contains(&sg_fisica::Evento::Ripartito);
    ripartito |= cambiata || std::mem::take(&mut inq.riparti);
    let scossa = tel.vibrazione
        * (0.0016 * corsa * corsa + 0.0004 * corsa)
        * if v.in_aria { 0.0 } else { 1.0 };

    if *vista == Vista::Casco && v.caduta <= 0.0 {
        // la testa resta più dritta della moto e guarda verso la strada
        let su = (Vec3::Y * 0.42 + giro * Vec3::Y * 0.58).normalize();
        let auto = v.scheda.carreggiata > 0.0;
        // un po' più indietro degli occhi veri: così in fondo si vedono manubrio e strumenti
        let testa = giro
            * (Vec3::from(modello.0.occhi)
                + if auto {
                    Vec3::ZERO
                } else {
                    Vec3::new(0.0, 0.05, 0.34)
                });
        inq.occhio = p + testa.as_dvec3();
        let dir = giro
            * Vec3::new(
                -(v.sterzo_dolce as f32) * -0.10,
                if auto { -0.06 } else { -0.30 },
                -1.0,
            )
            .normalize();
        let dir = dir + Vec3::new(trema(t, 9.0), trema(t + 7.0, 11.0), 0.0) * scossa * 1.6;
        inq.guarda = inq.occhio + dir.as_dvec3();
        inq.su = su;
        let largo = 78.0 + 8.0 * tel.campo * corsa;
        inq.fov += (largo - inq.fov)
            * if ripartito {
                1.0
            } else {
                1.0 - (-dt as f32 * 3.0).exp()
            };
        return;
    }
    if *vista == Vista::Ruota {
        // accanto alla ruota dietro, rasoterra
        let lato = giro * Vec3::X;
        let dietro = avanti * -1.75 + lato.as_dvec3() * 0.62 + DVec3::Y * 0.42;
        let mut o = p + dietro;
        let suola = suolo.suolo.quota_suolo(o.x, o.z, o.y).y;
        o.y = o.y.max(suola + 0.22);
        inq.occhio = o;
        inq.guarda = p
            + avanti * 3.2
            + DVec3::Y * 0.62
            + DVec3::new(0.0, (trema(t, 13.0) * scossa * 4.0) as f64, 0.0);
        inq.su = (Vec3::Y * 0.8 + giro * Vec3::Y * 0.2).normalize();
        let largo = 68.0 + 14.0 * tel.campo * corsa;
        inq.fov += (largo - inq.fov)
            * if ripartito {
                1.0
            } else {
                1.0 - (-dt as f32 * 3.0).exp()
            };
        return;
    }
    let (dietro, alto) = match (*vista, galleria) {
        (_, true) => (6.0, 2.2),
        (Vista::Alta, _) => (22.0, 10.0),
        _ => (6.2, 2.35),
    };
    let mut voluto = p - avanti * dietro + DVec3::Y * alto;
    if !galleria {
        let t = suolo.suolo.quota_suolo(voluto.x, voluto.z, voluto.y).y;
        voluto.y = voluto.y.max(t + 1.0);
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
    if bloccata || galleria || ripartito || inq.occhio.distance(voluto) > 60.0 {
        inq.occhio = voluto;
    } else {
        let k = 1.0 - (-dt * 6.5).exp();
        inq.occhio = inq.occhio.lerp(voluto, k);
    }
    let scosse = DVec3::new(
        trema(t, 8.0) as f64,
        trema(t + 3.0, 10.0) as f64,
        trema(t + 9.0, 7.0) as f64,
    ) * (scossa * 8.0) as f64;
    inq.guarda = p + avanti * 4.0 + DVec3::Y * 1.1 + scosse;
    inq.su = (Vec3::Y * 0.88 + giro * Vec3::Y * 0.12).normalize();
    // il campo visivo si allarga un po' con la velocità
    let largo = tel.campo_base + 14.0 * tel.campo * corsa;
    inq.fov += (largo - inq.fov)
        * if ripartito {
            1.0
        } else {
            1.0 - (-dt as f32 * 3.0).exp()
        };
}

fn applica(
    inq: Res<Inquadratura>,
    mut occhio: Query<
        (
            &mut Transform,
            &mut big_space::prelude::CellCoord,
            &mut Projection,
        ),
        (With<Occhio>, Without<LuceDelCielo>),
    >,
    amb: Res<Ambiente>,
    mut sole: Query<&mut Transform, With<LuceDelCielo>>,
) {
    if let Ok((mut t, mut c, mut pr)) = occhio.single_mut() {
        let (cella, scarto) = posto(inq.occhio);
        c.set_if_neq(cella);
        let dir = (inq.guarda - inq.occhio)
            .as_vec3()
            .normalize_or(Vec3::NEG_Z);
        *t = Transform::from_translation(scarto).looking_to(dir, inq.su);
        if let Projection::Perspective(p) = &mut *pr {
            // in fondo a una galleria lunga fuori non si disegna niente
            let far = if amb.sepolto {
                sg_mondo::arredo::SEPOLTO as f32
            } else {
                LONTANO
            };
            if p.far != far {
                p.far = far;
            }
            let f = inq.fov.to_radians();
            if (p.fov - f).abs() > 1e-4 {
                p.fov = f;
            }
        }
    }
    let dir = if amb.sole.y > -0.02 {
        amb.sole
    } else {
        amb.luna
    };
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
