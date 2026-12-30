// Il modello di luce, uno solo per tutto il mondo: sole o luna con le loro ombre, volta del cielo, rimbalzi,
// lampioni e faro. Costa meno di quello generico di Bevy e tutte le superfici risultano coerenti.

import package::shaders::mondo::{
    amb, PI, satura, quota, puntini, leggi_vicina, leggi_lontana, luce_volta, cielo_con_nuvole, cielo_sereno, grigio,
    rumore4_livello, aria, esposizione, qualita, luci_accese, luce_a_terra, luce_negozi,
};
import bevy_pbr::render::mesh_view_bindings as vb;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_types as vt;
import bevy_pbr::render::shadows::fetch_directional_shadow;
import bevy_pbr::render::clustered_forward as cluster;
import bevy_pbr::render::view_transformations::{position_ndc_to_world, position_world_to_ndc};

struct Punto {
    p: vec3<f32>,          // posizione nello spazio di disegno
    n: vec3<f32>,          // normale con il rilievo
    ng: vec3<f32>,         // normale della geometria
    v: vec3<f32>,          // verso l'occhio
    pixel: vec4<f32>,      // coordinate dello schermo
    colore: vec3<f32>,     // albedo
    ruvido: f32,           // ruvidità percepita
    metallo: f32,
    riflettanza: f32,      // 0.5 = 4 % (dielettrico normale)
    ao: f32,               // occlusione del materiale e dei vertici
    passa: vec3<f32>,      // luce che attraversa (foglie, tende): colore
    luce_propria: vec3<f32>,
    vernice: f32,          // trasparente lucido sopra (carrozzerie, bagnato)
}

fn punto_nuovo() -> Punto {
    var s: Punto;
    s.n = vec3(0.0, 1.0, 0.0);
    s.ng = s.n;
    s.v = s.n;
    s.colore = vec3(0.5);
    s.ruvido = 0.8;
    s.riflettanza = 0.5;
    s.ao = 1.0;
    return s;
}

struct Visibile { sole: f32, cielo: f32, attorno: f32 }

/// Ombra delle nuvole a terra: la stessa copertura che si vede nel cielo.
fn ombra_nuvole(p: vec3<f32>) -> f32 {
    let c = amb.nuvole.x;
    if c > 0.88 || c < 0.05 { return 1.0; }
    let alto = (1500.0 - quota(p)) / max(amb.luce_dir.y, 0.12);
    let q = (p.xz + amb.origine.xz + amb.luce_dir.xz * alto + amb.nuvole.yz) / 9000.0;
    let n = rumore4_livello(q, 3.0);
    let forma = n.x * 0.62 + rumore4_livello(q * 1.7 + 0.37, 3.5).y * 0.38;
    let soglia = 1.0 - c * 0.78;
    return 1.0 - 0.78 * smoothstep(soglia - 0.03, soglia + 0.14, forma);
}

/// Sotto questa distanza (le braccia e il manubrio dal casco) un punto della mappa d'ombra è grande come molti pixel.
const VICINISSIMO: f32 = 2.2;

/// Media su un dischetto largo un paio di punti della mappa: il bordo diventa una penombra invece di una scala.
fn ombra_vicina(p: vec3<f32>, ng: vec3<f32>, vista: f32, pixel: vec2<f32>) -> f32 {
    let t = normalize(cross(ng, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(ng.y) > 0.9)));
    let b = cross(ng, t);
    let largo = 0.020 * smoothstep(VICINISSIMO, 1.2, vista);
    let giro = puntini(pixel) * 6.2831853;
    var somma = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = giro + f32(i) * 2.3999632;
        let r = largo * sqrt((f32(i) + 0.5) / 8.0);
        somma += fetch_directional_shadow(0u, vec4(p + (t * cos(a) + b * sin(a)) * r, 1.0), ng, -vista, pixel);
    }
    return somma / 8.0;
}

