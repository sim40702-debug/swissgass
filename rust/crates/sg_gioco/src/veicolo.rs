//! Il veicolo che si vede: modello, parti che si muovono, luci e pilota con cinematica inversa.

use crate::guida::{Guida, Muovi};
use crate::modello::{self, Modello};
use crate::occhio::{Inquadratura, Vista};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::visibility::RenderLayers;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::math::{Affine3A, DVec3};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use big_space::prelude::CellCoord;
use sg_fisica::IdVeicolo;
use sg_grafica::ambiente::{Ambiente, AmbienteGpu, luci_accese};
use sg_grafica::comune::{AggiornaAmbiente, Comune};
use sg_grafica::materiali::{Carrozzeria, DatiCarrozzeria};
use sg_mondo::spazio::{Occhio, Radice, SeguiOcchio, posto};
use std::collections::HashMap;

#[derive(Component)]
struct CorpoMoto;
#[derive(Component)]
struct CorpoPilota;

/// Parti del modello trovate dopo il caricamento, con la loro posizione di partenza.
#[derive(Resource, Default)]
struct Parti {
    id: Option<IdVeicolo>,
    moto: Option<Entity>,
    pilota: Option<Entity>,
    nodi: HashMap<String, (Entity, Transform)>,
    ossa: HashMap<String, Osso>,
    /// Geometrie per livello di dettaglio: (livello, pilota?, entità).
    livelli: Vec<(u8, bool, Entity)>,
    stop: Vec<Handle<Carrozzeria>>,
    faro: Vec<Handle<Carrozzeria>>,
    display: Vec<Handle<Carrozzeria>>,
    retro: Vec<Handle<Carrozzeria>>,
    /// Materiali che il garage può colorare: nome della parte, materiale, colore di fabbrica.
    vernici: Vec<(String, Handle<Carrozzeria>, Vec4)>,
    pronta: bool,
    senza_testa: bool,
    /// Movimento morbido del corpo del pilota.
    corpo: Corpo,
}

struct Osso {
    e: Entity,
    padre: Option<String>,
    /// Posizione di riposo rispetto all'osso padre e nello spazio del modello.
    locale: Transform,
    riposo: Affine3A,
}

#[derive(Default, Clone, Copy)]
struct Corpo {
    lato: f32,
    avanti: f32,
    alto: f32,
    piede: f32,
    sguardo: f32,
}

/// Il modello è pronto da vedere?
#[derive(Resource, Default)]
pub struct VeicoloPronto(pub bool);

fn carica(
    mut commands: Commands,
    guida: Res<Guida>,
    mut parti: ResMut<Parti>,
    mut modello: ResMut<Modello>,
    mut pronto: ResMut<VeicoloPronto>,
    risorse: Res<AssetServer>,
    radice: Res<Radice>,
) {
    let id = guida.sim.veicolo().scheda.id;
    if parti.id == Some(id) {
        return;
    }
    for e in [parti.moto, parti.pilota].into_iter().flatten() {
        commands.entity(e).despawn();
    }
    pronto.0 = false;
    modello.0 = modello::leggi(id).unwrap_or_else(|e| {
        error!("{e}");
        modello::Misure::default()
    });
    let mut metti = |f: String| {
        commands
            .spawn((
                WorldAssetRoot(risorse.load(GltfAssetLabel::Scene(0).from_asset(f))),
                Transform::default(),
                CellCoord::default(),
                ChildOf(radice.0),
                Visibility::default(),
            ))
            .id()
    };
    let moto = metti(format!("{}.glb", modello::file(id)));
    let pilota = metti(modello::pilota(id));
    commands.entity(moto).insert(CorpoMoto);
    commands.entity(pilota).insert(CorpoPilota);
    *parti = Parti {
        id: Some(id),
        moto: Some(moto),
        pilota: Some(pilota),
        ..default()
    };
}

