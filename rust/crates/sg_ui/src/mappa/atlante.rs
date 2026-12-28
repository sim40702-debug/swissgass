//! I dati della mappa attorno a chi gioca, preparati in secondo piano: strade in celle da 1 km, acque, verde, ferrovie,
//! nomi, rilievo. Ogni regione caricata ha la sua [`Parte`], fatta una volta sola; l'atlante le mette insieme e si rifà quando
//! una regione arriva o se ne va. Gli edifici si leggono dai tasselli quando si guardano da vicino.

use super::ricerca::Luogo;
use bevy::log::debug;
use sg_dati::coord::IdTassello;
use sg_dati::formato::{Griglia80, Orizzonte, TipoStrada};
use sg_mondo::Magazzino;
use sg_mondo::magazzino::RegioneViva;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// x minimo, x massimo, z minimo, z massimo.
pub type Riquadro = [f32; 4];

pub fn riquadro(p: &[[f32; 2]]) -> Riquadro {
    let mut r = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    for [x, z] in p {
        r = [r[0].min(*x), r[1].max(*x), r[2].min(*z), r[3].max(*z)];
    }
    r
}

pub fn si_toccano(a: &Riquadro, b: &Riquadro) -> bool {
    a[0] <= b[1] && a[1] >= b[0] && a[2] <= b[3] && a[3] >= b[2]
}

pub struct StradaMappa {
    pub r: Riquadro,
    pub classe: u8,
    pub ponte: bool,
    pub galleria: bool,
    pub nome: Arc<str>,
    pub punti: Vec<[f32; 2]>,
}

