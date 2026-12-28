//! Il pilota staccato dalla moto: vola avanti, rimbalza, striscia e si ferma sdraiato.

use crate::matematica::{atan2, cos, hypot, resto, segno, sin};
use crate::moto::G;
use crate::posa::Posa;
use crate::suolo::Suolo;
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volo {
    /// Bacino del pilota nel mondo.
    pub posizione: [f64; 3],
    /// Rotazioni x, y, z nell'ordine XYZ.
    pub rotazione: [f64; 3],
    pub velocita: [f64; 3],
    pub giro_x: f64,
    pub giro_z: f64,
    pub fermo: bool,
}

impl Volo {
    /// Il pilota lascia la moto da dov'è seduto. `caso` = tre numeri da 0 a 1.
    pub(crate) fn stacca(
        posa: &Posa,
        posto: [f64; 3],
        angolo: f64,
        velocita_urto: f64,
        caso: [f64; 3],
    ) -> Self {
        // matrice del telaio (rotazioni nell'ordine YXZ)
        let [rx, ry, rz] = posa.rotazione;
        let (a, b, c, d, e, f) = (cos(rx), sin(rx), cos(ry), sin(ry), cos(rz), sin(rz));
        let m = [
            [c * e + d * f * b, d * e * b - c * f, a * d],
            [a * f, a * e, -b],
            [c * f * b - d * e, d * f + c * e * b, a * c],
        ];
        let porta = |i: usize| {
            posa.posizione[i] + m[i][0] * posto[0] + m[i][1] * posto[1] + m[i][2] * posto[2]
        };
        // le stesse rotazioni nell'ordine XYZ, quello con cui poi gira il pilota
        let y = libm::asin(m[0][2].clamp(-1.0, 1.0));
        let (x, z) = if m[0][2].abs() < 0.999_999_9 {
            (atan2(-m[1][2], m[2][2]), atan2(-m[0][1], m[0][0]))
        } else {
            (atan2(m[2][1], m[1][1]), 0.0)
        };
        let spinta = velocita_urto.abs() * 0.85;
        Self {
            posizione: [porta(0), porta(1), porta(2)],
            rotazione: [x, y, z],
            velocita: [
                -sin(angolo) * spinta + (caso[0] - 0.5) * 2.0,
                1.5 + (spinta * 0.12).min(6.0),
                -cos(angolo) * spinta + (caso[1] - 0.5) * 2.0,
            ],
            giro_x: -(3.0 + spinta * 0.25), // capriola in avanti
            giro_z: (caso[2] - 0.5) * 4.0,
            fermo: false,
        }
    }

    /// `y_moto` serve a scegliere il suolo giusto dove ce n'è più di uno.
    pub(crate) fn aggiorna(&mut self, dt: f64, y_moto: f64, suolo: &(impl Suolo + ?Sized)) {
        if self.fermo {
            return;
        }
        self.velocita[1] -= G * dt;
        for (p, v) in self.posizione.iter_mut().zip(self.velocita) {
            *p += v * dt;
        }
        self.rotazione[0] += self.giro_x * dt;
        self.rotazione[2] += self.giro_z * dt;
        let terra = suolo
            .quota_suolo(self.posizione[0], self.posizione[2], y_moto)
            .y
            + 0.2;
        if self.posizione[1] >= terra {
            return;
        }
        // tocca terra: rimbalza poco e striscia
        self.posizione[1] = terra;
        let vy = self.velocita[1];
        self.velocita[1] = if vy.abs() > 2.0 { -vy * 0.25 } else { 0.0 };
        let orizzontale = hypot(self.velocita[0], self.velocita[2]);
        let dopo = (orizzontale - 7.0 * dt).max(0.0);
        if segno(orizzontale) > 0.0 {
            self.velocita[0] = self.velocita[0] * dopo / orizzontale;
            self.velocita[2] = self.velocita[2] * dopo / orizzontale;
        }
        let attrito = resto(0.1, dt);
        self.giro_x *= attrito;
        self.giro_z *= attrito;
        if dopo < 0.3 && self.velocita[1] == 0.0 {
            // fermo: sdraiato a pancia in giù
            self.fermo = true;
            self.rotazione = [-FRAC_PI_2, self.rotazione[1], 0.0];
            self.posizione[1] = terra - 0.05;
        }
    }
}
