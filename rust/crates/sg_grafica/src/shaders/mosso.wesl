// Sfocatura di movimento lungo i vettori già calcolati.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Parametri { interna: vec2<f32>, forza: f32, campioni: f32 }
@group(0) @binding(0) var schermo: texture_2d<f32>;
@group(0) @binding(1) var moto: texture_2d<f32>;
@group(0) @binding(2) var lineare: sampler;
@group(0) @binding(3) var<uniform> par: Parametri;

fn trema(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dim = vec2<f32>(textureDimensions(schermo));
    let qui = textureSampleLevel(schermo, lineare, in.uv, 0.0);
    // l'immagine dei movimenti è piena, ma usata solo in un angolo: si legge sfumata, se no i bordi vengono a scalini
    let scala = par.interna / vec2<f32>(textureDimensions(moto));
    var v = textureSampleLevel(moto, lineare, in.uv * scala, 0.0).xy;
    // vale il movimento più forte lì attorno: il bordo di una casa si sfuma anche sul cielo fermo, senza scalini
    let vicino = 2.0 / par.interna;
    for (var k = 0; k < 4; k++) {
        let o = vec2(f32(k & 1) * 2.0 - 1.0, f32(k >> 1u) * 2.0 - 1.0) * vicino;
        let a = textureSampleLevel(moto, lineare, clamp(in.uv + o, vec2(0.0), vec2(0.999)) * scala, 0.0).xy;
        if dot(a, a) > dot(v, v) { v = a; }
    }
    v *= par.forza;
    let lunga = length(v * dim);
    if lunga < 1.2 { return qui; }
    // mai più del 4 % dello schermo: a 200 km/h la strada deve restare leggibile
    v *= min(1.0, 0.04 * dim.y / lunga);
    let n = i32(par.campioni);
    var somma = qui.rgb;
    var pesi = 1.0;
    let t = trema(in.position.xy) - 0.5;
    for (var i = 0; i < n; i++) {
        let u = (f32(i) + 0.5 + t) / f32(n) - 0.5;
        let q = in.uv + v * u;
        if any(q < vec2(0.0)) || any(q > vec2(1.0)) { continue; }
        // chi è fermo (la moto) non si spalma sullo sfondo che corre
        let vq = length(textureSampleLevel(moto, lineare, q * scala, 0.0).xy * dim) * par.forza;
        let w = clamp(vq / max(lunga, 1.0) * 1.5, 0.08, 1.0);
        somma += min(textureSampleLevel(schermo, lineare, q, 0.0).rgb, vec3(80.0)) * w;
        pesi += w;
    }
    return vec4(somma / pesi, qui.a);
}
