//! Insegne dei negozi: nomi inventati. Il testo lo disegna `sg_grafica` in una tavola con una riga per insegna.

/// Larghezza diviso altezza di una casella della tavola.
pub const RAPPORTO: f32 = 8.0;
/// Codici per `vetro.wesl`.
pub const TIPO_INSEGNA: u8 = 10;
pub const TIPO_BANDIERA: u8 = 11;
pub const TIPO_LAMPADA: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Simbolo {
    Lettera = 0,
    Croce = 1,
}

/// Carattere con cui è scritta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carattere {
    Bastone,
    Graziato,
}

#[derive(Clone, Copy, Debug)]
pub struct Voce {
    pub testo: &'static str,
    pub carattere: Carattere,
    /// Colore del cassonetto (o delle lettere, se `lettere`), sRGB.
    pub fondo: u32,
    /// Solo lettere staccate sul muro, senza cassonetto.
    pub lettere: bool,
    /// Si accende di notte.
    pub acceso: bool,
    pub tenda: u32,
    pub simbolo: Simbolo,
}

impl Voce {
    /// Parte della casella occupata dal testo.
    pub fn larghezza(&self) -> f32 {
        (self.testo.chars().count() as f32 * 0.072).clamp(0.2, 0.96)
    }
    pub fn fondo_colore(&self) -> [u8; 3] {
        [
            (self.fondo >> 16) as u8,
            (self.fondo >> 8) as u8,
            self.fondo as u8,
        ]
    }
}

const fn v(
    testo: &'static str,
    carattere: Carattere,
    fondo: u32,
    lettere: bool,
    acceso: bool,
    tenda: u32,
) -> Voce {
    Voce {
        testo,
        carattere,
        fondo,
        lettere,
        acceso,
        tenda,
        simbolo: Simbolo::Lettera,
    }
}
const fn croce(testo: &'static str, carattere: Carattere, fondo: u32) -> Voce {
    Voce {
        testo,
        carattere,
        fondo,
        lettere: false,
        acceso: true,
        tenda: 0x4d7358,
        simbolo: Simbolo::Croce,
    }
}

use Carattere::{Bastone as B, Graziato as G};

