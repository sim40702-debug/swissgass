// Vetri che lasciano vedere dietro: pensiline, cabine d'attesa, tettoie. Si disegnano dopo il resto, premoltiplicati.
import package::shaders::mondo::{amb, satura, luci_accese, esposizione, rumore4, aria};
import package::shaders::luce::{Punto, punto_nuovo, illumina};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = s.ng;
    // aloni e polvere: un poco di velo, più in basso
    let sporco = rumore4(in.uv * 0.35).x * rumore4(in.uv * 1.7 + 0.3).y;
    let bordo = min(1.0, sporco * 0.5 + 0.02);
    s.colore = in.color.rgb * vec3(0.55, 0.6, 0.58);
    s.ruvido = 0.05;
    s.riflettanza = 0.5;
    let velo = 0.05 + 0.09 * bordo;
    var r = s;
    r.colore = vec3(0.0);
    // solo i riflessi, più il velo di polvere illuminato
    let riflessi = illumina(r);
    s.riflettanza = 0.0;
    s.ruvido = 1.0;
    let polvere = illumina(s) * velo;
    let nv = satura(dot(s.ng, s.v));
    let f = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
    let copre = satura(velo + f * 0.9);
    let c = min(aria(riflessi + polvere, s.p), vec3(300.0));
    return vec4(c, copre);
}
