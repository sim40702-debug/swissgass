//! Pezzi di mondo: per ogni tassello e per ogni genere di cosa (terreno, strade, case…) si decide il livello di
//! dettaglio dalla distanza, si costruisce in secondo piano e si scambia con quello vecchio quando è pronto.

use crate::magazzino::{Magazzino, distanza, su_maglia};
use crate::spazio::{PosizioneOcchio, Radice, SeguiOcchio, posto};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoAutoAabb;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use glam::DVec2;
use sg_dati::coord::{IdTassello, LATO_TASSELLO};
use sg_dati::formato::MASCHERA_LATO;
use sg_forme::acque::{Acqua, RUSCELLO, ruscello};
use sg_forme::forma::Forma;
use sg_forme::strade::{self, Attorno};
use sg_forme::terreno::{Maglia, maglia};
use sg_grafica::materiali::Materiali;
use std::collections::HashMap;

/// Che cosa si costruisce per un tassello.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Genere {
    Terreno,
    /// Terreno lontano a riquadri di 2 km (4 x 4 tasselli): l'id è quello del riquadro, in unità di 2 km.
    TerrenoLontano,
    Strade,
    /// Le strade principali viste da lontano: un nastro senza righe né marciapiedi.
    StradeLontane,
    /// I corsi d'acqua più stretti del passo delle quote, posati sul terreno fine.
    Ruscelli,
}

/// Fin dove arriva ogni livello del terreno (m) e con quale passo.
pub const LIVELLI_TERRENO: [(f64, usize); 3] = [(600.0, 125), (1800.0, 50), (5000.0, 25)];
const RIQUADRO: i32 = 4;
/// Fin dove si fanno i ruscelli (m): lo shader li dissolve tra 180 e 260.
pub const RUSCELLI: f64 = 280.0;

/// Quanto lontano si vede il dettaglio: lo decide la qualità.
#[derive(Resource, Clone, Debug)]
pub struct Raggi {
    pub strade: f64,
    /// Fin dove si vedono le strade principali (0 = come le altre).
    pub strade_lontane: f64,
    /// Lavori contemporanei in secondo piano.
    pub lavori: usize,
    /// Pezzi finiti da mettere nel mondo a ogni fotogramma.
    pub per_fotogramma: usize,
}

impl Default for Raggi {
    fn default() -> Self {
        Self {
            strade: 1100.0,
            strade_lontane: 6000.0,
            lavori: 3,
            per_fotogramma: 4,
        }
    }
}

/// Quale materiale usa una geometria costruita.
#[derive(Clone, Copy, Debug)]
pub enum Tinta {
    Terreno,
    Strada,
    Superficie,
    Acqua,
}

/// Una geometria pronta da mettere nel mondo, relativa a un angolo dato.
pub struct Pezzo {
    pub forma: Mesh,
    pub tinta: Tinta,
    pub tag: u32,
    pub ombra: bool,
}

/// Risultato di un lavoro.
pub struct Fatto {
    pub pezzi: Vec<Pezzo>,
    pub angolo: DVec3,
    /// Piani dei marciapiedi, per la fisica.
    pub marciapiedi: Vec<[DVec3; 3]>,
    pub lampioni: Vec<sg_forme::lampioni::Lampione>,
}

struct Posto {
    livello: u8,
    entita: Vec<Entity>,
    lavoro: Option<(u8, Task<Fatto>)>,
}

/// I marciapiedi costruiti (o tolti) da passare alla fisica.
#[derive(Message)]
pub struct MarciapiediPronti {
    pub id: IdTassello,
    pub piani: Vec<[DVec3; 3]>,
}

#[derive(Resource, Default)]
pub struct Mondo {
    posti: HashMap<(Genere, IdTassello), Posto>,
    /// Lavori in corso e pezzi ancora da mettere in cantiere all'ultimo controllo.
    pub in_corso: usize,
    pub mancanti: usize,
    /// Le montagne oltre le regioni caricate sono al loro posto.
    pub orizzonte: bool,
    ultimo: Option<DVec3>,
}

