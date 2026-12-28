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
    // 1 = immagine ferma: i 64 fotogrammi insieme fanno una spirale fitta, uguale per tutti i punti
    fermo: f32,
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

const PI: f32 = 3.14159265;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.position.xy);
    let qui = textureLoad(schermo, p, 0);
    if any(in.position.xy >= par.interna) { return qui; }
    let s = a_fuoco();
    let d0 = distanza_in(p);
    let r0 = raggio(d0, s);
    let giro = puntini(in.position.xy, 0.0) * 2.0 * PI;
    let salto = puntini(in.position.xy, 23.0);
    // dietro il fuoco i dischi non superano questo; davanti sì: si cerca se c'è qualcosa di vicino
    var largo = min(par.forza / max(s - par.focale, 0.02), par.massimo);
    for (var i = 0; i < 10; i++) {
        let a = giro + f32(i) * 2.39996323;
        let q = (f32(i) + salto) * 0.1 * par.massimo;
        if raggio(distanza_in(p + vec2<i32>(vec2(cos(a), sin(a)) * q)), s) > max(largo, q) { largo = par.massimo; break; }
    }
    if largo < 0.6 { return qui; }
    let fermo = par.fermo > 0.5;
    // da fermi: abbastanza perché 64 fotogrammi di quadretti da 2×2 punti coprano tutto il disco
    var n = i32(par.campioni);
    if fermo { n = clamp(i32(PI * largo * largo * 1.4 / 256.0) + 1, 12, n); }
    // Due strati: chi sta davanti copre secondo quanto disco arriva qui, gli altri si mediano.
    // Ogni punto sfocato sparge la sua luce sull'area del suo disco.
    var peso = 1.0 / (PI * max(r0 * r0, 0.36));
    var dietro = qui.rgb * peso;
    var davanti = vec3(0.0);
    var copre = 0.0;
    let limite = vec2<i32>(par.interna) - 1;
    for (var i = 0; i < n; i++) {
        var u = (f32(i) + salto) / f32(n);
        var a = giro + f32(i) * 2.39996323;
        if fermo {
            let k = f32(i) * 64.0 + par.fotogramma;
            u = (k + 0.5) / (64.0 * f32(n));
            a = k * 2.39996323;
        }
        // in movimento più campioni vicino al centro, dove servono quasi sempre; l'area di ognuno pareggia i conti
        let q = select(u, sqrt(u), fermo) * largo;
        let area = select(2.0 * PI * q * largo, PI * largo * largo, fermo) / f32(n) * 0.25;
        let base = vec2<i32>(floor(in.position.xy + vec2(cos(a), sin(a)) * q - 0.5));
        for (var j = 0; j < 4; j++) {
            let t = base + vec2(j & 1, j >> 1u);
            if any(t < vec2(0)) || any(t > limite) || all(t == p) { continue; }
            let d = distanza_in(t);
            var r = raggio(d, s);
            // lo sfondo sfocato non invade ciò che gli sta davanti a fuoco
            if d > d0 { r = min(r, r0 * 2.0); }
            let via = length(vec2<f32>(t - p));
            let m = smoothstep(via - 0.7, via + 0.7, r) * area / (PI * max(r * r, 0.36));
            if m <= 0.0 { continue; }
            let c = min(textureLoad(schermo, t, 0).rgb, vec3(400.0)) * m;
            let avanti = clamp((d0 - d) / (d0 * 0.1), 0.0, 1.0);
            davanti += c * avanti;
            copre += m * avanti;
            dietro += c * (1.0 - avanti);
            peso += m * (1.0 - avanti);
        }
    }
    let c = mix(dietro / peso, davanti / max(copre, 1e-6), min(copre, 1.0));
    return vec4(c, qui.a);
}
