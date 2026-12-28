//! La vita del mondo nel gioco: lega `sg_vita` (solo numeri) a ciò che si vede, si sente e si urta.
//!
//! Con la densità a zero non si costruisce e non si calcola niente.

mod mezzi;
mod tasselli;
mod treni;
pub mod urti;
pub mod vetrina;
mod vivi;
pub mod voci;

use crate::guida::{Guida, Muovi};
use crate::occhio::Inquadratura;
use crate::qualita::{Prova, Scelte};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use sg_grafica::ambiente::Ambiente;
use sg_mondo::Magazzino;
use sg_mondo::spazio::SeguiOcchio;
use sg_vita::corsie::Corsie;
use sg_vita::lago::Lago;
use sg_vita::traffico::{Giocatore, Sguardo, Situazione, Traffico};
use sg_vita::treni::Treno;
use std::collections::HashMap;
use std::sync::Arc;
use urti::Ostacoli;

/// Tempo di processore speso dalla vita, sommato tra i sistemi: lo scrivono le fotografie.
pub mod tempi {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static NANO: AtomicU64 = AtomicU64::new(0);

    /// Conta finché resta in vita.
    pub struct Conta(std::time::Instant);
    pub fn conta() -> Conta {
        Conta(std::time::Instant::now())
    }
    impl Drop for Conta {
        fn drop(&mut self) {
            NANO.fetch_add(self.0.elapsed().as_nanos() as u64, Relaxed);
        }
    }
    /// Millisecondi dall'ultima lettura.
    pub fn leggi() -> f64 {
        NANO.swap(0, Relaxed) as f64 / 1e6
    }
}

/// Quanta vita chiede una fotografia (`None` = niente). Nel gioco comandano le impostazioni.
#[derive(Resource, Default)]
pub struct VitaDellaFoto(pub Option<f32>);

/// Quanta gente c'è in giro adesso, 0-1; 0 = tutto spento.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct Densita(pub f32);

enum Rete {
    Lavora(Task<DiRegione>),
    Pronta(DiRegione),
}

/// Ciò che si prepara una volta sola per regione.
#[derive(Clone)]
struct DiRegione {
    corsie: Arc<Corsie>,
    treni: Arc<Vec<Treno>>,
    lago: Arc<Lago>,
}

/// Il traffico della regione dove si è.
#[derive(Resource, Default)]
pub struct TrafficoVivo {
    reti: HashMap<usize, Rete>,
    regione: Option<usize>,
    pub traffico: Option<Traffico>,
    pub treni: Arc<Vec<Treno>>,
    pub lago: Option<Arc<Lago>>,
    /// Quanto si è tra un passo e l'altro.
    pub tra: f64,
    ultimo: Option<DVec3>,
    pronto: bool,
}

impl TrafficoVivo {
    /// Per le fotografie: la rete è pronta e le strade sono piene, oppure non serve.
    pub fn pronto(&self) -> bool {
        self.pronto
    }
}

fn densita(
    scelte: Res<Scelte>,
    prova: Res<Prova>,
    foto: Res<VitaDellaFoto>,
    guida: Res<Guida>,
    mut d: ResMut<Densita>,
) {
    // nei confronti con la fisica e nei benchmark guida il pilota automatico, che non sa evitare nessuno
    let q = if prova.0 {
        foto.0.unwrap_or(0.0)
    } else if guida.automatico.is_some() || guida.fissi.is_some() {
        0.0
    } else {
        scelte.0.partita.traffico
    };
    d.set_if_neq(Densita(q.clamp(0.0, 1.0)));
}

/// Quanto resta della regione di prima passando il confine: così non si cambia avanti e indietro.
const OLTRE: f64 = 150.0;

fn regione(mag: &Magazzino, attuale: Option<usize>, p: DVec3) -> Option<usize> {
    if let Some(i) = attuale
        && let Some(r) = mag.regioni().iter().find(|r| r.numero == i)
    {
        let c = r.regione.cuore;
        if p.x > c[0] - OLTRE && p.x < c[1] + OLTRE && p.z > c[2] - OLTRE && p.z < c[3] + OLTRE {
            return attuale;
        }
    }
    Some(mag.regione_qui(p.x, p.z)?.numero)
}

