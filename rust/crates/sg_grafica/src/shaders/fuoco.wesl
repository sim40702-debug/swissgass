// Profondità di campo: ogni punto fuori fuoco diventa un disco largo quanto dice l'ottica (modalità foto).
// Si lavora prima dell'upscaling temporale: ogni fotogramma prende altri campioni e la media li fonde in dischi lisci.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Parametri {
    interna: vec2<f32>,
    // distanza a fuoco in metri; 0 = quella che c'è al centro
    distanza: f32,
    // focale in metri
    focale: f32,
    // raggio in punti di un oggetto all'infinito quando il fuoco è molto lontano dalla lente (f² / N in altezze)
    forza: f32,
    massimo: f32,
    campioni: f32,
    fotogramma: f32,
    // piano vicino della telecamera: distanza = vicino / profondità
    vicino: f32,
}
@group(0) @binding(0) var schermo: texture_2d<f32>;
@group(0) @binding(1) var profondita: texture_depth_2d;
@group(0) @binding(2) var<uniform> par: Parametri;

const LONTANO: f32 = 50000.0;

fn distanza_in(p: vec2<i32>) -> f32 {
    let z = textureLoad(profondita, clamp(p, vec2(0), vec2<i32>(par.interna) - 1), 0);
    return min(par.vicino / max(z, 1e-9), LONTANO);
}

// La cosa più vicina in un piccolo cerchio al centro: tra i raggi di una ruota non si mette a fuoco lo sfondo
fn a_fuoco() -> f32 {
    if par.distanza > 0.0 { return par.distanza; }
    let c = vec2<i32>(par.interna * 0.5);
    let r = max(i32(par.interna.y * 0.008), 1);
    var d = distanza_in(c);
    d = min(d, distanza_in(c + vec2(r, 0)));
    d = min(d, distanza_in(c - vec2(r, 0)));
    d = min(d, distanza_in(c + vec2(0, r)));
    d = min(d, distanza_in(c - vec2(0, r)));
    return max(d, par.focale * 3.0);
}

fn raggio(d: f32, s: f32) -> f32 {
    return min(par.forza * abs(d - s) / (d * max(s - par.focale, 0.02)), par.massimo);
}

fn puntini(pixel: vec2<f32>, fase: f32) -> f32 {
    let p = pixel + 5.588238 * ((par.fotogramma + fase) % 64.0);
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.position.xy);
    let qui = textureLoad(schermo, p, 0);
    if any(in.position.xy >= par.interna) { return qui; }
    let s = a_fuoco();
    let d0 = distanza_in(p);
    let r0 = raggio(d0, s);
    let n = i32(par.campioni);
    let giro = puntini(in.position.xy, 0.0) * 6.2831853;
    let salto = puntini(in.position.xy, 23.0);
    // il disco di ogni campione si somma dove arriva: chi è a fuoco non sbava, chi è sfocato davanti copre
    var somma = qui.rgb;
    var pesi = 1.0;
    let limite = vec2<i32>(par.interna) - 1;
    for (var i = 0; i < n; i++) {
        let q = sqrt((f32(i) + salto) / f32(n)) * par.massimo;
        let a = giro + f32(i) * 2.39996323;
        let t = p + vec2<i32>(round(vec2(cos(a), sin(a)) * q));
        if any(t < vec2(0)) || any(t > limite) { continue; }
        let d = distanza_in(t);
        var r = raggio(d, s);
        // lo sfondo sfocato non invade ciò che gli sta davanti a fuoco
        if d > d0 { r = min(r, r0 * 2.0); }
        let m = smoothstep(q - 0.7, q + 0.7, r);
        let c = min(textureLoad(schermo, t, 0).rgb, vec3(400.0));
        somma += mix(somma / pesi, c, m);
        pesi += 1.0;
    }
    return vec4(somma / pesi, qui.a);
}
