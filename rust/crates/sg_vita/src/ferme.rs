//! Auto parcheggiate lungo le vie dove si abita: sempre le stesse, fuori dalla carreggiata, mai contro un muro o un albero.

use crate::mezzi::Mezzo;
use crate::traffico::{Posa, Sagoma};
use glam::{DVec2, DVec3};
use sg_dati::coord::IdTassello;
use sg_dati::formato::TipoStrada;
use sg_forme::arredo::posti::Luogo;
use sg_forme::caso::Caso;
use sg_forme::rete::Rete;
use sg_forme::strade::{campiona_a, marciapiede_qui};

/// Un'auto ferma.
#[derive(Clone, Copy, Debug)]
pub struct Ferma {
    pub mezzo: Mezzo,
    pub colore: u8,
    pub caso: u8,
    pub posa: Posa,
}

/// Distanza tra il centro di un'auto e la successiva.
const POSTO: f64 = 6.0;

impl Ferma {
    pub fn sagoma(&self) -> Sagoma {
        let m = self.mezzo.misure();
        let avanti = DVec2::new(-self.posa.angolo.sin(), -self.posa.angolo.cos());
        let dietro = m.lungo / 2.0 - m.sbalzo - m.passo / 2.0;
        Sagoma {
            centro: self.posa.p - DVec3::new(avanti.x, 0.0, avanti.y) * dietro,
            avanti,
            mezza_lunga: m.lungo / 2.0,
            mezza_larga: m.largo / 2.0,
            alta: m.alto,
            velocita: 0.0,
        }
    }
}

fn abitata(t: TipoStrada) -> f32 {
    match t {
        TipoStrada::Residenziale => 0.62,
        TipoStrada::NonClassificata => 0.35,
        TipoStrada::Terziaria => 0.22,
        _ => 0.0,
    }
}

/// Un mezzo fermo sul piazzale: `centro` è quello del corpo, non quello tra gli assi.
fn sul_piazzale(
    rete: &Rete,
    mezzo: Mezzo,
    centro: DVec2,
    avanti: DVec2,
    colore: u8,
    caso: u8,
) -> Ferma {
    let m = mezzo.misure();
    let p = centro + avanti * (m.lungo / 2.0 - m.sbalzo - m.passo / 2.0);
    let y = rete
        .quota_piazza(centro.x, centro.y, 204.5)
        .unwrap_or(204.5);
    Ferma {
        mezzo,
        colore,
        caso,
        posa: Posa {
            p: DVec3::new(p.x, y + 0.01, p.y),
            angolo: (-avanti.x).atan2(-avanti.y),
            ..Posa::default()
        },
    }
}

/// Auto e bus fermi alla stazione: ci sono sempre, anche con il traffico spento. Gli urti stanno già nei dati.
pub fn della_stazione(rete: &Rete) -> Vec<Ferma> {
    let Some(st) = &rete.regione.stazione else {
        return Vec::new();
    };
    // i colori dei dati (0-6): bianco, nero, grigio chiaro, rosso, blu, grigio scuro, bianco
    const COLORI: [u8; 7] = [0, 1, 3, 7, 5, 2, 0];
    const AUTO: [Mezzo; 5] = [
        Mezzo::Utilitaria,
        Mezzo::Berlina,
        Mezzo::Familiare,
        Mezzo::Suv,
        Mezzo::Furgone,
    ];
    let mut caso = Caso::nuovo(88);
    let dove = |c: &[f64; 3], a: &[f64; 2]| {
        (
            DVec2::new(c[0], c[2]),
            DVec2::new(a[0], a[1]).normalize_or(DVec2::X),
        )
    };
    let mut v = Vec::new();
    for t in &st.auto {
        let mezzo = AUTO[caso.pesato(&[30.0, 20.0, 18.0, 24.0, 6.0])];
        let (c, a) = dove(&t.centro, &t.avanti);
        v.push(sul_piazzale(
            rete,
            mezzo,
            c,
            a,
            COLORI[t.variante.max(0) as usize % 7],
            caso.intero(16) as u8,
        ));
    }
    for t in &st.bus {
        let (c, a) = dove(&t.centro, &t.avanti);
        let (bus, coda) = (Mezzo::Bus.misure().lungo, Mezzo::Coda.misure().lungo);
        // `caso` pari: linea 1 per Ascona; dispari: 315 per la Vallemaggia
        if f64::from(t.misure[0]) > bus + coda / 2.0 {
            v.push(sul_piazzale(
                rete,
                Mezzo::Bus,
                c + a * (coda / 2.0),
                a,
                23,
                2,
            ));
            v.push(sul_piazzale(
                rete,
                Mezzo::Coda,
                c - a * (bus / 2.0),
                a,
                23,
                2,
            ));
        } else {
            v.push(sul_piazzale(rete, Mezzo::Bus, c, a, 23, 3));
        }
    }
    v
}