/// Quanto sole e quanto cielo arrivano in un punto.
fn visibilita(p: vec3<f32>, ng: vec3<f32>, pixel: vec4<f32>, sole_serve: bool) -> Visibile {
    var r: Visibile;
    let y = quota(p);
    let vista = -(view.view_from_world * vec4(p, 1.0)).z;
    let v = leggi_vicina(p);
    let l = leggi_lontana(p.xz);
    r.cielo = mix(1.0, v.y, satura((v.z - y) / 7.0)) * mix(1.0, l.y, 0.85);
    r.attorno = v.w;
    r.sole = 0.0;
    if sole_serve {
        // monti: ombra larga con penombra
        let lontane = amb.luogo.z < 0.5;
        r.sole = select(1.0, smoothstep(l.x - 6.0, l.x + 14.0, y + 4.0), lontane);
        if r.sole > 0.0 {
            r.sole *= ombra_nuvole(p);
            let n_cascate = vb::lights.directional_lights[0].num_cascades;
            let fine = vb::lights.directional_lights[0].cascades[max(n_cascate, 1u) - 1u].far_bound;
            let f = satura((vista - fine * 0.8) / (fine * 0.2));
            var ombra = 1.0;
            if f < 1.0 && n_cascate > 0u {
                if vista < VICINISSIMO {
                    ombra = ombra_vicina(p, ng, vista, pixel.xy);
                } else {
                    ombra = fetch_directional_shadow(0u, vec4(p, 1.0), ng, -vista, pixel.xy);
                }
            }
            if f > 0.0 && !lontane {
                ombra = mix(ombra, 1.0, f);
            } else if f > 0.0 {
                let larga = smoothstep(v.x - 0.6, v.x + 1.4, y + 0.6);
                ombra = mix(ombra, larga, f);
            }
            r.sole *= ombra;
        }
    }
    return r;
}

// ------------------------------------------------------------------------------------------------- BRDF

fn ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = (nh * a2 - nh) * nh + 1.0;
    return a2 / (PI * d * d);
}
fn smith(nv: f32, nl: f32, a: f32) -> f32 {
    return 0.5 / max(mix(2.0 * nl * nv, nl + nv, a), 1e-4);
}
fn fresnel(f0: vec3<f32>, c: f32) -> vec3<f32> {
    let k = pow(1.0 - c, 5.0);
    return f0 + (vec3(1.0) - f0) * k;
}
/// Riflesso medio di una superficie sotto una luce uniforme (approssimazione di Karis).
fn ambiente_brdf(f0: vec3<f32>, ruvido: f32, nv: f32) -> vec3<f32> {
    let r = ruvido * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + vec3(ab.y);
}

/// Una luce che arriva da `l` con illuminamento `e` (perpendicolare al raggio).
fn una_luce(s: Punto, f0: vec3<f32>, diffuso: vec3<f32>, l: vec3<f32>, e: vec3<f32>, allarga: f32) -> vec3<f32> {
    let nl = dot(s.n, l);
    var ris = vec3(0.0);
    let trasp = max(max(s.passa.r, s.passa.g), s.passa.b);
    if nl <= 0.0 && trasp <= 0.0 { return ris; }
    let nv = max(dot(s.n, s.v), 1e-3);
    if nl > 0.0 {
        let h = normalize(l + s.v);
        let nh = satura(dot(s.n, h));
        let lh = satura(dot(l, h));
        let a = max(s.ruvido * s.ruvido, 0.0025);
        let a_l = min(a + allarga, 1.0);
        let spec = fresnel(f0, lh) * (ggx(nh, a_l) * smith(nv, nl, a) * (a / a_l) * (a / a_l));
        ris += (diffuso / PI + spec) * nl;
        if s.vernice > 0.0 {
            let fc = (0.04 + 0.96 * pow(1.0 - lh, 5.0)) * s.vernice;
            let ngl = max(dot(s.ng, l), 0.0);
            let ngh = satura(dot(s.ng, h));
            let ac = 0.0016 + allarga;
            ris = ris * (1.0 - fc) + vec3(ggx(ngh, ac) * 0.25 / max(lh * lh, 0.1) * fc * ngl);
        }
    }
    if trasp > 0.0 {
        // foglie controluce: la luce passa e si vede dalla parte opposta
        let dietro = satura(dot(-s.v, l));
        let avvolge = satura((0.6 - nl) / 1.6);
        ris += s.passa / PI * (avvolge * 0.65 + 0.9 * pow(dietro, 6.0));
    }
    return ris * e;
}

