// Pianta per pianta: è inquadrata? Con che livello di dettaglio? Scrive le liste dei disegni indiretti.
struct Istanza { xz: u32, y: f32, a: u32, b: u32 }
struct Famiglia { fine: vec4<f32>, forma: vec4<f32>, immagine: vec4<f32>, autunno: vec4<f32> }
struct Generali { prima: vec4<f32>, occhio: vec4<f32>, stagione: vec4<f32>, misure: vec4<f32> }
struct Vista { piani: array<vec4<f32>, 4>, opzioni: vec4<f32> }

@group(0) @binding(0) var<storage, read> istanze: array<Istanza>;
@group(0) @binding(1) var<storage, read> pezzi: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> famiglie: array<Famiglia>;
@group(0) @binding(3) var<uniform> gen: Generali;
@group(0) @binding(4) var<uniform> vista: Vista;
@group(0) @binding(5) var<storage, read> blocchi: array<vec2<u32>>;
@group(0) @binding(6) var<storage, read> tabella: array<vec2<u32>>;
@group(0) @binding(7) var<storage, read_write> argomenti: array<atomic<u32>>;
@group(0) @binding(8) var<storage, read_write> visibili: array<u32>;

fn caso1(n: u32) -> f32 {
    var h = n * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    h = (h >> 22u) ^ h;
    return f32(h) * 2.3283064e-10;
}

/// `f` = quanto se ne vede (0-1); `altro` = si vede dove il livello vicino non c'è.
fn metti(fam: u32, livello: u32, i: u32, f: f32, altro: bool) {
    let t = tabella[fam * 4u + livello];
    if t.x == 0xffffffffu { return; }
    let k = u32(clamp(f, 0.0, 1.0) * 127.0 + 0.5);
    if (altro && k >= 127u) || (!altro && k == 0u) { return; }
    let n = atomicAdd(&argomenti[t.x * 5u + 1u], 1u);
    visibili[t.y + n] = i | (k << 24u) | (select(0u, 1u, altro) << 31u);
}

@compute @workgroup_size(64)
fn scarta(@builtin(workgroup_id) g: vec3<u32>, @builtin(local_invocation_index) k: u32) {
    let b = blocchi[g.x];
    if k >= b.y { return; }
    let i = b.x + k;
    let s = istanze[i];
    let fam = (s.a >> 12u) & 0xffu;
    let f = famiglie[fam];
    let piede = pezzi[s.a & 0xfffu].xyz + vec3(f32(s.xz & 0xffffu) / 65535.0 * 512.0, s.y, f32(s.xz >> 16u) / 65535.0 * 512.0);
    let erba = f.autunno.w > 1.5 && f.autunno.w < 2.5;
    let macchia = f.autunno.w > 3.5;
    let q = unpack4x8unorm(s.b);
    var sc = max(q.y, q.z) * 2.0;
    if erba { sc = 1.0; }
    let c = piede + vec3(0.0, f.forma.y * 0.5 * sc, 0.0);
    var raggio = f.forma.z * sc * 1.1 + 0.3;
    if erba { raggio = 1.8; }
    for (var p = 0; p < 4; p++) {
        if dot(vista.piani[p].xyz, c) + vista.piani[p].w < -raggio { return; }
    }
    let d = distance(piede, gen.occhio.xyz);
    let ombra = vista.opzioni.x > 0.5;
    if ombra {
        if erba || macchia || d > vista.opzioni.z { return; }
        // le ombre hanno una forma loro, con meno foglie; il sottobosco fa ombra solo da vicino
        if d < min(f.fine.z, select(1e6, 32.0, f.forma.y < 1.8 && vista.opzioni.y > 1.5)) { metti(fam, 3u, i, 1.0, false); }
        return;
    }
    if macchia {
        // le macchie compaiono mentre i singoli alberi si diradano
        let r = caso1(i);
        let dentro = smoothstep(f.forma.w, f.forma.w * 1.45, d);
        let fuori = 1.0 - smoothstep(f.fine.w * 0.82, f.fine.w, d);
        // sempre più rade verso l'orizzonte: restano le più grandi
        let tiene = mix(1.0, 0.24, smoothstep(2200.0, 6500.0, d));
        let v = clamp((dentro * tiene - r) * 8.0 + 0.5, 0.0, 1.0) * fuori;
        if v > 0.0 { metti(fam, 3u, i, v, false); }
        return;
    }
    if erba {
        // l'erba cambia livello senza sfumare: lo shader ha già accorciato i fili in più
        if d < f.fine.x { metti(fam, 0u, i, 1.0, false); }
        else if d < f.fine.y { metti(fam, 1u, i, 1.0, false); }
        else if d < f.fine.z { metti(fam, 2u, i, 1.0, false); }
        return;
    }
    let k_sc = clamp(sc, 0.6, 1.4);
    let dd = d / k_sc;
    // un po' di caso nella distanza: gli alberi non cambiano tutti insieme
    let mosso = 0.92 + 0.16 * caso1(i * 7u + 3u);
    let fine = f.fine * mosso;
    const FASCIA: f32 = 0.14;
    for (var l = 0u; l < 3u; l++) {
        if dd < fine[l] {
            let da = fine[l] * (1.0 - FASCIA);
            if dd < da { metti(fam, l, i, 1.0, false); return; }
            let v = 1.0 - (dd - da) / (fine[l] * FASCIA);
            metti(fam, l, i, v, false);
            // l'ultimo livello senza immagine lontana svanisce e basta
            if l < 2u || f.fine.w > 0.0 { metti(fam, l + 1u, i, v, true); }
            return;
        }
    }
    if d < f.fine.w {
        // lontano si diradano: chi resta è un po' più grande (vedi `resta_lontano`)
        let tiene = mix(1.0, 0.34, smoothstep(420.0, 1500.0, d));
        let v = clamp((tiene - caso1(i * 3u + 1u)) * 9.0 + 0.5, 0.0, 1.0) * (1.0 - smoothstep(f.fine.w * 0.8, f.fine.w, d));
        metti(fam, 3u, i, v, false);
    }
}