impl Mondo {
    /// Tutto ciò che serve attorno al punto attuale è pronto.
    pub fn pronto(&self) -> bool {
        self.ultimo.is_some() && self.in_corso == 0 && self.mancanti == 0 && self.orizzonte
    }

    /// Il terreno a maglia larga di questo rettangolo c'è tutto: l'orizzonte lì può scendere.
    pub fn largo_pronto(&self, area: &[f64; 4]) -> bool {
        riquadri(area).all(|q| {
            self.posti
                .get(&(Genere::TerrenoLontano, q))
                .is_some_and(|p| !p.entita.is_empty())
        })
    }
}

/// Da [`Forma`] a geometria per la scheda video, con normali e colori compatti.
pub fn a_mesh(f: Forma) -> Mesh {
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, f.posizioni)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, f.normali)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, f.uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, f.uv1)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, f.colori)
    .with_inserted_indices(Indices::U32(f.indici));
    // se una compressione non riesce la geometria resta com'è: si vede uguale, occupa solo di più
    let _ = m.compress_normals();
    m
}

fn maglia_a_mesh(f: Maglia) -> Mesh {
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, f.posizioni)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, f.normali)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, f.uv)
    .with_inserted_indices(Indices::U32(f.indici));
    let _ = m.compress_normals();
    m
}

fn costruisci_terreno(mag: &Magazzino, id: IdTassello, livello: u8) -> Fatto {
    let (ax, az) = id.angolo();
    let (fine, celle) = LIVELLI_TERRENO[livello as usize];
    let maglie = mag.larga();
    let larga = |x: f64, z: f64| maglie.quota(ax + x, az + z);
    let m = if livello >= 2 {
        // bastano le quote larghe: il tassello non si apre nemmeno
        maglia(
            LATO_TASSELLO,
            celle,
            &larga,
            Some((40.0, &larga)),
            &|_, _| false,
        )
    } else {
        let vic = mag.vicinato(id);
        let reg = mag.regione_di(id);
        let ponti = reg.as_ref().map_or(Vec::new(), |r| r.rete.ponti(id));
        let fine_q = |x: f64, z: f64| {
            let (x, z) = (ax + x, az + z);
            let y = vic.quota(x, z);
            reg.as_ref()
                .map_or(y, |r| y.min(r.rete.sotto_ponte(&ponti, x, z, y))) as f32
        };
        let mut fori = vec![false; MASCHERA_LATO * MASCHERA_LATO];
        if let Some(t) = vic.centro() {
            for f in &t.dati.fori {
                if let Some(q) = fori.get_mut(*f as usize) {
                    *q = true;
                }
            }
        }
        let foro = |x: f64, z: f64| {
            livello == 0 && fori[(z / 4.0) as usize * MASCHERA_LATO + (x / 4.0) as usize]
        };
        if livello == 0 {
            maglia(LATO_TASSELLO, celle, &fine_q, Some((10.0, &fine_q)), &foro)
        } else {
            maglia(LATO_TASSELLO, celle, &fine_q, Some((20.0, &larga)), &foro)
        }
    };
    Fatto {
        pezzi: vec![Pezzo {
            forma: maglia_a_mesh(m),
            tinta: Tinta::Terreno,
            tag: fine as u32,
            ombra: false,
        }],
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    }
}

fn costruisci_lontano(mag: &Magazzino, q: IdTassello) -> Fatto {
    let lato = LATO_TASSELLO * RIQUADRO as f64;
    let (ax, az) = (q.ix as f64 * lato, q.iz as f64 * lato);
    let maglie = mag.larga();
    let larga = |x: f64, z: f64| maglie.quota(ax + x, az + z);
    let m = maglia(lato, 50, &larga, None, &|_, _| false);
    Fatto {
        pezzi: vec![Pezzo {
            forma: maglia_a_mesh(m),
            tinta: Tinta::Terreno,
            tag: 0,
            ombra: false,
        }],
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    }
}

