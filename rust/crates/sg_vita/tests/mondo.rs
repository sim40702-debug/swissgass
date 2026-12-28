//! Auto ferme, treni e barche sui dati veri di Locarno.
#![allow(clippy::unwrap_used)]

use glam::{DVec2, DVec3};
use sg_forme::arredo::posti;
use sg_forme::arredo::zona::Zona;
use sg_vita::ferme::{Ferma, ferme};
use sg_vita::lago::{Acque, Barca, lago};
use sg_vita::treni::treni;
use std::path::PathBuf;

fn zona() -> Option<Zona> {
    let f = std::env::var_os("SGR_LOCARNO").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../dati/R_2696_1106.sgr"
            ))
        },
        PathBuf::from,
    );
    let z = Zona::apri(&f, 1000.0, -200.0, 1300.0);
    if z.is_none() {
        println!("PROVA SALTATA: {} non si apre", f.display());
    }
    z
}

#[test]
fn auto_ferme_in_ordine() {
    let Some(z) = zona() else { return };
    let tutte = || -> Vec<Ferma> {
        let mut ids: Vec<_> = z
            .tasselli
            .keys()
            .copied()
            .filter(|i| {
                (i.centro().0 - 1000.0).abs() < 1100.0 && (i.centro().1 + 200.0).abs() < 1100.0
            })
            .collect();
        ids.sort();
        ids.iter()
            .flat_map(|i| {
                z.con(*i, |l| {
                    let o: Vec<_> = posti::oggetti(l)
                        .iter()
                        .map(|o| (DVec2::new(o.p.x, o.p.z), o.modello.ingombro()))
                        .collect();
                    ferme(l, &o)
                })
                .unwrap()
            })
            .collect()
    };
    let inizio = std::time::Instant::now();
    let v = tutte();
    println!(
        "{} auto ferme in {:.0} ms (oggetti compresi)",
        v.len(),
        inizio.elapsed().as_secs_f64() * 1e3
    );
    assert!(v.len() > 60, "poche: {}", v.len());
    let w = tutte();
    assert!(
        v.iter()
            .zip(&w)
            .all(|(a, b)| a.posa.p == b.posa.p && a.colore == b.colore),
        "non sono sempre le stesse"
    );
    let mut in_strada = 0;
    for (i, a) in v.iter().enumerate() {
        let s = a.sagoma();
        for q in s.angoli() {
            in_strada += usize::from(z.rete.coperto(q.x, q.y, a.posa.p.y, u32::MAX, 0.0, false));
            assert!(
                !z.edificio(q.x, q.y, a.posa.p.y + 1.0),
                "dentro una casa: {:?}",
                a.posa.p
            );
        }
        // tra tasselli diversi possono sfiorarsi solo sul confine: mai una dentro l'altra
        assert!(
            v[i + 1..]
                .iter()
                .all(|b| !b.sagoma().stretta(0.2).tocca(&s.stretta(0.2))),
            "due auto nello stesso posto a {:?}",
            a.posa.p
        );
    }
    assert_eq!(in_strada, 0);
}

