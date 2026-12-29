//! Mappe che accompagnano la telecamera: foto e uso del suolo dei tasselli vicini, colore lontano, ombre e visibilità.

use crate::magazzino::Magazzino;
use crate::spazio::{PosizioneOcchio, SeguiOcchio};
use bevy::math::{DVec3, Vec4};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use glam::Vec2;
use rayon::prelude::*;
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::{FOTO_LATO, MASCHERA_LATO, Orizzonte, Tassello, Uso};
use sg_grafica::ambiente::{Ambiente, AmbienteGpu};
use sg_grafica::comune::{AggiornaAmbiente, CodaScritture, Comune, LATO_MAPPA, Scrittura};
use sg_grafica::mappe::{Fissa, Griglia, MappaPronta, componi, prepara_fissa};
use sg_grafica::materiali::{LIVELLI_FOTO, MappeSuolo, RIQUADRI};
use std::collections::HashMap;
use std::sync::Arc;

const PASSO_VICINA: f32 = 2.0;
const PASSO_LONTANA: f32 = 24.0;

/// Quali tasselli stanno nei riquadri delle mappe del suolo.
#[derive(Resource, Default)]
pub struct MappeVive {
    riquadri: HashMap<(i32, i32), (IdTassello, bool)>,
    lavori: Vec<Task<Option<(IdTassello, Vec<Scrittura>)>>>,
    vicina: Finestra,
    lontana: Finestra,
    /// [`Magazzino::confini`] all'ultimo controllo.
    confini: u32,
    /// Strato attuale (0 o 1) e avanzamento del passaggio.
    strato: usize,
    miscela: f32,
    centro_strato: [Option<Dove>; 2],
    in_arrivo: Option<Dove>,
    /// Angolo e generazione delle regioni con cui è fatto il colore lontano.
    colore: Option<(f64, f64, u32)>,
}

impl MappeVive {
    /// Una riga per capire che cosa manca.
    pub fn stato(&self) -> String {
        format!(
            "riquadri {} (lavori {}), vicina {}, lontana {}, in arrivo {}, miscela {:.1}",
            self.riquadri.len(),
            self.lavori.len(),
            self.vicina.tranquilla(),
            self.lontana.tranquilla(),
            self.in_arrivo.is_some(),
            self.miscela
        )
    }
    pub fn pronte(&self) -> bool {
        self.lavori.is_empty()
            && self.riquadri.len() >= RIQUADRI * RIQUADRI
            && self.vicina.tranquilla()
            && self.lontana.tranquilla()
            && self.in_arrivo.is_none()
            && self.miscela >= 1.0
    }
}

#[derive(Clone, Copy, Debug)]
struct Dove {
    x: f64,
    z: f64,
    lato: f32,
    base: f32,
}

#[derive(Default)]
struct Finestra {
    fissa: Option<(Arc<Fissa>, f64, f64)>,
    prepara: Option<Task<(Fissa, f64, f64)>>,
    /// Regioni caricate quando si è preparata (solo per quella lontana).
    generazione: u32,
    componi: Option<Task<(MappaPronta, f64, f64, Vec<u8>)>>,
    sole: Option<(Vec3, f64, f64)>,
}

impl Finestra {
    fn tranquilla(&self) -> bool {
        self.prepara.is_none() && self.componi.is_none() && self.sole.is_some()
    }
}

fn indice(v: i32) -> i32 {
    v.rem_euclid(RIQUADRI as i32)
}

/// Quanta acqua c'è nei 10 m intorno a una cella (0-255): lungo i fiumi il suolo diventa ghiaia.
fn greto(acqua: impl Fn(i64, i64) -> bool) -> u8 {
    let bagnate = (-2..=2)
        .flat_map(|j| (-2..=2).map(move |i| (i, j)))
        .filter(|&(i, j)| acqua(i, j))
        .count();
    (bagnate * 255 / 25) as u8
}

