//! Il traffico su una rete finta (sempre) e su Locarno vera (se c'è il pacchetto, come in `sg_fisica/tests/mondo_vero.rs`).
#![allow(clippy::unwrap_used)]

use glam::{DVec2, DVec3};
use sg_dati::formato::{Regione, Strada, TipoStrada};
use sg_dati::pacchetto::Pacchetto;
use sg_forme::rete::Rete;
use sg_vita::corsie::{Corsie, sulla_strada};
use sg_vita::traffico::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

fn strada(tipo: TipoStrada, larghezza: f32, punti: &[[f64; 2]]) -> Strada {
    let mut fitti = vec![];
    for w in punti.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let n = (l / 4.0).round().max(1.0) as usize;
        fitti.extend((0..n).map(|k| {
            let t = k as f64 / n as f64;
            [
                w[0][0] + (w[1][0] - w[0][0]) * t,
                200.0,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ]
        }));
    }
    let u = punti[punti.len() - 1];
    fitti.push([u[0], 200.0, u[1]]);
    Strada {
        tipo,
        larghezza,
        punti: fitti,
        ..Strada::default()
    }
}

/// Un anello di strade con una rotonda in mezzo.
fn finta() -> Rete {
    use TipoStrada::{Principale, Residenziale, Secondaria};
    let mut s = vec![
        strada(
            Principale,
            6.6,
            &[[-300.0, -200.0], [0.0, -200.0], [300.0, -200.0]],
        ),
        strada(Principale, 6.6, &[[300.0, -200.0], [300.0, 200.0]]),
        strada(
            Principale,
            6.6,
            &[[300.0, 200.0], [0.0, 200.0], [-300.0, 200.0]],
        ),
        strada(
            Principale,
            6.6,
            &[[-300.0, 200.0], [-300.0, 0.0], [-300.0, -200.0]],
        ),
        strada(Secondaria, 6.6, &[[0.0, -200.0], [0.0, -18.0]]),
        strada(Secondaria, 6.6, &[[0.0, 18.0], [0.0, 200.0]]),
        strada(
            Residenziale,
            5.0,
            &[[-300.0, 0.0], [-148.0, 0.0], [-18.0, 0.0]],
        ),
        // vicolo cieco: nessuno ci deve entrare
        strada(Residenziale, 5.0, &[[-148.0, 0.0], [-148.0, 80.0]]),
    ];
    let anello: Vec<[f64; 2]> = (0..=24)
        .map(|k| {
            // antioraria vista dall'alto, con z verso sud
            let a = -std::f64::consts::TAU * f64::from(k % 24) / 24.0;
            [18.0 * a.cos(), 18.0 * a.sin()].map(|v| (v * 1e6).round() / 1e6)
        })
        .collect();
    let mut r = strada(Secondaria, 6.0, &anello);
    r.rotonda = true;
    s.push(r);
    let lati = [-1000.0, 1000.0, -1000.0, 1000.0];
    Rete::nuova(Arc::new(Regione {
        cuore: lati,
        area: lati,
        strade: s,
        ..Regione::default()
    }))
}

fn vera() -> Option<Rete> {
    let f = std::env::var_os("SGR_LOCARNO").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../dati/R_2696_1106.sgr"
            ))
        },
        PathBuf::from,
    );
    match Pacchetto::apri(&f).and_then(|p| p.regione()) {
        Ok(r) => Some(Rete::nuova(Arc::new(r))),
        Err(e) => {
            println!("PROVA SALTATA: {} non si apre ({e})", f.display());
            None
        }
    }
}

/// Cambiando regione chi è in strada continua dov'era.
#[test]
fn passaggio_di_regione() {
    let rete = finta();
    let (a, b) = (
        Arc::new(Corsie::nuove(&rete)),
        Arc::new(Corsie::nuove(&rete)),
    );
    let mut tr = Traffico::nuovo(a, 9);
    for k in 0..1500 {
        tr.passo(&situazione(0.0, 0.0, f64::from(k) * PASSO, 1.0));
    }
    let prima: HashMap<u32, DVec3> = tr
        .veicoli
        .iter()
        .map(|v| (v.id, tr.posa(v, 1.0).p))
        .collect();
    tr.cambia_rete(b);
    let rimasti: Vec<_> = tr
        .veicoli
        .iter()
        .map(|v| (v.id, tr.posa(v, 1.0).p))
        .collect();
    println!("{} su {} continuano", rimasti.len(), prima.len());
    assert!(rimasti.len() * 2 > prima.len());
    for (id, p) in rimasti {
        assert!(p.distance(prima[&id]) < 1.5);
    }
    for k in 1500..3000 {
        tr.passo(&situazione(0.0, 0.0, f64::from(k) * PASSO, 1.0));
    }
}

