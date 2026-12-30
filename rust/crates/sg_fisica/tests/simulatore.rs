//! Prove del simulatore: indipendenza dagli FPS, robustezza ai comandi più strani, appoggio, velocità di calcolo.

mod comune;

use comune::{mondi, tracce};
use sg_dati::coord::IdTassello;
use sg_dati::formato::{
    Edificio, QUOTE_LATO, Quote, Regione, SCALA_QUOTE, Specchio, Strada, Superficie, Tassello,
};
use sg_fisica::{
    Comandi, Evento, IdStrada, IdVeicolo, ORDINE, PASSO, PuntoStrada, Simulatore, Suolo,
    SuoloMondo, Veicolo,
};

fn avvio(x: f64, y: f64, z: f64) -> PuntoStrada {
    PuntoStrada {
        posizione: [x, y, z],
        direzione: [0.0, -1.0],
    }
}

/// Comandi che cambiano ogni sesto di secondo: un istante che tutti gli schermi provati hanno in comune.
fn comandi_vari(sesto: u32) -> Comandi {
    let a = f64::from(sesto);
    Comandi {
        gas: (0.6 + 0.5 * (a * 0.9).sin()).clamp(0.0, 1.0),
        freno_davanti: if sesto % 17 > 14 { 0.7 } else { 0.0 },
        freno_dietro: if sesto % 23 > 19 { 1.0 } else { 0.0 },
        sterzo: (a * 0.37).sin(),
        peso_dietro: if sesto % 31 > 27 { 1.0 } else { 0.0 },
        peso_avanti: 0.0,
    }
}

#[test]
fn uguale_a_ogni_fps() {
    let mondi = mondi("mondi_sintetici.json.zst");
    for (mondo, partenza) in [
        ("piano", avvio(0.0, 0.0, 3000.0)),
        ("monte", avvio(0.0, 20.0, 60.0)),
        ("rilievi", avvio(500.0, 0.0, 690.0)),
    ] {
        for id in [IdVeicolo::Sm450, IdVeicolo::DriftGt] {
            // stato a ogni sesto di secondo, per ogni frequenza dello schermo
            let guida = |fps: u32| -> Vec<Veicolo> {
                let mut s = Simulatore::new(id, 7);
                s.posiziona(partenza);
                let mut stati = Vec::new();
                for sesto in 0..180 {
                    for _ in 0..fps / 6 {
                        s.avanza(1.0 / f64::from(fps), &comandi_vari(sesto), &mondi[mondo]);
                    }
                    assert_eq!(s.passi(), u64::from(sesto + 1) * 20, "{fps} FPS");
                    stati.push(*s.veicolo());
                }
                stati
            };
            let riferimento = guida(120);
            for fps in [30, 60, 90, 144, 240] {
                assert!(guida(fps) == riferimento, "{mondo}, {id:?}: {fps} FPS");
            }
        }
    }
}

#[test]
fn posa_interpolata() {
    let mondi = mondi("mondi_sintetici.json.zst");
    let mut s = Simulatore::new(IdVeicolo::Sm450, 1);
    s.posiziona(avvio(0.0, 0.0, 0.0));
    s.imposta_velocita(20.0);
    let gas = Comandi {
        gas: 1.0,
        ..Comandi::default()
    };
    // a 1000 FPS la moto deve scorrere liscia: mai ferma, mai un salto
    let mut prima = s.posa().posizione[2];
    for i in 0..500 {
        s.avanza(0.001, &gas, &mondi["piano"]);
        let z = s.posa().posizione[2];
        if i > 20 {
            let v = (prima - z) / 0.001;
            assert!((15.0..30.0).contains(&v), "{i}: {v} m/s");
        }
        prima = z;
    }
}

/// Numeri a caso semplici, solo per le prove.
struct Caso(u64);
impl Caso {
    fn uno(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f64 / f64::from(1 << 24)
    }
}

