//! Dove cresce ogni pianta: boschi secondo quota, versante e densità vera; alberi mappati; giardini, viali e siepi nei
//! paesi; sottobosco, sassi ed erba vicino a chi gioca. Le regole di partenza sono quelle della 0.18.0
//! (`alberi.js`, `natura_bosco.js`, `luoghi.js`). Stesso posto, stessa pianta: tutto nasce dalle coordinate.

use crate::magazzino::{Magazzino, TasselloVivo, su_maglia};
use bevy::math::{DVec2, DVec3, Vec2, Vec3, Vec3Swizzles};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{MASCHERA_LATO, Regione, TipoStrada};
use sg_forme::acque::RUSCELLO;
use sg_forme::caso::Caso;
use sg_forme::edifici::attacco::{FITTO, SELCIATO};
use sg_forme::piante::Specie;
use sg_forme::rete::{Rete, sul_segmento};
use sg_grafica::comune::rumore_qui;
use sg_grafica::verde::{Famiglia, Istanza, Macchia, Mazzo};
use std::sync::Arc;

/// Lato delle celle del sottobosco e dell'erba (m).
pub const LATO_SOTTO: f64 = 64.0;
pub const LATO_ERBA: f64 = 32.0;
/// Lato dei riquadri delle macchie lontane (m): 8 x 8 blocchi al massimo.
pub const LATO_MACCHIE: f64 = 500.0;

/// Carattere del verde di un paese: palme e alberi (0-1), da `luoghi.js`.
const PAESI: &[(&str, f32, f32)] = &[
    ("locarno", 0.55, 0.6),
    ("muralto", 0.5, 0.6),
    ("ascona", 0.75, 0.75),
    ("minusio", 0.3, 0.7),
    ("tenero", 0.1, 0.45),
    ("tenero-contra", 0.1, 0.45),
    ("gordola", 0.1, 0.55),
    ("losone", 0.15, 0.7),
    ("ponte brolla", 0.0, 0.4),
    ("tegna", 0.0, 0.4),
    ("mendrisio", 0.1, 0.5),
    ("chiasso", 0.1, 0.4),
    ("giubiasco", 0.05, 0.45),
    ("biasca", 0.0, 0.4),
    ("airolo", 0.0, 0.3),
    ("faido", 0.0, 0.35),
    ("morcote", 0.8, 0.7),
    ("gandria", 0.5, 0.6),
    ("paradiso", 0.65, 0.55),
    ("orselina", 0.4, 0.75),
    ("brione sopra minusio", 0.05, 0.6),
    ("cugnasco", 0.0, 0.5),
    ("magadino", 0.3, 0.6),
    ("vira", 0.35, 0.6),
    ("intragna", 0.0, 0.4),
    ("cavigliano", 0.0, 0.4),
    ("verscio", 0.05, 0.5),
    ("gambarogno", 0.3, 0.6),
    ("vogorno", 0.0, 0.35),
    ("corippo", 0.0, 0.25),
    ("mergoscia", 0.0, 0.35),
    ("lavertezzo", 0.0, 0.3),
    ("brione (verzasca)", 0.0, 0.3),
    ("gerra (verzasca)", 0.0, 0.25),
    ("frasco", 0.0, 0.25),
    ("sonogno", 0.0, 0.25),
    ("avegno", 0.0, 0.4),
    ("gordevio", 0.0, 0.4),
    ("aurigeno", 0.0, 0.4),
    ("maggia", 0.0, 0.45),
    ("moghegno", 0.0, 0.4),
    ("bellinzona", 0.1, 0.5),
    ("lugano", 0.5, 0.6),
];

/// Palme e alberi di giardino nel paese più vicino.
fn carattere(r: &Regione, x: f64, z: f64) -> (f32, f32) {
    let mut m: Option<(f64, &str)> = None;
    for l in &r.localita {
        let raggio = match l.tipo.as_str() {
            "city" => 2200.0,
            "town" => 1700.0,
            "village" => 1100.0,
            _ => continue,
        };
        let d = (l.x - x).hypot(l.z - z) / raggio;
        if d < 1.6 && m.is_none_or(|q| d < q.0) {
            m = Some((d, &l.nome));
        }
    }
    let Some((_, nome)) = m else {
        return (0.0, 0.35);
    };
    let n = nome.to_lowercase();
    PAESI.iter().find(|p| p.0 == n).map_or_else(
        || {
            // come nella 0.18.0 il carattere nasce dal nome
            let h = n.bytes().fold(2_166_136_261u32, |h, b| {
                (h ^ b as u32).wrapping_mul(16_777_619)
            });
            let mut c = Caso::nuovo(h as u64);
            (c.uno() * 0.2, 0.4 + c.uno() * 0.4)
        },
        |p| (p.1, p.2),
    )
}

/// Rumore liscio ripetibile a grandi macchie (0-1), lato delle macchie in metri.
fn macchie(x: f64, z: f64, lato: f64, serie: u64) -> f32 {
    let (u, v) = (x / lato, z / lato);
    let (i, j) = (u.floor(), v.floor());
    let s = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (fx, fz) = (s(u - i), s(v - j));
    let q = |a: i64, b: i64| Caso::da_posto(i as i64 + a, j as i64 + b, serie).uno();
    let a = q(0, 0) * (1.0 - fx) + q(1, 0) * fx;
    let b = q(0, 1) * (1.0 - fx) + q(1, 1) * fx;
    a * (1.0 - fz) + b * fz
}

