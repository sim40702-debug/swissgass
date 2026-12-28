//! Il verde attorno a chi gioca: decide quali pezzi servono (alberi per tassello, sottobosco ed erba a celle, macchie di
//! bosco lontane), li prepara in secondo piano e li consegna a `sg_grafica::verde`.

use crate::magazzino::{Magazzino, distanza};
use crate::pezzi::Raggi;
use crate::spazio::{PosizioneOcchio, SeguiOcchio};
use crate::verde_posti::{self as posti, LATO_ERBA, LATO_MACCHIE, LATO_SOTTO};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_grafica::verde::{ImmaginiNatura, Mazzo, QualitaVerde, Verde};
use std::collections::HashMap;

/// Fin dove si prepara il sottobosco (m).
const RAGGIO_SOTTO: f64 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Che {
    Alberi,
    Sotto,
    Erba,
    Macchie,
}

impl Che {
    fn lato(self) -> f64 {
        match self {
            Che::Alberi => LATO_TASSELLO,
            Che::Sotto => LATO_SOTTO,
            Che::Erba => LATO_ERBA,
            Che::Macchie => LATO_MACCHIE,
        }
    }
}

type Chiave = (Che, i32, i32);

enum Stato {
    InCorso(Task<Option<Mazzo>>),
    /// Pezzo consegnato, o niente da disegnare qui.
    Fatto(Option<u16>),
}

#[derive(Resource, Default)]
pub struct VerdeVivo {
    posti: HashMap<Chiave, Stato>,
    mancanti: usize,
    in_corso: usize,
    /// [`Magazzino::confini`] all'ultimo giro.
    confini: u32,
    /// Generazione delle regioni all'ultimo giro.
    regioni: u32,
    visto: bool,
    /// Dove si è deciso l'ultima volta che cosa serve.
    deciso: Option<bevy::math::DVec3>,
}

impl VerdeVivo {
    /// Tutto ciò che serve attorno al punto attuale è piantato.
    pub fn pronto(&self) -> bool {
        self.visto && self.mancanti == 0 && self.in_corso == 0
    }
    pub fn stato(&self) -> String {
        format!(
            "verde: {} pezzi, {} in corso, {} da fare",
            self.posti.len(),
            self.in_corso,
            self.mancanti
        )
    }
}

