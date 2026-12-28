//! Swissgass: costruzione dell'applicazione.
pub mod scatti;

use bevy::app::ScheduleRunnerPlugin;
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use scatti::{Pellicola, Rullino, Scatto};
use sg_grafica::ambiente::{Ambiente, Meteo};
use sg_grafica::finale::Finale;
use sg_grafica::libreria::Strato;
use sg_grafica::materiali::Materiali;
use sg_grafica::nuvole::Nuvole;
use sg_grafica::temporale::Temporale;

/// Scatola con tutti gli attributi delle superfici.
fn scatola(m: Vec3, strato: Strato, tinta: [f32; 3]) -> Mesh {
    let base = Mesh::from(Cuboid::from_size(m));
    let n = base.count_vertices();
    let pos: Vec<[f32; 3]> = base
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let nor: Vec<[f32; 3]> = base
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let uv: Vec<[f32; 2]> = pos
        .iter()
        .zip(&nor)
        .map(|(p, n)| {
            if n[1].abs() > 0.5 {
                [p[0], p[2]]
            } else if n[0].abs() > 0.5 {
                [p[2], -p[1]]
            } else {
                [p[0], -p[1]]
            }
        })
        .collect();
    let indici = match base.indices() {
        Some(i) => i.iter().map(|i| i as u32).collect(),
        None => Vec::new(),
    };
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[strato as u8 as f32, 0.0]; n])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            vec![[tinta[0], tinta[1], tinta[2], 1.0]; n],
        )
        .with_inserted_indices(Indices::U32(indici))
}

/// Scena minima per provare luce, cielo e colore.
pub fn prova_luce() -> anyhow::Result<()> {
    let cartella = std::env::args().nth(1).unwrap_or_else(|| "uscite".into());
    std::fs::create_dir_all(&cartella)?;
    let misura = UVec2::new(960, 540);
    let mut scatti = Vec::new();
    for (nome, ora, meteo) in [
        ("giorno", 14.0, "sereno"),
        ("variabile", 11.0, "variabile"),
        ("tramonto", 18.4, "variabile"),
        ("crepuscolo", 19.2, "sereno"),
        ("notte", 22.5, "sereno"),
        ("pioggia", 16.0, "pioggia_intensa"),
    ] {
        scatti.push(Scatto {
            nome: nome.into(),
            ora,
            meteo: meteo.into(),
            occhio: Vec3::new(8.0, 3.0, 14.0),
            guarda: if ora > 15.0 { Vec3::new(-8.0, 5.0, 4.0) } else { Vec3::new(0.0, 4.0, 0.0) },
        });
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO))
        .add_plugins(sg_grafica::GraficaPlugin)
        .insert_resource(Rullino {
            cartella: cartella.into(),
            misura,
            attesa: 10,
            scatti,
            attuale: 0,
            contati: 0,
            in_corso: false,
        })
        .add_systems(PostStartup, scena)
        .add_systems(Update, gira)
        .run();
    Ok(())
}

fn scena(
    mut commands: Commands,
    mut immagini: ResMut<Assets<Image>>,
    mut forme: ResMut<Assets<Mesh>>,
    mat: Res<Materiali>,
    r: Res<Rullino>,
) {
    let p = Pellicola(scatti::crea_pellicola(&mut immagini, r.misura));
    commands.spawn((
        Camera3d::default(),
        scatti::bersaglio(&p),
        Projection::from(PerspectiveProjection {
            fov: 60f32.to_radians(),
            near: 0.1,
            far: 40000.0,
            ..default()
        }),
        Transform::default(),
        Tonemapping::None,
        Msaa::Off,
        Temporale {
            scala: 0.67,
            taglio: 0,
        },
        Bloom::NATURAL,
        Finale::default(),
    ));
    commands.insert_resource(p);
    let mut metti = |m: Vec3, p: Vec3, s: Strato, t: [f32; 3]| {
        commands.spawn((
            Mesh3d(forme.add(scatola(m, s, t))),
            MeshMaterial3d(mat.superficie.clone()),
            Transform::from_translation(p),
        ));
    };
    metti(Vec3::new(400.0, 1.0, 400.0), Vec3::new(0.0, -0.5, 0.0), Strato::Asfalto, [1.0; 3]);
    metti(Vec3::new(8.0, 9.0, 8.0), Vec3::new(-7.0, 4.5, 0.0), Strato::IntonacoLiscio, [1.0, 0.85, 0.6]);
    metti(Vec3::new(8.0, 6.0, 8.0), Vec3::new(5.0, 3.0, -8.0), Strato::Mattoni, [1.0; 3]);
    metti(Vec3::splat(1.0), Vec3::new(3.0, 0.5, 5.0), Strato::Legno, [1.0; 3]);
    metti(Vec3::splat(1.0), Vec3::new(1.0, 0.5, 6.0), Strato::Metallo, [1.0; 3]);
    metti(Vec3::splat(1.0), Vec3::new(5.0, 0.5, 6.0), Strato::Prato, [1.0; 3]);
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 120.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
        .build(),
        Transform::default(),
    ));
}

fn gira(
    mut commands: Commands,
    mut r: ResMut<Rullino>,
    p: Res<Pellicola>,
    mut amb: ResMut<Ambiente>,
    mut volta: ResMut<sg_grafica::ambiente::Volta>,
    mut nuvole: ResMut<Nuvole>,
    mut cam: Query<(&mut Transform, &mut Temporale), Without<DirectionalLight>>,
    mut sole: Query<&mut Transform, With<DirectionalLight>>,
    mut esci: MessageWriter<AppExit>,
) {
    if r.in_corso {
        return;
    }
    let Some(s) = r.scatti.get(r.attuale).cloned() else {
        esci.write(AppExit::Success);
        return;
    };
    if r.contati == 0 {
        amb.ora = s.ora;
        amb.meteo = Meteo::da_chiave(&s.meteo).unwrap_or_default();
        amb.a_regime();
        volta.calcola_ora(&amb);
        nuvole.subito = 2;
        for (mut t, mut tmp) in &mut cam {
            *t = Transform::from_translation(s.occhio).looking_at(s.guarda, Vec3::Y);
            tmp.taglio += 1;
        }
        let dir = if amb.sole.y > -0.03 { amb.sole } else { amb.luna };
        for mut t in &mut sole {
            *t = Transform::default().looking_to(-dir, Vec3::Y);
        }
    }
    r.contati += 1;
    if r.contati > r.attesa {
        r.in_corso = true;
        let percorso = r.cartella.join(format!("{}.png", s.nome));
        scatti::scatta(&mut commands, &p, percorso);
    }
}
