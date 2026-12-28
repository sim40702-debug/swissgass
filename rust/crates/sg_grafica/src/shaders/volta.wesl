// La volta del cielo.
import package::shaders::mondo::{amb, cielo_con_nuvole, verso_cupola, tab_nuvole, fermo, satura, caso1, aria, notte, PI, rumore4_livello};
import bevy_pbr::render::mesh_view_bindings::view;

struct V { @builtin(position) p: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex
fn vertex(@location(0) p: vec3<f32>) -> V {
    var o: V;
    o.p = vec4(p.xy, 0.0, 1.0);
    o.ndc = p.xy;
    return o;
}

fn stelle(d: vec3<f32>) -> vec3<f32> {
    // il cielo gira con le ore attorno alla stella polare
    let a = amb.sh[8].w;
    let polo = vec3(0.0, 0.7214, -0.6925);
    let c = cos(a);
    let s = sin(a);
    let q = d * c + cross(polo, d) * s + polo * dot(polo, d) * (1.0 - c);
    var ris = vec3(0.0);
    // due griglie sulla faccia del cubo più vicina: poche stelle forti, molte deboli
    let m = abs(q);
    var uv: vec2<f32>;
    var faccia = 0u;
    if m.x > m.y && m.x > m.z { uv = q.yz / m.x; faccia = select(0u, 1u, q.x < 0.0); }
    else if m.y > m.z { uv = q.xz / m.y; faccia = select(2u, 3u, q.y < 0.0); }
    else { uv = q.xy / m.z; faccia = select(4u, 5u, q.z < 0.0); }
    let pixel = 1.0 / (view.clip_from_view[1][1] * view.main_pass_viewport.w * 0.5);
    for (var k = 0u; k < 2u; k++) {
        let n = select(17.0, 60.0, k == 1u);
        let g = uv * n;
        let cella = floor(g);
        let seme = u32(i32(cella.x) + 512) * 7919u + u32(i32(cella.y) + 512) * 104729u + faccia * 15485863u + k * 31u;
        let cx = caso1(seme);
        let cy = caso1(seme + 1u);
        let forza = caso1(seme + 2u);
        let dove = (cella + 0.15 + 0.7 * vec2(cx, cy) - g) / n;
        let r = length(dove) / pixel;
        // come nel cielo vero: per ogni stella forte ce ne sono molte sempre più deboli
        let mag = min(0.0045 / pow(1.0 - forza + 0.001, 1.05), 1.8);
        let tinta = mix(vec3(1.0, 0.82, 0.66), vec3(0.72, 0.84, 1.0), caso1(seme + 3u));
        ris += tinta * mag * exp(-r * r * 3.4) * select(1.7, 0.6, k == 1u);
    }
    // via lattea: una fascia di stelle che non si distinguono
    let asse = normalize(vec3(0.45, 0.32, 0.83));
    let b = dot(q, asse);
    let fascia = exp(-b * b * 22.0);
    let u2 = vec2(atan2(q.x, q.z), b) * vec2(0.6, 1.4);
    let grumi = rumore4_livello(u2 * 0.35, 0.0).x * rumore4_livello(u2 * 1.3 + 0.3, 0.0).y;
    let scuro = smoothstep(0.35, 0.75, rumore4_livello(u2 * 0.7 + 0.6, 0.0).x) * exp(-b * b * 120.0);
    ris += vec3(0.62, 0.68, 0.85) * fascia * (0.25 + grumi * 1.5) * (1.0 - 0.75 * scuro) * 0.012;
    return ris * smoothstep(-0.02, 0.18, d.y);
}

@fragment
fn fragment(in: V) -> @location(0) vec4<f32> {
    let vista = view.view_from_clip * vec4(in.ndc, 0.5, 1.0);
    let d = normalize((view.world_from_view * vec4(vista.xyz / vista.w, 0.0)).xyz);
    var c = cielo_con_nuvole(d, 0.8);
    var passa = 1.0;
    if d.y > 0.0 { passa = textureSampleLevel(tab_nuvole, fermo, verso_cupola(d), 0.8).a; }
    // disco del sole, con il bordo più scuro del centro
    let cs = dot(d, amb.sole_vero.xyz);
    let ang = acos(clamp(cs, -1.0, 1.0));
    let raggio = amb.sole_vero.w;
    if ang < raggio * 3.0 && amb.sole_vero.y > -0.02 {
        let r = ang / raggio;
        let bordo = sqrt(max(1.0 - r * r, 0.0));
        let disco = smoothstep(1.06, 0.94, r) * (0.4 + 0.6 * bordo);
        c += amb.luce.rgb / (PI * raggio * raggio) * disco * passa * smoothstep(-0.003, 0.004, d.y) * 0.02;
    }
    if notte() > 0.3 {
        // luna piena con i mari
        let l = amb.luce_dir.xyz;
        let cl = dot(d, l);
        let rl = 0.0062;
        if cl > 0.9999 && amb.sole_vero.y < -0.02 {
            let dx = normalize(cross(vec3(0.0, 1.0, 0.0), l));
            let dy = cross(l, dx);
            let q = vec2(dot(d, dx), dot(d, dy)) / rl;
            let r2 = dot(q, q);
            let disco = smoothstep(1.05, 0.95, sqrt(r2));
            let mari = 1.0 - 0.45 * smoothstep(0.45, 0.62, rumore4_livello(q * 0.11 + 0.37, 0.0).x);
            c = mix(c, vec3(1.0, 0.97, 0.9) * mari * 1.7, disco * passa);
        }
        let alone = pow(max(cl, 0.0), 900.0) * 0.05 + pow(max(cl, 0.0), 60.0) * 0.006;
        c += vec3(0.8, 0.88, 1.0) * alone * smoothstep(-0.02, -0.12, amb.sole_vero.y) * (0.4 + 0.6 * passa);
        if amb.cielo.w > 0.0 { c += stelle(d) * amb.cielo.w * passa * 3.0; }
    }
    // la bruma bassa copre anche il cielo vicino all'orizzonte
    let lontano = view.world_position + d * 30000.0;
    if d.y < 0.35 { 
        let velato = aria(c, view.world_position + d * mix(9000.0, 30000.0, satura(d.y * 3.0)));
        c = mix(c, velato, satura(amb.bruma.x * 260.0 + amb.origine.w * 0.4) * satura((0.35 - d.y) * 5.0));
    }
    return vec4(min(c, vec3(900.0)), 1.0);
}