fn liscio(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Un pezzo di qualcosa che occupa il suolo: segmento largo, tra due quote.
struct Nastro {
    a: DVec3,
    b: DVec3,
    mezza: f64,
    /// Vale a qualunque quota (acqua, binari).
    sempre: bool,
}

/// Belvedere (x, z, raggio in metri): il ciglio della strada della Verzasca sul lago di Vogorno, vicino alla diga di Contra.
const BELVEDERI: [[f64; 3]; 3] = [
    [4600.0, -3114.0, 13.0],
    [4600.0, -3134.0, 14.0],
    [4604.0, -3154.0, 14.0],
];

/// Quanto un edificio può sporgere fuori dal suo tassello (m).
const SPORGE: f64 = 90.0;

/// Il suolo di un rettangolo, con tutto ciò che impedisce a una pianta di crescere.
struct Suolo {
    tasselli: Vec<Arc<TasselloVivo>>,
    /// Case che toccano il rettangolo: (tassello, edificio). Anche quelle dei tasselli accanto che sporgono fin qui.
    case: Vec<(usize, usize)>,
    regione: Arc<crate::magazzino::RegioneViva>,
    nastri: Vec<Nastro>,
    specchi: Vec<usize>,
    lago: f64,
}

impl Suolo {
    /// `da`-`a`: rettangolo in metri. Legge dal disco i tasselli che servono.
    fn nuovo(mag: &Magazzino, da: DVec2, a: DVec2) -> Option<Self> {
        let (i0, i1) = (
            IdTassello::che_contiene(da.x - SPORGE, da.y - SPORGE),
            IdTassello::che_contiene(a.x + SPORGE, a.y + SPORGE),
        );
        let mut tasselli = Vec::new();
        for iz in i0.iz..=i1.iz {
            for ix in i0.ix..=i1.ix {
                tasselli.extend(mag.tassello(IdTassello::new(ix, iz)));
            }
        }
        let mut case = Vec::new();
        for (i, t) in tasselli.iter().enumerate() {
            let t: &Arc<TasselloVivo> = t;
            let (x, z) = t.id.angolo();
            let (min, max) = (
                (da - DVec2::new(x, z)).as_vec2() - 6.0,
                (a - DVec2::new(x, z)).as_vec2() + 6.0,
            );
            case.extend(
                t.piante
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.max.cmpge(min).all() && e.min.cmple(max).all())
                    .map(|(k, _)| (i, k)),
            );
        }
        let regione = mag.regione_qui((da.x + a.x) * 0.5, (da.y + a.y) * 0.5)?;
        let r = &regione.regione;
        let fuori = |p: DVec2, q: DVec2, m: f64| {
            p.x.max(q.x) < da.x - m
                || p.x.min(q.x) > a.x + m
                || p.y.max(q.y) < da.y - m
                || p.y.min(q.y) > a.y + m
        };
        let mut nastri = Vec::new();
        for f in &r.fiumi {
            for w in f.punti.windows(2) {
                let (p, q) = (DVec2::from(w[0]), DVec2::from(w[1]));
                if !fuori(p, q, 30.0) {
                    nastri.push(Nastro {
                        a: p.extend(0.0).xzy(),
                        b: q.extend(0.0).xzy(),
                        // sulla riva dei ruscelli l'erba arriva fino all'acqua
                        mezza: f.larghezza as f64 * 0.5
                            + if f.larghezza < RUSCELLO { -0.75 } else { 0.4 },
                        sempre: true,
                    });
                }
            }
        }
        for f in r.ferrovie.iter().filter(|f| !f.galleria) {
            for w in f.punti.windows(2) {
                let (p, q) = (DVec3::from(w[0]), DVec3::from(w[1]));
                if !fuori(p.xz(), q.xz(), 6.0) {
                    nastri.push(Nastro {
                        a: p,
                        b: q,
                        mezza: 2.2,
                        sempre: false,
                    });
                }
            }
        }
        for s in &r.pedonali {
            for (i, w) in s.punti.windows(2).enumerate() {
                let (p, q) = (DVec3::from(w[0]), DVec3::from(w[1]));
                if !fuori(p.xz(), q.xz(), 10.0) {
                    nastri.push(Nastro {
                        a: p,
                        b: q,
                        mezza: s.larghezza_in(i) as f64 * 0.5,
                        sempre: false,
                    });
                }
            }
        }
        let specchi = r
            .specchi
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let (mut mn, mut mx) = (DVec2::MAX, DVec2::MIN);
                for p in &s.contorno {
                    mn = mn.min(DVec2::from(*p));
                    mx = mx.max(DVec2::from(*p));
                }
                !fuori(mn, mx, 2.0)
            })
            .map(|(i, _)| i)
            .collect();
        Some(Self {
            tasselli,
            case,
            lago: r.livello_lago,
            nastri,
            specchi,
            regione,
        })
    }

    fn reg(&self) -> &Regione {
        &self.regione.regione
    }
    fn rete(&self) -> &Rete {
        &self.regione.rete
    }

    fn qui(&self, x: f64, z: f64) -> Option<(&TasselloVivo, f64, f64)> {
        let id = IdTassello::che_contiene(x, z);
        let t = self.tasselli.iter().find(|t| t.id == id)?;
        let (a, b) = id.angolo();
        Some((t, x - a, z - b))
    }
    fn quota(&self, x: f64, z: f64) -> Option<f64> {
        self.qui(x, z).map(|(t, a, b)| t.dati.quote.altezza(a, b))
    }
    /// Salita verso est e verso sud (m/m).
    fn pendenza(&self, x: f64, z: f64, passo: f64) -> Vec2 {
        let Some((t, a, b)) = self.qui(x, z) else {
            return Vec2::ZERO;
        };
        let q = |x: f64, z: f64| t.dati.quote.altezza(x, z);
        Vec2::new(
            ((q(a + passo, b) - q(a - passo, b)) / (2.0 * passo)) as f32,
            ((q(a, b + passo) - q(a, b - passo)) / (2.0 * passo)) as f32,
        )
    }
    fn uso(&self, x: f64, z: f64) -> u8 {
        self.qui(x, z).map_or(0, |(t, a, b)| {
            let (c, r) = ((a / 4.0) as usize, (b / 4.0) as usize);
            t.dati.uso.get(r * MASCHERA_LATO + c).copied().unwrap_or(0)
        })
    }
    /// Quanto il prato è curato (0 da sfalcio, 1 rasato): media di quello che c'è attorno, così il confine tra due usi del
    /// suolo o tra due celle dell'abitato non diventa una linea nell'erba.
    fn cura(&self, x: f64, z: f64) -> f32 {
        const R: f64 = 10.0;
        let mut somma = 0.0;
        for (a, b) in [
            (0.0, 0.0),
            (R, 0.0),
            (-R, 0.0),
            (0.0, R),
            (0.0, -R),
            (6.0, 6.0),
            (-6.0, 6.0),
            (6.0, -6.0),
            (-6.0, -6.0),
        ] {
            let (px, pz) = (x + a, z + b);
            somma += match self.uso(px, pz) {
                1 | 3 | 4 => 1.0,
                5..=7 => {
                    // i quartieri sono celle da 80 m: si interpola
                    let l = 80.0;
                    let u = |i: f64, j: f64| self.reg().urbano.qui(px + i, pz + j).0;
                    let f = |v: f64| (((v / l - 0.5).rem_euclid(1.0)) as f32, -l * 0.5);
                    let ((fx, m), (fz, _)) =
                        (f(px - self.reg().urbano.x0), f(pz - self.reg().urbano.z0));
                    let q = (u(m, m) * (1.0 - fx) + u(-m, m) * fx) * (1.0 - fz)
                        + (u(m, -m) * (1.0 - fx) + u(-m, -m) * fx) * fz;
                    liscio(0.05, 0.15, q)
                }
                _ => 0.0,
            };
        }
        somma / 9.0
    }
    /// Bosco 0-1, interpolato.
    fn bosco(&self, x: f64, z: f64) -> f32 {
        self.qui(x, z).map_or(0.0, |(t, a, b)| {
            let n = MASCHERA_LATO as i64;
            let (u, v) = (a / 4.0 - 0.5, b / 4.0 - 0.5);
            let (i, j) = (u.floor() as i64, v.floor() as i64);
            let (fx, fz) = ((u - i as f64) as f32, (v - j as f64) as f32);
            let q = |i: i64, j: i64| {
                t.dati
                    .bosco
                    .get((j.clamp(0, n - 1) * n + i.clamp(0, n - 1)) as usize)
                    .copied()
                    .unwrap_or(0) as f32
                    / 255.0
            };
            (q(i, j) * (1.0 - fx) + q(i + 1, j) * fx) * (1.0 - fz)
                + (q(i, j + 1) * (1.0 - fx) + q(i + 1, j + 1) * fx) * fz
        })
    }
    fn edificio(&self, x: f64, z: f64, y: f64, margine: f32) -> bool {
        self.case.iter().any(|(i, k)| {
            let t = &self.tasselli[*i];
            let (a, b) = t.id.angolo();
            let p = Vec2::new((x - a) as f32, (z - b) as f32);
            let e = &t.piante[*k];
            if p.x < e.min.x - margine
                || p.x > e.max.x + margine
                || p.y < e.min.y - margine
                || p.y > e.max.y + margine
                || y > e.cima as f64
                || y < e.base as f64 - 4.0
            {
                return false;
            }
            if sg_forme::forma::dentro(&e.contorno, p) {
                return true;
            }
            margine > 0.0
                && (0..e.contorno.len()).any(|i| {
                    let (q, r) = (e.contorno[i], e.contorno[(i + 1) % e.contorno.len()]);
                    let d = r - q;
                    let t = ((p - q).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    p.distance(q + d * t) < margine
                })
        })
    }
    fn acqua(&self, x: f64, z: f64, y: f64) -> bool {
        if y < self.lago + 0.35 {
            return true;
        }
        let dentro = |c: &[[f64; 2]]| {
            let mut si = false;
            let mut j = c.len().wrapping_sub(1);
            for i in 0..c.len() {
                let (a, b) = (c[i], c[j]);
                if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0]
                {
                    si = !si;
                }
                j = i;
            }
            si
        };
        self.uso(x, z) == 10
            || self.specchi.iter().any(|i| {
                let s = &self.reg().specchi[*i];
                s.quota.is_none_or(|q| y < q + 0.5)
                    && dentro(&s.contorno)
                    && !s.buchi.iter().any(|b| dentro(b))
            })
    }
    /// Distanza dal bordo di fiumi, binari e vie pedonali (negativa = dentro).
    fn nastro(&self, x: f64, z: f64, y: f64) -> f64 {
        let p = DVec2::new(x, z);
        let mut m = f64::MAX;
        for n in &self.nastri {
            let (t, d) = sul_segmento(p, n.a, n.b);
            if d - n.mezza < m && (n.sempre || (n.a.y + (n.b.y - n.a.y) * t - y).abs() < 4.0) {
                m = d - n.mezza;
            }
        }
        m
    }
    /// Distanza dal bordo della strada più vicina (entro 16 m) e larghezza del marciapiede probabile da quella parte.
    fn strada(&self, x: f64, z: f64, y: f64) -> (f64, f64) {
        let mut m = (f64::MAX, 0.0);
        let strade = &self.reg().strade;
        let p = DVec2::new(x, z);
        self.rete().vicini(x, z, |s, i| {
            let st = &strade[s as usize];
            let (a, b) = self.rete().segmento(s, i);
            let (t, d) = sul_segmento(p, a, b);
            // sopra una galleria si pianta; all'imbocco, dove il terreno è ancora alla quota della strada, no
            if st.galleria && y - (a.y + (b.y - a.y) * t) > 5.2 {
                return;
            }
            let bordo = d - st.larghezza_in(i as usize) as f64 * 0.5;
            // un ponte alto non impedisce niente a chi sta sotto… se è basso sì
            if bordo < m.0 && (a.y + (b.y - a.y) * t - y).abs() < 6.0 {
                let urbana = matches!(
                    st.tipo,
                    TipoStrada::Principale
                        | TipoStrada::Secondaria
                        | TipoStrada::Terziaria
                        | TipoStrada::Residenziale
                        | TipoStrada::NonClassificata
                );
                let con = st.marciapiede == 2
                    || (urbana && st.marciapiede != 1 && self.reg().urbano.qui(x, z).0 >= 0.07);
                m = (bordo, if con { 2.4 } else { 0.0 });
            }
        });
        m
    }
    /// Un albero può stare qui? Ritorna la quota.
    fn libero(&self, x: f64, z: f64, dalla_strada: f64, dalla_casa: f32) -> Option<f64> {
        // punti panoramici tenuti sgombri: niente alberi davanti alla vista
        if BELVEDERI.iter().any(|b| (b[0] - x).hypot(b[1] - z) < b[2]) {
            return None;
        }
        let y = self.quota(x, z)?;
        if self.acqua(x, z, y) || self.nastro(x, z, y) < 1.6 {
            return None;
        }
        let (d, marciapiede) = self.strada(x, z, y);
        if d < dalla_strada.max(marciapiede + 0.4)
            || self.rete().in_piazza(x, z)
            || (self.edificio(x, z, y, dalla_casa) || self.edificio(x, z, y + 1.0, dalla_casa))
        {
            return None;
        }
        Some(y)
    }
}

