//! Identità dei paesi: ogni città e paese ha i suoi colori di muri, tetti e persiane, il suo misto di case e i suoi
//! balconi. Tabella e regole sono quelle della 0.18.0 (`luoghi.js`): dei paesi noti si sanno le caratteristiche vere,
//! gli altri nascono dal loro nome.

use sg_dati::formato::Localita;

/// Famiglia di colori.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colori {
    Ocra,
    Pastello,
    Pietra,
    Mediterraneo,
    Alpino,
    Moderno,
}

impl Colori {
    const TUTTI: [Colori; 6] = [
        Colori::Ocra,
        Colori::Pastello,
        Colori::Pietra,
        Colori::Mediterraneo,
        Colori::Alpino,
        Colori::Moderno,
    ];
    pub fn muri(self) -> &'static [u32] {
        match self {
            Colori::Ocra => &[
                0xe9d3a4, 0xdcb98a, 0xe8c9a0, 0xf0e2bc, 0xd9a878, 0xefd9ac, 0xe6bf8e,
            ],
            Colori::Pastello => &[
                0xf2cfc2, 0xf6e4a6, 0xcfe0d2, 0xf3e6d6, 0xe9b8b0, 0xd6e2ec, 0xf0d9b5,
            ],
            Colori::Pietra => &[0xcfcbc2, 0xb9b4a8, 0xdcd6c8, 0xa9a396, 0xe6e0d2, 0xc4bcae],
            Colori::Mediterraneo => &[
                0xf4ead2, 0xe8b99a, 0xf1d28a, 0xd9916e, 0xf0e0c0, 0xefc9a0, 0xdca98a,
            ],
            Colori::Alpino => &[0xf1ead8, 0xe5dcc4, 0xd9cfb5, 0xefe3c6, 0xcfc4a8, 0xe2d6b8],
            Colori::Moderno => &[0xf0f0ec, 0xdcdcd8, 0xc8cbcc, 0xe8e4dc, 0xb7bcbe, 0xf3f1ea],
        }
    }
    pub fn tetti(self) -> &'static [u32] {
        match self {
            Colori::Ocra => &[0xa04a30, 0x93442c, 0xb55a3a, 0x8a3f2a],
            Colori::Pastello => &[0xb35a3c, 0xa24b32, 0xc0663f, 0x9a4a35],
            Colori::Pietra => &[0x7b6a62, 0x6e5f58, 0x8e4c36, 0x5f5651],
            Colori::Mediterraneo => &[0xb85a38, 0xc4683f, 0xa84e32, 0xcf7448],
            Colori::Alpino => &[0x6f4a3a, 0x7a5444, 0x5f4a42, 0x84583f],
            Colori::Moderno => &[0x6a6d70, 0x5e6165, 0x7a5a48, 0x808487],
        }
    }
}

