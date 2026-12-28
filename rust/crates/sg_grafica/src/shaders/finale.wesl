// Dalla luce ai colori: nitidezza, esposizione già fatta, curva da pellicola (AgX), vignettatura e grana.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finale {
    nitidezza: f32, vignettatura: f32, grana: f32, contrasto: f32,
    saturazione: f32, libero2: f32, fotogramma: f32, danno: f32,
    gocce: f32, tempo: f32, proporzione: f32, libero: f32,
    // look del momento (look.rs): guadagni e luce; tinta delle ombre e quanto si alzano; tinta delle luci e grana
    bianco: vec4<f32>, scure: vec4<f32>, chiare: vec4<f32>,
}
@group(0) @binding(0) var schermo: texture_2d<f32>;
@group(0) @binding(1) var camp: sampler;
@group(0) @binding(2) var<uniform> f: Finale;

fn satura3(x: vec3<f32>) -> vec3<f32> { return clamp(x, vec3(0.0), vec3(1.0)); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// AgX (Troy Sobotka), approssimazione polinomiale di Benjamin Wrensch
fn agx_curva(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}
fn agx(c_in: vec3<f32>) -> vec3<f32> {
    let dentro = mat3x3<f32>(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let fuori = mat3x3<f32>(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    var c = dentro * max(c_in, vec3(1e-7));
    c = clamp(log2(c), vec3(-12.47393), vec3(4.026069));
    c = (c + 12.47393) / 16.5;
    c = agx_curva(c);
    // carattere: neri un po' più profondi, colori pieni
    c = pow(max(c, vec3(0.0)), vec3(1.14 * f.contrasto));
    let l2 = luma(c);
    c = vec3(l2) + (c - vec3(l2)) * (1.16 * f.saturazione);
    c = fuori * c;
    return pow(max(c, vec3(0.0)), vec3(2.2));
}

fn caso(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

// Gocce sulla visiera: ferme quelle piccole, le grandi scivolano (in alto e di lato con il vento della corsa).
// Ognuna è una lente che mostra il mondo capovolto e piccolo, con un bordo scuro.
struct Lente { s: vec2<f32>, m: f32 }
fn gocce(uv: vec2<f32>) -> Lente {
    var ris: Lente;
    let p = vec2(uv.x * f.proporzione, uv.y);
    let centro = vec2(0.5 * f.proporzione, 0.45);
    let corsa = clamp(f.libero / 30.0, 0.0, 1.0);
    let via = normalize(p - centro + 1e-4);
    for (var k = 0; k < 3; k++) {
        let kk = f32(k);
        let n = 7.0 + kk * 6.0;
        // più si va forte, più le grandi corrono verso i bordi
        let scorre = select(vec2(0.0), vec2(0.0, 0.05) + via * corsa * 0.05, k == 0) * fract(f.tempo * 0.1) * 4.0;
        let g = (p - scorre) * n;
        let c = floor(g);
        let r = vec2(caso(c + kk * 17.3), caso(c * 1.7 + 31.7 + kk * 5.0));
        let nasce = fract(r.y * 7.31 + f.tempo * mix(0.05, 0.13, r.x));
        if r.x > f.gocce * 0.85 { continue; }
        var d = fract(g) - 0.5 - (vec2(r.y, fract(r.x * 9.7)) - 0.5) * 0.55;
        d.y *= 0.86;
        // contorno irregolare: una goccia sul vetro non è mai un cerchio
        let a = atan2(d.y, d.x);
        let raggio = (0.10 + 0.17 * fract(r.y * 13.7)) * (1.0 + 0.16 * sin(a * 2.0 + r.x * 20.0) + 0.09 * sin(a * 3.0 + r.y * 31.0)) * smoothstep(0.0, 0.08, nasce) * smoothstep(1.0, 0.75, nasce);
        let l = length(d);
        if l < raggio {
            let q = l / raggio;
            ris.s = -d / n * (1.2 + 2.6 * q * q) / vec2(f.proporzione, 1.0);
            ris.m = q;
            return ris;
        }
    }
    ris.m = -1.0;
    return ris;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dim = vec2<f32>(textureDimensions(schermo));
    var uv = in.uv;
    var goccia = -1.0;
    if f.gocce > 0.01 {
        let l = gocce(uv);
        uv = clamp(uv + l.s * 3.0, vec2(0.002), vec2(0.998));
        goccia = l.m;
    }
    let px = 1.0 / dim;
    var c = textureSampleLevel(schermo, camp, uv, 0.0).rgb;
    if f.danno > 0.01 {
        // vista annebbiata: si sfoca e i bordi si scuriscono di rosso
        var s = c;
        let r = min(f.danno, 1.0) * 7.0;
        for (var i = 0; i < 8; i++) {
            let a = f32(i) * 0.7854;
            s += textureSampleLevel(schermo, camp, uv + vec2(cos(a), sin(a)) * px * r, 0.0).rgb;
            s += textureSampleLevel(schermo, camp, uv + vec2(cos(a + 0.4), sin(a + 0.4)) * px * r * 0.5, 0.0).rgb;
        }
        c = s / 17.0;
    } else if f.nitidezza > 0.0 {
        // nitidezza che si adatta: non allarga i bordi già forti
        let a = textureSampleLevel(schermo, camp, uv + vec2(0.0, -px.y), 0.0).rgb;
        let b = textureSampleLevel(schermo, camp, uv + vec2(-px.x, 0.0), 0.0).rgb;
        let d = textureSampleLevel(schermo, camp, uv + vec2(px.x, 0.0), 0.0).rgb;
        let e = textureSampleLevel(schermo, camp, uv + vec2(0.0, px.y), 0.0).rgb;
        let mn = min(min(min(a, b), min(d, e)), c);
        let mx = max(max(max(a, b), max(d, e)), c);
        let k = sqrt(clamp(min(mn, vec3(2.0) - min(mx, vec3(2.0))) / max(mx, vec3(1e-4)), vec3(0.0), vec3(1.0)));
        let w = -k * (0.2 * f.nitidezza);
        c = max((c + (a + b + d + e) * w) / (vec3(1.0) + 4.0 * w), vec3(0.0));
    }
    if goccia >= 0.0 { c *= mix(1.12, 0.45, smoothstep(0.55, 1.0, goccia)); }
    // vignettatura: cala verso gli angoli come in un obiettivo vero
    let q = (in.uv - 0.5) * vec2(f.proporzione, 1.0) / length(vec2(f.proporzione, 1.0)) * 2.0;
    let r2 = dot(q, q);
    c *= mix(1.0, 1.0 / ((1.0 + 0.55 * r2) * (1.0 + 0.55 * r2)), f.vignettatura);
    c = agx(c * f.bianco.rgb * (1.15 * f.bianco.w));
    // tinte del momento: le ombre da una parte, le luci dall'altra; i mezzi toni stanno in mezzo
    let chiaro = smoothstep(0.02, 0.55, sqrt(luma(c)) * 0.9);
    c *= mix(f.scure.rgb * (1.0 + f.scure.w), f.chiare.rgb, chiaro);
    if f.danno > 0.01 {
        let bordo = smoothstep(0.25, 1.1, r2) * min(f.danno, 1.0);
        c = mix(c, vec3(0.18, 0.004, 0.0), bordo * 0.85);
        c *= 1.0 - 0.96 * step(1.5, f.danno);
    }
    // grana fine e niente fasce nei cieli
    let g = caso(in.uv * dim * 0.317 + fract(f.fotogramma * 0.0137) * 71.0) + caso(in.uv * dim * 0.519 + fract(f.fotogramma * 0.0231) * 37.0) - 1.0;
    let l = luma(c);
    c += c * g * (0.022 * f.grana * f.chiare.w) + g * 0.0012 * sqrt(max(l, 1e-4) + 0.02) * 2.0;
    return vec4(satura3(c), 1.0);
}