/// Riflesso dei monti attorno: cammina sulla mappa lontana del terreno.
fn riflesso_monti(p: vec3<f32>, d: vec3<f32>, cielo: vec3<f32>) -> vec3<f32> {
    if d.y > 0.62 { return cielo; }
    var t = 60.0;
    var prima = quota(p);
    for (var i = 0; i < 10; i++) {
        let q = p + d * t;
        let m = leggi_lontana(q.xz);
        let y = quota(q);
        if y < m.z {
            let sole = smoothstep(m.x - 10.0, m.x + 20.0, m.z);
            let verde = mix(vec3(0.045, 0.062, 0.028), vec3(0.16, 0.155, 0.14), smoothstep(1500.0, 2300.0, m.z));
            let base = verde * (luce_volta(vec3(-d.x, 0.7, -d.z)) + amb.luce.rgb * sole * 0.45 / PI);
            return aria(base, q);
        }
        prima = y;
        t *= 1.75;
    }
    return cielo;
}

/// Cosa si vede riflesso nella direzione r.
fn riflesso(p: vec3<f32>, r: vec3<f32>, ruvido: f32) -> vec3<f32> {
    let su = vec3(r.x, max(r.y, 0.0), r.z);
    var c = cielo_con_nuvole(normalize(su + vec3(0.0, 0.004, 0.0)), 1.0 + ruvido * 6.0);
    // una superficie ruvida riflette tutta la volta
    c = mix(c, luce_volta(r), smoothstep(0.35, 0.9, ruvido));
    let giu = luce_volta(vec3(0.0, 1.0, 0.0)) * vec3(0.16, 0.155, 0.135);
    return mix(c, giu, smoothstep(0.02 + ruvido * 0.3, -0.12 - ruvido * 0.5, r.y));
}

/// Luce del faro della moto in un punto dell'aria o del suolo: xyz verso il faro, w = illuminamento (già esposto).
fn luce_del_faro(p: vec3<f32>) -> vec4<f32> {
    if amb.faro_pos.w <= 0.0 { return vec4(0.0); }
    let q = amb.faro_pos.xyz - p;
    let d2 = dot(q, q);
    if d2 > 14400.0 { return vec4(0.0); }
    let l = q / sqrt(d2);
    let asse = amb.faro_dir.xyz;
    let c = dot(-l, asse);
    if c < 0.5 { return vec4(0.0); }
    // profilo di un anabbagliante: largo e basso, con il taglio sfumato in alto e il centro più forte
    let destra = normalize(cross(asse, vec3(0.0, 1.0, 0.0)));
    let alto = cross(destra, asse);
    let x = dot(-l, destra) / c;
    let y = dot(-l, alto) / c;
    let largo = exp(-x * x * 3.2) * 0.35 + exp(-x * x * 22.0) * 0.9;
    let taglio = smoothstep(0.045 + abs(x) * 0.05, -0.035, y);
    let sotto = exp(-max(-y - 0.03, 0.0) * 8.0);
    let forza = largo * taglio * sotto + 0.012 * smoothstep(0.55, 0.95, c);
    return vec4(l, amb.faro_pos.w * forza / max(d2, 1.0));
}

fn faro_moto(s: Punto, f0: vec3<f32>, diffuso: vec3<f32>) -> vec3<f32> {
    let f = luce_del_faro(s.p);
    if f.w <= 0.0 { return vec3(0.0); }
    return una_luce(s, f0, diffuso, f.xyz, vec3(1.0, 0.95, 0.86) * f.w, 0.0);
}