/// Minuti di guida senza senso, su tutti i veicoli e tutti i mondi: niente NaN, mai sotto il suolo, mai per aria a caso.
#[test]
fn comandi_a_caso() {
    let mut mondi = mondi("mondi_sintetici.json.zst");
    mondi.extend(comune::mondi("mondo_locarno.json.zst"));
    let partenza_locarno = {
        let t = &tracce("locarno.json.zst")[0];
        PuntoStrada {
            posizione: [t.avvio.x, t.avvio.y, t.avvio.z],
            direzione: [t.avvio.dx, t.avvio.dz],
        }
    };
    let mut caso = Caso(42);
    let mut minuti = 0.0;
    for (nome, mondo) in &mondi {
        for id in ORDINE {
            let mut s = Simulatore::new(id, 3);
            s.posiziona(match nome.as_str() {
                "locarno" => partenza_locarno,
                "rilievi" => avvio(200.0, 0.0, 690.0),
                "monte" => avvio(0.0, 20.0, 60.0),
                _ => avvio(0.0, 0.0, -10.0),
            });
            let mut c = Comandi::default();
            let mut staccata = 0;
            for i in 0..120 * 60 * 2 {
                if i % 40 == 0 {
                    let mut leva = |parte: f64| {
                        if caso.uno() < parte { caso.uno() } else { 0.0 }
                    };
                    c = Comandi {
                        gas: leva(0.8),
                        freno_davanti: leva(0.2),
                        freno_dietro: leva(0.25),
                        sterzo: leva(0.5) - leva(0.5),
                        peso_dietro: leva(0.2),
                        peso_avanti: leva(0.1),
                    };
                    if caso.uno() < 0.01 {
                        s.riparti();
                    }
                    if caso.uno() < 0.02 {
                        s.cambia_mappa_impennate();
                    }
                }
                s.avanza(PASSO, &c, mondo);
                let m = s.veicolo();
                let p = s.posa();
                let numeri = [
                    m.x,
                    m.y,
                    m.z,
                    m.velocita,
                    m.angolo,
                    m.piega,
                    m.beccheggio,
                    m.molla,
                    m.vy,
                    m.giri,
                    m.impennata,
                    m.derapata,
                    p.posizione[0],
                    p.posizione[1],
                    p.rotazione[0],
                    p.sterzo,
                ];
                assert!(
                    numeri.iter().all(|n| n.is_finite()),
                    "{nome}, {id:?}: {m:?}"
                );
                assert!(m.velocita.abs() < 110.0, "{nome}, {id:?}: {m:?}");
                if id == IdVeicolo::DriftGt {
                    continue; // le sue quattro ruote fanno media: la prova è `macchina_appoggiata`
                }
                let sopra = m.y - mondo.quota_suolo(m.x, m.z, m.y).y;
                assert!(sopra > -1e-9, "{nome}, {id:?}: sotto il suolo {m:?}");
                // a terra vuol dire esattamente sul suolo; al massimo per un passo si sta decidendo se è un salto
                staccata = if m.in_aria || sopra < 1e-9 {
                    0
                } else {
                    staccata + 1
                };
                assert!(staccata <= 1, "{nome}, {id:?}: a {sopra} da terra, {m:?}");
            }
            minuti += s.passi() as f64 * PASSO / 60.0;
        }
    }
    println!("{minuti:.0} minuti simulati");
}

#[test]
fn macchina_appoggiata() {
    let mondi = mondi("mondi_sintetici.json.zst");
    let mut s = Simulatore::new(IdVeicolo::DriftGt, 3);
    s.posiziona(avvio(0.0, 0.0, 690.0));
    let mut peggio: f64 = 0.0;
    for _ in 0..60 * 15 {
        let gas = if s.veicolo().velocita < 15.0 {
            1.0
        } else {
            0.2
        };
        let c = Comandi {
            gas,
            ..Comandi::default()
        };
        s.avanza(1.0 / 60.0, &c, &mondi["rilievi"]);
        let m = s.veicolo();
        peggio = peggio.max((m.y - mondi["rilievi"].quota_suolo(m.x, m.z, m.y).y).abs());
    }
    // salita del 12 % a 15 m/s: il telaio insegue la quota con un ritardo di circa 1/12 s
    assert!(peggio < 0.2, "{peggio}");
}