pub struct Poligono {
    pub r: Riquadro,
    pub anelli: Vec<Vec<[f32; 2]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verde {
    Parco,
    Prato,
    Cimitero,
    Sport,
}

pub struct Percorso {
    pub r: Riquadro,
    pub largo: f32,
    pub punti: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interesse {
    Chiesa,
    Stazione,
    Galleria,
    Ponte,
}

pub struct PuntoInteresse {
    pub tipo: Interesse,
    pub nome: String,
    pub posto: [f32; 2],
}

pub struct NomeLuogo {
    pub nome: String,
    /// 0 città, 1 paese grande, 2 paese, 3 quartiere o frazione.
    pub ordine: u8,
    pub posto: [f32; 2],
}

pub struct NomeZona {
    pub nome: String,
    pub posto: [f32; 2],
    pub verticale: bool,
    /// Pezzi di confine: quelli tagliati dal bordo dei dati non sono confini veri e mancano.
    pub confini: Vec<Vec<[f32; 2]>>,
}

/// Case di un tassello, già in metri del gioco.
pub struct CaseTassello {
    pub case: Vec<(Riquadro, bool, Vec<[f32; 2]>)>,
}

/// Rilievo ombreggiato e bosco su una griglia sola per tutte le regioni.
#[derive(Default)]
pub struct Rilievo {
    pub x0: f64,
    pub z0: f64,
    pub passo: f64,
    pub colonne: usize,
    pub righe: usize,
    /// Luce 0-255 (128 = in piano); 0 = nessun dato.
    pub luce: Vec<u8>,
    pub bosco: Vec<u8>,
}

const CELLA: f32 = 1000.0;

/// Quello che una regione porta sulla mappa.
#[derive(Default)]
pub struct Parte {
    area: [f64; 4],
    strade: Vec<Arc<StradaMappa>>,
    /// Strade per cella, solo nelle celle di questa regione.
    celle: HashMap<(i32, i32), Vec<u32>>,
    verdi: Vec<Arc<(Verde, Poligono)>>,
    acque: Vec<Arc<Poligono>>,
    fiumi: Vec<Arc<Percorso>>,
    ferrovie: Vec<Arc<Percorso>>,
    funivie: Vec<Arc<Percorso>>,
    luoghi: Vec<Arc<NomeLuogo>>,
    zone: Vec<Arc<NomeZona>>,
    interesse: Vec<Arc<PuntoInteresse>>,
    laghi: Vec<([f32; 2], String)>,
    quartieri: Option<Arc<([f64; 4], Griglia80)>>,
    rilievo: Rilievo,
    ricerca: Vec<Luogo>,
    /// Per ogni nome di via il tratto più lungo: porta la ricerca al posto giusto.
    vie: HashMap<Arc<str>, (f32, [f32; 2])>,
}

type Case = HashMap<IdTassello, Arc<CaseTassello>>;
/// Oltre tanti tasselli guardati le case più vecchie si dimenticano (circa 40 kB l'uno).
const CASE_TENUTE: usize = 900;

pub struct Atlante {
    pub mag: Magazzino,
    /// Le parti con il numero della loro regione.
    parti: Vec<(usize, Arc<Parte>)>,
    pub strade: Vec<Arc<StradaMappa>>,
    celle: HashMap<(i32, i32), Vec<u32>>,
    pub verdi: Vec<Arc<(Verde, Poligono)>>,
    pub acque: Vec<Arc<Poligono>>,
    pub fiumi: Vec<Arc<Percorso>>,
    pub ferrovie: Vec<Arc<Percorso>>,
    pub funivie: Vec<Arc<Percorso>>,
    pub luoghi: Vec<Arc<NomeLuogo>>,
    pub zone: Vec<Arc<NomeZona>>,
    pub interesse: Vec<Arc<PuntoInteresse>>,
    pub laghi: Vec<([f32; 2], String)>,
    pub quartieri: Vec<Arc<([f64; 4], Griglia80)>>,
    pub rilievo: Rilievo,
    pub ricerca: Vec<Luogo>,
    pub limiti: [f64; 4],
    case: Arc<Mutex<Case>>,
}

fn classe(t: TipoStrada) -> u8 {
    use TipoStrada as T;
    match t {
        T::Pedonale | T::Pontile => 0,
        T::Residenziale | T::NonClassificata | T::ZonaIncontro => 1,
        T::Terziaria | T::RaccordoTerziaria => 2,
        T::Secondaria | T::RaccordoSecondaria => 3,
        T::Principale | T::RaccordoPrincipale => 4,
        T::Semiautostrada | T::RampaSemiautostrada => 5,
        T::Autostrada | T::RampaAutostrada => 6,
    }
}

fn piatti(p: &[[f64; 2]]) -> Vec<[f32; 2]> {
    p.iter().map(|q| [q[0] as f32, q[1] as f32]).collect()
}
fn dall_alto(p: &[[f64; 3]]) -> Vec<[f32; 2]> {
    p.iter().map(|q| [q[0] as f32, q[2] as f32]).collect()
}
fn poligono(contorno: &[[f64; 2]], buchi: &[Vec<[f64; 2]>]) -> Poligono {
    let mut anelli = vec![piatti(contorno)];
    let r = riquadro(&anelli[0]);
    anelli.extend(buchi.iter().map(|b| piatti(b)));
    Poligono { r, anelli }
}
fn celle_di(r: &Riquadro) -> impl Iterator<Item = (i32, i32)> + use<> {
    let c = |v: f32| (v / CELLA).floor() as i32;
    let (x0, x1, z0, z1) = (c(r[0]), c(r[1]), c(r[2]), c(r[3]));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
}

/// Il rilievo di una regione, con la luce da nord-ovest.
fn ombreggia(o: &Orizzonte) -> Rilievo {
    let (w, h) = (o.colonne as usize, o.righe as usize);
    if w < 3 || h < 3 {
        return Rilievo::default();
    }
    let passo = f64::from(o.passo);
    let mut ris = Rilievo {
        x0: o.x0,
        z0: o.z0,
        passo,
        colonne: w,
        righe: h,
        luce: vec![0; w * h],
        bosco: o.bosco.clone(),
    };
    ris.bosco.resize(w * h, 0);
    let q = |c: usize, r: usize| f32::from(o.quote[r * w + c]) * o.scala;
    for j in 0..h {
        for i in 0..w {
            if o.quote[j * w + i] == 0 {
                continue;
            }
            let dx = q((i + 1).min(w - 1), j) - q(i.saturating_sub(1), j);
            let dz = q(i, (j + 1).min(h - 1)) - q(i, j.saturating_sub(1));
            let ombra = (-dx - dz) / (2.0 * passo as f32);
            let v = 0.5 + (ombra * 0.75).clamp(-0.5, 0.5);
            ris.luce[j * w + i] = (v * 254.0) as u8 + 1;
        }
    }
    ris
}

/// Un rilievo solo per tutte le parti.
fn unisci_rilievi(tutti: &[&Rilievo]) -> Rilievo {
    let tutti: Vec<_> = tutti.iter().filter(|r| r.colonne > 2).collect();
    let Some(prima) = tutti.first() else {
        return Rilievo::default();
    };
    let passo = prima.passo;
    let mut l = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
    for r in &tutti {
        let (x1, z1) = (
            r.x0 + (r.colonne - 1) as f64 * passo,
            r.z0 + (r.righe - 1) as f64 * passo,
        );
        l = [l[0].min(r.x0), l[1].max(x1), l[2].min(r.z0), l[3].max(z1)];
    }
    let colonne = ((l[1] - l[0]) / passo).round() as usize + 1;
    let righe = ((l[3] - l[2]) / passo).round() as usize + 1;
    let mut ris = Rilievo {
        x0: l[0],
        z0: l[2],
        passo,
        colonne,
        righe,
        luce: vec![0; colonne * righe],
        bosco: vec![0; colonne * righe],
    };
    for r in tutti {
        let (dc, dr) = (
            ((r.x0 - l[0]) / passo).round() as usize,
            ((r.z0 - l[2]) / passo).round() as usize,
        );
        for j in 0..r.righe {
            for i in 0..r.colonne {
                let (k, n) = ((j + dr) * colonne + i + dc, j * r.colonne + i);
                // dove due regioni si sovrappongono i dati sono gli stessi: basta la prima
                if ris.luce[k] == 0 {
                    ris.luce[k] = r.luce[n];
                    ris.bosco[k] = r.bosco[n];
                }
            }
        }
    }
    ris
}

impl Parte {
    fn nuova(mag: &Magazzino, r: &RegioneViva, lago: impl Fn(f64, f64) -> Option<String>) -> Self {
            let g = &r.regione;
            let mut a = Self {
                area: g.area,
                rilievo: ombreggia(&g.lontano),
                ..Default::default()
            };
            // ogni regione disegna solo ciò che è suo: ai margini ci sono le stesse cose della vicina
            let mio = |x: f32, z: f32| mag.e_di(r.numero, f64::from(x), f64::from(z));
            let mia_cella =
                |c: (i32, i32)| mio((c.0 as f32 + 0.5) * CELLA, (c.1 as f32 + 0.5) * CELLA);
            for s in g.strade.iter().chain(&g.pedonali) {
                if s.riempimento || s.punti.len() < 2 {
                    continue;
                }
                let punti = dall_alto(&s.punti);
                let q = riquadro(&punti);
                let n = a.strade.len() as u32;
                let mut usata = false;
                for c in celle_di(&q).filter(|c| mia_cella(*c)) {
                    a.celle.entry(c).or_default().push(n);
                    usata = true;
                }
                if !usata {
                    continue;
                }
                let nome: Arc<str> = s.nome.as_str().into();
                let lunga: f32 = punti
                    .windows(2)
                    .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
                    .sum();
                let mezzo = punti[punti.len() / 2];
                if !nome.is_empty() && mio(mezzo[0], mezzo[1]) {
                    let v = a.vie.entry(nome.clone()).or_insert((0.0, mezzo));
                    if lunga > v.0 {
                        *v = (lunga, mezzo);
                    }
                }
                let corda = (punti[0][0] - punti[punti.len() - 1][0])
                    .hypot(punti[0][1] - punti[punti.len() - 1][1]);
                if mio(mezzo[0], mezzo[1])
                    && ((s.galleria && corda > 150.0) || (s.ponte && corda > 60.0))
                {
                    let (tipo, che) = if s.galleria {
                        (Interesse::Galleria, "Galleria")
                    } else {
                        (Interesse::Ponte, "Ponte")
                    };
                    let nome = if nome.is_empty() {
                        che.into()
                    } else {
                        format!("{che}, {nome}")
                    };
                    a.interesse.push(Arc::new(PuntoInteresse {
                        tipo,
                        nome,
                        posto: mezzo,
                    }));
                }
                a.strade.push(Arc::new(StradaMappa {
                    r: q,
                    classe: classe(s.tipo),
                    ponte: s.ponte,
                    galleria: s.galleria,
                    nome,
                    punti,
                }));
            }
            for v in &g.aree {
                let tipo = match v.tipo.as_str() {
                    "parco" => Verde::Parco,
                    "prato" => Verde::Prato,
                    "cimitero" => Verde::Cimitero,
                    "sport" => Verde::Sport,
                    _ => continue,
                };
                let p = poligono(&v.contorno, &v.buchi);
                let (cx, cz) = ((p.r[0] + p.r[1]) / 2.0, (p.r[2] + p.r[3]) / 2.0);
                if !mio(cx, cz) {
                    continue;
                }
                if !v.nome.is_empty() && tipo != Verde::Prato {
                    let genere = match tipo {
                        Verde::Parco => "Parco",
                        Verde::Sport => "Campo sportivo",
                        _ => "Luogo",
                    };
                    a.ricerca.push(Luogo::nuovo(
                        &v.nome,
                        genere,
                        4,
                        f64::from(cx),
                        f64::from(cz),
                        1.2,
                    ));
                }
                a.verdi.push(Arc::new((tipo, p)));
            }
            a.acque
                .extend(g.specchi.iter().map(|s| Arc::new(poligono(&s.contorno, &s.buchi))));
            let linea = |punti: Vec<[f32; 2]>, largo: f32| {
                Arc::new(Percorso {
                    r: riquadro(&punti),
                    largo,
                    punti,
                })
            };
            a.fiumi
                .extend(g.fiumi.iter().map(|f| linea(piatti(&f.punti), f.larghezza)));
            a.ferrovie.extend(
                g.ferrovie
                    .iter()
                    .filter(|f| !f.galleria)
                    .map(|f| linea(dall_alto(&f.punti), 2.4)),
            );
            for f in &g.funivie {
                let p: Vec<[f32; 2]> = f
                    .punti
                    .iter()
                    .map(|q| [q.0[0] as f32, q.0[2] as f32])
                    .collect();
                if p.len() < 2 {
                    continue;
                }
                for (q, dove) in [(p[0], "partenza"), (p[p.len() - 1], "arrivo")] {
                    if mio(q[0], q[1]) {
                        let nome = if f.nome.is_empty() {
                            "Stazione"
                        } else {
                            f.nome.as_str()
                        };
                        a.interesse.push(Arc::new(PuntoInteresse {
                            tipo: Interesse::Stazione,
                            nome: format!("{nome} ({dove})"),
                            posto: q,
                        }));
                    }
                }
                if !f.nome.is_empty() && mio(p[0][0], p[0][1]) {
                    let q = p[0];
                    a.ricerca.push(Luogo::nuovo(
                        &f.nome,
                        "Stazione",
                        4,
                        f64::from(q[0]),
                        f64::from(q[1]),
                        1.2,
                    ));
                }
                a.funivie.push(linea(p, 1.5));
            }
            for l in g.localita.iter().filter(|l| mio(l.x as f32, l.z as f32)) {
                let (genere, ordine, scala) = match l.tipo.as_str() {
                    "city" => ("Città", 0, 0.35),
                    "town" => ("Città", 1, 0.45),
                    "village" => ("Paese", 2, 0.6),
                    "suburb" | "quarter" | "neighbourhood" => ("Quartiere", 3, 1.0),
                    "hamlet" => ("Frazione", 3, 1.0),
                    _ => ("Luogo", 3, 1.0),
                };
                a.ricerca.push(Luogo::nuovo(
                    &l.nome,
                    genere,
                    ordine.max(1),
                    l.x,
                    l.z,
                    scala,
                ));
                a.luoghi.push(Arc::new(NomeLuogo {
                    nome: l.nome.clone(),
                    ordine,
                    posto: [l.x as f32, l.z as f32],
                }));
            }
            for z in &g.zone {
                let e = z.etichetta;
                a.zone.push(Arc::new(NomeZona {
                    nome: z.nome.clone(),
                    posto: [e[0] as f32, e[1] as f32],
                    verticale: z.verticale,
                    confini: confini_veri(&piatti(&z.contorno), &g.area.map(|v| v as f32), mio),
                }));
            }
            a.quartieri = Some(Arc::new((g.cuore, g.urbano.clone())));
        // i laghi grandi portano il loro nome; ai margini tra due regioni una volta sola
        let acque = a.acque.clone();
        let mut grandi: Vec<&Arc<Poligono>> = acque.iter().filter(|l| area(&l.r) > 3e5).collect();
        grandi.sort_by(|x, y| area(&y.r).total_cmp(&area(&x.r)));
        for l in grandi {
            if let Some(p) = punto_interno(&l.anelli[0], &l.r)
                && let Some(nome) = lago(f64::from(p[0]), f64::from(p[1]))
                && !a.laghi.iter().any(|x| x.1 == nome)
            {
                a.laghi.push((p, nome));
            }
        }
        a
    }
}

impl Atlante {
    /// Le regioni caricate adesso. Da chiamare fuori dal filo principale: qualche decimo di secondo per ogni regione che
    /// `prima` non aveva. `lago` dice come si chiama l'acqua in un punto.
    pub fn nuovo(mag: Magazzino, prima: Option<&Atlante>, lago: impl Fn(f64, f64) -> Option<String>) -> Self {
        let parti: Vec<(usize, Arc<Parte>)> = mag
            .regioni()
            .iter()
            .map(|r| {
                let gia = prima.and_then(|a| a.parti.iter().find(|p| p.0 == r.numero));
                let p = gia.map_or_else(|| Arc::new(Parte::nuova(&mag, r, &lago)), |p| p.1.clone());
                (r.numero, p)
            })
            .collect();
        let mut a = Self {
            strade: Vec::new(),
            celle: HashMap::new(),
            verdi: Vec::new(),
            acque: Vec::new(),
            fiumi: Vec::new(),
            ferrovie: Vec::new(),
            funivie: Vec::new(),
            luoghi: Vec::new(),
            zone: Vec::new(),
            interesse: Vec::new(),
            laghi: Vec::new(),
            quartieri: Vec::new(),
            rilievo: unisci_rilievi(&parti.iter().map(|p| &p.1.rilievo).collect::<Vec<_>>()),
            ricerca: Vec::new(),
            limiti: [f64::MAX, f64::MIN, f64::MAX, f64::MIN],
            case: prima.map_or_else(Arc::default, |p| p.case.clone()),
            mag,
            parti: Vec::new(),
        };
        let mut vie: HashMap<Arc<str>, (f32, [f32; 2])> = HashMap::new();
        for (_, p) in &parti {
            let l = &mut a.limiti;
            *l = [
                l[0].min(p.area[0]),
                l[1].max(p.area[1]),
                l[2].min(p.area[2]),
                l[3].max(p.area[3]),
            ];
            let da = a.strade.len() as u32;
            a.strade.extend(p.strade.iter().cloned());
            for (c, v) in &p.celle {
                a.celle.entry(*c).or_default().extend(v.iter().map(|i| i + da));
            }
            a.verdi.extend(p.verdi.iter().cloned());
            a.acque.extend(p.acque.iter().cloned());
            a.fiumi.extend(p.fiumi.iter().cloned());
            a.ferrovie.extend(p.ferrovie.iter().cloned());
            a.funivie.extend(p.funivie.iter().cloned());
            a.luoghi.extend(p.luoghi.iter().cloned());
            a.interesse.extend(p.interesse.iter().cloned());
            a.quartieri.extend(p.quartieri.iter().cloned());
            a.ricerca.extend(p.ricerca.iter().cloned());
            for z in &p.zone {
                // la stessa valle può stare in due regioni: il nome si scrive e si cerca una volta sola
                if a.zone.iter().any(|x| x.nome == z.nome) {
                    a.zone.push(Arc::new(NomeZona {
                        nome: String::new(),
                        posto: z.posto,
                        verticale: z.verticale,
                        confini: z.confini.clone(),
                    }));
                } else {
                    let e = z.posto.map(f64::from);
                    a.ricerca.push(Luogo::nuovo(&z.nome, "Zona", 0, e[0], e[1], 0.09));
                    a.zone.push(z.clone());
                }
            }
            for (posto, nome) in &p.laghi {
                if !a.laghi.iter().any(|x| x.1 == *nome) {
                    let e = posto.map(f64::from);
                    a.ricerca.push(Luogo::nuovo(nome, "Lago", 3, e[0], e[1], 0.12));
                    a.laghi.push((*posto, nome.clone()));
                }
            }
            for (nome, v) in &p.vie {
                let q = vie.entry(nome.clone()).or_insert(*v);
                if v.0 > q.0 {
                    *q = *v;
                }
            }
        }
        for (nome, (_, p)) in vie {
            a.ricerca
                .push(Luogo::nuovo(&nome, "Strada", 5, f64::from(p[0]), f64::from(p[1]), 1.6));
        }
        // le strade grandi si disegnano sopra: l'ordine nelle celle è quello di disegno
        for c in a.celle.values_mut() {
            c.sort_by_key(|i| a.strade[*i as usize].classe);
        }
        a.parti = parti;
        debug!(
            "atlante: {} regioni, {} strade, {} acque, {} zone, {} nomi",
            a.parti.len(),
            a.strade.len(),
            a.acque.len(),
            a.zone.len(),
            a.ricerca.len()
        );
        a
    }