pub const INSEGNE: [Voce; 60] = [
    v("Panetteria La Spiga", G, 0x6a3c22, false, true, 0xb98a4a),
    croce("Farmacia del Lago", B, 0x1f7a4a),
    v("Bar Centrale", B, 0xa8242c, false, true, 0x9a4a3a),
    v("Gelateria Mirtillo", B, 0x7a4a86, false, true, 0xd8b8c8),
    v("Libreria La Pagina", G, 0x2c4634, true, true, 0x4d7358),
    v("Ottica Belvedere", B, 0x1d3f66, false, true, 0x4a5f7a),
    v("Osteria del Gallo", G, 0x7a2f22, false, false, 0x8a4a3a),
    v("Fiori Camelia", G, 0x3c6b3c, false, true, 0x4d7358),
    v("Macelleria Tagliere", B, 0x8c1f26, false, true, 0xb8b0a0),
    v("Edicola Tabacchi", B, 0x24508c, false, true, 0xc9a24a),
    v("Caffè del Portico", G, 0x4a2c1c, true, true, 0x9a4a3a),
    v("Ferramenta Bullone", B, 0xb8801c, false, false, 0xb8b0a0),
    v("Pizzeria Vesuvietto", B, 0x2c6b38, false, true, 0x9a4a3a),
    v("Parrucchiere Ombretta", B, 0x33363a, true, true, 0x7a8a96),
    v("Pasticceria Meringa", G, 0xb0486a, false, true, 0xd8b8c8),
    v("Calzature Passolento", B, 0x3a3f58, false, true, 0x4a5f7a),
    v("Orologeria Tic Tac", G, 0x20242a, false, true, 0x4a5f7a),
    v("Alimentari Rosetta", B, 0x2f7046, false, true, 0xc9a24a),
    v("Bottega del Formaggio", G, 0xc89428, false, true, 0xc9a24a),
    v("Cartoleria Quadretti", B, 0x2468a0, false, true, 0x4a5f7a),
    v("Ristorante La Lampara", G, 0x1c3a52, false, true, 0xb8b0a0),
    v("Lavanderia Bolla", B, 0x3a94b8, false, true, 0x7a8a96),
    v("Moda Ginevra", G, 0x202020, true, true, 0xb8b0a0),
    v("Gioielleria Aurora", G, 0x3a2a4a, false, true, 0x4a3a5a),
    v("Enoteca Barbera", G, 0x5c1c30, false, true, 0x7a3040),
    v("Fotografia Lampo", B, 0x2a2a2e, false, true, 0x7a8a96),
    v("Grotto Sant'Elmo", G, 0x5a4a30, false, false, 0x8a7a4a),
    v("Agenzia Viaggi Zefiro", B, 0x1c7a94, false, true, 0x4a7a8a),
    v("Merceria Ditale", G, 0x8a5a7a, false, false, 0xb8a0b0),
    v("Casalinghi Tegame", B, 0xa85a20, false, true, 0xc9a24a),
    v("Sport Vetta", B, 0xc83a1c, false, true, 0x9a4a3a),
    v("Cicli Pignone", B, 0x2c6ea8, false, true, 0x4a5f7a),
    v("Erboristeria Salvia", G, 0x587a3a, false, true, 0x4d7358),
    v("Tea Room Azalea", G, 0x9a5a6a, true, true, 0xd8b8c8),
    v("Birreria Al Boccale", G, 0x7a5a1c, false, true, 0x8a4a3a),
    v("Giocattoli Trottola", B, 0xd8a01c, false, true, 0xc9a24a),
    v("Profumeria Iris", G, 0x4a3a7a, true, true, 0xb8a0c8),
    v("Antichità Il Baule", G, 0x4a3a2a, false, false, 0x7a6a4a),
    v("Sartoria Filo e Ago", G, 0x3a3a44, false, false, 0x7a8a96),
    v("Kebab Bosforo", B, 0xb83020, false, true, 0x9a4a3a),
    v("Elettrodomestici Volta", B, 0x24406a, false, true, 0x4a5f7a),
    v("Pescheria del Molo", B, 0x1c6a8a, false, true, 0x4a7a8a),
    v(
        "Frutta e Verdura Nespola",
        B,
        0x4a8a2c,
        false,
        true,
        0x4d7358,
    ),
    v("Caffetteria Moka", B, 0x5a3420, true, true, 0xb98a4a),
    croce("Farmacia Sant'Antonio", G, 0x1c6a3c),
    v("Trattoria Pergola", G, 0x3a5a2c, false, true, 0x4d7358),
    v("Tappeti Samarcanda", G, 0x7a2438, false, false, 0x7a3040),
    v("Assicurazioni Ancora", B, 0x2a4a7a, true, true, 0x7a8a96),
    v("Immobiliare Collina", B, 0x4a6a5a, true, true, 0x7a8a96),
    v("Telefonia Pronto", B, 0x6a2a8a, false, true, 0xb8a0c8),
    v("Musica Diapason", G, 0x2a2a2a, false, true, 0x7a8a96),
    v("Cioccolato Gianduia", G, 0x4a2414, false, true, 0xb98a4a),
    v("Arredamenti Noce", B, 0x5a4a3a, true, true, 0xb8b0a0),
    v("Hotel Mimosa", G, 0xc8982c, true, true, 0xc9a24a),
    v("Pastificio Raviola", G, 0xb87a24, false, true, 0xc9a24a),
    v("Tipografia Refuso", G, 0x30343a, false, false, 0x7a8a96),
    v("Bar Sport", B, 0x1c5a9a, false, true, 0x4a5f7a),
    v("Salumeria Lucmagno", B, 0x8a3428, false, true, 0x9a4a3a),
    v("Colori Tavolozza", B, 0xd85a2c, false, true, 0xc9a24a),
    v(
        "Studio Dentistico Perla",
        B,
        0x3a7a8a,
        true,
        false,
        0x7a8a96,
    ),
];

/// Che cosa vende ogni insegna, nello stesso ordine: 0 abbigliamento, 1 libri, 2 vini, 3 salumi e formaggi, 4 pane e
/// dolci, 5 fiori, 6 farmacia, 7 ottica e gioielli, 8 ferramenta e casalinghi, 9 bar e ristoranti, 10 frutta,
/// 11 uffici, 12 scarpe, 13 apparecchi, 14 lavanderia, 15 arredo. I numeri sono quelli di `negozi.wesl`.
#[rustfmt::skip]
pub const MERCE: [u8; INSEGNE.len()] = [
    4, 6, 9, 4, 1, 7, 9, 5, 3, 1, 9, 8, 9, 6, 4, 12, 7, 3, 3, 1, 9, 14, 0, 7, 2, 13, 9, 11, 0, 8, 12, 8, 6, 9, 9, 8, 6, 15, 0, 9, 13, 3, 10, 9, 6, 9, 15, 11, 11, 13, 1, 4, 15, 15, 4, 1, 9, 3, 8, 11,
];

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn nomi_diversi() {
        let mut n: Vec<_> = INSEGNE.iter().map(|v| v.testo).collect();
        n.sort_unstable();
        n.dedup();
        assert_eq!(n.len(), INSEGNE.len());
    }
}
