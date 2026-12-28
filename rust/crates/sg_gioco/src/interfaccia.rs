//! Il ponte tra il gioco e l'interfaccia (`sg_ui`): racconta agli strumenti come va la guida, fa quello che chiedono
//! menu e mappe, ferma il tempo in pausa, misura il caricamento e muove la telecamera nel garage.

use crate::benchmark::{Benchmark, Tipo};
use crate::guida::{Guida, Muovi, SuoloVivo, metti_su_strada};
use crate::occhio::Inquadratura;
use bevy::math::DVec3;
use bevy::prelude::*;
use sg_dati::coord::IdTassello;
use sg_fisica::Suolo;
use sg_grafica::ambiente::Ambiente;
use sg_grafica::comune::{BytePerFotogramma, InCompilazione};
use sg_grafica::finale::Finale;
use sg_mondo::pezzi::Raggi;
use sg_mondo::regioni::Meta;
use sg_mondo::{Magazzino, Mondo};
use sg_ui::{
    Avanzamento, Avvisi, Caduta, Interfaccia, InterfacciaPlugin, Pagina, Pausa, Richiesta,
    RigaEsito, Risultato, Schermo, Strumenti, VistaGarage,
};

/// Si comincia dal caricamento.
pub fn schermo_iniziale() -> Schermo {
    let mut s = Schermo::default();
    s.apri(Pagina::Caricamento);
    s
}

/// Quello che gli strumenti mostrano, preso dal veicolo.
pub fn strumenti_di(
    guida: &Guida,
    suolo: &SuoloVivo,
    amb: &Ambiente,
    prova: Option<String>,
) -> Strumenti {
    let v = guida.sim.veicolo();
    let s = v.scheda;
    let p = guida.posizione();
    let marcia = if v.velocita < -0.3 {
        "R".into()
    } else if s.marce.len() == 1 {
        "A".into()
    } else {
        v.marcia.to_string()
    };
    Strumenti {
        kmh: (v.velocita.abs() * 3.6) as f32,
        marcia,
        giri: ((v.giri - s.minimo) / (s.limitatore - s.minimo)).clamp(0.0, 1.0) as f32,
        su_strada: v.su_strada || v.in_aria,
        strada: suolo.suolo.nome(v.strada).to_string(),
        posizione: p.to_array(),
        angolo: v.angolo,
        mappa_impennate: v.mappa_impennate && v.ha_mappa_impennate(),
        caduta: guida
            .sim
            .danni()
            .messaggio
            .map(|(motivo, kmh, gravita)| Caduta {
                motivo: motivo.testo().into(),
                kmh,
                gravita,
            }),
        veicolo: Some(s.id),
        ora: amb.ora,
        notte: amb.notte,
        prova,
    }
}

fn racconta(
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    amb: Res<Ambiente>,
    bench: Res<Benchmark>,
    mut s: ResMut<Strumenti>,
    mut finali: Query<&mut Finale>,
) {
    let nuovi = strumenti_di(&guida, &suolo, &amb, bench.avanzamento());
    // oltre 1 la vista diventa nera
    let d = guida.sim.danni();
    let danno = if d.morto { 2.0 } else { d.annebbiamento as f32 };
    for mut f in &mut finali {
        if f.danno != danno {
            f.danno = danno;
        }
    }
    s.set_if_neq(nuovi);
}

/// In pausa il tempo del gioco si ferma: fisica, particelle, nuvole. L'interfaccia usa il tempo vero.
fn ferma_il_tempo(pausa: Res<Pausa>, mut tempo: ResMut<Time<Virtual>>) {
    if pausa.0 != tempo.is_paused() {
        if pausa.0 {
            tempo.pause();
        } else {
            tempo.unpause();
        }
    }
}

/// Quello che serve per andare in una regione non ancora caricata.
#[derive(bevy::ecs::system::SystemParam)]
struct Viaggio<'w> {
    meta: ResMut<'w, Meta>,
    schermo: ResMut<'w, Schermo>,
    avanzamento: ResMut<'w, Avanzamento>,
}