    /// Le strade che toccano il riquadro, dalla più piccola alla più grande, una volta sola.
    pub fn strade_in(&self, r: &Riquadro) -> Vec<&StradaMappa> {
        let mut v: Vec<u32> = celle_di(r)
            .filter_map(|c| self.celle.get(&c))
            .flatten()
            .copied()
            .collect();
        v.sort_unstable();
        v.dedup();
        let mut s: Vec<&StradaMappa> = v
            .into_iter()
            .map(|i| &*self.strade[i as usize])
            .filter(|s| si_toccano(&s.r, r))
            .collect();
        s.sort_by_key(|s| s.classe);
        s
    }

    /// La strada più vicina a un punto e quanto dista.
    pub fn strada_vicina(&self, x: f32, z: f32, raggio: f32) -> Option<(&StradaMappa, f32)> {
        self.strade_in(&[x - raggio, x + raggio, z - raggio, z + raggio])
            .into_iter()
            .map(|s| (s, distanza(&s.punti, x, z)))
            .filter(|s| s.1 <= raggio)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Le case di un tassello; la prima volta si leggono dal disco.
    pub fn case_di(&self, id: IdTassello) -> Arc<CaseTassello> {
        let chiudi = |m: &Mutex<HashMap<IdTassello, Arc<CaseTassello>>>| {
            m.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&id)
                .cloned()
        };
        if let Some(c) = chiudi(&self.case) {
            return c;
        }
        let (x0, z0) = id.angolo();
        let case = self
            .mag
            .tassello_di_passaggio(id)
            .map_or_else(Vec::new, |t| {
                t.dati
                    .edifici
                    .iter()
                    .filter(|e| !e.solo_urti)
                    .map(|e| {
                        let p: Vec<[f32; 2]> = e
                            .contorno
                            .iter()
                            .map(|q| {
                                [
                                    (x0 + f64::from(q[0]) / 100.0) as f32,
                                    (z0 + f64::from(q[1]) / 100.0) as f32,
                                ]
                            })
                            .collect();
                        (riquadro(&p), e.genere == 1, p)
                    })
                    .collect()
            });
        let c = Arc::new(CaseTassello { case });
        let mut tenute = self.case.lock().unwrap_or_else(PoisonError::into_inner);
        if tenute.len() > CASE_TENUTE {
            tenute.clear();
        }
        tenute.insert(id, c.clone());
        drop(tenute);
        c
    }
}

fn area(r: &Riquadro) -> f32 {
    (r[1] - r[0]) * (r[3] - r[2])
}

/// Un punto ben dentro il contorno: sulla riga di mezzo, a metà del tratto più lungo.
pub fn punto_interno(c: &[[f32; 2]], r: &Riquadro) -> Option<[f32; 2]> {
    let mut migliore: Option<([f32; 2], f32)> = None;
    for k in 1..8 {
        let z = r[2] + (r[3] - r[2]) * k as f32 / 8.0;
        let mut x: Vec<f32> = (0..c.len())
            .filter_map(|i| {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                ((a[1] > z) != (b[1] > z))
                    .then(|| a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]))
            })
            .collect();
        x.sort_by(f32::total_cmp);
        for t in x.as_chunks::<2>().0 {
            let l = t[1] - t[0];
            if migliore.is_none_or(|m| l > m.1) {
                migliore = Some(([(t[0] + t[1]) / 2.0, z], l));
            }
        }
    }
    migliore.map(|m| m.0)
}