/// Una "foto" fatta con i colori della maglia larga, un blocco BC1 di colore unito ogni 4 x 4 punti. Serve dove la foto manca:
/// oltre il bordo dei pacchetti ridotti e in Italia. Senza, resterebbe nero o ciò che c'era prima in quel riquadro.
fn foto_larga(o: &Orizzonte, ax: f64, az: f64) -> Vec<u8> {
    let (c, r) = (o.colonne as i64, o.righe as i64);
    let punto = |i: i64, j: i64, k: usize| {
        let p = (j.clamp(0, r - 1) * c + i.clamp(0, c - 1)) as usize * 3 + k;
        o.colori.get(p).copied().unwrap_or(0) as f64
    };
    let mut v = Vec::new();
    for l in 0..LIVELLI_FOTO {
        let blocchi = (FOTO_LATO >> l) / 4;
        let passo = LATO_TASSELLO / blocchi as f64;
        for j in 0..blocchi {
            for i in 0..blocchi {
                let u = (ax + (i as f64 + 0.5) * passo - o.x0) / o.passo as f64;
                let w = (az + (j as f64 + 0.5) * passo - o.z0) / o.passo as f64;
                let (iu, iw, fu, fw) = (u.floor() as i64, w.floor() as i64, u.fract(), w.fract());
                let canale = |k: usize, massimo: f64| {
                    let a = punto(iu, iw, k) * (1.0 - fu) + punto(iu + 1, iw, k) * fu;
                    let b = punto(iu, iw + 1, k) * (1.0 - fu) + punto(iu + 1, iw + 1, k) * fu;
                    ((a * (1.0 - fw) + b * fw) / 255.0 * massimo).round() as u16
                };
                let colore = canale(0, 31.0) << 11 | canale(1, 63.0) << 5 | canale(2, 31.0);
                let [a, b] = colore.to_le_bytes();
                v.extend_from_slice(&[a, b, a, b, 0, 0, 0, 0]);
            }
        }
    }
    v
}

/// Prepara le scritture di foto e maschere di un tassello.
fn carica_riquadro(
    mag: &Magazzino,
    id: IdTassello,
    foto: AssetId<Image>,
    suolo: AssetId<Image>,
) -> Option<(IdTassello, Vec<Scrittura>)> {
    let (x, z) = id.centro();
    let larga = mag.larga();
    let t = mag.tassello(id);
    let reg = match mag.regione_di(id) {
        Some(r) => r,
        None => larga.regione(x, z)?.clone(),
    };
    let vuoto = Tassello::default();
    let dati_qui = t.as_ref().map_or(&vuoto, |t| &t.dati);
    let (qx, qz) = id.angolo();
    let finta;
    let bc1 = if dati_qui.foto_bc1.is_empty() {
        finta = foto_larga(&reg.regione.lontano, qx, qz);
        &finta
    } else {
        &dati_qui.foto_bc1
    };
    let (cx, cz) = (indice(id.ix) as u32, indice(id.iz) as u32);
    let mut v = Vec::new();
    let mut da = 0;
    for l in 0..LIVELLI_FOTO {
        let lato = FOTO_LATO >> l;
        let blocchi = lato / 4;
        let byte = blocchi * blocchi * 8;
        let Some(pezzo) = bc1.get(da..da + byte) else {
            break;
        };
        da += byte;
        v.push(Scrittura {
            immagine: foto,
            strato: 0,
            livello: l,
            colonna: cx * lato as u32,
            riga: cz * lato as u32,
            larghezza: lato as u32,
            righe: lato as u32,
            byte_per_riga: (blocchi * 8) as u32,
            blocco: 4,
            dati: pezzo.to_vec(),
        });
    }
    let (ax, az) = id.angolo();
    let acqua = |c: i64, r: i64| {
        let n = MASCHERA_LATO as i64 - 1;
        let i = r.clamp(0, n) as usize * MASCHERA_LATO + c.clamp(0, n) as usize;
        dati_qui.uso.get(i).copied() == Some(Uso::Acqua as u8)
    };
    let mut dati = Vec::with_capacity(MASCHERA_LATO * MASCHERA_LATO * 4);
    for r in 0..MASCHERA_LATO {
        for c in 0..MASCHERA_LATO {
            let i = r * MASCHERA_LATO + c;
            let u = reg
                .regione
                .urbano
                .qui(ax + c as f64 * 4.0 + 2.0, az + r as f64 * 4.0 + 2.0)
                .0;
            dati.extend_from_slice(&[
                dati_qui.bosco.get(i).copied().unwrap_or_else(|| {
                    // tassello assente: il bosco della maglia larga
                    let o = &reg.regione.lontano;
                    let i = ((ax + c as f64 * 4.0 + 2.0 - o.x0) / o.passo as f64).round() as usize;
                    let j = ((az + r as f64 * 4.0 + 2.0 - o.z0) / o.passo as f64).round() as usize;
                    let k = j * o.colonne as usize + i;
                    o.bosco.get(k).copied().unwrap_or(0)
                }),
                dati_qui.uso.get(i).copied().unwrap_or(0),
                (u * 2.5 * 255.0).min(255.0) as u8,
                greto(|i, j| acqua(c as i64 + i, r as i64 + j)),
            ]);
        }
    }
    v.push(Scrittura {
        immagine: suolo,
        strato: 0,
        livello: 0,
        colonna: cx * MASCHERA_LATO as u32,
        riga: cz * MASCHERA_LATO as u32,
        larghezza: MASCHERA_LATO as u32,
        righe: MASCHERA_LATO as u32,
        byte_per_riga: MASCHERA_LATO as u32 * 4,
        blocco: 1,
        dati,
    });
    Some((id, v))
}

