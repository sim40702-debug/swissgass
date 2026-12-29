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
    casco: bool,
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
        casco,
        prova,
    }
}

fn racconta(
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    amb: Res<Ambiente>,
    bench: Res<Benchmark>,
    vista: Res<crate::occhio::Vista>,
    mut s: ResMut<Strumenti>,
    mut finali: Query<&mut Finale>,
) {
    let nuovi = strumenti_di(
        &guida,
        &suolo,
        &amb,
        *vista == crate::occhio::Vista::Casco,
        bench.avanzamento(),
    );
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
    risultato: Res<'w, Risultato>,
}

/// Mette un testo negli appunti. Su Linux restano pieni solo finché il gioco è aperto: per questo non si butta via mai.
fn copia(testo: &str) -> Result<(), arboard::Error> {
    static APPUNTI: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);
    let mut a = APPUNTI
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let c = match a.take() {
        Some(c) => c,
        None => arboard::Clipboard::new()?,
    };
    a.insert(c).set_text(testo)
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
            inq.riparti = true;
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
                    inq.riparti = true;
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
            // lo fa `foto.rs`
            Richiesta::Scatta => {}
            // li fanno `aggiornamenti.rs` e `regioni.rs`
            Richiesta::CercaAggiornamenti
            | Richiesta::ScaricaAggiornamento
            | Richiesta::InstallaAggiornamento
            | Richiesta::PaginaVersioni
            | Richiesta::ElencoRegioni
            | Richiesta::ScaricaRegione(_)
            | Richiesta::FermaRegione(_) => {}
            Richiesta::CopiaRisultato => avvisi.di(match copia(&viaggio.risultato.testo) {
                Ok(()) => "Copiato: incollalo dove vuoi",
                Err(e) => {
                    warn!("appunti: {e}");
                    "Non riesco a copiare: il testo sta nel file"
                }
            }),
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
        && let Some((file, testo, esiti)) = &bench.ultimo
    {
        r.testo.clone_from(testo);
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

/// Pacchetti che non si sono potuti aprire all'avvio.
#[derive(Resource, Default)]
pub struct DatiRovinati(pub Vec<String>);

/// Se manca solo qualcosa si gioca lo stesso, ma lo si dice.
pub(crate) fn dati_rovinati(
    r: Option<Res<DatiRovinati>>,
    mag: Option<Res<Magazzino>>,
    mut a: ResMut<Avanzamento>,
) {
    let (Some(r), Some(m)) = (r, mag) else { return };
    if !r.0.is_empty() && !m.vuoto() {
        a.errore = Some(format!(
            "Una parte dei dati del mondo è rovinata o manca ({}). Scarica di nuovo il gioco; se vai avanti, lì non troverai niente.",
            r.0.join(", ")
        ));
    }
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
    mut c: Local<Conto>,
    meta: Res<Meta>,
) {
    if a.finito {
        return;
    }
    if schermo.pagina() != Pagina::Caricamento {
        // chi gioca ha scelto di andare avanti lo stesso
        a.finito = a.errore.is_some();
        return;
    }
    a.secondi += tempo.delta_secs();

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
    if a.errore.is_some() {
        return;
    }
    if mag.is_none_or(|m| m.vuoto()) {
        a.errore = Some(
            "Mancano i dati del mondo. Scarica di nuovo il gioco e installalo da capo: le tue impostazioni restano.".into(),
        );
        return;
    }
    if compila.rotti() {
        a.errore = Some(
            "La scheda video non accetta un pezzo del gioco. Aggiorna i driver della scheda video e riprova.".into(),
        );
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

/// Quanto ci si allontana per vedere tutto il veicolo (m), dal suo passo: le moto sporgono circa 65 cm oltre i perni, la
/// macchina due metri.
fn distanza_garage(s: &sg_fisica::Scheda) -> f64 {
    let lungo = s.passo + if s.auto() { 1.95 } else { 0.65 };
    lungo * if s.auto() { 1.62 } else { 1.9 } + 0.2
}

/// Nel garage la telecamera gira attorno al veicolo, che sta tra l'elenco e la scheda.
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
            inq.riparti = true;
        }
        return;
    }
    *prima = true;
    inq.segue = false;
    let p = guida.posizione();
    let s = guida.sim.veicolo().scheda;
    let raggio = distanza_garage(s);
    // si comincia di tre quarti, dal davanti
    let a = f64::from(v.angolo) + guida.sim.veicolo().angolo + 3.8;
    let verso = DVec3::new(a.sin(), 0.0, a.cos());
    let (alto, mezzo) = if s.auto() { (1.55, 0.55) } else { (1.15, 0.72) };
    let centro = p + DVec3::Y * mezzo;
    let lontano = p + verso * raggio + DVec3::Y * alto;
    // un muro in mezzo: ci si ferma prima
    let mut occhio = lontano;
    for k in 6..=20 {
        let q = centro.lerp(lontano, f64::from(k) / 20.0);
        if suolo.suolo.dentro_edificio(q.x, q.z, q.y) {
            occhio = centro.lerp(lontano, (f64::from(k) - 1.5) / 20.0);
            break;
        }
    }
    let suola = suolo.suolo.quota_suolo(occhio.x, occhio.z, occhio.y).y;
    occhio.y = occhio.y.max(suola + 0.4);
    let destra = DVec3::new(verso.z, 0.0, -verso.x);
    inq.occhio = occhio;
    inq.guarda = centro + destra * raggio * 0.035;
    inq.su = Vec3::Y;
    inq.fov = 48.0;
}

