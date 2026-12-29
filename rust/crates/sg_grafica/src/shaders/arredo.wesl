// Oggetti dell'arredo, stazione, mezzi fermi. Come `superficie`, con in più vernici, metalli, vetri, segnali che
// rimandano la luce del faro, semafori e luce già cotta delle gallerie. I modi sono in `sg_forme::arredo::officina::modo`.
import package::shaders::mondo::{amb, satura, luci_accese, esposizione, rumore4, sottoterra};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna, faro_moto};
import package::shaders::strati::{leggi, terna};
import package::shaders::arredo_ciclo::accesa;
import bevy_pbr::render::{forward_io::VertexOutput, mesh_functions, mesh_view_bindings::view};

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;
@group(3) @binding(11) var tavola: texture_2d<f32>;
@group(3) @binding(12) var camp: sampler;

fn da565(t: u32) -> vec3<f32> {
    let c = vec3(f32((t >> 11u) & 31u) / 31.0, f32((t >> 5u) & 63u) / 63.0, f32(t & 31u) / 31.0);
    return pow(c, vec3(2.2));
}

/// Lancetta di un orologio: 1 dentro. `giro` in giri dalle dodici, `q` = -1..1 con y in basso.
fn lancetta(q: vec2<f32>, giro: f32, lunga: f32, larga: f32, px: f32) -> f32 {
    let a = giro * 6.2831853;
    let d = vec2(sin(a), -cos(a));
    let l = dot(q, d);
    let t = abs(q.x * -d.y + q.y * d.x);
    return smoothstep(larga * 0.5 + px, larga * 0.5 - px, t) * smoothstep(-0.2 - px, -0.2 + px, l) * smoothstep(lunga + px, lunga - px, l);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) davanti: bool) -> @location(0) vec4<f32> {
    // il numero è uguale nei tre vertici ma l'interpolazione lo sporca di un niente: si guarda un poco sopra
    let segno = in.uv_b.y;
    let tinta = segno > 0.0 && segno < 9.9 && fract(segno + 0.05) > 0.3;
    let modo = select(select(i32(segno + 0.05), 10, segno >= 9.9), 11, segno < -0.05);
    let tag = mesh_functions::get_tag(in.instance_index);
    var s = punto_nuovo();
    s.p = in.world_position.xyz;
    s.v = normalize(view.world_position - s.p);
    s.pixel = in.position;
    s.ng = normalize(in.world_normal) * select(-1.0, 1.0, davanti);
    s.n = s.ng;
    s.ao = in.color.a;
    let strato = i32(in.uv_b.x + 0.5);
    let espo = esposizione();
    let buio = luci_accese();
    // lette sempre: le derivate non possono stare dentro un ramo
    let figura = textureSampleBias(tavola, camp, in.uv, view.mip_bias).rgb;
    let dati = strati[clamp(strato, 0, 39)];
    let uv = in.uv * dati.x;
    let m = leggi(clamp(strato, 0, 39), uv);

    if modo == 4 || modo == 5 || modo == 9 {
        s.colore = figura * in.color.rgb;
        s.ruvido = select(0.45, 0.3, modo == 4);
        s.vernice = select(0.25, 0.6, modo == 4);
        if modo == 4 && amb.faro_pos.w > 0.0 {
            // pellicola riflettente: rimanda la luce verso il faro, cioè verso chi guida
            let l = amb.faro_pos.xyz - s.p;
            let d = length(l);
            var r = s;
            r.n = l / max(d, 0.01);
            r.passa = vec3(0.0);
            let stesso = satura(dot(r.n, s.v));
            let apre = satura(dot(s.ng, r.n));
            s.luce_propria = faro_moto(r, vec3(0.0), s.colore) * 90.0 * smoothstep(0.90, 0.998, stesso) * smoothstep(0.1, 0.7, apre);
        }
        if modo == 5 {
            if strato == 1 {
                // orologio: lancette con l'ora del gioco (strato 1 = segno convenuto), secondi rossi
                let q = (in.uv * 2048.0 - vec2(96.0, 1424.0)) / 91.0;
                let ora = amb.luogo.y;
                let px = length(fwidth(q)) * 0.6;
                var nera = 0.0;
                nera = max(nera, lancetta(q, ora / 12.0, 0.58, 0.075, px));
                nera = max(nera, lancetta(q, fract(ora), 0.86, 0.055, px));
                s.colore = mix(s.colore, vec3(0.01), nera);
            }
            let schermo = s.colore;
            s.luce_propria = pow(schermo, vec3(1.25)) * (mix(2200.0, 16.0, buio) * espo);
        }
        s.riflettanza = 0.4;
    } else if modo == 6 {
        // lente del semaforo: a specchietti, con la sagoma dell'omino per i pedoni
        let luce = strato;
        let q = in.uv;
        let r2 = dot(q, q);
        var c = vec3(1.0, 0.025, 0.008);
        if luce == 1 { c = vec3(1.0, 0.36, 0.0); }
        if luce == 2 || luce == 4 { c = vec3(0.0, 0.85, 0.28); }
        var sagoma = 1.0;
        if luce >= 3 {
            // omino nella tavola: 64 x 96 punti a (1920 + 64 * k, 0)
            let k = f32(luce - 3);
            let u = (vec2(q.x * 0.5 / 0.667 + 0.5, 0.5 - q.y * 0.5) * vec2(62.0, 94.0) + vec2(1921.0 + 64.0 * k, 1.0)) / 2048.0;
            let dentro = step(abs(q.x), 0.65);
            sagoma = textureSampleLevel(tavola, camp, u, 0.0).r * dentro;
        }
        // puntini dei LED: si vedono solo da vicino
        let g = fract(q * 6.0) - 0.5;
        let vicino = smoothstep(9.0, 3.0, distance(s.p, view.world_position));
        let punti = mix(1.0, 0.35 + 1.3 * smoothstep(0.42, 0.18, length(g)), vicino);
        let viva = accesa(luce, f32(tag >> 16u) / 65535.0);
        s.colore = c * 0.06 + 0.012;
        s.ruvido = 0.25;
        s.vernice = 1.0;
        if viva {
            s.luce_propria = c * (mix(9000.0, 1500.0, buio) * espo * sagoma * punti * (1.0 - 0.35 * r2));
        }
    } else if modo == 8 {
        // vetro scuro; con la tinta: vettura con le luci dentro. uv = (metri lungo il vagone, quota)
        s.colore = in.color.rgb * vec3(0.7);
        s.ruvido = 0.05;
        s.riflettanza = 0.55;
        s.vernice = 0.0;
        if tinta && strato == 38 {
            // vano di un edificio: atrio illuminato, più chiaro in alto, con una tenda ogni tanto
            let y = in.uv.y - floor(in.uv.y / 3.6) * 3.6;
            var c = mix(vec3(0.75, 0.55, 0.34), vec3(1.0, 0.86, 0.66), smoothstep(0.6, 3.0, y));
            // sagome di mobili e persone contro la parete, e una tenda che copre parte del vetro
            let r = rumore4(vec2(in.uv.x * 0.11, floor(in.uv.y / 3.6) * 0.37 + 0.2));
            let mobili = smoothstep(0.02, -0.02, y - 0.75 - 1.5 * smoothstep(0.42, 0.62, r.x));
            c = mix(c, vec3(0.10, 0.075, 0.05), mobili * 0.85);
            let tenda = smoothstep(0.52, 0.56, r.w);
            c = mix(c, vec3(0.62, 0.52, 0.38) * (0.8 + 0.2 * sin(in.uv.x * 70.0)), tenda * 0.8);
            let nv = satura(dot(s.ng, s.v));
            s.luce_propria = c * (0.7 + 0.3 * rumore4(in.uv * 0.09).x) * (7.0 * buio * espo * (0.3 + 0.7 * nv));
        } else if tinta && strato == 1 {
            // parabrezza di un bus: si guarda lungo il corridoio. uv = (metri dal centro, quota)
            let q = vec2(in.uv.x / 1.15, (in.uv.y - 1.72) / 0.95);
            let r = max(max(abs(q.x), abs(q.y)), 0.12);
            let fondo = 1.0 / r; // cresce verso il punto di fuga: 1 = appena dietro il vetro
            let px = max(fwidth(fondo) * 0.6, 0.02);
            let soffitto = step(abs(q.x), q.y);
            let fianco = step(abs(q.y), abs(q.x));
            // soffitto con due file di luci, fianchi con i finestrini neri fra i montanti, pavimento scuro
            var c = vec3(0.16, 0.15, 0.14);
            let file = smoothstep(0.12, 0.04, abs(abs(q.x) * fondo - 0.5));
            c = mix(c, vec3(0.42, 0.42, 0.40) + vec3(1.5, 1.55, 1.6) * file, soffitto);
            let montante = smoothstep(0.36 - px, 0.36 + px, abs(fract(fondo * 0.9) - 0.5));
            c = mix(c, mix(vec3(0.05, 0.055, 0.07), vec3(0.40, 0.38, 0.34), montante), fianco);
            c = mix(c, vec3(0.30, 0.29, 0.27), smoothstep(0.2, 0.13, r));
            // cruscotto e posto di guida (a sinistra di chi guida, cioè a destra di chi guarda la fronte)
            c = mix(c, vec3(0.03), smoothstep(1.32, 1.24, in.uv.y));
            let sedile = max(abs(in.uv.x + 0.55) - 0.23, in.uv.y - 1.78);
            c = mix(c, vec3(0.03, 0.035, 0.05), smoothstep(0.03, -0.03, sedile));
            let nv = satura(dot(s.ng, s.v));
            s.luce_propria = c * (mix(25.0, 9.0, buio) * espo * (0.25 + 0.75 * nv));
        } else if tinta {
            let y = in.uv.y;
            let z = in.uv.x;
            let px = max(fwidth(z), fwidth(y));
            // schienali davanti alla parete chiara, plafoniera in alto; più in là si vede l'altro finestrino
            let sedile = smoothstep(px, -px, abs(fract(z / 0.86) - 0.5) * 0.86 - 0.2) * smoothstep(1.86 + px, 1.86 - px, y);
            let testa = smoothstep(2.18, 2.42, y);
            var c = mix(vec3(0.62, 0.60, 0.55), vec3(0.95, 0.97, 1.0) * 2.4, testa * testa);
            c = mix(c, vec3(0.10, 0.13, 0.25), sedile);
            c *= mix(0.45, 1.0, smoothstep(0.9, 1.7, y));
            let nv = satura(dot(s.ng, s.v));
            s.luce_propria = c * (mix(60.0, 14.0, buio) * espo * (0.25 + 0.75 * nv));
        }
    } else {
        s.colore = m.colore * in.color.rgb;
        s.ruvido = m.ruvido;
        s.ao *= m.ao;
        s.n = normalize(terna(s.ng, s.p, uv) * m.n);
        if tinta { s.colore *= da565(tag & 0xffffu); }
        if modo == 1 {
            // lacca: uno strato lucido sopra il colore, con la polvere che lo spegne a macchie
            let polvere = rumore4(s.p.xz * 0.11 + s.p.y * 0.07).y;
            s.n = s.ng;
            s.ruvido = 0.42;
            s.vernice = mix(1.0, 0.55, polvere);
            s.colore *= mix(1.0, 0.9, polvere);
        } else if modo == 2 {
            s.metallo = 0.85;
            s.n = normalize(mix(s.ng, s.n, 0.35));
            s.ruvido = clamp(m.ruvido * 0.9, 0.32, 0.6);
        } else if modo == 3 {
            s.metallo = 1.0;
            s.n = s.ng;
            s.ruvido = 0.06;
        } else if modo == 7 {
            s.n = s.ng;
            s.ruvido = 0.62;
            s.riflettanza = 0.4;
        } else if modo == 10 {
            // valori piccoli = soffitti schiariti dal pavimento illuminato: lì conta anche il disegno del materiale
            let c = select(in.color.rgb, s.colore, segno < 10.3);
            s.luce_propria = c * ((segno - 10.0) * 100.0 * buio * espo);
        } else if modo == 11 {
            // dentro una galleria: niente cielo né sole, solo la luce delle lampade già calcolata (lux)
            let b = select(sottoterra(s.p), 1.0, segno < -5000.0);
            s.ao *= 1.0 - b;
            s.luce_propria = s.colore * m.ao * (-segno * 0.3183 * 1.6 * espo * b) * (0.75 + 0.25 * dot(s.n, s.ng));
        }
    }
    if modo != 11 && modo != 6 {
        let su = satura(s.ng.y * 2.0 - 0.6);
        let porosa = select(dati.y, 0.1, modo > 0 && modo < 10);
        bagna(&s, amb.suolo.x * mix(0.3, 1.0, su), porosa);
    }
    return colore_finale(s);
}