#[allow(clippy::too_many_arguments)]
fn traffico(
    tempo: Res<Time>,
    d: Res<Densita>,
    mag: Option<Res<Magazzino>>,
    guida: Res<Guida>,
    inq: Res<Inquadratura>,
    amb: Res<Ambiente>,
    prova: Res<Prova>,
    mut vivo: ResMut<TrafficoVivo>,
    (modelli, altri, mesh, fermi): (
        Option<Res<mezzi::FormeMezzi>>,
        Option<Res<vivi::FormeVivi>>,
        Res<Assets<Mesh>>,
        Res<tasselli::TasselliVivi>,
    ),
) {
    let Some(mag) = mag else { return };
    let vivo = &mut *vivo;
    vivo.pronto = modelli.is_some_and(|m| m.pronte(&mesh))
        && (d.0 <= 0.0
            || vivo.traffico.is_some() && fermi.completi && altri.is_some_and(|m| m.pronte(&mesh)));
    if d.0 <= 0.0 {
        if vivo.traffico.is_some() {
            *vivo = TrafficoVivo::default();
        }
        return;
    }
    let _conta = tempi::conta();
    // nelle fotografie si guarda da un'altra parte: la vita sta attorno all'occhio
    let centro = if prova.0 {
        inq.occhio
    } else {
        guida.posizione()
    };
    let Some(r) = regione(&mag, vivo.regione, centro) else {
        return;
    };
    let Some(reg) = mag.regioni().iter().find(|q| q.numero == r).cloned() else {
        return;
    };
    let di_qui = match vivo.reti.entry(r).or_insert_with(|| {
        Rete::Lavora(AsyncComputeTaskPool::get().spawn(async move {
            DiRegione {
                corsie: Arc::new(Corsie::nuove(&reg.rete)),
                treni: Arc::new(sg_vita::treni::treni(&reg.regione)),
                lago: Arc::new(sg_vita::lago::lago(&reg.regione)),
            }
        }))
    }) {
        Rete::Pronta(c) => c.clone(),
        Rete::Lavora(t) => {
            let Some(c) = block_on(poll_once(t)) else {
                return;
            };
            vivo.reti.insert(r, Rete::Pronta(c.clone()));
            c
        }
    };
    if vivo.regione != Some(r) {
        vivo.treni = di_qui.treni.clone();
        vivo.lago = Some(di_qui.lago.clone());
    }
    let corsie = di_qui.corsie;
    let q = Situazione {
        giocatore: Some(giocatore(&guida)),
        centro: glam::DVec3::from_array(centro.to_array()),
        sguardo: Some(sguardo(&inq)),
        tempo: amb.tempo,
        densita: d.0,
        ora: amb.ora,
    };
    let salto = vivo.ultimo.is_none_or(|u| u.distance(centro) > 150.0);
    vivo.ultimo = Some(centro);
    if vivo.regione != Some(r)
        && let Some(t) = &mut vivo.traffico
    {
        t.cambia_rete(corsie.clone());
    }
    vivo.regione = Some(r);
    let nuovo = vivo.traffico.is_none();
    let t = vivo
        .traffico
        .get_or_insert_with(|| Traffico::nuovo(corsie, 1));
    if salto || nuovo {
        // le strade si riempiono e girano un po' prima di farsi vedere
        t.svuota();
        t.prepara(&q, 12.0);
    }
    vivo.tra = t.avanza(tempo.delta_secs_f64(), &q);
}

fn giocatore(guida: &Guida) -> Giocatore {
    let v = guida.sim.veicolo();
    Giocatore {
        p: glam::DVec3::from_array(guida.posizione().to_array()),
        angolo: v.angolo,
        velocita: v.velocita,
        mezzo: urti::ingombro(&guida.sim),
    }
}

fn sguardo(inq: &Inquadratura) -> Sguardo {
    let a = (inq.guarda - inq.occhio).normalize_or(DVec3::NEG_Z);
    Sguardo {
        p: glam::DVec3::from_array(inq.occhio.to_array()),
        avanti: glam::DVec3::from_array(a.to_array()),
        coseno: 0.5,
    }
}

/// Le sagome vicine a chi gioca, per il prossimo passo della fisica.
fn ostacoli(
    vivo: Res<TrafficoVivo>,
    d: Res<Densita>,
    fermi: Res<tasselli::TasselliVivi>,
    amb: Res<Ambiente>,
    guida: Res<Guida>,
    mut o: ResMut<Ostacoli>,
) {
    if d.0 <= 0.0 && o.0.is_empty() {
        return;
    }
    let _conta = tempi::conta();
    o.0.clear();
    let p = glam::DVec3::from_array(guida.posizione().to_array());
    if let Some(t) = &vivo.traffico {
        o.0.extend(
            t.sagome()
                .map(|(_, s)| s)
                .filter(|s| s.centro.distance(p) < 30.0),
        );
    }
    o.0.extend(tasselli::sagome(&fermi, &d, p, 14.0));
    // i treni: solo se i binari sono vicini
    let t = f64::from(amb.tempo);
    for q in vivo.treni.iter() {
        let v = q.velocita(t).length();
        o.0.extend(
            q.vetture(t)
                .iter()
                .filter(|c| c.p.distance(p) < 40.0)
                .map(|c| c.sagoma(v)),
        );
    }
}

/// Dopo questo insieme le posizioni di tutti sono quelle del fotogramma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Vive;

pub struct VitaPlugin;

impl Plugin for VitaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VitaDellaFoto>()
            .init_resource::<Densita>()
            .init_resource::<TrafficoVivo>()
            .init_resource::<Ostacoli>()
            .add_plugins((
                mezzi::MezziPlugin,
                vetrina::VetrinaPlugin,
                tasselli::TasselliPlugin,
                treni::TreniPlugin,
                vivi::ViviPlugin,
            ))
            .add_systems(
                Update,
                (densita, traffico, ostacoli)
                    .chain()
                    .in_set(Vive)
                    .after(Muovi)
                    .before(SeguiOcchio),
            );
    }
}
