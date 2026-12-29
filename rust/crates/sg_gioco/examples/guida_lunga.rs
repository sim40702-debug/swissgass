//! Guida lunga senza disegnare: il pilota automatico percorre strade a caso con la fisica vera e si controlla che la moto
//! non si incastri, non sprofondi, non salti e non cada senza motivo.
//!
//! `cargo run -p sg_gioco --profile prova --example guida_lunga -- CARTELLA_DATI KM [SEME] [VEICOLO]`
#![allow(clippy::unwrap_used)]

use bevy::math::{DVec2, DVec3};
use sg_dati::coord::IdTassello;
use sg_fisica::{Comandi, Evento, IdVeicolo, Simulatore, Suolo};
use sg_gioco::guida::{Guida, SuoloVivo, metti_su_strada};
use sg_mondo::Magazzino;
use sg_mondo::percorso::{Grafo, PilotaAutomatico};
use sg_mondo::pezzi::marciapiedi_di;

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let (mag, errori) = Magazzino::apri(std::path::Path::new(arg.first().map_or("dati", |s| s)));
    for e in errori {
        eprintln!("{e}");
    }
    mag.carica_tutte();
    let km: f64 = arg.get(1).map_or(20.0, |s| s.parse().unwrap());
    let mut seme: u32 = arg.get(2).map_or(1, |s| s.parse().unwrap());
    let id = arg
        .get(3)
        .and_then(|s| IdVeicolo::da_sigla(s))
        .unwrap_or(IdVeicolo::Sm450);
    let mut caso = move || {
        seme = seme.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seme >> 8) / 16_777_216.0
    };
    let grafo = Grafo::nuovo(&mag);
    let strade: Vec<[f64; 3]> = mag
        .regioni()
        .iter()
        .flat_map(|r| r.regione.strade.iter())
        .filter(|s| !s.riempimento && s.punti.len() > 1)
        .map(|s| s.punti[s.punti.len() / 2])
        .collect();
    let mut guida = Guida {
        sim: Simulatore::new(id, 1),
        ..Default::default()
    };
    let mut suolo = SuoloVivo::default();
    // per confronto: la regola di appoggio di Locarno in tutto il Ticino (nel gioco è spenta)
    if std::env::var_os("SG_PRECISO").is_some() {
        suolo.suolo.imposta_appoggio_preciso(true);
    }
    let (mut fatti, mut cadute, mut fermi, mut salti, mut sprofonda, mut senza) =
        (0.0, 0, 0, 0, 0, 0);
    let mut giri = 0;
    let mut marciapiedi = std::collections::HashSet::new();
    while fatti < km * 1000.0 && giri < 4000 {
        giri += 1;
        let a = strade[(caso() * strade.len() as f64) as usize];
        // una meta a non più di 3 km: tante partenze, tanti posti diversi
        let b = loop {
            let b = strade[(caso() * strade.len() as f64) as usize];
            if (a[0] - b[0]).hypot(a[2] - b[2]) < 3000.0 {
                break b;
            }
        };
        let Some(punti) = grafo.cammino(DVec2::new(a[0], a[2]), DVec2::new(b[0], b[2])) else {
            senza += 1;
            continue;
        };
        if punti.len() < 3 {
            continue;
        }
        let p0 = punti[0];
        if metti_su_strada(&mut guida, &mut suolo, &mag, p0.x, p0.z).is_none() {
            senza += 1;
            continue;
        }
        let mut auto = PilotaAutomatico::nuovo(punti, 80.0 / 3.6);
        // si parte già girati nel verso giusto: la prova è la strada, non l'inversione
        let d = auto.direzione(1.0);
        let q = auto.punto(1.0);
        guida.sim.posiziona(sg_fisica::PuntoStrada {
            posizione: [q.x, suolo.suolo.quota_suolo(q.x, q.z, q.y).y, q.z],
            direzione: d.to_array(),
        });
        let mut lento = 0.0;
        let mut prima = guida.posizione();
        for _ in 0..(auto.lunghezza() / 3.0 * 60.0) as u64 {
            let p = guida.posizione();
            if !suolo.suolo.pronto(p.x, p.z, 150.0) {
                suolo.prepara(&mag, p.x, p.z, 400.0);
            }
            // anche i marciapiedi: le ruote ci poggiano come nel gioco
            for (dx, dz) in [(-60.0, -60.0), (60.0, -60.0), (-60.0, 60.0), (60.0, 60.0)] {
                let id = IdTassello::che_contiene(p.x + dx, p.z + dz);
                if marciapiedi.insert(id) && mag.esiste(id) {
                    suolo.marciapiedi(id, &marciapiedi_di(&mag, id));
                }
            }
            let v = *guida.sim.veicolo();
            let c = auto.guida(p, v.angolo, v.velocita);
            let com = Comandi {
                gas: c.gas,
                freno_davanti: c.freno,
                sterzo: c.sterzo,
                ..Default::default()
            };
            guida.sim.avanza(1.0 / 60.0, &com, &suolo.suolo);
            let ora = guida.posizione();
            fatti += DVec3::new(ora.x - prima.x, 0.0, ora.z - prima.z)
                .length()
                .min(3.0);
            for e in guida.sim.eventi() {
                if let Evento::Caduta { motivo, kmh } = e {
                    cadute += 1;
                    println!(
                        "caduta {motivo:?} a {kmh:.0} km/h in {:.0} {:.0} ({:.1}) dopo {:.0} m",
                        ora.x, ora.z, ora.y, auto.fatti
                    );
                }
            }
            assert!(ora.is_finite(), "posizione impossibile");
            let suola = suolo.suolo.quota_suolo(ora.x, ora.z, ora.y).y;
            if ora.y < suola - 0.4 {
                sprofonda += 1;
                if sprofonda < 20 {
                    println!(
                        "sprofonda di {:.2} m in {:.0} {:.0}",
                        suola - ora.y,
                        ora.x,
                        ora.z
                    );
                }
            }
            if v.velocita > 3.0 && (ora.y - prima.y).abs() > 0.5 && !v.in_aria {
                salti += 1;
                if salti < 20 {
                    println!(
                        "salto di {:.2} m in {:.1} {:.1} a {:.0} km/h, strada {}, a {:.1} m dal percorso, «{}»",
                        ora.y - prima.y,
                        ora.x,
                        ora.z,
                        v.velocita * 3.6,
                        v.su_strada,
                        auto.punto(auto.fatti).distance(ora),
                        suolo.suolo.nome(v.strada)
                    );
                }
            }
            prima = ora;
            lento = if v.velocita.abs() < 0.6 {
                lento + 1.0 / 60.0
            } else {
                0.0
            };
            if auto.finito() {
                break;
            }
            if lento > 6.0 {
                fermi += 1;
                println!(
                    "fermo in {:.0} {:.0} ({:.1}) a {:.0} di {:.0} m, strada «{}»",
                    ora.x,
                    ora.z,
                    ora.y,
                    auto.fatti,
                    auto.lunghezza(),
                    suolo.suolo.nome(v.strada)
                );
                break;
            }
            if guida.sim.veicolo().caduta > 0.0 {
                break;
            }
        }
    }
    println!(
        "{:.1} km in {giri} viaggi ({senza} senza strada): cadute {cadute}, fermi {fermi}, salti {salti}, sprofonda {sprofonda}",
        fatti / 1000.0
    );
}