#[test]
fn i_treni_girano_senza_salti() {
    let Some(z) = zona() else { return };
    let t = treni(&z.rete.regione);
    println!(
        "{} treni, {:?} km",
        t.len(),
        t.iter()
            .map(|t| (t.lunga() / 100.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    assert!(!t.is_empty() && t[0].lunga() > 8000.0);
    let mut prima: Vec<Vec<DVec3>> = vec![];
    for k in 0..40_000 {
        let s = f64::from(k) * 0.1;
        let v: Vec<Vec<DVec3>> = t
            .iter()
            .map(|t| t.vetture(s).iter().map(|c| c.p).collect())
            .collect();
        for (a, b) in v.iter().zip(&prima) {
            assert!(
                a.iter().zip(b).all(|(p, q)| p.distance(*q) < 2.6),
                "salto a {s}"
            );
        }
        if v.len() == 2 {
            let d = v[0]
                .iter()
                .flat_map(|p| v[1].iter().map(|q| p.distance(*q)))
                .fold(f64::MAX, f64::min);
            assert!(d > 2.9, "si scontrano a {s}: {d} m, {:?}", v[0][0]);
        }
        prima = v;
    }
}

#[test]
fn le_barche_stanno_in_acqua() {
    let Some(z) = zona() else { return };
    let r = &z.rete.regione;
    let inizio = std::time::Instant::now();
    let l = lago(r);
    let specchio = r.specchi.iter().max_by_key(|s| s.contorno.len()).unwrap();
    let acque = Acque::nuove(specchio, r.livello_lago);
    println!(
        "{} ormeggiate, {:.0} ms",
        l.ormeggiate.len(),
        inizio.elapsed().as_secs_f64() * 1e3
    );
    assert!(l.ormeggiate.len() > 40);
    for o in &l.ormeggiate {
        assert!(acque.dentro(DVec2::new(o.p.x, o.p.z)), "a terra: {:?}", o.p);
    }
    let (mut battello, mut altre) = (0, 0);
    for (b, p) in l.punti() {
        assert!(
            acque.libera(DVec2::new(p.x, p.z), 14.0),
            "{b:?} a riva: {p:?}"
        );
        if b == Barca::Battello {
            battello += 1
        } else {
            altre += 1
        }
    }
    println!("{battello} punti di linea, {altre} al largo");
    assert!(battello > 0 && altre > 0);
    for k in 0..6000 {
        let t = f64::from(k);
        for (i, a) in l.in_moto(t, DVec3::new(0.0, 193.0, 2500.0), 1e5, false) {
            let b = l.in_moto(t + 1.0, DVec3::new(0.0, 193.0, 2500.0), 1e5, false);
            let c = b.iter().find(|q| q.0 == i).unwrap().1;
            assert!(a.p.distance(c.p) < 10.0, "salto");
        }
        if k > 60 {
            break;
        }
    }
}

#[test]
fn la_gente_sta_fuori_dalla_strada() {
    use sg_vita::passanti::{Gente, MASSIMO, Momento, sentieri};
    use sg_vita::traffico::Giocatore;
    let Some(z) = zona() else { return };
    let mut g = Gente::nuova(3);
    let mut ids: Vec<_> = z.tasselli.keys().copied().collect();
    ids.sort();
    let inizio = std::time::Instant::now();
    let (mut metri, mut quanti) = (0.0, 0);
    for i in ids {
        let s = z
            .con(i, |l| {
                let o: Vec<_> = posti::oggetti(l)
                    .iter()
                    .map(|o| (DVec2::new(o.p.x, o.p.z), o.modello.ingombro()))
                    .collect();
                sentieri(l, &o)
            })
            .unwrap();
        metri += s.iter().map(|s| s.linea.lunga()).sum::<f64>();
        quanti += s.len();
        g.metti(i, std::sync::Arc::new(s));
    }
    println!(
        "{quanti} sentieri, {:.1} km, {:.0} ms per tutti",
        metri / 1000.0,
        inizio.elapsed().as_secs_f64() * 1e3
    );
    let m = Momento {
        centro: DVec3::new(820.0, 200.0, -20.0),
        sguardo: None,
        giocatore: None,
        densita: 1.0,
        ora: 16.0,
        pioggia: 0.0,
    };
    let mut prima: std::collections::HashMap<u32, DVec3> = Default::default();
    let (mut in_strada, mut conti) = (0usize, 0usize);
    let mut durata = 0.0;
    for k in 0..30 * 600 {
        // chi gioca attraversa la piazza avanti e indietro
        let x = 820.0 + 60.0 * (f64::from(k) * 0.004).sin();
        let v = 60.0 * 0.004 * 30.0 * (f64::from(k) * 0.004).cos();
        let gioca = Giocatore {
            p: DVec3::new(x, 201.0, -20.0),
            angolo: -std::f64::consts::FRAC_PI_2,
            velocita: v,
            mezzo: [1.0, 0.4],
        };
        let t = std::time::Instant::now();
        g.avanza(
            1.0 / 30.0,
            &Momento {
                giocatore: Some(gioca),
                ..m
            },
        );
        durata += t.elapsed().as_secs_f64();
        assert!(g.persone.len() <= MASSIMO);
        for p in &g.persone {
            if let Some(q) = prima.insert(p.id, p.p) {
                assert!(q.distance(p.p) < 0.2, "salto di {}", q.distance(p.p));
            }
            if k % 30 == 0 && p.ampiezza() > 0.5 {
                conti += 1;
                in_strada += usize::from(
                    z.rete.coperto(p.p.x, p.p.z, p.p.y, u32::MAX, -0.4, true)
                        && !z.rete.in_piazza(p.p.x, p.p.z),
                );
            }
        }
    }
    println!(
        "{} persone in tutto, {in_strada} volte in strada su {conti}, {:.1} us a fotogramma",
        prima.len(),
        durata / 18000.0 * 1e6
    );
    assert!(prima.len() > 15);
    assert!(in_strada * 200 < conti, "troppi in carreggiata");
    // di notte con la pioggia resta quasi nessuno
    g.svuota();
    for _ in 0..90 {
        g.avanza(
            1.0 / 30.0,
            &Momento {
                ora: 2.0,
                pioggia: 1.0,
                ..m
            },
        );
    }
    assert!(
        g.persone.len() < 4,
        "{} in giro alle due di notte",
        g.persone.len()
    );
}

#[test]
fn i_piccioni_volano_via_e_tornano() {
    use sg_vita::traffico::Giocatore;
    use sg_vita::uccelli::{Specie, Uccelli};
    let mut u = Uccelli::default();
    u.piazze(vec![
        DVec3::new(30.0, 0.0, 0.0),
        DVec3::new(60.0, 0.0, 10.0),
    ]);
    let centro = DVec3::ZERO;
    let alti = |u: &Uccelli| {
        u.tutti(centro)
            .iter()
            .filter(|q| q.specie == Specie::Piccione && q.p.y > 1.0)
            .count()
    };
    for _ in 0..30 {
        u.avanza(0.033, centro, None, None, 0.0);
    }
    assert_eq!(alti(&u), 0);
    let g = Giocatore {
        p: DVec3::new(26.0, 0.0, 0.0),
        angolo: 0.0,
        velocita: 5.0,
        mezzo: [1.0, 0.4],
    };
    let mut prima: Vec<DVec3> = vec![];
    for _ in 0..90 {
        u.avanza(0.033, centro, Some(&g), None, 0.0);
        let q: Vec<DVec3> = u
            .tutti(centro)
            .iter()
            .filter(|q| q.specie == Specie::Piccione)
            .map(|q| q.p)
            .collect();
        if prima.len() == q.len() {
            assert!(
                q.iter().zip(&prima).all(|(a, b)| a.distance(*b) < 1.5),
                "salto in volo"
            );
        }
        prima = q;
    }
    assert!(alti(&u) > 5, "non scappano");
    for _ in 0..600 {
        u.avanza(0.033, centro, None, None, 0.0);
    }
    assert_eq!(alti(&u), 0, "non si posano più");
}
