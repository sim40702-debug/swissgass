//! I monumenti di Locarno. Pianta e quote sono quelle dei dati; qui si sa che cosa sono: si scelgono materiali, aperture
//! e i volumi che la pianta non dice (torri, merli, logge, guglie). Forme generali, non copie di fotografie.

use super::casa::{Casa, Uscita};
use super::facciata::{Apertura, Arco, Facciata, Piano, Tipo, base_apertura, seme_finestra};
use super::guscio::{Guscio, Modo, SENZA_DIETRO, TUTTE, Telaio, Vernice};
use super::luoghi::varia;
use super::pianta::{Lato, Pianta};
use super::stile::{Balconi, Famiglia, FormaTetto, Oscuri, Stile};
use super::tetto::Livello;
use crate::forma::lineare;
use crate::strato::Strato;
use glam::{DVec2, Vec2, Vec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::Edificio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Monumento {
    CastelloVisconteo,
    /// Chiesa della Madonna del Sasso, su un'alta sostruzione.
    Santuario,
    ConventoSasso,
    CampanileSasso,
    TorreComune,
    SantAntonio,
    CampanileSantAntonio,
    SanFrancesco,
    /// La sala vicino al lungolago.
    Teatro,
}

/// Centro della pianta (coordinate del gioco) e nome.
const POSTI: [([f64; 2], Monumento); 9] = [
    ([620.6, 162.0], Monumento::CastelloVisconteo),
    ([660.7, -648.6], Monumento::Santuario),
    ([615.4, -670.3], Monumento::ConventoSasso),
    ([661.9, -647.4], Monumento::CampanileSasso),
    ([714.8, -17.4], Monumento::TorreComune),
    ([446.0, -42.0], Monumento::SantAntonio),
    ([449.9, -54.0], Monumento::CampanileSantAntonio),
    ([506.6, 167.4], Monumento::SanFrancesco),
    ([1063.8, -24.7], Monumento::Teatro),
];

/// Riconosce un monumento dal centro del rettangolo della sua pianta. Le torri sono piccole: si guarda anche l'area.
pub fn riconosci(centro: DVec2, area: f32) -> Option<Monumento> {
    POSTI
        .iter()
        .filter(|(_, m)| {
            let torre = matches!(
                m,
                Monumento::CampanileSasso
                    | Monumento::TorreComune
                    | Monumento::CampanileSantAntonio
            );
            torre == (area < 80.0)
        })
        .map(|(p, m)| (DVec2::from(*p).distance(centro), *m))
        .filter(|v| v.0 < 5.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|v| v.1)
}

/// Edifici che nei dati mancano. La Collegiata di Sant'Antonio era stata tolta perché la linea di Via Borghese le passa
/// troppo vicino: qui la sua pianta vera è accorciata di un paio di metri da quella parte.
pub fn aggiunti(id: IdTassello) -> Vec<Edificio> {
    if id != IdTassello::new(0, -1) {
        return Vec::new();
    }
    let p: [[f64; 2]; 12] = [
        [417.0, -52.2],
        [415.0, -50.4],
        [413.0, -48.7],
        [415.3, -30.1],
        [417.6, -30.4],
        [418.1, -26.9],
        [455.7, -31.7],
        [455.4, -34.2],
        [477.8, -37.1],
        [475.6, -54.4],
        [454.0, -54.4],
        [421.0, -52.6],
    ];
    let (ax, az) = id.angolo();
    vec![Edificio {
        id: 0x5a47_a470_0000_0001,
        contorno: p
            .iter()
            .map(|q| {
                [
                    ((q[0] - ax) * 100.0).round() as i32,
                    ((q[1] - az) * 100.0).round() as i32,
                ]
            })
            .collect(),
        base: 211.8,
        cima: 227.0,
        alzata: 6.0,
        colore_tetto: 0x9a7460,
        tegole: true,
        genere: 1,
        misurato: true,
        ..Default::default()
    }]
}

/// Materiali e misure del monumento al posto di quelli scelti a caso.
pub fn vesti(s: &mut Stile, m: Monumento) {
    let seme = s.muro.seme;
    let intonaco = |c: u32, eta: u8| {
        Vernice::nuova(Strato::IntonacoRuvido)
            .colore(lineare(c))
            .modo(Modo::Muro)
            .seme(seme)
            .extra([eta, 0, 0, 0])
    };
    let sasso = Vernice::nuova(Strato::MuroRustico)
        .tinta([1.02, 0.98, 0.9])
        .modo(Modo::Muro)
        .seme(seme)
        .extra([210, 0, 0, 0]);
    let bianco = Vernice::nuova(Strato::IntonacoLiscio).esa(0xf0ead8);
    s.oscuri = Oscuri::Nessuno;
    s.balconi = Balconi::Nessuno;
    s.negozi = false;
    s.terra = None;
    s.attico = None;
    s.pannelli = None;
    s.marcapiano = false;
    s.cantonali = false;
    s.cornicione = true;
    s.rilievi = bianco;
    s.cornici = Some((0.16, 0.05));
    s.travetti = false;
    s.coperto = Strato::Coppi;
    s.colore_tetto = varia(0x94604a, 0.0, -0.05, 0.0);
    s.zoccolo = Vernice::nuova(Strato::Granito).per(0.85).modo(Modo::Muro);
    s.telaio = lineare(0x4a3a2c);
    let muro = match m {
        Monumento::CastelloVisconteo => {
            s.famiglia = Famiglia::Rustico;
            s.cornicione = false;
            s.cornici = Some((0.15, 0.03));
            s.rilievi = Vernice::nuova(Strato::Granito).per(0.95);
            s.gronda = 0.5;
            s.travetti = true;
            sasso
        }
        Monumento::TorreComune => {
            s.cornici = Some((0.16, 0.04));
            s.rilievi = Vernice::nuova(Strato::Granito).per(0.95);
            sasso
        }
        Monumento::Santuario | Monumento::ConventoSasso => {
            s.famiglia = Famiglia::Chiesa;
            s.terra = (m == Monumento::Santuario).then_some(sasso);
            s.cantonali = true;
            s.tetto = FormaTetto::Padiglione;
            intonaco(0xe6b35c, 90)
        }
        Monumento::CampanileSasso => {
            s.cantonali = true;
            s.coperto = Strato::Metallo;
            s.colore_tetto = lineare(0x5c8a74);
            intonaco(0xe8b862, 80)
        }
        Monumento::SantAntonio => {
            s.cantonali = true;
            intonaco(0xefe2c4, 110)
        }
        Monumento::CampanileSantAntonio => {
            s.cantonali = true;
            s.coperto = Strato::Metallo;
            s.colore_tetto = lineare(0x5a7f6e);
            intonaco(0xe9d9b6, 130)
        }
        Monumento::SanFrancesco => {
            s.coperto = Strato::Piode;
            s.colore_tetto = lineare(0x8a857c);
            intonaco(0xddcfb0, 190)
        }
        Monumento::Teatro => {
            s.famiglia = Famiglia::Uffici;
            s.cantonali = true;
            s.cornici = Some((0.2, 0.06));
            intonaco(0xf0dcae, 50)
        }
    };
    s.muro = muro;
    s.tinta_muro = lineare(0xe6c890);
}

/// Aperture di un lato; `false` se vanno bene quelle normali della famiglia.
pub fn componi(
    m: Monumento,
    l: &Lato,
    f: &mut Facciata,
    piani: &[Piano],
    cima: f32,
    ingresso: bool,
) -> bool {
    let terra = l.terra_max();
    let libera = |f: &Facciata, a: &Apertura| {
        a.s[0] > 0.3
            && a.s[1] < l.l - 0.3
            && a.y[0] > l.terra(a.s[0]).max(l.terra(a.s[1])) - 0.4
            && a.y[1] < cima - 0.2
            && l.copertura(a.s[0], a.s[1]) < a.y[0]
            && f.aperture.iter().all(|b| {
                b.s[0] > a.s[1] + 0.1
                    || b.s[1] < a.s[0] - 0.1
                    || b.y[0] > a.y[1] + 0.05
                    || b.y[1] < a.y[0] - 0.05
            })
    };
    let metti = |f: &mut Facciata,
                     s: f32,
                     largo: f32,
                     y: [f32; 2],
                     tipo: Tipo,
                     arco: Arco,
                     fondo: f32,
                     cornice: f32| {
        let mut a = base_apertura([s - largo / 2.0, s + largo / 2.0], y, tipo);
        a.arco = arco;
        a.fondo = fondo;
        a.cornice = cornice;
        a.pavimento = y[0] - 0.9;
        a.seme = seme_finestra(f.seme, (s * 1.3) as u32, (y[0] - terra).max(0.0) as u32);
        if libera(f, &a) {
            f.aperture.push(a);
        }
    };
    match m {
        Monumento::CastelloVisconteo => {
            if ingresso {
                metti(
                    f,
                    l.l / 2.0,
                    2.6,
                    [l.terra(l.l / 2.0) + 0.05, terra + 3.7],
                    Tipo::Portone,
                    Arco::Tondo,
                    0.7,
                    0.3,
                );
            }
            let n = (l.l / 4.6).floor() as usize;
            f.campate = n as u8;
            for k in 0..n {
                let s = l.l * (k as f32 + 0.5) / n as f32;
                // in basso feritoie, in mezzo finestrelle, in alto finestre ad arco
                metti(
                    f,
                    s,
                    0.16,
                    [terra + 1.8, terra + 3.0],
                    Tipo::Cieca,
                    Arco::No,
                    0.35,
                    0.0,
                );
                if !(k + f.lato).is_multiple_of(3) {
                    metti(
                        f,
                        s,
                        0.75,
                        [terra + 5.2, terra + 6.5],
                        Tipo::Piccola,
                        Arco::No,
                        0.4,
                        0.15,
                    );
                }
                metti(
                    f,
                    s,
                    1.05,
                    [cima - 4.6, cima - 2.6],
                    Tipo::Finestra,
                    Arco::Tondo,
                    0.4,
                    0.17,
                );
            }
            true
        }
        Monumento::Santuario => {
            // sostruzione con grandi archi ciechi, loggia verso il lago, finestre alte
            let base = (cima - 12.5).max(terra + 1.0);
            let n = (l.l / 3.9).floor() as usize;
            f.fasce = vec![l.terra_min() - 0.7, base, base + 5.2];
            f.campate = n as u8;
            let lago = l.n.y > 0.15;
            for k in 0..n {
                let s = l.l * (k as f32 + 0.5) / n as f32;
                if base - terra > 5.0 {
                    metti(
                        f,
                        s,
                        2.5,
                        [base - (base - terra).min(9.5) + 0.4, base - 1.1],
                        Tipo::Cieca,
                        Arco::Tondo,
                        0.55,
                        0.0,
                    );
                }
                if lago {
                    metti(
                        f,
                        s,
                        2.5,
                        [base + 0.3, base + 4.4],
                        Tipo::Loggia,
                        Arco::Tondo,
                        1.3,
                        0.2,
                    );
                } else {
                    metti(
                        f,
                        s,
                        1.2,
                        [base + 1.2, base + 3.4],
                        Tipo::Finestra,
                        Arco::No,
                        0.3,
                        0.16,
                    );
                }
                metti(
                    f,
                    s,
                    1.1,
                    [cima - 5.4, cima - 2.4],
                    Tipo::Vetrata,
                    Arco::Tondo,
                    0.35,
                    0.18,
                );
            }
            true
        }
        Monumento::ConventoSasso => {
            let n = (l.l / 2.9).floor() as usize;
            f.campate = n as u8;
            for p in piani {
                for k in 0..n {
                    let s = l.l * (k as f32 + 0.5) / n as f32;
                    let alto = Some(p.numero) == piani.last().map(|p| p.numero);
                    if alto && l.n.y > 0.15 {
                        metti(
                            f,
                            s,
                            1.9,
                            [p.y[0] + 0.1, p.y[1] - 0.5],
                            Tipo::Loggia,
                            Arco::Tondo,
                            1.3,
                            0.14,
                        );
                    } else {
                        metti(
                            f,
                            s,
                            0.85,
                            [p.y[0] + 0.95, p.y[0] + 2.25],
                            Tipo::Finestra,
                            Arco::No,
                            0.28,
                            0.12,
                        );
                    }
                }
            }
            true
        }
        Monumento::Teatro => {
            // atrio a grandi archi vetrati, occhi in alto
            let n = (l.l / 5.2).floor() as usize;
            f.campate = n as u8;
            for k in 0..n {
                let s = l.l * (k as f32 + 0.5) / n as f32;
                metti(
                    f,
                    s,
                    3.0,
                    [l.terra(s).max(terra - 0.3) + 0.1, cima - 1.2],
                    Tipo::Ufficio,
                    Arco::Tondo,
                    0.4,
                    0.22,
                );
            }
            true
        }
        _ => false,
    }
}

/// Volumi in più: torri, merli, orologi, guglie, scarpate.
pub fn volumi(m: Monumento, casa: &Casa, liv: Livello, out: &mut Uscita) {
    let g = &mut out.muri;
    let st = &casa.stile;
    let terra = casa.pianta.terra[0] - 0.8;
    match m {
        Monumento::CastelloVisconteo => {
            // la torre rotonda sta dove la pianta gira in tondo: il punto con più lati corti attorno
            if let Some((c, r)) = tondo(&casa.pianta) {
                torre(
                    g,
                    c,
                    r + 0.05,
                    18,
                    [terra, casa.cima + 5.0],
                    &st.muro,
                    true,
                    liv,
                );
                feritoie(g, c, r + 0.08, casa.cima, liv);
            }
            // il mastio quadrato sulla testata più lontana dalla torre
            let da = tondo(&casa.pianta).map_or(casa.pianta.centro, |v| v.0);
            let lontano = casa
                .pianta
                .lati
                .iter()
                .filter(|l| l.convesso[0])
                .map(|l| l.a)
                .max_by(|a, b| a.distance(da).total_cmp(&b.distance(da)));
            if let Some(q) = lontano {
                let c = q + (casa.pianta.centro - q).normalize_or(Vec2::X) * 6.2;
                quadrata(
                    g,
                    c,
                    casa.pianta.asse,
                    3.7,
                    [casa.cima - 2.0, casa.cima + 7.5],
                    &st.muro,
                    true,
                    liv,
                );
                feritoie(g, c, 3.9, casa.cima + 3.6, liv);
            }
            if liv == Livello::Vicino {
                scarpa(casa, g);
            }
        }
        Monumento::TorreComune => {
            let c = casa.pianta.centro;
            let r = casa.pianta.mezzi.y;
            merli_quadri(g, c, casa.pianta.asse, r + 0.12, casa.cima, &st.muro, liv);
            orologi(casa, g, casa.cima - 6.4, r * 0.36, liv);
            // la campana sul castelletto di ferro
            if liv == Livello::Vicino {
                let ferro = Vernice::nuova(Strato::Metallo).esa(0x3a3632);
                let (u, w) = (
                    Vec3::new(casa.pianta.asse.x, 0.0, casa.pianta.asse.y),
                    Vec3::Y,
                );
                let z = u.cross(w);
                let o = Vec3::new(c.x, casa.cima, c.y);
                for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    g.tubo(
                        o + u * a + z * b,
                        o + u * (a * 0.35) + z * (b * 0.35) + w * 2.6,
                        0.05,
                        4,
                        &ferro,
                        0.9,
                    );
                }
                let bronzo = Vernice::nuova(Strato::Metallo).esa(0x6b5a34);
                g.tubo(o + w * 1.2, o + w * 1.9, 0.5, 10, &bronzo, 0.7);
                g.tubo(o + w * 1.9, o + w * 2.2, 0.28, 8, &bronzo, 0.7);
            }
        }
        Monumento::CampanileSantAntonio => orologi(casa, g, casa.cima - 6.6, 1.25, liv),
        Monumento::SantAntonio => {
            // il tiburio sopra la crociera, basso e ottagonale
            let c = casa.pianta.centro + casa.pianta.asse * (casa.pianta.mezzi.x * 0.32);
            let y = casa.cima + 3.0;
            torre(g, c, 5.4, 8, [y, y + 4.4], &st.muro, false, liv);
            cono(g, c, 5.9, 8, y + 4.4, 2.6, &casa.copertura().sopra);
            lanterna(g, c, y + 6.7, st, casa, liv);
        }
        Monumento::Teatro => {
            let _ = &g;
        }
        _ => {}
    }
}

