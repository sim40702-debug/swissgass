// Veicoli del traffico, persone, uccelli, barche: un materiale solo per tutti, con colori e luci di ogni copia nel suo
// numero. `uv_b.y` dice che cosa è la superficie (gli stessi numeri di strumenti/vita/base.py).
import package::shaders::mondo::{amb, satura, tempo, luci_accese, esposizione, sottoterra, rumore4};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::vita_posa::{muovi, tavola, e_vivo};
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex}, mesh_functions, mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var o: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let q = muovi(v.position, v.normal, v.uv_b, mesh_functions::get_tag(v_in.instance_index));
    let m = mesh_functions::get_world_from_local(v_in.instance_index);
    o.world_position = mesh_functions::mesh_position_local_to_world(m, vec4(q.p, 1.0));
    o.position = position_world_to_clip(o.world_position.xyz);
    o.world_normal = mesh_functions::mesh_normal_local_to_world(q.n, v_in.instance_index);
    o.uv = v.uv;
    o.uv_b = v.uv_b;
    // salvati con la radice: nel buio servono più toni
    o.color = v.color * v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    o.instance_index = v_in.instance_index;
    return o;
}

fn carnagione(k: u32) -> vec3<f32> {
    return mix(vec3(0.62, 0.36, 0.25), vec3(0.16, 0.08, 0.05), pow(f32(k & 7u) / 7.0, 2.5));
}
fn chioma(k: u32) -> vec3<f32> {
    let j = (k * 5u + 2u) & 7u;
    if j < 3u { return vec3(0.018, 0.012, 0.010); }
    if j < 5u { return vec3(0.075, 0.040, 0.022); }
    if j < 6u { return vec3(0.33, 0.21, 0.10); }
    return vec3(0.40, 0.39, 0.38);
}

