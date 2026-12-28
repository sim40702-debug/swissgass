// Contagiri ad arco: fondo scuro tondo, traccia, parte piena, zona rossa.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Quadrante {
    // giri 0-1, inizio della zona rossa 0-1, opacità, luce del limitatore 0-1
    a: vec4<f32>,
    chiaro: vec4<f32>,
    rosso: vec4<f32>,
}
@group(1) @binding(0) var<uniform> q: Quadrante;

const PI: f32 = 3.14159265;
// l'arco è aperto in basso: 250 gradi in tutto
const META: f32 = 2.18166;

fn sopra(sotto: vec4<f32>, c: vec4<f32>) -> vec4<f32> {
    let a = c.a + sotto.a * (1.0 - c.a);
    return vec4((c.rgb * c.a + sotto.rgb * sotto.a * (1.0 - c.a)) / max(a, 1e-4), a);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let lato = in.size.x;
    let p = (in.uv - 0.5) * lato;
    let r = length(p);
    let raggio = lato * 0.5;
    // fondo: più scuro al centro, sfuma al bordo
    var c = vec4(0.003, 0.004, 0.006, 0.92 * (1.0 - smoothstep(raggio - 1.5, raggio, r)));

    // angolo dall'alto, in senso orario: -PI..PI
    let ang = atan2(p.x, -p.y);
    let parte = (ang + META) / (2.0 * META);
    let spesso = max(raggio * 0.075, 2.0);
    let centro = raggio * 0.90 - spesso;
    // distanza dall'arco, con le punte tonde
    let fine = vec2(sin(META), -cos(META)) * centro;
    var d = abs(r - centro) - spesso * 0.5;
    if abs(ang) > META {
        d = length(vec2(abs(p.x), p.y) - fine) - spesso * 0.5;
    }
    let dentro = 1.0 - smoothstep(-0.6, 0.6, d);
    if dentro > 0.0 {
        let zona = smoothstep(q.a.y - 0.002, q.a.y + 0.002, parte);
        let spenta = mix(vec4(1.0, 1.0, 1.0, 0.10), vec4(q.rosso.rgb, 0.38), zona);
        c = sopra(c, vec4(spenta.rgb, spenta.a * dentro));
        // parte piena: il bordo in avanti è netto ma non scalettato
        let punto = 1.0 / (2.0 * META * centro);
        let pieno = 1.0 - smoothstep(q.a.x - punto * 0.7, q.a.x + punto * 0.7, parte);
        let acceso = mix(q.chiaro, q.rosso, max(zona, q.a.w));
        c = sopra(c, vec4(acceso.rgb, pieno * dentro * step(0.002, q.a.x)));
    }
    return vec4(c.rgb, c.a * q.a.z);
}