/// Centro e raggio della parte di pianta che gira in tondo.
fn tondo(p: &Pianta) -> Option<(Vec2, f32)> {
    let corti: Vec<Vec2> = p
        .lati
        .iter()
        .filter(|l| l.l < 3.2 && l.convesso == [true, true])
        .flat_map(|l| [l.a, l.b])
        .collect();
    if corti.len() < 6 {
        return None;
    }
    let (min, max) = corti
        .iter()
        .fold((Vec2::MAX, Vec2::MIN), |a, q| (a.0.min(*q), a.1.max(*q)));
    // il raggio viene dall'altezza dell'arco, il centro sta verso il corpo della casa
    let r = ((max.y - min.y) / 2.0).max((max.x - min.x) / 2.0);
    let c = (min + max) / 2.0;
    Some((c + (p.centro - c).normalize_or(Vec2::X) * (r * 0.08), r))
}

fn anello(c: Vec2, r: f32, n: usize, k: usize) -> Vec2 {
    let a = (k as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
    // giro che, visto da fuori, va da sinistra a destra
    c + Vec2::new(a.cos(), -a.sin()) * r
}

fn parete_tra(g: &mut Guscio, a: Vec2, b: Vec2, y: [f32; 2], v: &Vernice, s: f32) {
    let l = a.distance(b);
    let p = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
    let uv = |s: f32, y: f32| Vec2::new(s, -y);
    g.quattro(
        [p(a, y[0]), p(b, y[0]), p(b, y[1]), p(a, y[1])],
        [uv(s, y[0]), uv(s + l, y[0]), uv(s + l, y[1]), uv(s, y[1])],
        v,
        [0.5, 0.5, 0.2, 0.2],
        [0.8, 0.8, 1.0, 1.0],
    );
}

/// Torre a base regolare con il parapetto (e i merli).
fn torre(
    g: &mut Guscio,
    c: Vec2,
    r: f32,
    n: usize,
    y: [f32; 2],
    v: &Vernice,
    merli: bool,
    liv: Livello,
) {
    let mut s = 0.0;
    for k in 0..n {
        let (a, b) = (anello(c, r, n, k), anello(c, r, n, k + 1));
        parete_tra(g, a, b, y, v, s);
        s += a.distance(b);
        if merli {
            // apparato a sporgere e merli
            let (e, f) = (anello(c, r + 0.35, n, k), anello(c, r + 0.35, n, k + 1));
            parete_tra(g, e, f, [y[1] - 1.1, y[1] + 0.5], v, s);
            let p = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
            g.quadro(
                [
                    p(b, y[1] - 1.45),
                    p(a, y[1] - 1.45),
                    p(e, y[1] - 1.1),
                    p(f, y[1] - 1.1),
                ]
                .map(|q| q),
                &v.per(0.7),
                0.5,
            );
            merlo(g, e, f, y[1] + 0.5, v, liv);
        }
    }
    let su: Vec<Vec3> = (0..n)
        .map(|k| anello(c, r + if merli { 0.3 } else { 0.0 }, n, k))
        .map(|q| Vec3::new(q.x, y[1], q.y))
        .collect();
    g.poligono(
        &su,
        true,
        Vec2::X,
        &Vernice::nuova(Strato::Lastre).per(0.8).modo(Modo::Tetto),
        0.8,
    );
}

/// Un merlo a coda di rondine a metà del tratto (ghibellino, come usavano i Visconti).
fn merlo(g: &mut Guscio, a: Vec2, b: Vec2, y: f32, v: &Vernice, liv: Livello) {
    if liv == Livello::Lontano {
        return;
    }
    let l = a.distance(b);
    let n = (l / 1.5).round().max(1.0) as usize;
    let u = (b - a) / l.max(1e-3);
    let fuori = Vec2::new(-u.y, u.x);
    for k in 0..n {
        let m = l * (k as f32 + 0.5) / n as f32;
        let w = (l / n as f32) * 0.3;
        let t = Telaio::nuovo(a - fuori * 0.35, u, fuori);
        t.blocco(
            g,
            [m - w, m + w],
            [y - 0.02, y + 0.75],
            [0.0, 0.35],
            v,
            TUTTE,
            0.95,
        );
        if liv == Livello::Vicino {
            t.blocco(
                g,
                [m - w, m - w * 0.35],
                [y + 0.75, y + 1.15],
                [0.0, 0.35],
                v,
                TUTTE,
                1.0,
            );
            t.blocco(
                g,
                [m + w * 0.35, m + w],
                [y + 0.75, y + 1.15],
                [0.0, 0.35],
                v,
                TUTTE,
                1.0,
            );
        }
    }
}

fn spigoli(c: Vec2, asse: Vec2, r: f32) -> [Vec2; 4] {
    let w = Vec2::new(-asse.y, asse.x);
    // orario visto dall'alto con z verso il basso: il davanti è fuori
    [
        c - asse * r + w * r,
        c + asse * r + w * r,
        c + asse * r - w * r,
        c - asse * r - w * r,
    ]
}

fn quadrata(
    g: &mut Guscio,
    c: Vec2,
    asse: Vec2,
    r: f32,
    y: [f32; 2],
    v: &Vernice,
    merli: bool,
    liv: Livello,
) {
    let p = verso_fuori(spigoli(c, asse, r));
    for k in 0..4 {
        parete_tra(g, p[k], p[(k + 1) % 4], y, v, k as f32 * r * 2.0);
    }
    let su = p.map(|q| Vec3::new(q.x, y[1], q.y));
    g.poligono(
        &su,
        true,
        asse,
        &Vernice::nuova(Strato::Lastre).per(0.8).modo(Modo::Tetto),
        0.8,
    );
    if merli {
        merli_quadri(g, c, asse, r + 0.1, y[1], v, liv);
    }
}

/// Mette i quattro spigoli nel giro in cui le pareti guardano fuori.
fn verso_fuori(p: [Vec2; 4]) -> [Vec2; 4] {
    if crate::forma::area(&p) > 0.0 {
        [p[3], p[2], p[1], p[0]]
    } else {
        p
    }
}

fn merli_quadri(g: &mut Guscio, c: Vec2, asse: Vec2, r: f32, y: f32, v: &Vernice, liv: Livello) {
    let p = verso_fuori(spigoli(c, asse, r + 0.2));
    for k in 0..4 {
        let (a, b) = (p[k], p[(k + 1) % 4]);
        let u = (b - a).normalize_or(Vec2::X);
        let t = Telaio::nuovo(a, u, Vec2::new(-u.y, u.x));
        let l = a.distance(b);
        t.blocco(g, [0.0, l], [y - 0.7, y + 0.5], [-0.35, 0.0], v, TUTTE, 0.9);
        merlo(g, a, b, y + 0.5, v, liv);
    }
}

fn feritoie(g: &mut Guscio, c: Vec2, r: f32, y: f32, liv: Livello) {
    if liv == Livello::Lontano {
        return;
    }
    let nero = Vernice::nuova(Strato::Cemento).per(0.05);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let n = Vec2::new(a.cos(), a.sin());
        let u = Vec2::new(n.y, -n.x);
        let t = Telaio::nuovo(c + n * r, u, n);
        t.piano(
            g,
            [-0.09, 0.09],
            [y, y + 1.1],
            0.02,
            &nero,
            [0.0; 2],
            [0.3; 2],
        );
    }
}

