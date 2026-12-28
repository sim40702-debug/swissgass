//! Colori delle mappe, di giorno e di notte.

use bevy::prelude::Color;

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug)]
pub struct Tavolozza {
    pub notte: bool,
    /// Dove non ci sono dati.
    pub vuoto: Rgb,
    pub terra: Rgb,
    pub bosco: Rgb,
    pub parco: Rgb,
    pub prato: Rgb,
    pub cimitero: Rgb,
    pub sport: Rgb,
    pub acqua: Rgb,
    pub edificio: Rgb,
    pub edificio_bordo: Rgb,
    pub chiesa: Rgb,
    pub ferrovia: Rgb,
    pub funivia: Rgb,
    /// Per classe: stradine, residenziali, terziarie, secondarie, principali, semiautostrade, autostrade.
    pub strade: [Rgb; 7],
    pub bordi: [Rgb; 7],
    pub ponte: Rgb,
    pub testo: Rgb,
    pub luogo: Rgb,
    pub alone: Rgb,
    pub testo_acqua: Rgb,
    pub zona: Rgb,
    /// Residenziale, storico, commerciale, industriale: colore e forza.
    pub quartieri: [(Rgb, f32); 4],
    /// Quanto pesa il rilievo.
    pub rilievo: f32,
}

const fn c(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

const GIORNO: Tavolozza = Tavolozza {
    notte: false,
    vuoto: c(0xc9cdd1),
    terra: c(0xefece4),
    bosco: c(0xbfd6a8),
    parco: c(0xc9e2b0),
    prato: c(0xdfebc9),
    cimitero: c(0xc8d8c0),
    sport: c(0xb9dda2),
    acqua: c(0x9fcbea),
    edificio: c(0xd6cebf),
    edificio_bordo: c(0xb9af9d),
    chiesa: c(0xc7a877),
    ferrovia: c(0x6e737a),
    funivia: c(0xc9405a),
    strade: [
        c(0xffffff),
        c(0xffffff),
        c(0xffffff),
        c(0xffefb4),
        c(0xfbdc82),
        c(0xf9c06c),
        c(0xf39c4a),
    ],
    bordi: [
        c(0xc2bbae),
        c(0xb9b1a4),
        c(0xaba294),
        c(0xb99d55),
        c(0xb98f35),
        c(0xb57a2c),
        c(0xb06a24),
    ],
    ponte: c(0x7d776c),
    testo: c(0x33383f),
    luogo: c(0x161c24),
    alone: c(0xffffff),
    testo_acqua: c(0x2f6b9a),
    zona: c(0x8a5a24),
    quartieri: [
        (c(0xebe19f), 0.2),
        (c(0xecbe78), 0.32),
        (c(0xf09682), 0.26),
        (c(0xaaa0cd), 0.32),
    ],
    rilievo: 0.30,
};

const NOTTE: Tavolozza = Tavolozza {
    notte: true,
    vuoto: c(0x12161b),
    terra: c(0x20272f),
    bosco: c(0x1d3125),
    parco: c(0x274030),
    prato: c(0x25332a),
    cimitero: c(0x26332c),
    sport: c(0x2b4633),
    acqua: c(0x15395a),
    edificio: c(0x343c46),
    edificio_bordo: c(0x47515d),
    chiesa: c(0x5e5440),
    ferrovia: c(0x8b929a),
    funivia: c(0xe0667c),
    strade: [
        c(0x505965),
        c(0x5a6470),
        c(0x67727f),
        c(0x7d7454),
        c(0x9a8444),
        c(0xab8a40),
        c(0xba7a32),
    ],
    bordi: [
        c(0x12161b),
        c(0x12161b),
        c(0x12161b),
        c(0x14110a),
        c(0x14110a),
        c(0x140d06),
        c(0x140d06),
    ],
    ponte: c(0x0a0d10),
    testo: c(0xdfe4eb),
    luogo: c(0xffffff),
    alone: c(0x0a0e12),
    testo_acqua: c(0x86bce4),
    zona: c(0xffd75a),
    quartieri: [
        (c(0xdcd282), 0.07),
        (c(0xe6aa5a), 0.14),
        (c(0xf07864), 0.12),
        (c(0x8c82c8), 0.15),
    ],
    rilievo: 0.42,
};

impl Tavolozza {
    pub fn di(notte: bool) -> &'static Self {
        if notte { &NOTTE } else { &GIORNO }
    }
    pub fn terra_colore(&self) -> Color {
        let [r, g, b] = self.terra;
        Color::srgb_u8(r, g, b)
    }
}
