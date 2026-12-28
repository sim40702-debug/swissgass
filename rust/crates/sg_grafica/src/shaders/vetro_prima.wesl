// Come case_prima.wesl per vetri e insegne: le lettere staccate non hanno fondo.
import package::shaders::case::resta;
import package::shaders::case_prima::Fuori;
import package::shaders::vetro_tavola::fuori_lettera;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::prepass::bindings::previous_view_uniforms;

@if(MOTION_VECTOR_PREPASS)
struct Colori { @location(1) moto: vec2<f32> }

@if(MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Fuori) -> Colori {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    if !resta(in.position.xy, in.sfuma) || fuori_lettera(in.uv, in.dati, dx, dy, in.position.xy) { discard; }
    var o: Colori;
    let a = view.unjittered_clip_from_world * in.p;
    let b = previous_view_uniforms.unjittered_clip_from_world * in.prima;
    o.moto = (a.xy / a.w - b.xy / b.w) * vec2(0.5, -0.5);
    return o;
}

@if(!MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Fuori) {}