fn cono(g: &mut Guscio, c: Vec2, r: f32, n: usize, y: f32, alto: f32, v: &Vernice) {
    let cima = Vec3::new(c.x, y + alto, c.y);
    for k in 0..n {
        let (a, b) = (anello(c, r, n, k), anello(c, r, n, k + 1));
        let (a, b) = (Vec3::new(a.x, y, a.y), Vec3::new(b.x, y, b.y));
        let (w, h) = (a.distance(b), cima.distance((a + b) / 2.0));
        g.tre(
            [a, b, cima],
            [Vec2::new(0.0, h), Vec2::new(w, h), Vec2::new(w / 2.0, 0.0)],
            v,
            0.0,
            1.0,
        );
    }
}

fn lanterna(g: &mut Guscio, c: Vec2, y: f32, st: &Stile, casa: &Casa, liv: Livello) {
    torre(g, c, 0.95, 8, [y - 0.5, y + 1.7], &st.muro, false, liv);
    cono(g, c, 1.15, 8, y + 1.7, 1.0, &casa.copertura().sopra);
    if liv != Livello::Lontano {
        let ferro = Vernice::nuova(Strato::Metallo).esa(0x4a4338);
        let o = Vec3::new(c.x, y + 2.6, c.y);
        g.tubo(o, o + Vec3::Y * 1.5, 0.04, 4, &ferro, 1.0);
        g.tubo(
            o + Vec3::new(-0.35, 1.05, 0.0),
            o + Vec3::new(0.35, 1.05, 0.0),
            0.035,
            4,
            &ferro,
            1.0,
        );
    }
}