/// Quote e ostacoli attorno a un punto, a passo di 2 m.
fn griglia_vicina(mag: &Magazzino, x0: f64, z0: f64) -> Griglia {
    let n = LATO_MAPPA;
    let passo = PASSO_VICINA as f64;
    let lato = n as f64 * passo;
    let (a, b) = (
        IdTassello::che_contiene(x0, z0),
        IdTassello::che_contiene(x0 + lato, z0 + lato),
    );
    let ids: Vec<IdTassello> = (a.iz..=b.iz)
        .flat_map(|iz| (a.ix..=b.ix).map(move |ix| IdTassello::new(ix, iz)))
        .collect();
    let tasselli: HashMap<IdTassello, _> = ids
        .iter()
        .filter_map(|id| mag.tassello(*id).map(|t| (*id, t)))
        .collect();
    let mut suolo = vec![0.0f32; n * n];
    let mut cima = vec![0.0f32; n * n];
    suolo
        .par_chunks_mut(n)
        .zip(cima.par_chunks_mut(n))
        .enumerate()
        .for_each(|(r, (rs, rc))| {
            let z = z0 + (r as f64 + 0.5) * passo;
            for c in 0..n {
                let x = x0 + (c as f64 + 0.5) * passo;
                let id = IdTassello::che_contiene(x, z);
                let (ax, az) = id.angolo();
                let (h, bosco) = match tasselli.get(&id) {
                    Some(t) => {
                        let (dx, dz) = (x - ax, z - az);
                        let i = (dz / 4.0) as usize * MASCHERA_LATO + (dx / 4.0) as usize;
                        (
                            t.dati.quote.altezza(dx, dz) as f32,
                            t.dati.bosco.get(i).copied().unwrap_or(0) as f32 / 255.0,
                        )
                    }
                    None => (mag.quota_larga(x, z), 0.0),
                };
                rs[c] = h;
                // chiome: alte 8-15 m, irregolari
                let caso = sg_forme::caso::Caso::da_posto(
                    (x / 6.0).floor() as i64,
                    (z / 6.0).floor() as i64,
                    3,
                )
                .uno();
                // un quarto delle celle resta aperto: nel bosco arrivano macchie di sole e un po' di cielo
                rc[c] = h + if bosco > 0.35 && caso > 0.25 {
                    (4.0 + 10.0 * caso) * bosco
                } else {
                    0.0
                };
            }
        });
    for (id, t) in &tasselli {
        let (ax, az) = id.angolo();
        for (p, e) in t.piante.iter().zip(&t.dati.edifici) {
            if e.solo_urti {
                continue;
            }
            let da =
                |v: f32, o: f64, z: f64| (((v as f64 + o - z) / passo).floor().max(0.0)) as usize;
            let (c0, c1) = (da(p.min.x, ax, x0), da(p.max.x, ax, x0).min(n - 1));
            let (r0, r1) = (da(p.min.y, az, z0), da(p.max.y, az, z0).min(n - 1));
            let cima_e = p.cima + e.alzata * 0.6;
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let q = Vec2::new(
                        (x0 + (c as f64 + 0.5) * passo - ax) as f32,
                        (z0 + (r as f64 + 0.5) * passo - az) as f32,
                    );
                    if sg_forme::forma::dentro(&p.contorno, q) {
                        let k = r * n + c;
                        cima[k] = cima[k].max(cima_e);
                    }
                }
            }
        }
    }
    Griglia {
        lato: n,
        passo: PASSO_VICINA,
        suolo,
        cima,
    }
}

