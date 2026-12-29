// Nuvole: cammina nello strato tra 1300 e 2500 m, con luce del sole che si spegne nella nuvola, luce della volta e cirri in alto.

struct Ambiente {
    luce_dir: vec4<f32>, luce: vec4<f32>, sh: array<vec4<f32>, 9>, origine: vec4<f32>, aria: vec4<f32>,
    bruma: vec4<f32>, suolo: vec4<f32>, nuvole: vec4<f32>, vicina: vec4<f32>, lontana: vec4<f32>,
    strati: vec4<f32>, sole_vero: vec4<f32>, cielo: vec4<f32>, faro_pos: vec4<f32>, faro_dir: vec4<f32>, vicina_prima: vec4<f32>,
}
struct Parametri { origine: vec2<u32>, lato: u32, passi: u32, subito: u32, attive: u32, seme: u32, libero: u32 }

@group(0) @binding(0) var<storage, read> amb: Ambiente;
@group(0) @binding(1) var rumore: texture_2d<f32>;
@group(0) @binding(2) var cielo: texture_2d<f32>;
@group(0) @binding(3) var camp: sampler;
@group(0) @binding(4) var verso: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var<uniform> par: Parametri;
@group(0) @binding(6) var rumore3: texture_3d<f32>;

const PI: f32 = 3.14159265;
const BASE: f32 = 1300.0;
const CIMA: f32 = 2600.0;