fn esegui(
    mut richieste: MessageReader<Richiesta>,
    mut guida: ResMut<Guida>,
    mut suolo: ResMut<SuoloVivo>,
    mag: Option<Res<Magazzino>>,
    mut inq: ResMut<Inquadratura>,
    mut bench: ResMut<Benchmark>,
    mut avvisi: ResMut<Avvisi>,
    mut esci: MessageWriter<AppExit>,
    mut viaggio: Viaggio,
) {
    // si parte quando la regione c'è, o quando si scopre che il suo pacchetto è rovinato
    if let (Some([x, z]), Some(m)) = (viaggio.meta.0, &mag)
        && (m.regione_qui(x, z).is_some() || !m.esiste(IdTassello::che_contiene(x, z)))
    {
        viaggio.meta.0 = None;
        if m.esiste(IdTassello::che_contiene(x, z))
            && metti_su_strada(&mut guida, &mut suolo, m, x, z).is_some()
        {
            inq.occhio = DVec3::ZERO;
        } else {
            avvisi.di("Qui vicino non ci sono strade");
        }
    }
    for r in richieste.read() {
        match r {
            // la regione non è caricata: si mostra il caricamento e si parte quando c'è
            Richiesta::Parti { x, z }
                if mag.as_ref().is_some_and(|m| {
                    m.esiste(IdTassello::che_contiene(*x, *z)) && m.regione_qui(*x, *z).is_none()
                }) =>
            {
                viaggio.meta.0 = Some([*x, *z]);
                *viaggio.avanzamento = Avanzamento::default();
                viaggio.schermo.apri(Pagina::Caricamento);
            }
            Richiesta::Parti { x, z } => {
                let messo = mag
                    .as_ref()
                    .and_then(|m| metti_su_strada(&mut guida, &mut suolo, m, *x, *z));
                if messo.is_some() {
                    // lontano da prima: la telecamera ci va di colpo
                    inq.occhio = DVec3::ZERO;
                } else {
                    avvisi.di("Qui vicino non ci sono strade");
                }
            }
            Richiesta::CambiaVeicolo(id) => {
                if guida.sim.veicolo().scheda.id != *id {
                    guida.sim.cambia_veicolo(*id);
                }
            }
            Richiesta::Benchmark => bench.richiesto = Some(Tipo::Percorso),
            Richiesta::MisuraScheda => bench.richiesto = Some(Tipo::Misura),
            // finché nessuno le accende in `Collegati` il menu non le può mandare
            Richiesta::ModalitaFoto | Richiesta::Aggiorna => warn!("{r:?}: non ancora collegata"),
            Richiesta::Esci => {
                esci.write(AppExit::Success);
            }
        }
    }
}

/// Finito il benchmark chiesto dal menu si mostra il risultato.
fn risultato(
    bench: Res<Benchmark>,
    mut schermo: ResMut<Schermo>,
    mut r: ResMut<Risultato>,
    mut prima: Local<bool>,
) {
    let gira = bench.in_corso();
    if *prima
        && !gira
        && !bench.poi_esci
        && let Some((file, esiti)) = &bench.ultimo
    {
        r.file = file.display().to_string();
        r.righe = esiti
            .iter()
            .map(|e| RigaEsito {
                nome: e.nome.clone(),
                fps: e.fps,
                media_ms: e.media_ms,
                p99_ms: e.p99_ms,
                blocchi: e.blocchi,
            })
            .collect();
        schermo.apri(Pagina::Esito);
    }
    *prima = gira;
}

/// Attesa più lunga del caricamento: dopo si guida lo stesso, il resto arriva intanto.
const PAZIENZA: f32 = 90.0;

#[derive(Default)]
struct Conto {
    /// Il massimo di pezzi mancanti visto finora: il tutto da cui si conta.
    tutti: usize,
    tempo: f32,
    /// Fotogrammi di fila con tutto pronto: le texture hanno bisogno di qualche giro.
    fermi: u32,
    ritmo: Option<(Raggi, usize)>,
}

