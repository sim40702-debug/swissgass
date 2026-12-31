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
use sg_forme::terreno::{Maglia, Prossimo, maglia, su_griglia};
use sg_grafica::materiali::Materiali;
use sg_grafica::regole::Regole;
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

/// Fin dove arriva ogni livello del terreno (m), con [`Regole::terreno`] = 1. I triangoli sono il costo maggiore su una
/// grafica integrata: la maglia da 4 m sta solo dove la differenza si vede.
/// 0 = passo 4 m, 1 = 10 m, 2 = 20 m (un tassello); poi i riquadri da 2 km: 3 = 40 m, 4 = 100 m, oltre 200 m.
const FINE_TERRENO: [f64; 5] = [180.0, 1200.0, 2500.0, 6500.0, 14000.0];
/// Celle per lato dei riquadri da 2 km.
const CELLE_LONTANE: [usize; 3] = [50, 20, 10];
/// Il tassello vicino è diviso in 5 x 5 blocchi da 100 m: quelli fuori dalla vista non si disegnano.
const BLOCCHI: usize = 5;
const LATO_BLOCCO: f64 = LATO_TASSELLO / BLOCCHI as f64;
/// Fin dove strade e marciapiedi hanno cordoli, fianchi e lampioni interi.
const FINE_STRADE: f64 = 150.0;

/// Fin dove arriva il livello `l` del terreno con questa scala. Sotto le strade il passo non supera mai i 10 m.
fn fine_terreno(l: usize, scala: f64) -> f64 {
    FINE_TERRENO[l] * if l == 1 { scala.max(1.0) } else { scala }
}

/// Un blocco che si vede solo tra due distanze: al suo posto, più vicino o più lontano, ce n'è un altro.
#[derive(Component, Clone, Copy, Debug)]
pub struct ADistanza {
    pub(crate) centro: DVec2,
    pub(crate) mezzo: f64,
    pub(crate) da: f64,
    pub(crate) a: f64,
}

impl ADistanza {
    pub(crate) fn si_vede(&self, x: f64, z: f64) -> bool {
        let v = (DVec2::new(x, z) - self.centro).abs() - self.mezzo;
        let d = v.max_element().max(0.0);
        d >= self.da && d < self.a
    }
}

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
    pub distanza: Option<ADistanza>,
}

/// Risultato di un lavoro.
pub struct Fatto {
    pub pezzi: Vec<Pezzo>,
    pub angolo: DVec3,
    /// Piani dei marciapiedi, per la fisica.
    pub marciapiedi: Vec<[DVec3; 3]>,
    pub lampioni: Vec<sg_forme::lampioni::Lampione>,
}

