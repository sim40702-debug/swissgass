// Lettura della tavola delle insegne.
import package::shaders::mondo::fermo;
import package::shaders::case::soglia;

@group(3) @binding(10) var tavola: texture_2d<f32>;

const COLONNE: f32 = 2.0;
const RIGHE: f32 = 30.0;

/// Quanto un punto dell'insegna `n` è dentro una lettera (0-1). uv.y verso l'alto.
fn lettera(n: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let c = vec2(f32(n % 2u), f32(n / 2u));
    let k = vec2(1.0 / COLONNE, 1.0 / RIGHE);
    let q = (c + vec2(clamp(uv.x, 0.004, 0.996), clamp(1.0 - uv.y, 0.02, 0.98))) * k;
    return textureSampleGrad(tavola, fermo, q, dx * k, dy * k).r;
}

/// Le insegne a lettere staccate lasciano vedere il muro.
fn fuori_lettera(uv: vec2<f32>, dati: vec4<u32>, dx: vec2<f32>, dy: vec2<f32>, pixel: vec2<f32>) -> bool {
    if dati.x != 10u || dati.z == 0u { return false; }
    return lettera(dati.y, uv, dx, dy) < mix(0.12, 0.88, soglia(pixel, 31.0));
}
