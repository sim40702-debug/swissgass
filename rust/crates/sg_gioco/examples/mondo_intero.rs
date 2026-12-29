//! Il gioco intero senza scheda video, guidando attraverso il confine tra due regioni: quanto lavora il filo principale a ogni
//! fotogramma, quanto resta indietro chi costruisce il mondo, quanta memoria del processore si usa.
//!
//! `cargo run -p sg_gioco --profile prova --example mondo_intero -- [CARTELLA_DATI] [VOLTE_PIÙ_IN_FRETTA] [KM/H]`
#![allow(clippy::unwrap_used)]

use bevy::asset::RenderAssetUsages;
use bevy::ecs::schedule::SingleThreadedExecutor;
use bevy::math::DVec2;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use sg_gioco::guida::{Guida, SuoloVivo, metti_su_strada};
use sg_grafica::comune::CodaScritture;
use sg_mondo::percorso::{Grafo, PilotaAutomatico};
use sg_mondo::{Magazzino, Mondo, processore_ms};
use std::time::{Duration, Instant};

const DA: DVec2 = DVec2::new(5200.0, -900.0);
const A: DVec2 = DVec2::new(12_500.0, -900.0);

/// Millisecondi che il filo ha passato in coda per un processore occupato da altri (Linux).
fn coda_ms() -> f64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split(' ').nth(1)?.parse::<f64>().ok())
        .map_or(0.0, |ns| ns / 1e6)
}

fn memoria() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ')
        .nth(1)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 4096.0
        / 1e6
}

/// Quello che andrebbe alla scheda video si butta: nel gioco vero non resta nella memoria del processore.
fn butta(
    mut nuove: MessageReader<AssetEvent<Mesh>>,
    mut forme: ResMut<Assets<Mesh>>,
    coda: Res<CodaScritture>,
    mut byte: Local<u64>,
) {
    coda.0.lock().unwrap().clear();
    for e in nuove.read() {
        if let AssetEvent::Added { id } = e
            && let Some(mut m) = forme.get_mut(*id)
        {
            *byte += m.get_vertex_buffer_size() as u64;
            *m = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            );
        }
    }
}

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let numero = |i: usize, v: f64| arg.get(i).map_or(v, |s| s.parse().unwrap());
    let (fretta, kmh) = (numero(1, 6.0), numero(2, 90.0));
    let dt = 1.0 / 60.0;
    let mut app = sg_gioco::app::senza_scheda();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs_f64(dt),
    ))
    .add_systems(Last, butta);
    app.finish();
    app.cleanup();
    // tutti i sistemi su questo filo: così il tempo di processore del filo è tutto il lavoro del fotogramma, e il carico degli
    // altri programmi non conta. Nel gioco i sistemi vanno in parallelo: il fotogramma vero dura meno.
    for (_, s) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        s.set_executor(SingleThreadedExecutor::new());
    }
    let w = app.world_mut();
    let mag = w.resource::<Magazzino>().clone();
    let percorso = PilotaAutomatico::nuovo(
        Grafo::completo(&mag).giro(&[DA.to_array(), A.to_array()]),
        kmh / 3.6,
    );
    println!("percorso di {:.1} km", percorso.lunghezza() / 1000.0);
    w.resource_scope(|w, mut g: Mut<Guida>| {
        let mut s = w.resource_mut::<SuoloVivo>();
        metti_su_strada(&mut g, &mut s, &mag, DA.x, DA.y).unwrap();
        let (d, q) = (percorso.direzione(1.0), percorso.punto(1.0));
        g.sim.posiziona(sg_fisica::PuntoStrada {
            posizione: q.to_array(),
            direzione: d.to_array(),
        });
        g.automatico = Some(percorso);
    });
    // caricamento iniziale, fermi
    let inizio = Instant::now();
    let mut giri = 0;
    while !app.world().resource::<Mondo>().pronto() && inizio.elapsed().as_secs() < 90 {
        app.world_mut()
            .resource_mut::<Guida>()
            .sim
            .imposta_velocita(0.0);
        app.update();
        giri += 1;
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "pronto in {:.1} s ({giri} fotogrammi), {:.0} MB",
        inizio.elapsed().as_secs_f64(),
        memoria()
    );

    let (mut tempi, mut indietro, mut massima) = (Vec::new(), Vec::new(), 0.0f64);
    let mut generazione = mag.generazione();
    let partito = Instant::now();
    let mut tempo = 0.0;
    let (mut peggio_fermo, mut fermi) = ((0.0f64, 0.0), 0);
    loop {
        tempo += dt;
        let anticipo = tempo / fretta - partito.elapsed().as_secs_f64();
        if anticipo > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(anticipo));
        }
        let (t, c, o) = (processore_ms(), coda_ms(), Instant::now());
        app.update();
        let ms = processore_ms() - t;
        // né al lavoro né in coda: fermo ad aspettare un altro filo (un lucchetto, un compito)
        let fermo = o.elapsed().as_secs_f64() * 1000.0 - ms - (coda_ms() - c);
        if fermo > peggio_fermo.0 {
            peggio_fermo = (fermo, tempo);
        }
        fermi += usize::from(fermo > 8.0);
        if ms > 25.0 {
            println!("  fotogramma da {ms:.1} ms a {tempo:.1} s");
        }
        tempi.push((ms, tempo));
        let w = app.world();
        let m = w.resource::<Mondo>();
        indietro.push(m.mancanti + m.in_corso);
        if tempi.len() % 30 == 0 {
            massima = massima.max(memoria());
        }
        let g = w.resource::<Guida>();
        if mag.generazione() != generazione {
            generazione = mag.generazione();
            println!(
                "  {tempo:.0} s: {} regioni, {:.0} MB",
                mag.regioni().len(),
                memoria()
            );
        }
        if g.automatico.as_ref().is_none_or(PilotaAutomatico::finito) || tempo > 900.0 {
            break;
        }
    }
    let media = tempi.iter().map(|t| t.0).sum::<f64>() / tempi.len() as f64;
    tempi.sort_by(|a, b| a.0.total_cmp(&b.0));
    let q = |f: f64| tempi[((tempi.len() - 1) as f64 * f) as usize].0;
    println!(
        "{:.0} s di gioco in {:.0} s, {} tasselli in memoria",
        tempo,
        partito.elapsed().as_secs_f64(),
        mag.quanti()
    );
    println!(
        "processore per fotogramma, tutti i sistemi in fila: media {media:.2} ms, mediana {:.2}, 99 % {:.2}, 99,9 % {:.2}; i peggiori {:?}",
        q(0.5),
        q(0.99),
        q(0.999),
        tempi
            .iter()
            .rev()
            .take(6)
            .map(|t| format!("{:.1} ms a {:.0} s", t.0, t.1))
            .collect::<Vec<_>>()
    );
    println!(
        "fermo ad aspettare altri fili: al massimo {:.1} ms (a {:.0} s), {fermi} fotogrammi oltre 8 ms",
        peggio_fermo.0, peggio_fermo.1
    );
    indietro.sort_unstable();
    println!(
        "pezzi di mondo ancora da finire: mediana {}, 99 % {}, massimo {}",
        indietro[indietro.len() / 2],
        indietro[indietro.len() * 99 / 100],
        indietro[indietro.len() - 1]
    );
    println!(
        "memoria massima {massima:.0} MB; attese del disco {}",
        app.world().resource::<SuoloVivo>().attese
    );
}