fn griglia_lontana(mag: &Magazzino, x0: f64, z0: f64) -> Griglia {
    let n = LATO_MAPPA;
    let passo = PASSO_LONTANA as f64;
    let larga = mag.larga();
    let suolo: Vec<f32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            larga.quota(
                x0 + ((i % n) as f64 + 0.5) * passo,
                z0 + ((i / n) as f64 + 0.5) * passo,
            )
        })
        .collect();
    Griglia {
        lato: n,
        passo: PASSO_LONTANA,
        cima: suolo.clone(),
        suolo,
    }
}

/// Colore medio e bosco a 24 m.
fn colore_lontano(mag: &Magazzino, x0: f64, z0: f64) -> Vec<u8> {
    let n = LATO_MAPPA;
    let passo = PASSO_LONTANA as f64;
    let larga = mag.larga();
    let mut v = vec![0u8; n * n * 4];
    v.par_chunks_mut(4).enumerate().for_each(|(i, p)| {
        let (x, z) = (
            x0 + ((i % n) as f64 + 0.5) * passo,
            z0 + ((i / n) as f64 + 0.5) * passo,
        );
        let Some(o) = larga.maglia(x, z) else { return };
        let (c, r) = (o.colonne as i64, o.righe as i64);
        let u = (((x - o.x0) / o.passo as f64).round() as i64).clamp(0, c - 1);
        let w = (((z - o.z0) / o.passo as f64).round() as i64).clamp(0, r - 1);
        let k = (w * c + u) as usize;
        if let Some(q) = o.colori.get(k * 3..k * 3 + 3) {
            p[..3].copy_from_slice(q);
        }
        p[3] = o.bosco.get(k).copied().unwrap_or(0);
    });
    v
}

