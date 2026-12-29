// Il chiarore delle lampade nell'aria: un quadrato rivolto a chi guarda, sommato al resto.
//
// La luce diffusa da una nebbia uniforme lungo lo sguardo che passa a distanza h da una lampada di I candele è circa
// densità × I / (4 h). Con l'aria pulita non c'è niente da vedere e il quadrato si chiude (nessun pixel).
// Vertici: posizione = la lampada (uguale per i quattro), normale.xy = angolo del quadrato,
// colore = rgb x centinaia di candele, uv_b.y = luce di semaforo (0-4) oppure -1 = lampione.
import package::shaders::mondo::{amb, satura, quota, luci_accese, esposizione, aria};
import package::shaders::arredo_ciclo::accesa;
import bevy_pbr::render::{
    mesh_functions, forward_io::{Vertex, decompress_vertex}, mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

const RAGGIO: f32 = 5.0;

struct Fuori {
    @builtin(position) position: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) luce: vec3<f32>,
    @location(2) p: vec3<f32>,
}

@vertex
fn vertex(v_in: Vertex) -> Fuori {
    let v = decompress_vertex(v_in, v_in.instance_index);
    let mat = mesh_functions::get_world_from_local(v_in.instance_index);
    let c = mesh_functions::mesh_position_local_to_world(mat, vec4(v.position, 1.0)).xyz;
    var o: Fuori;
    let y = max(quota(c) - amb.bruma.z - amb.luogo.w, 0.0);
    // nebbia e pioggia; l'aria limpida non conta
    let densita = max(amb.bruma.x * exp(-y / amb.bruma.y) + amb.sh[4].w * 0.0012 - 0.0004, 0.0);
    var forza = densita * 100.0 * esposizione();
    let luce = i32(round(v.uv_b.y));
    if luce < 0 {
        forza *= luci_accese();
    } else if !accesa(luce, f32(mesh_functions::get_tag(v_in.instance_index) >> 16u) / 65535.0) {
        forza = 0.0;
    }
    let verso = view.world_position - c;
    let d = length(verso);
    // le lampade vicine sono luci vere e il loro alone lo fa `foschia.wesl`: qui si comincia dove quelle finiscono
    if luce < 0 { forza *= smoothstep(55.0, 85.0, d); } else { forza *= smoothstep(38.0, 55.0, d); }
    forza *= smoothstep(420.0, 250.0, d);
    let e = v.color.rgb * forza * 0.25;
    let r = select(RAGGIO, 0.0, max(e.r, max(e.g, e.b)) < 0.0015);
    let destra = view.world_from_view[0].xyz;
    let su = view.world_from_view[1].xyz;
    // un poco verso chi guarda: il palo non taglia il chiarore
    let p = c + verso / max(d, 0.1) * min(0.6, d * 0.3) + (destra * v.uv.x + su * v.uv.y) * r;
    o.position = position_world_to_clip(p);
    o.q = v.uv;
    o.luce = e;
    o.p = p;
    return o;
}

@fragment
fn fragment(in: Fuori) -> @location(0) vec4<f32> {
    let h = length(in.q);
    if h >= 1.0 { discard; }
    let f = (1.0 / max(h * RAGGIO, 0.12) - 1.0 / RAGGIO) * (1.0 - h);
    let passa = exp(-amb.bruma.x * distance(in.p, view.world_position));
    return vec4(in.luce * f * passa, 0.0);
}