/// Luce media che arriva da ogni parte in un punto dell'aria (gocce, fiocchi, fumo): già divisa per pi greco.
/// `avanti`: quanto conta il sole quando sta dietro alla particella.
fn luce_in_aria(p: vec3<f32>, v: vec3<f32>, avanti: f32) -> vec3<f32> {
    let vic = leggi_vicina(p);
    let lon = leggi_lontana(p.xz);
    let y = quota(p);
    let cielo = mix(1.0, vic.y, satura((vic.z - y) / 7.0)) * mix(1.0, lon.y, 0.85);
    let sole = smoothstep(lon.x - 6.0, lon.x + 14.0, y + 4.0) * smoothstep(vic.x - 0.6, vic.x + 1.4, y + 0.6);
    let fase = 0.22 + avanti * pow(satura(dot(-v, amb.luce_dir.xyz)), 6.0);
    var c = luce_volta(vec3(0.0, 1.0, 0.0)) * 0.8 * cielo + amb.luce.rgb * sole * fase / PI * 1.6;
    if luci_accese() > 0.0 { c += luce_a_terra(p.xz) * esposizione() * luci_accese() / PI * 0.7; }
    c += vec3(1.0, 0.95, 0.86) * luce_del_faro(p).w / PI * 0.8;
    return c;
}

fn lampade(s: Punto, f0: vec3<f32>, diffuso: vec3<f32>) -> vec3<f32> {
    var ris = vec3(0.0);
    let vista = (view.view_from_world * vec4(s.p, 1.0)).z;
    let indice = cluster::view_fragment_cluster_index(s.pixel.xy * view.viewport.zw / view.main_pass_viewport.zw, vista, false);
    let gruppi = cluster::unpack_clusterable_object_index_ranges(indice);
    for (var i = gruppi.first_point_light_index_offset; i < gruppi.first_reflection_probe_index_offset; i++) {
        let id = cluster::get_clusterable_object_id(i);
        let luce = &vb::clustered_lights.data[id];
        let q = (*luce).position_radius.xyz - s.p;
        let d2 = dot(q, q);
        let inv = (*luce).color_inverse_square_range.w;
        let f = d2 * inv;
        if f >= 1.0 { continue; }
        let sfuma = (1.0 - f * f) * (1.0 - f * f);
        let l = q / sqrt(max(d2, 1e-4));
        var e = (*luce).color_inverse_square_range.rgb * (sfuma / max(d2, 0.06));
        if ((*luce).flags & vt::POINT_LIGHT_FLAGS_SPOT_LIGHT_BIT) != 0u {
            var asse = vec3((*luce).light_custom_data.x, 0.0, (*luce).light_custom_data.y);
            asse.y = sqrt(max(0.0, 1.0 - asse.x * asse.x - asse.z * asse.z));
            if ((*luce).flags & vt::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u { asse.y = -asse.y; }
            let a = satura(dot(-asse, l) * (*luce).light_custom_data.z + (*luce).light_custom_data.w);
            e *= a * a;
        }
        ris += una_luce(s, f0, diffuso, l, e * esposizione(), 0.02);
    }
    return ris;
}

// ------------------------------------------------------------------------------------- vicino, dallo schermo

fn ndc_da_pixel(px: vec2<f32>, z: f32) -> vec3<f32> {
    let uv = px / view.main_pass_viewport.zw;
    return vec3(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z);
}

/// Quanto gli oggetti vicini chiudono il cielo attorno al punto (1 = niente). Legge la profondità già disegnata: pochi
/// campioni a caso per pixel, l'upscaling temporale li fonde.
fn occlusione_vicina(p: vec3<f32>, n: vec3<f32>, pixel: vec2<f32>, vista: f32) -> f32 {
    let giri = i32(amb.regole.x);
    if giri <= 0 || vista > 90.0 { return 1.0; }
    let raggio = 0.9;
    let r_px = min(raggio * view.clip_from_view[1][1] * view.main_pass_viewport.w * 0.5 / vista, 90.0);
    if r_px < 1.5 { return 1.0; }
    let c1 = puntini(pixel);
    let c2 = fract(c1 * 7.31 + 0.41);
    var somma = 0.0;
    for (var i = 0; i < giri; i++) {
        let a = (f32(i) + c1) * 2.399963 + c2 * 6.2831853;
        let r = r_px * sqrt((f32(i) + c2) / f32(giri));
        let px = pixel + vec2(cos(a), sin(a)) * max(r, 1.0);
        let q2 = clamp(px, vec2(0.0), view.main_pass_viewport.zw - 1.0);
        let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(q2), 0);
        let v = position_ndc_to_world(ndc_da_pixel(q2, max(z, 1e-7))) - p;
        let d2 = dot(v, v);
        somma += max(dot(v, n) - 0.012 - vista * 0.0016, 0.0) / (d2 + 0.012) * satura(1.6 - d2 / (raggio * raggio));
    }
    let chiuso = satura(1.0 - somma * 0.85 / f32(giri) * raggio);
    return mix(chiuso, 1.0, smoothstep(55.0, 90.0, vista));
}

