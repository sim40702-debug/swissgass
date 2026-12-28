// Fumo, polvere, spruzzi, scintille, fiamme.
import package::shaders::mondo::{amb, satura, rumore4_livello, esposizione, aria};
import package::shaders::luce::{luce_in_aria};
import bevy_pbr::render::{
    mesh_view_bindings as vb, mesh_view_bindings::view,
    view_transformations::{position_world_to_clip, depth_ndc_to_view_z},
};

struct Particella { posto: vec4<f32>, colore: vec4<f32>, altro: vec4<f32>, velocita: vec4<f32> }
struct Effetti { velocita: vec4<f32>, altro: vec4<f32>, lista: array<Particella> }
@group(3) @binding(10) var<storage, read> effetti: Effetti;

struct Esce {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) luce: vec3<f32>,
    @location(2) lontano: f32,
    @location(3) @interpolate(flat) id: u32,
}

@vertex
fn vertex(@location(0) q: vec3<f32>) -> Esce {
    var o: Esce;
    o.clip = vec4(0.0, 0.0, -1.0, 1.0);
    let id = u32(q.x + 0.5);
    if q.x + 0.5 >= effetti.altro.x { return o; }
    let c = effetti.lista[id];
    let genere = u32(c.altro.x + 0.5);
    let verso = c.posto.xyz - view.world_position;
    let d = length(verso);
    if d < 0.2 { return o; }
    let dir = verso / d;
    var x = view.world_from_view[0].xyz;
    var y = view.world_from_view[1].xyz;
    var largo = c.posto.w;
    var alto = c.posto.w;
    if genere == 2u || genere == 1u || genere == 4u {
        // allungate dal movimento
        let m = (c.velocita.xyz - effetti.velocita.xyz) / 90.0;
        let l = m - dir * dot(m, dir);
        let ll = length(l);
        if ll > 1e-4 {
            y = l / ll;
            x = normalize(cross(y, dir));
            alto += min(ll * 0.5, 0.6) * select(1.0, 0.5, genere == 1u);
        }
    } else {
        let a = c.altro.y;
        let xx = x * cos(a) + y * sin(a);
        y = y * cos(a) - x * sin(a);
        x = xx;
    }
    let p = c.posto.xyz + x * q.y * largo + y * q.z * alto;
    o.clip = position_world_to_clip(p);
    o.uv = q.yz;
    o.id = id;
    o.lontano = -(view.view_from_world * vec4(p, 1.0)).z;
    // un po' di volume: la parte alta prende più luce
    let su = 0.82 + 0.36 * (x.y * q.y + y.y * q.z);
    o.luce = luce_in_aria(p, -dir, select(0.7, 1.4, genere == 1u)) * su;
    return o;
}

@fragment
fn fragment(i: Esce) -> @location(0) vec4<f32> {
    let c = effetti.lista[i.id];
    let genere = u32(c.altro.x + 0.5);
    let e = c.altro.z;
    let r = length(i.uv);
    if r > 1.0 { discard; }
    var a = c.colore.a;
    var col = c.colore.rgb * i.luce;
    if genere == 0u {
        let g = i.uv * (0.15 - e * 0.05) + vec2(c.altro.y * 0.31, c.altro.y * 0.17);
        let n = rumore4_livello(g, 0.0);
        let m = n.x * 0.6 + rumore4_livello(g * 2.9 + e * 0.12, 0.0).y * 0.4;
        a *= smoothstep(1.0, 0.15, r + (m - 0.35) * 0.9 * r) * (0.35 + m * 1.1) * (1.0 - e) * (1.0 - e) * satura(e * 12.0);
        col *= 0.88 + (m - 0.5) * 0.5;
    } else if genere == 1u {
        // nuvola di goccioline: puntini fini che si diradano
        let n = rumore4_livello(i.uv * 0.31 + c.altro.y, 0.0);
        a *= smoothstep(1.0, 0.0, r) * smoothstep(0.3 + e * 0.35, 0.75, n.z * 0.6 + n.y * 0.4) * (1.0 - e);
        col *= 1.5;
    } else if genere == 2u {
        a *= (1.0 - i.uv.x * i.uv.x) * smoothstep(1.0, 0.5, abs(i.uv.y)) * satura((1.0 - e) * 3.0);
        // il ferro rovente si raffredda: bianco, giallo, rosso
        col = mix(vec3(1.0, 0.72, 0.36), vec3(1.0, 0.2, 0.04), e) * c.altro.w * esposizione() * (1.0 - e * 0.8);
    } else if genere == 3u {
        let n = rumore4_livello(i.uv * 0.2 + vec2(c.altro.y, e * 1.7), 0.0).y;
        let f = satura(1.25 - r * 1.2 - n * 0.6);
        a *= f * f * (1.0 - e);
        col = mix(vec3(1.0, 0.25, 0.05), vec3(1.0, 0.8, 0.5), f * f) * c.altro.w * esposizione();
    } else {
        a *= smoothstep(1.0, 0.7, r) * satura((1.0 - e) * 5.0);
    }
    if genere != 2u {
        // dove tocca il suolo o un muro sfuma invece di tagliarsi
        let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(i.clip.xy), 0);
        let dietro = -depth_ndc_to_view_z(max(z, 1e-7));
        a *= satura((dietro - i.lontano) / max(c.posto.w * 0.7, 0.02));
        // davanti all'occhio si dirada
        a *= satura((i.lontano - 0.25) * 1.2);
    }
    return vec4(min(col, vec3(500.0)), satura(a));
}
