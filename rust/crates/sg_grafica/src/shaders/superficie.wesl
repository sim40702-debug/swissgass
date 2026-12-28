// Superficie generica del mondo.
import package::shaders::mondo::{amb, satura, quota, rumore4, notte};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::{leggi, leggi_vario, terna};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    let strato = i32(in.uv_b.x + 0.5);
    let dati = strati[strato];
    let uv = in.uv * dati.x;
    let m = leggi(strato, uv);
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
    return colore_finale(s);
}
