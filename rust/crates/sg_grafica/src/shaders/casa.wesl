// Muri, tetti, persiane, cornici, porte, balconi, recinzioni: tutto ciò che di una casa non è vetro.
import package::shaders::mondo::{amb, satura, quota, rumore4, rumore4_livello, caso1, caso2, esposizione, luci_accese, tempo, mat_colore, ripeti, aria, PI};
import package::shaders::luce::{Punto, punto_nuovo, illumina, bagna};
import package::shaders::strati::{Materia, leggi, leggi_vario, mescola_altezza, terna};
import package::shaders::suolo::quanta_neve;
import package::shaders::case::{Entra, Passa, passa, resta, rada, seme_finestra, luce_stanza};
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;

const NEVE: i32 = 32;

@vertex
fn vertex(v: Entra) -> Passa { return passa(v); }

/// Due letture spostate ma non girate: le file di tegole e di sassi restano orizzontali.
fn leggi_fila(strato: i32, uv: vec2<f32>, seme: vec2<f32>) -> Materia {
    let t = smoothstep(0.4, 0.6, rumore4(seme).x);
    return mescola_altezza(leggi(strato, uv), leggi(strato, uv + vec2(0.47, 0.5)), t, 0.3);
}

/// Copertura di un rettangolo centrato in 0 con mezzi lati m, sfumata sulla misura del pixel.
fn dentro(q: vec2<f32>, m: vec2<f32>, px: vec2<f32>) -> f32 {
    let d = (m - abs(q)) / max(px, vec2(1e-4)) + 0.5;
    return satura(d.x) * satura(d.y);
}

/// Media su un pixel di un'onda quadra larga `parte` del periodo 1.
fn righe(x: f32, parte: f32, px: f32) -> f32 {
    let w = max(px, 1e-4);
    let a = (x - 0.5 * w);
    let b = (x + 0.5 * w);
    let i = (floor(b) * parte + min(fract(b), parte)) - (floor(a) * parte + min(fract(a), parte));
    return satura(i / w);
}

