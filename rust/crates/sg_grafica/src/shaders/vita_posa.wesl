// Come si muovono i pezzi di un veicolo, di una persona o di un uccello: tutto sta nel numero di ogni copia (MeshTag),
// scritto da `sg_grafica::vita::Segno`. La stessa posa serve alla profondità, alle ombre e al colore.
@group(3) @binding(10) var<storage, read> tavola: array<vec4<f32>>;

/// Prima dei perni nella tavola ci sono i colori: 32 carrozzerie e 32 vestiti.
const PERNI: u32 = 64u;
const GENTE: u32 = 33u;

struct Posato { p: vec3<f32>, n: vec3<f32> }

fn gira_x(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}
fn gira_y(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3(v.x * c + v.z * s, v.y, v.z * c - v.x * s);
}
fn gira_z(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

fn e_vivo(tag: u32) -> bool { return (tag >> 31u) == 1u; }

fn muovi(p: vec3<f32>, n: vec3<f32>, chi: vec2<f32>, tag: u32) -> Posato {
    var o = Posato(p, n);
    let k = u32(chi.x + 0.5);
    if !e_vivo(tag) {
        // auto ferma a luci spente: dentro non c'è nessuno (parti 12-15: pelle, vestiti, capelli)
        if chi.y > 11.5 && chi.y < 15.5 && ((tag >> 5u) & 1u) == 0u { o.p = vec3(0.0, 0.5, 0.0); return o; }
        // indicatore di linea: due scritte (parti 21 e 22), se ne vede una
        if chi.y > 20.5 && u32(chi.y + 0.5) == 22u - ((tag >> 24u) & 1u) { o.p = vec3(0.0, 0.5, 0.0); return o; }
        if k == 0u || k >= GENTE { return o; }
        // ruote: cinque razze uguali, basta un quinto di giro
        let c = tavola[PERNI + k].xyz;
        let giro = -f32((tag >> 9u) & 255u) / 255.0 * 1.2566371;
        o.p = gira_x(p - c, giro);
        o.n = gira_x(n, giro);
        if ((k - 1u) & 3u) < 2u {
            let sterzo = f32((tag >> 17u) & 127u) / 127.0 * 1.2 - 0.6;
            o.p = gira_y(o.p, sterzo);
            o.n = gira_y(o.n, sterzo);
        }
        o.p += c;
        return o;
    }
    let fase = f32((tag >> 13u) & 255u) / 255.0 * 6.2831853;
    if ((tag >> 29u) & 3u) == 1u {
        // uccello: le ali battono, la punta in ritardo; `ampiezza` 0 = ali chiuse sul corpo
        let apre = f32((tag >> 21u) & 15u) / 15.0;
        if k == GENTE + 9u || k == GENTE + 10u {
            let lato = select(1.0, -1.0, k == GENTE + 9u);
            let c = tavola[PERNI + k].xyz;
            var q = p - c;
            let lontano = abs(q.x);
            let a = (sin(fase - lontano * 2.2) * 0.75 + 0.12) * apre;
            q = gira_z(q, a * lato);
            o.n = gira_z(n, a * lato);
            // chiuse: si piegano indietro lungo il corpo
            let chiusa = vec3(sign(q.x) * min(lontano, 0.012), q.y * 0.4 + 0.01, q.z + lontano * 0.75);
            q = mix(chiusa, q, smoothstep(0.0, 0.25, apre));
            o.p = q + c;
        }
        return o;
    }
    // persona che cammina
    let passo = f32((tag >> 21u) & 15u) / 15.0;
    let ombrello = ((tag >> 25u) & 1u) == 1u;
    let su = 0.018 * passo * cos(2.0 * fase);
    if k == GENTE + 8u && !ombrello { o.p = vec3(0.0, 1.0, 0.0); return o; }
    if k >= GENTE && k < GENTE + 8u {
        let j = k - GENTE;
        let destra = (j & 1u) == 1u;
        let f = fase + select(0.0, 3.1415927, destra);
        let c = tavola[PERNI + k].xyz;
        if j < 4u {
            let anca = 0.42 * passo * sin(f) + 0.05 * passo;
            if j >= 2u {
                // stinco: il ginocchio piega mentre la gamba torna avanti
                let ginocchio = -(0.08 + 0.95 * pow(max(cos(f), 0.0), 1.4)) * passo;
                o.p = gira_x(o.p - c, ginocchio) + c;
                o.n = gira_x(o.n, ginocchio);
            }
            let h = tavola[PERNI + GENTE + (j & 1u)].xyz;
            o.p = gira_x(o.p - h, anca) + h;
            o.n = gira_x(o.n, anca);
        } else {
            var spalla = -0.36 * passo * sin(f);
            var gomito = 0.18 + 0.25 * passo;
            if ombrello && destra { spalla = 0.55; gomito = 1.75; }
            if j >= 6u {
                o.p = gira_x(o.p - c, gomito) + c;
                o.n = gira_x(o.n, gomito);
            }
            let h = tavola[PERNI + GENTE + 4u + (j & 1u)].xyz;
            o.p = gira_x(o.p - h, spalla) + h;
            o.n = gira_x(o.n, spalla);
        }
    }
    o.p.y += su;
    return o;
}