fn costruisci_strade(mag: &Magazzino, id: IdTassello) -> Fatto {
    let (ax, az) = id.angolo();
    let mut fatto = Fatto {
        pezzi: Vec::new(),
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    };
    let Some(reg) = mag.regione_di(id) else {
        return fatto;
    };
    let vic = mag.vicinato(id);
    let att = Attorno {
        terreno: &|x, z| vic.quota(x, z),
        edificio: &|x, z, y| vic.dentro_edificio(x, z, y),
        urbano: &|x, z| reg.regione.urbano.qui(x, z).0,
    };
    let s = strade::costruisci(&reg.rete, id, &att);
    if !s.strada.vuota() {
        fatto.pezzi.push(Pezzo {
            forma: a_mesh(s.strada),
            tinta: Tinta::Strada,
            tag: 0,
            ombra: false,
        });
    }
    let mut superfici = s.superfici;
    superfici.unisci(&sg_forme::piazze::piazze(&reg.rete, id, &|x, z| {
        vic.quota(x, z)
    }));
    superfici.unisci(&sg_forme::piazze::pedonali(&reg.rete, id, &|x, z| {
        vic.quota(x, z)
    }));
    let lampioni = sg_forme::lampioni::posti(&reg.rete, id, &att);
    sg_forme::lampioni::forma(&lampioni, id, &mut superfici);
    if !superfici.vuota() {
        fatto.pezzi.push(Pezzo {
            forma: a_mesh(superfici),
            tinta: Tinta::Superficie,
            tag: 0,
            ombra: true,
        });
    }
    fatto.marciapiedi = s.marciapiedi;
    fatto.lampioni = lampioni;
    fatto
}

/// Solo le strade che da lontano si vedono davvero: autostrade, semiautostrade, principali e secondarie, all'aperto.
fn costruisci_strade_lontane(mag: &Magazzino, id: IdTassello) -> Fatto {
    use sg_dati::formato::TipoStrada as T;
    let (ax, az) = id.angolo();
    let mut fatto = Fatto {
        pezzi: Vec::new(),
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    };
    let Some(reg) = mag.regione_di(id) else {
        return fatto;
    };
    let maglie = mag.larga();
    let mut f = Forma::default();
    let tratti = reg
        .rete
        .per_tassello
        .get(&id)
        .map_or(&[][..], Vec::as_slice);
    for &(s, i) in tratti {
        let strada = &reg.regione.strade[s as usize];
        let grande = matches!(
            strada.tipo,
            T::Autostrada | T::Semiautostrada | T::Principale | T::Secondaria
        );
        if !grande || strada.galleria || strada.riempimento {
            continue;
        }
        let (a, b) = reg.rete.segmento(s, i);
        // il terreno lontano è a maglia larga: il nastro gli sta sopra, mai dentro
        let sopra = |p: DVec3| {
            let t = f64::from(maglie.quota(p.x, p.z));
            DVec3::new(p.x - ax, p.y.max(t) + 1.2, p.z - az).as_vec3()
        };
        nastro(
            &mut f,
            sopra(a),
            sopra(b),
            (strada.larghezza * 0.5).max(3.5),
        );
    }
    if !f.vuota() {
        fatto.pezzi.push(Pezzo {
            forma: a_mesh(f),
            tinta: Tinta::Strada,
            tag: 0,
            ombra: false,
        });
    }
    fatto
}