/// Le auto ferme di un tassello. `ingombri`: oggetti già posati (centro, raggio).
pub fn ferme(l: &Luogo, ingombri: &[(DVec2, f64)]) -> Vec<Ferma> {
    let rete = l.rete;
    let mut v: Vec<Ferma> = Vec::new();
    let mut fatte: Vec<u32> = rete
        .per_tassello
        .get(&l.id)
        .into_iter()
        .flatten()
        .map(|q| q.0)
        .collect();
    fatte.sort_unstable();
    fatte.dedup();
    let nodi: Vec<DVec2> = {
        let (a, b) = l.id.centro();
        rete.regione
            .incroci
            .iter()
            .map(|n| DVec2::new(n.centro[0], n.centro[2]))
            .filter(|n| (n.x - a).abs() < 290.0 && (n.y - b).abs() < 290.0)
            .collect()
    };
    for s in fatte {
        let st = &rete.regione.strade[s as usize];
        let quanto = abitata(st.tipo);
        if quanto == 0.0
            || st.ponte
            || st.galleria
            || st.riempimento
            || st.sotto_piazza
            || st.rotonda
            || st.sterrata
            || st.punti.len() < 2
        {
            continue;
        }
        let cum = &rete.progressive[s as usize];
        let tot = cum[cum.len() - 1];
        for k in 1..(tot / POSTO) as usize {
            let c = campiona_a(st, cum, k as f64 * POSTO);
            if IdTassello::che_contiene(c.p.x, c.p.z) != l.id
                || (l.att.urbano)(c.p.x, c.p.z) < 0.075
            {
                continue;
            }
            // a gruppi: dove si parcheggia si parcheggia in fila, da una parte sola
            let mut fila = Caso::da_posto(i64::from(s), (k / 7) as i64, 0xFE12);
            if !fila.capita(quanto) {
                continue;
            }
            let lato = if fila.capita(0.5) { 1.0 } else { -1.0 };
            let mut caso = Caso::da_posto((c.p.x * 10.0) as i64, (c.p.z * 10.0) as i64, 0xAF);
            if caso.capita(0.28) {
                continue;
            }
            // il marciapiede è di chi cammina
            if marciapiede_qui(rete, l.id, l.att, s, c.s, lato) > 0.0 {
                continue;
            }
            let mezzo = [
                Mezzo::Utilitaria,
                Mezzo::Berlina,
                Mezzo::Familiare,
                Mezzo::Suv,
                Mezzo::Furgone,
            ][caso.pesato(&[28.0, 20.0, 18.0, 20.0, 5.0])];
            let m = mezzo.misure();
            // quasi tutti nel verso di marcia
            let verso = if caso.capita(0.86) { lato } else { -lato };
            let avanti = DVec2::new(c.lato.y, -c.lato.x) * verso;
            let centro =
                c.a(lato * (c.mezza + 0.30 + m.largo / 2.0 + f64::from(caso.uno()) * 0.12));
            if nodi.iter().any(|n| n.distance(centro) < 13.0) {
                continue;
            }
            let fianco = DVec2::new(-avanti.y, avanti.x);
            let quota = |q: DVec2| (l.att.terreno)(q.x, q.y);
            let angoli = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)]
                .map(|(a, b)| centro + avanti * (a * m.lungo / 2.0) + fianco * (b * m.largo / 2.0));
            let buono = |q: DVec2| {
                let y = quota(q);
                (y - c.p.y).abs() < 0.55
                    && !rete.coperto(q.x, q.y, c.p.y, u32::MAX, 0.12, false)
                    && [0.0, 0.7].iter().all(|f| {
                        let r = q + (q - centro).normalize_or_zero() * *f;
                        !(l.att.edificio)(r.x, r.y, c.p.y + 1.0)
                    })
            };
            let in_mezzo = [centro + avanti, centro - avanti, centro];
            if !angoli.iter().chain(&in_mezzo).all(|q| buono(*q)) {
                continue;
            }
            let tocca = |p: DVec2, r: f64| {
                let d = p - centro;
                (d.dot(avanti).abs() - m.lungo / 2.0).max(d.dot(fianco).abs() - m.largo / 2.0) < r
            };
            if l.alberi.iter().any(|a| tocca(*a, 0.55))
                || ingombri.iter().any(|(p, r)| tocca(*p, r + 0.15))
            {
                continue;
            }
            // sta sul terreno, inclinata come il terreno
            let asse = |f: f64| {
                let q = centro + avanti * (f * m.passo / 2.0);
                (quota(q + fianco * 0.7) + quota(q - fianco * 0.7)) / 2.0
            };
            let (a, b) = (asse(1.0), asse(-1.0));
            if ((a - b) / m.passo).abs() > 0.16 {
                continue;
            }
            let avanzo = m.lungo / 2.0 - m.sbalzo - m.passo / 2.0;
            let p = centro + avanti * avanzo;
            let f = Ferma {
                mezzo,
                colore: mezzo.colore(&mut caso),
                caso: caso.intero(16) as u8,
                posa: Posa {
                    p: DVec3::new(p.x, (a + b) / 2.0 + 0.01, p.y),
                    angolo: (-avanti.x).atan2(-avanti.y) + f64::from(caso.tra(-0.02, 0.02)),
                    pende: ((a - b) / m.passo).atan(),
                    sterzo: f64::from(caso.tra(-0.3, 0.3)),
                    fatti: f64::from(caso.uno()),
                    ..Posa::default()
                },
            };
            let mia = f.sagoma().stretta(-0.25);
            if v.iter().rev().take(40).any(|o| o.sagoma().tocca(&mia)) {
                continue;
            }
            v.push(f);
        }
    }
    v
}
