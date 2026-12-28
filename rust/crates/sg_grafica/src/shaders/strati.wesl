// Lettura della libreria dei materiali.
import package::shaders::mondo::{mat_colore, mat_rilievo, ripeti, satura, rumore4};
import bevy_pbr::render::mesh_view_bindings::view;

struct Materia {
    colore: vec3<f32>,
    altezza: f32,
    /// normale nello spazio della superficie (x lungo u, y lungo v)
    n: vec3<f32>,
    ruvido: f32,
    ao: f32,
}

fn leggi(strato: i32, uv: vec2<f32>) -> Materia {
    let c = textureSampleBias(mat_colore, ripeti, uv, strato, view.mip_bias);
    let r = textureSampleBias(mat_rilievo, ripeti, uv, strato, view.mip_bias);
    var m: Materia;
    m.colore = c.rgb;
    m.altezza = c.a;
    let xy = r.xy * 2.0 - 1.0;
    m.n = vec3(xy, sqrt(max(1.0 - dot(xy, xy), 0.02)));
    m.ruvido = r.z;
    m.ao = r.w;
    return m;
}

/// Come `leggi`, ma con le derivate date: serve dove l'uv salta.
fn leggi_grad(strato: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Materia {
    let k = exp2(view.mip_bias);
    let c = textureSampleGrad(mat_colore, ripeti, uv, strato, dx * k, dy * k);
    let r = textureSampleGrad(mat_rilievo, ripeti, uv, strato, dx * k, dy * k);
    var m: Materia;
    m.colore = c.rgb;
    m.altezza = c.a;
    let xy = r.xy * 2.0 - 1.0;
    m.n = vec3(xy, sqrt(max(1.0 - dot(xy, xy), 0.02)));
    m.ruvido = r.z;
    m.ao = r.w;
    return m;
}

fn mescola(a: Materia, b: Materia, t: f32) -> Materia {
    var m: Materia;
    m.colore = mix(a.colore, b.colore, t);
    m.altezza = mix(a.altezza, b.altezza, t);
    m.n = normalize(mix(a.n, b.n, t));
    m.ruvido = mix(a.ruvido, b.ruvido, t);
    m.ao = mix(a.ao, b.ao, t);
    return m;
}

/// Miscela guidata dalle altezze: l'erba cresce tra i sassi, non li sfuma.
fn mescola_altezza(a: Materia, b: Materia, t: f32, netto: f32) -> Materia {
    let ha = a.altezza + (1.0 - t) * 1.0;
    let hb = b.altezza + t * 1.0;
    let soglia = max(ha, hb) - netto;
    let wa = max(ha - soglia, 0.0);
    let wb = max(hb - soglia, 0.0);
    return mescola(a, b, wb / max(wa + wb, 1e-4));
}

/// La stessa immagine letta due volte, girata e spostata, con una macchia di rumore a scegliere: niente ripetizioni visibili.
fn leggi_vario(strato: i32, uv: vec2<f32>, seme: vec2<f32>) -> Materia {
    let a = leggi(strato, uv);
    let r = vec2(uv.x * 0.7986 - uv.y * 0.6018, uv.x * 0.6018 + uv.y * 0.7986) * 0.83 + vec2(0.37, 0.71);
    var b = leggi(strato, r);
    b.n = vec3(b.n.x * 0.7986 + b.n.y * 0.6018, -b.n.x * 0.6018 + b.n.y * 0.7986, b.n.z);
    let t = smoothstep(0.38, 0.62, rumore4(seme).x);
    return mescola_altezza(a, b, t, 0.35);
}

/// Terna (u, v) attorno a una normale, dalle derivate di posizione e uv.
fn terna(n: vec3<f32>, p: vec3<f32>, uv: vec2<f32>) -> mat3x3<f32> {
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let du1 = dpdx(uv);
    let du2 = dpdy(uv);
    let dp2p = cross(dp2, n);
    let dp1p = cross(n, dp1);
    let t = dp2p * du1.x + dp1p * du2.x;
    let b = dp2p * du1.y + dp1p * du2.y;
    let k = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-12));
    return mat3x3<f32>(t * k, b * k, n);
}
