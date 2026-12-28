//! Il look: come una pellicola diversa per giorno, tramonto, notte, brutto tempo e galleria. Solo numeri; le varianti si
//! sfumano una nell'altra con l'altezza del sole, il meteo e quanto si è al coperto, senza mai uno scatto.

use crate::ambiente::Ambiente;
use crate::finale::Finale;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Guadagni di rosso, verde e blu (bilanciamento del bianco) e, in `w`, luce generale.
    pub bianco: Vec4,
    /// Tinta delle zone scure e, in `w`, quanto si alzano le ombre profonde (0 = niente).
    pub scure: Vec4,
    /// Tinta delle zone chiare e, in `w`, grana.
    pub chiare: Vec4,
    pub contrasto: f32,
    pub saturazione: f32,
}

/// Il giorno è il punto fermo su cui sono regolate luci e materiali: qui non cambia niente.
pub const GIORNO: Look = Look {
    bianco: Vec4::ONE,
    scure: Vec4::new(1.0, 1.0, 1.0, 0.0),
    chiare: Vec4::ONE,
    contrasto: 1.0,
    saturazione: 1.0,
};
/// Le ombre prendono luce solo dal cielo azzurro e l'asfalto diventava blu: si scaldano soprattutto loro.
const TRAMONTO: Look = Look {
    bianco: Vec4::new(1.06, 1.0, 0.9, 1.0),
    scure: Vec4::new(1.10, 1.0, 0.84, 0.10),
    chiare: Vec4::new(1.02, 1.0, 0.96, 1.2),
    contrasto: 0.98,
    saturazione: 0.98,
};
const NOTTE: Look = Look {
    bianco: Vec4::new(0.98, 1.0, 1.02, 1.0),
    scure: Vec4::new(0.96, 1.0, 1.06, 0.25),
    chiare: Vec4::new(1.01, 1.0, 0.98, 1.8),
    contrasto: 0.97,
    saturazione: 0.94,
};
const BRUTTO: Look = Look {
    bianco: Vec4::new(1.0, 1.0, 1.01, 0.95),
    scure: Vec4::new(0.98, 1.0, 1.02, 0.0),
    chiare: Vec4::new(1.0, 1.0, 1.0, 1.3),
    contrasto: 1.0,
    saturazione: 0.84,
};
const GALLERIA: Look = Look {
    bianco: Vec4::new(1.02, 1.0, 0.99, 0.94),
    scure: Vec4::new(0.98, 1.0, 1.02, 0.0),
    chiare: Vec4::new(1.0, 1.0, 1.0, 1.6),
    contrasto: 1.06,
    saturazione: 0.92,
};

/// Da 0 (in `a`) a 1 (in `b`), piano agli estremi; `a` può essere più grande di `b`.
fn morbido(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Look {
    fn verso(self, b: Self, t: f32) -> Self {
        Self {
            bianco: self.bianco.lerp(b.bianco, t),
            scure: self.scure.lerp(b.scure, t),
            chiare: self.chiare.lerp(b.chiare, t),
            contrasto: self.contrasto.lerp(b.contrasto, t),
            saturazione: self.saturazione.lerp(b.saturazione, t),
        }
    }

    /// Il look di questo momento: `el` altezza del sole in gradi, `grigio` e `coperto` 0-1. L'ultimo vince: in galleria
    /// l'ora non conta, e di notte il meteo conta poco.
    pub fn di(el: f32, grigio: f32, coperto: f32) -> Self {
        let notte = morbido(0.0, -8.0, el);
        GIORNO
            .verso(TRAMONTO, morbido(20.0, 5.0, el))
            .verso(NOTTE, notte)
            .verso(BRUTTO, morbido(0.05, 0.75, grigio) * (1.0 - 0.75 * notte))
            .verso(GALLERIA, morbido(0.0, 1.0, coperto))
    }
}

/// Dopo che l'ambiente è avanzato.
pub fn applica(amb: Res<Ambiente>, mut finali: Query<&mut Finale>) {
    let l = Look::di(amb.elevazione(), amb.adesso.grigio, amb.al_coperto);
    for mut f in &mut finali {
        f.bianco = l.bianco;
        f.scure = l.scure;
        f.chiare = l.chiare;
        f.contrasto = l.contrasto;
        f.saturazione = l.saturazione;
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ogni_momento_ha_il_suo() {
        assert_eq!(Look::di(50.0, 0.0, 0.0), GIORNO);
        let sera = Look::di(4.0, 0.0, 0.0);
        assert!(
            sera.scure.x > 1.05 && sera.scure.z < 0.9,
            "la sera le ombre sono calde"
        );
        let notte = Look::di(-20.0, 0.0, 0.0);
        assert!(notte.scure.z > notte.scure.x, "la notte sono fredde");
        assert!(Look::di(50.0, 1.0, 0.0).saturazione < 0.9);
        assert_eq!(Look::di(4.0, 1.0, 1.0), GALLERIA);
    }

    #[test]
    fn mai_uno_scatto() {
        let mut prima = Look::di(60.0, 0.0, 0.0);
        for i in 1..=2400 {
            let l = Look::di(60.0 - i as f32 * 0.05, 0.0, 0.0);
            assert!((l.scure - prima.scure).abs().max_element() < 0.01);
            assert!((l.bianco - prima.bianco).abs().max_element() < 0.01);
            prima = l;
        }
    }
}
