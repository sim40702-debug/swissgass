//! La tavola delle figure dell'arredo: dove sta ogni segnale, scritta, manifesto (il disegno è in `sg_grafica::arredo`).

/// Lato della tavola in punti.
pub const LATO: usize = 2048;

macro_rules! facce {
    ($($nome:ident = $x:expr, $y:expr, $l:expr, $a:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Faccia { $($nome),* }
        impl Faccia {
            pub const TUTTE: &'static [Faccia] = &[$(Faccia::$nome),*];
            /// x, y, larghezza, altezza in punti.
            pub fn riquadro(self) -> [usize; 4] { match self { $(Faccia::$nome => [$x, $y, $l, $a]),* } }
        }
    };
}

facce! {
    Stop = 0, 0, 192, 192;
    Cedere = 192, 0, 192, 192;
    Principale = 384, 0, 192, 192;
    Limite50 = 576, 0, 192, 192;
    Limite30 = 768, 0, 192, 192;
    Rotonda = 960, 0, 192, 192;
    DivietoAccesso = 1152, 0, 192, 192;
    SensoUnico = 1344, 0, 192, 192;
    Pedoni = 1536, 0, 192, 192;
    TieniDestra = 1728, 0, 192, 192;
    OmoFermo = 1920, 0, 64, 96;
    OmoCammina = 1984, 0, 64, 96;
    Freccia = 1920, 96, 128, 96;
    Parcheggio = 0, 192, 192, 192;
    DivietoSosta = 192, 192, 192, 192;
    SenzaUscita = 384, 192, 192, 192;
    Bambini = 576, 192, 192, 192;
    Ciclisti = 768, 192, 192, 192;
    FermataBus = 960, 192, 192, 192;
    Zona30 = 1152, 192, 192, 192;
    AltaTensione = 1344, 192, 192, 192;
    Galleria = 1536, 192, 192, 192;
    Sos = 1728, 192, 192, 192;
    Taxi = 1920, 192, 128, 96;
    Generale = 1920, 288, 128, 96;
    DirAutostrada = 0, 384, 512, 128;
    DirAscona = 512, 384, 512, 128;
    DirCentro = 1024, 384, 512, 128;
    DirStazione = 1536, 384, 512, 128;
    DirLungolago = 0, 512, 512, 128;
    DirOrselina = 512, 512, 512, 128;
    DirBellinzona = 1024, 512, 512, 128;
    DirPosteggi = 1536, 512, 512, 128;
    Paese = 0, 640, 256, 128;
    // Le lettere dei nomi dei paesi: ognuna sta in [`lettera`].
    Alfabeto = 256, 640, 1792, 128;
    Manifesto0 = 0, 768, 256, 366;
    Manifesto1 = 256, 768, 256, 366;
    Manifesto2 = 512, 768, 256, 366;
    Manifesto3 = 768, 768, 256, 366;
    Manifesto4 = 1024, 768, 256, 366;
    Manifesto5 = 1280, 768, 256, 366;
    Manifesto6 = 1536, 768, 256, 366;
    PiantaCitta = 1792, 768, 256, 366;
    Locarno = 0, 1136, 512, 96;
    Gas = 512, 1136, 512, 96;
    Fart = 1024, 1136, 1024, 96;
    Num1 = 0, 1232, 96, 96;
    Num2 = 96, 1232, 96, 96;
    Num3 = 192, 1232, 96, 96;
    SettoreA = 288, 1232, 96, 96;
    SettoreB = 384, 1232, 96, 96;
    SettoreC = 480, 1232, 96, 96;
    Tabellone1 = 576, 1232, 512, 96;
    Tabellone2 = 1088, 1232, 480, 96;
    Tabellone3 = 1568, 1232, 480, 96;
    Orologio = 0, 1328, 192, 192;
    Orario = 192, 1328, 192, 192;
    Biglietti = 384, 1328, 192, 192;
    Bandiera0 = 576, 1328, 128, 96;
    Bandiera1 = 704, 1328, 128, 96;
    Bandiera2 = 832, 1328, 128, 96;
    Bandiera3 = 576, 1424, 128, 96;
    Bandiera4 = 704, 1424, 128, 96;
    Lavagna = 832, 1424, 128, 96;
    Ricarica = 960, 1328, 128, 192;
    Parchimetro = 1088, 1328, 128, 192;
    Posta = 1216, 1328, 128, 192;
    FermataOrari = 1344, 1328, 128, 192;
    Idrante = 1472, 1328, 128, 96;
    Rifiuti = 1472, 1424, 128, 96;
    Defibrillatore = 1600, 1328, 128, 192;
    Edicola = 1728, 1328, 320, 96;
    Caffe = 1728, 1424, 320, 96;
    BusGass = 0, 1520, 512, 96;
    BusPosta = 512, 1520, 512, 96;
    TrenoGas = 1024, 1520, 512, 96;
    TrenoGottardo = 1536, 1520, 512, 96;
    LedAscona = 0, 1616, 256, 64;
    LedVallemaggia = 256, 1616, 256, 64;
    LedBellinzona = 512, 1616, 256, 64;
    LedZurigo = 768, 1616, 256, 64;
    Targa0 = 1024, 1616, 256, 64;
    Targa1 = 1280, 1616, 256, 64;
    Targa2 = 1536, 1616, 256, 64;
    Targa3 = 1792, 1616, 256, 64;
    Gelateria = 0, 1680, 512, 96;
    Traghetti = 512, 1680, 512, 96;
    Funicolare = 1024, 1680, 512, 96;
    Cardada = 1536, 1680, 512, 96;
    Fanali = 0, 1776, 128, 128;
    Stelo = 128, 1776, 128, 128;
}

/// Lettere dei cartelli dei paesi e quanto avanza ognuna, in punti (le misura una prova di `sg_grafica::tavola`).
#[rustfmt::skip]
pub const LETTERE: &[(char, usize)] = &[
    ('A', 35), ('B', 32), ('C', 36), ('D', 34), ('E', 30), ('F', 29), ('G', 36), ('H', 35), ('I', 13), ('J', 28),
    ('K', 34), ('L', 27), ('M', 44), ('N', 36), ('O', 37), ('P', 31), ('Q', 37), ('R', 32), ('S', 32), ('T', 31),
    ('U', 35), ('V', 35), ('W', 49), ('X', 34), ('Y', 34), ('Z', 31), ('a', 27), ('b', 29), ('c', 27), ('d', 29),
    ('e', 28), ('f', 18), ('g', 29), ('h', 29), ('i', 12), ('j', 12), ('k', 27), ('l', 12), ('m', 43), ('n', 29),
    ('o', 29), ('p', 29), ('q', 29), ('r', 18), ('s', 26), ('t', 18), ('u', 29), ('v', 27), ('w', 40), ('x', 26),
    ('y', 27), ('z', 26), ('à', 27), ('è', 28), ('é', 28), ('ì', 12), ('ò', 29), ('ù', 29), ('ô', 29), ('ü', 29),
    ('\'', 13), ('(', 16), (')', 16), ('-', 22), ('.', 12),
];
/// Altezza di una riga di lettere e di una maiuscola, in punti.
pub const RIGA_LETTERE: usize = 64;
pub const MAIUSCOLA: f32 = 40.0;
/// Bordo attorno a ogni lettera: da lontano le vicine non si mescolano.
pub const BORDO_LETTERE: usize = 4;

/// Dove sta una lettera: x, y, larghezza, altezza in punti, bordo compreso.
pub fn lettera(c: char) -> Option<[usize; 4]> {
    let [x0, y0, l, _] = Faccia::Alfabeto.riquadro();
    let (mut x, mut y) = (x0, y0);
    for (k, largo) in LETTERE {
        let w = largo + 2 * BORDO_LETTERE;
        if x + w > x0 + l {
            x = x0;
            y += RIGA_LETTERE;
        }
        if *k == c {
            return Some([x, y, w, RIGA_LETTERE]);
        }
        x += w;
    }
    None
}

impl Faccia {
    /// Rettangolo in 0-1 (u0, v0 in alto a sinistra), un punto dentro il bordo.
    pub fn uv(self) -> [f32; 4] {
        let [x, y, l, a] = self.riquadro().map(|v| v as f32);
        let k = 1.0 / LATO as f32;
        [
            (x + 1.0) * k,
            (y + 1.0) * k,
            (x + l - 1.0) * k,
            (y + a - 1.0) * k,
        ]
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn lettere_dentro_l_alfabeto() {
        let [x, y, l, h] = Faccia::Alfabeto.riquadro();
        for (c, _) in LETTERE {
            let r = lettera(*c).unwrap();
            assert!(r[0] >= x && r[0] + r[2] <= x + l, "{c}");
            assert!(r[1] >= y && r[1] + r[3] <= y + h, "{c}");
        }
    }

    #[test]
    fn riquadri_dentro_e_senza_sovrapposizioni() {
        for (i, a) in Faccia::TUTTE.iter().enumerate() {
            let [x, y, l, h] = a.riquadro();
            assert!(x + l <= LATO && y + h <= LATO, "{a:?}");
            for b in &Faccia::TUTTE[i + 1..] {
                let [p, q, m, n] = b.riquadro();
                assert!(
                    x + l <= p || p + m <= x || y + h <= q || q + n <= y,
                    "{a:?} {b:?}"
                );
            }
        }
    }
}
