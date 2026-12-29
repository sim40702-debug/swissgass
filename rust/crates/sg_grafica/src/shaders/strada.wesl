// La strada: è ciò che si guarda per tutto il tempo.
import package::shaders::mondo::{esposizione, sottoterra, amb, satura, quota, rumore4, rumore4_livello, caso2, tempo, pioggia, tab_rumore, ripeti};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna};
import package::shaders::strati::{Materia, leggi, leggi_vario, mescola, mescola_altezza};
import package::shaders::suolo::{materia_suolo_su, quanta_neve, strati, NEVE, GHIAIA, TERRA};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

const S_ASFALTO: i32 = 0;
const S_ASFALTO_VECCHIO: i32 = 1;
const S_CEMENTO: i32 = 2;
const S_PORFIDO: i32 = 4;
const S_CIOTTOLI: i32 = 5;
const S_METALLO: i32 = 20;

/// Riga dipinta: 1 dentro, con il bordo largo un pixel. `d` = distanza dal centro della riga.
fn riga(d: f32, mezza: f32, px: f32) -> f32 {
    let w = max(px, 0.004);
    // da lontano la riga si allarga a un pixel e si schiarisce in proporzione: non sfarfalla
    let m = max(mezza, px * 0.5);
    return smoothstep(m + w * 0.5, m - w * 0.5, abs(d)) * min(mezza / m, 1.0);
}

fn fessure(lat: f32, lungo: f32, m: vec2<f32>, seme: f32) -> f32 {
    // crepe vere: lunghe nel verso della strada e di traverso ogni tanto, con tratti che si aprono e si chiudono
    let onda = rumore4(m / 13.0 + seme).xyz - 0.5;
    let fine = rumore4(m / 2.9 + 0.31).xyz - 0.5;
    let a = lat - (rumore4(vec2(lungo / 190.0, seme)).x - 0.5) * 5.0 + onda.x * 1.5 + fine.y * 0.22;
    let dove_a = smoothstep(0.52, 0.66, rumore4(vec2(lungo / 71.0, seme + 0.4)).y);
    let c = (fract(lungo / 23.0 + seme * 7.0) - 0.5) * 23.0 + onda.y * 2.2 + fine.z * 0.3;
    let dove_c = smoothstep(0.55, 0.65, rumore4(vec2(floor(lungo / 23.0 + seme * 7.0) * 0.137, lat / 40.0 + seme)).x);
    let largo = 0.004 + 0.006 * rumore4(m / 1.3).y;
    let px = length(fwidth(m)) * 0.6;
    let k = min(largo / max(px, 1e-4), 1.0);
    let l = max(largo, px);
    return max((1.0 - smoothstep(l * 0.5, l * 1.4, abs(a))) * dove_a, (1.0 - smoothstep(l * 0.5, l * 1.4, abs(c))) * dove_c) * k;
}

