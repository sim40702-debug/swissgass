// Vetri, vetrine e insegne. Dietro il vetro c'è una stanza finta: una scatola con pareti, pavimento, mobili e tende,
// calcolata seguendo lo sguardo. Di notte ogni stanza ha la sua lampada.
import package::shaders::mondo::{
    amb, satura, quota, caso1, caso2, rumore4_livello, esposizione, luci_accese, tempo, notte, leggi_vicina, luce_volta, aria, PI, pioggia,
};
import package::shaders::luce::{Punto, punto_nuovo, illumina, riflesso, riflesso_monti, visibilita, una_luce, lampade, faro_moto, fresnel};
import package::shaders::case::{Entra, Passa, passa, resta, luce_stanza};
import package::shaders::vetro_tavola::{lettera, fuori_lettera};
import package::shaders::negozi::{riquadro, tinta_merce, esposto, parete_negozio};
import bevy_pbr::render::mesh_view_bindings::view;

@vertex
fn vertex(v: Entra) -> Passa { return passa(v); }

const VETRINA: u32 = 3u;
const VETRATA: u32 = 7u;
const INDUSTRIALE: u32 = 8u;

fn caso(seme: u32, n: u32) -> f32 { return caso1(seme * 131u + n * 7919u + 17u); }

struct Stanza {
    colore: vec3<f32>,   // riflettanza di ciò che si vede
    luce_giorno: f32,    // quanta luce del cielo ci arriva (0-1)
    luce_lampada: f32,
    propria: f32,        // superficie che fa luce (lampada, schermo)
}

/// Merce sugli scaffali: scatole, barattoli, libri.
fn scaffale(q: vec2<f32>, seme: u32, px: f32) -> vec3<f32> {
    let riga = floor(q.y / 0.42);
    let f = q.y - riga * 0.42;
    let largo = 0.1 + 0.16 * caso(seme, u32(riga + 9.0));
    let k = floor(q.x / largo);
    let n = u32(k + 60.0) * 37u + u32(riga + 9.0) * 101u + seme;
    let h = 0.14 + 0.2 * caso1(n);
    let merce = tinta_merce(caso1(n + 3u), f32(seme)) * step(caso1(n + 5u), 0.93);
    let dentro = riquadro(vec2(q.x - k * largo, f), vec2(0.012, 0.03), vec2(largo - 0.012, 0.03 + h), px);
    let asse = 1.0 - smoothstep(0.02, 0.03, f);
    var c = mix(vec3(0.16, 0.13, 0.1), merce, dentro);
    c = mix(c, vec3(0.42, 0.33, 0.24), asse);
    return mix(c, vec3(0.3, 0.26, 0.22), smoothstep(0.06, 0.2, px));
}

