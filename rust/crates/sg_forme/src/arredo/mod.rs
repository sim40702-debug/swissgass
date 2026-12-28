//! L'arredo: gli oggetti ripetuti (semafori, segnali, panchine, bici, mezzi fermi…), dove stanno, e le opere uniche
//! (stazione, gallerie, ferrovie, funivie).
//!
//! Un oggetto ripetuto è un [`Modello`] con al più tre livelli di dettaglio: `sg_mondo` tiene una sola geometria per
//! livello e la scheda video disegna tutte le copie insieme. Ogni copia ha posizione, angolo, colore e fase.

pub mod citta;
pub mod mezzi;
pub mod officina;
pub mod opere;
pub mod posti;
pub mod semafori;
pub mod stazione;
pub mod strada;
pub mod tavola;
pub mod zona;

use crate::forma::Forma;
use glam::DVec3;
use mezzi::Auto;
use officina::Banco;
use strada::Sagoma;
use tavola::Faccia;

macro_rules! modelli {
    ($($(#[$d:meta])* $nome:ident [$a:expr, $b:expr, $c:expr] $ombra:expr, $raggio:expr;)*) => {
        /// Un oggetto che si ripete.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Modello { $($(#[$d])* $nome),* }
        impl Modello {
            pub const TUTTI: &'static [Modello] = &[$(Modello::$nome),*];
            /// Fin dove (m) si usa ogni livello: vicino, medio, lontano. Oltre l'ultimo non si disegna.
            pub fn vista(self) -> [f32; 3] { match self { $(Modello::$nome => [$a, $b, $c]),* } }
            /// Fino a quale livello fa ombra (0 = mai, 1 = solo il vicino…).
            pub fn ombra(self) -> u8 { match self { $(Modello::$nome => $ombra),* } }
            /// Raggio in pianta (m) da tenere libero.
            pub fn ingombro(self) -> f64 { match self { $(Modello::$nome => $raggio),* } }
        }
    };
}

modelli! {
    Semaforo [24., 75., 340.] 2, 0.3;
    SemaforoPedoni [24., 75., 340.] 2, 0.3;
    SemaforoBraccio [30., 95., 380.] 2, 0.35;
    SemaforoBraccioPedoni [30., 95., 380.] 2, 0.35;
    Stop [16., 60., 240.] 2, 0.3;
    Cedere [16., 60., 240.] 2, 0.3;
    Principale [16., 60., 220.] 2, 0.3;
    Limite50 [16., 60., 220.] 2, 0.3;
    Zona30 [16., 60., 220.] 2, 0.3;
    CedereRotonda [16., 60., 240.] 2, 0.3;
    DivietoAccesso [16., 60., 240.] 2, 0.3;
    SensoUnico [16., 60., 220.] 2, 0.3;
    Pedoni [16., 60., 240.] 2, 0.3;
    TieniDestra [16., 60., 240.] 2, 0.3;
    Parcheggio [16., 60., 220.] 2, 0.3;
    DivietoSosta [16., 60., 180.] 2, 0.3;
    SenzaUscita [16., 60., 200.] 2, 0.3;
    Bambini [16., 60., 200.] 2, 0.3;
    SegnaleGalleria [16., 60., 240.] 2, 0.3;
    Direzioni0 [22., 80., 300.] 2, 0.8;
    Direzioni1 [22., 80., 300.] 2, 0.8;
    Direzioni2 [22., 80., 300.] 2, 0.8;
    Direzioni3 [22., 80., 300.] 2, 0.8;
    PaeseLocarno [20., 80., 280.] 2, 0.7;
    PaeseMuralto [20., 80., 280.] 2, 0.7;
    PaeseMinusio [20., 80., 280.] 2, 0.7;
    PaeseOrselina [20., 80., 280.] 2, 0.7;
    PaeseLosone [20., 80., 280.] 2, 0.7;
    PaeseAscona [20., 80., 280.] 2, 0.7;
    PaeseTenero [20., 80., 280.] 2, 0.7;
    PaeseBrione [20., 80., 280.] 2, 0.7;
    Specchio [16., 60., 200.] 2, 0.4;
    Paletto [12., 45., 120.] 1, 0.15;
    Dissuasore [12., 45., 130.] 2, 0.25;
    Transenna [14., 50., 160.] 1, 1.05;
    PaloLegno [18., 80., 420.] 2, 0.3;
    LampioneParco [18., 70., 320.] 2, 0.25;
    Panchina [14., 50., 170.] 2, 0.95;
    PanchinaRossa [14., 50., 170.] 2, 0.95;
    Cestino [13., 45., 140.] 2, 0.3;
    Fontana [22., 80., 260.] 2, 1.0;
    FontanaGrande [30., 110., 320.] 2, 1.9;
    Fontanella [12., 45., 130.] 1, 0.3;
    Bici [9., 28., 90.] 1, 0.9;
    Rastrelliera [12., 45., 110.] 1, 1.5;
    Idrante [13., 45., 150.] 2, 0.25;
    CassettaPosta [13., 50., 170.] 2, 0.35;
    Armadietto [13., 50., 170.] 2, 0.7;
    Fioriera [12., 45., 170.] 2, 0.65;
    Vaso [12., 45., 150.] 2, 0.45;
    Tavolino [12., 40., 130.] 1, 1.15;
    Ombrellone [16., 60., 260.] 2, 0.4;
    OmbrelloneChiuso [14., 50., 200.] 1, 0.4;
    Lavagna [12., 40., 110.] 1, 0.45;
    Cartellone0 [18., 70., 240.] 2, 0.6;
    Cartellone1 [18., 70., 240.] 2, 0.6;
    Cartellone2 [18., 70., 240.] 2, 0.6;
    Totem [18., 70., 240.] 2, 0.5;
    Colonnina [14., 50., 170.] 2, 0.35;
    Parchimetro [13., 45., 140.] 2, 0.3;
    Palina [16., 60., 220.] 2, 0.3;
    Pensilina [22., 80., 300.] 2, 2.1;
    Chiosco [24., 90., 380.] 2, 1.6;
    AutoCompatta [14., 45., 350.] 2, 2.2;
    AutoFamiliare [14., 45., 350.] 2, 2.4;
    AutoFurgone [14., 45., 350.] 2, 2.5;
    BusSnodato [20., 65., 600.] 3, 9.0;
    BusPosta [20., 65., 600.] 3, 6.1;
    TiloTesta [22., 75., 800.] 3, 9.3;
    TiloMezzo [22., 75., 800.] 3, 9.3;
    GottardoTesta [22., 75., 800.] 3, 9.4;
    GottardoMezzo [22., 75., 800.] 3, 9.4;
    CabinaFunivia [30., 140., 1500.] 1, 0.0;
    Seggiola [25., 90., 500.] 0, 0.0;
    Funicolare [30., 120., 900.] 2, 0.0;
}

/// Geometrie di un modello a un livello.
#[derive(Default)]
pub struct Pezzi {
    pub solido: Forma,
    /// Vetri veri, che lasciano vedere dietro.
    pub vetro: Forma,
}

impl Modello {
    pub fn costruisci(self, liv: u8) -> Pezzi {
        use Modello as M;
        let mut b = Banco::nuovo();
        let mut g = Banco::nuovo();
        b.spigoli_vivi = liv > 0;
        let s = |b: &mut Banco, p: &[(Sagoma, Faccia)]| strada::segnale(b, 2.75, p, liv);
        match self {
            M::Semaforo => strada::semaforo(&mut b, liv, false),
            M::SemaforoPedoni => strada::semaforo(&mut b, liv, true),
            M::SemaforoBraccio => strada::semaforo_braccio(&mut b, liv, false),
            M::SemaforoBraccioPedoni => strada::semaforo_braccio(&mut b, liv, true),
            M::Stop => s(&mut b, &[(Sagoma::Ottagono(0.6), Faccia::Stop)]),
            M::Cedere => s(&mut b, &[(Sagoma::TriangoloGiu(0.9), Faccia::Cedere)]),
            M::Principale => s(&mut b, &[(Sagoma::Rombo(0.7), Faccia::Principale)]),
            M::Limite50 => s(&mut b, &[(Sagoma::Tondo(0.6), Faccia::Limite50)]),
            M::Zona30 => s(&mut b, &[(Sagoma::Quadrato(0.7), Faccia::Zona30)]),
            M::CedereRotonda => s(
                &mut b,
                &[
                    (Sagoma::Tondo(0.6), Faccia::Rotonda),
                    (Sagoma::TriangoloGiu(0.9), Faccia::Cedere),
                ],
            ),
            M::DivietoAccesso => s(&mut b, &[(Sagoma::Tondo(0.6), Faccia::DivietoAccesso)]),
            M::SensoUnico => s(&mut b, &[(Sagoma::Quadrato(0.5), Faccia::SensoUnico)]),
            M::Pedoni => s(&mut b, &[(Sagoma::Quadrato(0.5), Faccia::Pedoni)]),
            M::TieniDestra => strada::segnale(
                &mut b,
                1.35,
                &[(Sagoma::Tondo(0.6), Faccia::TieniDestra)],
                liv,
            ),
            M::Parcheggio => s(&mut b, &[(Sagoma::Quadrato(0.5), Faccia::Parcheggio)]),
            M::DivietoSosta => s(&mut b, &[(Sagoma::Tondo(0.5), Faccia::DivietoSosta)]),
            M::SenzaUscita => s(&mut b, &[(Sagoma::Quadrato(0.5), Faccia::SenzaUscita)]),
            M::Bambini => s(&mut b, &[(Sagoma::Triangolo(0.9), Faccia::Bambini)]),
            M::SegnaleGalleria => s(&mut b, &[(Sagoma::Quadrato(0.7), Faccia::Galleria)]),
            M::Direzioni0 => {
                strada::direzioni(&mut b, &[Faccia::DirAutostrada, Faccia::DirBellinzona], liv)
            }
            M::Direzioni1 => strada::direzioni(
                &mut b,
                &[Faccia::DirAscona, Faccia::DirCentro, Faccia::DirPosteggi],
                liv,
            ),
            M::Direzioni2 => strada::direzioni(
                &mut b,
                &[
                    Faccia::DirAutostrada,
                    Faccia::DirStazione,
                    Faccia::DirLungolago,
                ],
                liv,
            ),
            M::Direzioni3 => {
                strada::direzioni(&mut b, &[Faccia::DirOrselina, Faccia::DirCentro], liv)
            }
            M::PaeseLocarno => strada::paese(&mut b, Faccia::PaeseLocarno, liv),
            M::PaeseMuralto => strada::paese(&mut b, Faccia::PaeseMuralto, liv),
            M::PaeseMinusio => strada::paese(&mut b, Faccia::PaeseMinusio, liv),
            M::PaeseOrselina => strada::paese(&mut b, Faccia::PaeseOrselina, liv),
            M::PaeseLosone => strada::paese(&mut b, Faccia::PaeseLosone, liv),
            M::PaeseAscona => strada::paese(&mut b, Faccia::PaeseAscona, liv),
            M::PaeseTenero => strada::paese(&mut b, Faccia::PaeseTenero, liv),
            M::PaeseBrione => strada::paese(&mut b, Faccia::PaeseBrione, liv),
            M::Specchio => strada::specchio(&mut b, liv),
            M::Paletto => strada::paletto(&mut b, liv),
            M::Dissuasore => strada::dissuasore(&mut b, liv),
            M::Transenna => strada::transenna(&mut b, liv),
            M::PaloLegno => strada::palo_legno(&mut b, liv),
            M::LampioneParco => strada::lampione_parco(&mut b, liv),
            M::Panchina => citta::panchina(&mut b, liv, false),
            M::PanchinaRossa => citta::panchina(&mut b, liv, true),
            M::Cestino => citta::cestino(&mut b, liv),
            M::Fontana => citta::fontana(&mut b, liv, false),
            M::FontanaGrande => citta::fontana(&mut b, liv, true),
            M::Fontanella => citta::fontanella(&mut b, liv),
            M::Bici => citta::bici(&mut b, liv),
            M::Rastrelliera => citta::rastrelliera(&mut b, liv),
            M::Idrante => citta::idrante(&mut b, liv),
            M::CassettaPosta => citta::cassetta(&mut b, liv),
            M::Armadietto => citta::armadietto(&mut b, liv),
            M::Fioriera => citta::fioriera(&mut b, liv),
            M::Vaso => citta::vaso(&mut b, liv),
            M::Tavolino => citta::tavolino(&mut b, liv),
            M::Ombrellone => citta::ombrellone(&mut b, liv, true),
            M::OmbrelloneChiuso => citta::ombrellone(&mut b, liv, false),
            M::Lavagna => citta::lavagna(&mut b, liv),
            M::Cartellone0 => {
                citta::cartellone(&mut b, liv, [Faccia::Manifesto0, Faccia::Manifesto1])
            }
            M::Cartellone1 => {
                citta::cartellone(&mut b, liv, [Faccia::Manifesto2, Faccia::Manifesto3])
            }
            M::Cartellone2 => {
                citta::cartellone(&mut b, liv, [Faccia::Manifesto4, Faccia::Manifesto6])
            }
            M::Totem => citta::totem(&mut b, liv),
            M::Colonnina => citta::colonnina(&mut b, liv),
            M::Parchimetro => citta::parchimetro(&mut b, liv),
            M::Palina => citta::palina(&mut b, liv),
            M::Pensilina => {
                citta::pensilina(&mut b, liv);
                citta::vetri_pensilina(&mut g);
            }
            M::Chiosco => citta::chiosco(&mut b, liv),
            M::AutoCompatta => mezzi::auto(&mut b, Auto::Compatta, liv),
            M::AutoFamiliare => mezzi::auto(&mut b, Auto::Familiare, liv),
            M::AutoFurgone => mezzi::auto(&mut b, Auto::Furgone, liv),
            M::BusSnodato => mezzi::bus(&mut b, true, liv),
            M::BusPosta => mezzi::bus(&mut b, false, liv),
            M::TiloTesta => mezzi::carrozza(&mut b, false, true, 18.2, liv),
            M::TiloMezzo => mezzi::carrozza(&mut b, false, false, 18.2, liv),
            M::GottardoTesta => mezzi::carrozza(&mut b, true, true, 18.5, liv),
            M::GottardoMezzo => mezzi::carrozza(&mut b, true, false, 18.5, liv),
            M::CabinaFunivia => mezzi::cabina(&mut b, liv),
            M::Seggiola => mezzi::seggiola(&mut b, liv),
            M::Funicolare => mezzi::funicolare(&mut b, liv),
        }
        Pezzi {
            solido: b.f,
            vetro: g.f,
        }
    }
}

/// Una copia di un modello nel mondo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oggetto {
    pub modello: Modello,
    /// Dove poggia (coordinate vere).
    pub p: DVec3,
    /// Angolo attorno a y: 0 guarda verso nord (-z), come i veicoli.
    pub angolo: f32,
    /// Pendenza in avanti (radianti), per chi sta su una rampa.
    pub pende: f32,
    /// Colore dell'esemplare (sRGB 0xRRGGBB).
    pub tinta: u32,
    /// Fase del semaforo 0-1, oppure un numero a caso.
    pub fase: f32,
}

impl Oggetto {
    pub fn nuovo(modello: Modello, p: DVec3, angolo: f32) -> Self {
        Self {
            modello,
            p,
            angolo,
            pende: 0.0,
            tinta: 0xffffff,
            fase: 0.0,
        }
    }
    pub fn tinto(mut self, t: u32) -> Self {
        self.tinta = t;
        self
    }
    /// Il numero che lo shader legge per ogni copia: colore a 5-6-5 bit, fase a 16 bit.
    pub fn tag(&self) -> u32 {
        let (r, g, b) = (
            self.tinta >> 16 & 255,
            self.tinta >> 8 & 255,
            self.tinta & 255,
        );
        let c = (r >> 3) << 11 | (g >> 2) << 5 | b >> 3;
        c | ((self.fase.rem_euclid(1.0) * 65535.0) as u32) << 16
    }
}

/// Angolo di chi guarda nella direzione (dx, dz).
pub fn verso(dx: f64, dz: f64) -> f32 {
    (-dx).atan2(-dz) as f32
}

/// Il ciclo dei semafori in secondi: verde, giallo, rosso (come nella 0.18.0); prima del verde rosso e giallo insieme.
pub const CICLO: f32 = 46.0;
pub const VERDE: f32 = 19.0;
pub const GIALLO: f32 = 3.0;
pub const ROSSO_GIALLO: f32 = 1.2;

/// Quali luci sono accese (0 rosso, 1 giallo, 2 verde, 3 pedoni fermi, 4 pedoni avanti). La stessa regola sta in
/// `shaders/arredo.wesl`.
pub fn accesa(luce: u8, tempo: f32, fase: f32) -> bool {
    let t = (tempo / CICLO + fase).rem_euclid(1.0) * CICLO;
    let rosso = t >= VERDE + GIALLO;
    // i pedoni attraversano mentre le auto sono ferme, con qualche secondo di margine
    let avanti = t > VERDE + GIALLO + 2.0 && t < CICLO - 6.0;
    match luce {
        0 => rosso,
        1 => (t >= VERDE && !rosso) || t > CICLO - ROSSO_GIALLO,
        2 => t < VERDE,
        3 => !avanti,
        _ => avanti,
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use glam::Vec3;

    #[test]
    fn modelli_sani_e_leggeri() {
        let (mut righe, mut errori) = (String::new(), String::new());
        for m in Modello::TUTTI {
            let mut prima = usize::MAX;
            for liv in 0..3 {
                let p = m.costruisci(liv);
                p.solido
                    .controlla()
                    .unwrap_or_else(|e| panic!("{m:?} {liv}: {e}"));
                p.vetro.controlla().unwrap();
                let f = &p.solido;
                let mut storte = 0;
                for t in f.indici.chunks(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(f.posizioni[i as usize]));
                    let n = (b - a).cross(c - a);
                    let k = [t[0], t[1], t[2]]
                        .map(|i| Vec3::from(f.normali[i as usize]))
                        .iter()
                        .sum::<Vec3>();
                    if n.length() > 1e-7 && n.normalize().dot(k.normalize_or_zero()) < -0.25 {
                        storte += 1;
                    }
                }
                // i fiori hanno le due facce con la normale del cespo
                if !matches!(m, Modello::Fioriera | Modello::Vaso)
                    && storte * 60 > f.indici.len() / 3
                {
                    errori += &format!(
                        "{m:?} {liv}: {storte} facce al contrario su {}\n",
                        f.indici.len() / 3
                    );
                }
                let n = (f.indici.len() + p.vetro.indici.len()) / 3;
                if n == 0 || n > prima || n > [16000, 5000, 1400][liv as usize] {
                    errori += &format!("{m:?} {liv}: {n} triangoli, prima {prima}\n");
                }
                prima = n;
                righe += &format!("{m:?} {liv}: {n}\n");
            }
        }
        println!("{righe}");
        assert!(errori.is_empty(), "{errori}");
    }

    #[test]
    fn una_sola_luce_per_volta() {
        for k in 0..460 {
            let t = k as f32 * 0.1;
            let q: Vec<bool> = (0..5).map(|l| accesa(l, t, 0.0)).collect();
            assert!(!(q[2] && (q[0] || q[1])), "verde con altro a {t}");
            assert!(q[0] || q[1] || q[2]);
            assert!(!(q[4] && q[2]), "pedoni e auto insieme a {t}");
            assert!(q[3] != q[4]);
        }
    }
}
