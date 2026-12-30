// Acqua di laghi e fiumi: onde dal vento, corrente, trasparenza che dipende dalla profondità, riflesso dei monti e delle
// case, luccichio del sole, schiuma a riva.
import package::shaders::mondo::{amb, satura, quota, rumore4, rumore4_livello, aria, tempo, vento, luce_volta, pioggia, caso2, qualita, puntini, PI, esposizione};
import package::shaders::luce::{visibilita, riflesso, riflesso_monti, ggx, smith, faro_moto, Punto, punto_nuovo, lampade};
import package::shaders::strati::leggi;
import bevy_pbr::render::{
    mesh_functions, mesh_view_bindings as vb, mesh_view_bindings::view,
    view_transformations::{position_world_to_clip, position_ndc_to_world, uv_to_ndc, position_world_to_ndc},
};

// numero dello strato: ordine di sg_forme::strato::Strato
const S_RIVA: i32 = 31;

struct Entra {
    @builtin(instance_index) instance_index: u32,
    @location(0) p: vec3<f32>,
    @location(1) corrente: vec2<f32>,
    @location(2) uv: vec2<f32>,
}
struct Esce {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) corrente: vec2<f32>,
    @location(2) uv: vec2<f32>,
}

@vertex
fn vertex(v: Entra) -> Esce {
    var o: Esce;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    o.p = mesh_functions::mesh_position_local_to_world(m, vec4(v.p, 1.0)).xyz;
    o.clip = position_world_to_clip(o.p);
    o.corrente = v.corrente;
    o.uv = v.uv;
    return o;
}

// pendenza delle onde: somma di rumori che scorrono in direzioni diverse
fn onde(m: vec2<f32>, t: f32, d: f32, forza: f32) -> vec2<f32> {
    var s = vec2(0.0);
    let v1 = vec2(0.83, 0.55);
    let v2 = vec2(-0.45, 0.89);
    let a = rumore4(m / 97.0 + v1 * t * 0.011).xy - 0.5;
    let b = rumore4(m / 41.0 + v2 * t * 0.021 + 0.37).xy - 0.5;
    s += (a + b) * 0.16;
    if d < 700.0 {
        let c = rumore4(m / 13.7 + v1 * t * 0.055).yz - 0.5;
        let e = rumore4(m / 7.9 - v2 * t * 0.071 + 0.7).yz - 0.5;
        s += (c + e) * 0.22 * smoothstep(700.0, 200.0, d);
    }
    if d < 90.0 {
        let f = rumore4(m / 3.1 + v2 * t * 0.13).yz - 0.5;
        let g = rumore4(m / 1.7 - v1 * t * 0.19).yz - 0.5;
        s += (f + g) * 0.16 * smoothstep(90.0, 20.0, d);
    }
    // raffiche: zone lisce e zone increspate
    let raffica = smoothstep(0.35, 0.7, rumore4_livello(m / 610.0 + v1 * t * 0.004, 0.0).x);
    return s * forza * mix(0.45, 1.25, raffica);
}

fn lunghezza_a(uv: vec2<f32>) -> vec3<f32> {
    let px = vec2<i32>(uv * view.main_pass_viewport.zw);
    let z = textureLoad(vb::depth_prepass_texture, px, 0);
    return position_ndc_to_world(vec3(uv_to_ndc(uv), max(z, 1e-7)));
}

/// Cerchi delle gocce di pioggia sull'acqua, come pendenza.
fn gocce(m: vec2<f32>, t: f32) -> vec2<f32> {
    var s = vec2(0.0);
    for (var k = 0; k < 2; k++) {
        let g = m * (2.3 + f32(k)) + f32(k) * 5.7;
        let c = floor(g);
        let ca = caso2(vec2<i32>(c) + k * 17);
        let fase = fract(t * 1.1 + ca * 7.0);
        let q = fract(g) - 0.5;
        let r = length(q);
        s += q / max(r, 1e-3) * sin((r - fase * 0.5) * 50.0) * exp(-abs(r - fase * 0.5) * 22.0) * (1.0 - fase) * step(ca, pioggia()) * 0.5;
    }
    return s;
}