/// Livello di un pezzo fatto con altre distanze: non è quello che serve, qualunque sia.
const RIFARE: u8 = 254;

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
    /// [`Regole::terreno`] con cui sono fatti i pezzi.
    scala: f64,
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
pub fn a_mesh(mut f: Forma) -> Mesh {
    f.salda();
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

/// La maglia da 10 m di un tassello, con qualche nodo oltre il bordo: è la forma in cui si trasforma quella da 4 m.
/// Dove passa una strada i nodi scendono quanto basta perché tra l'uno e l'altro il terreno non spunti dall'asfalto.
struct Media {
    quote: Vec<f32>,
}

impl Media {
    const PASSO: f64 = 10.0;
    const FUORI: i64 = 3;
    const LATO: i64 = 50 + 2 * Self::FUORI + 1;

    fn nuova(fine: &dyn Fn(f64, f64) -> f32, su_strada: &dyn Fn(f64, f64) -> bool) -> Self {
        let nodo = |k: i64| (k - Self::FUORI) as f64 * Self::PASSO;
        let i = |c: i64, r: i64| (r * Self::LATO + c) as usize;
        let mut m = Self {
            quote: (0..Self::LATO)
                .flat_map(|r| (0..Self::LATO).map(move |c| (c, r)))
                .map(|(c, r)| fine(nodo(c), nodo(r)))
                .collect(),
        };
        let mut giu = vec![0.0f32; m.quote.len()];
        for r in 0..Self::LATO - 1 {
            for c in 0..Self::LATO - 1 {
                let (x, z) = (nodo(c), nodo(r));
                let mut troppo = 0.0f32;
                for k in 0..16 {
                    let (a, b) = (
                        x + 1.25 + 2.5 * f64::from(k % 4),
                        z + 1.25 + 2.5 * f64::from(k / 4),
                    );
                    if su_strada(a, b) {
                        troppo = troppo.max(m.quota(a, b) - fine(a, b));
                    }
                }
                if troppo > 0.0 {
                    for q in [i(c, r), i(c + 1, r), i(c, r + 1), i(c + 1, r + 1)] {
                        giu[q] = giu[q].max(troppo);
                    }
                }
            }
        }
        for (q, g) in m.quote.iter_mut().zip(giu) {
            *q -= g;
        }
        m
    }

    fn quota(&self, x: f64, z: f64) -> f32 {
        let nodo = |x: f64, z: f64| {
            let k =
                |v: f64| ((v / Self::PASSO).round() as i64 + Self::FUORI).clamp(0, Self::LATO - 1);
            self.quote[(k(z) * Self::LATO + k(x)) as usize]
        };
        su_griglia(&nodo, Self::PASSO, x, z)
    }
}

fn costruisci_terreno(mag: &Magazzino, id: IdTassello, livello: u8, scala: f64) -> Fatto {
    let (ax, az) = id.angolo();
    let maglie = mag.larga();
    let larga = |x: f64, z: f64| maglie.quota(ax + x, az + z);
    let pezzo = |m: Maglia, l: usize, distanza| Pezzo {
        forma: maglia_a_mesh(m),
        tinta: Tinta::Terreno,
        tag: fine_terreno(l, scala) as u32,
        ombra: false,
        distanza,
    };
    let mut pezzi = Vec::new();
    if livello >= 2 {
        // bastano le quote larghe: il tassello non si apre nemmeno. La griglia da 40 m parte dagli angoli dei riquadri da 2 km
        let fase = [ax.rem_euclid(40.0), az.rem_euclid(40.0)];
        let prossimo = Prossimo {
            passo: 40.0,
            fase,
            quota: &larga,
        };
        let m = maglia(LATO_TASSELLO, 25, &larga, Some(prossimo), &|_, _| false);
        pezzi.push(pezzo(m, 2, None));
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
        let su_strada = |x: f64, z: f64| {
            reg.as_ref().is_some_and(|r| {
                r.rete
                    .piu_vicina(ax + x, az + z, 14.0)
                    .is_some_and(|(s, i, _, d)| {
                        let l = r.regione.strade[s as usize].larghezza_in(i as usize);
                        d < f64::from(l) / 2.0 + 1.5
                    })
            })
        };
        let media = Media::nuova(&fine_q, &su_strada);
        let media_q = |x: f64, z: f64| media.quota(x, z);
        if livello == 1 {
            let prossimo = Prossimo {
                passo: 20.0,
                fase: [0.0; 2],
                quota: &larga,
            };
            let m = maglia(LATO_TASSELLO, 50, &media_q, Some(prossimo), &|_, _| false);
            pezzi.push(pezzo(m, 1, None));
        } else {
            let mut fori = vec![false; MASCHERA_LATO * MASCHERA_LATO];
            if let Some(t) = vic.centro() {
                for f in &t.dati.fori {
                    if let Some(q) = fori.get_mut(*f as usize) {
                        *q = true;
                    }
                }
            }
            let l = LATO_BLOCCO;
            for k in 0..BLOCCHI * BLOCCHI {
                let (bx, bz) = ((k % BLOCCHI) as f64 * l, (k / BLOCCHI) as f64 * l);
                let sposta = |mut m: Maglia| {
                    for p in &mut m.posizioni {
                        p[0] += bx as f32;
                        p[2] += bz as f32;
                    }
                    m
                };
                let foro = |x: f64, z: f64| {
                    fori[((bz + z) / 4.0) as usize * MASCHERA_LATO + ((bx + x) / 4.0) as usize]
                };
                let bucato = (0..625)
                    .any(|c| foro((c % 25) as f64 * 4.0 + 2.0, (c / 25) as f64 * 4.0 + 2.0));
                // un imbocco di galleria resta aperto finché il tassello è fine
                let cambio = if bucato {
                    f64::MAX
                } else {
                    fine_terreno(0, scala)
                };
                let tra = |da, a| {
                    Some(ADistanza {
                        centro: DVec2::new(ax + bx + l / 2.0, az + bz + l / 2.0),
                        mezzo: l / 2.0,
                        da,
                        a,
                    })
                };
                let q0 = |x: f64, z: f64| fine_q(bx + x, bz + z);
                let q1 = |x: f64, z: f64| media_q(bx + x, bz + z);
                let q2 = |x: f64, z: f64| larga(bx + x, bz + z);
                let verso = |passo, quota| {
                    Some(Prossimo {
                        passo,
                        fase: [0.0; 2],
                        quota,
                    })
                };
                let m = maglia(l, 25, &q0, verso(10.0, &q1), &foro);
                pezzi.push(pezzo(sposta(m), 0, tra(0.0, cambio)));
                if !bucato {
                    let m = maglia(l, 10, &q1, verso(20.0, &q2), &|_, _| false);
                    pezzi.push(pezzo(sposta(m), 1, tra(cambio, f64::MAX)));
                }
            }
        }
    }
    Fatto {
        pezzi,
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    }
}

fn costruisci_lontano(mag: &Magazzino, q: IdTassello, livello: u8, scala: f64) -> Fatto {
    let lato = LATO_TASSELLO * RIQUADRO as f64;
    let (ax, az) = (q.ix as f64 * lato, q.iz as f64 * lato);
    let maglie = mag.larga();
    let larga = |x: f64, z: f64| maglie.quota(ax + x, az + z);
    let l = usize::from(livello).min(CELLE_LONTANE.len() - 1);
    let prossimo = CELLE_LONTANE.get(l + 1).map(|c| Prossimo {
        passo: lato / *c as f64,
        fase: [0.0; 2],
        quota: &larga,
    });
    let tag = FINE_TERRENO
        .get(3 + l)
        .map_or(0, |_| fine_terreno(3 + l, scala) as u32);
    let m = maglia(lato, CELLE_LONTANE[l], &larga, prossimo, &|_, _| false);
    Fatto {
        pezzi: vec![Pezzo {
            forma: maglia_a_mesh(m),
            tinta: Tinta::Terreno,
            tag,
            ombra: false,
            distanza: None,
        }],
        angolo: DVec3::new(ax, 0.0, az),
        marciapiedi: Vec::new(),
        lampioni: Vec::new(),
    }
}

fn costruisci_strade(mag: &Magazzino, id: IdTassello, livello: u8, scala: f64) -> Fatto {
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
    let mut superfici = s.superfici;
    superfici.unisci(&sg_forme::piazze::piazze(&reg.rete, id, &|x, z| {
        vic.quota(x, z)
    }));
    superfici.unisci(&sg_forme::piazze::pedonali(&reg.rete, id, &|x, z| {
        vic.quota(x, z)
    }));
    let lampioni = sg_forme::lampioni::posti(&reg.rete, id, &att);
    // da lontano: niente cordoli e fianchi più sottili di un punto dello schermo, lampioni di poche facce
    let leggere = [
        (s.strada_larga, Tinta::Strada),
        (
            {
                let mut f = superfici.leggera(0.25);
                sg_forme::lampioni::forma_semplice(&lampioni, id, &mut f);
                f
            },
            Tinta::Superficie,
        ),
    ];
    if livello == 0 {
        sg_forme::lampioni::forma(&lampioni, id, &mut superfici);
        let cambio = FINE_STRADE * scala;
        let intere = [(s.strada, Tinta::Strada), (superfici, Tinta::Superficie)];
        let tutte = intere
            .into_iter()
            .map(|f| (f, 0.0, cambio))
            .chain(leggere.into_iter().map(|f| (f, cambio, f64::MAX)));
        let l = LATO_BLOCCO;
        for ((f, tinta), da, a) in tutte {
            for (c, r, f) in f.riquadri(BLOCCHI, l as f32) {
                fatto.pezzi.push(Pezzo {
                    forma: a_mesh(f),
                    tinta,
                    tag: 0,
                    ombra: da == 0.0 && matches!(tinta, Tinta::Superficie),
                    distanza: Some(ADistanza {
                        centro: DVec2::new(ax + (c as f64 + 0.5) * l, az + (r as f64 + 0.5) * l),
                        mezzo: l / 2.0,
                        da,
                        a,
                    }),
                });
            }
        }
    } else {
        for (f, tinta) in leggere.into_iter().filter(|f| !f.0.vuota()) {
            fatto.pezzi.push(Pezzo {
                forma: a_mesh(f),
                tinta,
                tag: 0,
                ombra: false,
                distanza: None,
            });
        }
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
            distanza: None,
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
            distanza: None,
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
    costruisci_strade(mag, id, 1, 1.0).marciapiedi
}

fn costruisci(mag: &Magazzino, genere: Genere, id: IdTassello, livello: u8, scala: f64) -> Fatto {
    match genere {
        Genere::Terreno => costruisci_terreno(mag, id, livello, scala),
        Genere::TerrenoLontano => costruisci_lontano(mag, id, livello, scala),
        Genere::Strade => costruisci_strade(mag, id, livello, scala),
        Genere::StradeLontane => costruisci_strade_lontane(mag, id),
        Genere::Ruscelli => costruisci_ruscelli(mag, id),
    }
}

/// Distanza (massimo tra le due direzioni) da un riquadro di 2 km.
fn dal_riquadro(q: IdTassello, x: f64, z: f64) -> f64 {
    let l = LATO_TASSELLO * RIQUADRO as f64;
    let d = |v: f64, m: f64| (m - v).max(v - m - l).max(0.0);
    d(x, q.ix as f64 * l).max(d(z, q.iz as f64 * l))
}

/// Il primo dei livelli `da..a` che arriva fin lì, tenendo conto di quello che c'è già (per non cambiare avanti e indietro).
/// Si prepara prima che serva: lì il livello fine ha ancora la forma di quello grossolano.
fn livello_a(
    d: f64,
    livelli: std::ops::Range<usize>,
    attuale: Option<u8>,
    scala: f64,
) -> Option<u8> {
    let da = livelli.start;
    livelli
        .map(|l| (l, (l - da) as u8))
        .find(|(l, k)| {
            let margine = if attuale == Some(*k) { 260.0 } else { 160.0 };
            d < fine_terreno(*l, scala) + margine
        })
        .map(|l| l.1)
}

/// Livello di un tassello, o niente se lì basta il riquadro da 2 km. I sedici tasselli di un riquadro ci sono tutti o
/// nessuno: così le due maglie non stanno mai una sull'altra.
fn livello_terreno(id: IdTassello, x: f64, z: f64, attuale: Option<u8>, scala: f64) -> Option<u8> {
    if let Some(l) = livello_a(distanza(id, x, z), 0..2, attuale, scala) {
        return Some(l);
    }
    let q = IdTassello::new(id.ix.div_euclid(RIQUADRO), id.iz.div_euclid(RIQUADRO));
    let margine = if attuale.is_some() { 260.0 } else { 160.0 };
    (dal_riquadro(q, x, z) < fine_terreno(2, scala) + margine).then_some(2)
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
    let scala = mondo.scala;
    let strade = raggi.strade * scala.clamp(0.7, 1.3) * 0.75;
    // un tassello può servire anche se è in fondo al suo riquadro
    let massimo = fine_terreno(2, scala) + 260.0 + LATO_TASSELLO * RIQUADRO as f64;
    let largo = massimo.max(raggi.strade_lontane);
    let centro = IdTassello::che_contiene(o.x, o.z);
    let n = (largo / LATO_TASSELLO).ceil() as i32;
    for dz in -n..=n {
        for dx in -n..=n {
            let id = IdTassello::new(centro.ix + dx, centro.iz + dz);
            if !mag.esiste(id) {
                // oltre il bordo di un pacchetto ridotto c'è solo il terreno largo: senza questo pezzo il riquadro da 2 km
                // che lo contiene si nasconderebbe lasciando un buco
                let attuale = mondo.posti.get(&(Genere::Terreno, id)).map(|p| p.livello);
                if mag.solo_largo(id) && livello_terreno(id, o.x, o.z, attuale, scala).is_some() {
                    v.push(Voglia {
                        genere: Genere::Terreno,
                        id,
                        livello: 2,
                        urgenza: distanza(id, o.x, o.z),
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
            if let Some(l) = livello_terreno(id, o.x, o.z, attuale(Genere::Terreno), scala) {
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
            if d >= strade + m && d < raggi.strade_lontane {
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
            if d < strade + m {
                let margine = if attuale(Genere::Strade) == Some(0) {
                    250.0
                } else {
                    150.0
                };
                v.push(Voglia {
                    genere: Genere::Strade,
                    id,
                    livello: u8::from(d >= FINE_STRADE * scala + margine),
                    urgenza: d * 0.8,
                });
            }
        }
    }
    // riquadri da 2 km: tutto il resto delle regioni caricate, una volta sola dove si sovrappongono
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
            let dist = dal_riquadro(id, o.x, o.z);
            let attuale = mondo
                .posti
                .get(&(Genere::TerrenoLontano, id))
                .map(|p| p.livello);
            v.push(Voglia {
                genere: Genere::TerrenoLontano,
                id,
                livello: livello_a(dist, 3..5, attuale, scala).unwrap_or(2),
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
    regole: Res<Regole>,
) {
    let _orologio = crate::Orologio::di("pezzi");
    let (Some(mag), Some(mat)) = (mag, mat) else {
        return;
    };
    let mondo = &mut *mondo;
    let scala = f64::from(regole.terreno);
    if mondo.scala != scala {
        // qualità cambiata: si rifà tutto un po' alla volta, quello che c'è resta finché il nuovo non è pronto
        mondo.scala = scala;
        for p in mondo.posti.values_mut() {
            p.livello = RIFARE;
            p.lavoro = None;
        }
    }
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
                if let Some(d) = p.distanza {
                    e.insert((
                        d,
                        if d.si_vede(occhio.0.x, occhio.0.z) {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        },
                    ));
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
        let lavoro =
            AsyncComputeTaskPool::get().spawn(async move { costruisci(&m, g, id, l, scala) });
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
        // lontano non c'è terreno fine: inutile contare i tasselli
        let vicino = dal_riquadro(*q, occhio.0.x, occhio.0.z) < fine_terreno(2, scala) + 300.0;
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

/// Tra i blocchi di livello diverso si vede quello giusto per la distanza.
fn scambia_blocchi(
    occhio: Res<PosizioneOcchio>,
    mut blocchi: Query<(&ADistanza, &mut Visibility)>,
) {
    for (d, mut v) in &mut blocchi {
        v.set_if_neq(if d.si_vede(occhio.0.x, occhio.0.z) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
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
                (aggiorna, scambia_blocchi)
                    .chain()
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
