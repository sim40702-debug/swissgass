// Dati comuni a tutti i materiali del mondo: ambiente, cielo, mappe di ombra e di visibilità, materiali, rumore.
// L'ordine dei campi è quello di `AmbienteGpu` in ambiente.rs; i numeri dei legami quelli di `comune.rs`.

import bevy_pbr::render::mesh_view_bindings::view;

struct Ambiente {
    luce_dir: vec4<f32>,
    luce: vec4<f32>,
    sh: array<vec4<f32>, 9>,
    origine: vec4<f32>,
    aria: vec4<f32>,
    bruma: vec4<f32>,
    suolo: vec4<f32>,
    nuvole: vec4<f32>,
    vicina: vec4<f32>,
    lontana: vec4<f32>,
    strati: vec4<f32>,
    sole_vero: vec4<f32>,
    cielo: vec4<f32>,
    faro_pos: vec4<f32>,
    faro_dir: vec4<f32>,
    vicina_prima: vec4<f32>,
    regole: vec4<f32>,
    luogo: vec4<f32>,
}

@group(3) @binding(0) var<storage, read> amb: Ambiente;
@group(3) @binding(1) var tab_cielo: texture_2d<f32>;
@group(3) @binding(2) var tab_nuvole: texture_2d<f32>;
@group(3) @binding(3) var mappa_vicina: texture_2d_array<f32>;
@group(3) @binding(4) var mappa_lontana: texture_2d<f32>;
@group(3) @binding(5) var mat_colore: texture_2d_array<f32>;
@group(3) @binding(6) var mat_rilievo: texture_2d_array<f32>;
@group(3) @binding(7) var tab_rumore: texture_2d<f32>;
@group(3) @binding(15) var mappa_luci: texture_2d_array<f32>;
@group(3) @binding(8) var ripeti: sampler;
@group(3) @binding(9) var fermo: sampler;

const PI: f32 = 3.14159265;

fn vento() -> f32 { return amb.sh[0].w; }
fn tempo() -> f32 { return amb.sh[1].w; }
fn esposizione() -> f32 { return amb.sh[2].w; }
fn luci_accese() -> f32 { return amb.sh[3].w; }
fn pioggia() -> f32 { return amb.sh[4].w; }
fn nevicata() -> f32 { return amb.sh[5].w; }
fn fotogramma() -> f32 { return amb.sh[6].w; }
fn qualita() -> f32 { return amb.sh[7].w; }
fn notte() -> f32 { return amb.luce.w; }
fn grigio() -> f32 { return amb.origine.w; }

/// Quota vera sul mare di un punto dello spazio di disegno.
fn quota(p: vec3<f32>) -> f32 { return p.y + amb.origine.y; }

// --------------------------------------------------------------------------------------------- rumore

/// Quattro rumori lisci e ripetibili (0-1). `p` in unità di ripetizione della tabella (256 punti).
fn rumore4(p: vec2<f32>) -> vec4<f32> { return textureSample(tab_rumore, ripeti, p); }
fn rumore4_livello(p: vec2<f32>, l: f32) -> vec4<f32> { return textureSampleLevel(tab_rumore, ripeti, p, l); }

fn caso1(n: u32) -> f32 {
    var h = n * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    h = (h >> 22u) ^ h;
    return f32(h) * 2.3283064e-10;
}
fn caso2(p: vec2<i32>) -> f32 {
    return caso1(u32(p.x) * 1664525u + u32(p.y) * 1013904223u + 101u);
}
/// Rumore interlacciato (Jimenez) che cambia a ogni fotogramma: il TAA lo trasforma in sfumature.
fn puntini(pixel: vec2<f32>) -> f32 {
    let p = pixel + 5.588238 * (fotogramma() % 64.0);
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

fn satura(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

// ------------------------------------------------------------------------------------------------ mappe

/// Vicino (2 m): x = quota sotto la quale il sole è coperto, y = quanto cielo si vede da terra,
/// z = quota sopra la quale il cielo è libero, w = quanto suolo attorno è al sole.
fn uno_strato(p: vec2<f32>, dove: vec4<f32>, strato: i32) -> vec4<f32> {
    let uv = (p - dove.xy) * dove.z;
    let bordo = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    if bordo <= 0.0 { return vec4(-1e4, 1.0, -1e4, 1.0); }
    var m = textureSampleLevel(mappa_vicina, fermo, uv, strato, 0.0);
    m.x += dove.w;
    m.z += dove.w;
    let f = satura(bordo * 20.0);
    return vec4(m.x, mix(1.0, m.y, f), m.z, mix(1.0, m.w, f));
}
fn leggi_vicina(p: vec3<f32>) -> vec4<f32> {
    let a = uno_strato(p.xz, amb.vicina, i32(amb.strati.x));
    if amb.strati.z >= 1.0 { return a; }
    return mix(uno_strato(p.xz, amb.vicina_prima, i32(amb.strati.y)), a, amb.strati.z);
}

/// Luce dei lampioni a terra (rgb, lux) nel punto.
fn luce_a_terra(p: vec2<f32>) -> vec3<f32> {
    let uv = (p - amb.vicina.xy) * amb.vicina.z;
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return vec3(0.0); }
    return textureSampleLevel(mappa_luci, fermo, uv, i32(amb.strati.x), 0.0).rgb * 40.0;
}

/// Luce delle vetrine a terra (lux) nel punto.
fn luce_negozi(p: vec2<f32>) -> f32 {
    let uv = (p - amb.vicina.xy) * amb.vicina.z;
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return 0.0; }
    return textureSampleLevel(mappa_luci, fermo, uv, i32(amb.strati.x), 0.0).a * 80.0;
}

