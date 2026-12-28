// Superficie generica del mondo.
import package::shaders::mondo::{amb, satura, quota, rumore4, rumore4_livello, luci_accese, esposizione, caso2, leggi_vicina};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::{leggi, leggi_vario, mescola, terna};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;

/// Direzione delle guide della piazza: di traverso al suo lato lungo.
fn s_piazza(p: vec2<f32>) -> vec2<f32> {
    let a = vec2(0.956, -0.292);
    return vec2(dot(p, a), dot(p, vec2(-a.y, a.x)));
}

/// Quanta neve c'è (come in `suolo.wesl`, che vuole altre immagini: qui non servono).
fn quanta_neve(m: vec2<f32>, n: vec3<f32>, y: f32) -> f32 {
    let mosso = (rumore4_livello(m / 170.0, 0.0).x - 0.5) * 420.0;
    let fissa = smoothstep(-60.0, 220.0, y - amb.nuvole.w + mosso);
    let fresca = amb.suolo.z * smoothstep(-90.0, 60.0, y - amb.suolo.w + mosso * 0.25);
    return max(fissa, fresca) * smoothstep(0.35, 0.7, n.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    let strato = i32(in.uv_b.x + 0.5);
    let dati = strati[strato];
    let uv = in.uv * dati.x;
    var m = leggi(strato, uv);
    if in.uv_b.y > 0.5 && in.uv_b.y < 1.5 {
        // Piazza Grande: ciottoli di fiume con guide di lastre di granito ogni 6 m
        let q = s_piazza(in.uv);
        let largo = 0.27;
        let px = fwidth(q.x) * 0.7;
        let d = abs(fract(q.x / 6.0) * 6.0 - 3.0) - (3.0 - largo);
        let g = smoothstep(-px - 0.01, px + 0.01, d);
        m = leggi_vario(strato, uv, in.uv / 13.0);
        m.colore *= mix(0.82, 1.14, rumore4(in.uv / 17.0).x);
        if g > 0.0 {
            var l = leggi(6, in.uv * 0.5);
            let giunto = min(abs(fract(q.y / 0.95) - 0.5) - 0.0, 1.0);
            let fuga = smoothstep(0.485, 0.497, giunto) + smoothstep(largo - 0.022, largo - 0.006, abs(fract(q.x / 6.0 + 0.5) * 6.0 - 3.0));
            l.colore *= mix(vec3(1.0), vec3(0.42, 0.4, 0.37), satura(fuga)) * mix(0.86, 1.1, caso2(vec2<i32>(floor(vec2(q.x / 6.0 + 0.5, q.y / 0.95 + 0.5)))));
            m = mescola(m, l, g);
        }
    }
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = normalize(terna(s.ng, s.p, uv) * m.n);
    s.colore = m.colore * in.color.rgb;
    s.ruvido = m.ruvido;
    s.ao = m.ao * in.color.a;
    let su = satura(s.ng.y * 2.0 - 0.6);
    let y = quota(s.p);
    let mm = s.p.xz + amb.origine.xz;
    // sotto un tetto non piove e non nevica
    let sopra = leggi_vicina(s.p);
    let aperto = 1.0 - satura((sopra.z - 0.8 - y) * 2.0) * smoothstep(0.45, 0.2, sopra.y);
    bagna(&s, amb.suolo.x * mix(0.35, 1.0, su) * mix(0.15, 1.0, aperto), dati.y);
    let pozze = amb.suolo.y * aperto * satura(s.ng.y * 30.0 - 29.0);
    if pozze > 0.05 {
        // l'acqua riempie prima i giunti tra le pietre, poi gli avvallamenti
        let conca = rumore4_livello(mm / 23.0, 0.0).y * 0.6 + rumore4_livello(mm / 6.1, 0.0).x * 0.25 + (1.0 - m.altezza) * 0.3;
        let livello = 1.02 - pozze * 0.48;
        let a = smoothstep(livello, livello + 0.06, conca);
        s.colore *= mix(1.0, 0.6, a);
        s.ruvido = mix(s.ruvido, 0.05, a);
        s.vernice = mix(s.vernice, 1.0, a);
        s.n = normalize(mix(s.n, vec3(0.0, 1.0, 0.0), a));
    }
    let neve = quanta_neve(mm, s.ng, y) * aperto;
    if neve > 0.01 {
        // calpestata: i sassi più alti affiorano con bordi netti, la neve resta nei giunti e negli angoli tranquilli
        let r = rumore4_livello(mm / 9.7, 0.0);
        let g = rumore4_livello(mm / 1.3, 0.0);
        let passi = rumore4_livello(mm / 0.42 + r.xy * 0.4, 0.0);
        let quanta = neve * 1.5 - 0.25 + (r.y - 0.5) * 1.1 + (g.x - 0.5) * 0.45 + (passi.y - 0.5) * 0.25 - m.altezza * 0.35;
        let q = smoothstep(0.18, 0.42, quanta);
        // dove è sottile è bagnata e grigia, dove è alta è bianca
        let alta = smoothstep(0.35, 0.95, quanta);
        s.colore = mix(s.colore * mix(1.0, 0.55, neve), mix(vec3(0.50, 0.53, 0.58), vec3(0.88, 0.90, 0.93), alta) * mix(0.92, 1.0, passi.x), q);
        s.ruvido = mix(mix(s.ruvido, 0.35, neve * 0.7), mix(0.45, 0.8, alta), q);
        s.vernice *= 1.0 - q;
        s.n = normalize(mix(s.n, s.ng + vec3(passi.x - 0.5, 0.0, passi.y - 0.5) * 0.55 + vec3(g.y - 0.5, 0.0, g.z - 0.5) * 0.35, q));
    }
    if in.uv_b.y >= 10.0 {
        // si accende con i lampioni: il parametro dice quante centinaia di cd/m2
        s.luce_propria = in.color.rgb * ((in.uv_b.y - 10.0) * 100.0 * luci_accese() * esposizione());
    }
    return colore_finale(s);
}
