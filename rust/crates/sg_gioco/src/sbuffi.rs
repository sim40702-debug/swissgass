//! Ciò che le ruote e lo scarico sollevano: fumo, polvere, spruzzi, neve, scintille, fiammate e segni di gomma.
//! Le regole di quando e quanto sono quelle di `particelle.js`; l'aspetto è nuovo.

use crate::guida::{Guida, Muovi, SuoloVivo};
use bevy::math::DVec3;
use bevy::prelude::*;
use sg_dati::formato::Superficie;
use sg_fisica::{Evento, Suolo};
use sg_grafica::ambiente::Ambiente;
use sg_grafica::effetti::{Genere, Particella, Particelle, Segni};

/// Fiammata allo scarico in corso: la accende il suono, così occhio e orecchio vanno insieme.
#[derive(Resource, Default)]
pub struct Fiammata(pub bool);

#[derive(Default)]
struct Resti {
    fumo: f32,
    polvere: f32,
    spruzzo: f32,
    davanti: f32,
    fiamma: f32,
    striscia: f32,
    seme: u32,
}

impl Resti {
    fn caso(&mut self) -> f32 {
        self.seme = self
            .seme
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seme >> 8) as f32 / 16_777_216.0
    }
    /// Tra -1 e 1.
    fn attorno(&mut self) -> f32 {
        self.caso() * 2.0 - 1.0
    }
    fn vario(&mut self, k: f32) -> Vec3 {
        Vec3::new(self.attorno(), self.attorno(), self.attorno()) * k
    }
}

/// Colore di ciò che si alza dal suolo.
fn polvere_di(s: Superficie) -> Vec3 {
    match s {
        Superficie::Prato => Vec3::new(0.20, 0.17, 0.11),
        Superficie::Ghiaia | Superficie::Massicciata | Superficie::Ciottoli => {
            Vec3::new(0.42, 0.40, 0.36)
        }
        _ => Vec3::new(0.34, 0.30, 0.24),
    }
}