fn situazione(x: f64, z: f64, t: f64, densita: f32) -> Situazione {
    Situazione {
        giocatore: None,
        centro: DVec3::new(x, 200.0, z),
        sguardo: None,
        tempo: t as f32,
        densita,
        ora: 17.5,
    }
}

#[derive(Default, Debug)]
struct Esito {
    tocchi: HashSet<(u32, u32)>,
    /// Coppie diverse viste a meno di 40 m: dicono che la prova ha davvero provato qualcosa.
    incontri: HashSet<(u32, u32)>,
    ruote_fuori: usize,
    ruote: usize,
    fermo_massimo: f64,
    velocita: f64,
    n: f64,
}

fn gira(rete: &Rete, corsie: &Arc<Corsie>, x: f64, z: f64, minuti: f64, densita: f32) -> Esito {
    let mut tr = Traffico::nuovo(corsie.clone(), 11);
    let mut e = Esito::default();
    for k in 0..(minuti * 60.0 / PASSO) as usize {
        tr.passo(&situazione(x, z, k as f64 * PASSO, densita));
        if !k.is_multiple_of(6) {
            continue;
        }
        let s: Vec<_> = tr.sagome().map(|(v, s)| (v, s.stretta(0.12))).collect();
        for (n, (a, p)) in s.iter().enumerate() {
            for (b, q) in &s[n + 1..] {
                let d = p.centro.distance(q.centro);
                if d < 40.0 {
                    e.incontri.insert((a.id, b.id));
                }
                if d < 14.0 && p.tocca(q) && e.tocchi.insert((a.id, b.id)) {
                    println!("tocco a {:.1}\n  {}\n  {}", p.centro, a.stato(), b.stato());
                }
            }
        }
        for v in &tr.veicoli {
            e.velocita += v.velocita;
            e.n += 1.0;
            e.fermo_massimo = e.fermo_massimo.max(v.da_quanto_fermo());
            if k % 30 == 0 {
                let (p, m) = (tr.posa(v, 1.0), v.mezzo.misure());
                let av = DVec2::new(-p.angolo.sin(), -p.angolo.cos());
                for (a, l) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let q = av * (a * m.passo / 2.0)
                        + DVec2::new(-av.y, av.x) * (l * (m.largo / 2.0 - 0.12));
                    e.ruote += 1;
                    e.ruote_fuori +=
                        usize::from(!sulla_strada(rete, p.p + DVec3::new(q.x, 0.0, q.y), 0.35));
                }
            }
        }
    }
    e
}

#[test]
fn rete_finta_un_ora() {
    let rete = finta();
    let corsie = Arc::new(Corsie::nuove(&rete));
    let e = gira(&rete, &corsie, 0.0, 0.0, 60.0, 1.0);
    println!(
        "{} incontri, {:.1} km/h, fermo al massimo {:.0} s, ruote fuori {} di {}",
        e.incontri.len(),
        e.velocita / e.n * 3.6,
        e.fermo_massimo,
        e.ruote_fuori,
        e.ruote
    );
    assert!(e.incontri.len() > 20, "poco traffico");
    assert!(e.tocchi.is_empty(), "{:?}", e.tocchi);
    assert!(e.fermo_massimo < 60.0, "bloccati per {}", e.fermo_massimo);
    assert!(e.ruote_fuori < 10, "{} ruote fuori", e.ruote_fuori);
    // nel vicolo cieco si può solo uscire
    let nel_vicolo = |p: DVec3| (p.x + 148.0).abs() < 4.0 && p.z > 10.0;
    assert!(
        !corsie
            .elementi
            .iter()
            .any(|q| q.corsia && nel_vicolo(q.punto(q.lungo / 2.0)) && q.direzione(1.0).y > 0.0)
    );
}