/// Un pezzo di nastro largo due volte `mezza`, con gli attributi che si aspetta il materiale delle strade.
fn nastro(f: &mut Forma, a: Vec3, b: Vec3, mezza: f32) {
    let v = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
    let l = v.length();
    if l < 0.05 {
        return;
    }
    // verso destra: così il davanti dei triangoli guarda in su
    let lato = Vec3::new(-v.z, 0.0, v.x) / l * mezza;
    let base = f.posizioni.len() as u32;
    // un poco più lungo: tra un pezzo e l'altro non resta la fessura
    let oltre = (b - a) / l * (mezza * 0.35);
    for (p, s, lungo) in [
        (a - oltre, -1.0, 0.0),
        (a - oltre, 1.0, 0.0),
        (b + oltre, -1.0, l),
        (b + oltre, 1.0, l),
    ] {
        f.posizioni.push((p + lato * s).to_array());
        f.normali.push([0.0, 1.0, 0.0]);
        f.uv.push([s * mezza, lungo]);
        // come i raccordi: asfalto pieno, senza righe né bordo che si sbriciola
        f.uv1.push([50.0, 0.0]);
        f.colori.push([0.0, 0.0, 0.0, 1.0]);
    }
    f.indici.extend([0, 1, 2, 1, 3, 2].map(|k| base + k));
}

/// L'acqua dei ruscelli di un tassello, rispetto al suo angolo.
pub fn ruscelli_di(mag: &Magazzino, id: IdTassello) -> Acqua {
    let mut a = Acqua::default();
    let Some(reg) = mag.regione_di(id) else {
        return a;
    };
    let da = DVec2::from(id.angolo());
    let r = &reg.regione;
    let entro = |p: DVec2, q: DVec2, m: f64| {
        p.max(q).cmpge(da - m).all() && p.min(q).cmple(da + LATO_TASSELLO + m).all()
    };
    let vicini: Vec<_> = r
        .fiumi
        .iter()
        .filter(|f| f.larghezza < RUSCELLO)
        .filter(|f| {
            f.punti
                .windows(2)
                .any(|w| entro(DVec2::from(w[0]), DVec2::from(w[1]), 3.0))
        })
        .collect();
    if vicini.is_empty() {
        return a;
    }
    // vie pedonali e binari: il ruscello ci passa sotto in un tubo
    let piano = |p: &[f64; 3]| DVec2::new(p[0], p[2]);
    let mut nastri: Vec<(DVec3, DVec3, f64)> = Vec::new();
    let vie = r
        .pedonali
        .iter()
        .map(|s| (&s.punti, f64::from(s.larghezza) / 2.0 + 0.3));
    let binari = r
        .ferrovie
        .iter()
        .filter(|f| !f.galleria)
        .map(|f| (&f.punti, 2.6));
    for (punti, mezza) in vie.chain(binari) {
        for w in punti
            .windows(2)
            .filter(|w| entro(piano(&w[0]), piano(&w[1]), mezza))
        {
            nastri.push((DVec3::from(w[0]), DVec3::from(w[1]), mezza));
        }
    }
    let laghi: Vec<_> = r
        .specchi
        .iter()
        .filter(|s| {
            let (mn, mx) = s
                .contorno
                .iter()
                .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| {
                    (a.min(DVec2::from(*p)), b.max(DVec2::from(*p)))
                });
            entro(mn, mx, 0.0)
        })
        .map(|s| {
            let c: Vec<glam::Vec2> = s
                .contorno
                .iter()
                .map(|p| (DVec2::from(*p) - da).as_vec2())
                .collect();
            (c, s.quota)
        })
        .collect();
    let vic = mag.vicinato(id);
    let vietato = |p: DVec2, y: f64| {
        reg.rete.sotto_strada(p.x, p.y, y)
            || reg.rete.in_piazza(p.x, p.y)
            || vic.dentro_edificio(p.x, p.y, y + 0.5)
            || nastri.iter().any(|(a, b, mezza)| {
                let (t, d) = sg_forme::rete::sul_segmento(p, *a, *b);
                d < *mezza && (a.y + (b.y - a.y) * t - y).abs() < 1.5
            })
            || laghi.iter().any(|(c, q)| {
                q.is_none_or(|q| y < q + 0.05) && sg_forme::forma::dentro(c, (p - da).as_vec2())
            })
    };
    let terreno = |x: f64, z: f64| vic.quota(x, z);
    let larga = mag.larga();
    for f in vicini {
        // i capi possono stare lontano dai tasselli caricati: per il verso bastano le quote larghe
        let capo = |p: Option<&[f64; 2]>| p.map_or(0.0, |p| larga.quota(p[0], p[1]));
        let verso = if capo(f.punti.first()) >= capo(f.punti.last()) {
            1.0
        } else {
            -1.0
        };
        ruscello(&mut a, f, verso, da, LATO_TASSELLO, &terreno, &vietato);
    }
    a
}