fn da_standard(m: &StandardMaterial, nome: &str, comune: &Comune) -> Carrozzeria {
    let c = m.base_color.to_linear();
    let luce = match nome {
        // luminanze vere in cd/m², guardate da davanti
        "luce_anteriore" => Vec3::new(1.0, 0.97, 0.92) * 9000.0,
        "luce_giorno" => Vec3::new(1.0, 1.0, 1.0) * 5000.0,
        "luce_stop" => Vec3::new(1.0, 0.03, 0.02) * 260.0,
        "display" => Vec3::new(0.5, 0.75, 1.0) * 120.0,
        _ => Vec3::ZERO,
    };
    Carrozzeria::nuovo(
        comune,
        DatiCarrozzeria {
            colore: Vec4::new(
                c.red,
                c.green,
                c.blue,
                // vetri e plexiglas: quanto coprono ciò che hanno dietro
                if matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_)) {
                    1.0
                } else {
                    c.alpha.clamp(0.02, 0.98)
                },
            ),
            finitura: Vec4::new(
                m.perceptual_roughness,
                m.metallic,
                m.clearcoat,
                if m.normal_map_texture.is_some() {
                    1.0
                } else {
                    0.0
                },
            ),
            luce: luce.extend(if m.metallic_roughness_texture.is_some() {
                1.0
            } else {
                0.0
            }),
        },
        m.base_color_texture.clone(),
        m.normal_map_texture.clone(),
        m.metallic_roughness_texture.clone(),
    )
}

#[allow(clippy::too_many_arguments)]
fn trova(
    mut commands: Commands,
    mut parti: ResMut<Parti>,
    figli: Query<&Children>,
    nomi: Query<&Name>,
    pose: Query<&Transform>,
    vecchi: Query<&MeshMaterial3d<StandardMaterial>>,
    padri: Query<&ChildOf>,
    comune: Option<Res<Comune>>,
    standard: Res<Assets<StandardMaterial>>,
    nomi_materiali: Query<&bevy::gltf::GltfMaterialName>,
    mut nuovi: ResMut<Assets<Carrozzeria>>,
    mut pronto: ResMut<VeicoloPronto>,
    modello: Res<Modello>,
) {
    let (Some(comune), false, Some(moto), Some(pilota)) =
        (comune, parti.pronta, parti.moto, parti.pilota)
    else {
        return;
    };
    let tutti = |r: Entity| figli.iter_descendants(r).collect::<Vec<_>>();
    let (dm, dp) = (tutti(moto), tutti(pilota));
    if dm.is_empty() || dp.is_empty() {
        return;
    }
    let mut fatti: HashMap<AssetId<StandardMaterial>, Handle<Carrozzeria>> = HashMap::new();
    let parti = &mut *parti;
    for (e, e_pilota) in dm
        .iter()
        .map(|e| (*e, false))
        .chain(dp.iter().map(|e| (*e, true)))
    {
        let nome = nomi
            .get(e)
            .map(|n| n.as_str().to_string())
            .unwrap_or_default();
        if let Ok(m) = vecchi.get(e) {
            let Some(s) = standard.get(&m.0) else { return };
            let nm = nomi_materiali
                .get(e)
                .map(|n| n.0.clone())
                .unwrap_or_default();
            let nuovo = !fatti.contains_key(&m.0.id());
            let h = fatti
                .entry(m.0.id())
                .or_insert_with(|| nuovi.add(da_standard(s, &nm, &comune)))
                .clone();
            if nuovo
                && !e_pilota
                && let Some(parte) = modello.0.parte_di(&nm)
                && let Some(c) = nuovi.get(&h)
            {
                parti
                    .vernici
                    .push((parte.to_string(), h.clone(), c.dati.colore));
            }
            match nm.as_str() {
                "luce_stop" => parti.stop.push(h.clone()),
                "luce_anteriore" => parti.faro.push(h.clone()),
                "luce_retromarcia" => parti.retro.push(h.clone()),
                "display" => parti.display.push(h.clone()),
                _ => {}
            }
            commands
                .entity(e)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(h), NoFrustumCulling));
            // livello di dettaglio: dal nome del nodo o del suo padre
            let sopra = padri
                .get(e)
                .ok()
                .and_then(|p| nomi.get(p.parent()).ok())
                .map(|n| n.as_str().to_string())
                .unwrap_or_default();
            for l in 0..3u8 {
                let fine = format!("_lod{l}");
                if nome.contains(&fine) || sopra.ends_with(&fine) {
                    parti.livelli.push((l, e_pilota, e));
                    break;
                }
            }
        }
        if let Ok(t) = pose.get(e) {
            if e_pilota {
                let padre = padri
                    .get(e)
                    .ok()
                    .and_then(|p| nomi.get(p.parent()).ok())
                    .map(|n| n.as_str().to_string());
                let sopra = padre
                    .as_ref()
                    .and_then(|p| parti.ossa.get(p))
                    .map_or(Affine3A::IDENTITY, |o| o.riposo);
                if !nome.contains("_lod") && !nome.is_empty() {
                    parti.ossa.insert(
                        nome.clone(),
                        Osso {
                            e,
                            padre,
                            locale: *t,
                            riposo: sopra * t.compute_affine(),
                        },
                    );
                }
            } else if !nome.is_empty() {
                parti.nodi.insert(nome.clone(), (e, *t));
            }
        }
    }
    // il pilota del file sta seduto sulla SM 450: ogni veicolo ha la sua posa di riposo
    let nuove: HashMap<String, Affine3A> = modello
        .0
        .pilota
        .ossa
        .iter()
        .map(|(n, o)| {
            (
                n.clone(),
                Affine3A::from_rotation_translation(
                    Quat::from_array(o.rotazione_mondo).normalize(),
                    o.inizio.into(),
                ),
            )
        })
        .collect();
    for (n, r) in &nuove {
        let Some(o) = parti.ossa.get(n) else { continue };
        let sopra = o
            .padre
            .as_ref()
            .and_then(|p| {
                nuove
                    .get(p)
                    .copied()
                    .or_else(|| parti.ossa.get(p).map(|o| o.riposo))
            })
            .unwrap_or(Affine3A::IDENTITY);
        let (scala, giro, posto) = (sopra.inverse() * *r).to_scale_rotation_translation();
        let vecchia = o.locale.scale;
        let _ = scala;
        if let Some(o) = parti.ossa.get_mut(n) {
            o.riposo = *r;
            o.locale = Transform {
                translation: posto,
                rotation: giro,
                scale: vecchia,
            };
        }
    }
    parti.pronta = true;
    pronto.0 = true;
}

