// Superficie generica del mondo.
import package::shaders::mondo::{amb, satura, quota, rumore4, luci_accese, esposizione, caso2};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::{leggi, leggi_vario, mescola, terna};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;

/// Direzione delle guide della piazza: di traverso al suo lato lungo.
fn s_piazza(p: vec2<f32>) -> vec2<f32> {
    let a = vec2(0.956, -0.292);
    return vec2(dot(p, a), dot(p, vec2(-a.y, a.x)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    let strato = i32(in.uv_b.x + 0.5);
    let dati = strati[strato];
    let uv = in.uv * dati.x;
    var m = leggi(strato, uv);
    if in.uv_b.y > 0.5 && in.uv_b.y < 1.5 {
        // Piazza Grande: ciottoli di fiume con guide di lastre di granito ogni 6 m
        let q = s_piazza(in.uv);
        let largo = 0.27;
        let px = fwidth(q.x) * 0.7;
        let d = abs(fract(q.x / 6.0) * 6.0 - 3.0) - (3.0 - largo);
        let g = smoothstep(-px - 0.01, px + 0.01, d);
        m = leggi_vario(strato, uv, in.uv / 13.0);
        m.colore *= mix(0.82, 1.14, rumore4(in.uv / 17.0).x);
        if g > 0.0 {
            var l = leggi(6, in.uv * 0.5);
            let giunto = min(abs(fract(q.y / 0.95) - 0.5) - 0.0, 1.0);
            let fuga = smoothstep(0.485, 0.497, giunto) + smoothstep(largo - 0.022, largo - 0.006, abs(fract(q.x / 6.0 + 0.5) * 6.0 - 3.0));
            l.colore *= mix(vec3(1.0), vec3(0.42, 0.4, 0.37), satura(fuga)) * mix(0.86, 1.1, caso2(vec2<i32>(floor(vec2(q.x / 6.0 + 0.5, q.y / 0.95 + 0.5)))));
            m = mescola(m, l, g);
        }
    }
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = normalize(terna(s.ng, s.p, uv) * m.n);
    s.colore = m.colore * in.color.rgb;
    s.ruvido = m.ruvido;
    s.ao = m.ao * in.color.a;
    let su = satura(s.ng.y * 2.0 - 0.6);
    bagna(&s, amb.suolo.x * mix(0.35, 1.0, su), dati.y);
    if in.uv_b.y >= 10.0 {
        // si accende con i lampioni: il parametro dice quante centinaia di cd/m2
        s.luce_propria = in.color.rgb * ((in.uv_b.y - 10.0) * 100.0 * luci_accese() * esposizione());
    }
    return colore_finale(s);
}
