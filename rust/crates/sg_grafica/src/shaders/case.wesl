// Vertici delle case (muri e vetri): attributi compatti e livello di dettaglio deciso casa per casa.
// Ogni vertice porta il centro della sua casa: tutti i pezzi di una casa cambiano insieme, e il livello più fine e
// quello più grossolano usano lo stesso disegno di puntini, uno il contrario dell'altro.
import package::shaders::mondo::{amb, fotogramma};
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view, view_transformations::position_world_to_clip};

struct Entra {
    @builtin(instance_index) istanza: u32,
    @location(0) posizione: vec3<f32>,
    @location(1) normale: vec4<f32>,
    @location(2) uv: vec2<f32>,
    /// strato, modo, sporco, seme (per i vetri vedi vetro.wesl)
    @location(3) dati: vec4<u32>,
    @location(4) extra: vec4<u32>,
    @location(5) colore: vec4<f32>,
    /// centro della casa rispetto al centro del gruppo, passi di 10 cm
    @location(6) casa: vec2<i32>,
}

struct Passa {
    @builtin(position) position: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) colore: vec4<f32>,
    @location(4) @interpolate(flat) dati: vec4<u32>,
    @location(5) @interpolate(flat) extra: vec4<u32>,
    /// intervallo di puntini che si disegna
    @location(6) @interpolate(flat) sfuma: vec2<f32>,
    @location(7) sporco: f32,
}

/// Lato dei gruppi e distanza a cui finisce ogni livello (m): gli stessi numeri di `sg_mondo::case`.
const LATO: array<f32, 4> = array<f32, 4>(62.5, 125.0, 500.0, 4000.0);
const FINE: array<f32, 4> = array<f32, 4>(60.0, 185.0, 2400.0, 8200.0);

/// Nelle ombre le case con tutti i dettagli arrivano meno lontano: oltre, l'ombra la fa la versione media (stesso numero in
/// `sg_mondo::case`).
@if(PREPASS_PIPELINE && !MOTION_VECTOR_PREPASS)
const DETTAGLIO: f32 = 0.45;
@if(!PREPASS_PIPELINE || MOTION_VECTOR_PREPASS)
const DETTAGLIO: f32 = 1.0;

/// Quanto è ancora presente il livello `l` alla distanza d (1 = tutto).
fn presenza(l: u32, d: f32, scala: f32) -> f32 {
    // la qualità sposta solo i due livelli vicini
    let f = FINE[l] * select(1.0, scala, l < 2u) * select(1.0, DETTAGLIO, l == 0u);
    let largo = f * 0.07;
    return clamp((f + largo - d) / (2.0 * largo), 0.0, 1.0);
}

/// Intervallo di puntini per una casa. `tag`: bit 0-1 livello, bit 2 in su = quali gruppi più fini ci sono già.
fn intervallo(dal_centro: vec2<f32>, origine: vec3<f32>, tag: u32) -> vec2<f32> {
    let l = tag & 3u;
    let centro = dal_centro + LATO[l] * 0.5;
    let d = distance(origine.xz + centro, view.lod_view_world_position.xz);
    let scala = f32(tag >> 18u) * 0.05;
    let alto = presenza(l, d, scala);
    var basso = 0.0;
    if l > 0u {
        let n = select(4.0, 2.0, l == 1u);
        let q = vec2<u32>(clamp(floor(centro / LATO[l] * n), vec2(0.0), vec2(n - 1.0)));
        let bit = 2u + q.y * u32(n) + q.x;
        if ((tag >> bit) & 1u) != 0u { basso = presenza(l - 1u, d, scala); }
    }
    return vec2(basso, alto);
}

/// `sposta`: di quanto il vertice è stato mosso rispetto alla forma.
struct Posto { p: vec3<f32>, sposta: vec3<f32>, clip: vec4<f32>, sfuma: vec2<f32>, dati: vec4<u32>, extra: vec4<u32> }

