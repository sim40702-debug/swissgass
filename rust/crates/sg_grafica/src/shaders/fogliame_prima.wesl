// Vegetazione: passata di profondità (con i vettori di movimento) e mappe di ombra. Qui si decide che cosa è pieno.
import package::shaders::mondo::{puntini, satura};
import package::shaders::verde::{Vertice, posa, gen, scegli_immagine, FOGLIA, IMMAGINE, famiglie, leggi_pianta};
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(20) var carte: texture_2d_array<f32>;
@group(3) @binding(22) var lontane: texture_2d_array<f32>;
@group(3) @binding(24) var camp: sampler;

struct PrimaVista {
    view_from_world: mat4x4<f32>,
    clip_from_world: mat4x4<f32>,
    unjittered_clip_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    view_from_clip: mat4x4<f32>,
}
@if(!OMBRA)
@group(0) @binding(2) var<uniform> prima: PrimaVista;

struct Uscita {
    @invariant @builtin(position) posizione: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) uv2: vec2<f32>,
    @location(2) @interpolate(flat) che: vec4<u32>,
    @location(3) misto: f32,
    @if(!OMBRA)
    @location(4) p: vec3<f32>,
    @if(!OMBRA)
    @location(5) q: vec3<f32>,
}

@vertex
fn vertex(v: Vertice) -> Uscita {
    var o: Uscita;
    @if(OMBRA)
    let s = posa(v, false);
    @if(!OMBRA)
    let s = posa(v, true);
    o.posizione = view.clip_from_world * vec4(s.p, 1.0);
    o.uv = s.uv;
    o.uv2 = s.uv2;
    o.misto = s.misto;
    var strato = v.dati.x;
    if v.dati.y == IMMAGINE { strato = u32(max(famiglie[leggi_pianta(v.chi).famiglia].immagine.x, 0.0)); }
    o.che = vec4(strato, v.dati.y, v.chi >> 24u, 0u);
    @if(!OMBRA) {
        o.p = s.p;
        o.q = s.prima;
    }
    return o;
}

/// Prova di trasparenza. Da vicino bordo netto, largo un punto. Quando le foglie diventano più piccole di un punto l'alfa dice
/// che parte del punto è coperta: si tiene quella parte dei puntini, così un rametto lontano resta un velo bucato e non
/// diventa una foglia sola enorme.
fn pieno(a: f32, uv: vec2<f32>, pixel: vec2<f32>) -> bool {
    let n = puntini(pixel + vec2(11.0, 5.0));
    let livello = log2(max(length(dpdx(uv)), length(dpdy(uv))) * 512.0 + 1e-6) + view.mip_bias;
    let netto = (a - 0.5) / max(fwidth(a), 0.02) + 0.5;
    let k = satura((livello - 0.4) / 1.6);
    return mix(netto, a, k) > mix(0.15 + 0.7 * n, 0.03 + 0.94 * n, k);
}

@if(!OMBRA)
struct Fatto { @location(1) moto: vec2<f32> }

@if(!OMBRA)
@fragment
fn fragment(in: Uscita) -> Fatto {
    let pixel = in.posizione.xy;
    if in.che.y == FOGLIA {
        if !pieno(textureSampleBias(carte, camp, in.uv, i32(in.che.x), view.mip_bias).a, in.uv, pixel) { discard; }
    } else if in.che.y == IMMAGINE {
        // i riquadri sono accanto: il livello si calcola prima di saltare dall'uno all'altro
        let dx = dpdx(in.uv);
        let dy = dpdy(in.uv);
        let uv = scegli_immagine(in.uv, in.uv2, in.misto, pixel);
        let a = textureSampleGrad(lontane, camp, uv, i32(in.che.x), dx * 0.8, dy * 0.8).a;
        if a < 0.25 + 0.5 * puntini(pixel + vec2(11.0, 5.0)) { discard; }
    }
    // passaggio tra due livelli: uno sparisce dove l'altro compare
    let f = f32(in.che.z & 127u) / 127.0;
    if in.che.z >= 128u {
        if puntini(pixel) < f { discard; }
    } else if f < 1.0 && puntini(pixel) >= f { discard; }
    var o: Fatto;
    let a = view.unjittered_clip_from_world * vec4(in.p, 1.0);
    let b = prima.unjittered_clip_from_world * vec4(in.q, 1.0);
    o.moto = (a.xy / a.w - b.xy / b.w) * vec2(0.5, -0.5);
    return o;
}

@if(OMBRA)
@fragment
fn fragment(in: Uscita) {
    // qui i puntini stanno fermi: li sfuma il filtro delle ombre
    let n = fract(52.9829189 * fract(dot(in.posizione.xy, vec2(0.06711056, 0.00583715))));
    if in.che.y == FOGLIA && textureSampleBias(carte, camp, in.uv, i32(in.che.x), -0.5).a < 0.2 + 0.6 * n { discard; }
}