fn ruota(a: &Affine3A) -> Quat {
    Quat::from_mat3a(&a.matrix3)
}

/// Due ossa che devono arrivare a un punto: ritorna le rotazioni (nello spazio del modello) di quella alta e di quella bassa.
fn due_ossa(
    alta: &Osso,
    bassa: &Osso,
    fine: &Osso,
    da: Vec3,
    meta: Vec3,
    piega_verso: Vec3,
) -> (Quat, Quat) {
    let p = |o: &Osso| Vec3::from(o.riposo.translation);
    let (r0, r1, r2) = (p(alta), p(bassa), p(fine));
    let (l1, l2) = (r0.distance(r1), r1.distance(r2));
    let tiro = meta - da;
    let d = tiro.length().clamp((l1 - l2).abs() + 0.01, l1 + l2 - 0.004);
    let asse = tiro.normalize_or(Vec3::NEG_Y);
    let lungo = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let fuori = (l1 * l1 - lungo * lungo).max(0.0).sqrt();
    let lato =
        (piega_verso - asse * piega_verso.dot(asse)).normalize_or(asse.any_orthonormal_vector());
    let gomito = da + asse * lungo + lato * fuori;
    // si gira l'osso dalla posa di riposo alla nuova: stessa direzione e stesso piano di piega
    let gira = |a0: Vec3, b0: Vec3, a1: Vec3, b1: Vec3, n0: Vec3, n1: Vec3| {
        let base = |a: Vec3, b: Vec3, n: Vec3| {
            let y = (b - a).normalize_or(Vec3::Y);
            let x = (n - y * n.dot(y)).normalize_or(y.any_orthonormal_vector());
            Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
        };
        base(a1, b1, n1) * base(a0, b0, n0).inverse()
    };
    let n0 = (r1 - r0).cross(r2 - r1).normalize_or(Vec3::X);
    let n1 = (gomito - da).cross(da + asse * d - gomito).normalize_or(n0);
    (
        gira(r0, r1, da, gomito, n0, n1) * ruota(&alta.riposo),
        gira(r1, r2, gomito, da + asse * d, n0, n1) * ruota(&bassa.riposo),
    )
}