#[test]
fn mezzo_gas_e_mezzo_freno() {
    let mondi = mondi("mondi_sintetici.json.zst");
    let dopo = |c: Comandi, v: f64| {
        let mut s = Simulatore::new(IdVeicolo::Sm450, 1);
        s.posiziona(avvio(0.0, 0.0, 3000.0));
        s.imposta_velocita(v);
        for _ in 0..120 {
            s.avanza(1.0 / 60.0, &c, &mondi["piano"]);
        }
        s.veicolo().velocita
    };
    let gas = |gas| Comandi {
        gas,
        ..Comandi::default()
    };
    let freno = |freno_davanti| Comandi {
        freno_davanti,
        ..Comandi::default()
    };
    let g: Vec<f64> = (0..=10)
        .map(|k| dopo(gas(f64::from(k) / 10.0), 15.0))
        .collect();
    assert!(g.windows(2).all(|q| q[0] <= q[1]), "{g:?}");
    let f: Vec<f64> = (0..=10)
        .map(|k| dopo(freno(f64::from(k) / 10.0), 30.0))
        .collect();
    assert!(f.windows(2).all(|q| q[0] > q[1]), "{f:?}");
    // un filo di freno da fermi non fa partire la retromarcia
    assert!(dopo(freno(0.3), 0.0).abs() < 1e-6);
    assert!(dopo(freno(1.0), 0.0) < -3.0);
    // comandi impossibili: vengono riportati nei limiti
    let strani = Comandi {
        gas: f64::NAN,
        sterzo: 50.0,
        freno_davanti: -3.0,
        ..Comandi::default()
    };
    assert!(dopo(strani, 10.0).is_finite());
}

#[test]
fn eventi_e_ripartenza() {
    let mondi = mondi("mondi_sintetici.json.zst");
    let mut s = Simulatore::new(IdVeicolo::Sm450, 1);
    s.posiziona(avvio(100.0, 0.0, 0.0));
    s.imposta_velocita(20.0);
    let gas = Comandi {
        gas: 1.0,
        ..Comandi::default()
    };
    let (mut cadute, mut ripartenze) = (0, 0);
    for _ in 0..60 * 12 {
        s.avanza(1.0 / 60.0, &gas, &mondi["piano"]);
        for e in s.eventi() {
            match e {
                Evento::Caduta { kmh, .. } => {
                    cadute += 1;
                    assert!(*kmh > 75.0);
                    assert!(s.danni().morto && s.posa().pilota.is_some());
                }
                Evento::Ripartito => {
                    ripartenze += 1;
                    assert!(s.posa().pilota.is_none() && s.danni().messaggio.is_none());
                }
                _ => {}
            }
        }
    }
    assert_eq!((cadute, ripartenze), (1, 1));
}