/// Orlo attorno al tassello (m): le siepi di una strada sul confine possono cadere appena fuori.
const ORLO: f64 = 6.0;

/// Raccoglie le piante di un'area.
struct Cesto {
    angolo: DVec3,
    v: Vec<Istanza>,
}

impl Cesto {
    fn nuovo(x: f64, z: f64) -> Self {
        Self {
            angolo: DVec3::new(x, 0.0, z),
            v: Vec::new(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn pianta(
        &mut self,
        s: Specie,
        variante: usize,
        p: DVec3,
        scala: f32,
        snella: f32,
        tinta: f32,
        c: &mut Caso,
    ) {
        self.gira(s, variante, p, c.uno(), scala, snella, tinta, c);
    }
    #[allow(clippy::too_many_arguments)]
    fn gira(
        &mut self,
        s: Specie,
        variante: usize,
        p: DVec3,
        giro: f32,
        scala: f32,
        snella: f32,
        tinta: f32,
        c: &mut Caso,
    ) {
        let q = (p - self.angolo).as_vec3();
        // fuori dall'area che le posizioni a 16 bit sanno dire: meglio niente che una pianta nel posto sbagliato
        let lato = sg_grafica::verde::LATO_PEZZO;
        if q.x < 0.0 || q.z < 0.0 || q.x > lato || q.z > lato {
            return;
        }
        self.v.push(Istanza::pianta(
            Famiglia::di(s, variante),
            q,
            giro,
            scala,
            scala * snella,
            tinta,
            c.uno(),
            c.uno(),
        ));
    }
    /// In ordine di vicinanza (riquadri di 62,5 m), poi in blocchi.
    fn mazzo(mut self, lato: f32) -> Mazzo {
        self.v.sort_by_key(|i| {
            let p = i.dove();
            let (a, b) = ((p.x / lato) as u32, (p.y / lato) as u32);
            // a serpentina: due riquadri di fila sono sempre vicini
            (b, if b.is_multiple_of(2) { a } else { 1000 - a })
        });
        Mazzo::nuovo(self.angolo, &self.v)
    }
}

/// Specie di bosco in un punto. `nord` = quanto il versante guarda a nord (−1…1), `mix` = numero a grandi macchie.
fn specie_di_bosco(y: f64, lago: f64, nord: f32, mix: f32, c: &mut Caso) -> Specie {
    // al fresco dei versanti nord le fasce scendono di circa 150 m
    let q = y as f32 + nord * 150.0 + (mix - 0.5) * 260.0;
    let r = c.uno();
    let scegli = |v: &[(Specie, f32)]| {
        let mut t = r * v.iter().map(|x| x.1).sum::<f32>();
        for (s, p) in v {
            t -= p;
            if t < 0.0 {
                return *s;
            }
        }
        v[0].0
    };
    use Specie::*;
    if q > 1800.0 {
        scegli(&[(Larice, 0.8), (Abete, 0.2)])
    } else if q > 1400.0 {
        scegli(&[(Abete, 0.52), (Larice, 0.42), (Betulla, 0.06)])
    } else if q > 1080.0 {
        scegli(&[
            (Abete, 0.42),
            (Faggio, 0.38),
            (Larice, 0.12),
            (Betulla, 0.08),
        ])
    } else if q > 780.0 {
        scegli(&[
            (Faggio, 0.62),
            (Castagno, 0.14),
            (Betulla, 0.11),
            (Abete, 0.13),
        ])
    } else if y < lago + 90.0 {
        // pianura e golene
        scegli(&[
            (Castagno, 0.22),
            (Robinia, 0.28),
            (Tiglio, 0.16),
            (Betulla, 0.14),
            (Nocciolo, 0.12),
            (PlatanoAlto, 0.08),
        ])
    } else {
        scegli(&[
            (Castagno, 0.62),
            (Betulla, 0.12),
            (Robinia, 0.09),
            (Faggio, 0.08),
            (Tiglio, 0.09),
        ])
    }
}

/// Gli alberi di un tassello.
pub fn alberi(mag: &Magazzino, id: IdTassello) -> Option<Mazzo> {
    let (ax, az) = id.angolo();
    let l = LATO_TASSELLO;
    let s = Suolo::nuovo(mag, DVec2::new(ax, az), DVec2::new(ax + l, az + l))?;
    let t = s.tasselli.iter().find(|t| t.id == id)?.clone();
    let mut cesto = Cesto::nuovo(ax - ORLO, az - ORLO);
    bosco(&s, &mut cesto, ax, az);
    singoli(&s, &t, &mut cesto, ax, az);
    cedro(&s, &mut cesto, id);
    paese(&s, &mut cesto, id);
    riva(&s, &mut cesto, id);
    Some(cesto.mazzo(62.5))
}

fn bosco(s: &Suolo, cesto: &mut Cesto, ax: f64, az: f64) {
    // griglia storta: ogni cella ha al massimo un albero, spostato a caso
    const PASSO: f64 = 5.3;
    let da = |v: f64| (v / PASSO).floor() as i64;
    for iz in da(az)..=da(az + LATO_TASSELLO) {
        for ix in da(ax)..=da(ax + LATO_TASSELLO) {
            let mut c = Caso::da_posto(ix, iz, 11);
            let x = (ix as f64 + 0.5 + (c.uno() as f64 - 0.5) * 0.92) * PASSO;
            let z = (iz as f64 + 0.5 + (c.uno() as f64 - 0.5) * 0.92) * PASSO;
            if x < ax || z < az || x >= ax + LATO_TASSELLO || z >= az + LATO_TASSELLO {
                continue;
            }
            let b = s.bosco(x, z);
            if b < 0.22 {
                continue;
            }
            // radure e tratti fitti
            let rado = macchie(x, z, 46.0, 21);
            let bordo = liscio(0.22, 0.62, b);
            if c.uno() > (0.30 + 0.70 * bordo) * (0.45 + 0.75 * liscio(0.12, 0.42, rado)) {
                continue;
            }
            let Some(y) = s.libero(x, z, 2.4, 1.6) else {
                continue;
            };
            if s.bosco(x, z) < 0.5 && matches!(s.uso(x, z), 3 | 11) {
                continue;
            }
            let p = s.pendenza(x, z, 8.0);
            let ripido = p.length();
            // sulle pareti non cresce quasi niente
            if ripido > 1.25 && c.uno() < (ripido - 1.25) * 2.2 {
                continue;
            }
            if y > 1950.0 && c.uno() < ((y - 1950.0) / 230.0) as f32 {
                continue;
            }
            let nord = if ripido > 0.05 { p.y / ripido } else { 0.0 };
            let mix = macchie(x, z, 85.0, 22);
            let mut specie = specie_di_bosco(y, s.lago, nord, mix, &mut c);
            // al bordo arbusti e alberi giovani, dentro alberi grandi; l'età cambia a macchie
            let eta = macchie(x, z, 120.0, 23) * 0.6 + macchie(x, z, 24.0, 24) * 0.4;
            let mut scala = 0.62 + 0.62 * eta + (c.uno() - 0.5) * 0.30;
            if c.uno() > bordo * 0.8 + 0.22 {
                if c.capita(0.55) && y < 1300.0 {
                    specie = Specie::Nocciolo;
                    scala = c.tra(0.75, 1.2);
                } else {
                    scala *= 0.6;
                }
            }
            // sotto gli alberi grandi qualcuno resta piccolo
            if c.capita(0.13) {
                scala *= 0.45;
            }
            // in alto e sul ripido gli alberi restano bassi
            scala *= 1.0 - 0.45 * liscio(1500.0, 2050.0, y as f32);
            scala *= 1.0 - 0.25 * liscio(0.7, 1.3, ripido);
            let n = specie.varianti();
            let snella = c.tra(0.92, 1.18);
            // il tono cambia a macchie e da pianta a pianta
            let tinta = (macchie(x, z, 34.0, 25) * 0.55 + c.uno() * 0.45).clamp(0.0, 1.0);
            cesto.pianta(
                specie,
                c.intero(n),
                DVec3::new(x, y - 0.12 - 0.25 * ripido.min(1.0) as f64, z),
                scala.clamp(0.28, 1.55),
                snella,
                tinta,
                &mut c,
            );
        }
    }
}

/// Il bordo dei laghi: scogliera di massi come a Locarno, canneti e sassi sparsi dove la riva è naturale.
fn riva(s: &Suolo, cesto: &mut Cesto, id: IdTassello) {
    let (ax, az) = id.angolo();
    let qui =
        |p: DVec2| p.x >= ax && p.y >= az && p.x < ax + LATO_TASSELLO && p.y < az + LATO_TASSELLO;
    const PASSO: f64 = 0.7;
    let mut gia = std::collections::HashSet::new();
    for i in &s.specchi {
        let lago = &s.reg().specchi[*i];
        let Some(pelo) = lago.quota else { continue };
        for (anello, buco) in
            std::iter::once((&lago.contorno, false)).chain(lago.buchi.iter().map(|b| (b, true)))
        {
            let n = anello.len();
            let area: f64 = (0..n)
                .map(|k| DVec2::from(anello[k]).perp_dot(DVec2::from(anello[(k + 1) % n])))
                .sum();
            // verso la terraferma: fuori dal contorno, dentro nelle isole
            let segno = if (area > 0.0) != buco { 1.0 } else { -1.0 };
            for k in 0..n {
                let (a, b) = (DVec2::from(anello[k]), DVec2::from(anello[(k + 1) % n]));
                let lunga = a.distance(b);
                if lunga < 1e-3 || (!qui(a) && !qui(b) && lunga < LATO_TASSELLO) {
                    continue;
                }
                let dir = (b - a) / lunga;
                let terra = DVec2::new(dir.y, -dir.x) * segno;
                for j in 0..(lunga / PASSO).ceil() as usize {
                    let p = a + dir * (j as f64 * PASSO);
                    if !qui(p) {
                        continue;
                    }
                    // il bordo dei dati non è una riva: a pochi metri ci deve essere terra
                    let dentro = p + terra * 5.0;
                    if s.quota(dentro.x, dentro.y).is_none_or(|q| q < pelo + 0.2) {
                        continue;
                    }
                    let mut c =
                        Caso::da_posto((p.x * 4.0).round() as i64, (p.y * 4.0).round() as i64, 91);
                    let citta = s.reg().urbano.qui(p.x, p.y).0 > 0.035;
                    let tratto = macchie(p.x, p.y, 38.0, 92);
                    let canne = !citta && tratto > 0.52;
                    let fitta = if citta {
                        0.92
                    } else if canne {
                        0.10
                    } else {
                        0.55 * liscio(0.1, 0.5, tratto) + 0.15
                    };
                    if canne && c.capita(0.8) {
                        let q = p + terra * c.tra(-1.9, 0.7) as f64 + dir * c.tra(-0.4, 0.4) as f64;
                        if s.nastro(q.x, q.y, pelo) > 1.0
                            && s.strada(q.x, q.y, pelo).0 > 1.0
                            && !s.edificio(q.x, q.y, pelo, 0.6)
                            && !s.edificio(q.x, q.y, pelo + 1.4, 0.6)
                        {
                            let y = s
                                .quota(q.x, q.y)
                                .unwrap_or(pelo)
                                .clamp(pelo - 0.35, pelo + 0.5);
                            cesto.pianta(
                                Specie::Canna,
                                c.intero(3),
                                DVec3::new(q.x, y, q.y),
                                c.tra(0.75, 1.2),
                                c.tra(0.85, 1.15),
                                c.uno(),
                                &mut c,
                            );
                        }
                    }
                    // la riva vera è dove il terreno incontra l'acqua, anche a qualche metro dal contorno dei dati: si cerca lì
                    for t in -8..=8 {
                        let q = p + terra * (t as f64 * 1.05);
                        let cella = ((q.x / 1.05).floor() as i64, (q.y / 1.05).floor() as i64);
                        if !gia.insert(cella) {
                            continue;
                        }
                        let mut c = Caso::da_posto(cella.0, cella.1, 93);
                        let q = DVec2::new(
                            cella.0 as f64 + c.uno() as f64,
                            cella.1 as f64 + c.uno() as f64,
                        ) * 1.05;
                        let Some(h) = s.quota(q.x, q.y) else { continue };
                        let su = h - pelo;
                        if !(-0.8..2.0).contains(&su) {
                            continue;
                        }
                        // dove è piatto resta spiaggia o prato, con qualche sasso
                        let ripido = liscio(0.10, 0.28, s.pendenza(q.x, q.y, 1.5).length());
                        let cima = 1.0 - liscio(1.0, 2.0, su as f32);
                        if !c.capita(fitta * (0.10 + 0.80 * ripido * cima))
                            || s.nastro(q.x, q.y, h) < 0.7
                            || s.strada(q.x, q.y, h).0 < 0.7
                            || s.rete().in_piazza(q.x, q.y)
                            || s.edificio(q.x, q.y, h, 0.4)
                            || s.edificio(q.x, q.y, h + 1.2, 0.4)
                        {
                            continue;
                        }
                        // pochi massi grandi, molti medi
                        let grande = 0.55 + 0.50 * c.uno() + 0.80 * c.uno().powi(3);
                        cesto.pianta(
                            Specie::Masso,
                            c.intero(4),
                            DVec3::new(q.x, h - 0.16 * grande as f64, q.y),
                            grande,
                            c.tra(0.7, 1.1),
                            c.uno(),
                            &mut c,
                        );
                    }
                }
            }
        }
    }
}

/// Alberi mappati uno per uno.
/// Il cedro accanto al binario 1 della stazione di Locarno: misurato, la cima sta a 234,4 m.
const CEDRO: (f64, f64, f64) = (1329.4, -331.6, 234.4);

fn cedro(s: &Suolo, cesto: &mut Cesto, id: IdTassello) {
    let (x, z, cima) = CEDRO;
    if s.reg().stazione.is_none() || IdTassello::che_contiene(x, z) != id {
        return;
    }
    let Some(y) = s.quota(x, z) else { return };
    let mut c = Caso::nuovo(30);
    let alto = Famiglia::tutte()
        .get(Famiglia::di(Specie::Cedro, 0) as usize)
        .map_or(29.0, |f| f64::from(f.altezza));
    let scala = ((cima - y) / alto).clamp(0.7, 1.3) as f32;
    cesto.gira(
        Specie::Cedro,
        0,
        DVec3::new(x, y - 0.1, z),
        0.0,
        scala,
        1.0,
        0.4,
        &mut c,
    );
}

fn singoli(s: &Suolo, t: &TasselloVivo, cesto: &mut Cesto, ax: f64, az: f64) {
    for a in &t.dati.alberi {
        let (x, z) = (ax + a.x as f64 / 100.0, az + a.z as f64 / 100.0);
        let mut c = Caso::da_posto(
            a.x as i64 + (ax * 100.0) as i64,
            a.z as i64 + (az * 100.0) as i64,
            31,
        );
        let Some(y) = s.quota(x, z) else { continue };
        let (d, _) = s.strada(x, z, y);
        if d < 0.35 || s.edificio(x, z, y + 1.0, 0.3) || y < s.lago - 0.3 {
            continue;
        }
        let riva = y < s.lago + 7.0;
        let specie = match a.tipo {
            1 => palma(&mut c),
            2 => {
                if c.capita(0.7) {
                    Specie::Abete
                } else {
                    Specie::Cipresso
                }
            }
            0 if riva => {
                if c.capita(0.82) {
                    Specie::Platano
                } else {
                    Specie::Tiglio
                }
            }
            0 => *c.scegli(&[
                Specie::Tiglio,
                Specie::Tiglio,
                Specie::Platano,
                Specie::PlatanoAlto,
                Specie::Robinia,
            ]),
            _ => urbana(s, x, z, y, &mut c),
        };
        let (n, sc) = (c.intero(specie.varianti()), c.tra(0.86, 1.14));
        // un filare ha alberi della stessa età
        cesto.pianta(
            specie,
            n,
            DVec3::new(x, y - 0.05, z),
            sc * if d < 4.0 { 0.92 } else { 1.0 },
            c.tra(0.95, 1.08),
            c.uno(),
            &mut c,
        );
    }
}

fn palma(c: &mut Caso) -> Specie {
    if c.capita(0.78) {
        Specie::PalmaCinese
    } else {
        Specie::PalmaPennata
    }
}

/// Un albero di giardino o di strada secondo il carattere del paese (`scegliUrbano` della 0.18.0).
fn urbana(s: &Suolo, x: f64, z: f64, y: f64, c: &mut Caso) -> Specie {
    let (palme, _) = carattere(s.reg(), x, z);
    let palme = if y < s.lago + 9.0 {
        palme
    } else if y < s.lago + 260.0 {
        palme * 0.45
    } else {
        palme * 0.1
    };
    let r = c.uno();
    let p = palme * 0.6;
    if r < p {
        palma(c)
    } else if r < p + 0.06 {
        Specie::Cipresso
    } else if r < p + 0.11 {
        Specie::Abete
    } else if r < p + 0.24 {
        if y < s.lago + 300.0 {
            *c.scegli(&[Specie::Alloro, Specie::Alloro, Specie::Oleandro])
        } else {
            Specie::Nocciolo
        }
    } else if r < p + 0.50 {
        Specie::Alberello
    } else {
        *c.scegli(&[
            Specie::Tiglio,
            Specie::Betulla,
            Specie::Robinia,
            Specie::PlatanoAlto,
            Specie::Tiglio,
        ])
    }
}

/// Giardini, parchi, viali e siepi.
fn paese(s: &Suolo, cesto: &mut Cesto, id: IdTassello) {
    let (ax, az) = id.angolo();
    let reg = s.reg();
    let citta = |x: f64, z: f64| reg.urbano.qui(x, z);
    // zona disegnata a mano di Locarno: lì gli alberi sono quelli veri
    let vero = |x: f64, z: f64| {
        let c = &reg.perimetro_locarno;
        let mut si = false;
        let mut j = c.len().wrapping_sub(1);
        for i in 0..c.len() {
            let (a, b) = (c[i], c[j]);
            if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
                si = !si;
            }
            j = i;
        }
        si
    };
    const PASSO: f64 = 6.5;
    let da = |v: f64| (v / PASSO).floor() as i64;
    for iz in da(az)..=da(az + LATO_TASSELLO) {
        for ix in da(ax)..=da(ax + LATO_TASSELLO) {
            let mut c = Caso::da_posto(ix, iz, 41);
            let x = (ix as f64 + c.uno() as f64) * PASSO;
            let z = (iz as f64 + c.uno() as f64) * PASSO;
            if x < ax || z < az || x >= ax + LATO_TASSELLO || z >= az + LATO_TASSELLO {
                continue;
            }
            let uso = s.uso(x, z);
            let (densa, genere) = citta(x, z);
            if matches!(uso, 3 | 10 | 11)
                || s.bosco(x, z) > 0.3
                || (uso == 0 && (densa < 0.03 || genere == 4))
            {
                // campagna aperta: di rado un albero o un cespuglio isolato
                if uso == 2 || (uso == 0 && densa < 0.03 && s.bosco(x, z) < 0.2) {
                    if !c.capita(0.012) {
                        continue;
                    }
                    let Some(y) = s.libero(x, z, 4.0, 3.0) else {
                        continue;
                    };
                    if y > 1900.0 || s.pendenza(x, z, 6.0).length() > 0.9 {
                        continue;
                    }
                    let sp = if y < 900.0 {
                        *c.scegli(&[
                            Specie::Castagno,
                            Specie::Tiglio,
                            Specie::Nocciolo,
                            Specie::Betulla,
                        ])
                    } else {
                        *c.scegli(&[Specie::Larice, Specie::Abete, Specie::Betulla])
                    };
                    cesto.pianta(
                        sp,
                        c.intero(sp.varianti()),
                        DVec3::new(x, y - 0.1, z),
                        c.tra(0.7, 1.15),
                        1.0,
                        c.uno(),
                        &mut c,
                    );
                }
                continue;
            }
            let (_, alberi) = carattere(reg, x, z);
            let prob = match uso {
                1 => 0.14 * (0.6 + alberi),
                4 => 0.10,
                6 | 7 => 0.025,
                _ if densa < 0.3 && genere != 2 => 0.115 * alberi * (0.5 + densa * 4.0),
                _ => 0.012 * alberi,
            };
            if !c.capita(prob) || vero(x, z) {
                continue;
            }
            let Some(y) = s.libero(x, z, 1.6, 1.5) else {
                continue;
            };
            if s.pendenza(x, z, 5.0).length() > 0.9 {
                continue;
            }
            let sp = if uso == 4 {
                if c.capita(0.75) {
                    Specie::Cipresso
                } else {
                    Specie::Alloro
                }
            } else {
                urbana(s, x, z, y, &mut c)
            };
            // vicino alle case solo piante piccole
            let vicina = s.edificio(x, z, y + 1.0, 4.5);
            let sc = if vicina {
                c.tra(0.5, 0.75)
            } else {
                c.tra(0.75, 1.15)
            };
            let sp = if vicina
                && matches!(
                    sp,
                    Specie::Tiglio
                        | Specie::PlatanoAlto
                        | Specie::Abete
                        | Specie::Robinia
                        | Specie::Betulla
                ) {
                Specie::Alberello
            } else {
                sp
            };
            cesto.pianta(
                sp,
                c.intero(sp.varianti()),
                DVec3::new(x, y - 0.06, z),
                if sp == Specie::Alberello {
                    sc * 1.35
                } else {
                    sc
                },
                c.tra(0.94, 1.1),
                c.uno(),
                &mut c,
            );
        }
    }
    // lungo le strade: siepi a tratti nei quartieri, filari sui viali
    let Some(tratti) = s.rete().per_tassello.get(&id) else {
        return;
    };
    for (is, i) in tratti {
        let st = &reg.strade[*is as usize];
        if st.galleria || st.ponte || st.riempimento || st.sotto_piazza {
            continue;
        }
        let viale = matches!(
            st.tipo,
            TipoStrada::Principale | TipoStrada::Secondaria | TipoStrada::Terziaria
        );
        if !viale && st.tipo != TipoStrada::Residenziale && st.tipo != TipoStrada::NonClassificata {
            continue;
        }
        let (a, b) = s.rete().segmento(*is, *i);
        let lunga = a.xz().distance(b.xz());
        if lunga < 0.5 {
            continue;
        }
        let dir = (b.xz() - a.xz()) / lunga;
        let inizio = s.rete().progressive[*is as usize][*i as usize];
        for lato in [-1.0f64, 1.0] {
            let fuori = DVec2::new(-dir.y, dir.x) * lato;
            for (passo, siepe) in [(1.55, true), (11.0, false)] {
                if !siepe && !viale {
                    continue;
                }
                let mut k = (inizio / passo).ceil() as i64;
                while (k as f64) * passo < inizio + lunga {
                    let d = k as f64 * passo - inizio;
                    k += 1;
                    let m = a.xz() + dir * d;
                    let (densa, genere) = citta(m.x, m.y);
                    let tratto = (
                        ((inizio + d) / if siepe { 17.0 } else { 140.0 }).floor() as i64,
                        *is as i64 * 2 + (lato > 0.0) as i64,
                    );
                    let mut ct = Caso::da_posto(tratto.0, tratto.1, if siepe { 51 } else { 52 });
                    let serve = if siepe { 0.05..0.30 } else { 0.06..0.40 };
                    if !serve.contains(&densa)
                        || matches!(genere, 2 | 4)
                        || !ct.capita(if siepe { 0.30 } else { 0.22 })
                        || vero(m.x, m.y)
                    {
                        continue;
                    }
                    let mut c = Caso::da_posto(k, tratto.1, 53);
                    let (d_strada, serve_spazio) = s.strada(m.x, m.y, a.y);
                    let _ = d_strada;
                    let scarto = st.larghezza_in(*i as usize) as f64 * 0.5
                        + serve_spazio
                        + if siepe { 0.85 } else { 1.1 };
                    let p = m + fuori * scarto;
                    let Some(y) = s.quota(p.x, p.y) else { continue };
                    let (ds, _) = s.strada(p.x, p.y, y);
                    if ds < serve_spazio + 0.4
                        || s.edificio(p.x, p.y, y + 1.0, if siepe { 0.7 } else { 2.5 })
                        || s.acqua(p.x, p.y, y)
                        || s.nastro(p.x, p.y, y) < 0.8
                        || s.rete().in_piazza(p.x, p.y)
                        || (y - a.y).abs() > 1.4
                        || s.bosco(p.x, p.y) > 0.35
                    {
                        continue;
                    }
                    if siepe {
                        let g =
                            (-(dir.y).atan2(dir.x) / std::f64::consts::TAU).rem_euclid(1.0) as f32;
                        let sp = if ct.capita(0.12) && y < s.lago + 200.0 {
                            Specie::Oleandro
                        } else {
                            Specie::Siepe
                        };
                        let sc = ct.tra(0.85, 1.12);
                        cesto.gira(
                            sp,
                            c.intero(sp.varianti()),
                            DVec3::new(p.x, y - 0.04, p.y),
                            g + if c.capita(0.5) { 0.5 } else { 0.0 },
                            sc,
                            ct.tra(0.8, 1.15),
                            ct.uno() * 0.8 + c.uno() * 0.2,
                            &mut c,
                        );
                    } else {
                        let sp = *ct.scegli(&[
                            Specie::Tiglio,
                            Specie::Platano,
                            Specie::Robinia,
                            Specie::Alberello,
                        ]);
                        let sc = ct.tra(0.7, 0.95) * c.tra(0.93, 1.07);
                        cesto.pianta(
                            sp,
                            c.intero(sp.varianti()),
                            DVec3::new(p.x, y - 0.05, p.y),
                            sc,
                            1.0,
                            c.uno(),
                            &mut c,
                        );
                    }
                }
            }
        }
    }
}

/// Sottobosco di una cella: felci, rovi, giovani alberi, massi, ceppi, tronchi caduti.
pub fn sottobosco(mag: &Magazzino, ix: i32, iz: i32) -> Option<Mazzo> {
    let (ax, az) = (ix as f64 * LATO_SOTTO, iz as f64 * LATO_SOTTO);
    let s = Suolo::nuovo(
        mag,
        DVec2::new(ax, az),
        DVec2::new(ax + LATO_SOTTO, az + LATO_SOTTO),
    )?;
    let mut cesto = Cesto::nuovo(ax, az);
    const PASSO: f64 = 1.6;
    let n = (LATO_SOTTO / PASSO) as i64;
    for k in 0..n * n {
        let (i, j) = (ix as i64 * n + k % n, iz as i64 * n + k / n);
        let mut c = Caso::da_posto(i, j, 61);
        let x = ((i as f64 + c.uno() as f64) * PASSO).clamp(ax, ax + LATO_SOTTO - 0.01);
        let z = ((j as f64 + c.uno() as f64) * PASSO).clamp(az, az + LATO_SOTTO - 0.01);
        let b = s.bosco(x, z);
        let p = s.pendenza(x, z, 4.0);
        let ripido = p.length();
        let uso = s.uso(x, z);
        if matches!(uso, 1 | 3 | 4 | 5 | 6 | 7 | 10 | 11) && b < 0.3 {
            continue;
        }
        let bordo = liscio(0.10, 0.32, b) * (1.0 - liscio(0.55, 0.9, b));
        let dentro = liscio(0.35, 0.7, b);
        // felci a colonie, all'ombra e al fresco; rovi al bordo e nelle radure
        let colonia = macchie(x, z, 13.0, 62);
        let felci = dentro * (0.10 + 0.62 * liscio(0.40, 0.72, colonia));
        let rovi =
            bordo * 0.30 + dentro * (0.03 + 0.18 * liscio(0.55, 0.82, macchie(x, z, 17.0, 63)));
        let massi = 0.0022
            + dentro * 0.007
            + liscio(0.55, 1.1, ripido) * 0.05
            + liscio(1500.0, 2100.0, s.quota(x, z).unwrap_or(0.0) as f32) * 0.02;
        let r = c.uno();
        let (specie, lontano, scala) = if r < felci {
            (Specie::Felce, 0.5, c.tra(0.75, 1.35))
        } else if r < felci + rovi {
            (
                if c.capita(0.22) {
                    Specie::Nocciolo
                } else {
                    Specie::Rovo
                },
                1.1,
                c.tra(0.55, 1.15),
            )
        } else if r < felci + rovi + massi {
            // molti sassi piccoli, pochi massi
            (Specie::Masso, 0.9, 0.22 + 1.25 * c.uno().powi(4))
        } else if r < felci + rovi + massi + dentro * 0.0045 {
            (Specie::Ceppo, 0.8, c.tra(0.8, 1.3))
        } else if r < felci + rovi + massi + dentro * 0.0085 {
            (Specie::TroncoCaduto, 2.2, c.tra(0.8, 1.25))
        } else if r < felci + rovi + massi + dentro * 0.050 {
            // rinnovo del bosco
            (
                *c.scegli(&[Specie::Alberello, Specie::Nocciolo, Specie::Betulla]),
                0.9,
                c.tra(0.18, 0.42),
            )
        } else {
            continue;
        };
        let Some(y) = s.quota(x, z) else { continue };
        if s.acqua(x, z, y)
            || s.nastro(x, z, y) < lontano
            || s.strada(x, z, y).0 < lontano
            || s.rete().in_piazza(x, z)
            || s.edificio(x, z, y + 0.5, 0.6)
        {
            continue;
        }
        if y > 1900.0 && !matches!(specie, Specie::Masso) || ripido > 1.6 {
            continue;
        }
        let scala = if specie == Specie::Betulla {
            scala * 0.6
        } else {
            scala
        };
        let giu = match specie {
            Specie::Masso => 0.10 * scala as f64 + 0.25 * ripido as f64 * scala as f64,
            Specie::TroncoCaduto => -0.02 + 0.6 * (ripido as f64 - 0.25).max(0.0),
            _ => 0.03,
        };
        let n = specie.varianti();
        if specie == Specie::TroncoCaduto {
            // di traverso al pendio: segue la curva di livello
            if ripido > 0.45 {
                continue;
            }
            let g = ((-p.x).atan2(-p.y) as f64 / std::f64::consts::TAU).rem_euclid(1.0) as f32;
            let g = if ripido < 0.12 { c.uno() } else { g };
            cesto.gira(
                specie,
                c.intero(n),
                DVec3::new(x, y - giu, z),
                g,
                scala,
                1.0,
                c.uno(),
                &mut c,
            );
        } else {
            cesto.pianta(
                specie,
                c.intero(n),
                DVec3::new(x, y - giu, z),
                scala,
                c.tra(0.85, 1.15),
                c.uno(),
                &mut c,
            );
        }
    }
    Some(cesto.mazzo(16.0))
}

/// L'erba di una cella: una zolla per metro quadrato, dappertutto dove il terreno è prato.
pub fn erba(mag: &Magazzino, ix: i32, iz: i32) -> Option<Mazzo> {
    let (ax, az) = (ix as f64 * LATO_ERBA, iz as f64 * LATO_ERBA);
    let s = Suolo::nuovo(
        mag,
        DVec2::new(ax, az),
        DVec2::new(ax + LATO_ERBA, az + LATO_ERBA),
    )?;
    let mut cesto = Cesto::nuovo(ax, az);
    let n = LATO_ERBA as i64;
    // a riquadri di 8 m: ogni blocco di 64 zolle è un quadrato
    for q in 0..(n / 8) * (n / 8) {
        for k in 0..64 {
            let i = ix as i64 * n + (q % (n / 8)) * 8 + k % 8;
            let j = iz as i64 * n + (q / (n / 8)) * 8 + k / 8;
            let (x, z) = (i as f64 + 0.5, j as f64 + 0.5);
            let Some(y) = s.quota(x, z) else { continue };
            // vicino alla riva è ghiaia, non prato
            if y < s.lago + 0.75 {
                continue;
            }
            let p = s.pendenza(x, z, 0.75);
            let ny = 1.0 / (1.0 + p.length_squared()).sqrt();
            let ru = rumore_qui(x / 61.0, z / 61.0);
            let rf = rumore_qui(x / 13.0, z / 13.0);
            let alto = liscio(1500.0, 1900.0, y as f32);
            // gli stessi conti di `materia_suolo`: niente erba su roccia e terra nuda, poca sotto gli alberi
            let roccia = liscio(0.24, 0.36, (1.0 - ny) + (rf[0] - 0.5) * 0.14 + alto * 0.05);
            let b = s.bosco(x, z);
            let foglie = liscio(0.3, 0.6, b + (rf[0] - 0.5) * 0.35);
            let uso = s.uso(x, z);
            let mossa = rumore_qui(x / 3.7, z / 3.7)[1];
            let mut nuda = liscio(0.66, 0.95, rf[0] * 0.5 + ru[1] * 0.35 + mossa * 0.25) * 0.8;
            if matches!(uso, 5..=7) {
                let abitato = (s.reg().urbano.qui(x, z).0 * 2.5).min(1.0);
                nuda = nuda.max(liscio(
                    0.55,
                    0.95,
                    ru[0] * 0.45 + rf[1] * 0.35 + mossa * 0.25 + (abitato - 0.5) * 0.35,
                ));
            }
            let vita = (1.0 - roccia) * (1.0 - foglie * 0.62) * (1.0 - nuda.min(1.0) * 0.85);
            if vita < 0.12 || matches!(uso, 10 | 11) {
                continue;
            }
            let (d, marciapiede) = s.strada(x, z, y);
            let margine = if marciapiede > 0.0 {
                marciapiede + 0.55
            } else {
                0.95
            };
            let dn = s.nastro(x, z, y);
            // nei nuclei attorno alle case c'è il selciato: i ciuffi non lo bucano
            let attorno = if s.reg().urbano.qui(x, z).0 > FITTO {
                SELCIATO
            } else {
                0.45
            };
            if d < margine
                || dn < 0.55
                || s.rete().in_piazza(x, z)
                || s.acqua(x, z, y)
                || s.edificio(x, z, y + 0.3, attorno)
            {
                continue;
            }
            let mut c = Caso::da_posto(i, j, 71);
            let mut inc = liscio(0.35, 0.75, ru[0] + (rf[1] - 0.5) * 0.5).max(alto);
            // nei paesi di montagna il "residenziale" è quasi tutto prato da sfalcio: rasato solo dove le case sono fitte
            let cura = s.cura(x, z);
            inc *= 1.0 - 0.75 * cura;
            // vicino alla strada si taglia
            let ciglio = liscio(0.0, 2.2, (d.min(dn) - margine) as f32);
            // dal prato rasato a quello alto si passa in una ventina di metri, zolla per zolla e con altezze di mezzo
            let selvatica = c.uno();
            let (specie, alta) =
                if inc + (selvatica - 0.5) * 0.6 > 0.55 && foglie < 0.4 && ciglio > 0.3 {
                    (Specie::ErbaAlta, c.tra(0.62, 1.12) * (1.0 - 0.35 * alto))
                } else if c.uno() < cura * 0.16 {
                    // trifoglio e margherite
                    (Specie::ErbaTosata, 1.0)
                } else {
                    (Specie::ErbaPrato, c.tra(0.75, 1.25))
                };
            let rasata = match specie {
                Specie::ErbaAlta => 0.34,
                Specie::ErbaTosata => 1.0,
                _ => c.tra(0.52, 0.62),
            };
            let mut h = alta + (rasata - alta) * cura;
            h *= (0.45 + 0.55 * ciglio) * (0.35 + 0.65 * vita) * (1.0 - 0.4 * foglie);
            // chiazze: qui più fitta e alta, là più bassa
            h *= 1.0 + (0.38 - 0.28 * cura) * (2.0 * macchie(x, z, 3.4, 72) - 1.0);
            let q = (DVec3::new(x, y, z) - cesto.angolo).as_vec3();
            let v = specie.varianti();
            let quale = if specie == Specie::ErbaAlta {
                (macchie(x, z, 19.0, 73) * 3.0) as usize
            } else {
                if specie == Specie::ErbaTosata {
                    // la variante con trifoglio e margherite
                    1
                } else {
                    c.intero(v)
                }
            };
            cesto.v.push(Istanza::zolla(
                Famiglia::di(specie, quale.min(v - 1)),
                q,
                p,
                h.clamp(0.1, 1.95),
                c.u32(),
                (inc * 0.5 + macchie(x, z, 9.0, 74) * 0.5).clamp(0.0, 1.0),
                c.uno(),
            ));
        }
    }
    Some(Mazzo::nuovo(cesto.angolo, &cesto.v))
}

/// Macchie di bosco lontane di un riquadro di 500 m, dalle quote larghe: i tasselli non si aprono.
pub fn macchie_lontane(mag: &Magazzino, ix: i32, iz: i32) -> Option<Mazzo> {
    let (ax, az) = (ix as f64 * LATO_MACCHIE, iz as f64 * LATO_MACCHIE);
    let (cx, cz) = (ax + LATO_MACCHIE * 0.5, az + LATO_MACCHIE * 0.5);
    let larga = mag.larga();
    let dentro = larga.regione(cx, cz);
    let o = larga.maglia(cx, cz)?;
    if o.bosco.is_empty() {
        return None;
    }
    let lago = dentro.map_or(193.0, |r| r.regione.livello_lago);
    let mut cesto = Cesto::nuovo(ax, az);
    const PASSO: f64 = 23.0;
    let da = |v: f64| (v / PASSO).floor() as i64;
    for iz in da(az)..=da(az + LATO_MACCHIE) {
        for ix in da(ax)..=da(ax + LATO_MACCHIE) {
            let mut c = Caso::da_posto(ix, iz, 81);
            let x = (ix as f64 + c.uno() as f64) * PASSO;
            let z = (iz as f64 + c.uno() as f64) * PASSO;
            if x < ax || z < az || x >= ax + LATO_MACCHIE || z >= az + LATO_MACCHIE {
                continue;
            }
            let u = (((x - o.x0) / o.passo as f64).round().max(0.0) as usize)
                .min(o.colonne as usize - 1);
            let w =
                (((z - o.z0) / o.passo as f64).round().max(0.0) as usize).min(o.righe as usize - 1);
            let b = o
                .bosco
                .get(w * o.colonne as usize + u)
                .copied()
                .unwrap_or(0) as f32
                / 255.0;
            if b < 0.35 || c.uno() > 0.35 + b {
                continue;
            }
            let y = su_maglia(o, x, z) as f64;
            if y < lago + 1.0 || y > 2080.0 {
                continue;
            }
            let e = 30.0;
            let p = Vec2::new(
                (su_maglia(o, x + e, z) - su_maglia(o, x - e, z)) / (2.0 * e as f32),
                (su_maglia(o, x, z + e) - su_maglia(o, x, z - e)) / (2.0 * e as f32),
            );
            let ripido = p.length();
            if ripido > 1.35 && c.capita(0.75) {
                continue;
            }
            let nord = if ripido > 0.05 { p.y / ripido } else { 0.0 };
            let q = y as f32 + nord * 150.0 + (macchie(x, z, 260.0, 82) - 0.5) * 320.0;
            let m = if q > 1700.0 {
                Macchia::Lariceto
            } else if q > 1280.0 {
                if c.capita(0.75) {
                    Macchia::Abetaia
                } else {
                    Macchia::Lariceto
                }
            } else if q > 1000.0 {
                *c.scegli(&[
                    Macchia::Misto,
                    Macchia::Misto,
                    Macchia::Abetaia,
                    Macchia::Faggeta,
                ])
            } else if q > 760.0 {
                *c.scegli(&[Macchia::Faggeta, Macchia::Faggeta, Macchia::Misto])
            } else {
                *c.scegli(&[
                    Macchia::Castagneto,
                    Macchia::Castagneto,
                    Macchia::Castagneto,
                    Macchia::Misto,
                ])
            };
            let sc = c.tra(0.72, 1.12) * (1.0 - 0.4 * liscio(1500.0, 2050.0, y as f32));
            let q =
                (DVec3::new(x, y - 1.0 - 5.0 * ripido.min(1.2) as f64, z) - cesto.angolo).as_vec3();
            let tinta = (macchie(x, z, 110.0, 83) * 0.6 + c.uno() * 0.4).clamp(0.0, 1.0);
            cesto.v.push(Istanza::pianta(
                Famiglia::macchia(m),
                q,
                c.uno(),
                sc,
                sc * c.tra(0.85, 1.25),
                tinta,
                c.uno(),
                c.uno(),
            ));
        }
    }
    Some(cesto.mazzo(180.0))
}

/// Per le prove: dove sta una pianta rispetto all'angolo del suo pezzo.
pub fn dove(i: &Istanza) -> Vec3 {
    let p = i.dove();
    Vec3::new(p.x, i.quota(), p.y)
}