/// Quanto manca davvero: pezzi di mondo, mappe, acque, case, veicolo, programmi della scheda video.
fn caricamento(
    tempo: Res<Time<Real>>,
    schermo: Res<Schermo>,
    bench: Res<Benchmark>,
    mag: Option<Res<Magazzino>>,
    mondo: Res<Mondo>,
    (mappe, acque, case, veicolo, compila): (
        Res<sg_mondo::mappe::MappeVive>,
        Res<sg_mondo::acque::Acque>,
        Res<sg_mondo::case::Case>,
        Res<crate::veicolo::VeicoloPronto>,
        Res<InCompilazione>,
    ),
    mut raggi: ResMut<Raggi>,
    mut byte: ResMut<BytePerFotogramma>,
    mut a: ResMut<Avanzamento>,
    mut avvisi: ResMut<Avvisi>,
    mut c: Local<Conto>,
    meta: Res<Meta>,
) {
    if a.finito || schermo.pagina() != Pagina::Caricamento {
        return;
    }
    if meta.0.is_some() {
        // si sta andando altrove: quello che c'è qui non conta. Il conto ricomincia quando si arriva
        let ritmo = c.ritmo.take();
        *c = Conto { ritmo, ..default() };
        a.parte = 0.05;
        a.testo = "Carico la regione".into();
        return;
    }
    c.tempo += tempo.delta_secs();
    // chiesto da riga di comando: il benchmark aspetta da sé che il mondo sia pronto
    if bench.in_corso() || bench.richiesto.is_some() {
        a.finito = true;
        return;
    }
    if mag.is_none_or(|m| m.vuoto()) {
        a.finito = true;
        avvisi.di("Mancano i dati del mondo: la cartella \"dati\" è vuota");
        return;
    }
    // finché non si guida si può lavorare in fretta: nessuno vede gli scatti
    if c.ritmo.is_none() {
        c.ritmo = Some((raggi.clone(), byte.0));
        // oltre 12 anche le mappe del suolo si scambiano di colpo, senza sfumare (`sg_mondo::mappe`)
        raggi.lavori = 16;
        raggi.per_fotogramma = 40;
        byte.0 = 40_000_000;
    }
    let mancano = mondo.in_corso + mondo.mancanti;
    c.tutti = c.tutti.max(mancano);
    let pezzi = if c.tutti == 0 {
        0.0
    } else {
        1.0 - mancano as f32 / c.tutti as f32
    };
    let passi = [
        (mondo.pronto(), "Costruisco strade, case e monti"),
        (case.pronte(), "Costruisco strade, case e monti"),
        (acque.pronte(), "Riempio laghi e fiumi"),
        (mappe.pronte(), "Stendo le fotografie aeree"),
        (veicolo.0, "Preparo la moto"),
        (compila.quanti() == 0, "Preparo la scheda video"),
    ];
    let fatti = passi.iter().filter(|p| p.0).count() as f32 / passi.len() as f32;
    a.parte = 0.6 * pezzi + 0.38 * fatti;
    let manca = passi.iter().find(|p| !p.0);
    let testo = manca.map_or("Ci siamo", |p| p.1);
    if a.testo != testo {
        a.testo = testo.into();
    }
    c.fermi = if manca.is_none() { c.fermi + 1 } else { 0 };
    if c.fermi > 4 || c.tempo > PAZIENZA {
        a.parte = 1.0;
        a.finito = true;
        if let Some((r, b)) = c.ritmo.take() {
            *raggi = r;
            byte.0 = b;
        }
    }
}

/// Nel garage la telecamera gira attorno al veicolo; il veicolo sta a destra dell'elenco.
fn telecamera_garage(
    v: Res<VistaGarage>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    mut inq: ResMut<Inquadratura>,
    mut prima: Local<bool>,
) {
    if !v.attiva {
        if *prima {
            *prima = false;
            inq.segue = true;
            inq.occhio = DVec3::ZERO;
        }
        return;
    }
    *prima = true;
    inq.segue = false;
    let p = guida.posizione();
    let auto = guida.sim.veicolo().scheda.auto();
    let raggio = if auto { 6.8 } else { 4.3 };
    let a = f64::from(v.angolo) + guida.sim.veicolo().angolo + 0.7;
    let verso = DVec3::new(a.sin(), 0.0, a.cos());
    let mut occhio = p + verso * raggio + DVec3::Y * 1.25;
    let suola = suolo.suolo.quota_suolo(occhio.x, occhio.z, occhio.y).y;
    occhio.y = occhio.y.max(suola + 0.4);
    // si guarda un poco a sinistra: così il veicolo finisce nella parte libera dello schermo
    let destra = DVec3::new(verso.z, 0.0, -verso.x);
    inq.occhio = occhio;
    inq.guarda = p + DVec3::Y * 0.45 - destra * raggio * 0.2;
    inq.su = Vec3::Y;
    inq.fov = 52.0;
}

pub struct PontePlugin;

impl Plugin for PontePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(sg_ui::mappa::CartellaRisorse(crate::percorsi::risorse()))
            .add_plugins(InterfacciaPlugin)
            .add_systems(PreUpdate, ferma_il_tempo)
            .add_systems(
                Update,
                (
                    (esegui, telecamera_garage)
                        .chain()
                        .after(Interfaccia::Comandi)
                        .before(Interfaccia::Disegno),
                    racconta
                        .after(Muovi)
                        .after(esegui)
                        .before(Interfaccia::Disegno),
                    (caricamento, risultato).before(Interfaccia::Comandi),
                ),
            );
    }
}