/// Ombra di contatto: pochi passi verso il sole sulla profondità, dove le ombre a cascata non arrivano al dettaglio.
fn ombra_contatto(p: vec3<f32>, ng: vec3<f32>, l: vec3<f32>, pixel: vec2<f32>, vista: f32) -> f32 {
    let passi = i32(amb.regole.y);
    if passi <= 0 || vista > 45.0 { return 1.0; }
    let lunga = 0.05 + vista * 0.018;
    let trema = puntini(pixel + 17.0);
    var q = p + ng * (0.004 + vista * 0.0012);
    let passo = l * lunga / f32(passi);
    q += passo * trema;
    for (var i = 0; i < passi; i++) {
        q += passo;
        let nd = position_world_to_ndc(q);
        if any(abs(nd.xy) > vec2(1.0)) { return 1.0; }
        let px = vec2(nd.x * 0.5 + 0.5, 0.5 - nd.y * 0.5) * view.main_pass_viewport.zw;
        let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(px), 0);
        if z > nd.z {
            // near / z = distanza: solo oggetti sottili o appoggiati, non quelli davanti
            let dietro = view.clip_from_view[3][2] / nd.z - view.clip_from_view[3][2] / z;
            if dietro < lunga * 0.9 + 0.02 { return smoothstep(30.0, 45.0, vista); }
        }
    }
    return 1.0;
}

/// Riflesso di ciò che è sullo schermo, preso dal fotogramma di prima. Dove non si trova niente resta `base`.
fn riflesso_schermo(p: vec3<f32>, r: vec3<f32>, base: vec3<f32>, pixel: vec2<f32>, ruvido: f32) -> vec3<f32> {
    let passi = i32(amb.regole.z);
    if passi <= 0 { return base; }
    let d = distance(p, view.world_position);
    if d > 160.0 { return base; }
    let trema = puntini(pixel);
    var a = 0.10 + d * 0.02;
    var q = p + r * a * trema;
    var prima = q;
    for (var i = 0; i < passi; i++) {
        prima = q;
        q += r * a;
        let nd = position_world_to_ndc(q);
        if any(abs(nd.xy) > vec2(1.0)) || nd.z <= 0.0 { return base; }
        let u = vec2(nd.x * 0.5 + 0.5, 0.5 - nd.y * 0.5);
        let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(u * view.main_pass_viewport.zw), 0);
        if z > nd.z && z > 0.0 {
            let near = view.clip_from_view[3][2];
            let fuori = near / nd.z - near / z;
            if fuori < a * 1.8 + 0.25 {
                // due passi indietro a metà per centrare il punto
                var lo = prima;
                var hi = q;
                for (var k = 0; k < 3; k++) {
                    let m = (lo + hi) * 0.5;
                    let nm = position_world_to_ndc(m);
                    let zm = textureLoad(vb::depth_prepass_texture, vec2<i32>(vec2(nm.x * 0.5 + 0.5, 0.5 - nm.y * 0.5) * view.main_pass_viewport.zw), 0);
                    if zm > nm.z { hi = m; } else { lo = m; }
                }
                let nh = position_world_to_ndc(hi);
                let uh = vec2(nh.x * 0.5 + 0.5, 0.5 - nh.y * 0.5);
                // dove stava quel punto nel fotogramma di prima
                let uv = uh - textureLoad(vb::motion_vector_prepass_texture, vec2<i32>(uh * view.main_pass_viewport.zw), 0).xy;
                if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return base; }
                let bordo = satura((1.0 - max(abs(nd.x), abs(nd.y))) * 7.0) * satura(2.0 - d / 80.0);
                // sull'acqua ruvida ogni luce diventa una striscia verticale: si media in su e in giù, e un punto fortissimo
                // non deve accendere pixel isolati
                let sc = view.main_pass_viewport.zw / view.viewport.zw;
                let alto = clamp(distance(hi, p) * 0.0028 + 0.004, 0.004, 0.035) * (0.4 + ruvido * 6.0);
                var col = vec3(0.0);
                for (var k = 0; k < 5; k++) {
                    let o = (f32(k) - 2.0 + (trema - 0.5)) * 0.5 * alto;
                    let c = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, clamp(uv + vec2(0.0, o), vec2(0.001), vec2(0.999)) * sc, 0.0).rgb;
                    col += c / (1.0 + max(c.r, max(c.g, c.b)) * 0.25);
                }
                col *= 0.2;
                col = col / max(1.0 - max(col.r, max(col.g, col.b)) * 0.25, 0.3);
                return mix(base, col, bordo * smoothstep(0.55, 0.2, ruvido));
            }
        }
        a *= 1.38;
    }
    return base;
}