/// Quanta neve c'è (come in `suolo.wesl`, che vuole altre immagini: qui non servono).
fn neve_a_terra(m: vec2<f32>, n: vec3<f32>, y: f32) -> f32 {
    let mosso = (rumore4_livello(m / 170.0, 0.0).x - 0.5) * 420.0;
    let fissa = smoothstep(-60.0, 220.0, y - amb.nuvole.w + mosso);
    let fresca = amb.suolo.z * smoothstep(-90.0, 60.0, y - amb.suolo.w + mosso * 0.25);
    return max(fissa, fresca) * smoothstep(0.35, 0.7, n.y);
}

/// Un ruscello: letto di ciottoli bagnati che si perde nell'erba, in mezzo un velo d'acqua che corre. È posato sul terreno
/// (5 cm sopra) e si dissolve da lontano, prima che il terreno perda dettaglio.
fn ruscello(in: Esce) -> vec4<f32> {
    let p = in.p;
    let m = p.xz + amb.origine.xz;
    let d = distance(p, view.world_position);
    let uv = in.clip.xy / view.main_pass_viewport.zw;
    let scala_tex = view.main_pass_viewport.zw / view.viewport.zw;
    let dietro = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, uv * scala_tex, 0.0).rgb;
    // il letto è sassoso; rive mosse a due scale: mai un nastro dai bordi dritti
    let sassi = leggi(S_RIVA, m * 0.45);
    let r1 = rumore4(m / 9.0);
    let r2 = rumore4(m / 2.3);
    // dopo la pioggia il ruscello è più pieno
    let piena = max(pioggia(), amb.suolo.y * 0.6);
    let riva = -1.0 - in.uv.x + piena * 0.16 + (r1.x - 0.5) * 0.9 + (r2.y - 0.5) * 0.5;
    let letto = smoothstep(-0.05, 0.40, riva + (sassi.altezza - 0.5) * 0.35);
    let vicino = 1.0 - smoothstep(180.0, 260.0, d);
    if vicino * letto < 0.003 { return vec4(dietro, 1.0); }
    var g = normalize(cross(dpdy(p), dpdx(p)));
    g *= sign(g.y);
    let t = tempo();
    let v = (view.world_position - p) / d;
    let vis = visibilita(p, g, in.clip, true);
    let l = amb.luce_dir.xyz;
    let entra = luce_volta(g) * vis.cielo + amb.luce.rgb * vis.sole * max(dot(g, l), 0.0) / PI;
    var asciutto = sassi.colore * mix(mix(vec3(0.62, 0.60, 0.55), vec3(0.42), piena), vec3(0.42), smoothstep(0.1, 0.7, riva)) * sassi.ao;
    // la neve copre le rive e i sassi che spuntano, non l'acqua che corre
    let neve = neve_a_terra(m, g, p.y + amb.origine.y);
    asciutto = mix(asciutto, vec3(0.80, 0.83, 0.88) * mix(0.86, 1.0, r2.x), satura(neve * 1.5 - 0.2 + (r2.y - 0.5) * 0.4 - smoothstep(0.2, 0.7, riva) * 0.35));
    let fuori = asciutto * entra;
    // i sassi più alti restano all'asciutto
    let bagno = smoothstep(0.28, 0.62, riva + piena * 0.12 - (sassi.altezza - 0.45) * mix(0.7, 0.4, piena));
    // increspature che scorrono con la corrente, in due fasi
    let f1 = fract(t * 0.6);
    let f2 = fract(t * 0.6 + 0.5);
    let q1 = (m - in.corrente * f1 * 1.67) / 1.1;
    let q2 = (m - in.corrente * f2 * 1.67) / 1.1 + 0.43;
    let onda = mix(rumore4(q1), rumore4(q2), abs(f1 * 2.0 - 1.0));
    let corre = length(in.corrente);
    var sp = (onda.yz - 0.5) * (0.35 + corre * 0.12);
    if pioggia() > 0.01 && d < 40.0 { sp += gocce(m, t); }
    let n = normalize(g + vec3(sp.x, 0.0, sp.y));
    let nv = max(dot(n, v), 0.02);
    let fr = (0.02 + 0.98 * pow(1.0 - nv, 5.0)) * 0.6;
    var r = reflect(-v, n);
    r = normalize(vec3(r.x, abs(r.y) + 0.002, r.z));
    // con la pioggia l'acqua porta terra: più torbida
    let fondo = mix(sassi.colore * vec3(0.30, 0.35, 0.31), vec3(0.085, 0.078, 0.055), piena * 0.55) * entra;
    var acqua = mix(fondo, riflesso_monti(p, r, riflesso(p, r, 0.2)) * mix(0.25, 1.0, vis.cielo), fr);
    let h = normalize(l + v);
    acqua += amb.luce.rgb * vis.sole * ggx(satura(dot(n, h)), 0.05) * smith(nv, satura(dot(n, l)), 0.05) * 0.03 * satura(dot(n, l));
    // spuma solo dove l'acqua corre, a ciuffi dietro i sassi
    let spuma = satura((corre - 1.2) * 0.45) * smoothstep(0.56, 0.74, onda.x * 0.6 + sassi.altezza * 0.35 + r2.z * 0.15);
    acqua = mix(acqua, entra * 0.6, spuma * 0.75);
    let colore = aria(mix(fuori, acqua, bagno), p);
    return vec4(min(mix(dietro, colore, letto * vicino), vec3(600.0)), 1.0);
}