/// Paesi noti: nome, colori, pesi (persiane, finestre semplici, moderno, storico, pietra), balconi, portici.
#[rustfmt::skip]
const NOTI: &[(&str, Colori, [f32; 5], f32, bool)] = &[
    ("locarno", Colori::Ocra, [0.38, 0.18, 0.14, 0.26, 0.04], 0.5, true),
    ("muralto", Colori::Pastello, [0.3, 0.2, 0.2, 0.26, 0.04], 0.6, false),
    ("ascona", Colori::Mediterraneo, [0.4, 0.12, 0.1, 0.34, 0.04], 0.55, true),
    ("minusio", Colori::Pastello, [0.3, 0.3, 0.26, 0.08, 0.06], 0.7, false),
    ("tenero", Colori::Moderno, [0.12, 0.38, 0.38, 0.04, 0.08], 0.5, false),
    ("tenero-contra", Colori::Moderno, [0.12, 0.38, 0.38, 0.04, 0.08], 0.5, false),
    ("gordola", Colori::Ocra, [0.3, 0.34, 0.22, 0.06, 0.08], 0.45, false),
    ("losone", Colori::Alpino, [0.36, 0.32, 0.16, 0.06, 0.1], 0.4, false),
    ("ponte brolla", Colori::Pietra, [0.08, 0.06, 0.02, 0.1, 0.74], 0.1, false),
    ("tegna", Colori::Pietra, [0.14, 0.1, 0.04, 0.1, 0.62], 0.15, false),
    ("mendrisio", Colori::Ocra, [0.3, 0.16, 0.12, 0.38, 0.04], 0.5, true),
    ("chiasso", Colori::Moderno, [0.1, 0.3, 0.42, 0.14, 0.04], 0.75, false),
    ("giubiasco", Colori::Pietra, [0.18, 0.3, 0.3, 0.14, 0.08], 0.55, false),
    ("biasca", Colori::Pietra, [0.12, 0.14, 0.08, 0.1, 0.56], 0.25, false),
    ("airolo", Colori::Alpino, [0.1, 0.1, 0.04, 0.06, 0.7], 0.25, false),
    ("faido", Colori::Alpino, [0.14, 0.12, 0.04, 0.06, 0.64], 0.3, false),
    ("morcote", Colori::Mediterraneo, [0.4, 0.1, 0.06, 0.36, 0.08], 0.5, false),
    ("gandria", Colori::Mediterraneo, [0.36, 0.06, 0.02, 0.3, 0.26], 0.4, false),
    ("paradiso", Colori::Mediterraneo, [0.12, 0.2, 0.44, 0.2, 0.04], 0.8, false),
    ("orselina", Colori::Mediterraneo, [0.3, 0.28, 0.24, 0.1, 0.08], 0.65, false),
    ("brione sopra minusio", Colori::Pietra, [0.2, 0.2, 0.08, 0.06, 0.46], 0.35, false),
    ("cugnasco", Colori::Ocra, [0.3, 0.4, 0.2, 0.04, 0.06], 0.4, false),
    ("magadino", Colori::Pastello, [0.4, 0.3, 0.1, 0.14, 0.06], 0.4, false),
    ("vira", Colori::Pastello, [0.34, 0.2, 0.1, 0.1, 0.26], 0.4, false),
    ("intragna", Colori::Pietra, [0.1, 0.06, 0.02, 0.1, 0.72], 0.2, false),
    ("cavigliano", Colori::Pietra, [0.14, 0.1, 0.02, 0.06, 0.68], 0.2, false),
    ("verscio", Colori::Pietra, [0.2, 0.14, 0.04, 0.06, 0.56], 0.3, false),
    ("gambarogno", Colori::Pastello, [0.3, 0.2, 0.1, 0.1, 0.3], 0.4, false),
    ("vogorno", Colori::Pietra, [0.12, 0.08, 0.02, 0.08, 0.7], 0.15, false),
    ("corippo", Colori::Pietra, [0.02, 0.02, 0.0, 0.06, 0.9], 0.05, false),
    ("mergoscia", Colori::Pietra, [0.1, 0.06, 0.02, 0.08, 0.74], 0.15, false),
    ("lavertezzo", Colori::Pietra, [0.1, 0.08, 0.02, 0.06, 0.74], 0.15, false),
    ("brione (verzasca)", Colori::Pietra, [0.1, 0.06, 0.02, 0.08, 0.74], 0.1, false),
    ("brione verzasca", Colori::Pietra, [0.1, 0.06, 0.02, 0.08, 0.74], 0.1, false),
    ("gerra (verzasca)", Colori::Pietra, [0.06, 0.04, 0.0, 0.06, 0.84], 0.08, false),
    ("gerra verzasca", Colori::Pietra, [0.06, 0.04, 0.0, 0.06, 0.84], 0.08, false),
    ("frasco", Colori::Pietra, [0.06, 0.04, 0.0, 0.06, 0.84], 0.08, false),
    ("sonogno", Colori::Pietra, [0.04, 0.02, 0.0, 0.06, 0.88], 0.06, false),
    ("avegno", Colori::Pietra, [0.2, 0.16, 0.06, 0.06, 0.52], 0.25, false),
    ("gordevio", Colori::Pietra, [0.2, 0.16, 0.06, 0.06, 0.52], 0.25, false),
    ("aurigeno", Colori::Pietra, [0.12, 0.08, 0.02, 0.08, 0.7], 0.15, false),
    ("maggia", Colori::Pietra, [0.22, 0.18, 0.08, 0.08, 0.44], 0.25, false),
    ("moghegno", Colori::Pietra, [0.12, 0.08, 0.02, 0.08, 0.7], 0.15, false),
    ("bellinzona", Colori::Pietra, [0.2, 0.2, 0.2, 0.3, 0.1], 0.5, false),
    ("lugano", Colori::Mediterraneo, [0.2, 0.18, 0.3, 0.28, 0.04], 0.7, true),
];

/// Il carattere di un paese.
#[derive(Clone, Debug)]
pub struct Paese {
    pub nome: String,
    pub colori: Colori,
    /// Persiane, finestre semplici, moderno, storico, pietra.
    pub pesi: [f32; 5],
    pub balconi: f32,
    pub portici: bool,
    pub persiane: [u32; 2],
    /// Giro dei toni del paese (parte di cerchio).
    pub sfumatura: f32,
}

fn impronta(t: &str) -> u32 {
    // la versione JavaScript lavora sulle unità UTF-16
    t.encode_utf16().fold(2_166_136_261, |h: u32, c| {
        (h ^ c as u32).wrapping_mul(16_777_619)
    })
}

