// Passata di profondità e ombre di veicoli, persone e uccelli: stessa posa di vita.wesl.
import package::shaders::vita_posa::muovi;
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var o: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let q = muovi(v.position, vec3(0.0, 1.0, 0.0), v.uv_b, mesh_functions::get_tag(v_in.instance_index));
    let m = mesh_functions::get_world_from_local(v_in.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(m, vec4(q.p, 1.0));
    o.world_position = p;
    o.position = position_world_to_clip(p.xyz);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        o.unclipped_depth = o.position.z;
        o.position.z = min(o.position.z, 1.0);
    }
    @if(VERTEX_UVS_A)
    o.uv = v.uv;
    @if(VERTEX_UVS_B)
    o.uv_b = v.uv_b;
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    o.world_normal = v.normal;
    @if(VERTEX_COLORS)
    o.color = v.color;
    @if(MOTION_VECTOR_PREPASS) {
        let prima = mesh_functions::get_previous_world_from_local(v_in.instance_index);
        o.previous_world_position = mesh_functions::mesh_position_local_to_world(prima, vec4(q.p, 1.0));
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    o.instance_index = v_in.instance_index;
    return o;
}