/// Le tre luci del garage: due dalla parte di chi guarda (sinistra e destra), una dietro che stacca il veicolo dallo sfondo.
#[derive(Component)]
struct LuceGarage(u8);

/// Con il sole aiutano appena; di notte e in galleria fanno quasi tutto. Si regolano sull'esposizione della telecamera.
fn luci_garage(
    v: Res<VistaGarage>,
    guida: Res<Guida>,
    inq: Res<Inquadratura>,
    amb: Res<Ambiente>,
    gpu: Res<sg_grafica::ambiente::AmbienteGpu>,
    radice: Res<sg_mondo::spazio::Radice>,
    mut luci: Query<(
        Entity,
        &LuceGarage,
        &mut Transform,
        &mut big_space::prelude::CellCoord,
        &mut SpotLight,
    )>,
    mut commands: Commands,
) {
    if !v.attiva {
        for l in &luci {
            commands.entity(l.0).despawn();
        }
        return;
    }
    if luci.is_empty() {
        for quale in 0..3 {
            commands.spawn((
                LuceGarage(quale),
                SpotLight {
                    intensity: 0.0,
                    range: 16.0,
                    outer_angle: 0.62,
                    inner_angle: 0.3,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::default(),
                big_space::prelude::CellCoord::default(),
                ChildOf(radice.0),
            ));
        }
        return;
    }
    let centro = guida.posizione() + DVec3::Y * 0.6;
    let verso = (inq.occhio - centro) * DVec3::new(1.0, 0.0, 1.0);
    let raggio = verso.length().max(1.0);
    let verso = verso / raggio;
    let destra = DVec3::new(verso.z, 0.0, -verso.x);
    let buio = sg_grafica::ambiente::luci_accese(&amb).max(amb.al_coperto);
    // lux che servono perché una vernice chiara arrivi vicino al bianco
    let lux = 2.6 / gpu.sh[2].w.max(1e-7);
    for (_, l, mut t, mut c, mut luce) in &mut luci {
        let (posto_vero, forza) = match l.0 {
            0 => (
                centro + verso * raggio * 0.8 - destra * raggio * 0.55 + DVec3::Y * 2.2,
                0.8,
            ),
            1 => (
                centro + verso * raggio * 0.6 + destra * raggio * 0.75 + DVec3::Y * 1.6,
                0.6,
            ),
            _ => (
                centro - verso * raggio * 0.8 + destra * raggio * 0.5 + DVec3::Y * 2.6,
                0.55,
            ),
        };
        let (cella, scarto) = sg_mondo::spazio::posto(posto_vero);
        c.set_if_neq(cella);
        *t = Transform::from_translation(scarto).looking_to(
            (centro - posto_vero).as_vec3().normalize_or(Vec3::NEG_Y),
            Vec3::Y,
        );
        let d2 = (centro - posto_vero).length_squared() as f32;
        luce.intensity = lux * forza * (0.12 + 0.88 * buio) * d2 * 4.0 * std::f32::consts::PI;
    }
}

/// I sistemi del ponte: dopo i comandi dell'interfaccia, prima che disegni.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ponte;

pub struct PontePlugin;

impl Plugin for PontePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(sg_ui::mappa::CartellaRisorse(crate::percorsi::risorse()))
            .add_plugins((InterfacciaPlugin, crate::foto::FotoPlugin))
            .add_systems(Startup, dati_rovinati)
            .configure_sets(
                Update,
                Ponte
                    .after(Interfaccia::Comandi)
                    .before(Interfaccia::Disegno),
            )
            .add_systems(PreUpdate, ferma_il_tempo)
            .add_systems(
                Update,
                (
                    (esegui, telecamera_garage, luci_garage)
                        .chain()
                        .in_set(Ponte),
                    racconta
                        .after(Muovi)
                        .after(esegui)
                        .before(Interfaccia::Disegno),
                    (caricamento, risultato).before(Interfaccia::Comandi),
                ),
            );
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn nel_garage_ci_stanno_tutti() {
        for id in sg_fisica::ORDINE {
            let s = id.scheda();
            let d = distanza_garage(s);
            let lungo = s.passo + if s.auto() { 1.95 } else { 0.65 };
            // l'angolo che il veicolo occupa di fianco sta nella metà libera di uno schermo 16:9 a 48 gradi
            let occupa = 2.0 * (lungo / 2.0 / d).atan().to_degrees();
            assert!(
                (26.0..38.0).contains(&occupa),
                "{id:?}: {occupa:.0} gradi da {d:.1} m"
            );
        }
    }
}
