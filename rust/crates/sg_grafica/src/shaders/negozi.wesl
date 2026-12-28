// Che cosa si vede in vetrina: ogni genere di negozio ha la sua merce davanti al vetro e la sua parete in fondo.
// I numeri dei generi sono quelli di `Merce` in insegne.rs. Tutto è disegnato con rettangoli e dischi in metri.
import package::shaders::mondo::{satura, caso1};

fn caso_n(seme: u32, n: u32) -> f32 { return caso1(seme * 131u + n * 7919u + 17u); }

/// Riquadro (0-1): 1 dentro, bordo netto sulla misura del pixel.
fn riquadro(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>, px: f32) -> f32 {
    let d = min(q - a, b - q) / max(px, 1e-4) + 0.5;
    return satura(min(d.x, d.y));
}
fn ovale(q: vec2<f32>, c: vec2<f32>, r: vec2<f32>, px: f32) -> f32 {
    let d = length((q - c) / r);
    return satura((1.0 - d) * min(r.x, r.y) / max(px, 1e-4) + 0.5);
}

/// Colori delle cose in vendita: quasi tutti spenti, qualcuno vivo.
fn tinta_merce(k: f32, seme: f32) -> vec3<f32> {
    let tono = 0.5 + 0.5 * cos(6.28 * (k * 0.3 + seme * 0.13 + vec3(0.0, 0.2, 0.42)));
    let vivo = fract(k * 7.3);
    return mix(vec3(0.5, 0.44, 0.36) * (0.35 + 0.9 * fract(k * 13.7)), tono * 0.6 + 0.04, vivo * vivo * 0.8);
}
/// Colori vivi (copertine, vestiti, scatole).
fn vivo(k: f32) -> vec3<f32> {
    let c = 0.5 + 0.5 * cos(6.28 * (k + vec3(0.0, 0.36, 0.64)));
    // mai fosforescenti: tinte da stoffa e da carta stampata
    let t = mix(vec3(dot(c * c, vec3(0.3, 0.6, 0.1))), c * c, 0.62) * mix(0.35, 0.62, fract(k * 9.1)) + 0.02;
    return mix(t, vec3(0.56, 0.52, 0.44), step(0.7, fract(k * 5.7)) * 0.85);
}

struct Oggetto { c: vec3<f32>, a: f32 }

fn sopra(o: ptr<function, Oggetto>, c: vec3<f32>, a: f32) {
    (*o).c = mix((*o).c, c, a);
    (*o).a = max((*o).a, a);
}

/// Scaffali pieni: `passo` larghezza delle cose, `alto` distanza tra i ripiani.
fn ripiani(q: vec2<f32>, seme: u32, passo: f32, alto: f32, genere: u32, px: f32) -> vec3<f32> {
    let riga = floor(q.y / alto);
    let f = q.y - riga * alto;
    let k = floor(q.x / passo);
    let n = u32(k + 60.0) * 37u + u32(riga + 9.0) * 101u + seme;
    let x = q.x - k * passo;
    var c = vec3(0.13, 0.1, 0.075);
    let h = alto * (0.5 + 0.32 * caso1(n));
    if genere == 2u {
        // bottiglie: corpo, collo, etichetta
        let vetro = select(vec3(0.03, 0.07, 0.035), vec3(0.11, 0.03, 0.03), caso1(n + 1u) > 0.45);
        let m = passo * 0.5;
        c = mix(c, vetro, riquadro(vec2(x, f), vec2(m - 0.036, 0.03), vec2(m + 0.036, 0.23), px));
        c = mix(c, vetro, riquadro(vec2(x, f), vec2(m - 0.013, 0.22), vec2(m + 0.013, 0.32), px));
        c = mix(c, mix(vec3(0.75, 0.7, 0.55), vivo(caso1(n + 2u)), 0.25), riquadro(vec2(x, f), vec2(m - 0.034, 0.08), vec2(m + 0.034, 0.16), px));
    } else {
        var t = vivo(caso1(n + 3u));
        if genere == 6u { t = mix(vec3(0.75, 0.78, 0.76), t, 0.35 * step(0.5, caso1(n + 4u))); }
        if genere == 8u { t = mix(vec3(0.3, 0.32, 0.34), t, step(0.55, caso1(n + 4u))); }
        c = mix(c, t * (0.85 + 0.15 * step(0.5, fract(f * 11.0))), riquadro(vec2(x, f), vec2(0.008, 0.025), vec2(passo - 0.008, 0.025 + h), px));
    }
    c = mix(c, vec3(0.3, 0.22, 0.15), 1.0 - smoothstep(0.02, 0.03, f));
    // da lontano la merce diventa una tinta sola
    return mix(c, vec3(0.2, 0.15, 0.11), smoothstep(passo * 1.0, passo * 3.2, px));
}