/// Due tasselli veri nel formato dei pacchetti: pendio continuo, una strada, una casa a cavallo del confine.
fn mondo_a_tasselli() -> SuoloMondo {
    let mut mondo = SuoloMondo::new();
    let n = mondo.carica_regione(&Regione {
        cuore: [-8000.0, 8000.0, -8000.0, 8000.0],
        area: [-12000.0, 12000.0, -12000.0, 12000.0],
        livello_lago: 193.0,
        strade: vec![Strada {
            nome: "Via di Prova".into(),
            punti: vec![[10.0, 250.0, 100.0], [900.0, 250.0, 100.0]],
            larghezza: 6.0,
            superficie: Superficie::Porfido,
            ..Strada::default()
        }],
        // uno stagno con un'isola, sopra il "fondale" del pendio
        specchi: vec![Specchio {
            contorno: vec![
                [600.0, 400.0],
                [700.0, 400.0],
                [700.0, 480.0],
                [600.0, 480.0],
            ],
            buchi: vec![vec![
                [640.0, 430.0],
                [660.0, 430.0],
                [660.0, 450.0],
                [640.0, 450.0],
            ]],
            quota: Some(250.0),
        }],
        ..Regione::default()
    });
    assert_eq!(n, 0);
    for ix in 0..2 {
        let id = IdTassello::new(ix, 0);
        let mut valori = Vec::new();
        for r in 0..QUOTE_LATO {
            for c in 0..QUOTE_LATO {
                // quota = 200 + x / 20 + z / 40
                let x = f64::from(ix) * 500.0 + (c as f64 - 1.0) * 4.0;
                let z = (r as f64 - 1.0) * 4.0;
                valori.push(((x / 20.0 + z / 40.0 + 1.0) * 64.0).round() as u16);
            }
        }
        let edifici = if ix == 0 {
            vec![Edificio {
                contorno: vec![
                    [49000, 30000],
                    [51000, 30000],
                    [51000, 31000],
                    [49000, 31000],
                ],
                base: 225.0,
                cima: 240.0,
                ..Edificio::default()
            }]
        } else {
            Vec::new()
        };
        mondo.carica_tassello(
            id,
            &Tassello {
                quote: Quote {
                    base: 199.0,
                    scala: SCALA_QUOTE,
                    valori,
                },
                edifici,
                ..Tassello::default()
            },
        );
    }
    mondo
}

#[test]
fn tasselli_veri() {
    let mut mondo = mondo_a_tasselli();
    // il terreno è continuo anche sul confine tra i due tasselli
    for x in [3.0, 250.5, 499.99, 500.0, 500.01, 999.0] {
        let c = mondo.quota_suolo(x, 200.0, 230.0);
        assert!(
            (c.y - (200.0 + x / 20.0 + 5.0)).abs() < 0.02,
            "{x}: {}",
            c.y
        );
        assert!(!c.su_strada && c.superficie == Superficie::Prato);
    }
    let s = mondo.quota_suolo(300.0, 102.0, 249.0);
    assert!(s.su_strada && s.superficie == Superficie::Porfido && s.y == 250.0);
    assert_eq!(mondo.nome(s.strada), "Via di Prova");
    // più di 6 m sopra o sotto: non è la strada su cui si sta
    assert!(!mondo.quota_suolo(300.0, 102.0, 260.0).su_strada);
    // la casa sporge nel tassello accanto
    assert!(
        mondo.dentro_edificio(495.0, 305.0, 230.0) && mondo.dentro_edificio(505.0, 305.0, 230.0)
    );
    assert!(
        !mondo.dentro_edificio(515.0, 305.0, 230.0) && !mondo.dentro_edificio(505.0, 305.0, 241.0)
    );
    // sullo stagno le ruote stanno sull'acqua, sull'isola e fuori sul terreno
    assert_eq!(mondo.quota_suolo(610.0, 440.0, 250.0).y, 250.0);
    assert!(mondo.quota_suolo(650.0, 440.0, 250.0).y < 245.0);
    assert!(mondo.quota_suolo(590.0, 440.0, 250.0).y < 241.0);
    let vicina = mondo.strada_vicina(300.0, 110.0, 40.0).unwrap();
    assert_eq!(
        vicina.0,
        IdStrada::Strada {
            regione: 0,
            indice: 0
        }
    );
    assert!((vicina.1.distanza - 10.0).abs() < 1e-9);
    // al bordo di un tassello che manca ci si ferma
    let l = mondo.limiti(700.0, 100.0);
    assert_eq!((l.x_min, l.x_max), (f64::NEG_INFINITY, 999.0));
    assert!(mondo.pronto(500.0, 250.0, 200.0) && !mondo.pronto(900.0, 250.0, 200.0));
    mondo.scarica_tassello(IdTassello::new(1, 0));
    assert_eq!(mondo.limiti(400.0, 100.0).x_max, 499.0);
    mondo.scarica_regione(0);
    assert!(mondo.punto_strada_vicino(0.0, 0.0).is_none());
}