/// Un quadrante per ogni lato della torre: disco chiaro, dodici tacche, lancette.
fn orologi(casa: &Casa, g: &mut Guscio, y: f32, r: f32, liv: Livello) {
    if liv == Livello::Lontano {
        return;
    }
    let bianco = Vernice::nuova(Strato::Bianco).esa(0xf0ead8).notte(120.0);
    let nero = Vernice::nuova(Strato::Metallo).esa(0x1c1a18);
    for l in casa.pianta.lati.iter().filter(|l| l.l > 2.0) {
        let t = Telaio::nuovo(l.a, l.u, l.n);
        let m = l.l / 2.0;
        const N: usize = 16;
        let p = |r: f32, k: usize, d: f32| {
            let a = k as f32 / N as f32 * std::f32::consts::TAU;
            t.p(m + r * a.cos(), y + r * a.sin(), d)
        };
        for k in 0..N {
            g.tre(
                [t.p(m, y, 0.06), p(r, k, 0.06), p(r, k + 1, 0.06)],
                [Vec2::ZERO; 3],
                &bianco,
                0.0,
                1.0,
            );
            g.quadro(
                [
                    p(r, k, 0.09),
                    p(r * 1.12, k, 0.09),
                    p(r * 1.12, k + 1, 0.09),
                    p(r, k + 1, 0.09),
                ],
                &nero,
                0.9,
            );
        }
        if liv == Livello::Vicino {
            for h in 0..12 {
                let a = h as f32 / 12.0 * std::f32::consts::TAU;
                let (x, z) = (m + r * 0.84 * a.cos(), y + r * 0.84 * a.sin());
                t.piano(
                    g,
                    [x - 0.03, x + 0.03],
                    [z - 0.07, z + 0.07],
                    0.07,
                    &nero,
                    [0.0; 2],
                    [1.0; 2],
                );
            }
        }
        // le dieci e dieci
        for (a, k) in [(2.6f32, 0.5), (0.55, 0.75)] {
            let d = Vec2::new(a.cos(), a.sin());
            let n = Vec2::new(-d.y, d.x) * 0.035;
            let q = |s: Vec2| t.p(m + s.x, y + s.y, 0.08);
            let e = d * (r * k);
            g.quadro([q(-n), q(e - n), q(e + n), q(n)], &nero, 1.0);
        }
    }
}

