//! Che cosa vuol dire ogni profilo, in numeri. Uno solo dice "quanto"; gli interruttori possono solo togliere.
//!
//! In Ultra portatile c'è tutto quello che c'è in Ultra: cambiano i campioni, i passi e la risoluzione interna.

use bevy::prelude::*;
use sg_dati::impostazioni::{Effetto, Grafica, Profilo};

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Regole {
    pub profilo: Profilo,
    /// Risoluzione interna voluta e la più bassa ammessa (righe).
    pub righe: f32,
    pub righe_minime: f32,
    /// FPS che la risoluzione dinamica cerca di tenere.
    pub fps: f32,
    pub occlusione: f32,
    pub contatto: f32,
    pub riflessi: f32,
    pub stanze: bool,
    pub ombre: bool,
    /// Ombre larghe dei monti e delle case lontane.
    pub ombre_monti: bool,
    /// Ombre nitide delle case vicine.
    pub ombre_case: bool,
    pub ombre_lato: usize,
    pub ombre_lontane: f32,
    pub cascate: usize,
    pub nuvole: bool,
    pub nuvole_passi: u32,
    pub nuvole_riquadri: u32,
    pub bagliore: bool,
    pub foschia: f32,
    pub particelle: bool,
    pub caduta: f32,
    pub segni: bool,
    pub gocce: bool,
    pub sfocatura: bool,
    pub grana: bool,
    pub nitidezza: bool,
    /// Quanti lampioni e insegne sono luci vere, e fin dove (m).
    pub luci: usize,
    pub luci_raggio: f64,
    /// Densità e raggio dell'erba, distanza degli alberi con geometria (rispetto a Ultra portatile = 1).
    pub erba: f32,
    pub alberi: f32,
    /// Fin dove terreno, strade e marciapiedi hanno la forma fine, rispetto a Ultra portatile = 1.
    pub terreno: f32,
    /// Distanza dei dettagli delle case, rispetto a Ultra portatile = 1.
    pub case: f32,
    pub anisotropia: u16,
}

impl Regole {
    pub fn di(g: &Grafica) -> Self {
        let p = g.profilo();
        let a = |e| g.acceso(e);
        let v = |b: f32, m: f32, up: f32, al: f32, u: f32| match p {
            Profilo::Bassa => b,
            Profilo::Media => m,
            Profilo::UltraPortatile => up,
            Profilo::Alta => al,
            Profilo::Ultra => u,
        };
        let se = |e, x: f32| if a(e) { x } else { 0.0 };
        Self {
            profilo: p,
            righe: v(540.0, 620.0, 600.0, 900.0, 1440.0),
            righe_minime: v(480.0, 480.0, 480.0, 720.0, 900.0),
            fps: v(60.0, 60.0, 40.0, 60.0, 60.0),
            occlusione: se(Effetto::Occlusione, v(0.0, 4.0, 5.0, 8.0, 12.0)),
            contatto: se(Effetto::Occlusione, v(0.0, 0.0, 6.0, 10.0, 14.0)),
            riflessi: se(Effetto::Riflessi, v(0.0, 9.0, 11.0, 16.0, 24.0)),
            stanze: a(Effetto::Stanze) && p != Profilo::Bassa,
            ombre: a(Effetto::Ombre),
            ombre_monti: a(Effetto::OmbreMonti),
            ombre_case: a(Effetto::OmbreCase),
            ombre_lato: v(1024.0, 2048.0, 2048.0, 2048.0, 4096.0) as usize,
            ombre_lontane: v(60.0, 90.0, 110.0, 150.0, 220.0),
            cascate: v(2.0, 3.0, 3.0, 3.0, 4.0) as usize,
            nuvole: a(Effetto::Nuvole),
            nuvole_passi: v(24.0, 32.0, 44.0, 64.0, 96.0) as u32,
            nuvole_riquadri: v(1.0, 1.0, 1.0, 2.0, 4.0) as u32,
            bagliore: a(Effetto::Bagliore),
            foschia: se(Effetto::Foschia, v(0.0, 8.0, 10.0, 18.0, 28.0)),
            particelle: a(Effetto::Particelle),
            caduta: v(0.45, 0.8, 1.0, 1.0, 1.0),
            segni: a(Effetto::Segni),
            gocce: a(Effetto::Gocce) && p != Profilo::Bassa,
            sfocatura: a(Effetto::SfocaturaMovimento) && p != Profilo::Bassa,
            grana: a(Effetto::Grana),
            nitidezza: a(Effetto::Nitidezza),
            luci: v(8.0, 14.0, 20.0, 40.0, 64.0) as usize,
            luci_raggio: f64::from(v(45.0, 60.0, 75.0, 110.0, 140.0)),
            erba: se(Effetto::Erba, v(0.35, 0.7, 1.0, 1.4, 2.0)),
            alberi: v(0.5, 0.8, 1.0, 1.6, 2.4),
            terreno: v(0.8, 0.9, 1.0, 1.6, 2.6),
            case: v(0.6, 0.75, 0.85, 1.4, 1.8),
            anisotropia: v(2.0, 4.0, 4.0, 8.0, 16.0) as u16,
        }
    }