/// Toglie da un contorno chiuso i lati che corrono lungo il bordo dell'area e quelli che disegna un'altra regione.
fn confini_veri(
    c: &[[f32; 2]],
    area: &Riquadro,
    mio: impl Fn(f32, f32) -> bool,
) -> Vec<Vec<[f32; 2]>> {
    let sul_bordo = |a: [f32; 2], b: [f32; 2]| {
        (0..4).any(|i| (a[i / 2] - area[i]).abs() < 40.0 && (b[i / 2] - area[i]).abs() < 40.0)
    };
    let mut v: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut attaccato = false;
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        if sul_bordo(a, b) || !mio((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0) {
            attaccato = false;
            continue;
        }
        match v.last_mut() {
            Some(l) if attaccato => l.push(b),
            _ => v.push(vec![a, b]),
        }
        attaccato = true;
    }
    v
}

/// Distanza di un punto da una linea spezzata.
pub fn distanza(p: &[[f32; 2]], x: f32, z: f32) -> f32 {
    p.windows(2)
        .map(|s| {
            let (dx, dz) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
            let l = dx * dx + dz * dz;
            let t = if l > 0.0 {
                ((x - s[0][0]) * dx + (z - s[0][1]) * dz) / l
            } else {
                0.0
            };
            let t = t.clamp(0.0, 1.0);
            (s[0][0] + dx * t - x).hypot(s[0][1] + dz * t - z)
        })
        .fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn distanza_dalla_linea() {
        let p = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(distanza(&p, 5.0, 3.0), 3.0);
        assert_eq!(distanza(&p, 13.0, 14.0), 5.0);
        assert_eq!(distanza(&p[..1], 0.0, 0.0), f32::MAX);
    }

    #[test]
    fn il_nome_del_lago_sta_nel_lago() {
        // una U: il centro del riquadro è fuori
        let u = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 40.0],
            [30.0, 40.0],
            [30.0, 0.0],
            [40.0, 0.0],
            [40.0, 50.0],
            [0.0, 50.0],
        ];
        let p = punto_interno(&u, &riquadro(&u)).unwrap();
        assert!(p[1] > 40.0 || p[0] < 10.0 || p[0] > 30.0, "{p:?}");
    }

    #[test]
    fn il_taglio_dei_dati_non_e_un_confine() {
        // il lato a x = 100 è solo il bordo dell'area
        let c = [
            [0.0, 0.0],
            [50.0, 20.0],
            [100.0, 0.0],
            [100.0, 90.0],
            [0.0, 90.0],
        ];
        let v = confini_veri(&c, &[-500.0, 100.0, -500.0, 500.0], |_, _| true);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], [[0.0, 0.0], [50.0, 20.0], [100.0, 0.0]]);
        assert_eq!(v[1], [[100.0, 90.0], [0.0, 90.0], [0.0, 0.0]]);
        assert!(confini_veri(&c, &[-500.0, 100.0, -500.0, 500.0], |_, _| false).is_empty());
    }

    #[test]
    fn celle_a_cavallo_dello_zero() {
        let v: Vec<_> = celle_di(&[-10.0, 1010.0, -5.0, 5.0]).collect();
        assert_eq!(v, [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0)]);
    }
}