#[test]
fn locarno_un_ora() {
    let Some(rete) = vera() else { return };
    let corsie = Arc::new(Corsie::nuove(&rete));
    let mut tocchi = 0;
    for (x, z) in [
        (1000.0, 100.0),
        (1000.0, -400.0),
        (-1500.0, 800.0),
        (-2500.0, 7300.0),
        (-5500.0, 4500.0),
    ] {
        let e = gira(&rete, &corsie, x, z, 60.0, 0.5);
        println!(
            "({x}, {z}): {} incontri, tocchi {:?}, {:.1} km/h, fermo al massimo {:.0} s, ruote fuori {:.3} %",
            e.incontri.len(),
            e.tocchi,
            e.velocita / e.n * 3.6,
            e.fermo_massimo,
            e.ruote_fuori as f64 * 100.0 / e.ruote as f64
        );
        tocchi += e.tocchi.len();
        assert!(e.fermo_massimo < 149.0, "qualcuno è bloccato");
        assert!(e.ruote_fuori * 200 < e.ruote, "troppe ruote fuori strada");
    }
    assert_eq!(tocchi, 0);
}

/// Chi viene di fronte sta alla mia sinistra, anche sulle autostrade dove il verso è dedotto.
#[test]
fn si_tiene_la_destra() {
    let Some(rete) = vera() else { return };
    let corsie = Corsie::nuove(&rete);
    let (mut giuste, mut sbagliate) = (0, 0);
    let dritte: Vec<_> = corsie
        .elementi
        .iter()
        .filter(|e| e.corsia && e.lungo > 40.0)
        .collect();
    for e in &dritte {
        let s = e.lungo / 2.0;
        let (p, d) = (e.punto(s), e.direzione(s));
        for o in dritte
            .iter()
            .filter(|o| o.tipo == e.tipo && o.origine.distance(p) < o.lungo + 10.0)
        {
            if let Some((t, lato, y)) = o.proietta(p)
                && lato.abs() < 9.0
                && y.abs() < 1.5
                && t > 5.0
                && t < o.lungo - 5.0
                && o.direzione(t).dot(d) < -0.97
            {
                if lato < 0.0 {
                    giuste += 1;
                } else {
                    sbagliate += 1;
                }
            }
        }
    }
    println!("coppie di corsie opposte: {giuste} con la destra, {sbagliate} no");
    assert!(giuste > 500 && sbagliate * 100 < giuste);
}

/// Chi gioca sta fermo in mezzo alla corsia, poi va piano: nessuno lo tocca e qualcuno lo supera.
#[test]
fn rispettano_chi_gioca() {
    let rete = finta();
    let corsie = Arc::new(Corsie::nuove(&rete));
    for (v, lato) in [(0.0, 1.7), (0.0, 0.4), (3.5, 1.7), (8.0, 1.7), (14.0, 1.7)] {
        let mut tr = Traffico::nuovo(corsie.clone(), 5);
        let (mut passati, mut dietro, mut minima) = (HashSet::new(), HashSet::new(), f64::MAX);
        let mut x = -250.0;
        for k in 0..(20.0 * 60.0 / PASSO) as usize {
            // sempre verso est sulla strada in alto: la destra è a sud
            x += v * PASSO;
            if x > 250.0 {
                x = -250.0;
                dietro.clear();
            }
            let g = Giocatore {
                p: DVec3::new(x, 200.0, -200.0 + lato),
                angolo: -std::f64::consts::FRAC_PI_2,
                velocita: v,
                mezzo: [1.0, 0.38],
            };
            tr.passo(&Situazione {
                giocatore: Some(g),
                ..situazione(0.0, 0.0, k as f64 * PASSO, 1.0)
            });
            // appena riportato indietro può trovarsi in mezzo a qualcuno
            let salto = v > 0.0 && x < -190.0;
            for (w, s) in tr.sagome() {
                let r = DVec2::new(g.p.x - s.centro.x, g.p.z - s.centro.z);
                // a 50 km/h chi gioca qui non frena mai: contano solo gli altri che gli tagliano la strada
                let davanti_a_me = v > 10.0 && s.avanti.x > 0.8;
                if r.length() < 30.0 && !salto && !davanti_a_me {
                    let lungo = r.dot(s.avanti).abs() - s.mezza_lunga - 1.0;
                    let m = lungo.max(r.perp_dot(s.avanti).abs() - s.mezza_larga - 0.38);
                    if m < 0.25 && m < minima {
                        println!(
                            "  vicino {m:.2} a x {x:.0}: {} centro {:.1} {:.1} avanti {:.2}",
                            w.stato(),
                            s.centro.x,
                            s.centro.z,
                            s.avanti
                        );
                    }
                    minima = minima.min(m);
                }
                if s.avanti.x > 0.9 && (s.centro.z + 200.0).abs() < 5.0 {
                    let davanti = s.centro.x - x;
                    if davanti < -5.0 && davanti > -60.0 {
                        dietro.insert(w.id);
                    } else if davanti > 5.0 && davanti < 40.0 && dietro.contains(&w.id) {
                        passati.insert(w.id);
                    }
                }
            }
        }
        println!(
            "a {:.0} km/h, {lato} m dal centro: {} superano, distanza minima {minima:.2} m",
            v * 3.6,
            passati.len()
        );
        assert!(minima > 0.25, "troppo vicini: {minima}");
        assert!(v > 5.0 || passati.len() > 2, "nessuno riesce a passare");
    }
}

