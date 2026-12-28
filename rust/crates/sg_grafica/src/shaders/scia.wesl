// Scia di una barca: schiuma che si apre e svanisce. uv = (di traverso -1..1, lunghezze di barca dietro la poppa).
import package::shaders::mondo::{amb, satura, rumore4, tempo, aria};
import package::shaders::luce::luce_in_aria;
import bevy_pbr::render::{forward_io::VertexOutput, mesh_functions, mesh_view_bindings::view};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // il numero della copia è quanto va veloce, 0-255
    let forza = f32(mesh_functions::get_tag(in.instance_index) & 255u) / 255.0;
    let p = in.world_position.xyz;
    let m = p.xz + amb.origine.xz;
    let u = in.uv.x;
    let v = in.uv.y;
    let g = rumore4(m / 5.3 + tempo() * 0.013);
    let h = rumore4(m / 1.7 - tempo() * 0.02);
    // due baffi che si aprono e la striscia delle eliche in mezzo
    let baffo = smoothstep(0.20, 0.0, abs(abs(u) - 0.80)) * smoothstep(-0.45, 0.0, v) * smoothstep(4.6, 0.6, v);
    let mezzo = smoothstep(0.42, 0.10, abs(u)) * smoothstep(0.38, 0.5, v) * smoothstep(4.8, 0.7, v);
    let grana = smoothstep(0.42, 0.75, g.y * 0.6 + h.z * 0.5 + (baffo + mezzo) * 0.18);
    let a = satura((baffo * 0.55 + mezzo * 0.75) * (0.25 + 0.95 * grana)) * forza;
    let luce = luce_in_aria(p, normalize(view.world_position - p), 0.0);
    let c = aria(vec3(0.75, 0.80, 0.82) * luce, p) * a;
    return vec4(c, a);
}