/// Le lampade delle gallerie sono rivolte alla carreggiata: qui arriva più luce che sulla volta (2.6 in `arredo.wesl`).
const VERSO_STRADA: f32 = 6.0;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let m = p.xz + amb.origine.xz;
    let y = quota(p);
    let d = distance(p, view.world_position);
    let ng = normalize(in.world_normal);
    let px = length(fwidth(m)) * 0.7;
    var s = punto_nuovo();
    s.p = p;
    s.v = normalize(view.world_position - p);
    s.pixel = in.position;
    s.ng = ng;

    let speciale = in.uv_b.x < 0.0;
    let cod = u32(in.uv_b.y + 0.5);
    let lat = in.uv.x;
    let lungo = in.uv.y;
    let mezza = in.uv_b.x;
    let r1 = rumore4(m / 47.0);
    let r2 = rumore4(m / 8.3);
    let fondo = select((cod >> 5u) & 7u, 0u, speciale);
    let seme = f32((cod >> 14u) & 63u) / 63.0;
    let fuori = select(abs(lat) - mezza, -1.0, speciale);

    // ------------------------------------------------------------------------------------------ fondo
    var strato = S_ASFALTO;
    if fondo == 1u { strato = S_ASFALTO_VECCHIO; }
    if fondo == 2u { strato = GHIAIA; }
    if fondo == 3u { strato = S_CIOTTOLI; }
    if fondo == 5u { strato = S_PORFIDO; }
    if fondo == 6u { strato = S_CEMENTO; }
    let asfalto = fondo == 0u || fondo == 1u || fondo == 4u;
    var t = leggi_vario(strato, m * strati[strato].x, m / 19.0);
    var lucido = 0.0;
    var crepa = 0.0;
    if asfalto {
        // ogni strada ha la sua età
        let eta = mix(0.82, 1.18, seme);
        t.colore *= eta * mix(0.86, 1.12, r1.x);
        // tracce delle ruote: più scure e lisce, due per corsia
        let corsie = max(f32(cod & 15u), 1.0);
        let larga = 2.0 * mezza / corsie;
        let in_corsia = fract((lat + mezza) / larga) - 0.5;
        let traccia = exp(-pow((abs(in_corsia) * larga - 0.78) / 0.3, 2.0)) * smoothstep(0.0, 0.6, -fuori) * select(1.0, 0.0, speciale || mezza > 40.0);
        t.colore *= 1.0 - traccia * 0.13 * (0.6 + r2.x * 0.8);
        t.ruvido -= traccia * 0.09;
        // macchie d'olio al centro della corsia
        let olio = exp(-pow(in_corsia * larga / 0.28, 2.0)) * smoothstep(0.55, 0.8, r2.y) * select(1.0, 0.0, speciale || mezza > 40.0);
        t.colore *= 1.0 - olio * 0.22;
        // rappezzi: rettangoli storti di asfalto di un'altra età
        let g = vec2(lungo / 9.0, (lat + mezza) / larga);
        let cella = vec2<i32>(floor(g));
        let ca = caso2(cella + vec2(i32(cod >> 14u) * 91, 7));
        if ca > 0.86 && !speciale && mezza < 40.0 {
            let q = fract(g) - 0.5 + (r2.zw - 0.5) * 0.03;
            let cb = caso2(cella + vec2(i32(cod >> 14u) * 91, 57));
            let dim = vec2(0.12 + 0.3 * cb, 0.2 + 0.24 * fract(cb * 7.0));
            let e = (abs(q) - dim) * vec2(9.0, larga);
            let bordo = max(e.x, e.y);
            let dentro_t = smoothstep(0.02, -0.02, bordo);
            t.colore = mix(t.colore, t.colore * mix(0.62, 0.9, fract(cb * 13.0)), dentro_t);
            // sigillatura nera attorno
            crepa = max(crepa, smoothstep(0.045 + px, 0.02, abs(bordo)) * 0.75);
        }
        if !speciale && mezza < 40.0 { crepa = max(crepa, fessure(lat, lungo, m, seme) * (0.3 + 0.7 * seme) * smoothstep(120.0, 40.0, d)); }
        t.colore = mix(t.colore, vec3(0.018, 0.018, 0.019), crepa * 0.85);
        t.altezza *= 1.0 - crepa * 0.7;
        t.n = normalize(vec3(t.n.xy * 0.8, t.n.z));
    }

    // ------------------------------------------------------------------------------------ segnaletica
    var vernice = 0.0;
    var col_vernice = vec3(0.68, 0.68, 0.66);
    var metallo = 0.0;
    if speciale {
        let q = in.uv;
        let sigla = in.uv_b.y;
        if sigla < 2.5 {
            let bordo = max(abs(q.x) - in.color.r, abs(q.y) - in.color.g);
            vernice = smoothstep(px * 0.5 + 0.004, -px * 0.5 - 0.004, bordo + (r2.z - 0.5) * 0.015);
            if sigla > 1.5 { col_vernice = vec3(0.78, 0.47, 0.035); }
            // niente buchi: dove la vernice manca resta l'asfalto (il primo passaggio ha già segnato tutto il riquadro)
        } else if sigla < 3.5 {
            // tombino di ghisa: disco con rilievo a rombi e anello
            let r = length(q);
            let ghisa = leggi(S_METALLO, q * 0.4);
            let rombi = max(abs(fract((q.x + q.y) * 4.0) - 0.5), abs(fract((q.x - q.y) * 4.0) - 0.5));
            let alto = smoothstep(0.32, 0.4, rombi) * step(r, 0.8);
            let disco = smoothstep(1.0, 1.0 - max(px * 3.0, 0.01), r);
            var ferro = mix(vec3(0.07, 0.066, 0.062), vec3(0.15, 0.145, 0.14), alto) * (0.7 + ghisa.colore.r * 0.6);
            ferro *= mix(0.25, 1.0, smoothstep(0.0, 0.035, abs(r - 0.86)));
            // attorno al disco resta l'asfalto
            t.colore = mix(t.colore, ferro, disco);
            t.ruvido = mix(t.ruvido, mix(0.6, 0.38, alto), disco);
            metallo = 0.35 * disco;
        } else {
            // caditoia: griglia
            let e = max(abs(q.x), abs(q.y));
            let sbarra = smoothstep(0.28, 0.36, abs(fract(q.y * 4.0) - 0.5)) ;
            let telaio = step(0.84, e);
            let pieno = max(1.0 - sbarra, telaio);
            t.colore = mix(vec3(0.006), vec3(0.12, 0.115, 0.11), pieno);
            t.ruvido = 0.5;
            metallo = 0.25 * pieno;
        }
    } else if mezza < 40.0 && asfalto {
        let corsie = max(f32(cod & 15u), 1.0);
        let rapida = (cod >> 4u) & 1u;
        let cuc_d = (cod >> 8u) & 3u;
        let cuc_s = (cod >> 10u) & 3u;
        let continua = ((cod >> 13u) & 1u) == 1u;
        var passo = vec2(6.0, 3.0);
        if rapida == 1u { passo = vec2(18.0, 6.0); }
        let tr = fract(lungo / passo.x) * passo.x;
        let tratto = smoothstep(0.0, px + 0.02, tr) * smoothstep(passo.y + px + 0.02, passo.y, tr);
        let mr = select(0.06, 0.09, rapida == 1u);
        // righe di bordo
        if ((cod >> 12u) & 1u) == 1u {
            if cuc_d == 0u { vernice = max(vernice, riga(lat - (mezza - 0.32), mr, px) * in.color.r); }
            if cuc_s == 0u { vernice = max(vernice, riga(lat + (mezza - 0.32), mr, px) * in.color.g); }
        }
        // corsie affiancate agli svincoli
        if cuc_d == 1u || cuc_d == 2u { vernice = max(vernice, riga(lat - mezza + 0.05, mr, px) * select(tratto, 1.0, cuc_d == 2u)); }
        if cuc_s == 1u || cuc_s == 2u { vernice = max(vernice, riga(lat + mezza - 0.05, mr, px) * select(tratto, 1.0, cuc_s == 2u)); }
        // tra una corsia e l'altra
        if corsie > 1.5 {
            let larga = 2.0 * mezza / corsie;
            let k = (lat + mezza) / larga;
            let vicina = clamp(round(k), 1.0, corsie - 1.0);
            let dl = (k - vicina) * larga;
            let intera = select(0.0, 1.0, continua && abs(vicina - corsie * 0.5) < 0.1);
            vernice = max(vernice, riga(dl, mr, px) * max(tratto, intera) * in.color.b);
        }
    }
    if vernice > 0.0 {
        // consumata: resta sui sassolini alti, manca dove passano le ruote
        let usura = smoothstep(0.30, 0.52, t.altezza * 0.45 + r2.y * 0.35 + r1.y * 0.35 - crepa * 0.5);
        let resta = vernice * mix(0.30, 0.97, usura);
        t.colore = mix(t.colore, col_vernice * mix(0.78, 1.0, r2.x), resta);
        t.ruvido = mix(t.ruvido, 0.62, resta);
        t.n = normalize(mix(t.n, vec3(0.0, 0.0, 1.0), resta * 0.4));
    }

    // ------------------------------------------------------------------------------- bordo che si sbriciola
    var erba = 0.0;
    if fuori > -0.55 && !speciale && mezza < 40.0 {
        let morso = (r2.x - 0.5) * 0.55 + (rumore4(m / 2.1).y - 0.5) * 0.22;
        // dove comincia altro asfalto (incroci, raccordi) il bordo non c'è
        let q = fuori + morso * 0.6 + 0.12 - (1.0 - in.color.a) * 1.6;
        // polvere e ghiaietto sul bordo
        let polvere = smoothstep(-0.5, 0.05, q) * 0.45;
        t.colore = mix(t.colore, vec3(0.17, 0.15, 0.125), polvere * (0.4 + r2.y * 0.6));
        let gh = smoothstep(-0.04, 0.10, q);
        if gh > 0.0 {
            let ghiaia = leggi_vario(GHIAIA, m * strati[GHIAIA].x * 1.3, m / 11.0);
            var gg = ghiaia;
            gg.colore = mix(gg.colore, gg.colore * vec3(0.92, 0.82, 0.68), 0.6);
            t = mescola_altezza(t, gg, gh, 0.2);
            crepa *= 1.0 - gh;
        }
        erba = smoothstep(0.25, 0.75, q + (r2.w - 0.5) * 0.4);
        if erba > 0.0 {
            // sulla scarpata il disegno segue il pendio: metri lungo la strada e metri veri di traverso
            let pende = in.color.b > 0.12 || ng.y < 0.93;
            let uv = select(m, vec2(lungo, lat + sign(lat) * in.color.b), pende);
            // e la terra del ciglio resta erbosa anche se ripida
            let n = normalize(vec3(ng.x, max(ng.y, 2.0 * length(ng.xz)), ng.z));
            t = mescola_altezza(t, materia_suolo_su(p, m, uv, n, y, d), erba, 0.25);
        }
    }

    let tu = normalize(vec3(1.0, 0.0, 0.0) - ng * ng.x);
    let tv = -cross(ng, tu);
    s.n = normalize(tu * t.n.x + tv * t.n.y + ng * t.n.z);
    s.colore = t.colore;
    s.ruvido = clamp(t.ruvido, 0.2, 1.0);
    s.ao = t.ao;
    s.metallo = metallo;
    s.riflettanza = 0.42;

    // ------------------------------------------------------------------------------------------- acqua
    let umido = amb.suolo.x * select(1.0, 0.0, fondo == 4u);
    if umido > 0.01 {
        // si asciuga prima dove passano le ruote
        var corsia = 0.0;
        if !speciale && mezza < 40.0 && fuori < 0.0 {
            let larga = 2.0 * mezza / max(f32(cod & 15u), 1.0);
            let ic = abs(fract((lat + mezza) / larga) - 0.5) * larga;
            corsia = exp(-pow((ic - 0.78) / 0.36, 2.0));
        }
        let bagn = satura(umido * 1.35 - (1.0 - umido) * (corsia * 0.9 + r1.x * 0.5));
        bagna(&s, bagn, mix(0.95, 0.6, erba));
        // pozze negli avvallamenti e lungo i bordi
        let conca = r1.y * 0.55 + rumore4(m / 5.7).x * 0.3 + (1.0 - t.altezza) * 0.15 + satura(fuori + 0.9) * 0.12 * step(fuori, 0.05);
        let livello = 1.02 - amb.suolo.y * 0.5;
        let pozza = smoothstep(livello, livello + 0.05, conca) * (1.0 - erba) * satura(ng.y * 30.0 - 29.0);
        if pozza > 0.0 {
            s.colore *= mix(1.0, 0.5, pozza);
            s.ruvido = mix(s.ruvido, 0.05, pozza);
            s.vernice = mix(s.vernice, 1.0, pozza);
            var on = vec2(0.0);
            if pioggia() > 0.01 {
                // cerchi delle gocce
                for (var k = 0; k < 2; k++) {
                    let g = m * (3.1 + f32(k) * 1.7) + f32(k) * 13.7;
                    let c = floor(g);
                    let ca = caso2(vec2<i32>(c) + k * 31);
                    let fase = fract(tempo() * 1.3 + ca * 9.0);
                    let q = fract(g) - 0.5 - (vec2(fract(ca * 7.1), fract(ca * 13.3)) - 0.5) * 0.5;
                    let r = length(q);
                    let onda = sin((r - fase * 0.45) * 60.0) * exp(-abs(r - fase * 0.45) * 26.0) * (1.0 - fase);
                    on += q / max(r, 1e-3) * onda * step(ca, pioggia()) * 0.35;
                }
            }
            let piatta = normalize(vec3(on.x, 1.0, on.y));
            s.n = normalize(mix(s.n, piatta, pozza));
            s.ng = normalize(mix(s.ng, piatta, pozza));
        }
    }
    if fondo == 4u {
        // dentro la montagna: niente cielo, solo le lampade (stessi numeri di `sg_forme::arredo::opere`)
        let b = sottoterra(p);
        var e = 80.0;
        let k0 = round(lungo / 12.0);
        for (var k = -2; k <= 2; k++) {
            let v = vec3((k0 + f32(k)) * 12.0 - lungo, lat, 4.7);
            let l2 = dot(v, v);
            let c = v.z * inverseSqrt(l2);
            e += 1700.0 * (0.25 + 0.75 * c) * c / l2;
        }
        s.ao *= 1.0 - b;
        s.luce_propria = s.colore * (e * VERSO_STRADA * 0.3183 * esposizione() * b);
    }
    let neve = quanta_neve(m, ng, y);
    if neve > 0.01 && fondo != 4u {
        // sulla strada la neve viene schiacciata: restano due tracce scure
        var tr = 0.0;
        if !speciale && fuori < 0.0 && mezza < 40.0 {
            let larga = 2.0 * mezza / max(f32(cod & 15u), 1.0);
            tr = exp(-pow((abs(fract((lat + mezza) / larga) - 0.5) * larga - 0.78) / 0.34, 2.0));
        }
        let q = satura(neve * (1.15 - tr * 0.8) + (r2.y - 0.5) * 0.35 * (1.0 - neve * 0.4));
        s.colore = mix(s.colore, vec3(0.78, 0.81, 0.86) * mix(0.82, 1.0, r2.x), q);
        s.ruvido = mix(s.ruvido, 0.72, q);
        s.vernice *= 1.0 - q;
    }
    return colore_finale(s);
}