/// Muro a scarpa ai piedi del castello.
fn scarpa(casa: &Casa, g: &mut Guscio) {
    let v = casa.stile.muro;
    for f in casa.facciate.iter().filter(|f| f.indietro == 0.0) {
        let l = &casa.pianta.lati[f.lato];
        if l.l < 3.0 || casa.ingresso == Some(f.lato) || l.attaccato(l.terra_max() + 1.0) > 0.1 {
            continue;
        }
        let t = Telaio::nuovo(l.a, l.u, l.n);
        let (y0, y1) = (l.terra_min() - 0.6, l.terra_max() + 1.6);
        let q = [
            t.p(0.0, y0, 0.5),
            t.p(l.l, y0, 0.5),
            t.p(l.l, y1, 0.0),
            t.p(0.0, y1, 0.0),
        ];
        g.quattro(
            q,
            [
                Vec2::new(0.0, -y0),
                Vec2::new(l.l, -y0),
                Vec2::new(l.l, -y1),
                Vec2::new(0.0, -y1),
            ],
            &v,
            [0.9, 0.9, 0.4, 0.4],
            [0.7, 0.7, 1.0, 1.0],
        );
    }
    let _ = SENZA_DIETRO;
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn si_riconoscono_e_non_si_confondono() {
        assert_eq!(
            riconosci(DVec2::new(621.0, 161.0), 775.0),
            Some(Monumento::CastelloVisconteo)
        );
        // la torre sta dentro la casa accanto: conta l'area
        assert_eq!(
            riconosci(DVec2::new(715.0, -17.0), 37.0),
            Some(Monumento::TorreComune)
        );
        assert_eq!(riconosci(DVec2::new(715.0, -17.0), 345.0), None);
        assert_eq!(riconosci(DVec2::new(900.0, 900.0), 300.0), None);
    }

    #[test]
    fn la_collegiata_torna_al_suo_posto() {
        let v = aggiunti(IdTassello::new(0, -1));
        assert_eq!(v.len(), 1);
        assert!(aggiunti(IdTassello::new(1, 0)).is_empty());
        // tutta dentro il tassello
        assert!(
            v[0].contorno
                .iter()
                .all(|p| p.iter().all(|c| (0..50_000).contains(c)))
        );
    }
}