fn solleva(
    tempo: Res<Time>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    amb: Res<Ambiente>,
    fiammata: Res<Fiammata>,
    modello: Res<crate::modello::Modello>,
    mut p: ResMut<Particelle>,
    mut segni: ResMut<Segni>,
    mut r: Local<Resti>,
) {
    if !guida.attiva {
        return;
    }
    let dt = tempo.delta_secs().min(0.05);
    let v = guida.sim.veicolo();
    let posa = guida.sim.posa();
    let q = posa.quaternione();
    let giro = Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32);
    let qui = DVec3::from(posa.posizione);
    let vel = v.velocita.abs() as f32;
    let auto = v.scheda.carreggiata > 0.0;
    let ang = if auto {
        v.angolo
    } else {
        v.angolo + v.derapata
    };
    let avanti = Vec3::new(-(ang.sin() as f32), 0.0, -(ang.cos() as f32));
    let corsa = {
        let a = if auto { v.direzione } else { v.angolo };
        Vec3::new(-(a.sin() as f32), 0.0, -(a.cos() as f32)) * v.velocita as f32
    };
    let mezzo = v.scheda.passo as f32 / 2.0;
    let dietro = qui - (avanti * mezzo).as_dvec3();
    let davanti = qui + (avanti * mezzo).as_dvec3();
    let normale = |x: f64, y: f64, z: f64| {
        let h = |x: f64, z: f64| suolo.suolo.quota_suolo(x, z, y).y;
        Vec3::new(
            (h(x - 0.25, z) - h(x + 0.25, z)) as f32,
            0.5,
            (h(x, z - 0.25) - h(x, z + 0.25)) as f32,
        )
        .normalize()
    };

    for e in guida.sim.eventi() {
        match e {
            Evento::Segno(s) => {
                let [x, y, z] = s.posizione;
                let suola = suolo.suolo.quota_suolo(x, z, y).y;
                let forza = (0.55 + vel * 0.012).min(0.95);
                segni.aggiungi(
                    DVec3::new(x, suola, z),
                    s.angolo as f32,
                    normale(x, y, z),
                    forza,
                );
            }
            Evento::Atterrato { molla } => {
                for _ in 0..(6.0 + *molla as f32 * 120.0).min(18.0) as u32 {
                    let velocita = corsa * 0.35 + r.vario(1.4) + Vec3::Y * 0.5;
                    let posto =
                        if r.caso() < 0.5 { dietro } else { davanti } + r.vario(0.15).as_dvec3();
                    p.nasci(Particella {
                        genere: Genere::Sbuffo,
                        posto,
                        velocita,
                        raggio: [0.10, 0.75],
                        vita: 0.9 + r.caso() * 0.6,
                        colore: polvere_di(v.superficie),
                        alfa: 0.35,
                        peso: 0.0,
                        freno: 2.4,
                        luce: 0.0,
                    });
                }
            }
            Evento::Ripartito => p.svuota(),
            Evento::Caduta { .. } | Evento::Staccato => {}
        }
    }

    let a_terra = !v.in_aria && v.caduta <= 0.0;
    let neve = if amb.quota >= amb.quota_neve_caduta - 40.0 {
        amb.neve_a_terra
    } else {
        0.0
    };
    let bagnato = amb.bagnato * (1.0 - neve);
    // fumo: la gomma che striscia si scalda; sul bagnato quasi niente
    if a_terra && v.sgomma() && neve < 0.3 {
        r.fumo += dt * (24.0 + vel.min(45.0)) * (1.0 - bagnato * 0.85);
        while r.fumo >= 1.0 {
            r.fumo -= 1.0;
            let lato = if auto {
                let s = if r.caso() < 0.5 { -1.0 } else { 1.0 };
                Vec3::new(-avanti.z, 0.0, avanti.x) * (v.scheda.carreggiata as f32 / 2.0) * s
            } else {
                Vec3::ZERO
            };
            let posto = dietro + (lato + Vec3::Y * 0.10 + r.vario(0.10)).as_dvec3();
            p.nasci(Particella {
                genere: Genere::Sbuffo,
                posto,
                velocita: corsa * 0.32 + r.vario(0.7) + Vec3::Y * 0.4,
                raggio: [0.16, 1.5 + r.caso()],
                vita: 1.7 + r.caso() * 1.2,
                colore: Vec3::splat(0.78),
                alfa: 0.42,
                peso: -0.03,
                freno: 1.8,
                luce: 0.0,
            });
        }
    }
    // polvere fuori strada, zolle con il gas aperto, neve sollevata
    let morbido = matches!(
        v.superficie,
        Superficie::Prato | Superficie::Ghiaia | Superficie::Massicciata
    );
    if a_terra && (morbido || !v.su_strada || neve > 0.3) && vel > 3.0 {
        r.polvere += dt * (vel * 1.8).min(70.0) * (1.0 - bagnato * 0.8);
        while r.polvere >= 1.0 {
            r.polvere -= 1.0;
            let bianca = neve > 0.3;
            let zolla = r.caso() < 0.35 && (v.gas > 0.5 || bagnato > 0.4);
            let colore = if bianca {
                Vec3::splat(0.86)
            } else {
                polvere_di(v.superficie) * (1.0 - 0.4 * bagnato)
            };
            let velocita = corsa * if zolla { -0.12 } else { 0.25 }
                + r.vario(1.0)
                + Vec3::Y * if zolla { 2.6 } else { 0.6 };
            let posto = dietro + (r.vario(0.12) + Vec3::Y * 0.08).as_dvec3();
            p.nasci(if zolla {
                Particella {
                    genere: Genere::Scheggia,
                    posto,
                    velocita,
                    raggio: [0.012 + r.caso() * 0.02, 0.02],
                    vita: 0.8,
                    colore,
                    alfa: 1.0,
                    peso: 1.0,
                    freno: 0.3,
                    luce: 0.0,
                }
            } else {
                Particella {
                    genere: Genere::Sbuffo,
                    posto,
                    velocita,
                    raggio: [0.12, 0.9 + r.caso() * 0.8],
                    vita: 1.5 + r.caso() * 1.2,
                    colore,
                    alfa: if bianca { 0.5 } else { 0.34 },
                    peso: if bianca { 0.03 } else { 0.0 },
                    freno: 2.0,
                    luce: 0.0,
                }
            });
        }
    }
    // spruzzi: la ruota dietro alza una coda, quella davanti due baffi
    if a_terra && bagnato > 0.25 && vel > 6.0 && neve < 0.3 {
        let forza = (vel - 5.0) * bagnato;
        r.spruzzo += dt * forza * 1.7;
        while r.spruzzo >= 1.0 {
            r.spruzzo -= 1.0;
            let su = (vel * 0.10).min(3.4);
            let velocita = corsa * (0.55 + r.caso() * 0.25)
                + Vec3::Y * su * (0.4 + r.caso() * 0.7)
                + r.vario(0.7);
            p.nasci(Particella {
                genere: Genere::Spruzzo,
                posto: dietro + (r.vario(0.07) + Vec3::Y * 0.12).as_dvec3(),
                velocita,
                raggio: [0.07, 0.42 + vel * 0.008],
                vita: 0.45 + r.caso() * 0.35,
                colore: Vec3::splat(0.75),
                alfa: 0.5,
                peso: 0.6,
                freno: 2.2,
                luce: 0.0,
            });
        }
        r.davanti += dt * forza * 0.7;
        while r.davanti >= 1.0 {
            r.davanti -= 1.0;
            let s = if r.caso() < 0.5 { -1.0 } else { 1.0 };
            let lato = Vec3::new(-avanti.z, 0.0, avanti.x) * s;
            p.nasci(Particella {
                genere: Genere::Spruzzo,
                posto: davanti + (lato * 0.06 + Vec3::Y * 0.05).as_dvec3(),
                velocita: corsa * 0.7
                    + lato * (0.8 + vel * 0.03)
                    + Vec3::Y * (0.4 + r.caso() * 0.7),
                raggio: [0.04, 0.22],
                vita: 0.35,
                colore: Vec3::splat(0.75),
                alfa: 0.4,
                peso: 0.8,
                freno: 2.0,
                luce: 0.0,
            });
        }
    }
    // a terra dopo la caduta: la carena striscia e fa scintille
    if v.caduta > 0.0 && vel > 3.0 && v.su_strada && neve < 0.3 {
        r.striscia += dt * vel * 7.0 * (1.0 - bagnato * 0.6);
        while r.striscia >= 1.0 {
            r.striscia -= 1.0;
            p.nasci(Particella {
                genere: Genere::Scintilla,
                posto: qui + (r.vario(0.3) * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * 0.05).as_dvec3(),
                velocita: corsa * (0.5 + r.caso() * 0.6) + r.vario(1.8) + Vec3::Y * r.caso() * 2.4,
                raggio: [0.0045, 0.003],
                vita: 0.25 + r.caso() * 0.5,
                colore: Vec3::ONE,
                alfa: 1.0,
                peso: 1.0,
                freno: 0.8,
                luce: 60_000.0,
            });
        }
    }
    // fiammata allo scarico
    if fiammata.0 {
        r.fiamma += dt * 90.0;
        while r.fiamma >= 1.0 {
            r.fiamma -= 1.0;
            let scarichi = &modello.0.scarichi;
            let Some(s) = scarichi.get((r.caso() * scarichi.len() as f32) as usize) else {
                continue;
            };
            let bocca = giro * Vec3::from(s.uscita);
            let dir = giro * Vec3::from(s.direzione);
            p.nasci(Particella {
                genere: Genere::Fiamma,
                posto: qui + (bocca + dir * 0.05).as_dvec3(),
                velocita: corsa + dir * (3.0 + r.caso() * 2.0) + r.vario(0.3),
                raggio: [0.035, 0.085],
                vita: 0.05 + r.caso() * 0.04,
                colore: Vec3::ONE,
                alfa: 0.9,
                peso: 0.0,
                freno: 6.0,
                luce: 9000.0,
            });
        }
    }
}

pub struct SbuffiPlugin;

impl Plugin for SbuffiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fiammata>()
            .add_systems(Update, solleva.after(Muovi));
    }
}
