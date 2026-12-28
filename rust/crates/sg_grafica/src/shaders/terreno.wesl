// Il terreno.
import package::shaders::mondo::{amb, satura, quota};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::{Materia, leggi, mescola_altezza};
import package::shaders::suolo::{materia_suolo, quanta_neve, strati, NEVE};
import package::shaders::livelli::trasforma;
import bevy_pbr::render::{
    mesh_functions, forward_io::{Vertex, VertexOutput, decompress_vertex}, mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var o: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let m = mesh_functions::get_world_from_local(v_in.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0));
    p.y += trasforma(p.xyz, v.uv, mesh_functions::get_tag(v_in.instance_index));
    o.world_position = p;
    o.position = position_world_to_clip(p.xyz);
    o.world_normal = v.normal;
    o.uv = v.uv;
    return o;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let m = p.xz + amb.origine.xz;
    let y = quota(p);
    let d = distance(p, view.world_position);
    let ng = normalize(in.world_normal);
    var t = materia_suolo(p, m, ng, y, d);
    let neve = quanta_neve(m, ng, y);
    if neve > 0.01 {
        var b = leggi(NEVE, m * strati[NEVE].x);
        b.colore = mix(b.colore, vec3(0.82, 0.85, 0.9), 0.6);
        t = mescola_altezza(t, b, neve, 0.3);
    }
    var s = punto_nuovo();
    s.p = p;
    s.v = normalize(view.world_position - p);
    s.pixel = in.position;
    s.ng = ng;
    // terna orizzontale: u verso est, v verso sud
    let tu = normalize(vec3(1.0, 0.0, 0.0) - ng * ng.x);
    let tv = cross(ng, tu) * -1.0;
    s.n = normalize(tu * t.n.x + tv * t.n.y + ng * t.n.z);
    s.colore = t.colore;
    s.ruvido = max(t.ruvido, 0.55);
    s.riflettanza = 0.35;
    s.ao = t.ao;
    bagna(&s, amb.suolo.x * 0.75 * (1.0 - neve), 0.75);
    return colore_finale(s);
}
