// La luce che si vede nell'aria: raggi del sole dove le ombre la interrompono, alone delle lampade, fascio del faro.
import package::shaders::mondo::{amb, satura, quota, leggi_vicina, leggi_lontana, puntini, pioggia, nevicata, esposizione, luci_accese, rumore4_livello, tempo, PI};
import package::shaders::luce::{luce_del_faro, ndc_da_pixel};
import bevy_pbr::render::{
    mesh_view_bindings as vb, mesh_view_bindings::view, mesh_view_types as vt,
    view_transformations::position_ndc_to_world, shadows::fetch_directional_shadow,
};

struct V { @builtin(position) p: vec4<f32> }

@vertex
fn vertex(@location(0) p: vec3<f32>) -> V {
    var o: V;
    o.p = vec4(p.xy, 0.5, 1.0);
    return o;
}

// fase di Henyey-Greenstein, già divisa per 4 pi greco
fn fase(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1e-3), 1.5));
}

@fragment
fn fragment(in: V) -> @location(0) vec4<f32> {
    let px = in.p.xy;
    let z = textureLoad(vb::depth_prepass_texture, vec2<i32>(px), 0);
    let occhio = view.world_position;
    let fondo = position_ndc_to_world(ndc_da_pixel(px, max(z, 1e-6))) - occhio;
    let d = normalize(fondo);
    let lunga = select(min(length(fondo), 160.0), 160.0, z <= 0.0);
    let trema = puntini(px);
    // quante goccioline ci sono nell'aria (1/m)
    let y0 = quota(occhio) - amb.bruma.z - amb.luogo.w;
    let nebbia = amb.bruma.x * exp(-max(y0, 0.0) / amb.bruma.y);
    let densa = nebbia + pioggia() * 0.0022 + nevicata() * 0.004 + 0.00035 + amb.suolo.x * 0.0006;
    var c = vec3(0.0);

    let n = max(i32(amb.strati.w), 4);
    let sole = amb.luce_dir.xyz;
    let f_sole = fase(dot(d, sole), 0.72);
    let di_giorno = amb.sole_vero.y > 0.0;
    // con il sole basso i raggi tra gli alberi si vedono molto di più: l'aria del mattino è umida e il fondo è scuro
    let basso = smoothstep(0.42, 0.12, amb.sole_vero.y);
    let radente = 1.0 + 1.2 * basso;
    let faro = amb.faro_pos.w > 0.0;
    if di_giorno || faro {
        var prima = 0.0;
        for (var i = 0; i < n; i++) {
            let u = (f32(i) + trema) / f32(n);
            let t = lunga * u * u;
            let dt = lunga * (pow((f32(i) + 1.0) / f32(n), 2.0) - pow(f32(i) / f32(n), 2.0));
            let p = occhio + d * t;
            let passa = exp(-densa * t);
            if di_giorno {
                let l = leggi_lontana(p.xz);
                var s = smoothstep(l.x - 6.0, l.x + 14.0, quota(p) + 2.0);
                if s > 0.0 {
                    let vista = -(view.view_from_world * vec4(p, 1.0)).z;
                    let nc = vb::lights.directional_lights[0].num_cascades;
                    let fine = vb::lights.directional_lights[0].cascades[max(nc, 1u) - 1u].far_bound;
                    if vista < fine * 0.95 && nc > 0u {
                        s *= fetch_directional_shadow(0u, vec4(p, 1.0), vec3(0.0), -vista, px);
                    } else {
                        let v = leggi_vicina(p);
                        s *= smoothstep(v.x - 0.6, v.x + 1.4, quota(p));
                    }
                    c += amb.luce.rgb * s * f_sole * densa * dt * passa * 0.7 * radente;
                }
            }
            if faro {
                let e = luce_del_faro(p);
                if e.w > 0.0 { c += vec3(1.0, 0.95, 0.86) * e.w * (0.06 + 0.5 * fase(dot(-d, e.xyz) , -0.55)) * densa * dt * passa; }
            }
            prima = t;
        }
    }
    // Raggi tra gli alberi: dai buchi di cielo verso chi guarda. Si cammina sullo schermo dal punto al sole e si conta quanto
    // cielo libero c'è: dietro una chioma si formano strisce chiare e scure che si aprono a ventaglio.
    if di_giorno && basso > 0.0 {
        let ps = view.clip_from_world * vec4(occhio + sole * 5000.0, 1.0);
        if ps.w > 0.0 {
            let area = view.main_pass_viewport;
            let centro = (ps.xy / ps.w * vec2(0.5, -0.5) + 0.5) * area.zw + area.xy;
            let via = centro - px;
            let quanto = length(via) / area.w;
            let passi = n * 2;
            var libero = 0.0;
            var pesi = 0.0;
            for (var i = 0; i < passi; i++) {
                let u = (f32(i) + trema) / f32(passi);
                let q = clamp(px + via * u, area.xy, area.xy + area.zw - 1.0);
                let peso = 0.35 + 0.65 * u;
                libero += select(0.0, peso, textureLoad(vb::depth_prepass_texture, vec2<i32>(q), 0) <= 0.0);
                pesi += peso;
            }
            let k = libero / pesi;
            let striscia = pow(smoothstep(0.22, 0.9, k), 1.8) * exp(-quanto * 1.5) * smoothstep(0.0, 0.06, quanto);
            c += amb.luce.rgb * vec3<f32>(1.0, 0.91, 0.78) * striscia * basso * select(0.12, 0.012, z <= 0.0);
        }
    }
    // lampade: la luce lungo il raggio visivo si somma in una formula, senza passi
    if luci_accese() > 0.0 {
        let quante = min(u32(amb.faro_dir.w), 24u);
        for (var i = 0u; i < quante; i++) {
            let luce = &vb::clustered_lights.data[i];
            let q = (*luce).position_radius.xyz - occhio;
            let b = dot(q, d);
            let h2 = max(dot(q, q) - b * b, 0.02);
            if h2 > 90.0 || b < -6.0 { continue; }
            let h = sqrt(h2);
            // integrale di 1/r^2 tra l'occhio e il fondo
            var tutto = (atan((lunga - b) / h) + atan(b / h)) / h;
            if ((*luce).flags & vt::POINT_LIGHT_FLAGS_SPOT_LIGHT_BIT) != 0u {
                // la lampada manda la luce verso il basso: sopra la testa del palo non si vede niente
                let vicino = d * clamp(b, 0.0, lunga) - q;
                tutto *= satura(0.55 - vicino.y / h * 0.9);
            }
            // dietro la telecamera si spegne piano: un taglio netto disegna un arco nel cielo
            let sfuma = satura(1.0 - h2 / 90.0) * smoothstep(-6.0, -1.0, b);
            c += (*luce).color_inverse_square_range.rgb * esposizione() * tutto * sfuma * sfuma * densa * 0.10 * exp(-densa * max(b, 0.0));
        }
    }
    // un po' di grumi: la foschia non è mai uniforme
    let m = (occhio + d * min(lunga, 30.0)).xz + amb.origine.xz;
    c *= 0.8 + 0.4 * rumore4_livello(m / 61.0 + tempo() * 0.004, 1.0).x;
    return vec4(min(c, vec3(60.0)), 0.0);
}
