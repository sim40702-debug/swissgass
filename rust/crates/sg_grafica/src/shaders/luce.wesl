// Il modello di luce, uno solo per tutto il mondo: sole o luna con le loro ombre, volta del cielo, rimbalzi,
// lampioni e faro. Costa meno di quello generico di Bevy e tutte le superfici risultano coerenti.

import package::shaders::mondo::{
    amb, PI, satura, quota, leggi_vicina, leggi_lontana, luce_volta, cielo_con_nuvole, cielo_sereno, grigio,
    rumore4_livello, aria, esposizione, qualita, luci_accese, luce_a_terra,
};
import bevy_pbr::render::mesh_view_bindings as vb;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_types as vt;
import bevy_pbr::render::shadows::fetch_directional_shadow;
import bevy_pbr::render::clustered_forward as cluster;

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
        r.sole = smoothstep(l.x - 6.0, l.x + 14.0, y + 4.0);
        if r.sole > 0.0 {
            r.sole *= ombra_nuvole(p);
            let n_cascate = vb::lights.directional_lights[0].num_cascades;
            let fine = vb::lights.directional_lights[0].cascades[max(n_cascate, 1u) - 1u].far_bound;
            let f = satura((vista - fine * 0.8) / (fine * 0.2));
            var ombra = 1.0;
            if f < 1.0 && n_cascate > 0u {
                ombra = fetch_directional_shadow(0u, vec4(p, 1.0), ng, -vista, pixel.xy);
            }
            if f > 0.0 {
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

fn faro_moto(s: Punto, f0: vec3<f32>, diffuso: vec3<f32>) -> vec3<f32> {
    if amb.faro_pos.w <= 0.0 { return vec3(0.0); }
    let q = amb.faro_pos.xyz - s.p;
    let d2 = dot(q, q);
    if d2 > 14400.0 { return vec3(0.0); }
    let l = q / sqrt(d2);
    let asse = amb.faro_dir.xyz;
    let c = dot(-l, asse);
    if c < 0.5 { return vec3(0.0); }
    // profilo di un anabbagliante: largo e basso, con il taglio sfumato in alto e il centro più forte
    let destra = normalize(cross(asse, vec3(0.0, 1.0, 0.0)));
    let alto = cross(destra, asse);
    let x = dot(-l, destra) / c;
    let y = dot(-l, alto) / c;
    let largo = exp(-x * x * 3.2) * 0.35 + exp(-x * x * 22.0) * 0.9;
    let taglio = smoothstep(0.045 + abs(x) * 0.05, -0.035, y);
    let sotto = exp(-max(-y - 0.03, 0.0) * 8.0);
    let forza = largo * taglio * sotto + 0.012 * smoothstep(0.55, 0.95, c);
    let e = vec3(1.0, 0.95, 0.86) * (amb.faro_pos.w * forza / max(d2, 1.0));
    return una_luce(s, f0, diffuso, l, e, 0.0);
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

/// Tutta la luce che un punto manda verso l'occhio, senza l'aria in mezzo.
fn illumina(s_in: Punto) -> vec3<f32> {
    var s = s_in;
    let f0 = mix(vec3(0.16 * s.riflettanza * s.riflettanza), s.colore, s.metallo);
    let diffuso = s.colore * (1.0 - s.metallo);
    let trasp = max(max(s.passa.r, s.passa.g), s.passa.b);
    let nl = dot(s.n, amb.luce_dir.xyz);
    let vis = visibilita(s.p, s.ng, s.pixel, nl > 0.0 || trasp > 0.0);

    var ao = s.ao;
    @if(SCREEN_SPACE_AMBIENT_OCCLUSION) {
        ao *= textureLoad(vb::screen_space_ambient_occlusion_texture, vec2<i32>(s.pixel.xy), 0).r;
    }
    let cielo = vis.cielo * ao;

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
        var lucido = riflesso(s.p, reflect(-s.v, s.ng), 0.05);
        c = c * (1.0 - fc) + lucido * fc * mix(chiuso, 1.0, 0.3);
    }
    if luci_accese() > 0.0 {
        c += lampade(s, f0, diffuso);
        // i lampioni oltre una settantina di metri non sono luci vere: resta la loro macchia di luce a terra
        let lontano = smoothstep(55.0, 85.0, distance(s.p, view.world_position));
        if lontano > 0.0 {
            let e = luce_a_terra(s.p.xz) * esposizione() * luci_accese() * lontano;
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