@fragment
fn fragment(in: Esce) -> @location(0) vec4<f32> {
    if in.uv.x < -0.5 { return ruscello(in); }
    let p = in.p;
    let m = p.xz + amb.origine.xz;
    let t = tempo();
    let d = distance(p, view.world_position);
    let v = (view.world_position - p) / d;
    let corre = length(in.corrente);
    let lago = in.uv.x > 90.0;

    // --- normale
    var s: vec2<f32>;
    if lago {
        s = onde(m, t, d, 0.35 + vento() * 0.9);
    } else {
        // corrente: due fasi che si danno il cambio, così il disegno scorre senza mai strapparsi
        let f1 = fract(t * 0.35);
        let f2 = fract(t * 0.35 + 0.5);
        let q1 = (m - in.corrente * f1 * 2.86) / 2.3;
        let q2 = (m - in.corrente * f2 * 2.86) / 2.3 + 0.43;
        let n1 = rumore4(q1).yz + rumore4(q1 * 2.7).yz * 0.6 - 0.8;
        let n2 = rumore4(q2).yz + rumore4(q2 * 2.7).yz * 0.6 - 0.8;
        s = mix(n1, n2, abs(f1 * 2.0 - 1.0)) * (0.12 + corre * 0.16);
    }
    if pioggia() > 0.01 && d < 60.0 {
        s += gocce(m, t);
    }
    // un torrente ripido non è uno specchio piatto: la superficie pende e si rompe
    var pende = 0.0;
    if !lago {
        var g = normalize(cross(dpdy(p), dpdx(p)));
        g *= sign(g.y);
        pende = smoothstep(0.06, 0.45, length(g.xz));
        s -= g.xz / max(g.y, 0.3);
    }
    let n = normalize(vec3(-s.x, 1.0, -s.y));

    // --- che cosa c'è sotto
    let uv = in.clip.xy / view.main_pass_viewport.zw;
    let sotto0 = lunghezza_a(uv);
    let spessa0 = distance(sotto0, p);
    var spinta = n.xz * 0.06 * satura(spessa0 * 0.35) / (1.0 + d * 0.04);
    var uv2 = clamp(uv + vec2(spinta.x, spinta.y), vec2(0.002), vec2(0.998));
    var sotto = lunghezza_a(uv2);
    // non si pesca un oggetto che sta davanti all'acqua
    if distance(sotto, view.world_position) < d { uv2 = uv; sotto = sotto0; }
    // lontano il fondale non c'è (maglia larga a pelo d'acqua): lì il lago è profondo
    let largo = select(0.0, smoothstep(350.0, 700.0, d), lago);
    let spessa = distance(sotto, p) + largo * 60.0;
    let profonda = max(p.y - sotto.y, 0.0) + largo * 30.0;
    let scala_tex = view.main_pass_viewport.zw / view.viewport.zw;
    let fondo = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, uv2 * scala_tex, 0.0).rgb;

    // lago: blu-verde profondo; torrenti della Verzasca: verde trasparente
    let assorbe = select(vec3(0.62, 0.21, 0.25), vec3(0.36, 0.055, 0.075), !lago);
    let diffonde = select(vec3(0.0016, 0.0062, 0.0058), vec3(0.002, 0.0098, 0.0068), !lago);
    let passa = exp(-assorbe * spessa);
    let vis = visibilita(p, vec3(0.0, 1.0, 0.0), in.clip, true);
    let entra = luce_volta(vec3(0.0, 1.0, 0.0)) * vis.cielo + amb.luce.rgb * vis.sole * max(amb.luce_dir.y, 0.0) / PI;
    let corpo = entra * diffonde / (assorbe + 0.03) * 1.7;
    var dentro = fondo * passa + corpo * (vec3(1.0) - passa);

    // --- riflesso
    let nv = max(dot(n, v), 0.02);
    // da lontano le onde più piccole del pixel diventano ruvidità
    let ruvida = mix(0.05, 0.16, smoothstep(60.0, 1500.0, d)) + vento() * 0.05;
    let fr = (0.02 + 0.98 * pow(1.0 - nv, 5.0) / (1.0 + 5.0 * ruvida)) * (1.0 - 0.75 * pende);
    var r = reflect(-v, n);
    r.y = abs(r.y) + 0.002;
    r = normalize(r);
    var cielo = riflesso_monti(p, r, riflesso(p, r, ruvida));
    // case, alberi e luci vicine: si cammina sullo schermo
    if d < 900.0 {
        let passi = 14;
        var a = 0.6 + d * 0.012;
        var q = p;
        let trema = puntini(in.clip.xy);
        q += r * a * trema;
        for (var i = 0; i < passi; i++) {
            q += r * a;
            let nd = position_world_to_ndc(q);
            if any(abs(nd.xy) > vec2(1.0)) || nd.z <= 0.0 { break; }
            let u = nd.xy * vec2(0.5, -0.5) + 0.5;
            let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(u * view.main_pass_viewport.zw), 0);
            if z > nd.z {
                let colpo = position_ndc_to_world(vec3(nd.xy, max(z, 1e-7)));
                let fuori = distance(colpo, q);
                if fuori < a * 2.2 + 1.0 && z > 0.0 && colpo.y > p.y + 0.05 {
                    let bordo = satura((1.0 - max(abs(nd.x), abs(nd.y))) * 8.0);
                    let c = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, u * scala_tex, 0.0).rgb;
                    cielo = mix(cielo, c, bordo);
                    break;
                }
            }
            a *= 1.42;
        }
    }
    var colore = mix(dentro, cielo, fr);

    // --- luccichio del sole o della luna
    let l = amb.luce_dir.xyz;
    let h = normalize(l + v);
    let a_r = max(ruvida * ruvida, 0.004) + smoothstep(100.0, 3000.0, d) * 0.012;
    let nh = satura(dot(n, h));
    let nl = satura(dot(n, l));
    let lh = satura(dot(l, h));
    colore += amb.luce.rgb * vis.sole * ggx(nh, a_r) * smith(nv, nl, a_r) * (0.02 + 0.98 * pow(1.0 - lh, 5.0)) * nl;
    // lampioni e faro
    var sp = punto_nuovo();
    sp.p = p; sp.n = n; sp.ng = n; sp.v = v; sp.pixel = in.clip; sp.colore = vec3(0.0); sp.ruvido = 0.16;
    if amb.sh[3].w > 0.0 { colore += lampade(sp, vec3(0.02), vec3(0.0)); }

    // --- schiuma: a riva va e viene, nei torrenti dove l'acqua corre
    var sch = 0.0;
    let gr = rumore4(m / 37.0 + vec2(t * 0.002, -t * 0.0013));
    let gf = rumore4(m / 11.3 - vec2(t * 0.003, t * 0.0021));
    if lago {
        let onda = sin(t * 0.7 + gr.x * 6.0 + m.x * 0.13) * 0.05;
        sch = smoothstep(0.16 + onda, 0.02, profonda) * smoothstep(0.42, 0.62, gr.y * 0.5 + gf.y * 0.5) * 0.6;
    } else {
        let rapide = satura((corre - 1.1) * 0.6);
        // schiuma a ciuffi tra i sassi, mai un telo bianco
        let fine = rumore4(m / 1.9 - in.corrente * t * 0.12);
        sch = rapide * smoothstep(0.46, 0.70, gr.y * 0.2 + gf.y * 0.35 + fine.y * 0.5) * mix(0.85, 0.5, pende) + smoothstep(0.12, 0.0, profonda) * smoothstep(0.45, 0.6, gf.y) * 0.25;
    }
    colore = mix(colore, entra * 0.82, satura(sch));
    // bordo dell'acqua: sfuma nella riva invece di tagliarla
    let bordo = max(smoothstep(0.0, 0.07, spessa0), largo);
    colore = mix(fondo, colore, bordo);
    return vec4(min(aria(colore, p), vec3(600.0)), 1.0);
}