    /// Modalità foto a gioco fermo: gli stessi effetti accesi, ma con i campioni di Ultra. Ombre, erba e alberi restano
    /// quelli del profilo: cambiarli vorrebbe dire ricostruire il mondo a ogni sosta.
    pub fn per_foto(self, g: &Grafica) -> Self {
        let u = Self::di(&Grafica {
            profilo: Some(Profilo::Ultra),
            ..g.clone()
        });
        Self {
            occlusione: u.occlusione,
            contatto: u.contatto,
            riflessi: u.riflessi,
            foschia: u.foschia,
            nuvole_passi: u.nuvole_passi,
            nuvole_riquadri: u.nuvole_riquadri,
            stanze: u.stanze,
            ..self
        }
    }

    /// Con una mappa aperta la scena non si vede: resta accesa (se no il motore perde i cambi avvenuti nel frattempo), ma
    /// senza niente che costi.
    pub fn coperta(self) -> Self {
        Self {
            occlusione: 0.0,
            contatto: 0.0,
            riflessi: 0.0,
            foschia: 0.0,
            ombre: false,
            sfocatura: false,
            nuvole_riquadri: 0,
            ..self
        }
    }

    /// Ciò che gli shader leggono in `amb.regole`.
    pub fn per_shader(&self) -> Vec4 {
        Vec4::new(
            self.occlusione,
            self.contatto,
            self.riflessi,
            if self.stanze { 1.0 } else { 0.0 },
        )
    }
}

impl Default for Regole {
    fn default() -> Self {
        Self::di(&Grafica::default())
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ultra_portatile_ha_tutti_gli_effetti_di_ultra() {
        let di = |p| {
            Regole::di(&Grafica {
                profilo: Some(p),
                ..default()
            })
        };
        let (a, b) = (di(Profilo::UltraPortatile), di(Profilo::Ultra));
        for (x, y) in [
            (a.occlusione, b.occlusione),
            (a.contatto, b.contatto),
            (a.riflessi, b.riflessi),
            (a.foschia, b.foschia),
            (a.erba, b.erba),
            (a.caduta, b.caduta),
        ] {
            assert_eq!(x > 0.0, y > 0.0);
        }
        assert_eq!(
            (
                a.stanze,
                a.ombre,
                a.nuvole,
                a.bagliore,
                a.gocce,
                a.sfocatura
            ),
            (
                b.stanze,
                b.ombre,
                b.nuvole,
                b.bagliore,
                b.gocce,
                b.sfocatura
            )
        );
    }

    #[test]
    fn la_foto_non_riaccende_cio_che_e_spento() {
        let mut g = Grafica {
            profilo: Some(Profilo::Bassa),
            ..default()
        };
        g.imposta(Effetto::Riflessi, false);
        let f = Regole::di(&g).per_foto(&g);
        assert_eq!(f.riflessi, 0.0);
        assert!(f.occlusione > 0.0 && f.nuvole_passi > 50);
        assert_eq!(f.ombre_lato, Regole::di(&g).ombre_lato);
    }

    #[test]
    fn spegnere_un_effetto_ne_azzera_il_costo() {
        let mut g = Grafica::default();
        g.imposta(Effetto::Occlusione, false);
        g.imposta(Effetto::Riflessi, false);
        g.imposta(Effetto::Erba, false);
        let r = Regole::di(&g);
        assert_eq!(
            (r.occlusione, r.contatto, r.riflessi, r.erba),
            (0.0, 0.0, 0.0, 0.0)
        );
    }
}