fn metti_a_fette(
    coda: &CodaScritture,
    immagine: AssetId<Image>,
    strato: u32,
    dati: &[u8],
    byte_punto: usize,
) {
    const RIGHE: usize = 128;
    let riga = LATO_MAPPA * byte_punto;
    for (k, pezzo) in dati.chunks(riga * RIGHE).enumerate() {
        coda.metti(Scrittura {
            immagine,
            strato,
            livello: 0,
            colonna: 0,
            riga: (k * RIGHE) as u32,
            larghezza: LATO_MAPPA as u32,
            righe: (pezzo.len() / riga) as u32,
            byte_per_riga: riga as u32,
            blocco: 1,
            dati: pezzo.to_vec(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn aggiorna(
    tempo: Res<Time>,
    mag: Option<Res<Magazzino>>,
    occhio: Res<PosizioneOcchio>,
    amb: Res<Ambiente>,
    mut vive: ResMut<MappeVive>,
    comune: Option<Res<Comune>>,
    mappe: Option<Res<MappeSuolo>>,
    coda: Res<CodaScritture>,
    (raggi, lampioni, mondo): (
        Res<crate::pezzi::Raggi>,
        Res<crate::luci::Lampioni>,
        Res<crate::pezzi::Mondo>,
    ),
    mut luci_viste: Local<u32>,
    mut gpu: ResMut<AmbienteGpu>,
    mut primo: Local<bool>,
) {
    let _orologio = crate::Orologio::di("mappe");
    let (Some(mag), Some(comune), Some(mappe)) = (mag, comune, mappe) else {
        return;
    };
    if occhio.0 == DVec3::ZERO {
        return;
    }
    if !*primo {
        *primo = true;
        vive.miscela = 1.0;
        gpu.strati = Vec4::new(0.0, 0.0, 1.0, gpu.strati.w);
    }
    let vive = &mut *vive;
    let o = occhio.0;
    let bacino = AsyncComputeTaskPool::get();

    // --- foto e maschere: 8 x 8 tasselli attorno
    // una regione aggiunta adesso porta tasselli che prima non c'erano: si riguardano tutti
    if vive.confini != mag.confini() && vive.lavori.is_empty() {
        vive.confini = mag.confini();
        vive.riquadri.clear();
    }
    let centro = IdTassello::che_contiene(o.x - 250.0, o.z - 250.0);
    let mezza = RIQUADRI as i32 / 2;
    let mut finiti = Vec::new();
    vive.lavori.retain_mut(|l| match block_on(poll_once(l)) {
        Some(f) => {
            finiti.push(f);
            false
        }
        None => true,
    });
    for (id, scritture) in finiti.into_iter().flatten() {
        for s in scritture {
            coda.metti(s);
        }
        vive.riquadri
            .insert((indice(id.ix), indice(id.iz)), (id, true));
    }
    for dz in 1 - mezza..=mezza {
        for dx in 1 - mezza..=mezza {
            let id = IdTassello::new(centro.ix + dx, centro.iz + dz);
            let k = (indice(id.ix), indice(id.iz));
            if vive.riquadri.get(&k).is_some_and(|q| q.0 == id) || vive.lavori.len() >= raggi.lavori
            {
                continue;
            }
            if mag.esiste(id) && !mag.viva(id) {
                // la sua regione sta arrivando
                continue;
            }
            vive.riquadri.insert(k, (id, false));
            if mag.viva(id) || mag.solo_largo(id) {
                let (m, f, s) = (mag.clone(), mappe.foto.id(), mappe.suolo.id());
                vive.lavori
                    .push(bacino.spawn(async move { carica_riquadro(&m, id, f, s) }));
            }
        }
    }

    // --- ombre e visibilità
    if *luci_viste != lampioni.versione && mondo.pronto() && vive.vicina.componi.is_none() {
        *luci_viste = lampioni.versione;
        vive.vicina.sole = None;
    }
    let sole = if amb.sole.y > -0.05 {
        amb.sole
    } else {
        amb.luna
    };
    for vicina in [true, false] {
        let (passo, scatto, soglia) = if vicina {
            (PASSO_VICINA as f64, 64.0, 300.0)
        } else {
            (PASSO_LONTANA as f64, 1536.0, 5000.0)
        };
        let lato = LATO_MAPPA as f64 * passo;
        let f = if vicina {
            &mut vive.vicina
        } else {
            &mut vive.lontana
        };
        if let Some(t) = &mut f.prepara
            && let Some((fissa, x0, z0)) = block_on(poll_once(t))
        {
            f.fissa = Some((Arc::new(fissa), x0, z0));
            f.prepara = None;
            f.sole = None;
        }
        let spostato = f.fissa.as_ref().is_none_or(|(_, x0, z0)| {
            (x0 + lato / 2.0 - o.x)
                .abs()
                .max((z0 + lato / 2.0 - o.z).abs())
                > soglia
        });
        // regioni nuove: da lontano le quote fini prendono il posto di quelle dell'orizzonte
        let cambiate = !vicina && f.generazione != mag.generazione() && mag.in_arrivo() == 0;
        if (spostato || cambiate) && f.prepara.is_none() {
            f.generazione = mag.generazione();
            let x0 = ((o.x - lato / 2.0) / scatto).round() * scatto;
            let z0 = ((o.z - lato / 2.0) / scatto).round() * scatto;
            let m = mag.clone();
            f.prepara = Some(bacino.spawn(async move {
                let g = if vicina {
                    griglia_vicina(&m, x0, z0)
                } else {
                    griglia_lontana(&m, x0, z0)
                };
                (prepara_fissa(g, vicina), x0, z0)
            }));
        }
        // il sole si è mosso?
        if let (Some((fissa, x0, z0)), None) = (&f.fissa, &f.componi) {
            let vecchio = f.sole.is_none_or(|(s, a, b)| {
                s.dot(sole) < 0.25f32.to_radians().cos() || a != *x0 || b != *z0
            });
            if vecchio {
                let (fi, x0, z0) = (fissa.clone(), *x0, *z0);
                let accesi: Vec<sg_forme::lampioni::Lampione> = if vicina {
                    lampioni.tutti().flat_map(|l| l.1).copied().collect()
                } else {
                    Vec::new()
                };
                let negozi: Vec<crate::luci::Negozio> = if vicina {
                    lampioni.negozi.values().flatten().copied().collect()
                } else {
                    Vec::new()
                };
                let colore = (x0, z0, f.generazione);
                let rifai = !vicina && vive.colore != Some(colore);
                if rifai {
                    vive.colore = Some(colore);
                }
                let m = mag.clone();
                f.componi = Some(bacino.spawn(async move {
                    let luci = if vicina {
                        crate::luci::mappa(
                            &accesi,
                            &negozi,
                            x0,
                            z0,
                            LATO_MAPPA,
                            PASSO_VICINA as f64,
                        )
                    } else if rifai {
                        colore_lontano(&m, x0, z0)
                    } else {
                        Vec::new()
                    };
                    (componi(&fi, sole, vicina), x0, z0, luci)
                }));
                f.sole = Some((sole, x0, z0));
            }
        }
    }
    // mappa lontana: si riscrive sul posto
    if let Some(t) = &mut vive.lontana.componi
        && let Some((m, _, _, colore)) = block_on(poll_once(t))
    {
        vive.lontana.componi = None;
        metti_a_fette(&coda, comune.lontana.id(), 0, &m.dati, 8);
        if !colore.is_empty() {
            metti_a_fette(&coda, mappe.lontano.id(), 0, &colore, 4);
        }
        if std::env::var("SG_TEMPI").is_ok() {
            let k = (512 * 1024 + 512) * 8;
            let v: Vec<f32> = (0..4)
                .map(|i| {
                    half::f16::from_le_bytes([m.dati[k + i * 2], m.dati[k + i * 2 + 1]]).to_f32()
                })
                .collect();
            println!(
                "lontana: base {} centro {v:?} sole {:?}",
                m.base, vive.lontana.sole
            );
        }
        gpu.lontana.w = m.base;
    }
    // mappa vicina: si scrive lo strato libero e poi si passa dall'uno all'altro
    if vive.in_arrivo.is_none()
        && vive.miscela >= 1.0
        && let Some(t) = &mut vive.vicina.componi
        && let Some((m, x0, z0, luci)) = block_on(poll_once(t))
    {
        vive.vicina.componi = None;
        let libero = 1 - vive.strato;
        metti_a_fette(&coda, comune.luci.id(), libero as u32, &luci, 4);
        metti_a_fette(&coda, comune.vicina.id(), libero as u32, &m.dati, 8);
        vive.in_arrivo = Some(Dove {
            x: x0,
            z: z0,
            lato: LATO_MAPPA as f32 * PASSO_VICINA,
            base: m.base,
        });
    }
    if let Some(d) = vive.in_arrivo
        && coda.vuota()
    {
        vive.strato = 1 - vive.strato;
        vive.centro_strato[vive.strato] = Some(d);
        vive.in_arrivo = None;
        vive.miscela = if vive.centro_strato[1 - vive.strato].is_some() {
            0.0
        } else {
            1.0
        };
    }
    if vive.miscela < 1.0 {
        // nelle fotografie (tanti lavori insieme) il passaggio è immediato
        let passo = if raggi.lavori > 12 {
            1.0
        } else {
            tempo.delta_secs().clamp(0.004, 0.1) / 1.2
        };
        vive.miscela = (vive.miscela + passo).min(1.0);
    }
    let org = DVec3::new(gpu.origine.x as f64, 0.0, gpu.origine.z as f64);
    let dove = |d: Option<Dove>| match d {
        Some(d) => Vec4::new(
            (d.x - org.x) as f32,
            (d.z - org.z) as f32,
            1.0 / d.lato,
            d.base,
        ),
        None => Vec4::new(1e7, 1e7, 1e-3, 0.0),
    };
    gpu.vicina = dove(vive.centro_strato[vive.strato]);
    gpu.vicina_prima = dove(vive.centro_strato[1 - vive.strato]);
    gpu.strati = Vec4::new(
        vive.strato as f32,
        (1 - vive.strato) as f32,
        vive.miscela,
        gpu.strati.w,
    );
    if let Some((_, x0, z0)) = &vive.lontana.fissa {
        gpu.lontana = Vec4::new(
            (x0 - org.x) as f32,
            (z0 - org.z) as f32,
            1.0 / (LATO_MAPPA as f32 * PASSO_LONTANA),
            gpu.lontana.w,
        );
    }
}

pub struct MappePlugin;

/// Cerca il fondovalle: il punto più basso entro un chilometro e mezzo. Da lì parte la nebbia.
fn fondovalle(
    mag: Option<Res<Magazzino>>,
    occhio: Res<PosizioneOcchio>,
    mut amb: ResMut<Ambiente>,
    tempo: Res<Time>,
    mut visto: Local<Option<(DVec3, u32, f32)>>,
) {
    let Some(mag) = mag else { return };
    let p = occhio.0;
    let vecchio = visto.is_none_or(|v| v.0.distance(p) > 120.0 || v.1 != mag.generazione());
    let meta = if vecchio {
        let l = mag.larga();
        let mut basso = f32::MAX;
        for r in -6..=6 {
            for c in -6..=6 {
                basso = basso.min(l.quota(p.x + c as f64 * 250.0, p.z + r as f64 * 250.0));
            }
        }
        let lontano = visto.is_none_or(|v| v.0.distance(p) > 1000.0);
        if lontano {
            amb.fondovalle = basso;
        }
        *visto = Some((p, mag.generazione(), basso));
        basso
    } else {
        visto.map_or(amb.fondovalle, |v| v.2)
    };
    // guidando si sposta piano: la nebbia non fa scalini
    let passo = (meta - amb.fondovalle) * (tempo.delta_secs() * 0.25).min(1.0);
    if passo.abs() > 0.001 {
        amb.fondovalle += passo;
    }
}

impl Plugin for MappePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MappeVive>().add_systems(
            PostUpdate,
            (aggiorna, fondovalle)
                .after(SeguiOcchio)
                .before(AggiornaAmbiente),
        );
    }
}