fn costruisci_ruscelli(mag: &Magazzino, id: IdTassello) -> Fatto {
    let (ax, az) = id.angolo();
    let a = ruscelli_di(mag, id);
    let mut pezzi = Vec::new();
    if !a.indici.is_empty() {
        pezzi.push(Pezzo {
            forma: crate::acque::a_mesh(a),
            tinta: Tinta::Acqua,
            tag: 0,
            ombra: false,
        });
    }
    Fatto {
        pezzi,
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    }
}

/// I soli piani dei marciapiedi di un tassello, per le prove senza disegno.
pub fn marciapiedi_di(mag: &Magazzino, id: IdTassello) -> Vec<[DVec3; 3]> {
    costruisci_strade(mag, id).marciapiedi
}

fn costruisci(mag: &Magazzino, genere: Genere, id: IdTassello, livello: u8) -> Fatto {
    match genere {
        Genere::Terreno => costruisci_terreno(mag, id, livello),
        Genere::TerrenoLontano => costruisci_lontano(mag, id),
        Genere::Strade => costruisci_strade(mag, id),
        Genere::StradeLontane => costruisci_strade_lontane(mag, id),
        Genere::Ruscelli => costruisci_ruscelli(mag, id),
    }
}

/// Livello voluto per la distanza `d`, tenendo conto di quello che c'è già (per non cambiare avanti e indietro).
fn livello_terreno(d: f64, attuale: Option<u8>) -> Option<u8> {
    for (l, (fine, _)) in LIVELLI_TERRENO.iter().enumerate() {
        // si prepara prima che serva: lì il livello fine ha ancora la forma di quello grossolano
        let margine = if attuale == Some(l as u8) {
            260.0
        } else {
            160.0
        };
        if d < fine + margine {
            return Some(l as u8);
        }
    }
    None
}

/// Riquadri da 2 km che toccano un rettangolo.
fn riquadri(area: &[f64; 4]) -> impl Iterator<Item = IdTassello> + use<> {
    let l = LATO_TASSELLO * RIQUADRO as f64;
    let (x0, x1) = ((area[0] / l).floor() as i32, (area[1] / l).ceil() as i32);
    let (z0, z1) = ((area[2] / l).floor() as i32, (area[3] / l).ceil() as i32);
    (z0..z1).flat_map(move |iz| (x0..x1).map(move |ix| IdTassello::new(ix, iz)))
}

struct Voglia {
    genere: Genere,
    id: IdTassello,
    livello: u8,
    /// Più piccolo = prima.
    urgenza: f64,
}

