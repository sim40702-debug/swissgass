// Livello più piccolo della cupola: media di quattro punti.
@group(0) @binding(0) var da: texture_2d<f32>;
@group(0) @binding(1) var verso: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn principale(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy) * 2;
    let c = textureLoad(da, p, 0) + textureLoad(da, p + vec2(1, 0), 0)
        + textureLoad(da, p + vec2(0, 1), 0) + textureLoad(da, p + vec2(1, 1), 0);
    textureStore(verso, vec2<i32>(id.xy), c * 0.25);
}
