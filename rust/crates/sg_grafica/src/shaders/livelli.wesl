// Passaggio dolce tra i livelli di dettaglio del terreno.
import package::shaders::mondo::satura;
import bevy_pbr::render::mesh_view_bindings::view;

/// Quanto alzare il vertice. uv.x = differenza di quota verso il livello grossolano, tag = distanza (m) a cui il livello finisce.
fn trasforma(p: vec3<f32>, uv: vec2<f32>, tag: u32) -> f32 {
    if tag == 0u { return 0.0; }
    let fine = f32(tag);
    let c = p.xz - view.lod_view_world_position.xz;
    let d = max(abs(c.x), abs(c.y));
    return uv.x * smoothstep(fine * 0.72, fine * 0.98, d);
}
