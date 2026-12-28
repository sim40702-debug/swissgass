//! Che casa è: la famiglia architettonica e le sue scelte (colori, finestre, tetto…), sempre uguali per la stessa casa.

use super::guscio::{Modo, Vernice};
use super::luoghi::{Colori, Paese, varia};
use crate::caso::Caso;
use crate::forma::lineare;
use crate::strato::Strato;
use sg_dati::formato::Edificio;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Famiglia {
    /// Palazzo storico del centro, anche con i portici.
    Palazzo,
    /// Casa popolare o borghese a più piani, intonaco e persiane.
    Popolare,
    /// Casa di paese, bassa.
    Paese,
    /// Villa o casetta dal 1950 in poi.
    Villa,
    Condominio,
    Uffici,
    Capannone,
    /// Rustico delle valli, in sasso o intonacato.
    Rustico,
    Rudere,
    Chiesa,
    Campanile,
    Garage,
}

impl Famiglia {
    pub const TUTTE: [Famiglia; 12] = [
        Famiglia::Palazzo,
        Famiglia::Popolare,
        Famiglia::Paese,
        Famiglia::Villa,
        Famiglia::Condominio,
        Famiglia::Uffici,
        Famiglia::Capannone,
        Famiglia::Rustico,
        Famiglia::Rudere,
        Famiglia::Chiesa,
        Famiglia::Campanile,
        Famiglia::Garage,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oscuri {
    Nessuno,
    Persiane,
    Tapparelle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Balconi {
    Nessuno,
    /// Lastra di pietra e ringhiera di ferro, uno per finestra.
    Ferro,
    /// Soletta lunga con ringhiera di ferro.
    Ringhiera,
    /// Soletta lunga con parapetto pieno.
    Pieno,
    /// Rientrati nella facciata.
    Logge,
    /// Ballatoio di legno.
    Legno,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormaTetto {
    /// Timpani sui lati corti.
    DueFalde,
    Padiglione,
    Piatto,
    UnaFalda,
}

/// Le scelte di una casa.
#[derive(Clone, Debug)]
pub struct Stile {
    pub famiglia: Famiglia,
    pub muro: Vernice,
    /// Colore voluto del muro (lineare).
    pub tinta_muro: [f32; 3],
    /// Pannelli tra le finestre e colore dell'ultimo piano, nelle case moderne.
    pub pannelli: Option<Vernice>,
    pub attico: Option<Vernice>,
    /// Piano terra diverso (bugnato, sasso, altro colore).
    pub terra: Option<Vernice>,
    pub zoccolo: Vernice,
    pub zoccolo_alto: f32,
    /// Cornice delle finestre: larghezza e sporgenza (m).
    pub cornici: Option<(f32, f32)>,
    pub rilievi: Vernice,
    pub marcapiano: bool,
    pub cantonali: bool,
    pub cornicione: bool,
    pub oscuri: Oscuri,
    pub colore_oscuri: [f32; 3],
    /// Larghezza, altezza, davanzale.
    pub finestra: [f32; 3],
    /// Distanza tra gli assi delle finestre.
    pub passo: f32,
    pub alto_terra: f32,
    pub alto_piano: f32,
    pub balconi: Balconi,
    /// Quanti balconi (0-1).
    pub quanti_balconi: f32,
    pub tetto: FormaTetto,
    pub coperto: Strato,
    pub colore_tetto: [f32; 3],
    pub pendenza: f32,
    pub gronda: f32,
    pub sporto: f32,
    /// Travetti di legno a vista sotto la gronda.
    pub travetti: bool,
    /// Colore di un tetto piatto (ghiaia, guaina, prato).
    pub colore_piatto: [f32; 3],
    pub telaio: [f32; 3],
    pub porta: [f32; 3],
    pub negozi: bool,
    /// 0 = facciata ordinata, 1 = finestre dove capita.
    pub disordine: f32,
    /// Quanto è vecchia e sporca (0-1).
    pub eta: f32,
}

/// Quello che serve per decidere.
#[derive(Clone, Copy, Debug)]
pub struct Indizi {
    pub area: f32,
    /// Altezza della gronda sul terreno a monte.
    pub alta: f32,
    pub densita: f32,
    /// 0 periferia, 1 residenziale, 2 storico, 3 commerciale, 4 industriale.
    pub zona: u8,
    pub quota: f32,
}

fn sceglie_famiglia(e: &Edificio, i: &Indizi, p: &Paese, c: &mut Caso) -> Famiglia {
    use Famiglia::*;
    let (a, b) = (c.uno(), c.uno());
    match e.genere {
        1 => return Chiesa,
        2 => return Campanile,
        3 => return Rudere,
        _ => {}
    }
    if e.stile != 0 {
        // alta come un palazzo e intonacata: non è una stalla
        return if e.stile == 2 && i.alta > 7.5 {
            Paese
        } else {
            Rustico
        };
    }
    if !e.portici.is_empty() {
        return Palazzo;
    }
    if i.area < 42.0 && i.alta < 4.6 {
        return Garage;
    }
    let grande = i.area > 700.0 && !e.tegole && i.alta < 16.0;
    if i.zona == 4 && (i.area > 260.0 || i.alta < 5.0) || grande && !e.misurato && i.zona != 3 {
        return if i.alta > 9.5 && a < 0.5 {
            Uffici
        } else {
            Capannone
        };
    }
    // un quartiere fittissimo è centro, comunque sia segnato
    let zona = if i.densita > 0.36 && i.zona != 3 {
        2
    } else {
        i.zona
    };
    // un misto che viene dal paese: i pesi sono persiane, finestre semplici, moderno, storico, pietra
    let moderno = p.pesi[1] * 0.6 + p.pesi[2];
    let storico = p.pesi[3] + p.pesi[4] * 0.3;
    match zona {
        2 if i.alta >= 8.0 => {
            if a < 0.3 + storico * 0.9 {
                Palazzo
            } else if a > 0.97 && i.alta > 11.0 && !e.tegole {
                Condominio
            } else {
                Popolare
            }
        }
        2 => Paese,
        3 if i.alta >= 11.0 => {
            if e.tegole || a < 0.24 + storico * 0.5 {
                if b < 0.5 { Palazzo } else { Popolare }
            } else if a < 0.72 || i.area < 220.0 {
                Condominio
            } else {
                Uffici
            }
        }
        3 => {
            if grande || !e.tegole && i.area > 450.0 {
                Uffici
            } else {
                Popolare
            }
        }
        _ if i.alta >= 9.5 => {
            if !e.tegole && a < 0.5 + moderno || i.area > 420.0 {
                Condominio
            } else {
                Popolare
            }
        }
        _ => {
            let vecchia = if e.tegole { 0.35 } else { 0.0 }
                + p.pesi[4] * 0.6
                + p.pesi[3] * 0.5
                + (i.densita - 0.12).max(0.0);
            if a < vecchia.min(0.8) { Paese } else { Villa }
        }
    }
}

pub const OSCURI_VARI: [u32; 12] = [
    0x4f8a5c, 0x7a5236, 0x6a7c60, 0x9a5040, 0xa8a698, 0x3f6e54, 0x86a08c, 0x5c7c94, 0x8a6a48,
    0xb8b4a4, 0x6b3f34, 0x7f9a78,
];

/// Tinte dei fronti con il portico, alternate come attorno a Piazza Grande (plausibili, non rilevate casa per casa).
pub const TINTE_PIAZZA: [u32; 8] = [
    0xf0d38e, 0xe9b7a0, 0xf4efe2, 0xc9d8dc, 0xe6c27a, 0xf2ddc0, 0xd9a688, 0xdfe2c8,
];

impl Stile {
    pub fn di(e: &Edificio, i: &Indizi, p: &Paese) -> Self {
        let c = &mut Caso::nuovo(e.id);
        let famiglia = sceglie_famiglia(e, i, p, c);
        let c = &mut Caso::nuovo(e.id ^ 0x5bd1_e995);
        let seme = c.u32() as u8;
        let eta = match famiglia {
            Famiglia::Palazzo | Famiglia::Popolare => c.tra(0.25, 0.8),
            Famiglia::Paese | Famiglia::Rustico | Famiglia::Chiesa => c.tra(0.45, 1.0),
            Famiglia::Condominio | Famiglia::Uffici => c.tra(0.1, 0.55),
            _ => c.tra(0.15, 0.65),
        };
        let tinta = |c: &mut Caso, t: u32, spento: f32| {
            varia(
                t,
                p.sfumatura * 0.6 + c.tra(-0.008, 0.008),
                c.tra(-0.05, 0.03) - spento * 0.2,
                c.tra(-0.05, 0.03) - spento * 0.06,
            )
        };
        let colore = if !e.portici.is_empty() {
            let t = TINTE_PIAZZA[(e.id >> 7) as usize % TINTE_PIAZZA.len()];
            tinta(c, t, eta * 0.25)
        } else {
            let t = if c.capita(0.72) {
                *c.scegli(p.colori.muri())
            } else {
                *c.scegli(&[0xf2ecdd, 0xe9e2d2, 0xf3e2b9, 0xe8c79f, 0xdcd8cc])
            };
            tinta(c, t, eta * 0.4)
        };
        // l'intonaco sul sasso, tutto gobbe, è solo delle case vecchie dei paesi
        let intonaco = |c: &mut Caso| match () {
            _ if eta > 0.8 && famiglia == Famiglia::Paese => Strato::IntonacoVecchio,
            _ if c.capita(0.5) => Strato::IntonacoRuvido,
            _ => Strato::IntonacoLiscio,
        };
        let muro = Vernice::nuova(intonaco(c))
            .colore(colore)
            .modo(Modo::Muro)
            .seme(seme)
            .extra([(eta * 255.0) as u8, 0, 0, 0]);
        let pietra =
            Vernice::nuova(Strato::Cemento).colore(varia(0xb5b0a4, 0.0, 0.0, c.tra(-0.08, 0.05)));
        let chiaro = Vernice::nuova(Strato::IntonacoLiscio).colore([
            colore[0] * 0.45 + 0.45,
            colore[1] * 0.45 + 0.43,
            colore[2] * 0.45 + 0.39,
        ]);
        let oscuri = if c.capita(0.4) {
            p.persiane[c.intero(2)]
        } else {
            *c.scegli(&OSCURI_VARI)
        };
        let coppi = || varia(0x9a5a40, 0.0, 0.0, 0.0);
        // tetti invecchiati: metà con la tinta del paese, metà coppi scuriti dal tempo
        let vecchi = [0x8d6550, 0x7e5a48, 0x9a6e54, 0x86685a, 0x74594c, 0xa07458];
        let tegole = if c.capita(0.45) {
            *c.scegli(p.colori.tetti())
        } else {
            *c.scegli(&vecchi)
        };
        let mut s = Self {
            famiglia,
            muro,
            tinta_muro: colore,
            pannelli: None,
            attico: None,
            terra: None,
            zoccolo: {
                let v = match c.intero(3) {
                    // lastre di granito, intonaco rustico più scuro, cemento chiaro
                    0 => Vernice::nuova(Strato::Granito).per(0.85),
                    1 => Vernice::nuova(Strato::IntonacoRuvido).colore(colore.map(|v| v * 0.6)),
                    _ => Vernice::nuova(Strato::Cemento).colore(varia(
                        0xa9a497,
                        0.0,
                        0.0,
                        c.tra(-0.08, 0.06),
                    )),
                };
                v.modo(Modo::Muro)
                    .seme(seme)
                    .extra([(eta * 255.0) as u8, 0, 0, 0])
            },
            zoccolo_alto: c.tra(0.35, 0.6),
            cornici: None,
            rilievi: chiaro,
            marcapiano: false,
            cantonali: false,
            cornicione: false,
            oscuri: Oscuri::Persiane,
            colore_oscuri: varia(oscuri, 0.0, c.tra(-0.08, 0.02), c.tra(-0.06, 0.06)),
            finestra: [1.0, 1.5, 0.95],
            passo: 3.0,
            alto_terra: 3.1,
            alto_piano: 2.95,
            balconi: Balconi::Nessuno,
            quanti_balconi: 0.0,
            tetto: FormaTetto::Padiglione,
            coperto: Strato::Coppi,
            colore_tetto: varia(
                tegole,
                c.tra(-0.008, 0.012),
                c.tra(-0.2, -0.08),
                c.tra(-0.07, 0.03),
            ),
            pendenza: c.tra(0.36, 0.46),
            gronda: 0.55,
            sporto: 0.3,
            travetti: matches!(
                famiglia,
                Famiglia::Paese | Famiglia::Villa | Famiglia::Popolare | Famiglia::Rustico
            ),
            colore_piatto: *c.scegli(&[
                [0.27, 0.26, 0.25],
                [0.33, 0.28, 0.21],
                [0.29, 0.17, 0.12],
                [0.2, 0.2, 0.21],
                [0.36, 0.34, 0.31],
                [0.16, 0.19, 0.09],
            ]),
            telaio: lineare(*c.scegli(&[0xf0eee8, 0xe8e4da, 0x6b4a32, 0xf4f3ef])),
            porta: lineare(
                *c.scegli(&[0x7a5638, 0x8a5e3c, 0x4a6a54, 0x96693f, 0x5a4636, 0x6e4a34]),
            ),
            negozi: false,
            disordine: 0.15,
            eta,
        };
        let citta = i.zona == 2
            || i.zona == 3
            || i.densita > 0.36
            || p.portici && i.zona == 1 && i.densita > 0.25;
        match famiglia {
            Famiglia::Palazzo => {
                s.cornici = Some((c.tra(0.13, 0.2), c.tra(0.03, 0.06)));
                s.marcapiano = c.capita(0.8);
                s.cantonali = c.capita(0.45);
                s.cornicione = true;
                s.finestra = [c.tra(1.0, 1.15), c.tra(1.6, 1.85), 0.85];
                s.passo = c.tra(2.75, 3.4);
                s.alto_terra = c.tra(3.7, 4.2);
                s.alto_piano = c.tra(3.15, 3.5);
                s.balconi = Balconi::Ferro;
                s.quanti_balconi = c.tra(0.3, 1.0);
                s.negozi = citta;
                s.terra = match c.intero(5) {
                    0 | 1 => Some(pietra.per(1.05).modo(Modo::Bugnato).seme(seme)),
                    2 => Some(
                        Vernice::nuova(Strato::IntonacoLiscio)
                            .colore(colore.map(|v| v * 0.82))
                            .modo(Modo::Bugnato)
                            .seme(seme),
                    ),
                    _ => None,
                };
                s.gronda = c.tra(0.6, 0.85);
                s.sporto = 0.45;
                s.disordine = 0.03;
                if c.capita(0.12) {
                    s.oscuri = Oscuri::Nessuno;
                }
            }
            Famiglia::Popolare => {
                s.cornici = c
                    .capita(0.55)
                    .then(|| (c.tra(0.1, 0.15), c.tra(0.02, 0.035)));
                s.marcapiano = c.capita(0.4);
                s.cornicione = c.capita(0.35);
                s.finestra = [c.tra(0.92, 1.05), c.tra(1.45, 1.65), 0.92];
                s.passo = c.tra(2.7, 3.3);
                s.alto_terra = if citta { c.tra(3.4, 3.8) } else { 3.1 };
                s.alto_piano = c.tra(2.9, 3.2);
                s.balconi = if c.capita(0.65) {
                    Balconi::Ferro
                } else {
                    Balconi::Ringhiera
                };
                s.quanti_balconi = p.balconi * c.tra(0.3, 1.0);
                s.negozi = citta;
                s.gronda = c.tra(0.5, 0.8);
                s.disordine = 0.1;
                if c.capita(0.3) {
                    s.tetto = FormaTetto::DueFalde;
                }
            }
            Famiglia::Paese => {
                s.finestra = [c.tra(0.8, 1.0), c.tra(1.15, 1.45), 0.95];
                s.passo = c.tra(2.7, 3.6);
                s.alto_terra = c.tra(2.7, 3.0);
                s.alto_piano = c.tra(2.7, 2.95);
                s.balconi = if c.capita(0.5) {
                    Balconi::Legno
                } else {
                    Balconi::Ferro
                };
                s.quanti_balconi = p.balconi * 0.8;
                s.tetto = if c.capita(0.75) {
                    FormaTetto::DueFalde
                } else {
                    FormaTetto::Padiglione
                };
                s.disordine = c.tra(0.25, 0.55);
                s.negozi = i.zona == 2;
                s.zoccolo = Vernice::nuova(Strato::MuroSasso)
                    .tinta([0.95; 3])
                    .modo(Modo::Muro);
                if c.capita(0.35) {
                    s.cornici = Some((0.12, 0.015));
                }
                if p.colori == Colori::Pietra && c.capita(0.3) {
                    s.terra = Some(Vernice::nuova(Strato::MuroRustico).modo(Modo::Muro));
                }
            }
            Famiglia::Villa => {
                let anni = c.intero(3);
                s.finestra = match anni {
                    0 => [1.5, 1.35, 0.9],
                    1 => [1.2, 1.3, 0.95],
                    _ => [2.0, 1.4, 0.85],
                };
                s.passo = c.tra(3.4, 4.4);
                s.alto_terra = 2.9;
                s.alto_piano = 2.8;
                s.oscuri = match anni {
                    1 => Oscuri::Persiane,
                    0 if c.capita(0.6) => Oscuri::Persiane,
                    _ => Oscuri::Tapparelle,
                };
                if s.oscuri == Oscuri::Persiane {
                    s.finestra = [c.tra(1.0, 1.25), c.tra(1.25, 1.45), 0.92];
                }
                s.cornici = c.capita(0.5).then(|| (c.tra(0.09, 0.14), 0.02));
                s.marcapiano = c.capita(0.3);
                s.balconi = if c.capita(0.6) {
                    Balconi::Ringhiera
                } else {
                    Balconi::Pieno
                };
                s.quanti_balconi = 0.4 + p.balconi * 0.5;
                s.tetto = match c.intero(10) {
                    0..=4 => FormaTetto::DueFalde,
                    5..=7 => FormaTetto::Padiglione,
                    _ => FormaTetto::Piatto,
                };
                s.coperto = if c.capita(0.7) {
                    Strato::TegolePiane
                } else {
                    Strato::Coppi
                };
                s.colore_tetto = varia(
                    *c.scegli(&[0x865244, 0x6d5248, 0x94604c, 0x5c5552, 0x744c40, 0x57585a]),
                    0.0,
                    -0.05,
                    c.tra(-0.04, 0.04),
                );
                s.pendenza = c.tra(0.32, 0.45);
                s.gronda = c.tra(0.7, 1.0);
                s.sporto = c.tra(0.5, 0.9);
                s.telaio = lineare(*c.scegli(&[0xf2f1ec, 0x5b4030, 0x3c4146, 0xefeeea]));
                s.disordine = 0.35;
                if s.tetto == FormaTetto::Piatto {
                    // casa bianca recente
                    let t = *c.scegli(&[0xf0efea, 0xe4e2dc, 0xd2cdc3, 0xf2ece0]);
                    s.muro = Vernice::nuova(Strato::IntonacoLiscio)
                        .colore(varia(t, 0.0, 0.0, c.tra(-0.03, 0.02)))
                        .modo(Modo::Muro)
                        .seme(seme)
                        .extra([60, 0, 0, 0]);
                    s.finestra = [c.tra(2.0, 2.8), 1.7, 0.6];
                    s.oscuri = Oscuri::Tapparelle;
                    s.eta = 0.2;
                }
                if c.capita(0.18) {
                    s.terra = Some(Vernice::nuova(Strato::MuroSasso).modo(Modo::Muro));
                }
            }
            Famiglia::Condominio => {
                let t = if c.capita(0.72) {
                    *c.scegli(&[
                        0xefece4, 0xe3ddd0, 0xd8cfbf, 0xe9dcc0, 0xcfd3d2, 0xf4f3ef, 0xf1efe8,
                        0xd9dcdc, 0xc3c7c4, 0xd6cdd0, 0xc9d4cc, 0xdcc9b4,
                    ])
                } else {
                    *c.scegli(p.colori.muri())
                };
                s.muro = Vernice::nuova(intonaco(c))
                    .colore(tinta(c, t, eta * 0.4))
                    .modo(Modo::Muro)
                    .seme(seme)
                    .extra([(eta * 255.0) as u8, 0, 0, 0]);
                s.rilievi = Vernice::nuova(Strato::Cemento).colore(varia(
                    0xc9c5bb,
                    0.0,
                    0.0,
                    c.tra(-0.08, 0.05),
                ));
                s.finestra = [c.tra(1.3, 1.7), 1.4, 0.92];
                s.passo = c.tra(3.6, 4.4);
                s.alto_terra = c.tra(2.9, 3.4);
                s.alto_piano = c.tra(2.78, 2.95);
                s.oscuri = Oscuri::Tapparelle;
                s.balconi = match c.intero(5) {
                    0 | 1 => Balconi::Ringhiera,
                    2 | 3 => Balconi::Pieno,
                    _ => Balconi::Logge,
                };
                s.quanti_balconi = c.tra(0.6, 1.0);
                // sotto i cinque piani metà dei condomini ticinesi ha il tetto a padiglione
                s.tetto = if e.tegole || i.area < 520.0 && i.alta < 18.0 && c.capita(0.55) {
                    FormaTetto::Padiglione
                } else {
                    FormaTetto::Piatto
                };
                s.pendenza = c.tra(0.3, 0.4);
                s.coperto = Strato::TegolePiane;
                s.telaio = lineare(*c.scegli(&[0xf0efeb, 0x4a4d50, 0x6a5442, 0xe6e6e2]));
                s.negozi = i.zona == 3 || i.zona == 2;
                s.disordine = 0.05;
                s.marcapiano = c.capita(0.35);
                // cinque modi di comporre: pannelli tra le finestre, attico e piano terra di un altro colore
                let accento = *c.scegli(&[
                    0x9c5a3c, 0x6f7f86, 0xb99a62, 0x7c6a58, 0x8a9a84, 0x4f5a62, 0xc4b49a,
                ]);
                let intonaco = |k: f32| {
                    Vernice::nuova(Strato::IntonacoLiscio)
                        .colore(varia(accento, 0.0, 0.0, k))
                        .modo(Modo::Muro)
                        .seme(seme)
                        .extra([80, 0, 0, 0])
                };
                match c.intero(5) {
                    0 => s.pannelli = Some(intonaco(0.0)),
                    1 => {
                        s.pannelli = Some(
                            Vernice::nuova(Strato::Cemento).colore(varia(0x9a968c, 0.0, 0.0, 0.0)),
                        );
                        s.attico = Some(intonaco(0.05));
                    }
                    2 => s.attico = Some(intonaco(0.0)),
                    3 => {
                        s.terra = Some(
                            Vernice::nuova(Strato::Mattoni)
                                .modo(Modo::Muro)
                                .seme(seme)
                                .extra([80, 0, 0, 0]),
                        )
                    }
                    _ => s.terra = Some(intonaco(-0.08)),
                }
            }
            Famiglia::Uffici => {
                let t = *c.scegli(&[0xd3d8da, 0xe3e1d8, 0xb9bfc2, 0xe8e6e0, 0xa8a49a]);
                s.muro = Vernice::nuova(if c.capita(0.6) {
                    Strato::Cemento
                } else {
                    Strato::IntonacoLiscio
                })
                .colore(varia(t, 0.0, 0.0, c.tra(-0.04, 0.03)))
                .modo(Modo::Muro)
                .seme(seme)
                .extra([50, 0, 0, 0]);
                s.finestra = [c.tra(2.4, 3.4), 1.75, 0.85];
                s.passo = s.finestra[0] + c.tra(0.25, 0.9);
                s.alto_terra = 3.8;
                s.alto_piano = 3.3;
                s.oscuri = Oscuri::Nessuno;
                s.tetto = FormaTetto::Piatto;
                s.telaio = lineare(*c.scegli(&[0x3a3e42, 0x9aa0a4, 0x55483c]));
                s.negozi = true;
                s.disordine = 0.0;
                s.zoccolo_alto = 0.3;
            }
            Famiglia::Capannone => {
                let t = *c.scegli(&[0xe2e3df, 0xc6cccf, 0xb4c0c6, 0xdadccf, 0xddd0bb, 0x9fa8ab]);
                s.muro = Vernice::nuova(if c.capita(0.6) {
                    Strato::Lamiera
                } else {
                    Strato::Cemento
                })
                .colore(varia(t, 0.0, 0.0, c.tra(-0.05, 0.02)))
                .modo(Modo::Muro)
                .seme(seme)
                .extra([110, 0, 0, 0]);
                s.finestra = [c.tra(2.2, 3.6), 1.1, 0.0];
                s.passo = c.tra(4.5, 6.0);
                s.alto_terra = i.alta.max(3.5);
                s.alto_piano = 4.0;
                s.oscuri = Oscuri::Nessuno;
                s.tetto = FormaTetto::Piatto;
                s.zoccolo_alto = 0.9;
                s.telaio = lineare(0x8a8f92);
                s.porta = lineare(*c.scegli(&[0x5a7486, 0x8a3b32, 0x6a7074, 0x3f5a48, 0xc9c9c2]));
                s.disordine = 0.0;
            }
            Famiglia::Rustico => {
                let sasso = e.stile != 2;
                s.muro = if sasso {
                    let l = c.tra(0.86, 1.12);
                    let k = c.tra(-0.03, 0.04);
                    Vernice::nuova(if c.capita(0.7) {
                        Strato::MuroRustico
                    } else {
                        Strato::MuroSasso
                    })
                    .tinta([l + k, l, l - k])
                    .modo(Modo::Muro)
                    .seme(seme)
                    .extra([255, 0, 0, 0])
                } else {
                    let t =
                        *c.scegli(&[0xf1ead8, 0xe9e2d0, 0xf3efe6, 0xe6d9bd, 0xddd3bf, 0xefe3c6]);
                    Vernice::nuova(Strato::IntonacoVecchio)
                        .colore(tinta(c, t, eta * 0.6))
                        .modo(Modo::Muro)
                        .seme(seme)
                        .extra([(eta * 255.0) as u8, 0, 0, 0])
                };
                s.zoccolo = Vernice::nuova(Strato::MuroSasso).modo(Modo::Muro);
                s.zoccolo_alto = if sasso { 0.0 } else { c.tra(0.4, 0.9) };
                // il bordo bianco di calce attorno alle finestre
                s.cornici = (!sasso || c.capita(0.55)).then_some((0.14, 0.012));
                s.rilievi = Vernice::nuova(Strato::IntonacoVecchio).esa(0xeeeae0);
                s.finestra = if sasso {
                    [0.62, 0.8, 1.0]
                } else {
                    [0.8, 1.1, 0.95]
                };
                s.passo = c.tra(2.4, 3.4);
                s.alto_terra = 2.4;
                s.alto_piano = 2.4;
                s.oscuri = if !sasso || c.capita(0.3) {
                    Oscuri::Persiane
                } else {
                    Oscuri::Nessuno
                };
                s.colore_oscuri = lineare(*c.scegli(&[0x5a3b28, 0x6b4a32, 0x3f5a42, 0x4a3426]));
                s.balconi = Balconi::Legno;
                s.quanti_balconi = if sasso { 0.12 } else { 0.35 };
                s.tetto = if e.forma_tetto == 4 {
                    FormaTetto::UnaFalda
                } else {
                    FormaTetto::DueFalde
                };
                s.coperto = if !sasso && c.capita(0.12) {
                    Strato::Coppi
                } else {
                    Strato::Piode
                };
                s.colore_tetto = varia(0x77746e, 0.0, 0.0, c.tra(-0.06, 0.06));
                s.pendenza = c.tra(0.56, 0.76);
                s.gronda = 0.35;
                s.sporto = 0.25;
                s.telaio = lineare(*c.scegli(&[0x5b4030, 0x6b4a32, 0xe8e4da]));
                s.disordine = 0.6;
            }
            Famiglia::Rudere => {
                s.muro = Vernice::nuova(Strato::MuroRustico)
                    .modo(Modo::Muro)
                    .seme(seme)
                    .extra([255, 0, 0, 0]);
                s.zoccolo_alto = 0.0;
                s.oscuri = Oscuri::Nessuno;
            }
            Famiglia::Chiesa | Famiglia::Campanile => {
                let rustica = i.quota > 500.0 || famiglia == Famiglia::Campanile && c.capita(0.4);
                let t = *c.scegli(&[0xf0e8d6, 0xe9dcc0, 0xf3eee2, 0xe8d2a8]);
                s.muro = if rustica && famiglia == Famiglia::Campanile {
                    Vernice::nuova(Strato::MuroSasso)
                        .modo(Modo::Muro)
                        .seme(seme)
                        .extra([220, 0, 0, 0])
                } else {
                    Vernice::nuova(Strato::IntonacoVecchio)
                        .colore(tinta(c, t, eta * 0.3))
                        .modo(Modo::Muro)
                        .seme(seme)
                        .extra([(eta * 255.0) as u8, 0, 0, 0])
                };
                s.zoccolo = pietra.modo(Modo::Muro);
                s.zoccolo_alto = 0.9;
                s.cornici = Some((0.18, 0.05));
                s.cornicione = true;
                s.oscuri = Oscuri::Nessuno;
                s.tetto = FormaTetto::DueFalde;
                s.coperto = if i.quota > 500.0 {
                    Strato::Piode
                } else {
                    Strato::Coppi
                };
                s.colore_tetto = if i.quota > 500.0 {
                    varia(0x77746e, 0.0, 0.0, 0.0)
                } else {
                    coppi()
                };
                s.pendenza = 0.5;
                s.gronda = 0.45;
            }
            Famiglia::Garage => {
                s.finestra = [0.7, 0.6, 1.4];
                s.passo = 3.2;
                s.oscuri = Oscuri::Nessuno;
                s.tetto = if e.tegole || c.capita(0.55) {
                    FormaTetto::DueFalde
                } else {
                    FormaTetto::Piatto
                };
                s.gronda = 0.3;
                s.sporto = 0.2;
                s.pendenza = 0.35;
                s.zoccolo_alto = 0.25;
                s.porta = lineare(*c.scegli(&[0xe6e4de, 0x7a5a42, 0x8f9598, 0x4c5a48, 0xc8c4b8]));
            }
        }
        // in alto e nelle valli di pietra i tetti sono di piode
        if matches!(famiglia, Famiglia::Paese)
            && (i.quota > 600.0 || p.colori == Colori::Pietra && c.capita(0.4))
        {
            s.coperto = Strato::Piode;
            s.colore_tetto = varia(0x77746e, 0.0, 0.0, c.tra(-0.06, 0.06));
            s.pendenza = c.tra(0.55, 0.7);
        }
        // quello che si sa davvero vince
        if e.misurato {
            s.tetto = if e.alzata <= 0.0 {
                FormaTetto::Piatto
            } else if s.tetto == FormaTetto::Piatto {
                FormaTetto::Padiglione
            } else {
                s.tetto
            };
        }
        s.tetto = match e.forma_tetto {
            1 => FormaTetto::DueFalde,
            2 => FormaTetto::Padiglione,
            3 => FormaTetto::Piatto,
            4 => FormaTetto::UnaFalda,
            _ => s.tetto,
        };
        if e.colore_tetto != 0 {
            // il colore viene dalla foto aerea, che è scura per le ombre: si tiene la tinta e si porta a una luce credibile
            let v = lineare(e.colore_tetto);
            let l = v[0] * 0.3 + v[1] * 0.6 + v[2] * 0.1;
            // la ghiaia chiara delle foto è bruciata dal sole
            s.colore_piatto = v.map(|x| x * l.clamp(0.13, 0.32) / l.max(0.02));
            let voluta = (l * 0.75).clamp(0.09, 0.24);
            // un po' meno saturo della foto, che ha i colori forzati
            s.colore_tetto = v.map(|x| (x * 0.8 + l * 0.2) * voluta / l.max(0.02));
            let rosso = v[0] > v[2] * 1.25;
            if s.tetto != FormaTetto::Piatto {
                s.coperto = if rosso {
                    Strato::Coppi
                } else if famiglia == Famiglia::Palazzo && l < 0.2 {
                    Strato::Piode
                } else {
                    Strato::TegolePiane
                };
            }
        }
        s
    }
}

#[cfg(test)]
mod prove {
    use super::super::luoghi::Paesi;
    use super::*;

    #[test]
    fn stessa_casa_stesso_stile_e_famiglie_varie() {
        let paesi = Paesi::nuovi(&[]);
        let p = paesi.qui(0.0, 0.0);
        let mut trovate = std::collections::HashSet::new();
        for id in 0..600u64 {
            let e = Edificio {
                id,
                tegole: id.is_multiple_of(3),
                ..Default::default()
            };
            let i = Indizi {
                area: 60.0 + (id % 9) as f32 * 90.0,
                alta: 4.0 + (id % 7) as f32 * 2.5,
                densita: 0.2,
                zona: (id % 5) as u8,
                quota: 220.0,
            };
            let (a, b) = (Stile::di(&e, &i, p), Stile::di(&e, &i, p));
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
            trovate.insert(a.famiglia);
        }
        assert!(trovate.len() >= 7, "{trovate:?}");
    }
}