fn profilo(nome: &str) -> Paese {
    let chiave = nome.to_lowercase();
    let h = impronta(&chiave);
    let mut s = h;
    let mut caso = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s as f32 / 4_294_967_296.0
    };
    let (colori, pesi, balconi, portici) = match NOTI.iter().find(|n| n.0 == chiave) {
        Some(n) => (n.1, n.2, n.3, n.4),
        None => {
            let c = Colori::TUTTI[h as usize % 6];
            let casuali = [
                caso() + 0.2,
                caso() + 0.2,
                caso() * 0.6,
                caso() * 0.5,
                caso() * 0.3,
            ];
            let p = match c {
                Colori::Pietra => [0.12, 0.08, 0.04, 0.12, 0.64],
                Colori::Moderno => [0.12, 0.4, 0.38, 0.04, 0.06],
                _ => casuali,
            };
            let somma: f32 = p.iter().sum();
            let b = 0.2 + caso() * 0.5;
            // nella 0.18.0 da qui venivano anche palme e alberi
            if c != Colori::Mediterraneo {
                caso();
            }
            caso();
            (c, p.map(|v| v / somma), b, false)
        }
    };
    const PERSIANE: [u32; 6] = [0x4f7a55, 0x6b4a32, 0x7a8a6a, 0x4a5f7a, 0x8a4a3a, 0x5a6a52];
    Paese {
        nome: nome.into(),
        colori,
        pesi,
        balconi,
        portici,
        persiane: [PERSIANE[h as usize % 6], PERSIANE[(h >> 3) as usize % 6]],
        sfumatura: (caso() - 0.5) * 0.04,
    }
}

/// Tutti i paesi di una regione.
#[derive(Clone, Debug)]
pub struct Paesi {
    lista: Vec<(f64, f64, f64, Paese)>,
    campagna: Paese,
}

impl Paesi {
    pub fn nuovi(localita: &[Localita]) -> Self {
        let lista = localita
            .iter()
            .filter_map(|l| {
                let raggio = match l.tipo.as_str() {
                    "city" => 2200.0,
                    "town" => 1700.0,
                    "village" => 1100.0,
                    _ => return None,
                };
                Some((l.x, l.z, raggio, profilo(&l.nome)))
            })
            .collect();
        let campagna = Paese {
            colori: Colori::Alpino,
            pesi: [0.3, 0.3, 0.1, 0.04, 0.26],
            balconi: 0.3,
            ..profilo("campagna")
        };
        Self { lista, campagna }
    }

    /// Il paese che comanda nel punto: il più vicino in rapporto alla sua grandezza.
    pub fn qui(&self, x: f64, z: f64) -> &Paese {
        self.lista
            .iter()
            .map(|(a, b, r, p)| ((a - x).hypot(b - z) / r, p))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|v| v.0 < 1.6)
            .map_or(&self.campagna, |v| v.1)
    }
}

/// Colore (lineare) da un esadecimale con uno spostamento di tono (parte di cerchio), saturazione e luminosità.
pub fn varia(esadecimale: u32, tono: f32, satura: f32, luce: f32) -> [f32; 3] {
    let c = [16, 8, 0].map(|s| ((esadecimale >> s) & 0xff) as f32 / 255.0);
    let (alto, basso) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = alto - basso;
    let l = (alto + basso) / 2.0;
    let s = if d < 1e-5 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-3)
    };
    let h = if d < 1e-5 {
        0.0
    } else if alto == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if alto == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    } / 6.0;
    let (h, s, l) = (
        (h + tono).rem_euclid(1.0),
        (s + satura).clamp(0.0, 1.0),
        (l + luce).clamp(0.0, 1.0),
    );
    let q = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let m = l - q / 2.0;
    let k = |n: f32| {
        let v = (h * 6.0 + n).rem_euclid(6.0);
        m + q * (2.0 - (v - 3.0).abs()).clamp(0.0, 1.0).max(0.0)
    };
    // rosso al centro di v = 3: si gira di mezzo cerchio
    let rgb = [k(3.0), k(1.0), k(5.0)];
    rgb.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::forma::lineare;

    #[test]
    fn varia_senza_spostare_non_cambia_colore() {
        for c in [
            0xe9d3a4, 0x4f7a55, 0x4a5f7a, 0x8a4a3a, 0xffffff, 0x101010, 0xf2cfc2,
        ] {
            let (a, b) = (varia(c, 0.0, 0.0, 0.0), lineare(c));
            for i in 0..3 {
                assert!((a[i] - b[i]).abs() < 0.01, "{c:06x} {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn paesi_vicini() {
        let l = |n: &str, t: &str, x, z| Localita {
            nome: n.into(),
            tipo: t.into(),
            x,
            z,
        };
        let p = Paesi::nuovi(&[
            l("Locarno", "town", 789.0, -28.0),
            l("Orselina", "village", 786.0, -944.0),
        ]);
        assert_eq!(p.qui(804.0, -18.0).nome, "Locarno");
        assert_eq!(p.qui(800.0, -1000.0).nome, "Orselina");
        assert_eq!(p.qui(9000.0, 9000.0).nome, "campagna");
        assert!(p.qui(804.0, -18.0).portici);
    }
}