/// Dentro l'autobus: `o` = punto sul vetro (lungo il bus, quota, di traverso), `d` = dove va lo sguardo. Rende la luce.
fn abitacolo(o: vec3<f32>, d0: vec3<f32>) -> vec3<f32> {
    let d = select(d0, vec3(0.0001), abs(d0) < vec3(0.0001));
    let a = (vec3(-5.41, 0.40, -1.21) - o) / d;
    let b = (vec3(6.10, 2.72, 1.21) - o) / d;
    let f = max(a, b);
    let t = min(f.x, min(f.y, f.z));
    let q = o + d * t;
    let chiaro = (0.25 + 0.75 * satura(q.y / 2.4)) * (0.72 + 0.28 * cos(q.x * 4.18879));
    var c = vec3(0.34, 0.32, 0.28);
    if t == f.y {
        if d.y > 0.0 {
            // soffitto con due file di luci
            let luce = smoothstep(0.10, 0.07, abs(abs(q.z) - 0.55)) * step(0.06, fract(q.x / 1.5));
            c = mix(vec3(0.42, 0.40, 0.36), vec3(3.6, 3.4, 3.0), luce);
        } else {
            c = vec3(0.10, 0.10, 0.11);
        }
    } else if t == f.z {
        // la fiancata di là: finestrini neri tra i montanti
        let vetro = step(1.18, q.y) * step(q.y, 2.45) * step(0.07, fract(q.x / 1.5));
        c = mix(c, vec3(0.03, 0.035, 0.045), vetro);
    }
    c *= chiaro;
    // file di sedili ogni 0,82 m, due per lato, con il corridoio in mezzo; pali gialli
    let passo = sign(d.x);
    var k = select(floor(o.x / 0.82), ceil(o.x / 0.82), passo > 0.0);
    for (var i = 0; i < 6; i++) {
        let x = k * 0.82;
        let tk = (x - o.x) / d.x;
        if tk > t { break; }
        let p = o + d * tk;
        let z = abs(p.z);
        if x > -3.7 && p.y < 1.56 && p.y > 0.55 && z > 0.30 && z < 1.14 && abs(z - 0.72) > 0.02 {
            let bordo = smoothstep(1.48, 1.51, p.y);
            c = mix(vec3(0.022, 0.045, 0.11), vec3(0.42, 0.28, 0.03), bordo) * (0.25 + 0.75 * satura((p.y - 0.4) / 1.1)) * (1.0 - 0.10 * f32(i));
            break;
        }
        if abs(z - 0.32) < 0.02 && fract(k * 0.5) < 0.25 { c = vec3(0.45, 0.31, 0.03); break; }
        k += passo;
    }
    return c;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    let tag = mesh_functions::get_tag(in.instance_index);
    let vivo = e_vivo(tag);
    let parte = i32(in.uv_b.y + 0.5);
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = s.ng;
    s.colore = in.color.rgb;
    let ombra = satura(in.color.a);
    s.ao = mix(1.0, ombra, 0.92);
    s.ruvido = 0.65;
    let espo = esposizione();
    let buio = max(luci_accese(), amb.luogo.x);
    let caso = (tag >> 24u) & 15u;
    var bagnato = 0.15;
    switch parte {
        case 1 {
            // vernice con il trasparente; la polvere la spegne un poco, più in basso
            if !vivo { s.colore *= tavola[tag & 31u].rgb; }
            let sporco = f32(caso) / 15.0 * (0.35 + 0.65 * ombra * ombra) * 0.5;
            s.colore = mix(s.colore, vec3(0.16, 0.145, 0.125), sporco * 0.22);
            s.ruvido = 0.36;
            s.vernice = 1.0 - sporco * 0.7;
        }
        case 2 { s.metallo = 0.95; s.ruvido = 0.30; }
        case 3 { s.colore = in.color.rgb; s.ruvido = 0.05; s.riflettanza = 0.55; }
        case 4 {
            // parabola dietro il vetro: accesa anche di giorno, piena quando è buio
            let acceso = f32((tag >> 5u) & 1u);
            s.colore = vec3(0.55);
            s.ruvido = 0.08;
            s.vernice = 1.0;
            let guarda = pow(satura(dot(s.ng, s.v)), 1.5);
            s.luce_propria = vec3(1.0, 0.97, 0.92) * (acceso * mix(2600.0, 11000.0, buio) * espo * (0.12 + 0.88 * guarda));
        }
        case 5 {
            s.colore = vec3(0.24, 0.008, 0.008);
            s.ruvido = 0.12;
            s.vernice = 1.0;
            let posizione = f32((tag >> 5u) & 1u) * buio * 110.0;
            let frena = f32((tag >> 6u) & 1u) * mix(3800.0, 900.0, buio);
            s.luce_propria = vec3(1.0, 0.025, 0.012) * ((posizione + frena) * espo);
        }
        case 6, 7 {
            s.colore = vec3(0.42, 0.16, 0.03);
            s.ruvido = 0.12;
            s.vernice = 1.0;
            let mia = (tag >> u32(parte + 1)) & 1u;
            let lampo = step(0.45, fract(tempo() * 1.45 + f32(caso) * 0.17));
            s.luce_propria = vec3(1.0, 0.36, 0.02) * (f32(mia) * lampo * mix(3600.0, 1200.0, buio) * espo);
        }
        case 8 { s.ruvido = 0.86; s.riflettanza = 0.35; bagnato = 0.4; }
        case 9 { s.ruvido = 0.45; s.luce_propria = s.colore * (buio * f32((tag >> 5u) & 1u) * 6.0 * espo); }
        case 10 { s.metallo = 1.0; s.ruvido = 0.08; }
        case 11 { s.ruvido = 0.95; s.riflettanza = 0.3; }
        case 12 { s.colore = carnagione(select(caso, tag >> 10u, vivo)); s.ruvido = 0.5; s.riflettanza = 0.4; }
        case 13 { s.colore = tavola[32u + select(caso * 2u, tag & 31u, vivo)].rgb * in.color.rgb; s.ruvido = 0.9; s.riflettanza = 0.35; bagnato = 0.6; }
        case 14 { s.colore = tavola[32u + select(caso + 9u, (tag >> 5u) & 31u, vivo)].rgb * in.color.rgb; s.ruvido = 0.9; s.riflettanza = 0.35; bagnato = 0.6; }
        case 15 { s.colore = chioma(select(caso, tag >> 10u, vivo)); s.ruvido = 0.6; }
        case 16 {
            s.colore = tavola[32u + ((tag >> 26u) & 7u) * 4u].rgb;
            s.ruvido = 0.6;
            s.passa = s.colore * 0.25;
        }
        case 17 { s.ruvido = 0.7; s.riflettanza = 0.3; }
        case 18, 21, 22 { s.colore = vec3(0.02); s.luce_propria = in.color.rgb * (mix(900.0, 90.0, buio) * espo); }
        case 19 {
            // vetri dell'autobus: dietro c'è un abitacolo finto ma con la sua profondità
            s.ruvido = 0.05;
            s.riflettanza = 0.55;
            let davanti_ = in.uv.x > 50.0;
            // direzione in cui cresce `uv.x`, presa da come cambia sullo schermo
            let lungo = normalize(cross(vec3(0.0, 1.0, 0.0), s.ng));
            let verso = dot(dpdx(s.p), lungo) * dpdx(in.uv.x) + dot(dpdy(s.p), lungo) * dpdy(in.uv.x);
            let u = lungo * select(-1.0, 1.0, verso >= 0.0);
            let d = vec3(dot(-s.v, u), -s.v.y, max(dot(s.v, s.ng), 0.02));
            var c: vec3<f32>;
            if davanti_ { c = abitacolo(vec3(-5.4, in.uv.y, in.uv.x - 100.0), vec3(d.z, d.y, d.x)); }
            else { c = abitacolo(vec3(in.uv.x, in.uv.y, -1.2), d); }
            // da lontano i particolari sfarfallano: resta la media
            c = mix(c, vec3(0.20, 0.19, 0.17), smoothstep(0.08, 0.30, fwidth(in.uv.y)) * 0.7);
            s.luce_propria = c * (mix(28.0, 4.2, buio) * espo);
        }
        default {}
    }
    let su = satura(s.ng.y * 0.7 + 0.5);
    bagna(&s, amb.suolo.x * 0.7 * su, bagnato);
    if amb.luogo.x > 0.0 {
        // in galleria la luce viene dalla volta e rimbalza sulle pareti chiare
        let b = amb.luogo.x * sottoterra(s.p);
        let v = 0.5 + 0.5 * s.n.y;
        let base = s.colore * (1.0 - s.metallo) + s.colore * s.metallo * 0.6 + vec3(0.03);
        s.luce_propria += base * (mix(65.0, 240.0, v * v) * 0.3183 * espo * b * s.ao);
        s.ao *= 1.0 - b;
    }
    return colore_finale(s);
}