fn satura(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

fn copertura(q: vec2<f32>) -> f32 {
    let n = textureSampleLevel(rumore, camp, q, 3.0).x * 0.62 + textureSampleLevel(rumore, camp, q * 1.7 + 0.37, 3.5).y * 0.38;
    let soglia = 1.0 - amb.nuvole.x * 0.78;
    return smoothstep(soglia - 0.06, soglia + 0.12, n);
}

// densità (0-1) nel punto p del mondo. Ogni punto della mappa ha una cima: sotto la cima è pieno, la base è piatta e il
// rumore scolpisce solo i bordi. Così una nuvola è un corpo solo, mai una pila di fette.
fn densita(p: vec3<f32>, fine: bool) -> f32 {
    let h = (p.y - BASE) / (CIMA - BASE);
    if h <= 0.0 || h >= 1.0 { return 0.0; }
    // cielo tutto coperto: uno strato continuo, senza buchi chiari
    let chiuso = smoothstep(0.88, 0.99, amb.nuvole.x);
    let c = max(copertura((p.xz + amb.nuvole.yz) / 9000.0), chiuso);
    if c <= 0.02 { return 0.0; }
    let r = vec3(p.x + amb.nuvole.y, p.y, p.z + amb.nuvole.z);
    // torri: sbuffi larghi letti sempre alla stessa quota
    let torre = textureSampleLevel(rumore3, camp, vec3(r.x / 5200.0, 0.31, r.z / 5200.0), 0.0).r * 0.78
        + textureSampleLevel(rumore3, camp, vec3(r.x / 2100.0, 0.67, r.z / 2100.0), 0.5).r * 0.22;
    // cime larghe e tonde, non a cono; più il cielo è coperto più salgono
    let cima = max(chiuso * 0.42, sqrt(c * smoothstep(0.24, 0.80, torre + 0.12 * amb.nuvole.x)) * (0.42 + 0.45 * amb.nuvole.x) - 0.07);
    if cima + 0.22 < h { return 0.0; }
    var w = textureSampleLevel(rumore3, camp, r / 1500.0, 0.0).r - 0.5;
    if fine { w += (textureSampleLevel(rumore3, camp, r / 480.0 + 0.71, 0.0).g - 0.5) * 0.45; }
    // la base resta quasi liscia, in alto i bordi sono tondi e gonfi
    let bordo = cima - h + w * mix(0.12, 0.42, satura(h * 5.0));
    return satura(bordo / 0.10) * smoothstep(0.0, 0.035, h + w * 0.03);
}

fn caso(p: vec2<u32>) -> f32 {
    return fract(52.9829189 * fract(dot(vec2<f32>(p), vec2(0.06711056, 0.00583715))));
}

@compute @workgroup_size(8, 8)
fn principale(@builtin(global_invocation_id) id: vec3<u32>) {
    let pix = par.origine + id.xy;
    let f = (vec2<f32>(pix) + 0.5) / f32(par.lato) * 2.0 - 1.0;
    // ottaedro: inverso di verso_cupola
    let q = vec2(f.x + f.y, f.x - f.y) * 0.5;
    var d = vec3(q.x, 1.0 - abs(q.x) - abs(q.y), q.y);
    var ris = vec4(0.0, 0.0, 0.0, 1.0);
    d = normalize(d);
    if par.attive == 0u {
        textureStore(verso, vec2<i32>(pix), ris);
        return;
    }
    let dy = max(d.y, 0.012);
    let occhio = vec3(amb.origine.x, max(amb.origine.y, 200.0), amb.origine.z);
    let sole = amb.luce_dir.xyz;
    let cos_s = dot(d, sole);
    let volta_su = max(amb.sh[0].rgb * 0.282095 + amb.sh[1].rgb * 0.488603, vec3(0.0));
    let volta_giu = max(amb.sh[0].rgb * 0.282095 - amb.sh[1].rgb * 0.3, vec3(0.0));

    // --- cumuli
    let t0 = (BASE - occhio.y) / dy;
    let t1 = min((CIMA - occhio.y) / dy, t0 + 9000.0);
    if t0 > 0.0 && t0 < 60000.0 && amb.nuvole.x > 0.04 {
        let n = par.passi;
        // passi corti dove il raggio entra nello strato, più lunghi in fondo
        let lunga = t1 - t0;
        let trema = caso(pix);
        var passa = 1.0;
        var luce = vec3(0.0);
        var dist = 0.0;
        // fase a due lobi: bordo argentato verso il sole, corpo morbido dalla parte opposta
        let g1 = 0.72;
        let g2 = -0.18;
        let fase = min(0.45, (0.62 * (1.0 - g1 * g1) / pow(1.0 + g1 * g1 - 2.0 * g1 * cos_s, 1.5)
            + 0.55 * (1.0 - g2 * g2) / pow(1.0 + g2 * g2 - 2.0 * g2 * cos_s, 1.5)) / (4.0 * PI));
        let sigma = 0.013;
        // nel vuoto si va a passi lunghi; trovata una nuvola si torna indietro e la si percorre a passi corti (bordi netti)
        var t = t0 + lunga * 0.5 / f32(n) * trema;
        var vuoti = 9;
        for (var i = 0u; i < n * 2u; i++) {
            let largo = lunga * (0.5 + 1.1 * satura((t - t0) / lunga)) / f32(n) * 1.2;
            let dt = select(largo * 0.3, largo, vuoti > 4);
            t += dt;
            if t > t1 { break; }
            let p = occhio + d * t;
            let dens = densita(p, true);
            if dens <= 0.0 { vuoti++; continue; }
            if vuoti > 4 {
                vuoti = 0;
                t -= dt;
                continue;
            }
            vuoti = 0;
            {
                // verso il sole: quattro passi che si allungano
                var ottica = 0.0;
                var s = 60.0;
                var prima = 0.0;
                for (var k = 0; k < 4; k++) {
                    let l = p + sole * (prima + s) * 0.5;
                    ottica += densita(l, false) * (s - prima);
                    prima = s;
                    s *= 2.3;
                }
                let h = satura((p.y - BASE) / (CIMA - BASE));
                // luce che rimbalza dentro: si spegne più piano di quella diretta
                let dentro = exp(-ottica * sigma) * fase + exp(-ottica * sigma * 0.22) * 0.052 + exp(-ottica * sigma * 0.05) * 0.018;
                let polvere = 1.0 - 0.55 * exp(-dens * dt * sigma * 6.0);
                let e = amb.luce.rgb * dentro * polvere * mix(0.75, 1.25, satura(sole.y * 4.0))
                    + mix(volta_giu * 0.55 + amb.luce.rgb * max(sole.y, 0.0) * 0.02, volta_su * 1.05, 0.25 + 0.75 * h) * 0.30;
                let a = exp(-dens * sigma * dt);
                luce += passa * (1.0 - a) * e * 3.4;
                dist += passa * (1.0 - a) * t;
                passa *= a;
                if passa < 0.01 { passa = 0.0; break; }
            }
        }
        // lontano le nuvole si perdono nell'aria: prendono il colore del cielo dietro
        let quanto = 1.0 - passa;
        if quanto > 0.001 {
            let km = dist / quanto;
            let vela = exp(-km / 26000.0);
            ris = vec4(luce * vela, 1.0 - quanto * vela);
        }
    }

    // --- cirri: strisce sottili a 8000 m
    let tc = (8000.0 - occhio.y) / dy;
    if tc < 70000.0 {
        let p = (occhio.xz + d.xz * tc + amb.nuvole.yz * 2.0);
        let r = vec2(p.x * 0.8 + p.y * 0.6, -p.x * 0.6 + p.y * 0.8);
        // veli e fibre: poche forme grandi, mai la stessa onda ripetuta
        let storta = textureSampleLevel(rumore, camp, r / 97000.0, 1.0).xy - 0.5;
        let fibra = textureSampleLevel(rumore, camp, vec2(r.x / 88000.0, r.y / 26000.0) + storta * 0.16, 0.0).y;
        let grana = textureSampleLevel(rumore, camp, vec2(r.x / 31000.0, r.y / 5200.0) + storta * 0.30 + fibra * 0.05, 1.0).y;
        let velo = textureSampleLevel(rumore, camp, r / 61000.0 + 0.43, 1.0).x;
        let zona = smoothstep(0.48, 0.80, textureSampleLevel(rumore, camp, r / 143000.0 + 0.21, 0.0).x);
        var a = (smoothstep(0.40, 0.95, velo) * 0.35 + smoothstep(0.45, 1.0, fibra * 0.62 + grana * 0.42) * 0.65) * zona * 0.27 * (1.0 - amb.nuvole.x * 0.5);
        a *= exp(-tc / 38000.0);
        let g = 0.6;
        let fase = 0.35 + 0.9 * (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cos_s, 1.5) * 0.25;
        let col = amb.luce.rgb * fase * 0.16 + volta_su * 0.55;
        ris = vec4(ris.rgb + ris.a * col * a, ris.a * (1.0 - a));
    }
    // all'orizzonte le nuvole basse sfumano (dietro ci sono i monti e la foschia)
    let bordo = smoothstep(0.0, 0.05, d.y);
    ris = vec4(ris.rgb * bordo, mix(1.0, ris.a, bordo));
    textureStore(verso, vec2<i32>(pix), min(ris, vec4(800.0)));
}
