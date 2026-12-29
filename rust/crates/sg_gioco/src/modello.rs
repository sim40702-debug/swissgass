//! Misure del modello di un veicolo, dal file JSON che sta accanto al `.glb` (lo scrivono gli script di Blender).

use bevy::math::{Quat, Vec3};
use bevy::prelude::Resource;
use serde::Deserialize;
use sg_fisica::IdVeicolo;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Debug)]
pub struct Faro {
    pub centro: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct Fari {
    pub centri: Vec<[f32; 3]>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Scarico {
    pub uscita: [f32; 3],
    pub direzione: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct Volante {
    pub centro: [f32; 3],
    pub asse_verso_pilota: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct OssoRiposo {
    pub inizio: [f32; 3],
    pub rotazione_mondo: [f32; 4],
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct PilotaRiposo {
    pub ossa: HashMap<String, OssoRiposo>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Misure {
    pub occhi: [f32; 3],
    #[serde(default)]
    faro: Option<Faro>,
    #[serde(default)]
    fari: Option<Fari>,
    #[serde(default)]
    pub scarichi: Vec<Scarico>,
    #[serde(default)]
    pub volante: Option<Volante>,
    #[serde(default)]
    pub pilota: PilotaRiposo,
    #[serde(default = "distanze")]
    pub distanze_lod: [f32; 2],
    #[serde(default)]
    pub garage: Garage,
}

/// Cosa si può cambiare nel garage.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Garage {
    /// Parte ("telaio", "carena"…) → materiali del modello che prendono la tinta.
    pub colori: std::collections::BTreeMap<String, Vec<String>>,
}

/// Le parti nell'ordine in cui si mostrano; quelle che non sono qui vengono dopo.
const ORDINE_PARTI: [&str; 11] = [
    "carena",
    "serbatoio",
    "telaio",
    "grafica",
    "sella",
    "cerchi",
    "mozzi",
    "forcella",
    "pinze",
    "gabbia",
    "cinture",
];

/// Il pilota per un veicolo: casco da cross su motard ed enduro, integrale sulle altre moto e in macchina.
pub fn pilota(id: IdVeicolo) -> String {
    let cross = matches!(
        id,
        IdVeicolo::Sm450 | IdVeicolo::Sm690 | IdVeicolo::Enduro450
    );
    let strada = "moto/pilota_strada.glb";
    if !cross && crate::percorsi::risorse().join(strada).is_file() {
        strada.into()
    } else {
        "moto/pilota.glb".into()
    }
}

impl Misure {
    /// Parti che si possono colorare, in ordine.
    pub fn parti(&self) -> Vec<String> {
        let mut v: Vec<String> = self.garage.colori.keys().cloned().collect();
        v.sort_by_key(|p| {
            ORDINE_PARTI
                .iter()
                .position(|o| o == p)
                .unwrap_or(usize::MAX)
        });
        v
    }
    /// Parte a cui appartiene un materiale.
    pub fn parte_di(&self, materiale: &str) -> Option<&str> {
        self.garage
            .colori
            .iter()
            .find(|(_, m)| m.iter().any(|x| x == materiale))
            .map(|(p, _)| p.as_str())
    }
}

fn distanze() -> [f32; 2] {
    [14.0, 50.0]
}

impl Default for Misure {
    fn default() -> Self {
        // SM 450
        Self {
            occhi: [0.0, 1.653, -0.133],
            faro: Some(Faro {
                centro: [0.0, 0.872, -0.635],
            }),
            fari: None,
            scarichi: Vec::new(),
            volante: None,
            pilota: PilotaRiposo::default(),
            distanze_lod: distanze(),
            garage: Garage::default(),
        }
    }
}

impl Misure {
    /// Centro della luce davanti (in mezzo ai due fari, se sono due).
    pub fn faro(&self) -> Vec3 {
        if let Some(f) = &self.fari
            && !f.centri.is_empty()
        {
            return f.centri.iter().map(|c| Vec3::from(*c)).sum::<Vec3>() / f.centri.len() as f32;
        }
        self.faro
            .as_ref()
            .map_or(Vec3::new(0.0, 0.85, -0.7), |f| f.centro.into())
    }
    /// Rotazione del volante attorno al suo asse.
    pub fn giro_volante(&self, angolo: f32) -> Option<(Vec3, Quat)> {
        let v = self.volante.as_ref()?;
        let asse = Vec3::from(v.asse_verso_pilota).normalize_or(Vec3::Y);
        Some((v.centro.into(), Quat::from_axis_angle(asse, angolo)))
    }
}

/// Le misure del veicolo che si sta guidando.
#[derive(Resource, Clone, Debug, Default)]
pub struct Modello(pub Misure);

/// Nome dei file senza estensione, dentro `risorse/`.
pub fn percorso(id: IdVeicolo) -> &'static str {
    match id {
        IdVeicolo::Sm450 => "moto/sm450",
        IdVeicolo::Sm690 => "moto/sm690",
        IdVeicolo::Strada700 => "moto/strada700",
        IdVeicolo::Naked890 => "moto/naked890",
        IdVeicolo::Sport1000 => "moto/sport1000",
        IdVeicolo::Enduro450 => "moto/enduro450",
        IdVeicolo::Scooter125 => "moto/scooter125",
        IdVeicolo::DriftGt => "auto/driftgt",
    }
}

/// Il file del modello, se c'è; altrimenti la SM 450.
pub fn file(id: IdVeicolo) -> &'static str {
    let p = percorso(id);
    if crate::percorsi::risorse()
        .join(format!("{p}.glb"))
        .is_file()
    {
        p
    } else {
        percorso(IdVeicolo::Sm450)
    }
}

pub fn leggi(id: IdVeicolo) -> anyhow::Result<Misure> {
    let f = crate::percorsi::risorse().join(format!("{}.json", file(id)));
    let testo = std::fs::read_to_string(&f).map_err(|e| anyhow::anyhow!("{}: {e}", f.display()))?;
    let mut m: Misure =
        serde_json::from_str(&testo).map_err(|e| anyhow::anyhow!("{}: {e}", f.display()))?;
    if m.garage.colori.is_empty() && file(id) == percorso(IdVeicolo::Sm450) {
        // il suo file non elenca ancora le parti: i nomi dei materiali sono questi
        m.garage.colori = [
            ("telaio", &["vernice_telaio"][..]),
            ("serbatoio", &["vernice_rossa"]),
            ("sella", &["sella"]),
            ("cerchi", &["cerchio"]),
            ("mozzi", &["mozzo", "alluminio_rosso"]),
            ("forcella", &["oro_anodizzato"]),
        ]
        .into_iter()
        .map(|(p, m)| (p.to_string(), m.iter().map(|m| (*m).to_string()).collect()))
        .collect();
    }
    Ok(m)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ogni_veicolo_ha_misure_buone() {
        for id in sg_fisica::ORDINE {
            let m = leggi(id).unwrap_or_else(|e| panic!("{id:?}: {e}"));
            assert!(
                m.occhi[1] > 0.9 && m.occhi[1] < 2.0,
                "{id:?}: occhi {:?}",
                m.occhi
            );
            assert!(
                m.parti().contains(&"telaio".to_string()),
                "{id:?}: niente da colorare"
            );
            assert!(m.faro().z < -0.3, "{id:?}: faro {:?}", m.faro());
            assert!(
                !m.scarichi.is_empty() && m.scarichi[0].uscita[2] > 0.0,
                "{id:?}: scarico davanti"
            );
            for o in ["bacino", "testa", "mano_s", "mano_d", "piede_s", "piede_d"] {
                assert!(m.pilota.ossa.contains_key(o), "{id:?}: manca {o}");
            }
        }
    }
}