/// La parete di fondo.
fn parete_negozio(p: vec2<f32>, largo: f32, genere: u32, seme: u32, px: f32) -> vec3<f32> {
    let h = caso_n(seme, 41u);
    var muro = mix(vec3(0.6, 0.55, 0.46), vec3(0.42, 0.33, 0.24), step(0.5, h));
    var c = muro;
    if genere == 1u { return ripiani(p, seme, 0.062, 0.34, 1u, px); }
    if genere == 2u { return mix(ripiani(p, seme, 0.1, 0.36, 2u, px), muro * 0.6, step(2.3, p.y)); }
    if genere == 6u { return mix(ripiani(p, seme, 0.11, 0.3, 6u, px), vec3(0.6, 0.66, 0.63), step(2.25, p.y)); }
    if genere == 8u {
        // pannello forato con gli attrezzi
        c = vec3(0.42, 0.36, 0.26);
        let k = floor(p / vec2(0.24, 0.42));
        let f = p - k * vec2(0.24, 0.42);
        let n = u32(k.x + 40.0) * 13u + u32(k.y + 5.0) * 71u + seme;
        c = mix(c, vivo(caso1(n)) * 0.8, riquadro(f, vec2(0.1, 0.04), vec2(0.135, 0.24), px));
        c = mix(c, vec3(0.32, 0.34, 0.36), riquadro(f, vec2(0.05, 0.24), vec2(0.06 + 0.14 * caso1(n + 1u), 0.3 + 0.06 * caso1(n + 2u)), px));
        return c;
    }
    if genere == 9u {
        // bar: bottigliera, specchio, macchina del caffè
        c = vec3(0.24, 0.13, 0.075);
        let q = p - vec2(largo * 0.18, 1.25);
        if q.x > 0.0 && q.x < largo * 0.6 && q.y > 0.0 && q.y < 0.95 { c = ripiani(q, seme, 0.095, 0.4, 2u, px) * 1.3; }
        c = mix(c, vec3(0.55, 0.57, 0.58), riquadro(p, vec2(largo * 0.8, 1.1), vec2(largo * 0.8 + 0.6, 1.5), px));
        return c;
    }
    if genere == 3u {
        // piastrelle bianche e salumi appesi
        let f = abs(fract(p / 0.15) - 0.5);
        c = vec3(0.4, 0.39, 0.35) * mix(1.0, 0.72, step(0.46, max(f.x, f.y)) * (1.0 - smoothstep(0.02, 0.08, px)));
        let k = floor(p.x / 0.17);
        let n = u32(k + 9.0) * 19u + seme;
        let lungo = 0.16 + 0.16 * caso1(n);
        c = mix(c, mix(vec3(0.28, 0.07, 0.045), vec3(0.42, 0.2, 0.13), caso1(n + 1u)), ovale(p, vec2((k + 0.5) * 0.17, 2.1 - lungo), vec2(0.05, lungo), px));
        return mix(c, vec3(0.2, 0.2, 0.21), riquadro(p, vec2(0.0, 2.09), vec2(largo, 2.12), px));
    }
    if genere == 4u || genere == 10u {
        c = select(vec3(0.5, 0.36, 0.22), vec3(0.4, 0.44, 0.3), genere == 10u);
        if p.y > 0.8 && p.y < 2.1 {
            let k = floor(vec2(p.x / 0.3, p.y / 0.42));
            let f = p - k * vec2(0.3, 0.42);
            let n = u32(k.x + 9.0) * 23u + u32(k.y) * 57u + seme;
            c = vec3(0.24, 0.15, 0.08);
            let pane = mix(vec3(0.5, 0.27, 0.1), vec3(0.66, 0.44, 0.2), caso1(n));
            c = mix(c, select(pane, vivo(caso1(n + 1u)), genere == 10u), ovale(f, vec2(0.15, 0.13), vec2(0.125, 0.09), px));
            c = mix(c, vec3(0.42, 0.29, 0.17), 1.0 - smoothstep(0.03, 0.04, f.y));
        }
        return c;
    }
    if genere == 11u {
        // manifesti in fila
        let k = floor(p.x / 0.9);
        let f = vec2(p.x - k * 0.9, p.y - 1.0);
        let n = u32(k + 9.0) * 31u + seme;
        c = mix(vec3(0.6, 0.6, 0.57), mix(vec3(0.12, 0.32, 0.5), vivo(caso1(n)), smoothstep(0.35, 0.5, f.y)), riquadro(f, vec2(0.1, 0.0), vec2(0.8, 1.05), px));
        return c;
    }
    // quadro grande e uno scaffale basso
    c = mix(c, vivo(h * 3.0) * 0.8, riquadro(p, vec2(largo * 0.55, 1.1), vec2(largo * 0.55 + 0.9, 1.9), px));
    if p.y < 1.5 && p.x < largo * 0.45 { c = ripiani(p, seme, select(0.22, 0.3, genere == 12u), 0.38, genere, px); }
    return c;
}

