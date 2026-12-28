// Minimappa rotonda: la mappa disegnata una volta si gira e si sposta qui, senza ridisegnarla.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Mini {
    // centro del veicolo nell'immagine (uv), raggio visibile (uv), giro della mappa
    a: vec4<f32>,
    // giro della freccia, opacità, 1 se l'immagine c'è, libero
    b: vec4<f32>,
    fondo: vec4<f32>,
    freccia: vec4<f32>,
}
@group(1) @binding(0) var<uniform> m: Mini;
@group(1) @binding(1) var mappa: texture_2d<f32>;
@group(1) @binding(2) var camp: sampler;

fn gira(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2(c * p.x + s * p.y, -s * p.x + c * p.y);
}
fn lato(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let e = b - a;
    return ((p.x - a.x) * e.y - (p.y - a.y) * e.x) / length(e);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let largo = in.size.x;
    let p = (in.uv - 0.5) * largo;
    let r = length(p);
    let raggio = largo * 0.5;
    let q = gira(p / raggio, m.a.w);
    let uv = m.a.xy + q * m.a.z;
    // il campione va letto comunque: le derivate non vogliono salti
    let letto = textureSample(mappa, camp, uv);
    var c = m.fondo.rgb;
    let nei_limiti = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0) * m.b.z;
    c = mix(c, letto.rgb, letto.a * nei_limiti);
    // i bordi un poco più scuri: l'occhio va al centro
    c *= 1.0 - 0.28 * smoothstep(0.55, 1.0, r / raggio);

    // freccia del veicolo, sempre al centro
    let k = largo / 176.0;
    let f = gira(p, m.b.x) / k;
    // cono di vista davanti al veicolo: chiaro vicino, svanisce verso il bordo
    let lungo = length(f) / 88.0;
    let largo_cono = atan2(abs(f.x), -f.y);
    let cono = (1.0 - smoothstep(0.50, 0.56, largo_cono)) * (1.0 - smoothstep(0.1, 0.72, lungo));
    c = mix(c, m.freccia.rgb, cono * 0.42);
    // metà destra della freccia, l'altra è uguale allo specchio
    let s = vec2(abs(f.x), f.y);
    let punta = vec2(0.0, -11.0);
    let ala = vec2(8.0, 9.0);
    let coda = vec2(0.0, 5.0);
    let dist = max(lato(s, punta, ala), lato(s, ala, coda)) * k;
    c = mix(c, vec3(1.0), 1.0 - smoothstep(1.6 * k, 1.6 * k + 1.2, dist));
    c = mix(c, m.freccia.rgb, 1.0 - smoothstep(-0.6, 0.6, dist));

    // cerchio chiaro sottile
    let spesso = max(2.0 * k, 1.5);
    let anello = 1.0 - smoothstep(spesso * 0.5 - 0.6, spesso * 0.5 + 0.6, abs(r - (raggio - spesso)));
    c = mix(c, vec3(0.93, 0.95, 0.98), anello * 0.9);
    let opaco = 1.0 - smoothstep(raggio - 1.2, raggio, r);
    return vec4(c, opaco * m.b.y);
}
