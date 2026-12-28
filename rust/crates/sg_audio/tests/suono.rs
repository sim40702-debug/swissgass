//! Prove sul suono generato fuori linea.

#[path = "comune/a_caso.rs"]
mod a_caso;
#[path = "comune/giro.rs"]
mod giro;

use a_caso::Partita;
use sg_audio::{
    Ambiente, EventoSuono, FuoriLinea, Sorgente, StatoSuono, TipoClic, TipoTraffico, Vista,
    VoceMotore, Volumi, sintetizza,
};
use sg_dati::formato::Superficie;
use sg_fisica::{IdVeicolo, ORDINE};

const FC: usize = 48_000;
/// Un blocco della sintesi: i comandi cambiano solo qui.
const BLOCCO: usize = 64;

fn sinistro(stereo: &[f32]) -> Vec<f32> {
    stereo.iter().step_by(2).copied().collect()
}

fn forza(y: &[f32]) -> f32 {
    (y.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / y.len().max(1) as f64).sqrt() as f32
}

fn picco(y: &[f32]) -> f32 {
    y.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// Ampiezza della frequenza `hz` (Goertzel con finestra di Hann).
fn riga(y: &[f32], hz: f64) -> f64 {
    let n = y.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in y.iter().enumerate() {
        let t = i as f64;
        let finestra = 0.5 - 0.5 * (std::f64::consts::TAU * t / n).cos();
        let (s, c) = (std::f64::consts::TAU * hz * t / FC as f64).sin_cos();
        re += f64::from(*x) * finestra * c;
        im += f64::from(*x) * finestra * s;
    }
    re.hypot(im) * 4.0 / n
}

fn solo(motore: f32, ambiente: f32, interfaccia: f32) -> FuoriLinea {
    FuoriLinea {
        volumi: Volumi {
            motore,
            ambiente,
            interfaccia,
            ..Volumi::default()
        },
        ..FuoriLinea::default()
    }
}

/// Niente natura attorno (con questi pesi tacciono anche uccelli e grilli).
fn silenzio() -> StatoSuono {
    StatoSuono {
        motore_acceso: false,
        ambiente: Ambiente {
            citta: 0.0,
            bosco: 0.0,
            notte: 0.3,
        },
        in_galleria: true,
        ..StatoSuono::default()
    }
}

fn in_moto(id: IdVeicolo, giri: f32, gas: f32) -> StatoSuono {
    StatoSuono {
        veicolo: id,
        giri,
        gas,
        ..StatoSuono::default()
    }
}

/// Scatti (differenze seconde) sul bordo dei blocchi e altrove: forza media e massimo. Se un comando cambiasse di colpo
/// il suono, il bordo sarebbe diverso dal resto.
fn bordi(y: &[f32]) -> [(f32, f32); 2] {
    let mut dati = [(0.0f64, 0u32, 0.0f32); 2];
    for (i, w) in y.windows(3).enumerate() {
        let scatto = (w[2] - 2.0 * w[1] + w[0]).abs();
        let sul_bordo = matches!((i + 2) % BLOCCO, 0 | 1);
        let d = &mut dati[usize::from(!sul_bordo)];
        d.0 += f64::from(scatto).powi(2);
        d.1 += 1;
        d.2 = d.2.max(scatto);
    }
    dati.map(|(somma, n, massimo)| ((somma / f64::from(n)).sqrt() as f32, massimo))
}

#[test]
fn partite_a_caso_sempre_sane() {
    // sei minuti attraverso tutto lo spazio degli stati, con ogni voce
    for (seme, voce) in [
        (1, VoceMotore::Predefinita),
        (2, VoceMotore::Oggi),
        (3, VoceMotore::Ricca),
        (4, VoceMotore::Ricca),
        (5, VoceMotore::Predefinita),
        (6, VoceMotore::Ricca),
    ] {
        let mut p = Partita::new(seme, 0.02);
        let come = FuoriLinea {
            voce,
            ..FuoriLinea::default()
        };
        let y = come.sintetizza(|_| p.prossimo(), 60.0);
        assert!(
            y.iter().all(|x| x.is_finite()),
            "seme {seme}: numeri non validi"
        );
        assert!(picco(&y) <= 1.0, "seme {seme}: picco {}", picco(&y));
        assert!(
            forza(&y[y.len() - 2 * FC..]) > 0.0 || p.prossimo().pausa,
            "seme {seme}: è rimasto muto"
        );
        let [bordo, altrove] = bordi(&sinistro(&y));
        assert!(
            bordo.0 < altrove.0 * 1.05,
            "seme {seme}: ai bordi dei blocchi {bordo:?}, altrove {altrove:?}"
        );
        assert!(
            bordo.1 < altrove.1 * 1.3,
            "seme {seme}: {bordo:?} {altrove:?}"
        );
    }
}

#[test]
fn motore_senza_clic() {
    // solo motore, senza fruscii che nascondano uno scatto: cambi di veicolo, spegnimenti, pause, galleria
    for seme in 10..14 {
        let mut p = Partita::new(seme, 0.0);
        let come = FuoriLinea {
            voce: VoceMotore::Ricca,
            ..solo(1.0, 0.0, 0.0)
        };
        let y = sinistro(&come.sintetizza(|_| p.prossimo(), 45.0));
        let scatto = y
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(scatto < 0.16, "seme {seme}: scatto {scatto}");
        let [bordo, altrove] = bordi(&y);
        assert!(
            bordo.0 < altrove.0 * 1.05,
            "seme {seme}: {bordo:?} {altrove:?}"
        );
        assert!(
            bordo.1 < altrove.1 * 1.3,
            "seme {seme}: {bordo:?} {altrove:?}"
        );
    }
}

#[test]
fn volumi_separati() {
    let mut stato = in_moto(IdVeicolo::Sm690, 6000.0, 1.0);
    stato.velocita = 30.0;
    let tutto = |fatto: bool| {
        let mut s = stato;
        if fatto {
            s.eventi.aggiungi(EventoSuono::Clic(TipoClic::Conferma));
        }
        s
    };
    let suona = |motore, ambiente, interfaccia| {
        let mut n = 0;
        let y = solo(motore, ambiente, interfaccia).sintetizza(
            |_| {
                n += 1;
                tutto(n == 30)
            },
            2.0,
        );
        forza(&y)
    };
    assert_eq!(suona(0.0, 0.0, 0.0), 0.0);
    let (m, a, i) = (
        suona(1.0, 0.0, 0.0),
        suona(0.0, 1.0, 0.0),
        suona(0.0, 0.0, 1.0),
    );
    assert!(m > 0.01 && a > 0.003 && i > 0.001, "{m} {a} {i}");
    // i tre gruppi non c'entrano l'uno con l'altro: le potenze si sommano
    let insieme = suona(1.0, 1.0, 1.0);
    let somma = (m * m + a * a + i * i).sqrt();
    assert!((insieme / somma - 1.0).abs() < 0.03, "{insieme} {somma}");
    // a metà cursore un quarto dell'ampiezza
    assert!((suona(0.5, 0.0, 0.0) / m - 0.25).abs() < 0.02);

    let muto = FuoriLinea {
        volumi: Volumi {
            muto: true,
            ..Volumi::default()
        },
        ..FuoriLinea::default()
    };
    let y = muto.sintetizza(|_| stato, 2.0);
    assert!(picco(&y[FC..]) < 1e-5, "muto: {}", picco(&y[FC..]));
}

#[test]
fn in_pausa_restano_solo_i_clic() {
    let mut n = 0;
    let y = sintetizza(
        |t| {
            n += 1;
            let mut s = in_moto(IdVeicolo::Sport1000, 9000.0, 1.0);
            s.velocita = 40.0;
            s.pausa = t > 1.0;
            if n == 150 {
                s.eventi.aggiungi(EventoSuono::Clic(TipoClic::Conferma));
            }
            s
        },
        4.0,
    );
    let tratto = |da: f64, a: f64| &y[(da * FC as f64) as usize * 2..(a * FC as f64) as usize * 2];
    assert!(forza(tratto(0.5, 1.0)) > 0.02);
    assert_eq!(picco(tratto(2.0, 2.4)), 0.0);
    assert!(
        picco(tratto(2.45, 2.9)) > 0.02,
        "il clic si sente anche in pausa"
    );
}

#[test]
fn la_nota_segue_i_giri() {
    for voce in [VoceMotore::Predefinita, VoceMotore::Ricca] {
        for id in ORDINE {
            let s = id.scheda();
            for quota in [0.35, 0.6, 0.85] {
                let giri = (s.minimo + (s.limitatore - s.minimo) * quota) as f32;
                let come = FuoriLinea {
                    voce,
                    ..solo(1.0, 0.0, 0.0)
                };
                let y = sinistro(&come.sintetizza(|_| in_moto(id, giri, 0.8), 3.0));
                let y = &y[FC..];
                let scoppi = f64::from(giri) / 120.0 * f64::from(s.cilindri);
                // le righe stanno sui multipli degli scoppi (sui multipli del ciclo se gli scoppi non sono pari)
                let passo = if matches!(id, IdVeicolo::Strada700 | IdVeicolo::Naked890) {
                    scoppi / 2.0
                } else {
                    scoppi
                };
                let righe = |fattore: f64| {
                    (1..=8)
                        .map(|n| riga(y, passo * f64::from(n) * fattore).powi(2))
                        .sum::<f64>()
                };
                let giuste = righe(1.0);
                for sbagliato in [0.97, 1.03] {
                    let altre = righe(sbagliato);
                    assert!(
                        giuste > 30.0 * altre,
                        "{} {voce:?} a {giri:.0} giri: {giuste:.2e} contro {altre:.2e}",
                        s.nome
                    );
                }
                // e la prima riga degli scoppi c'è davvero
                assert!(
                    riga(y, scoppi) > 0.05 * giuste.sqrt(),
                    "{} a {giri:.0} giri",
                    s.nome
                );
            }
        }
    }
}

/// Impronta di un motore: quanta energia in ogni terzo d'ottava, in decibel, a volume pari.
fn impronta(id: IdVeicolo) -> Vec<f64> {
    let stati = giro::giro(id, 1.0 / 60.0);
    let come = FuoriLinea {
        voce: VoceMotore::Predefinita,
        ..solo(1.0, 0.0, 0.0)
    };
    let mut n = 0;
    let y = sinistro(&come.sintetizza(
        |_| {
            n += 1;
            stati[n - 1]
        },
        10.0,
    ));
    let bande: Vec<f64> = (0..20)
        .map(|b| {
            let centro = 50.0 * 2f64.powf(f64::from(b) / 3.0);
            // qualche riga per banda, in otto momenti dell'accelerazione
            let mut somma = 0.0;
            for k in 0..8 {
                let da = 3 * FC + k * FC * 7 / 8;
                for j in -3..=3 {
                    somma +=
                        riga(&y[da..da + 4096], centro * 2f64.powf(f64::from(j) / 21.0)).powi(2);
                }
            }
            somma
        })
        .collect();
    let totale: f64 = bande.iter().sum();
    bande
        .iter()
        .map(|b| 10.0 * (b / totale + 1e-5).log10())
        .collect()
}

#[test]
fn ogni_veicolo_ha_la_sua_voce() {
    let impronte = ORDINE.map(impronta);
    let mut minima = f64::INFINITY;
    for i in 0..ORDINE.len() {
        for j in 0..i {
            let d = impronte[i]
                .iter()
                .zip(&impronte[j])
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>();
            let d = (d / impronte[i].len() as f64).sqrt();
            println!("{:?} - {:?}: {d:.1} dB", ORDINE[i], ORDINE[j]);
            minima = minima.min(d);
        }
    }
    assert!(
        minima > 3.0,
        "due motori si assomigliano troppo: {minima:.1} dB"
    );
}

#[test]
fn stesso_seme_stesso_suono() {
    let suona = |seme: u32| {
        let mut p = Partita::new(7, 0.02);
        FuoriLinea {
            seme,
            ..FuoriLinea::default()
        }
        .sintetizza(|_| p.prossimo(), 10.0)
    };
    assert_eq!(suona(5), suona(5));
    assert_ne!(suona(5), suona(6));
}

#[test]
fn anche_a_44100_e_96000() {
    for frequenza in [44_100, 96_000] {
        let mut p = Partita::new(21, 0.02);
        let come = FuoriLinea {
            frequenza,
            voce: VoceMotore::Ricca,
            ..FuoriLinea::default()
        };
        let y = come.sintetizza(|_| p.prossimo(), 20.0);
        assert!(y.iter().all(|x| x.is_finite()) && picco(&y) <= 1.0 && picco(&y) > 0.05);
    }
}

#[test]
fn scoppiettii_in_rilascio() {
    for (id, voce) in [
        (IdVeicolo::Sm450, VoceMotore::Predefinita),
        (IdVeicolo::Enduro450, VoceMotore::Predefinita),
        (IdVeicolo::DriftGt, VoceMotore::Predefinita),
    ] {
        let giri = id.scheda().limitatore as f32 * 0.8;
        let come = FuoriLinea {
            voce,
            ..solo(1.0, 0.0, 0.0)
        };
        // stesso rilascio, ma con il gas mai oltre la soglia che fa scoppiare
        let suona = |gas: f32| {
            let y = come.sintetizza(|t| in_moto(id, giri, if t < 1.0 { gas } else { 0.0 }), 2.0);
            picco(&y[(1.3 * FC as f64) as usize * 2..])
        };
        let (con, senza) = (suona(1.0), suona(0.8));
        assert!(con > senza * 1.5, "{id:?}: con {con}, senza {senza}");
    }
}

#[test]
fn casco_ovatta_e_porta_vento() {
    let suona = |vista, velocita| {
        let mut s = in_moto(IdVeicolo::Sport1000, 9000.0, 1.0);
        s.vista = vista;
        s.velocita = velocita;
        sinistro(&sintetizza(|_| s, 2.0))[FC..].to_vec()
    };
    let acuti = |y: &[f32]| y.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
    let (fuori, dentro) = (suona(Vista::Esterna, 0.0), suona(Vista::Casco, 0.0));
    assert!(
        acuti(&dentro) < 0.2 * acuti(&fuori),
        "gli acuti del motore spariscono"
    );
    let vento = |vista| {
        let mut s = silenzio();
        s.in_galleria = false;
        s.in_aria = true;
        s.velocita = 45.0;
        s.vista = vista;
        forza(&sintetizza(|_| s, 3.0)[2 * FC..])
    };
    assert!(vento(Vista::Casco) > 1.5 * vento(Vista::Esterna));
}

#[test]
fn galleria_con_la_coda() {
    let coda = |galleria: bool, muri: f32| {
        let mut n = 0;
        let y = sintetizza(
            |_| {
                n += 1;
                let mut s = silenzio();
                s.in_galleria = galleria;
                s.muri_vicini = muri;
                if n == 60 {
                    s.eventi.aggiungi(EventoSuono::Urto { forza: 1.0 });
                }
                s
            },
            4.0,
        );
        // un secondo abbondante dopo il colpo
        forza(&y[(2.6 * FC as f64) as usize * 2..(3.0 * FC as f64) as usize * 2])
    };
    let (galleria, case, aperto) = (coda(true, 0.0), coda(false, 1.0), coda(false, 0.0));
    assert!(galleria > 1e-3, "{galleria}");
    assert!(
        galleria > 10.0 * case.max(aperto),
        "{galleria} {case} {aperto}"
    );
}

#[test]
fn chi_passa_cambia_nota_e_lato() {
    let passa = |x: f32| {
        sintetizza(
            |t| {
                let mut s = silenzio();
                s.in_galleria = false;
                s.ambiente.notte = 0.72;
                let z = 60.0 - 30.0 * t as f32;
                s.traffico[2] = Some(Sorgente {
                    id: 9,
                    tipo: TipoTraffico::Moto,
                    x,
                    z,
                    vx: 0.0,
                    vz: -30.0,
                    velocita: 30.0,
                });
                s
            },
            4.0,
        )
    };
    let y = passa(4.0);
    let destro: Vec<f32> = y.iter().skip(1).step_by(2).copied().collect();
    let vicino = (1.8 * FC as f64) as usize..(2.2 * FC as f64) as usize;
    assert!(forza(&destro[vicino.clone()]) > 1.5 * forza(&sinistro(&y)[vicino]));
    // nota più alta mentre arriva (0,5-1 s) che mentre se ne va (3-3,5 s)
    let nota = |da: usize| {
        (100..400)
            .map(f64::from)
            .max_by(|a, b| {
                riga(&destro[da..da + FC / 2], *a).total_cmp(&riga(&destro[da..da + FC / 2], *b))
            })
            .unwrap()
    };
    let rapporto = nota(FC / 2) / nota(3 * FC);
    assert!(
        (1.12..1.26).contains(&rapporto),
        "rapporto {rapporto}, atteso circa 1,19"
    );
}

#[test]
fn ogni_suono_del_mondo_si_sente() {
    let prova = |nome: &str, cambia: &dyn Fn(&mut StatoSuono)| {
        let mut s = silenzio();
        s.in_galleria = false;
        s.ambiente.citta = 1.0;
        s.ambiente.notte = 0.3;
        let mut con = s;
        cambia(&mut con);
        let (prima, dopo) = (sintetizza(|_| s, 6.0), sintetizza(|_| con, 6.0));
        let scarto: Vec<f32> = prima.iter().zip(&dopo).map(|(a, b)| a - b).collect();
        assert!(forza(&scarto) > 1e-3, "{nome}: {}", forza(&scarto));
    };
    prova("pioggia", &|s| s.pioggia = 1.0);
    prova("vento", &|s| s.vento = 1.0);
    prova("fiume", &|s| s.fiume = 1.0);
    prova("lago", &|s| s.lago = 1.0);
    prova("campane", &|s| s.campane = 1.0);
    prova("treno", &|s| s.treno = 1.0);
    prova("uccelli", &|s| {
        s.ambiente = Ambiente {
            bosco: 1.0,
            citta: 0.0,
            notte: 0.0,
        }
    });
    prova("grilli", &|s| {
        s.ambiente = Ambiente {
            bosco: 1.0,
            citta: 0.0,
            notte: 1.0,
        }
    });
    prova("strisciata", &|s| s.strisciata = 1.0);
    for superficie in [
        Superficie::Asfalto,
        Superficie::Porfido,
        Superficie::Ciottoli,
        Superficie::Ghiaia,
        Superficie::Legno,
        Superficie::Prato,
    ] {
        prova("rotolamento", &|s| {
            s.velocita = 15.0;
            s.superficie = superficie;
        });
        prova("gomma che striscia", &|s| {
            s.velocita = 15.0;
            s.superficie = superficie;
            s.slitta_dietro = 1.0;
        });
    }
}

#[test]
fn avviamento_e_spegnimento() {
    let y = solo(1.0, 0.0, 0.0).sintetizza(
        |t| {
            let mut s = in_moto(IdVeicolo::Naked890, 1400.0, 0.0);
            s.motore_acceso = (0.5..4.0).contains(&t);
            s
        },
        6.0,
    );
    let tratto =
        |da: f64, a: f64| forza(&y[(da * FC as f64) as usize * 2..(a * FC as f64) as usize * 2]);
    assert!(tratto(0.0, 0.45) < 1e-4, "spento tace");
    assert!(
        tratto(0.6, 1.1) > 0.004,
        "il motorino gira: {}",
        tratto(0.6, 1.1)
    );
    assert!(
        tratto(1.6, 1.9) > 1.2 * tratto(3.5, 4.0),
        "prende e sale oltre il minimo"
    );
    assert!(tratto(5.0, 6.0) < 1e-4, "spento tace: {}", tratto(5.0, 6.0));
}