/// Lontano (24 m): x = quota d'ombra dei monti, y = cielo visibile, z = quota del terreno, w = sole attorno.
fn leggi_lontana(p: vec2<f32>) -> vec4<f32> {
    let uv = (p - amb.lontana.xy) * amb.lontana.z;
    var m = textureSampleLevel(mappa_lontana, fermo, uv, 0.0);
    m.x += amb.lontana.w;
    m.z += amb.lontana.w;
    return m;
}

/// Quanto un punto è dentro la montagna (gallerie): 0 all'aperto, 1 al chiuso. Agli imbocchi passa piano.
fn sottoterra(p: vec3<f32>) -> f32 {
    return smoothstep(1.5, 6.5, leggi_lontana(p.xz).z - quota(p));
}

// ------------------------------------------------------------------------------------------------ cielo

/// Luce del cielo sereno (già esposta) nella direzione d.
fn cielo_sereno(d: vec3<f32>) -> vec3<f32> {
    let u = atan2(d.x, -d.z) / (2.0 * PI);
    let el = asin(clamp(d.y, -1.0, 1.0)) / (PI * 0.5);
    let v = 0.5 + 0.5 * sign(el) * sqrt(abs(el));
    return textureSampleLevel(tab_cielo, ripeti, vec2(u, clamp(v, 0.005, 0.995)), 0.0).rgb * amb.cielo.rgb;
}

/// Armoniche del cielo: illuminamento diviso pi greco per una superficie con normale n.
fn luce_volta(n: vec3<f32>) -> vec3<f32> {
    let r = amb.sh[0].rgb * 0.282095
        + amb.sh[1].rgb * (0.488603 * n.y) + amb.sh[2].rgb * (0.488603 * n.z) + amb.sh[3].rgb * (0.488603 * n.x)
        + amb.sh[4].rgb * (1.092548 * n.x * n.y) + amb.sh[5].rgb * (1.092548 * n.y * n.z)
        + amb.sh[6].rgb * (0.315392 * (3.0 * n.z * n.z - 1.0)) + amb.sh[7].rgb * (1.092548 * n.x * n.z)
        + amb.sh[8].rgb * (0.546274 * (n.x * n.x - n.y * n.y));
    return max(r, vec3(0.0));
}

/// Il cielo coperto: grigio, più chiaro in alto.
fn cielo_coperto(d: vec3<f32>) -> vec3<f32> {
    return luce_volta(vec3(0.0, 1.0, 0.0)) * (0.62 + 0.45 * satura(d.y));
}

fn verso_cupola(d: vec3<f32>) -> vec2<f32> {
    let p = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
    return vec2(p.x + p.y, p.x - p.y) * 0.5 + 0.5;
}

/// Cielo con le nuvole, da usare per vista e riflessi (livello = quanto è sfocato).
fn cielo_con_nuvole(d: vec3<f32>, livello: f32) -> vec3<f32> {
    var c = cielo_sereno(d);
    if d.y > 0.0 {
        let n = textureSampleLevel(tab_nuvole, fermo, verso_cupola(d), livello);
        c = c * n.a + n.rgb;
    } else {
        c = mix(c, cielo_coperto(d), grigio());
    }
    return c;
}

// ------------------------------------------------------------------------------------------------- aria

fn spessore(beta: f32, h: f32, y0: f32, y1: f32, lunga: f32) -> f32 {
    let a = exp(-max(y0, -h) / h);
    let b = exp(-max(y1, -h) / h);
    let dy = (y1 - y0) / h;
    var media = a;
    if abs(dy) > 0.01 { media = (a - b) / dy; }
    return beta * lunga * max(media, 0.0);
}

/// La foschia tra l'occhio e il punto: toglie luce all'oggetto e aggiunge quella diffusa dall'aria.
fn aria(colore: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let da = view.world_position;
    let raggio = p - da;
    let lunga = length(raggio);
    let d = raggio / max(lunga, 1e-3);
    let y0 = quota(da) - amb.bruma.z - amb.luogo.w;
    let y1 = quota(p) - amb.bruma.z - amb.luogo.w;
    let sereno = amb.aria.rgb * spessore(1.0, amb.aria.w, y0, y1, lunga);
    let bassa = spessore(amb.bruma.x, amb.bruma.y, y0, y1, lunga);
    let passa = exp(-(sereno + vec3(bassa)));
    // la luce dell'aria è quella del cielo vicino all'orizzonte, da quella parte
    var luce = mix(cielo_sereno(normalize(vec3(d.x, max(d.y, 0.0) * 0.6 + 0.035, d.z))), cielo_coperto(vec3(0.0, 0.2, 0.0)), grigio() * 0.85);
    let volta = luce_volta(vec3(0.0, 1.0, 0.0));
    // la bruma fitta è bianca: prende tutta la volta e un po' di sole
    let cos_s = dot(d, amb.luce_dir.xyz);
    let avanti = 0.08 + 0.35 * pow(satura(cos_s), 8.0);
    let nebbia = volta * 0.72 + amb.luce.rgb * avanti * 0.25;
    let quota_bassa = bassa / max(bassa + sereno.g, 1e-6);
    luce = mix(luce, nebbia, quota_bassa * 0.7);
    // dentro una galleria l'aria non vede il cielo
    luce *= 1.0 - amb.luogo.x;
    return colore * passa + luce * (vec3(1.0) - passa);
}
