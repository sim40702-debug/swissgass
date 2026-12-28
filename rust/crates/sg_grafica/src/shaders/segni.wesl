// Strisce di gomma sull'asfalto; sulla neve sono solchi più scuri.
import package::shaders::mondo::{amb, satura, rumore4_livello, luce_volta, PI, aria};
import package::shaders::luce::{visibilita, luce_in_aria};
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_world_to_clip};

struct Segno { posto: vec4<f32>, normale: vec4<f32> }
struct Segni { base: vec4<f32>, altro: vec4<f32>, lista: array<Segno> }
@group(3) @binding(10) var<storage, read> segni: Segni;

struct Esce {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) forza: f32,
}

@vertex
fn vertex(@location(0) q: vec3<f32>) -> Esce {
    var o: Esce;
    o.clip = vec4(0.0, 0.0, -1.0, 1.0);
    let s = segni.lista[u32(q.x + 0.5)];
    if s.normale.w <= 0.0 { return o; }
    let n = s.normale.xyz;
    var avanti = vec3(-sin(s.posto.w), 0.0, -cos(s.posto.w));
    avanti = normalize(avanti - n * dot(avanti, n));
    let lato = cross(avanti, n);
    let c = s.posto.xyz + segni.base.xyz;
    let d = distance(c, view.world_position);
    if d > 220.0 { return o; }
    // più lontano si alza un filo di più: la precisione della profondità cala
    let p = c + n * (0.006 + d * 0.0004) + lato * q.y * 0.075 + avanti * q.z * 0.18;
    o.clip = position_world_to_clip(p);
    o.p = p;
    o.uv = vec2(q.y, q.z);
    // i più vecchi svaniscono prima di sparire
    let eta = fract((segni.base.w - q.x) / f32(arrayLength(&segni.lista)) + 1.0);
    o.forza = s.normale.w * smoothstep(1.0, 0.85, eta) * smoothstep(220.0, 140.0, d);
    return o;
}

@fragment
fn fragment(i: Esce) -> @location(0) vec4<f32> {
    let m = i.p.xz + amb.origine.xz;
    let g = rumore4_livello(m / 1.1, 0.0);
    let grana = rumore4_livello(m / 0.13, 0.0).z;
    var a = smoothstep(1.0, 0.72, abs(i.uv.x)) * smoothstep(1.0, 0.9, abs(i.uv.y));
    // la gomma resta sui sassolini in cima, non nei buchi; ai lati di più che al centro
    a *= (0.55 + 0.3 * i.uv.x * i.uv.x + 0.35 * (g.y - 0.5)) * smoothstep(0.15, 0.6, grana + 0.2);
    let neve = amb.suolo.z;
    let bagnato = amb.suolo.x;
    let luce = luce_in_aria(i.p, normalize(view.world_position - i.p), 0.0);
    let col = mix(vec3(0.012), vec3(0.09, 0.085, 0.08), satura(neve * 2.0)) * luce;
    return vec4(aria(col, i.p), satura(a * i.forza * (1.0 - 0.45 * bagnato)));
}
