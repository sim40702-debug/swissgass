// Passata di profondità delle case (telecamera e ombre). Nelle ombre c'è solo il vertice: niente materiale lì.
import package::shaders::case::{Entra, metti, resta, rada};
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view};
import bevy_pbr::prepass::bindings::previous_view_uniforms;

struct Fuori {
    @builtin(position) position: vec4<f32>,
    @location(0) p: vec4<f32>,
    @location(1) prima: vec4<f32>,
    @location(2) @interpolate(flat) dati: vec4<u32>,
    @location(3) @interpolate(flat) extra: vec4<u32>,
    @location(4) @interpolate(flat) sfuma: vec2<f32>,
    @location(5) uv: vec2<f32>,
}

@vertex
fn vertex(v: Entra) -> Fuori {
    var o: Fuori;
    let q = metti(v);
    o.position = q.clip;
    o.p = vec4(q.p, 1.0);
    @if(MOTION_VECTOR_PREPASS)
    o.prima = mesh_functions::mesh_position_local_to_world(mesh_functions::get_previous_world_from_local(v.istanza), vec4(v.posizione, 1.0)) - vec4(0.0, q.giu, 0.0, 0.0);
    @else
    o.prima = o.p;
    o.dati = v.dati;
    o.extra = v.extra;
    o.sfuma = q.sfuma;
    o.uv = v.uv;
    return o;
}

@if(MOTION_VECTOR_PREPASS)
struct Colori { @location(1) moto: vec2<f32> }

@if(MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Fuori) -> Colori {
    if !resta(in.position.xy, in.sfuma) || !rada(in.position.xy, in.dati, in.extra) { discard; }
    var o: Colori;
    let a = view.unjittered_clip_from_world * in.p;
    let b = previous_view_uniforms.unjittered_clip_from_world * in.prima;
    o.moto = (a.xy / a.w - b.xy / b.w) * vec2(0.5, -0.5);
    return o;
}

@if(!MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Fuori) {}