/// Celle di lato `lato` con un punto entro `raggio` da (x, z).
fn attorno(x: f64, z: f64, lato: f64, raggio: f64, mut f: impl FnMut(i32, i32, f64)) {
    let da = |v: f64| ((v - raggio) / lato).floor() as i32;
    let a = |v: f64| ((v + raggio) / lato).floor() as i32;
    for iz in da(z)..=a(z) {
        for ix in da(x)..=a(x) {
            let d = |v: f64, m: f64| (m - v).max(v - m - lato).max(0.0);
            let dist = d(x, ix as f64 * lato).hypot(d(z, iz as f64 * lato));
            if dist <= raggio {
                f(ix, iz, dist);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn aggiorna(
    mag: Option<Res<Magazzino>>,
    natura: Option<Res<ImmaginiNatura>>,
    occhio: Res<PosizioneOcchio>,
    raggi: Res<Raggi>,
    q: Res<QualitaVerde>,
    mut verde: ResMut<Verde>,
    mut vivo: ResMut<VerdeVivo>,
    mut servono: Local<HashMap<Chiave, f64>>,
) {
    let _orologio = crate::Orologio::di("verde");
    let Some(mag) = mag else { return };
    vivo.visto = true;
    if natura.is_none() {
        return;
    }
    let o = occhio.0;
    let vivo = &mut *vivo;
    // fermi e senza lavori: niente da decidere (i conti si rifanno ogni 3 m)
    if vivo.confini != mag.confini() {
        // dove prima non c'erano dati adesso possono esserci
        vivo.confini = mag.confini();
        vivo.posti.retain(|_, s| !matches!(s, Stato::Fatto(None)));
    }
    let regioni = std::mem::replace(&mut vivo.regioni, mag.generazione());
    if regioni == vivo.regioni
        && vivo.in_corso == 0
        && vivo.mancanti == 0
        && vivo.deciso.is_some_and(|d| d.distance(o) < 3.0)
        && !q.is_changed()
    {
        return;
    }
    // 1. lavori finiti
    let mut consegnati = 0;
    let mut in_corso = 0;
    for (k, s) in &mut vivo.posti {
        if let Stato::InCorso(t) = s {
            if consegnati < raggi.per_fotogramma * 2
                && let Some(m) = block_on(poll_once(t))
            {
                consegnati += 1;
                let pezzo = m.filter(|m| !m.vuoto()).and_then(|m| {
                    let n = verde.metti(m);
                    if n.is_none() {
                        warn!("verde: non c'è più posto per {k:?}");
                    }
                    n
                });
                *s = Stato::Fatto(pezzo);
            } else {
                in_corso += 1;
            }
        }
    }
    vivo.deciso = Some(o);
    // 2. che cosa serve: più piccolo il numero, prima si fa
    servono.clear();
    attorno(o.x, o.z, LATO_TASSELLO, q.alberi as f64, |ix, iz, d| {
        if mag.viva(IdTassello::new(ix, iz)) {
            servono.insert((Che::Alberi, ix, iz), d);
        }
    });
    attorno(o.x, o.z, LATO_SOTTO, RAGGIO_SOTTO, |ix, iz, d| {
        servono.insert((Che::Sotto, ix, iz), d * 1.5);
    });
    attorno(o.x, o.z, LATO_ERBA, q.erba as f64 + 8.0, |ix, iz, d| {
        servono.insert((Che::Erba, ix, iz), d);
    });
    // le macchie cominciano dove gli alberi si diradano
    let da = q.alberi as f64 * 0.62 - LATO_MACCHIE * 0.75;
    attorno(o.x, o.z, LATO_MACCHIE, q.macchie as f64, |ix, iz, d| {
        if d > da {
            servono.insert((Che::Macchie, ix, iz), 600.0 + d * 0.3);
        }
    });
    // dove la regione sta ancora arrivando si aspetta: se no lì resterebbe il vuoto
    servono.retain(|k, _| {
        let l = k.0.lato();
        let id = IdTassello::che_contiene((k.1 as f64 + 0.5) * l, (k.2 as f64 + 0.5) * l);
        !mag.esiste(id) || mag.viva(id)
    });
    // 3. via ciò che è lontano (con un margine: non si rifà avanti e indietro)
    vivo.posti.retain(|k, s| {
        if servono.contains_key(k) {
            return true;
        }
        let (lato, mezzo) = (k.0.lato(), k.0.lato() * 0.5);
        let d = (k.1 as f64 * lato + mezzo - o.x).hypot(k.2 as f64 * lato + mezzo - o.z);
        let tieni = match k.0 {
            Che::Alberi => distanza(IdTassello::new(k.1, k.2), o.x, o.z) < q.alberi as f64 + 250.0,
            Che::Sotto => d < RAGGIO_SOTTO + lato * 1.4,
            Che::Erba => d < q.erba as f64 + lato * 1.5,
            Che::Macchie => d < q.macchie as f64 + lato && d > da - lato * 1.5,
        };
        if !tieni && let Stato::Fatto(Some(n)) = s {
            verde.togli(*n);
        }
        tieni
    });
    // 4. lavori nuovi, dal più vicino
    let mut da_fare: Vec<(Chiave, f64)> = servono
        .iter()
        .filter(|(k, _)| !vivo.posti.contains_key(*k))
        .map(|(k, d)| (*k, *d))
        .collect();
    da_fare.sort_by(|a, b| a.1.total_cmp(&b.1));
    vivo.mancanti = da_fare.len() + mag.in_arrivo();
    for (k, _) in da_fare {
        if in_corso >= raggi.lavori {
            break;
        }
        in_corso += 1;
        vivo.mancanti -= 1;
        let m = mag.clone();
        let t = AsyncComputeTaskPool::get().spawn(async move {
            match k.0 {
                Che::Alberi => posti::alberi(&m, IdTassello::new(k.1, k.2)),
                Che::Sotto => posti::sottobosco(&m, k.1, k.2),
                Che::Erba => posti::erba(&m, k.1, k.2),
                Che::Macchie => posti::macchie_lontane(&m, k.1, k.2),
            }
        });
        vivo.posti.insert(k, Stato::InCorso(t));
    }
    vivo.in_corso = in_corso;
}

pub struct VerdePlugin;

impl Plugin for VerdePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VerdeVivo>()
            .add_systems(Update, aggiorna.before(SeguiOcchio));
    }
}