/// Fuori da Locarno la 0.18.0 appoggia le ruote "a scala" (vale il primo pezzo di strada trovato): si può scegliere la
/// regola giusta anche lì.
#[test]
fn appoggio_preciso() {
    let mut mondi = mondi("mondi_sintetici.json.zst");
    // salita del 12 %, tre metri prima che spiani a 60 m
    let quota = |m: &SuoloMondo| m.quota_suolo(0.0, 143.0, 59.7).y;
    assert!((quota(&mondi["rilievi"]) - 59.64).abs() < 1e-9);
    assert_eq!(quota(&mondi["scala"]), 60.0);
    let scala = mondi.get_mut("scala").unwrap();
    scala.imposta_appoggio_preciso(true);
    assert!((quota(scala) - 59.64).abs() < 1e-9);
}

/// Una strada più importante finisce dove comincia un ponte in pendenza: sopra il ponte non deve sporgere con un gradino.
#[test]
fn imbocco_del_ponte_senza_gradino() {
    let mut mondo = mondo_a_tasselli();
    mondo.scarica_regione(0);
    let strada = |punti: Vec<[f64; 3]>, ponte: bool, grado: i32| Strada {
        nome: "Prova".into(),
        larghezza: 6.6,
        punti,
        ponte,
        grado,
        ..Strada::default()
    };
    mondo.carica_regione(&Regione {
        strade: vec![
            strada(vec![[100.0, 260.0, 400.0], [200.0, 260.0, 400.0]], false, 1),
            strada(vec![[200.0, 260.0, 400.0], [230.0, 255.0, 400.0]], true, 2),
        ],
        cuore: [-8000.0, 8000.0, -8000.0, 8000.0],
        area: [-12000.0, 12000.0, -12000.0, 12000.0],
        ..Regione::default()
    });
    let peggiore = |m: &SuoloMondo| {
        let (mut y, mut peggio) = (260.0, 0.0f64);
        for k in 0..300 {
            let q = m.quota_suolo(195.0 + f64::from(k) * 0.1, 401.0, y).y;
            peggio = peggio.max((q - y).abs());
            y = q;
        }
        peggio
    };
    assert!(peggiore(&mondo) > 0.4, "senza la regola il gradino c'è");
    mondo.imposta_appoggio_preciso(true);
    assert!(peggiore(&mondo) < 0.03, "{}", peggiore(&mondo));
}

/// Quanto costa: una ricerca del suolo e un passo intero, sui dati veri di Locarno. Soglie valide solo ottimizzando.
#[test]
fn costo() {
    let mondi = mondi("mondo_locarno.json.zst");
    let mondo = &mondi["locarno"];
    let punti: Vec<[f64; 3]> = tracce("locarno.json.zst")
        .iter()
        .flat_map(|t| {
            (0..t.campioni())
                .map(|k| [t.valore("x", k), t.valore("z", k), t.valore("y", k)])
                .collect::<Vec<_>>()
        })
        .collect();
    let mut somma = 0.0;
    let inizio = std::time::Instant::now();
    for _ in 0..20 {
        for p in &punti {
            somma += mondo.quota_suolo(p[0], p[1], p[2]).y;
        }
    }
    let ricerca = inizio.elapsed().as_secs_f64() * 1e6 / (20 * punti.len()) as f64;
    assert!(somma.is_finite());
    let mut s = Simulatore::new(IdVeicolo::Sm450, 1);
    let p = punti[0];
    s.posiziona(avvio(p[0], p[2], p[1]));
    let inizio = std::time::Instant::now();
    for i in 0..6000 {
        s.avanza(1.0 / 60.0, &comandi_vari(i / 10), mondo);
    }
    let passo = inizio.elapsed().as_secs_f64() * 1e6 / s.passi() as f64;
    println!("quota_suolo {ricerca:.2} us, un passo {passo:.2} us");
    if cfg!(not(debug_assertions)) {
        assert!(ricerca < 5.0, "quota_suolo costa {ricerca:.2} us");
    }
}