/// La merce esposta, su un piano vicino al vetro. `base` = altezza della pedana.
fn esposto(q: vec2<f32>, genere: u32, seme: u32, px: f32) -> Oggetto {
    var o: Oggetto;
    let base = 0.34;
    let legno = mix(vec3(0.34, 0.23, 0.14), vec3(0.5, 0.48, 0.43), step(0.55, caso_n(seme, 7u)));
    sopra(&o, legno, riquadro(q, vec2(-1.0, 0.0), vec2(40.0, base), px));
    let y = q.y - base;
    if genere == 0u {
        // abbigliamento: manichini
        let k = floor(q.x / 0.95);
        let n = u32(k + 9.0) * 53u + seme;
        let x = abs(q.x - (k + 0.5) * 0.95 - (caso1(n) - 0.5) * 0.25);
        var largo = -1.0;
        var v = vec3(0.52, 0.44, 0.35);
        if y < 0.78 { largo = mix(0.2, 0.13, y / 0.78) * mix(0.7, 1.25, step(0.5, caso1(n + 3u))); v = vivo(caso1(n + 2u)) * 0.7; }
        else if y < 1.3 { largo = 0.13 + 0.09 * smoothstep(0.78, 1.22, y); v = vivo(caso1(n + 1u)); }
        else if y < 1.36 { largo = 0.045; }
        else if y < 1.6 { largo = sqrt(max(0.0144 - (y - 1.48) * (y - 1.48), 0.0)) * 0.85; }
        sopra(&o, v * (0.7 + 0.4 * satura(1.0 - x * 4.0)), satura((largo - x) / px + 0.5) * step(0.0, y));
    } else if genere == 1u {
        // libri: copertine in piedi su due gradini
        for (var g = 0u; g < 2u; g++) {
            let yg = y - f32(1u - g) * 0.34;
            sopra(&o, legno * 0.8, riquadro(vec2(q.x, yg), vec2(-1.0, -0.34), vec2(40.0, 0.0), px));
            let k = floor(q.x / 0.23 + f32(g) * 0.5);
            let x = q.x - (k - f32(g) * 0.5) * 0.23;
            let n = u32(k + 9.0) * 17u + g * 91u + seme;
            let f = riquadro(vec2(x, yg), vec2(0.03, 0.0), vec2(0.19, 0.23 + 0.04 * caso1(n)), px);
            var t = vivo(caso1(n + 1u));
            t = mix(t, vec3(0.75, 0.72, 0.64), riquadro(vec2(x, yg), vec2(0.055, 0.14), vec2(0.165, 0.18), px));
            sopra(&o, t, f);
        }
    } else if genere == 2u {
        // enoteca: cassette con le bottiglie in piedi, su tre altezze
        let k = floor(q.x / 0.62);
        let n0 = u32(k + 9.0) * 7u + seme;
        let h = 0.1 + 0.38 * caso1(n0);
        let x = q.x - k * 0.62;
        sopra(&o, vec3(0.36, 0.24, 0.13) * (0.8 + 0.3 * step(0.5, fract(y * 9.0))), riquadro(vec2(x, y), vec2(0.03, 0.0), vec2(0.59, h), px));
        let b = floor((x - 0.07) / 0.1);
        let xb = x - 0.07 - (b + 0.5) * 0.1;
        let n = n0 * 31u + u32(b + 3.0);
        if b >= 0.0 && b < 5.0 {
            let v = select(vec3(0.025, 0.06, 0.03), vec3(0.12, 0.025, 0.03), caso1(n) > 0.4);
            let z = y - h;
            sopra(&o, v + vec3(0.12) * smoothstep(0.012, 0.0, abs(xb + 0.018)), riquadro(vec2(xb, z), vec2(-0.038, 0.0), vec2(0.038, 0.21), px));
            sopra(&o, v, riquadro(vec2(xb, z), vec2(-0.014, 0.2), vec2(0.014, 0.31), px));
            sopra(&o, vec3(0.72, 0.66, 0.5), riquadro(vec2(xb, z), vec2(-0.036, 0.06), vec2(0.036, 0.14), px));
            sopra(&o, vivo(caso1(n + 1u)) * 0.7, riquadro(vec2(xb, z), vec2(-0.015, 0.27), vec2(0.015, 0.315), px));
        }
    } else if genere == 3u {
        // salumeria: banco frigo con forme e affettati, salami appesi
        sopra(&o, vec3(0.34, 0.35, 0.35), riquadro(vec2(q.x, y), vec2(-1.0, 0.0), vec2(40.0, 0.42), px));
        let k = floor(q.x / 0.36);
        let n = u32(k + 9.0) * 41u + seme;
        let x = q.x - (k + 0.5) * 0.36;
        if caso1(n) > 0.5 {
            sopra(&o, vec3(0.7, 0.48, 0.16), riquadro(vec2(x, y), vec2(-0.15, 0.42), vec2(0.15, 0.54), px));
            sopra(&o, vec3(0.78, 0.64, 0.34), riquadro(vec2(x, y), vec2(-0.02, 0.44), vec2(0.15, 0.54), px));
        } else {
            sopra(&o, vec3(0.46, 0.12, 0.09), ovale(vec2(x, y), vec2(0.0, 0.5), vec2(0.15, 0.085), px));
            sopra(&o, vec3(0.7, 0.42, 0.34), ovale(vec2(x, y), vec2(0.1, 0.5), vec2(0.045, 0.075), px));
        }
        let j = floor(q.x / 0.15);
        let m = u32(j + 9.0) * 29u + seme;
        let l = 0.13 + 0.13 * caso1(m);
        let alto = 2.32 - base;
        if caso1(m + 5u) > 0.25 {
            sopra(&o, vec3(0.5, 0.44, 0.34), riquadro(vec2(q.x - (j + 0.5) * 0.15, y), vec2(-0.004, alto - 0.12), vec2(0.004, alto), px));
            sopra(&o, mix(vec3(0.3, 0.07, 0.045), vec3(0.5, 0.26, 0.18), caso1(m + 1u)), ovale(vec2(q.x - (j + 0.5) * 0.15, y), vec2(0.0, alto - 0.1 - l), vec2(0.042, l), px));
        }
    } else if genere == 4u {
        // pane e dolci su tre gradini, in ceste
        let g = floor(y / 0.27);
        if y > 0.0 && g < 3.0 {
            let k = floor(q.x / 0.34 + g * 0.5);
            let f = vec2(q.x - (k - g * 0.5) * 0.34, y - g * 0.27);
            let n = u32(k + 9.0) * 37u + u32(g) * 61u + seme;
            sopra(&o, vec3(0.2, 0.13, 0.07), 1.0);
            sopra(&o, vec3(0.44, 0.28, 0.13) * (0.8 + 0.4 * step(0.5, fract((f.x + f.y) * 22.0))), riquadro(f, vec2(0.02, 0.0), vec2(0.32, 0.1), px));
            let dolce = caso1(n + 2u) > 0.7;
            for (var i = 0u; i < 3u; i++) {
                let c = vec2(0.08 + f32(i) * 0.09, 0.12 + 0.02 * caso1(n + i));
                var t = mix(vec3(0.48, 0.24, 0.08), vec3(0.72, 0.46, 0.2), caso1(n + 7u + i));
                if dolce { t = mix(vec3(0.7, 0.24, 0.3), vec3(0.75, 0.66, 0.5), caso1(n + 11u + i)); }
                sopra(&o, t * (0.75 + 0.5 * satura((f.y - 0.08) * 8.0)), ovale(f, c, vec2(0.062, 0.05), px));
            }
        }
    } else if genere == 5u {
        // fiori nei secchi
        let k = floor(q.x / 0.38);
        let n = u32(k + 9.0) * 43u + seme;
        let x = q.x - (k + 0.5) * 0.38;
        let h = 0.05 + 0.4 * caso1(n);
        sopra(&o, vec3(0.3, 0.32, 0.32), riquadro(vec2(x, y), vec2(-0.12, 0.0), vec2(0.12, h + 0.24), px));
        sopra(&o, vec3(0.05, 0.13, 0.035), ovale(vec2(x, y), vec2(0.0, h + 0.4), vec2(0.17, 0.2), px));
        let t = vivo(caso1(n + 1u));
        for (var i = 0u; i < 6u; i++) {
            let c = vec2((caso1(n + i * 3u + 5u) - 0.5) * 0.3, h + 0.38 + 0.22 * caso1(n + i * 3u + 6u));
            sopra(&o, mix(t, vec3(0.85, 0.8, 0.7), 0.35 * caso1(n + i)), ovale(vec2(x, y), c, vec2(0.05), px));
        }
    } else if genere == 6u {
        // farmacia e profumeria: file di scatole chiare
        let g = floor(y / 0.24);
        if y > 0.0 && g < 4.0 {
            let k = floor(q.x / 0.13);
            let f = vec2(q.x - k * 0.13, y - g * 0.24);
            let n = u32(k + 9.0) * 11u + u32(g) * 83u + seme;
            sopra(&o, vec3(0.5, 0.56, 0.53), riquadro(f, vec2(-1.0, 0.0), vec2(1.0, 0.015), px));
            let t = mix(vec3(0.76, 0.78, 0.76), vivo(caso1(n)), 0.45 * step(0.4, caso1(n + 1u)));
            var b = riquadro(f, vec2(0.015, 0.015), vec2(0.115, 0.08 + 0.12 * caso1(n + 2u)), px);
            sopra(&o, mix(t, vec3(0.08, 0.36, 0.2), step(abs(f.y - 0.05), 0.01)), b * step(0.12, caso1(n + 4u)));
        }
    } else if genere == 7u {
        // ottica, orologi, gioielli: vetrinette con poche cose che brillano
        let k = floor(q.x / 0.5);
        let n = u32(k + 9.0) * 47u + seme;
        let x = q.x - (k + 0.5) * 0.5;
        let h = 0.45 + 0.35 * caso1(n);
        sopra(&o, vec3(0.1, 0.1, 0.12), riquadro(vec2(x, y), vec2(-0.2, 0.0), vec2(0.2, h), px));
        for (var i = 0u; i < 3u; i++) {
            let c = vec2(f32(i) * 0.12 - 0.12, h + 0.06);
            let a = ovale(vec2(x, y), c + vec2(-0.022, 0.0), vec2(0.02), px) + ovale(vec2(x, y), c + vec2(0.022, 0.0), vec2(0.02), px);
            sopra(&o, mix(vec3(0.75, 0.62, 0.3), vec3(0.65, 0.7, 0.75), caso1(n + i)) * 1.4, satura(a));
        }
        sopra(&o, vec3(0.38, 0.08, 0.1), riquadro(vec2(x, y), vec2(-0.18, h), vec2(0.18, h + 0.025), px));
    } else if genere == 8u {
        // ferramenta e casalinghi: barattoli, pentole, secchi
        let k = floor(q.x / 0.32);
        let n = u32(k + 9.0) * 59u + seme;
        let x = q.x - (k + 0.5) * 0.32;
        let pile = 1.0 + floor(caso1(n) * 3.0);
        let g = floor(y / 0.22);
        if y > 0.0 && g < pile {
            let f = y - g * 0.22;
            let t = select(vec3(0.5, 0.52, 0.54), vivo(caso1(n + u32(g))), caso1(n + 7u) > 0.5);
            sopra(&o, t * (0.7 + 0.5 * satura(1.0 - abs(x + 0.04) * 9.0)), riquadro(vec2(x, f), vec2(-0.12, 0.01), vec2(0.12, 0.2), px));
            sopra(&o, vec3(0.75, 0.73, 0.66), riquadro(vec2(x, f), vec2(-0.1, 0.06), vec2(0.1, 0.13), px));
        }
    } else if genere == 9u {
        // bar e ristoranti: tavolini con le sedie e lampade basse; la pedana non c'è
        o.a = 0.0;
        let k = floor(q.x / 1.35);
        let n = u32(k + 9.0) * 67u + seme;
        let x = q.x - (k + 0.5) * 1.35;
        let scuro = vec3(0.13, 0.075, 0.045);
        sopra(&o, scuro, riquadro(vec2(x, q.y), vec2(-0.03, 0.0), vec2(0.03, 0.72), px));
        sopra(&o, vec3(0.36, 0.22, 0.12), riquadro(vec2(x, q.y), vec2(-0.36, 0.72), vec2(0.36, 0.76), px));
        for (var i = 0u; i < 2u; i++) {
            let l = f32(i) * 2.0 - 1.0;
            let xs = x * l - 0.52;
            sopra(&o, scuro * 1.6, riquadro(vec2(xs, q.y), vec2(-0.17, 0.42), vec2(0.17, 0.47), px));
            sopra(&o, scuro * 1.6, riquadro(vec2(xs, q.y), vec2(0.12, 0.0), vec2(0.17, 0.92), px));
            sopra(&o, scuro * 1.6, riquadro(vec2(xs, q.y), vec2(-0.17, 0.0), vec2(-0.13, 0.44), px));
        }
        sopra(&o, vec3(0.7, 0.68, 0.62), riquadro(vec2(x, q.y), vec2(-0.09, 0.76), vec2(-0.02, 0.84), px) * step(0.4, caso1(n)));
        sopra(&o, vec3(0.3, 0.04, 0.05), riquadro(vec2(x, q.y), vec2(0.08, 0.76), vec2(0.13, 0.95), px) * step(0.3, caso1(n + 1u)));
        // lampada appesa: colore oltre 1 = fa luce
        sopra(&o, vec3(0.05), riquadro(vec2(x, q.y), vec2(-0.006, 2.0), vec2(0.006, 3.2), px));
        sopra(&o, vec3(3.4, 2.3, 1.2), ovale(vec2(x, q.y), vec2(0.0, 1.95), vec2(0.13, 0.09), px));
    } else if genere == 10u {
        // frutta e verdura in cassette inclinate
        let g = floor(y / 0.29);
        if y > 0.0 && g < 3.0 {
            let k = floor(q.x / 0.42);
            let n = u32(k + 9.0) * 31u + u32(g + 3.0) * 17u + seme;
            let f = vec2(q.x - k * 0.42, y - g * 0.29);
            let palla = length(fract(f / 0.075) - 0.5);
            let scelta = caso1(n);
            var t = vec3(0.62, 0.05, 0.03);
            if scelta > 0.2 { t = vec3(0.75, 0.32, 0.03); }
            if scelta > 0.4 { t = vec3(0.15, 0.32, 0.05); }
            if scelta > 0.6 { t = vec3(0.72, 0.58, 0.07); }
            if scelta > 0.8 { t = vec3(0.2, 0.05, 0.16); }
            sopra(&o, vec3(0.36, 0.24, 0.13), 1.0);
            sopra(&o, t * mix(1.25, 0.45, smoothstep(0.2, 0.55, palla)), riquadro(f, vec2(0.025, 0.07), vec2(0.395, 0.28), px));
        }
    } else if genere == 11u {
        // uffici, agenzie: cartelli appesi al vetro in due file
        let k = floor(vec2(q.x / 0.46, (q.y - 0.85) / 0.6));
        let f = vec2(q.x - k.x * 0.46, q.y - 0.85 - k.y * 0.6);
        if k.y >= 0.0 && k.y < 2.0 {
            let n = u32(k.x + 9.0) * 13u + u32(k.y) * 77u + seme;
            let foglio = riquadro(f, vec2(0.05, 0.05), vec2(0.41, 0.55), px);
            var t = mix(vec3(0.74, 0.73, 0.7), mix(vec3(0.1, 0.3, 0.46), vivo(caso1(n)), 0.5), step(0.24, f.y));
            t = mix(t, vec3(0.2), step(0.5, fract(f.y * 26.0)) * step(f.y, 0.2) * step(0.09, f.x) * step(f.x, 0.3));
            sopra(&o, t, foglio);
        }
    } else if genere == 12u {
        // scarpe, sport: gradini con paia di scarpe
        let g = floor(y / 0.26);
        if y > 0.0 && g < 4.0 {
            let k = floor(q.x / 0.36 + g * 0.5);
            let f = vec2(q.x - (k - g * 0.5) * 0.36, y - g * 0.26);
            let n = u32(k + 9.0) * 73u + u32(g) * 19u + seme;
            sopra(&o, vec3(0.62, 0.6, 0.55), riquadro(f, vec2(-1.0, 0.0), vec2(1.0, 0.03), px));
            let t = vivo(caso1(n));
            sopra(&o, vec3(0.7, 0.68, 0.64), riquadro(f, vec2(0.05, 0.03), vec2(0.31, 0.05), px));
            sopra(&o, t, ovale(f, vec2(0.21, 0.075), vec2(0.1, 0.045), px));
            sopra(&o, t, riquadro(f, vec2(0.055, 0.05), vec2(0.16, 0.15), px));
        }
    } else if genere == 13u {
        // apparecchi: schermi accesi (colore oltre 1 = fanno luce)
        let k = floor(q.x / 0.85);
        let n = u32(k + 9.0) * 79u + seme;
        let x = q.x - k * 0.85;
        let h = 0.35 + 0.5 * caso1(n);
        sopra(&o, vec3(0.03), riquadro(vec2(x, y), vec2(0.08, h), vec2(0.78, h + 0.46), px));
        let s = vec2(x, y) - vec2(0.1, h + 0.02);
        let onda = 0.5 + 0.5 * sin(s.x * 13.0 * caso1(n + 1u) + s.y * 9.0 + f32(n % 7u));
        sopra(&o, mix(vec3(0.15, 0.6, 1.4), vivo(caso1(n + 2u)) * 2.0, onda), riquadro(s, vec2(0.0), vec2(0.66, 0.42), px));
        sopra(&o, vec3(0.7, 0.7, 0.68), riquadro(vec2(x, y), vec2(0.2, 0.0), vec2(0.66, h - 0.05), px));
    } else if genere == 14u {
        // lavanderia: oblò in fila
        let k = floor(q.x / 0.66);
        let f = vec2(q.x - (k + 0.5) * 0.66, q.y);
        o.a = 0.0;
        sopra(&o, vec3(0.7, 0.72, 0.72), riquadro(f, vec2(-0.31, 0.05), vec2(0.31, 1.0), px));
        sopra(&o, vec3(0.4, 0.42, 0.44), ovale(f, vec2(0.0, 0.5), vec2(0.22), px));
        sopra(&o, mix(vec3(0.06, 0.09, 0.12), vivo(caso1(u32(k + 9.0) + seme)) * 0.5, step(f.y, 0.48)), ovale(f, vec2(0.0, 0.5), vec2(0.17), px));
        sopra(&o, vec3(0.2, 0.45, 0.6), riquadro(f, vec2(-0.27, 0.84), vec2(0.27, 0.95), px));
    } else {
        // arredo: divano, tavolino, lampada a stelo
        let k = floor(q.x / 2.3);
        let n = u32(k + 9.0) * 89u + seme;
        let x = q.x - k * 2.3;
        let t = vivo(caso1(n)) * 0.6;
        sopra(&o, t, riquadro(vec2(x, y), vec2(0.15, 0.08), vec2(1.55, 0.42), px));
        sopra(&o, t * 1.2, riquadro(vec2(x, y), vec2(0.2, 0.36), vec2(1.5, 0.78), px));
        sopra(&o, t * 0.75, riquadro(vec2(x, y), vec2(0.08, 0.08), vec2(0.25, 0.58), px));
        sopra(&o, t * 0.75, riquadro(vec2(x, y), vec2(1.45, 0.08), vec2(1.62, 0.58), px));
        sopra(&o, vec3(0.08), riquadro(vec2(x, y), vec2(1.9, 0.0), vec2(1.92, 1.4), px));
        sopra(&o, vec3(2.6, 1.9, 1.1), riquadro(vec2(x, y), vec2(1.75, 1.35), vec2(2.07, 1.65), px));
    }
    return o;
}
