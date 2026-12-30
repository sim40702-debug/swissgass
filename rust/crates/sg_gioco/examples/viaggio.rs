//! Da Locarno a Bellinzona e ritorno senza disegnare: la moto vera con il pilota automatico, le regioni e i tasselli caricati
//! in secondo piano come nel gioco. Conta cadute, incastri, scalini al confine, tempo del caricamento nel fotogramma, memoria.
//!
//! `cargo run -p sg_gioco --profile prova --example viaggio -- [CARTELLA_DATI] [VOLTE_PIÙ_IN_FRETTA_DEL_VERO] [KM/H]`
//! Il tempo del gioco corre al massimo tante volte più in fretta di quello vero: chi carica ha così meno tempo che nel gioco.
#![allow(clippy::unwrap_used)]

use bevy::math::{DVec2, DVec3};
use bevy::tasks::{AsyncComputeTaskPool, TaskPoolBuilder};
use sg_fisica::{Comandi, Evento, IdVeicolo, Simulatore, Suolo};
use sg_gioco::guida::{Guida, SuoloVivo, metti_su_strada};
use sg_mondo::percorso::{Grafo, PilotaAutomatico};
use sg_mondo::{Magazzino, regioni::segui};
use std::time::Instant;

const DT: f64 = 1.0 / 60.0;
const LOCARNO: DVec2 = DVec2::new(804.0, -18.0);
const BELLINZONA: DVec2 = DVec2::new(18_300.0, -3_100.0);