fn stanza(o: vec3<f32>, d: vec3<f32>, lati: vec3<f32>, seme: u32, tipo: u32, merce: u32, px0: f32) -> Stanza {
    var r: Stanza;
    let negozio = tipo == VETRINA;
    let k = (select(vec3(0.0), lati, d > vec3(0.0)) - o) / select(d, vec3(1e-4), abs(d) < vec3(1e-4));
    let t = min(k.x, min(k.y, k.z));
    let p = o + d * t;
    let px = px0 * (1.0 + t * 0.6);
    let h1 = caso(seme, 1u);
    let h2 = caso(seme, 2u);
    var muro = mix(vec3(0.72, 0.68, 0.6), vec3(0.62, 0.66, 0.66), h1);
    if h2 > 0.72 { muro = mix(vec3(0.62, 0.48, 0.34), vec3(0.42, 0.5, 0.52), h1); }
    if t == k.z {
        // parete di fondo: quadro, porta, armadio o scaffali
        r.colore = muro;
        if negozio {
            r.colore = parete_negozio(p.xy, lati.x, merce, seme >> 1u, px);
        } else {
            let porta = lati.x * (0.15 + 0.6 * h2);
            r.colore = mix(r.colore, vec3(0.42, 0.32, 0.22), riquadro(p.xy, vec2(porta, 0.0), vec2(porta + 0.85, 2.05), px));
            let q = vec2(lati.x * (0.2 + 0.5 * h1), 1.35);
            let quadro = riquadro(p.xy, q, q + vec2(0.75, 0.5), px);
            r.colore = mix(r.colore, 0.35 + 0.3 * cos(6.28 * (h2 + vec3(0.1, 0.4, 0.6)) + p.xyx * 5.0), quadro);
        }
    } else if t == k.y {
        if d.y < 0.0 {
            // pavimento di legno o piastrelle, un tappeto
            let asse = caso2(vec2<i32>(floor(vec2(p.x / 0.13, p.z / 1.1 + floor(p.x / 0.13) * 0.37))));
            r.colore = mix(vec3(0.34, 0.22, 0.13), vec3(0.5, 0.47, 0.42), step(0.6, h1)) * (0.8 + 0.4 * asse);
            let tappeto = riquadro(p.xz, vec2(lati.x * 0.2, 0.7), vec2(lati.x * 0.8, 2.2), px);
            r.colore = mix(r.colore, 0.22 + 0.16 * cos(6.28 * (h2 + vec3(0.0, 0.1, 0.2))), tappeto * step(0.35, h2));
        } else {
            r.colore = vec3(0.78, 0.77, 0.73);
            if tipo == 5u || negozio {
                // faretti nei negozi, plafoniere negli uffici
                if negozio {
                    let q = distance(fract(vec2(p.x / 0.95, p.z / 1.1)) * vec2(0.95, 1.1), vec2(0.475, 0.45));
                    r.colore = vec3(0.5, 0.48, 0.44);
                    r.propria = smoothstep(0.075, 0.05, q) * 7.0;
                } else {
                    let q = abs(fract(vec2(p.x / 1.6, p.z / 2.0)) - 0.5);
                    r.propria = step(q.x, 0.3) * step(q.y, 0.07) * 4.0;
                }
            } else {
                let q = distance(p.xz, vec2(lati.x * 0.5, lati.z * 0.5));
                r.propria = smoothstep(0.24, 0.16, q) * 5.0;
            }
        }
    } else {
        r.colore = muro * 0.92;
        if negozio { r.colore = parete_negozio(vec2(p.z, p.y), lati.z, merce, seme * 3u, px); }
    }
    // luce del giorno: forte vicino alla finestra, poca in fondo
    let prof = p.z;
    r.luce_giorno = 0.34 / (1.0 + prof * prof * 0.55) + 0.022;
    let lamp = vec3(lati.x * 0.5, lati.y - 0.35, lati.z * 0.5);
    let dl = lamp - p;
    r.luce_lampada = 1.0 / (0.55 + dot(dl, dl) * 0.42);
    if negozio {
        // coni dei faretti: chiaro e scuro lungo la parete, buio negli angoli
        let x = abs(fract(select(p.x, p.z, t == k.x) / 0.95) - 0.5);
        // il cono si allarga scendendo dal soffitto
        let giu_ = max(lati.y - p.y, 0.1);
        let cono = exp(-x * x * 9.0 / (0.12 + giu_ * giu_ * 0.35)) / (0.7 + giu_ * 0.45);
        r.luce_lampada = 0.2 + 0.5 * cono;
        if d.y < 0.0 && t == k.y { r.luce_lampada = 0.4 + 0.4 * exp(-x * x * 20.0); }
    }

    // un piano di mobili a metà stanza
    let z = lati.z * select(0.48, 0.13, negozio);
    let tz = (z - o.z) / max(d.z, 1e-3);
    if tz < t {
        let q = (o + d * tz).xy;
        var c = vec3(0.0);
        var a = 0.0;
        if negozio {
            let e = esposto(q, merce, seme >> 1u, px);
            c = min(e.c, vec3(1.0));
            a = e.a;
            r.propria = max(max(e.c.r, e.c.g), e.c.b) * step(1.0, max(max(e.c.r, e.c.g), e.c.b)) * a * 1.4;
        } else {
            let x0 = lati.x * (0.08 + 0.4 * caso(seme, 5u));
            let g = caso(seme, 6u);
            if g < 0.35 {
                // divano
                a = max(riquadro(q, vec2(x0, 0.0), vec2(x0 + 1.9, 0.45), px), riquadro(q, vec2(x0, 0.4), vec2(x0 + 1.9, 0.82), px) * 0.95);
                c = 0.25 + 0.18 * cos(6.28 * (h1 + vec3(0.0, 0.15, 0.3)));
            } else if g < 0.65 {
                // tavolo, sedie e lampada appesa
                a = riquadro(q, vec2(x0, 0.7), vec2(x0 + 1.5, 0.76), px);
                a = max(a, riquadro(q, vec2(x0 + 0.1, 0.0), vec2(x0 + 0.16, 0.7), px));
                a = max(a, riquadro(q, vec2(x0 + 1.34, 0.0), vec2(x0 + 1.4, 0.7), px));
                a = max(a, riquadro(q, vec2(x0 + 0.35, 0.0), vec2(x0 + 0.75, 0.95), px) * 0.9);
                c = vec3(0.3, 0.2, 0.12);
                let l = distance(q * vec2(1.0, 1.6), vec2(x0 + 0.75, 1.72 * 1.6));
                if l < 0.2 { a = 1.0; c = vec3(0.8, 0.7, 0.5); r.propria = 3.0; }
            } else if g < 0.85 {
                // libreria con una pianta
                a = riquadro(q, vec2(x0, 0.0), vec2(x0 + 0.9, 1.9), px);
                c = scaffale(q - vec2(x0, 0.0), seme, px) * 0.8;
                // pianta: foglie a ciuffo dentro un vaso
                let w = q - vec2(x0 + 1.35, 0.95);
                let g = atan2(w.y, w.x);
                if length(w * vec2(1.25, 0.8)) < 0.3 + 0.13 * sin(g * 9.0 + f32(seme)) { a = 1.0; c = vec3(0.07, 0.12, 0.05); }
                if abs(w.x) < 0.14 && w.y < -0.4 && w.y > -0.95 { a = 1.0; c = vec3(0.4, 0.22, 0.14); }
            }
        }
        if a > 0.01 {
            r.colore = mix(r.colore, c, a);
            r.luce_giorno = mix(r.luce_giorno, 0.34 / (1.0 + z * z * 0.55) + 0.02, a);
            var lampada = 0.75;
            if negozio {
                // la merce in vetrina ha i suoi faretti
                let x = fract(q.x / 0.95) - 0.5;
                lampada = 0.45 + 0.9 * exp(-x * x * 14.0) * smoothstep(-0.2, 1.4, q.y);
            }
            r.luce_lampada = mix(r.luce_lampada, lampada, a);
        }
    }
    return r;
}