fn metti(v: Entra) -> Posto {
    var o: Posto;
    let m = mesh_functions::get_world_from_local(v.istanza);
    o.p = mesh_functions::mesh_position_local_to_world(m, vec4(v.posizione, 1.0)).xyz;
    o.dati = v.dati;
    o.extra = v.extra;
    let intero = o.p;
    @if(!PREPASS_PIPELINE || MOTION_VECTOR_PREPASS) {
        // neve sulle sporgenze: cresce con quella caduta, sparisce del tutto quando non c'è
        // anche lo strato deve essere neve: nei vetri `dati.y` è il numero dell'insegna o la merce, e può valere 11
        if v.dati.x == 32u && v.dati.y == 11u {
            let y = o.p.y + amb.origine.y;
            let c = max(amb.suolo.z * smoothstep(-90.0, 60.0, y - amb.suolo.w), smoothstep(-60.0, 220.0, y - amb.nuvole.w));
            o.p.y -= f32(v.extra.x) * 0.01 * (1.0 - c);
            if c < 0.04 { o.p.y -= 1e5; }
        }
        // sbarre sottili: larghe almeno un punto e sfumate di altrettanto (diventano come `Rada`); nei vetri `dati.x` è piccolo
        if v.dati.x > 12u && v.dati.y == 12u {
            let giro = (f32(v.extra.x) / 255.0 - 0.5) * 6.2831853;
            let su = f32(v.extra.z) / 254.0 * 2.0 - 1.0;
            let piano = sqrt(max(1.0 - su * su, 0.0));
            let r = f32(v.extra.y) / 4000.0;
            let punto = 2.0 * distance(o.p, view.world_position) / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
            let k = max(0.6 * punto / r, 1.0);
            o.p += vec3(cos(giro) * piano, su, sin(giro) * piano) * r * (k - 1.0);
            o.dati.y = 3u;
            o.extra = vec4(u32(255.0 / k + 0.5), 0u, 0u, 0u);
        }
    }
    o.sposta = o.p - intero;
    o.sfuma = intervallo(vec2<f32>(v.casa) * 0.1, m[3].xyz, mesh_functions::get_tag(v.istanza));
    o.clip = position_world_to_clip(o.p);
    // casa di un altro livello: tutti i vertici nello stesso punto, la scheda video la butta subito
    if o.sfuma.x >= o.sfuma.y { o.clip = vec4(0.0, 0.0, -1.0, 1.0); }
    return o;
}

/// Disegno di puntini tra 0 e 1, diverso a ogni fotogramma: il TAA lo trasforma in una dissolvenza.
fn soglia(pixel: vec2<f32>, fase: f32) -> f32 {
    let p = floor(pixel) + 5.588238 * (fotogramma() % 64.0) + fase;
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

fn resta(pixel: vec2<f32>, sfuma: vec2<f32>) -> bool {
    if sfuma.x <= 0.0 && sfuma.y >= 1.0 { return true; }
    let s = soglia(pixel, 0.0);
    return s >= sfuma.x && s < sfuma.y;
}

/// Modo `Rada`: una ringhiera vista da lontano copre solo una parte dei puntini.
fn rada(pixel: vec2<f32>, dati: vec4<u32>, extra: vec4<u32>) -> bool {
    return dati.y != 3u || soglia(pixel, 17.0) < f32(extra.x) / 255.0;
}

fn passa(v: Entra) -> Passa {
    var o: Passa;
    let q = metti(v);
    o.position = q.clip;
    o.p = q.p;
    o.n = v.normale.xyz;
    o.uv = v.uv;
    o.colore = v.colore;
    o.dati = q.dati;
    o.extra = q.extra;
    o.sfuma = q.sfuma;
    o.sporco = f32(v.dati.z) / 255.0;
    return o;
}

/// Lo stesso miscuglio di `seme_finestra` in facciata.rs.
fn seme_finestra(facciata: u32, asse: u32, piano: u32) -> u32 {
    var h = (facciata + asse * 59u + piano * 197u) * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return ((h >> 22u) ^ h) & 255u;
}

/// Luce di una stanza di notte (cd/m² medi visti dalla finestra) dal suo seme.
fn luce_stanza(seme: u32, tempo: f32) -> vec3<f32> {
    let s = f32(seme);
    let a = fract(s * 0.61803399);
    if a < 0.55 { return vec3(0.0); }
    let b = fract(s * 0.7548777);
    let c = fract(s * 0.5698403);
    var tinta = vec3(1.0, 0.66, 0.34);
    if b > 0.45 { tinta = vec3(1.0, 0.76, 0.5); }
    if b > 0.72 { tinta = vec3(1.0, 0.88, 0.72); }
    if b > 0.9 {
        // televisore: azzurro che cambia
        let t = sin(tempo * 2.3 + s) * sin(tempo * 5.1 + s * 3.0);
        return vec3(0.42, 0.62, 1.0) * (5.0 + 3.0 * t);
    }
    return tinta * mix(7.0, 34.0, c * c);
}
