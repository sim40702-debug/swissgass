//! Dove stanno i semafori: i dati danno un punto per incrocio oppure uno per braccio; qui diventano un semaforo per ogni
//! braccio da cui si arriva, sulla riga d'arresto, con la fase giusta.

use crate::rete::Rete;
use crate::strade::{Campione, campiona_a};
use glam::DVec2;
use sg_dati::coord::IdTassello;

/// Un semaforo davanti a chi arriva.
#[derive(Clone, Copy, Debug)]
pub struct Posto {
    pub strada: u32,
    /// Sezione della strada alla riga d'arresto.
    pub linea: Campione,
    /// +1 = vale per chi va nel verso dei punti.
    pub verso: f64,
    pub unico: bool,
    /// Dopo la riga ci sono le strisce: c'è anche la lanterna dei pedoni.
    pub pedoni: bool,
    pub fase: f32,
}

fn fase(centro: DVec2, d: DVec2) -> f32 {
    // stesso incrocio = stesso orologio; strade di traverso = mezzo ciclo dopo (come nella 0.18.0)
    let k = (centro / 60.0 + 0.5).floor();
    let f = (k.dot(DVec2::new(12.9898, 78.233)).sin() * 43758.5453).rem_euclid(1.0);
    (f + if d.x.abs() > d.y.abs() { 0.5 } else { 0.0 }).rem_euclid(1.0) as f32
}

/// Le strisce pedonali su questa strada: distanza dall'inizio.
fn strisce(rete: &Rete, strada: u32, attorno: DVec2) -> Vec<f64> {
    rete.regione
        .arredo
        .strisce
        .iter()
        .filter(|p| DVec2::from(**p).distance(attorno) < 45.0)
        .filter_map(|p| {
            let (s, i, t, _) = rete.piu_vicina(p[0], p[1], 8.0)?;
            let c = &rete.progressive[s as usize];
            (s == strada).then(|| c[i as usize] + (c[i as usize + 1] - c[i as usize]) * t)
        })
        .collect()
}

/// I semafori vicini a un tassello (`None` = tutta la regione).
pub fn posti(rete: &Rete, id: Option<IdTassello>) -> Vec<Posto> {
    let mut v: Vec<Posto> = Vec::new();
    let vicino = |p: DVec2| {
        id.is_none_or(|id| {
            let (a, b) = id.angolo();
            let l = sg_dati::coord::LATO_TASSELLO;
            p.x > a - 60.0 && p.x < a + l + 60.0 && p.y > b - 60.0 && p.y < b + l + 60.0
        })
    };
    for p in &rete.regione.arredo.semafori {
        let q = DVec2::from(*p);
        if !vicino(q) {
            continue;
        }
        let nodo = rete
            .regione
            .incroci
            .iter()
            .filter(|n| n.bracci.len() >= 3)
            .map(|n| (DVec2::new(n.centro[0], n.centro[2]), n))
            .filter(|(c, _)| c.distance(q) < 40.0)
            .min_by(|a, b| a.0.distance(q).total_cmp(&b.0.distance(q)));
        let mut metti = |strada: u32, da: f64, verso: f64, arretra: bool, centro: DVec2| {
            let st = &rete.regione.strade[strada as usize];
            let cum = &rete.progressive[strada as usize];
            let tot = cum[cum.len() - 1];
            if st.galleria
                || st.riempimento
                || (st.senso_unico != 0 && f64::from(st.senso_unico) != verso)
            {
                return;
            }
            let passaggi = strisce(rete, strada, centro);
            let mut s = if arretra { da - verso * 3.0 } else { da };
            let mut libero = !arretra;
            for _ in 0..60 {
                if s < 0.5 || s > tot - 0.5 {
                    return;
                }
                let c = campiona_a(st, cum, s);
                let d = c.a(verso * (c.mezza + 0.6));
                if !rete.coperto(c.p.x, c.p.z, c.p.y, strada, 1.0, true)
                    && !rete.coperto(d.x, d.y, c.p.y, strada, 0.2, true)
                {
                    libero = true;
                }
                if libero {
                    break;
                }
                s -= verso * 0.5;
            }
            if !libero {
                return;
            }
            // strisce tra la riga e l'incrocio: ci si ferma prima
            let mut pedoni = false;
            for k in &passaggi {
                let avanti = (k - s) * verso;
                if avanti > -13.0 && avanti < 14.0 {
                    pedoni = true;
                    if avanti < 3.1 {
                        s = k - verso * 3.1;
                    }
                }
            }
            if s < 0.5 || s > tot - 0.5 {
                return;
            }
            let c = campiona_a(st, cum, s);
            let qui = DVec2::new(c.p.x, c.p.z);
            let d = DVec2::new(c.lato.y, -c.lato.x);
            if v.iter().any(|o| {
                let e = DVec2::new(o.linea.p.x, o.linea.p.z);
                e.distance(qui) < 9.0
                    && DVec2::new(o.linea.lato.y, -o.linea.lato.x).dot(d) * o.verso * verso > 0.5
            }) {
                return;
            }
            v.push(Posto {
                strada,
                linea: c,
                verso,
                unico: st.senso_unico != 0,
                pedoni,
                fase: fase(centro, d),
            });
        };
        match nodo {
            Some((c, n)) if c.distance(q) < 7.0 => {
                for b in &n.bracci {
                    let da = rete.progressive[b.strada as usize][b.punto as usize];
                    metti(b.strada, da, -f64::from(b.verso), true, c);
                }
            }
            _ => {
                let Some((s, i, t, _)) = rete.piu_vicina(q.x, q.y, 6.0) else {
                    continue;
                };
                let cum = &rete.progressive[s as usize];
                let qui = cum[i as usize] + (cum[i as usize + 1] - cum[i as usize]) * t;
                let passaggio = strisce(rete, s, q)
                    .into_iter()
                    .map(|k| k - qui)
                    .filter(|d| d.abs() < 16.0 && d.abs() > 0.5)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                let st = &rete.regione.strade[s as usize];
                let verso = if st.senso_unico != 0 {
                    f64::from(st.senso_unico)
                } else if let Some(d) = passaggio {
                    d.signum()
                } else if let Some((c, _)) = nodo {
                    let k = campiona_a(st, cum, qui);
                    (c - q).dot(DVec2::new(k.lato.y, -k.lato.x)).signum()
                } else {
                    1.0
                };
                metti(s, qui, verso, false, nodo.map_or(q, |n| n.0));
                // senza incrocio è un semaforo per i pedoni: vale nei due sensi
                if passaggio.is_none() && nodo.is_none() && st.senso_unico == 0 {
                    metti(s, qui, -verso, false, q);
                }
            }
        }
    }
    v
}