@fragment
fn fragment(in: Passa) -> @location(0) vec4<f32> {
    let duv = fwidth(in.uv);
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    if !resta(in.position.xy, in.sfuma) { discard; }
    let tipo = in.dati.x;
    let nitido = exp2(view.mip_bias) * 0.75;
    let ng = normalize(in.n);
    let v = normalize(view.world_position - in.p);
    let vista = distance(view.world_position, in.p);
    let espo = esposizione();
    let luci = luci_accese();
    var s = punto_nuovo();
    s.p = in.p;
    s.v = v;
    s.pixel = in.position;
    s.ng = ng;
    s.n = ng;

    if tipo >= 10u {
        // insegne e lanterne
        let fondo = pow(in.colore.rgb, vec3(2.2));
        if tipo == 12u {
            s.colore = vec3(0.6);
            s.luce_propria = fondo * (luci * 220.0 * espo) * mix(0.6, 1.0, 1.0 - abs(in.uv.y - 0.5));
            return vec4(min(aria(illumina(s), s.p), vec3(600.0)), 1.0);
        }
        let acceso = f32(in.extra.z) * luci;
        if tipo == 11u {
            let q = in.uv - 0.5;
            var segno = 0.0;
            if in.dati.z == 1u {
                segno = max(riquadro(q, vec2(-0.36, -0.12), vec2(0.36, 0.12), duv.x), riquadro(q, vec2(-0.12, -0.36), vec2(0.12, 0.36), duv.x));
                s.colore = mix(vec3(0.75), vec3(0.02, 0.35, 0.09), segno);
                s.luce_propria = mix(vec3(0.0), vec3(0.05, 1.0, 0.25), segno) * acceso * 40.0 * espo;
            } else {
                // cerchio con l'iniziale lasciata alle prime lettere del nome
                let r = length(q);
                segno = smoothstep(0.43, 0.43 - duv.x * 1.5, r) - smoothstep(0.37, 0.37 - duv.x * 1.5, r);
                segno = max(segno, lettera(in.dati.y, vec2(0.5 + q.x * 0.24, 0.5 + q.y * 1.9), dx * vec2(0.24, 1.9), dy * vec2(0.24, 1.9)) * step(r, 0.34));
                s.colore = mix(fondo, vec3(0.78, 0.74, 0.66), segno);
                s.luce_propria = mix(fondo * 0.4, vec3(1.0, 0.92, 0.78), segno) * acceso * 26.0 * espo;
            }
            s.ruvido = 0.4;
            return vec4(min(aria(illumina(s), s.p), vec3(600.0)), 1.0);
        }
        let l = smoothstep(0.25, 0.65, lettera(in.dati.y, in.uv, dx * nitido, dy * nitido));
        if in.dati.z == 1u {
            if fuori_lettera(in.uv, in.dati, dx, dy, in.position.xy) { discard; }
            // lettere staccate: metallo dipinto, di notte retroilluminate
            s.colore = fondo;
            s.ruvido = 0.35;
            s.luce_propria = mix(fondo, vec3(1.0, 0.86, 0.66), 0.6) * acceso * 26.0 * espo;
        } else {
            s.colore = mix(fondo, vec3(0.82, 0.79, 0.72), l);
            s.ruvido = 0.32;
            s.luce_propria = mix(fondo * 11.0, vec3(1.0, 0.94, 0.84) * 26.0, l) * acceso * espo;
        }
        return vec4(min(aria(illumina(s), s.p), vec3(600.0)), 1.0);
    }

    // --- misure vere
    let larga = f32(in.extra.x) * 0.05;
    let alta = f32(in.extra.y) * 0.02;
    let sill = f32(in.extra.w) * 0.01;
    let q = in.uv * vec2(larga, alta);
    let px = max(duv.x * larga, duv.y * alta);
    let seme = in.dati.w;
    let vicino = in.colore.a > 0.75;
    let telaio = in.colore.rgb * in.colore.rgb;

    // --- telaio e traversi
    var spesso = 0.065;
    var ante = 2.0;
    if tipo == 1u { ante = 1.0; spesso = 0.05; }
    if tipo == 2u { ante = select(1.0, 2.0, larga > 1.25); }
    if tipo == 4u { ante = select(2.0, 3.0, larga > 2.2); }
    if tipo == VETRINA { ante = 1.0; spesso = 0.05; }
    if tipo == 5u { ante = max(round(larga / 1.2), 1.0); spesso = 0.05; }
    if tipo == 6u { ante = 2.0; spesso = 0.08; }
    if tipo == INDUSTRIALE { ante = max(round(larga / 0.8), 1.0); spesso = 0.05; }
    if tipo == VETRATA { ante = 1.0; spesso = 0.03; }
    let anta = larga / ante;
    let xa = q.x - floor(q.x / anta) * anta;
    var bordo = min(min(q.x, larga - q.x), min(q.y, alta - q.y)) - spesso;
    // montanti: larghi il doppio dove si toccano due ante
    bordo = min(bordo, select(1.0, min(xa, anta - xa) - spesso * 0.62, ante > 1.0));
    if tipo == 0u {
        // traversi all'inglese: tre vetri per anta
        let n = clamp(floor(alta / 0.5), 2.0, 4.0);
        let t = abs(fract(q.y / alta * n + 0.5) - 0.5) * alta / n;
        bordo = min(bordo, t - 0.016);
    }
    if tipo == 1u { bordo = min(bordo, min(abs(q.x - larga * 0.5), abs(q.y - alta * 0.5)) - 0.014); }
    if tipo == 6u { bordo = min(bordo, abs(q.y - 1.0) - 0.05); }
    var porta = 0.0;
    if tipo == VETRINA && (seme & 1u) == 1u && larga > 2.0 {
        // la porta del negozio è l'ultimo metro
        let x = q.x - (larga - 1.05);
        porta = step(0.0, x);
        bordo = min(bordo, min(abs(x) - 0.05, mix(1.0, abs(q.y - 2.15) - 0.03, porta)));
        bordo = min(bordo, mix(1.0, max(abs(x - 0.13) - 0.014, abs(q.y - 1.1) - 0.3), porta));
    } else if tipo == VETRINA {
        bordo = min(bordo, q.y - 0.32);
    }
    let legno = satura(0.5 - bordo / max(px, 1e-4));

    // --- tapparella o avvolgibile, dall'alto
    let giu = select(f32(in.dati.y) / 255.0, 0.0, tipo == VETRINA);
    let orlo = alta * (1.0 - giu);
    let tapparella = select(0.0, satura((q.y - orlo) / max(px, 1e-4) + 0.5), giu > 0.01 && tipo < 7u);

    // --- ombra della spalletta, dipinta quando la finestra è piatta
    var ombra = 1.0;
    if !vicino {
        ombra = mix(0.55, 1.0, smoothstep(0.0, 0.2, min(alta - q.y, min(q.x, larga - q.x) * 1.6)));
    } else {
        ombra = mix(0.62, 1.0, smoothstep(0.0, 0.3, alta - q.y));
    }

    let nv = max(dot(ng, v), 1e-3);
    let piatta = abs(ng.y) < 0.4;
    var dentro = vec3(0.0);
    let u = normalize(cross(vec3(0.0, 1.0, 0.0), ng + vec3(0.0, 0.0, 1e-5)));
    // --- la stanza
    var bianco_negozio = vec3(1.0, 0.8, 0.56);
    let merce = u32(in.dati.y);
    if merce == 6u || merce == 14u || merce == 13u || merce == 3u { bianco_negozio = vec3(0.95, 0.98, 1.0); }
    if merce == 9u { bianco_negozio = vec3(1.0, 0.66, 0.36) * 0.75; }
    // per i negozi `accesa` è la luminanza della merce chiara sotto i faretti, scelta sull'occhio abituato alla notte
    let accesa = select(luce_stanza(seme, tempo()), bianco_negozio * mix(17.0, 27.0, caso(seme >> 1u, 51u)), tipo == VETRINA) * luci;
    let cielo_fuori = luce_volta(ng) * leggi_vicina(in.p).y;
    let e_giorno = (cielo_fuori * 2.2 + amb.luce.rgb * max(dot(ng, amb.luce_dir.xyz), 0.0) * 0.1);
    if piatta && tipo < 7u {
        let sx = f32(in.dati.z) * 0.05;
        let dx_ = f32(in.extra.z) * 0.05;
        let o = vec3(sx + q.x, sill + q.y, 0.0);
        let d = vec3(-dot(v, u), -v.y, dot(v, ng));
        let fondo = select(3.0 + 2.6 * caso(seme, 9u), 3.4, tipo == VETRINA);
        let lati = vec3(sx + larga + dx_, max(sill + alta + 0.25, 2.55), fondo);
        if vista < 170.0 && amb.regole.w > 0.5 {
            let r = stanza(o, d, lati, seme, tipo, u32(in.dati.y), px);
            dentro = r.colore * (e_giorno * r.luce_giorno * 2.4 + accesa * espo * r.luce_lampada * 1.25);
            // di giorno i faretti sono accesi lo stesso: la merce si stacca dal fondo
            if tipo == VETRINA { dentro += r.colore * e_giorno * r.luce_lampada * 0.34 + e_giorno * r.propria * 0.1; }
            dentro += accesa * espo * r.propria * 2.0;
            // il sole che entra: una macchia chiara dove colpisce
        } else {
            dentro = e_giorno * 0.09 + accesa * espo * 0.42;
            if tipo == VETRINA {
                // interno piatto: la merce dell'insegna davanti a una parete scura, senza seguire lo sguardo
                let h = sill + q.y;
                let parete = mix(vec3(0.3, 0.22, 0.15), vec3(0.42, 0.4, 0.36), caso(seme >> 1u, 1u));
                var luce_ = 0.25 + 0.35 * smoothstep(0.6, 2.6, h);
                var c = parete;
                if vista < 70.0 {
                    let e = esposto(vec2(sx + q.x, h), merce, seme >> 1u, px);
                    c = mix(parete, min(e.c, vec3(1.0)), e.a);
                    luce_ = mix(luce_, 0.75, e.a);
                }
                dentro = c * luce_ * (e_giorno * 0.75 + accesa * espo * 1.25);
            }
        }
        // --- tende: ai lati, o velo intero
        let ct = caso(seme, 11u);
        if tipo != VETRINA && tipo != 6u {
            let par = q.x + d.x / max(d.z, 0.15) * 0.12;
            let pieghe = 0.5 + 0.5 * sin(par * 42.0 + 2.0 * sin(par * 9.0 + f32(seme)));
            var copre = 0.0;
            var tela = vec3(0.72, 0.7, 0.64);
            let lato = min(par, larga - par);
            if ct < 0.46 {
                // tende raccolte ai lati
                copre = smoothstep(0.02, -0.02, lato - larga * (0.12 + 0.12 * caso(seme, 12u)));
                if caso(seme, 13u) > 0.55 { tela = 0.45 + 0.25 * cos(6.28 * (caso(seme, 14u) + vec3(0.0, 0.12, 0.28))); }
            } else if ct < 0.68 {
                // velo bianco: si intravede la stanza
                copre = 0.5 + 0.32 * pieghe;
                if caso(seme, 15u) > 0.4 { copre *= step(q.y, alta * 0.52); }
            } else if ct > 0.93 {
                copre = 1.0;
                tela = 0.4 + 0.2 * cos(6.28 * (ct * 9.0 + vec3(0.0, 0.1, 0.25)));
            }
            let c = tela * (0.72 + 0.28 * pieghe);
            let velo = c * (e_giorno * 0.42 + accesa * espo * 0.34);
            dentro = mix(dentro, velo, copre);
        }
    } else if tipo == VETRATA {
        // piombi e vetri colorati, scuri da fuori di giorno
        let cella = floor(q / vec2(0.16, 0.2));
        let n = caso2(vec2<i32>(cella));
        let tinta = 0.5 + 0.5 * cos(6.28 * (n * 0.8 + vec3(0.0, 0.33, 0.67)));
        dentro = tinta * (e_giorno * 0.05 + vec3(1.0, 0.7, 0.4) * luci * espo * 14.0);
    } else if tipo == INDUSTRIALE {
        dentro = e_giorno * 0.16 + vec3(0.8, 0.95, 1.0) * accesa * espo * 0.2;
    } else {
        dentro = e_giorno * 0.05 + accesa * espo * 0.4;
    }
    dentro *= ombra;

    // --- riflesso: ogni lastra è un po' storta
    let storta = vec3(caso(seme, 21u) - 0.5, caso(seme, 22u) - 0.5, caso(seme, 23u) - 0.5) * 0.022;
    let onda = (rumore4_livello(q * 0.35 + f32(seme) * 0.1, 2.0).xyz - 0.5) * 0.03;
    let n = normalize(ng + storta + onda);
    let r = reflect(-v, n);
    var specchio = riflesso(in.p, r, 0.03);
    if vista < 220.0 && r.y > 0.0 { specchio = riflesso_monti(in.p, r, specchio); }
    // le case di fronte coprono la parte bassa del cielo
    let m = leggi_vicina(in.p + ng * 5.0);
    let alto = max(m.z - quota(in.p), 0.0) / 13.0;
    let piano = r.y / max(length(r.xz), 0.05);
    // la casa di fronte sta su un piano a 14 m: tetti di altezze diverse, muri di tinte diverse, finestre
    let t_f = 14.0 / max(dot(r, ng), 0.12);
    let x_f = dot(in.p.xz + r.xz * t_f, u.xz);
    let y_f = r.y * t_f + q.y;
    let casa_f = floor(x_f / 11.0);
    let c_f = caso2(vec2<i32>(i32(casa_f), i32(floor(quota(in.p) / 40.0))));
    let cima_f = alto * mix(0.78, 1.18, c_f);
    let coperto = smoothstep(cima_f + 0.03, cima_f - 0.03, piano) * step(0.05, alto);
    let w_f = abs(fract(vec2(x_f / 2.8, y_f / 3.0)) - 0.5) * vec2(2.8, 3.0);
    // lontano le finestre riflesse si fondono con il muro
    let vedo_f = 1.0 - smoothstep(20.0, 70.0, vista);
    let buca = smoothstep(0.62, 0.5, w_f.x) * smoothstep(0.88, 0.76, w_f.y) * vedo_f + 0.2 * (1.0 - vedo_f);
    // nel vetro grande dei negozi le finestre riflesse, storte e scure, sembrerebbero macchie: lì restano appena accennate
    let scuro_f = select(0.25, 0.8, tipo == VETRINA);
    let muro_f = mix(vec3(1.0, 0.86, 0.66), vec3(1.0, 0.97, 0.9), fract(c_f * 7.0)) * mix(0.75, 1.15, fract(c_f * 13.0)) * mix(1.0, scuro_f, buca);
    let fronte = luce_volta(vec3(-r.x, 0.2, -r.z)) * 0.55 * m.y + amb.luce.rgb * max(dot(normalize(vec3(-r.x, 0.0, -r.z)), amb.luce_dir.xyz), 0.0) * 0.2 * m.w;
    specchio = mix(specchio, fronte * muro_f, coperto * 0.95);
    // doppio vetro: quattro facce riflettono
    // quello delle vetrine è un vetro solo, antiriflesso
    let f0v = select(0.17, 0.06, tipo == VETRINA);
    let f = satura(f0v + (1.0 - f0v) * pow(1.0 - nv, 4.0));
    var c = dentro * (1.0 - f) * vec3(0.9, 0.93, 0.92) + specchio * f * mix(0.75, 1.0, ombra);

    // bagliore del sole e luci della notte
    s.colore = vec3(0.0);
    s.ruvido = 0.06;
    s.n = n;
    let nl = dot(n, amb.luce_dir.xyz);
    if nl > 0.0 && f > 0.0 {
        let vis = visibilita(in.p, ng, in.position, true);
        c += una_luce(s, vec3(0.085), vec3(0.0), amb.luce_dir.xyz, amb.luce.rgb * vis.sole, 0.0002);
    }
    if luci > 0.0 { c += lampade(s, vec3(0.085), vec3(0.0)); }
    c += faro_moto(s, vec3(0.085), vec3(0.0));

    // --- parti opache: telaio e tapparella
    let opaco = max(legno, tapparella);
    if opaco > 0.003 {
        var k = s;
        k.n = ng;
        k.colore = telaio;
        k.ruvido = 0.45;
        k.ao = ombra * 0.85;
        if tapparella > legno {
            let vedo = 1.0 - smoothstep(0.25, 0.7, px / 0.05);
            let st = fract(q.y / 0.05);
            k.colore = mix(vec3(0.6, 0.58, 0.53), telaio * 0.6 + 0.25, 0.5) * mix(0.9, mix(0.45, 1.0, smoothstep(0.0, 0.3, st)), vedo);
            // la luce filtra tra le stecche
            k.luce_propria = accesa * espo * 0.05 * mix(1.0, step(st, 0.12) * 5.0, vedo);
        }
        c = mix(c, illumina(k), opaco);
    }
    return vec4(min(aria(c, in.p), vec3(600.0)), 1.0);
}