#[test]
fn stesso_seme_stesso_traffico_e_spento_non_costa() {
    let rete = finta();
    let corsie = Arc::new(Corsie::nuove(&rete));
    let foto = || {
        let mut tr = Traffico::nuovo(corsie.clone(), 3);
        for k in 0..3000 {
            tr.passo(&situazione(0.0, 0.0, f64::from(k) * PASSO, 0.8));
        }
        tr.veicoli
            .iter()
            .map(|v| (v.id, tr.posa(v, 0.5).p))
            .collect::<Vec<_>>()
    };
    assert_eq!(foto(), foto());
    let mut tr = Traffico::nuovo(corsie.clone(), 3);
    tr.passo(&situazione(0.0, 0.0, 0.0, 0.8));
    assert!(!tr.veicoli.is_empty());
    tr.passo(&situazione(0.0, 0.0, 0.0, 0.0));
    assert!(tr.veicoli.is_empty());
}

/// Spostandosi per chilometri il traffico segue: niente salti, mai sopra il massimo, chi nasce non si vede nascere.
#[test]
fn segue_chi_si_sposta() {
    let Some(rete) = vera() else { return };
    let corsie = Arc::new(Corsie::nuove(&rete));
    let mut tr = Traffico::nuovo(corsie.clone(), 21);
    let mut prima: HashMap<u32, DVec3> = HashMap::new();
    let mut nati = 0;
    for k in 0..(400.0 / PASSO) as usize {
        let t = k as f64 * PASSO;
        // 90 km/h verso ovest lungo la sponda: si attraversano una ventina di tasselli
        let c = DVec3::new(2500.0 - 25.0 * t, 200.0, -300.0 + 60.0 * (t * 0.05).sin());
        let sguardo = Sguardo {
            p: c,
            avanti: DVec3::new(-1.0, 0.0, 0.0),
            coseno: 0.72,
        };
        tr.passo(&Situazione {
            sguardo: Some(sguardo),
            centro: c,
            ..situazione(0.0, 0.0, t, 1.0)
        });
        assert!(tr.veicoli.len() <= MASSIMO);
        let mut adesso = HashMap::new();
        for v in &tr.veicoli {
            let p = tr.posa(v, 1.0).p;
            match prima.get(&v.id) {
                Some(q) => assert!(p.distance(*q) < 2.0, "salto di {} m", p.distance(*q)),
                None if k > 60 => {
                    nati += 1;
                    let stretto = Sguardo {
                        coseno: 0.8,
                        ..sguardo
                    };
                    assert!(
                        !stretto.vede(p) || p.distance(c) > 330.0,
                        "nato davanti agli occhi a {}",
                        p.distance(c)
                    );
                }
                None => {}
            }
            adesso.insert(v.id, p);
        }
        prima = adesso;
    }
    println!("{nati} veicoli nati lungo la strada");
    assert!(nati > 30);
}
