// Passata di profondità del terreno: stessi vertici di terreno.wesl.
import package::shaders::livelli::trasforma;
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var o: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let m = mesh_functions::get_world_from_local(v_in.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0));
    let su = trasforma(p.xyz, v.uv, mesh_functions::get_tag(v_in.instance_index));
    p.y += su;
    o.world_position = p;
    o.position = position_world_to_clip(p.xyz);
    @if(VERTEX_UVS_A)
    o.uv = v.uv;
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    o.world_normal = v.normal;
    @if(MOTION_VECTOR_PREPASS) {
        let q = mesh_functions::get_previous_world_from_local(v_in.instance_index);
        o.previous_world_position = mesh_functions::mesh_position_local_to_world(q, vec4(v.position, 1.0)) + vec4(0.0, su, 0.0, 0.0);
    }
    return o;
}
