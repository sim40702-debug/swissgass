// Moto, auto e piloti: metalli, vernici con trasparente, plastica, gomma, pelle.
import package::shaders::mondo::{sottoterra, amb, satura, rumore4, esposizione, mat_rilievo, ripeti};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::terna;
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

struct Dati { colore: vec4<f32>, finitura: vec4<f32>, luce: vec4<f32> }
@group(3) @binding(10) var<uniform> dati: Dati;
@group(3) @binding(11) var im_colore: texture_2d<f32>;
@group(3) @binding(12) var camp: sampler;
@group(3) @binding(13) var im_normale: texture_2d<f32>;
@group(3) @binding(14) var im_orm: texture_2d<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = s.ng;
    var ombra = 1.0;
    var uv = vec2(0.0);
    @if(VERTEX_UVS_A) { uv = in.uv; }
    var c = textureSampleBias(im_colore, camp, uv, view.mip_bias).rgb * dati.colore.rgb;
    @if(VERTEX_COLORS) { ombra = in.color.a; }
    s.colore = c;
    s.ruvido = dati.finitura.x;
    s.metallo = dati.finitura.y;
    if dati.luce.w > 0.5 {
        let o = textureSampleBias(im_orm, camp, uv, view.mip_bias);
        ombra *= o.r;
        s.ruvido *= o.g;
        s.metallo *= o.b;
    }
    if dati.finitura.w > 0.0 {
        let t = textureSampleBias(im_normale, camp, uv, view.mip_bias).xyz * 2.0 - 1.0;
        // immagini glTF: verde verso l'alto
        s.n = normalize(terna(s.ng, s.p, uv) * vec3(t.x * dati.finitura.w, -t.y * dati.finitura.w, max(t.z, 0.1)));
    }
    s.vernice = dati.finitura.z;
    s.ruvido = clamp(s.ruvido, 0.045, 1.0);
    s.ao = mix(1.0, ombra, 0.9);
    // le fessure nascondono anche i riflessi dei metalli
    s.colore *= mix(0.55, 1.0, ombra);
    s.luce_propria = dati.luce.rgb * esposizione();
    bagna(&s, amb.suolo.x * 0.7 * satura(s.ng.y * 0.7 + 0.5), 0.15);
    if amb.luogo.x > 0.0 {
        // in galleria la luce viene dalla volta e rimbalza sulle pareti chiare
        let b = amb.luogo.x * sottoterra(s.p);
        let su = 0.5 + 0.5 * s.n.y;
        let base = s.colore * (1.0 - s.metallo) + s.colore * s.metallo * 0.6 + vec3(0.03);
        s.luce_propria += base * (mix(65.0, 240.0, su * su) * 0.3183 * esposizione() * b * s.ao);
        s.ao *= 1.0 - b;
    }
    let copre = dati.colore.w;
    if copre < 0.99 {
        s.colore *= copre;
        s.ruvido = min(s.ruvido, 0.08);
        let c = colore_finale(s);
        let f = 0.04 + 0.96 * pow(1.0 - satura(dot(s.ng, s.v)), 5.0);
        return vec4(c.rgb, copre + (1.0 - copre) * f);
    }
    return colore_finale(s);
}