/// Che cosa serve attorno al punto. `coperte`: aree che l'orizzonte lascia
/// ancora libere, dove il terreno largo deve restare.
fn elenca(
    mag: &Magazzino,
    mondo: &Mondo,
    raggi: &Raggi,
    coperte: &[[f64; 4]],
    o: DVec3,
) -> Vec<Voglia> {
    let mut v = Vec::new();
    let massimo = LIVELLI_TERRENO[2].0 + 260.0;
    let largo = massimo.max(raggi.strade_lontane);
    let centro = IdTassello::che_contiene(o.x, o.z);
    let n = (largo / LATO_TASSELLO).ceil() as i32;
    for dz in -n..=n {
        for dx in -n..=n {
            let id = IdTassello::new(centro.ix + dx, centro.iz + dz);
            if !mag.esiste(id) {
                // oltre il bordo di un pacchetto ridotto c'è solo il terreno largo: senza questo pezzo il riquadro da 2 km
                // che lo contiene si nasconderebbe lasciando un buco
                let d = distanza(id, o.x, o.z);
                if d < massimo && mag.solo_largo(id) {
                    v.push(Voglia {
                        genere: Genere::Terreno,
                        id,
                        livello: 2,
                        urgenza: d,
                    });
                }
                continue;
            }
            // senza la sua regione le quote larghe e le strade non ci sono ancora
            if !mag.viva(id) {
                continue;
            }
            let d = distanza(id, o.x, o.z);
            let attuale = |g| mondo.posti.get(&(g, id)).map(|p| p.livello);
            if let Some(l) = livello_terreno(d, attuale(Genere::Terreno)) {
                v.push(Voglia {
                    genere: Genere::Terreno,
                    id,
                    livello: l,
                    urgenza: d,
                });
            }
            let m = if attuale(Genere::Strade).is_some() {
                150.0
            } else {
                0.0
            };
            if d >= raggi.strade + m && d < raggi.strade_lontane {
                v.push(Voglia {
                    genere: Genere::StradeLontane,
                    id,
                    livello: 0,
                    urgenza: 1500.0 + d,
                });
            }
            // un poco di margine per non farli e disfarli camminando avanti e indietro
            let m2 = if attuale(Genere::Ruscelli).is_some() {
                60.0
            } else {
                0.0
            };
            if d < RUSCELLI + m2 {
                v.push(Voglia {
                    genere: Genere::Ruscelli,
                    id,
                    livello: 0,
                    urgenza: 300.0 + d,
                });
            }
            if d < raggi.strade + m {
                v.push(Voglia {
                    genere: Genere::Strade,
                    id,
                    livello: 0,
                    urgenza: d * 0.8,
                });
            }
        }
    }
    // riquadri da 2 km: tutto il resto delle regioni caricate, una volta sola dove si sovrappongono
    let l = LATO_TASSELLO * RIQUADRO as f64;
    let vive = mag.regioni();
    let mut visti = std::collections::HashSet::new();
    let aree = vive.iter().map(|r| (r.regione.area, true));
    for (area, nuovi) in aree.chain(coperte.iter().map(|a| (*a, false))) {
        for id in riquadri(&area) {
            // dove la regione non c'è più i riquadri restano, ma non se ne fanno altri
            if !visti.insert(id)
                || (!nuovi && !mondo.posti.contains_key(&(Genere::TerrenoLontano, id)))
            {
                continue;
            }
            let d = |v: f64, m: f64| (m - v).max(v - m - l).max(0.0);
            let dist = d(o.x, id.ix as f64 * l).max(d(o.z, id.iz as f64 * l));
            v.push(Voglia {
                genere: Genere::TerrenoLontano,
                id,
                livello: 0,
                urgenza: 900.0 + dist * 0.2,
            });
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn aggiorna(
    mut commands: Commands,
    mag: Option<Res<Magazzino>>,
    mut mondo: ResMut<Mondo>,
    raggi: Res<Raggi>,
    occhio: Res<PosizioneOcchio>,
    radice: Res<Radice>,
    mat: Option<Res<Materiali>>,
    mut forme: ResMut<Assets<Mesh>>,
    mut pronti: MessageWriter<MarciapiediPronti>,
    mut visibili: Query<&mut Visibility>,
    (mut lampioni, orizzonte): (
        ResMut<crate::luci::Lampioni>,
        Res<crate::orizzonte::Orizzonti>,
    ),
) {
    let _orologio = crate::Orologio::di("pezzi");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let mondo = &mut *mondo;
    // 1. lavori finiti: si scambia il vecchio con il nuovo
    let mut finiti = Vec::new();
    let mut in_corso = 0;
    for (k, p) in &mut mondo.posti {
        if let Some((l, t)) = &mut p.lavoro {
            if finiti.len() < raggi.per_fotogramma
                && let Some(f) = block_on(poll_once(t))
            {
                finiti.push((*k, *l, f));
            } else {
                in_corso += 1;
            }
        }
    }
    for ((genere, id), livello, fatto) in finiti {
        let (cella, scarto) = posto(fatto.angolo);
        let nuove: Vec<Entity> = fatto
            .pezzi
            .into_iter()
            .map(|p| {
                let mut e = commands.spawn((
                    Mesh3d(forme.add(p.forma)),
                    Transform::from_translation(scarto),
                    cella,
                    ChildOf(radice.0),
                    MeshTag::new(p.tag),
                ));
                match p.tinta {
                    Tinta::Terreno => e.insert(MeshMaterial3d(mat.terreno.clone())),
                    Tinta::Strada => e.insert(MeshMaterial3d(mat.strada.clone())),
                    Tinta::Superficie => e.insert(MeshMaterial3d(mat.superficie.clone())),
                    Tinta::Acqua => e.insert(MeshMaterial3d(mat.acqua.clone())),
                };
                if !p.ombra {
                    e.insert(NotShadowCaster);
                }
                if genere == Genere::TerrenoLontano {
                    // si accende al punto 4, se sotto non c'è già il terreno fine
                    e.insert(Visibility::Hidden);
                }
                e.id()
            })
            .collect();
        if genere == Genere::Strade {
            pronti.write(MarciapiediPronti {
                id,
                piani: fatto.marciapiedi,
            });
            lampioni.per_tassello.insert(id, fatto.lampioni);
            lampioni.versione += 1;
        }
        if let Some(p) = mondo.posti.get_mut(&(genere, id)) {
            for e in std::mem::replace(&mut p.entita, nuove) {
                commands.entity(e).despawn();
            }
            p.livello = livello;
            p.lavoro = None;
        }
    }
    // 2. che cosa serve adesso
    let voglie = elenca(&mag, mondo, &raggi, &orizzonte.libere(), occhio.0);
    let mut servono: HashMap<(Genere, IdTassello), u8> = HashMap::with_capacity(voglie.len());
    let mut da_fare: Vec<&Voglia> = Vec::new();
    for v in &voglie {
        servono.insert((v.genere, v.id), v.livello);
        match mondo.posti.get(&(v.genere, v.id)) {
            Some(p) if p.lavoro.is_some() => {}
            Some(p) if p.livello == v.livello && !p.entita.is_empty() => {}
            Some(p)
                if p.livello == v.livello
                    && matches!(
                        v.genere,
                        Genere::Strade | Genere::StradeLontane | Genere::Ruscelli
                    ) => {}
            _ => da_fare.push(v),
        }
    }
    da_fare.sort_by(|a, b| a.urgenza.total_cmp(&b.urgenza));
    mondo.mancanti = da_fare.len();
    let regioni = mag.in_arrivo();
    for v in da_fare {
        if in_corso >= raggi.lavori {
            break;
        }
        in_corso += 1;
        mondo.mancanti -= 1;
        let (m, g, id, l) = (mag.clone(), v.genere, v.id, v.livello);
        let lavoro = AsyncComputeTaskPool::get().spawn(async move { costruisci(&m, g, id, l) });
        let p = mondo.posti.entry((v.genere, v.id)).or_insert(Posto {
            livello: 255,
            entita: Vec::new(),
            lavoro: None,
        });
        p.lavoro = Some((v.livello, lavoro));
    }
    mondo.in_corso = in_corso;
    mondo.mancanti += regioni;
    // 3. via ciò che non serve più
    let via: Vec<_> = mondo
        .posti
        .keys()
        .filter(|k| !servono.contains_key(*k))
        .copied()
        .collect();
    for k in via {
        if let Some(p) = mondo.posti.remove(&k) {
            for e in p.entita {
                commands.entity(e).despawn();
            }
            if k.0 == Genere::Strade {
                pronti.write(MarciapiediPronti {
                    id: k.1,
                    piani: Vec::new(),
                });
                lampioni.per_tassello.remove(&k.1);
                lampioni.versione += 1;
            }
        }
    }
    // 4. un riquadro lontano si nasconde quando i suoi sedici tasselli ci sono tutti
    for ((g, q), p) in &mondo.posti {
        if *g != Genere::TerrenoLontano {
            continue;
        }
        let l = LATO_TASSELLO * RIQUADRO as f64;
        let d = |v: f64, m: f64| (m - v).max(v - m - l);
        // lontano non c'è terreno fine: inutile contare i tasselli
        let vicino = d(occhio.0.x, q.ix as f64 * l).max(d(occhio.0.z, q.iz as f64 * l))
            < LIVELLI_TERRENO[2].0 + 300.0;
        let coperto = vicino
            && (0..RIQUADRO * RIQUADRO).all(|k| {
                let id = IdTassello::new(
                    q.ix * RIQUADRO + k % RIQUADRO,
                    q.iz * RIQUADRO + k / RIQUADRO,
                );
                mondo
                    .posti
                    .get(&(Genere::Terreno, id))
                    .is_some_and(|t| !t.entita.is_empty())
                    || !(mag.esiste(id) || mag.solo_largo(id))
            });
        for e in &p.entita {
            if let Ok(mut v) = visibili.get_mut(*e) {
                let voluta = if coperto {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                v.set_if_neq(voluta);
            }
        }
    }
    mag.sfoltisci(occhio.0.x, occhio.0.z, 2600.0);
    mondo.ultimo = Some(occhio.0);
}

/// Quota di una maglia larga, riesportata per chi disegna l'orizzonte.
pub fn quota_su(o: &sg_dati::formato::Orizzonte, x: f64, z: f64) -> f32 {
    su_maglia(o, x, z)
}

pub struct PezziPlugin;

impl Plugin for PezziPlugin {
    fn build(&self, app: &mut App) {
        let _ = std::any::type_name::<NoAutoAabb>();
        app.init_resource::<Mondo>()
            .init_resource::<Raggi>()
            .add_message::<MarciapiediPronti>()
            .add_systems(
                Update,
                aggiorna
                    .after(crate::regioni::SeguiRegioni)
                    .before(SeguiOcchio),
            );
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::path::Path;

    #[test]
    fn il_nastro_guarda_in_su() {
        let mut f = Forma::default();
        for b in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::new(-1.0, 0.4, 2.0)] {
            nastro(&mut f, Vec3::ZERO, b * 30.0, 4.0);
        }
        for t in f.indici.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| Vec3::from(f.posizioni[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
        nastro(&mut f, Vec3::ZERO, Vec3::ZERO, 4.0);
        assert_eq!(f.posizioni.len(), 16, "un pezzo lungo zero non si disegna");
    }

    /// Con i dati veri, se ci sono: attorno a Locarno le strade lontane sono poche e leggere.
    #[test]
    fn strade_lontane_leggere() {
        let dati = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dati");
        let (mag, _) = Magazzino::apri(&dati);
        if mag.vuoto() {
            return;
        }
        mag.prepara(804.0, -18.0);
        let c = IdTassello::che_contiene(804.0, -18.0);
        let (mut pezzi, mut vertici) = (0, 0);
        for iz in -12..=12 {
            for ix in -12..=12 {
                let id = IdTassello::new(c.ix + ix, c.iz + iz);
                if !mag.viva(id) {
                    continue;
                }
                for p in costruisci_strade_lontane(&mag, id).pezzi {
                    pezzi += 1;
                    vertici += p.forma.count_vertices();
                }
            }
        }
        println!("strade lontane: {pezzi} pezzi, {vertici} vertici");
        assert!((20..300).contains(&pezzi), "{pezzi}");
        assert!(vertici < 150_000, "{vertici}");
    }
}