#[allow(clippy::too_many_arguments)]
fn muovi(
    tempo: Res<Time>,
    guida: Res<Guida>,
    vista: Res<Vista>,
    inq: Res<Inquadratura>,
    mut parti: ResMut<Parti>,
    mut pose: Query<&mut Transform, Without<Occhio>>,
    mut celle: Query<&mut CellCoord, Without<Occhio>>,
    modello: Res<Modello>,
) {
    if !parti.pronta {
        return;
    }
    let parti = &mut *parti;
    let v = guida.sim.veicolo();
    let posa = guida.sim.posa();
    let q = posa.quaternione();
    let giro = Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32);
    let (cella, scarto) = posto(DVec3::from(posa.posizione));
    for r in [parti.moto, parti.pilota].into_iter().flatten() {
        if let (Ok(mut t), Ok(mut c)) = (pose.get_mut(r), celle.get_mut(r)) {
            c.set_if_neq(cella);
            *t = Transform::from_translation(scarto).with_rotation(giro);
        }
    }
    let mut nodo = |n: &str, f: &dyn Fn(&Transform) -> Transform| {
        if let Some((e, base)) = parti.nodi.get(n)
            && let Ok(mut t) = pose.get_mut(*e)
        {
            *t = f(base);
        }
    };
    let sterzo = posa.sterzo as f32;
    nodo("sterzo", &|b| Transform {
        rotation: b.rotation * Quat::from_rotation_y(sterzo),
        ..*b
    });
    nodo("ruota_davanti", &|b| Transform {
        rotation: b.rotation * Quat::from_rotation_x(posa.ruota_davanti as f32),
        ..*b
    });
    nodo("ruota_dietro", &|b| Transform {
        rotation: b.rotation * Quat::from_rotation_x(posa.ruota_dietro as f32),
        ..*b
    });
    // macchina: ruote davanti sterzate, volante che gira sei volte tanto
    for n in ["sterzo_as", "sterzo_ad"] {
        nodo(n, &|b| Transform {
            rotation: b.rotation * Quat::from_rotation_y(sterzo),
            ..*b
        });
    }
    for (n, a) in [
        ("ruota_as", posa.ruota_davanti),
        ("ruota_ad", posa.ruota_davanti),
        ("ruota_ps", posa.ruota_dietro),
        ("ruota_pd", posa.ruota_dietro),
    ] {
        nodo(n, &|b| Transform {
            rotation: b.rotation * Quat::from_rotation_x(a as f32),
            ..*b
        });
    }
    nodo("volante", &|b| Transform {
        rotation: b.rotation * Quat::from_rotation_y(sterzo * 6.0),
        ..*b
    });
    let auto = v.scheda.carreggiata > 0.0;
    // forcella: affonda in frenata e sulle buche
    let preme = (v.molla as f32 - v.affondamento as f32 * 0.9).clamp(-0.03, 0.14);
    nodo("forcella_bassa", &|b| Transform {
        translation: b.translation + Vec3::Y * preme,
        ..*b
    });

    // --- pilota
    let dt = tempo.delta_secs().min(0.05);
    let vel = v.velocita.abs() as f32;
    let piega = v.piega as f32;
    let c = &mut parti.corpo;
    let va = |a: &mut f32, b: f32, k: f32| *a += (b - *a) * (1.0 - (-dt * k).exp());
    // supermotard: il busto resta più dritto della moto e il corpo si sposta all'esterno in alto
    va(
        &mut c.lato,
        if auto { 0.0 } else { piega.sin() * 0.16 },
        6.0,
    );
    va(
        &mut c.avanti,
        if auto { 0.0 } else { 1.0 } * (v.affondamento as f32 * 1.6).clamp(-0.1, 0.06)
            - v.impennata as f32 * 0.10,
        5.0,
    );
    let in_piedi = if auto {
        0.0
    } else {
        (v.impennata as f32).max(0.0) * 0.16 + if v.in_aria { 0.10 } else { 0.0 }
    };
    va(&mut c.alto, in_piedi - (v.molla as f32) * 0.5, 7.0);
    va(
        &mut c.piede,
        if !auto && vel < 1.2 && v.caduta <= 0.0 && v.impennata < 0.05 {
            1.0
        } else {
            0.0
        },
        5.0,
    );
    va(&mut c.sguardo, (v.sterzo_dolce as f32) * 0.5, 4.0);
    let corpo = *c;
    let volo = posa.pilota.is_some();
    if let (Some((p, r)), Some(e)) = (posa.pilota, parti.pilota)
        && let (Ok(mut t), Ok(mut c)) = (pose.get_mut(e), celle.get_mut(e))
    {
        // il pilota è volato via: gira attorno al suo bacino
        let bacino = parti
            .ossa
            .get("bacino")
            .map_or(Vec3::ZERO, |o| Vec3::from(o.riposo.translation));
        let (cella, s) = posto(DVec3::from(p));
        let g = Quat::from_euler(EulerRot::XYZ, r[0] as f32, r[1] as f32, r[2] as f32);
        c.set_if_neq(cella);
        *t = Transform::from_translation(s - g * bacino).with_rotation(g);
    }
    // dal casco si vedono braccia, mani e gambe: sparisce solo la testa, ridotta a un punto dentro il collo
    let casco = *vista == Vista::Casco && inq.segue && !volo;
    parti.senza_testa = casco;
    if !volo {
        posa_pilota(
            parti,
            &mut pose,
            &corpo,
            sterzo,
            if auto { 0.0 } else { piega },
            &modello.0,
        );
    }
}

