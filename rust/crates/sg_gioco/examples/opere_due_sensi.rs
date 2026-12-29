//! Ponti, gallerie, rotonde e svincoli percorsi in tutti e due i sensi (dove è permesso), con la fisica vera e senza disegno.
//!
//! `cargo run -p sg_gioco --profile prova --example opere_due_sensi -- CARTELLA_DATI [OGNI] [PARTE] [PARTI]`
//! OGNI: se ne prova una ogni tante. PARTE/PARTI: per dividere il lavoro in più programmi insieme.
#![allow(clippy::unwrap_used)]

use bevy::math::DVec3;
use sg_dati::formato::TipoStrada;
use sg_fisica::{Comandi, Evento, IdVeicolo, Simulatore, Suolo};
use sg_gioco::guida::{Guida, SuoloVivo};
use sg_mondo::Magazzino;
use sg_mondo::percorso::PilotaAutomatico;
use std::collections::BTreeMap;

#[derive(Default)]
struct Conto {
    percorse: u32,
    km: f64,
    cadute: u32,
    fermi: u32,
    salti: u32,
    sprofonda: u32,
}

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, v: usize| arg.get(i).map_or(v, |s| s.parse().unwrap());
    let (ogni, parte, parti) = (n(1, 10), n(2, 0), n(3, 1));
    let (mag, _) = Magazzino::apri(std::path::Path::new(&arg[0]));
    let mut suolo = SuoloVivo::default();
    if std::env::var_os("SG_PRECISO").is_some() {
        suolo.suolo.imposta_appoggio_preciso(true);
    }
    let mut conti: BTreeMap<&str, Conto> = BTreeMap::new();
    let mut quale = 0usize;
    for numero in 0..mag.scaffali().len() {
        let Some(r) = mag.carica(numero) else {
            continue;
        };
        for s in &r.regione.strade {
            let lunga: f64 = s
                .punti
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]))
                .sum();
            let m = s.punti[s.punti.len() / 2];
            if s.riempimento
                || lunga < 25.0
                || mag.padrone(sg_dati::coord::IdTassello::che_contiene(m[0], m[2])) != Some(numero)
            {
                continue;
            }
            let veloce = matches!(s.tipo, TipoStrada::Autostrada | TipoStrada::RampaAutostrada);
            let genere = if s.galleria {
                "gallerie"
            } else if s.ponte {
                "ponti"
            } else if s.rotonda {
                "rotonde"
            } else if veloce && matches!(s.tipo, TipoStrada::RampaAutostrada) {
                "svincoli"
            } else {
                continue;
            };
            quale += 1;
            if !quale.is_multiple_of(ogni) || quale / ogni % parti != parte {
                continue;
            }
            // autostrade, rampe e rotonde hanno un verso solo: quello in cui sono disegnate
            let versi: &[bool] = if veloce || s.rotonda {
                &[false]
            } else {
                &[false, true]
            };
            for indietro in versi {
                let mut punti: Vec<DVec3> = s.punti.iter().map(|p| DVec3::from_array(*p)).collect();
                if *indietro {
                    punti.reverse();
                }
                let c = conti.entry(genere).or_default();
                prova(&mag, &mut suolo, punti, c, genere);
            }
        }
    }
    for (g, c) in conti {
        println!(
            "TOTALE {g}: {} percorsi, {:.1} km, cadute {}, fermi {}, salti {}, sprofonda {}",
            c.percorse, c.km, c.cadute, c.fermi, c.salti, c.sprofonda
        );
    }
}

fn prova(mag: &Magazzino, suolo: &mut SuoloVivo, punti: Vec<DVec3>, c: &mut Conto, genere: &str) {
    let kmh = if genere == "rotonde" { 30.0 } else { 70.0 };
    let mut auto = PilotaAutomatico::nuovo(punti, kmh / 3.6);
    let (d, q) = (auto.direzione(2.0), auto.punto(2.0));
    suolo.prepara(mag, q.x, q.z, 300.0);
    let mut guida = Guida {
        sim: Simulatore::new(IdVeicolo::Sm450, 1),
        ..Default::default()
    };
    guida.sim.posiziona(sg_fisica::PuntoStrada {
        posizione: [q.x, suolo.suolo.quota_suolo(q.x, q.z, q.y).y, q.z],
        direzione: d.to_array(),
    });
    c.percorse += 1;
    c.km += auto.lunghezza() / 1000.0;
    let (mut prima, mut lento) = (guida.posizione(), 0.0);
    for _ in 0..(auto.lunghezza() * 20.0 + 600.0) as u64 {
        let p = guida.posizione();
        if auto.finito() || auto.fatti > auto.lunghezza() - 8.0 {
            return;
        }
        if !suolo.suolo.pronto(p.x, p.z, 150.0) {
            suolo.prepara(mag, p.x, p.z, 400.0);
        }
        let v = *guida.sim.veicolo();
        let k = auto.guida(p, v.angolo, v.velocita);
        let com = Comandi {
            gas: k.gas,
            freno_davanti: k.freno,
            sterzo: k.sterzo,
            ..Default::default()
        };
        guida.sim.avanza(1.0 / 60.0, &com, &suolo.suolo);
        let ora = guida.posizione();
        if let Some(Evento::Caduta { motivo, .. }) = guida
            .sim
            .eventi()
            .iter()
            .find(|e| matches!(e, Evento::Caduta { .. }))
        {
            c.cadute += 1;
            println!(
                "{genere}: caduta {motivo:?} in {:.0} {:.0} ({:.0})",
                ora.x, ora.z, ora.y
            );
            return;
        }
        if ora.y < suolo.suolo.quota_suolo(ora.x, ora.z, ora.y).y - 0.4 {
            c.sprofonda += 1;
        }
        if v.velocita > 3.0 && (ora.y - prima.y).abs() > 0.5 && !v.in_aria {
            c.salti += 1;
            println!(
                "{genere}: salto di {:.2} m in {:.0} {:.0}",
                ora.y - prima.y,
                ora.x,
                ora.z
            );
        }
        prima = ora;
        lento = if v.velocita.abs() < 0.6 {
            lento + 1.0 / 60.0
        } else {
            0.0
        };
        if lento > 6.0 {
            break;
        }
    }
    c.fermi += 1;
    println!(
        "{genere}: fermo in {:.0} {:.0} dopo {:.0} di {:.0} m",
        prima.x,
        prima.z,
        auto.fatti,
        auto.lunghezza()
    );
}