/// Quanto un punto è terreno verde (0-1). Tra i fili d'erba il cielo arriva comunque: lì il buio preso dallo schermo ha un
/// minimo, altrimenti alla base dei fili restano macchie nere. Muri, asfalto e legno restano a 0.
fn prato(ng: vec3<f32>, colore: vec3<f32>) -> f32 {
    return smoothstep(0.35, 0.6, ng.y) * smoothstep(1.0, 1.25, colore.g / max(max(colore.r, colore.b), 1e-3));
}

/// Tutta la luce che un punto manda verso l'occhio, senza l'aria in mezzo.
fn illumina(s_in: Punto) -> vec3<f32> {
    var s = s_in;
    let f0 = mix(vec3(0.16 * s.riflettanza * s.riflettanza), s.colore, s.metallo);
    let diffuso = s.colore * (1.0 - s.metallo);
    let trasp = max(max(s.passa.r, s.passa.g), s.passa.b);
    let nl = dot(s.n, amb.luce_dir.xyz);
    var vis = visibilita(s.p, s.ng, s.pixel, nl > 0.0 || trasp > 0.0);

    let vista = -(view.view_from_world * vec4(s.p, 1.0)).z;
    let verde = prato(s.ng, s.colore);
    let ao = s.ao * max(occlusione_vicina(s.p, s.ng, s.pixel.xy, vista), 0.55 * verde);
    // nemmeno sotto un bosco fitto o in fondo a un cortile il buio è completo
    let cielo = max(vis.cielo, 0.24) * ao;
    if vis.sole > 0.02 && nl > 0.0 { vis.sole *= max(ombra_contatto(s.p, s.ng, amb.luce_dir.xyz, s.pixel.xy, vista), 0.4 * verde); }

    // diretta
    var c = una_luce(s, f0, diffuso, amb.luce_dir.xyz, amb.luce.rgb * vis.sole * mix(1.0, ao, 0.35), 0.0002);
    // volta del cielo e rimbalzo dal suolo e dalle facciate al sole
    let volta = luce_volta(s.n);
    let sole_a_terra = amb.luce.rgb * max(amb.luce_dir.y, 0.0) / PI;
    let rimbalzo = (sole_a_terra * vis.attorno + luce_volta(vec3(0.0, 1.0, 0.0)) * vis.cielo) * vec3(0.24, 0.215, 0.18)
        * (0.35 + 0.65 * satura(0.55 - 0.45 * s.n.y)) * (1.0 - vis.cielo * 0.55) * ao;
    // più rimbalzi tra superfici chiare: l'occlusione non diventa mai nera
    let ao_col = vec3(cielo) / (vec3(1.0) - s.colore * 0.6 * (1.0 - cielo));
    c += diffuso * (volta * ao_col + rimbalzo);
    c += s.passa * luce_volta(-s.n) * cielo * 0.8;
    // riflessi
    let nv = max(dot(s.n, s.v), 1e-3);
    let r = reflect(-s.v, s.n);
    let chiuso = satura(pow(nv + cielo, exp2(-16.0 * s.ruvido * s.ruvido - 1.0)) - 1.0 + cielo);
    let arriva = riflesso(s.p, r, s.ruvido) * mix(chiuso, cielo, 0.4);
    c += arriva * ambiente_brdf(f0, s.ruvido, nv);
    if s.vernice > 0.0 {
        let nvg = max(dot(s.ng, s.v), 1e-3);
        let fc = (0.04 + 0.96 * pow(1.0 - nvg, 5.0)) * s.vernice;
        var rg = reflect(-s.v, s.ng);
        // le case attorno coprono il cielo riflesso, non ciò che il riflesso trova davvero sullo schermo (vetrine, lampioni)
        var lucido = riflesso(s.p, rg, 0.05) * mix(chiuso, 1.0, 0.3);
        // l'asfalto bagnato non è uno specchio: allunga i riflessi in verticale
        if s.vernice > 0.25 && s.ng.y > 0.7 {
            let mosso = (1.0 - s.vernice) * 0.3 + 0.02;
            rg = normalize(rg + vec3(0.0, (puntini(s.pixel.xy + 31.0) - 0.35) * mosso, 0.0) + (s.n - s.ng) * mosso * 0.5);
        }
        if s.vernice > 0.25 { lucido = riflesso_schermo(s.p, rg, lucido, s.pixel.xy, 0.05 + (1.0 - s.vernice) * 0.3); }
        c = c * (1.0 - fc) + lucido * fc;
    }
    if luci_accese() > 0.0 {
        c += lampade(s, f0, diffuso);
        // la luce che esce dalle vetrine cade solo per terra: vicina o lontana viene sempre dalla mappa
        let su = smoothstep(0.35, 0.8, s.ng.y);
        if su > 0.0 {
            let e = vec3(1.0, 0.82, 0.6) * (luce_negozi(s.p.xz) * esposizione() * luci_accese() * su);
            c += (diffuso + vec3(0.12 * s.vernice)) / PI * e;
        }
        // i lampioni oltre una settantina di metri non sono luci vere: resta la loro macchia di luce a terra
        let lontano = smoothstep(55.0, 85.0, distance(s.p, view.world_position));
        if lontano > 0.0 {
            // la macchia sta a terra: sui muri sale poco (la quota larga del terreno basta)
            let sale = exp(-max(quota(s.p) - leggi_lontana(s.p.xz).z - 3.0, 0.0) / 3.5);
            let e = luce_a_terra(s.p.xz) * esposizione() * luci_accese() * lontano * sale;
            c += diffuso / PI * e * (0.35 + 0.65 * satura(s.n.y));
        }
    }
    c += faro_moto(s, f0, diffuso);
    return c + s.luce_propria;
}

/// Come sopra, con l'aria in mezzo: è il colore finale di un pixel del mondo.
fn colore_finale(s: Punto) -> vec4<f32> {
    return vec4(min(aria(illumina(s), s.p), vec3(600.0)), 1.0);
}

/// Superficie bagnata: più scura (l'acqua entra nei pori) e più lucida.
fn bagna(s: ptr<function, Punto>, quanto: f32, porosa: f32) {
    let q = satura(quanto);
    (*s).colore *= mix(1.0, mix(0.8, 0.45, porosa), q);
    (*s).ruvido = mix((*s).ruvido, min((*s).ruvido, 0.28), q * 0.85);
    (*s).vernice = max((*s).vernice, q * 0.6);
}