fn memoria() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ')
        .nth(1)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 4096.0
        / 1e6
}

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let numero = |i: usize, v: f64| arg.get(i).map_or(v, |s| s.parse().unwrap());
    let (fretta, kmh) = (numero(1, 25.0), numero(2, 90.0));
    AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(2).build());
    let inizio = Instant::now();
    let (mag, errori) = Magazzino::apri(std::path::Path::new(arg.first().map_or("dati", |s| s)));
    for e in errori {
        eprintln!("{e}");
    }
    println!(
        "aperti {} pacchetti in {:.0} ms, {:.0} MB",
        mag.scaffali().len(),
        inizio.elapsed().as_secs_f64() * 1000.0,
        memoria()
    );
    // con SG_GIRO tutto il cantone: Locarno, Bellinzona, Lugano, Mendrisio, Lugano, Biasca, Airolo
    let tappe = if std::env::var_os("SG_GIRO").is_some() {
        let v = |e: f64, n: f64| <[f64; 2]>::from(sg_dati::coord::da_lv95(e, n));
        vec![
            LOCARNO.to_array(),
            BELLINZONA.to_array(),
            v(2_717_000.0, 1_096_000.0),
            v(2_720_000.0, 1_081_000.0),
            v(2_717_000.0, 1_096_000.0),
            v(2_718_300.0, 1_135_000.0),
            v(2_690_000.0, 1_153_400.0),
        ]
    } else {
        vec![
            LOCARNO.to_array(),
            BELLINZONA.to_array(),
            LOCARNO.to_array(),
        ]
    };
    let punti = Grafo::completo(&mag).giro(&tappe);
    let mut auto = PilotaAutomatico::nuovo(punti, kmh / 3.6);
    println!("percorso di {:.1} km", auto.lunghezza() / 1000.0);
    assert!(
        auto.lunghezza() > 30_000.0,
        "manca la strada tra le due città"
    );

    let mut guida = Guida {
        sim: Simulatore::new(IdVeicolo::Sm450, 1),
        ..Default::default()
    };
    let mut suolo = SuoloVivo::default();
    // per confronto: la regola di appoggio di Locarno dappertutto
    if std::env::var_os("SG_PRECISO").is_some() {
        suolo.suolo.imposta_appoggio_preciso(true);
    }
    metti_su_strada(&mut guida, &mut suolo, &mag, LOCARNO.x, LOCARNO.y).unwrap();
    let rimetti = |guida: &mut Guida, suolo: &SuoloVivo, auto: &PilotaAutomatico, s: f64| {
        let (d, q) = (auto.direzione(s), auto.punto(s));
        guida.sim.posiziona(sg_fisica::PuntoStrada {
            posizione: [q.x, suolo.suolo.quota_suolo(q.x, q.z, q.y).y, q.z],
            direzione: d.to_array(),
        });
    };
    rimetti(&mut guida, &suolo, &auto, 1.0);
    suolo.attese = 0;

    let (mut cadute, mut fermi, mut salti, mut sprofonda) = (0, 0, 0, 0);
    let (mut peggio, mut tempi) = ((0.0f64, 0.0), Vec::new());
    let (mut massima, mut regioni_max) = (memoria(), 0);
    let (mut attraversati, mut scalino) = (0, 0.0f64);
    let mut generazione = mag.generazione();
    let (mut lento, mut tempo) = (0.0, 0.0);
    let mut prima = guida.posizione();
    let padrone = |p: DVec3| mag.padrone(sg_dati::coord::IdTassello::che_contiene(p.x, p.z));
    let partito = Instant::now();
    while !auto.finito() {
        tempo += DT;
        let anticipo = tempo / fretta - partito.elapsed().as_secs_f64();
        if anticipo > 0.002 {
            std::thread::sleep(std::time::Duration::from_secs_f64(anticipo));
        }
        let p = guida.posizione();
        // quello che il gioco fa nel fotogramma per il caricamento
        let t = Instant::now();
        segui(&mag, p.x, p.z);
        suolo.segui(&mag, p.x, p.z);
        mag.sfoltisci(p.x, p.z, 2600.0);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        tempi.push(ms);
        if ms > peggio.0 {
            peggio = (ms, auto.fatti);
        }
        let v = *guida.sim.veicolo();
        let c = auto.guida(p, v.angolo, v.velocita);
        let com = Comandi {
            gas: c.gas,
            freno_davanti: c.freno,
            sterzo: c.sterzo,
            ..Default::default()
        };
        guida.sim.avanza(DT, &com, &suolo.suolo);
        let ora = guida.posizione();
        assert!(ora.is_finite(), "posizione impossibile");
        if mag.generazione() != generazione {
            generazione = mag.generazione();
            regioni_max = regioni_max.max(mag.regioni().len());
            println!(
                "  km {:5.1}: {} regioni caricate, {:.0} MB",
                auto.fatti / 1000.0,
                mag.regioni().len(),
                memoria()
            );
        }
        if tempi.len() % 60 == 0 {
            massima = massima.max(memoria());
        }
        if padrone(prima) != padrone(ora) {
            attraversati += 1;
            // la strada sotto le ruote vista un passo prima e uno dopo il confine
            let (a, b) = (
                suolo.suolo.quota_suolo(prima.x, prima.z, prima.y).y,
                suolo.suolo.quota_suolo(ora.x, ora.z, ora.y).y,
            );
            let passo = (ora.x - prima.x).hypot(ora.z - prima.z);
            let resto = ((b - a).abs() - passo * 0.12).max(0.0);
            scalino = scalino.max(resto);
            println!(
                "  confine in {:.0} {:.0}: strada da {a:.3} a {b:.3} in {passo:.2} m, «{}»",
                ora.x,
                ora.z,
                suolo.suolo.nome(guida.sim.veicolo().strada)
            );
        }
        for e in guida.sim.eventi() {
            if let Evento::Caduta { motivo, kmh } = e {
                cadute += 1;
                println!(
                    "  caduta {motivo:?} a {kmh:.0} km/h in {:.0} {:.0}",
                    ora.x, ora.z
                );
            }
        }
        if ora.y < suolo.suolo.quota_suolo(ora.x, ora.z, ora.y).y - 0.4 {
            sprofonda += 1;
        }
        if v.velocita > 3.0 && (ora.y - prima.y).abs() > 0.5 && !v.in_aria {
            salti += 1;
            println!(
                "  salto di {:.2} m in {:.0} {:.0}",
                ora.y - prima.y,
                ora.x,
                ora.z
            );
        }
        prima = ora;
        lento = if v.velocita.abs() < 0.6 {
            lento + DT
        } else {
            0.0
        };
        if lento > 6.0 || guida.sim.veicolo().caduta > 0.0 {
            if lento > 6.0 {
                fermi += 1;
                println!(
                    "  fermo in {:.1} {:.1} ({:.1}), strada «{}», angolo {:.2}, percorso a {:.1} m in {:.1}, casa davanti {}",
                    ora.x,
                    ora.z,
                    ora.y,
                    suolo.suolo.nome(v.strada),
                    v.angolo,
                    auto.punto(auto.fatti).distance(ora),
                    auto.punto(auto.fatti),
                    [0.5, 1.0, 1.5].iter().any(|d| suolo.suolo.dentro_edificio(
                        ora.x - v.angolo.sin() * d,
                        ora.z - v.angolo.cos() * d,
                        ora.y + 0.5
                    ))
                );
            }
            auto.fatti += 15.0;
            rimetti(&mut guida, &suolo, &auto, auto.fatti);
            prima = guida.posizione();
            lento = 0.0;
        }
        assert!(tempo < 21_600.0, "sei ore di gioco e non è ancora arrivato");
    }
    tempi.sort_by(f64::total_cmp);
    let q = |f: f64| tempi[((tempi.len() - 1) as f64 * f) as usize];
    println!(
        "{:.1} km in {:.0} minuti di gioco ({:.0} s veri, fino a {fretta:.0} volte più in fretta)",
        auto.fatti / 1000.0,
        tempo / 60.0,
        partito.elapsed().as_secs_f64()
    );
    println!("cadute {cadute}, incastri {fermi}, salti {salti}, sprofonda {sprofonda}");
    println!("confini attraversati {attraversati}, scalino massimo {scalino:.3} m");
    println!(
        "caricamento nel fotogramma: mediana {:.3} ms, 99,9 % {:.3} ms, massimo {:.2} ms (km {:.1}); attese del disco {}",
        q(0.5),
        q(0.999),
        peggio.0,
        peggio.1 / 1000.0,
        suolo.attese
    );
    println!(
        "memoria massima {massima:.0} MB, al massimo {regioni_max} regioni insieme; alla fine {:?}",
        suolo.quanti()
    );
}