@fragment
fn fragment(in: Passa) -> @location(0) vec4<f32> {
    let modo = in.dati.y;
    let px = fwidth(in.uv);
    if !resta(in.position.xy, in.sfuma) || !rada(in.position.xy, in.dati, in.extra) { discard; }
    let strato = i32(in.dati.x);
    let dati = strati[strato];
    let seme = f32(in.dati.w);
    let ng = normalize(in.n);
    let vista = distance(view.world_position, in.p);
    var uv = in.uv * dati.x;
    var s = punto_nuovo();
    s.p = in.p;
    s.v = normalize(view.world_position - in.p);
    s.pixel = in.position;
    s.ng = ng;
    // tinta chiusa in un byte: radice, diviso 4
    var tinta = in.colore.rgb * in.colore.rgb * 4.0;
    var ao = in.colore.a;
    var sporco = in.sporco;
    var m: Materia;
    var emette = vec3(0.0);
    var vetro = 0.0;

    if modo == 5u {
        // facciata lontana: uv = campate e piani; sporco e ao portano la misura vera del modulo
        let modulo = vec2(in.sporco * 12.0, in.colore.a * 8.0);
        let cella = floor(in.uv);
        let q = (in.uv - cella - 0.5) * modulo;
        let fp = px * modulo;
        let mezza = vec2(f32(in.extra.x), f32(in.extra.y)) / 255.0 * 2.5;
        m.colore = textureSampleLevel(mat_colore, ripeti, vec2(0.5), strato, 9.0).rgb;
        m.n = vec3(0.0, 0.0, 1.0);
        m.ruvido = 0.9;
        m.ao = 1.0;
        ao = 0.92;
        sporco = 0.15;
        let centro = vec2(q.x, q.y - 0.12);
        var f = dentro(centro, mezza, fp);
        // troppo piccola per vederla: resta la media
        let media = 4.0 * mezza.x * mezza.y / (modulo.x * modulo.y);
        let lontana = smoothstep(0.35, 0.9, max(px.x, px.y));
        f = mix(f, media, lontana) * step(0.0, in.uv.y);
        let sf = seme_finestra(in.dati.w, u32(max(cella.x, 0.0)), u32(max(cella.y, 0.0)) + 4u);
        let k = select(1.0, fract(f32(sf) * 0.37), in.uv.y >= 0.0);
        if in.extra.z == 1u {
            // persiane aperte ai lati, chiuse ogni tanto
            let anta = dentro(vec2(abs(centro.x) - mezza.x * 1.5, centro.y), vec2(mezza.x * 0.5, mezza.y), fp);
            let c = vec3(0.075, 0.09, 0.062);
            tinta = mix(tinta, c / max(m.colore, vec3(0.05)), mix(anta, media, lontana) * 0.85);
            if k < 0.2 && lontana < 0.5 { tinta = mix(tinta, c / max(m.colore, vec3(0.05)), f); f = 0.0; }
        } else if in.extra.z == 3u {
            // balconi lunghi: ombra sotto la soletta e parapetto
            let b = dentro(vec2(0.0, q.y + modulo.y * 0.5 - 0.5), vec2(9.0, 0.5), fp);
            let o = dentro(vec2(0.0, q.y - modulo.y * 0.5 + 0.35), vec2(9.0, 0.35), fp);
            tinta *= mix(1.0, 1.1, b) * mix(1.0, 0.55, o);
            f *= 1.0 - b * 0.7;
        }
        vetro = f;
        if luci_accese() > 0.0 {
            var l = luce_stanza(sf, tempo());
            // da lontanissimo ogni pixel tiene la luce di una stanza sola: la città resta fatta di puntini
            emette = l * f * luci_accese() * esposizione() * 0.75;
        }
    } else if modo == 4u {
        m = leggi_fila(strato, uv, in.uv / 9.0 + seme);
    } else if vista < 260.0 && (modo == 1u || modo == 6u) {
        // solo l'intonaco si può girare: sassi e lastre hanno le loro file
        if strato >= 7 && strato <= 9 { m = leggi_vario(strato, uv, in.uv / 7.0 + seme * 0.13); }
        else {
            // le pietre dei muri ticinesi sono più piccole di quelle della fotografia
            if strato == 10 || strato == 11 { uv *= 1.55; }
            m = leggi_fila(strato, uv, in.uv / 7.0 + seme * 0.13);
        }
    } else if modo == 11u {
        // appoggiata: il disegno viene dall'alto, i fianchi non si stirano
        uv = (in.p.xz + amb.origine.xz) * 0.25;
        m = leggi(NEVE, uv);
    } else {
        m = leggi(strato, uv);
    }

    if modo == 1u || modo == 6u {
        // intonaco: macchie larghe, colature verticali e terra schizzata dove il vertice dice che è sporco
        let eta = f32(in.extra.x) / 255.0;
        let r = rumore4(in.uv / vec2(11.0, 7.0) + seme * 0.17);
        // colature: strisce sottili e lunghe
        let cola = rumore4(vec2(in.uv.x / 2.6 + seme * 0.31, in.uv.y / 38.0));
        let fino = rumore4(in.uv / 1.7 + seme * 0.07);
        tinta *= 1.0 + (r.x - 0.5) * mix(0.1, 0.26, eta) + (r.y - 0.5) * 0.08;
        tinta = mix(tinta, tinta * vec3(1.03, 0.99, 0.93), r.z * eta);
        // rappezzi: riquadri rifatti con un intonaco di un altro colore, dai bordi storti
        if modo == 1u && vista < 140.0 && strato >= 7 && strato <= 9 {
            let q = (in.uv + (fino.xy - 0.5) * 0.12) / vec2(3.7, 2.6) + seme * 0.37;
            let k = floor(q);
            let h = caso2(vec2<i32>(k) + vec2<i32>(i32(seme), 5));
            if h < 0.2 * eta {
                let f = abs(fract(q) - 0.5 - (vec2(fract(h * 71.0), fract(h * 113.0)) - 0.5) * 0.4);
                let m = vec2(0.1 + 0.16 * fract(h * 37.0), 0.1 + 0.2 * fract(h * 53.0));
                let d = max(f.x - m.x, f.y - m.y);
                let dentro_ = smoothstep(0.012, -0.012, d);
                let grigio_ = vec3(dot(tinta, vec3(0.33)));
                tinta = mix(tinta, mix(tinta, grigio_, 0.45) * mix(0.84, 1.14, fract(h * 19.0)), dentro_ * 0.8);
                tinta *= 1.0 - 0.18 * smoothstep(0.02, 0.0, abs(d));
            }
        }
        let strisce = smoothstep(0.42, 0.74, cola.z * 0.6 + cola.y * 0.4);
        let quanto = satura(sporco * sporco * (0.25 + 0.95 * strisce + 0.5 * (fino.y - 0.3)) * (0.5 + 0.75 * eta));
        tinta = mix(tinta, tinta * vec3(0.5, 0.46, 0.41), quanto);
        if modo == 6u {
            // giunti orizzontali ogni 40 cm e verticali sfalsati
            let riga = in.uv.y / 0.4;
            let sfalsa = select(0.0, 0.5, fract(floor(riga) * 0.5) > 0.25);
            let g = max(1.0 - righe(riga + 0.04, 0.92, px.y / 0.4), 1.0 - righe(in.uv.x / 0.85 + sfalsa, 0.96, px.x / 0.85));
            tinta *= mix(1.0, 0.45, g);
            let sasso = caso2(vec2<i32>(floor(vec2(in.uv.x / 0.85 + sfalsa, riga))));
            tinta *= 0.92 + 0.16 * sasso;
        }
    } else if modo == 2u {
        // anta di persiana: telaio e stecche inclinate
        let l = vec2(f32(in.extra.x), f32(in.extra.y)) * 0.02;
        let bordo = min(min(in.uv.x, l.x - in.uv.x), min(in.uv.y, l.y - in.uv.y));
        let traversa = abs(in.uv.y - l.y * 0.48);
        let campo = satura((min(bordo - 0.055, traversa - 0.045)) / max(px.x, 0.002));
        let passo = 0.052;
        let f = fract(in.uv.y / passo);
        let vedo = 1.0 - smoothstep(0.25, 0.7, px.y / passo);
        // la stecca sporge in basso e lascia una fessura scura
        tinta *= mix(1.0, mix(0.72, mix(0.28, 1.08, smoothstep(0.05, 0.4, f)), vedo), campo);
        m.n = normalize(vec3(0.0, mix(0.0, -0.55, campo * vedo), 1.0));
        m.colore = vec3(0.578);
        m.ruvido = 0.62;
        let consumo = rumore4(in.uv * vec2(0.9, 0.35) + seme * 0.11);
        tinta *= 0.84 + 0.32 * consumo.y;
        tinta = mix(tinta, vec3(dot(tinta, vec3(0.33))) * 1.25, consumo.x * 0.3);
        uv = in.uv;
    } else if modo == 8u {
        // porta di legno a due ante con riquadri
        let l = vec2(f32(in.extra.x), f32(in.extra.y)) * 0.02;
        let ante = select(1.0, 2.0, l.x > 1.15);
        let a = vec2(fract(in.uv.x / l.x * ante) * l.x / ante, in.uv.y);
        let la = l.x / ante;
        let n = floor(l.y / 0.85);
        let c = vec2(a.x - la * 0.5, (fract(in.uv.y / l.y * n) - 0.5) * l.y / n);
        let d = max(abs(c.x) - (la * 0.5 - 0.11), abs(c.y) - (l.y / n * 0.5 - 0.09));
        let cornice = smoothstep(0.022, 0.0, abs(d));
        tinta *= mix(1.0, 0.45, cornice) * mix(1.06, 0.9, step(d, 0.0));
        let fessura = smoothstep(0.012, 0.004, min(a.x, la - a.x));
        tinta *= mix(1.0, 0.25, fessura);
        // maniglia d'ottone
        let h = distance(vec2(abs(in.uv.x - l.x * 0.5) - 0.07 * (ante - 1.0) - select(l.x * 0.5 - 0.1, 0.0, ante > 1.5), in.uv.y), vec2(0.0, 1.05));
        if h < 0.035 { m.colore = vec3(0.55, 0.42, 0.18); tinta = vec3(1.0); m.ruvido = 0.35; s.metallo = 1.0; }
        m.ruvido = min(m.ruvido, 0.55);
    } else if modo == 9u {
        let f = fract(in.uv.y / 0.14);
        let vedo = 1.0 - smoothstep(0.25, 0.7, px.y / 0.14);
        tinta *= mix(0.94, mix(0.5, 1.0, smoothstep(0.0, 0.14, f)), vedo);
        m.n = normalize(vec3(0.0, mix(0.0, 0.3, vedo) * (0.5 - f), 1.0));
        m.ruvido = 0.5;
    } else if modo == 7u {
        // righe larghe 16 cm, avorio e colore
        let r = righe(in.uv.x / 0.32, 0.5, px.x / 0.32);
        tinta = mix(tinta, vec3(1.35, 1.28, 1.12), r);
        s.passa = m.colore * tinta * 0.25;
    } else if modo == 10u {
        // siepe: ciuffi di foglie dal rumore
        let a = rumore4(in.uv / 1.3 + seme);
        let b = rumore4(in.uv / 0.45 + seme * 0.3);
        let h = a.y * 0.55 + b.y * 0.45;
        tinta *= mix(0.35, 1.5, smoothstep(0.3, 0.72, h));
        tinta *= mix(vec3(0.9, 1.0, 0.8), vec3(1.2, 1.1, 0.7), a.z);
        ao *= mix(0.45, 1.0, smoothstep(0.25, 0.6, h));
        m.n = normalize(vec3((a.zw - 0.5) * 1.4 + (b.zy - 0.5) * 1.2, 1.0));
        m.ruvido = 0.75;
        s.passa = vec3(0.03, 0.05, 0.012);
    }

    // l'intonaco delle fotografie è più mosso di quello vero
    if strato >= 7 && strato <= 9 { m.n = normalize(vec3(m.n.xy * select(0.42, 0.75, strato == 9), m.n.z)); m.ao = mix(1.0, m.ao, 0.6); }
    s.n = normalize(terna(ng, in.p, uv) * m.n);
    if any(s.n != s.n) { s.n = ng; }
    s.colore = min(m.colore * tinta, vec3(0.92));
    s.ruvido = m.ruvido;
    s.ao = m.ao * ao;
    if strato == 20 { s.metallo = 0.65; s.ruvido = 0.45; }

    if modo == 4u {
        // muschio e licheni verso nord e sulle falde vecchie
        let r = rumore4(in.uv / 5.3 + seme);
        let verde = smoothstep(0.55, 0.8, r.x * 0.6 + r.y * 0.4 + max(-ng.z, 0.0) * 0.22);
        s.colore = mix(s.colore, vec3(0.085, 0.09, 0.045), verde * 0.4);
        // coppi cambiati negli anni: file più chiare e più scure, chiazze
        let fila = caso2(vec2<i32>(floor(vec2(in.uv.x / 0.21, in.uv.y / 0.36))) + vec2<i32>(i32(seme)));
        let vedo = 1.0 - smoothstep(0.06, 0.22, max(px.x, px.y));
        s.colore *= (0.84 + 0.3 * r.z) * mix(1.0, 0.72 + 0.56 * fila, vedo * 0.8);
        let grigio = dot(s.colore, vec3(0.3, 0.6, 0.1));
        s.colore = mix(s.colore, vec3(grigio) * vec3(1.05, 1.0, 0.92), 0.12 + 0.3 * r.y);
    }
    if vetro > 0.0 {
        // finestre lontane: scure, un po' di cielo
        let c = vec3(0.03, 0.034, 0.04);
        s.colore = mix(s.colore, c, vetro);
        s.ruvido = mix(s.ruvido, 0.28, vetro);
    }
    if modo == 4u || modo == 5u {
        // da lontano restano i colori d'insieme: tetti rossi e bruni, facciate con il loro tono
        let k = smoothstep(500.0, 3500.0, vista);
        let g = dot(s.colore, vec3(0.3, 0.6, 0.1));
        s.colore = max(mix(vec3(g), s.colore, 1.0 + k * select(0.5, 0.95, modo == 4u)), vec3(0.01));
        s.colore *= 1.0 - 0.12 * k;
    }
    let su = satura(ng.y * 2.0 - 0.4);
    if su > 0.0 {
        let neve = quanta_neve(in.p.xz + amb.origine.xz, mix(ng, vec3(0.0, 1.0, 0.0), 0.35), quota(in.p)) * smoothstep(0.1, 0.5, ng.y);
        if neve > 0.01 {
            let v = leggi(NEVE, (in.p.xz + amb.origine.xz) * 0.25);
            let t = satura(neve * 1.6 - (1.0 - m.altezza) * 0.6);
            s.colore = mix(s.colore, v.colore, t);
            s.ruvido = mix(s.ruvido, 0.75, t);
            s.n = normalize(mix(s.n, ng, t));
        }
    }
    if amb.suolo.z > 0.05 && su <= 0.0 && modo < 7u && vista < 300.0 {
        // neve portata dal vento, attaccata ai muri a chiazze: di più in basso e verso nord-ovest
        let r = rumore4(in.uv / vec2(2.3, 1.4) + seme * 0.21);
        let vento_ = 0.35 + 0.65 * satura(dot(ng.xz, vec2(-0.6, -0.8)));
        let t = amb.suolo.z * vento_ * smoothstep(0.6, 0.82, r.y * 0.55 + r.z * 0.45 + sporco * 0.16);
        s.colore = mix(s.colore, vec3(0.78, 0.8, 0.83), t * 0.75);
    }
    bagna(&s, amb.suolo.x * mix(0.25, 1.0, su), dati.y);
    // luce delle lampade del portico già cotta nel vertice: extra.w = lux / 2
    if in.extra.w > 0u && modo < 2u { emette += s.colore * s.ao * vec3(1.0, 0.72, 0.42) * (f32(in.extra.w) * 2.0 / PI * luci_accese() * esposizione()); }
    s.luce_propria = emette;
    return vec4(min(aria(illumina(s), s.p), vec3(600.0)), 1.0);
}