/// Dove vanno le geometrie che fanno solo ombra: la telecamera guarda lo strato 0, il sole tutti e due.
pub const STRATO_OMBRE: usize = 1;

/// Quale versione del modello si vede e quale fa ombra. Quella piena (centomila triangoli e più) solo da vicinissimo, nel
/// garage e in modalità foto; l'ombra la fa sempre quella media, che da sola ha la stessa sagoma.
fn dettaglio(
    guida: Res<Guida>,
    inq: Res<Inquadratura>,
    modello: Res<Modello>,
    parti: Res<Parti>,
    regole: Res<sg_grafica::regole::Regole>,
    schermo: Option<Res<sg_ui::Schermo>>,
    mut vis: Query<&mut Visibility>,
    mut prima: Local<Option<(u8, u32)>>,
    mut commands: Commands,
) {
    if !parti.pronta {
        *prima = None;
        return;
    }
    use sg_dati::impostazioni::Profilo;
    let d = inq.occhio.distance(DVec3::from(guida.sim.posa().posizione)) as f32;
    let [mut l0, l1] = modello.0.distanze_lod;
    let in_posa =
        schermo.is_some_and(|s| matches!(s.pagina(), sg_ui::Pagina::Garage | sg_ui::Pagina::Foto));
    if !in_posa && !matches!(regole.profilo, Profilo::Alta | Profilo::Ultra) {
        l0 = l0.min(2.4);
    }
    let livello = if d < l0 {
        0
    } else if d < l1 {
        1
    } else {
        2
    };
    let chi = parti.livelli.first().map_or(0, |l| l.2.to_bits() as u32);
    if *prima == Some((livello, chi)) {
        return;
    }
    *prima = Some((livello, chi));
    let ombra = livello.max(1);
    for (l, _, e) in &parti.livelli {
        let (si_vede, fa_ombra) = (*l == livello, *l == ombra);
        if let Ok(mut x) = vis.get_mut(*e) {
            x.set_if_neq(if si_vede || fa_ombra {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        let mut c = commands.entity(*e);
        if si_vede {
            c.remove::<RenderLayers>();
        } else {
            c.insert(RenderLayers::layer(STRATO_OMBRE));
        }
        if fa_ombra {
            c.remove::<NotShadowCaster>();
        } else {
            c.insert(NotShadowCaster);
        }
    }
}

fn posa_pilota(
    parti: &Parti,
    pose: &mut Query<&mut Transform, Without<Occhio>>,
    c: &Corpo,
    sterzo: f32,
    piega: f32,
    misure: &modello::Misure,
) {
    let ossa = &parti.ossa;
    let Some(bacino) = ossa.get("bacino") else {
        return;
    };
    // rotazioni e posizioni nuove nello spazio del modello
    let mut nuove: HashMap<&str, Affine3A> = HashMap::new();
    let sposta = Vec3::new(-c.lato, c.alto, -c.avanti * 0.5);
    let gb = Quat::from_rotation_z(-c.lato * 0.7);
    nuove.insert(
        "bacino",
        Affine3A::from_rotation_translation(
            gb * ruota(&bacino.riposo),
            Vec3::from(bacino.riposo.translation) + sposta,
        ),
    );
    // busto: contropiega un po', si china in avanti in frenata e in impennata
    let chino = c.avanti * 1.6;
    for (n, k) in [
        ("colonna_1", 0.3),
        ("colonna_2", 0.35),
        ("colonna_3", 0.35),
        ("collo", -0.3),
        ("testa", -0.55),
    ] {
        let (Some(o), true) = (ossa.get(n), true) else {
            continue;
        };
        let Some(padre) = o.padre.as_deref().and_then(|p| nuove.get(p)).copied() else {
            continue;
        };
        let mut r = Quat::from_rotation_x(-chino * k);
        if n == "testa" {
            // gli occhi restano quasi orizzontali e guardano dentro la curva
            r = Quat::from_rotation_y(c.sguardo) * Quat::from_rotation_z(-piega * 0.45) * r;
        } else if n != "collo" {
            r = Quat::from_rotation_z(-piega * 0.12) * r;
        }
        let base = padre * o.locale.compute_affine();
        let rot = r * ruota(&base);
        nuove.insert(
            n,
            Affine3A::from_rotation_translation(rot, Vec3::from(base.translation)),
        );
    }
    // mani sul manubrio (che gira) e piedi sulle pedane
    let perno = parti
        .nodi
        .get("sterzo")
        .map_or((Vec3::ZERO, Quat::IDENTITY), |(_, t)| {
            (t.translation, t.rotation)
        });
    // in macchina le mani seguono il volante fino a un quarto di giro, poi lo lasciano scorrere
    let (centro, giro_mano) = misure
        .giro_volante((sterzo * 6.0).clamp(-1.5, 1.5))
        .unwrap_or((
            perno.0,
            perno.1 * Quat::from_rotation_y(sterzo) * perno.1.inverse(),
        ));
    let gira = |p: Vec3| centro + giro_mano * (p - centro);
    for (l, segno) in [("s", -1.0f32), ("d", 1.0)] {
        let n = |b: &str| format!("{b}_{l}");
        let trova = |b: &str| ossa.get_key_value(n(b).as_str());
        let (Some((kc, cl)), Some((kb, br)), Some((ka, av)), Some((km, ma))) = (
            trova("clavicola"),
            trova("braccio"),
            trova("avambraccio"),
            trova("mano"),
        ) else {
            continue;
        };
        if let Some(p) = cl.padre.as_deref().and_then(|p| nuove.get(p)).copied() {
            let gc = p * cl.locale.compute_affine();
            nuove.insert(kc, gc);
            let spalla = Vec3::from((gc * br.locale.compute_affine()).translation);
            let mano = gira(Vec3::from(ma.riposo.translation));
            // gomiti sciolti: un poco in fuori e verso il basso
            let (r1, r2) = due_ossa(
                br,
                av,
                ma,
                spalla,
                mano,
                Vec3::new(segno * 0.55, -0.62, 0.30),
            );
            let a1 = Affine3A::from_rotation_translation(r1, spalla);
            let gomito = Vec3::from((a1 * av.locale.compute_affine()).translation);
            nuove.insert(kb, a1);
            nuove.insert(ka, Affine3A::from_rotation_translation(r2, gomito));
            nuove.insert(
                km,
                Affine3A::from_rotation_translation(giro_mano * ruota(&ma.riposo), mano),
            );
        }
        let (Some((kc, co)), Some((ks, st)), Some((kp, pi))) =
            (trova("coscia"), trova("stinco"), trova("piede"))
        else {
            continue;
        };
        if let Some(b) = nuove.get("bacino").copied() {
            let anca = Vec3::from((b * co.locale.compute_affine()).translation);
            let mut caviglia = Vec3::from(pi.riposo.translation);
            let mut rp = ruota(&pi.riposo);
            // da fermo il piede sinistro va a terra
            if l == "s" && c.piede > 0.001 {
                let k = c.piede * c.piede * (3.0 - 2.0 * c.piede);
                caviglia = caviglia.lerp(Vec3::new(-0.36, 0.105, 0.06), k)
                    + Vec3::Y * 0.12 * (k * (1.0 - k)) * 4.0;
                rp = Quat::from_rotation_x(0.12 * k) * rp;
            }
            let (r1, r2) = due_ossa(
                co,
                st,
                pi,
                anca,
                caviglia,
                Vec3::new(segno * 0.35, 0.3, -1.0),
            );
            let a1 = Affine3A::from_rotation_translation(r1, anca);
            let gin = Vec3::from((a1 * st.locale.compute_affine()).translation);
            nuove.insert(kc, a1);
            nuove.insert(ks, Affine3A::from_rotation_translation(r2, gin));
            nuove.insert(kp, Affine3A::from_rotation_translation(rp, caviglia));
        }
    }
    // Dal casco si vedono solo braccia, mani e gambe. Busto e testa si riducono a un punto dietro la telecamera: la pelle
    // delle spalle si tende verso quel punto, fuori dall'inquadratura.
    let nascosto = |n: &str| {
        parti.senza_testa
            && (n.starts_with("colonna")
                || n.starts_with("clavicola")
                || matches!(n, "testa" | "collo"))
    };
    let dietro = Affine3A::from_scale_rotation_translation(
        Vec3::splat(0.001),
        Quat::IDENTITY,
        Vec3::new(0.0, 1.15, 0.85),
    );
    let globale = |n: &str| {
        if nascosto(n) {
            Some(dietro)
        } else {
            nuove.get(n).copied()
        }
    };
    // dallo spazio del modello a quello dell'osso padre
    for n in nuove.keys() {
        let (Some(o), Some(g)) = (ossa.get(*n), globale(n)) else {
            continue;
        };
        let padre = o
            .padre
            .as_deref()
            .map(|p| {
                globale(p)
                    .or_else(|| ossa.get(p).map(|o| o.riposo))
                    .unwrap_or(Affine3A::IDENTITY)
            })
            .unwrap_or(Affine3A::IDENTITY);
        if let Ok(mut t) = pose.get_mut(o.e) {
            let (scala, r, p) = (padre.inverse() * g).to_scale_rotation_translation();
            *t = Transform {
                translation: p,
                rotation: r,
                scale: scala,
            };
        }
    }
}

/// Faro, stop e strumenti.
fn luci(
    guida: Res<Guida>,
    amb: Res<Ambiente>,
    parti: Res<Parti>,
    modello: Res<Modello>,
    mut mat: ResMut<Assets<Carrozzeria>>,
    mut gpu: ResMut<AmbienteGpu>,
    mut stato: Local<(f32, f32)>,
    mut indietro: Local<Option<bool>>,
) {
    if !parti.pronta {
        return;
    }
    let v = guida.sim.veicolo();
    let frena = guida.comandi.freno_davanti > 0.05 || guida.comandi.freno_dietro > 0.05;
    let buio = luci_accese(&amb).max(amb.al_coperto);
    let voluto = (if frena { 1.0 } else { 0.0 }, buio);
    if (stato.0 - voluto.0).abs() > 0.01 || (stato.1 - voluto.1).abs() > 0.02 {
        *stato = voluto;
        for h in &parti.stop {
            if let Some(mut m) = mat.get_mut(h) {
                let l = 260.0 * (0.4 + 0.6 * buio) + 5200.0 * voluto.0;
                m.dati.luce = (Vec3::new(1.0, 0.03, 0.02) * l).extend(m.dati.luce.w);
            }
        }
    }
    let retro = v.velocita < -0.3;
    if *indietro != Some(retro) {
        *indietro = Some(retro);
        for h in &parti.retro {
            if let Some(mut m) = mat.get_mut(h) {
                m.dati.luce = (Vec3::ONE * if retro { 4000.0 } else { 0.0 }).extend(m.dati.luce.w);
            }
        }
    }
    // il faro è acceso anche di giorno, ma illumina la strada solo quando è buio
    let posa = guida.sim.posa();
    let q = posa.quaternione();
    let g = Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32)
        * Quat::from_rotation_y(posa.sterzo as f32 * 0.8);
    let o = DVec3::new(
        gpu.origine.x as f64,
        gpu.origine.y as f64,
        gpu.origine.z as f64,
    );
    let p =
        (DVec3::from(posa.posizione) - o).as_vec3() + g * (modello.0.faro() + Vec3::NEG_Z * 0.06);
    let dir = g * Vec3::new(0.0, -0.02, -1.0).normalize();
    let espo = gpu.sh[2].w;
    // 22 000 candele al centro del fascio
    let forza = if v.caduta > 0.0 {
        0.0
    } else {
        30_000.0 * if v.scheda.carreggiata > 0.0 { 1.7 } else { 1.0 } * buio * espo
    };
    gpu.faro_pos = p.extend(forza);
    gpu.faro_dir = dir.extend(gpu.faro_dir.w);
}

/// Tinte scelte nel garage sui materiali del modello.
fn tingi(
    scelte: Res<crate::qualita::Scelte>,
    parti: Res<Parti>,
    mut tingibili: ResMut<sg_ui::Tingibili>,
    modello: Res<Modello>,
    mut mat: ResMut<Assets<Carrozzeria>>,
    mut fatto: Local<Option<(IdVeicolo, Vec<Option<&'static str>>)>>,
) {
    let (true, Some(id)) = (parti.pronta, parti.id) else {
        *fatto = None;
        return;
    };
    let elenco = sg_ui::Tingibili(modello.0.parti());
    tingibili.set_if_neq(elenco);
    let sigla = id.scheda().sigla;
    let volute: Vec<_> = parti
        .vernici
        .iter()
        .map(|v| sg_ui::colori::scelta(&scelte.0, sigla, &v.0))
        .collect();
    let chiavi: Vec<_> = volute.iter().map(|t| t.map(|t| t.chiave)).collect();
    if fatto.as_ref().is_some_and(|f| f.0 == id && f.1 == chiavi) {
        return;
    }
    *fatto = Some((id, chiavi));
    for ((_, h, fabbrica), t) in parti.vernici.iter().zip(volute) {
        let Some(mut m) = mat.get_mut(h) else {
            continue;
        };
        m.dati.colore = match t {
            Some(t) => {
                let [r, g, b] = t.colore;
                Color::srgb_u8(r, g, b)
                    .to_linear()
                    .to_vec3()
                    .extend(fabbrica.w)
            }
            None => *fabbrica,
        };
    }
}

pub struct VeicoloPlugin;

impl Plugin for VeicoloPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Parti>()
            .init_resource::<Modello>()
            .init_resource::<VeicoloPronto>()
            .init_resource::<sg_ui::Tingibili>()
            .add_systems(Update, (carica, trova).chain().before(Muovi))
            .add_systems(
                Update,
                (muovi.after(Muovi), dettaglio.after(muovi), tingi).after(trova),
            )
            .add_systems(PostUpdate, luci.after(SeguiOcchio).after(AggiornaAmbiente));
    }
}
