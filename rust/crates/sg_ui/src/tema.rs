//! Un solo aspetto per tutta l'interfaccia: colori, caratteri, misure. Le misure sono in punti di uno schermo da 1080
//! righe; `scala` le adatta allo schermo vero.

use crate::stato::Scelte;
use crate::voci::INGRANDIMENTO;
use bevy::prelude::*;
use bevy::text::{FontFeatureTag, FontFeatures, FontSmoothing};

const fn grigio(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::Srgba(Srgba::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        a,
    ))
}

// I colori trasparenti si mescolano alla scena in luce lineare: sopra la neve serve più copertura di quanto si pensi.

/// Fondo delle schermate intere e dei pannelli sopra la scena.
pub const FONDO: Color = grigio(13, 16, 22, 0.985);
/// Fondo delle scritte sopra la scena.
pub const VELO: Color = grigio(9, 12, 17, 0.93);
/// Superficie di righe e pulsanti, e quando ci si passa sopra.
pub const SUPERFICIE: Color = grigio(255, 255, 255, 0.020);
pub const SUPERFICIE_VIVA: Color = grigio(255, 255, 255, 0.055);
pub const LINEA: Color = grigio(255, 255, 255, 0.045);
pub const NIENTE: Color = grigio(255, 255, 255, 0.0);
pub const TESTO: Color = grigio(245, 247, 250, 1.0);
pub const TESTO_TENUE: Color = grigio(169, 178, 191, 1.0);
pub const TESTO_SPENTO: Color = grigio(245, 247, 250, 0.32);
/// Il rosso del logo: scelta fatta, pulsante principale, zona rossa dei giri. Uno solo per gruppo, se no non dice niente.
pub const ROSSO: Color = grigio(230, 48, 60, 1.0);
pub const ROSSO_VIVO: Color = grigio(246, 74, 85, 1.0);
/// Il giallo del logo: solo avvisi e "mappa impennate".
pub const GIALLO: Color = grigio(255, 206, 84, 1.0);

/// Misure dei caratteri.
pub const PICCOLO: f32 = 15.0;
pub const NORMALE: f32 = 18.0;
pub const GRANDE: f32 = 24.0;
pub const TITOLO: f32 = 38.0;

pub const RAGGIO: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peso {
    Medio,
    Forte,
}

#[derive(Resource, Clone)]
pub struct Caratteri {
    pub medio: Handle<Font>,
    pub forte: Handle<Font>,
}

pub(crate) static INTER_MEDIO: &[u8] = include_bytes!("../caratteri/InterDisplay-Medium.otf");
pub(crate) static INTER_FORTE: &[u8] =
    include_bytes!("../../sg_grafica/caratteri/InterDisplay-Bold.otf");

impl FromWorld for Caratteri {
    fn from_world(w: &mut World) -> Self {
        let mut f = w.resource_mut::<Assets<Font>>();
        Self {
            medio: f.add(Font::from_bytes(INTER_MEDIO.to_vec())),
            forte: f.add(Font::from_bytes(INTER_FORTE.to_vec())),
        }
    }
}

/// Testo, carattere, colore.
pub type Scritta = (Text, TextFont, TextColor);

impl Caratteri {
    /// Carattere e misura. Le cifre sono tutte larghe uguali: i numeri che cambiano non ballano.
    pub fn di(&self, peso: Peso, misura: f32) -> TextFont {
        TextFont {
            font: match peso {
                Peso::Medio => &self.medio,
                Peso::Forte => &self.forte,
            }
            .into(),
            font_size: FontSize::Px(misura),
            font_smoothing: FontSmoothing::AntiAliased,
            font_features: FontFeatures::from([FontFeatureTag::TABULAR_FIGURES]),
            ..default()
        }
    }

    /// Una scritta.
    pub fn testo(&self, t: impl Into<String>, peso: Peso, misura: f32, colore: Color) -> Scritta {
        (Text::new(t), self.di(peso, misura), TextColor(colore))
    }
}

/// Quanti punti veri vale una misura del tema, su uno schermo di `l` x `a` punti. Sugli schermi piccoli le scritte
/// scendono meno dello schermo, se no non si leggerebbero.
pub fn ingrandimento(l: f32, a: f32, scritte: f32) -> f32 {
    let s = (a / 1080.0).min(l / 1720.0);
    let s = if s < 1.0 { s.max(0.05).powf(0.62) } else { s };
    s.clamp(0.6, 4.0) * (1.0 + INGRANDIMENTO * scritte.clamp(0.0, 1.0))
}

/// Misure dello schermo su cui si disegna l'interfaccia, in punti veri.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Tela {
    pub misura: UVec2,
    /// Punti veri per punto del tema.
    pub scala: f32,
}

impl Default for Tela {
    fn default() -> Self {
        Self {
            misura: UVec2::new(1920, 1080),
            scala: 1.0,
        }
    }
}

/// Segue la risoluzione dello schermo (non quella interna della scena).
pub(crate) fn scala(
    camere: Query<(&Camera, Has<IsDefaultUiCamera>)>,
    scelte: Res<Scelte>,
    mut tela: ResMut<Tela>,
    mut ui: ResMut<UiScale>,
) {
    let camera = camere
        .iter()
        .find(|c| c.1)
        .or_else(|| camere.iter().find(|c| c.0.is_active))
        .map(|c| c.0);
    let Some(c) = camera else { return };
    let Some(m) = c.physical_viewport_size().filter(|m| m.x > 0 && m.y > 0) else {
        return;
    };
    let s = ingrandimento(m.x as f32, m.y as f32, scelte.0.schermata.scritte);
    tela.set_if_neq(Tela {
        misura: m,
        scala: s,
    });
    // Bevy moltiplica già per la scala del sistema: qui si toglie, comanda lo schermo vero
    let nuovo = s / c.target_scaling_factor().unwrap_or(1.0).max(0.1);
    if (ui.0 - nuovo).abs() > 1e-4 {
        ui.0 = nuovo;
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn le_scritte_restano_leggibili() {
        assert_eq!(ingrandimento(1920.0, 1080.0, 0.0), 1.0);
        assert_eq!(ingrandimento(3840.0, 2160.0, 0.0), 2.0);
        // a 720 righe il testo piccolo resta di almeno 11 punti
        assert!(ingrandimento(1280.0, 720.0, 0.0) * PICCOLO >= 11.0);
        assert!(ingrandimento(1280.0, 720.0, 0.0) < 0.85);
        assert!(ingrandimento(1920.0, 1080.0, 1.0) > 1.3);
        // finestre strette: niente che esce dai lati
        assert!(ingrandimento(900.0, 1080.0, 0.0) < 0.75);
    }
}
