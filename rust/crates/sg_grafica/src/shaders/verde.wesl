// Vegetazione: da un'istanza di 16 byte e un vertice alla posizione nel mondo, con vento, misure e immagini lontane.
// Lo usano allo stesso modo la profondità, le ombre e il colore: la posizione deve venire identica bit per bit.
import package::shaders::mondo::{amb, satura, caso1, rumore4_livello, vento, tempo, puntini, PI};
import bevy_pbr::render::mesh_view_bindings::view;

struct Istanza { xz: u32, y: f32, a: u32, b: u32 }
struct Famiglia {
    fine: vec4<f32>,      // fin dove arrivano i livelli 0, 1, 2 e l'immagine
    forma: vec4<f32>,     // raggio, altezza, raggio della sfera, inizio (macchie)
    immagine: vec4<f32>,  // strato, raggio, basso, alto
    autunno: vec4<f32>,   // colore d'autunno, tipo
}
struct Generali {
    prima: vec4<f32>,     // spostamento dell'origine dal fotogramma prima, tempo di allora
    occhio: vec4<f32>,    // telecamera principale, distanza dell'erba
    stagione: vec4<f32>,  // autunno, foglie cadute, primavera, densità dell'erba
    misure: vec4<f32>,    // distanza degli alberi, metri per punto a 1 m, fine delle ombre, libero
}
@group(2) @binding(0) var<storage, read> istanze: array<Istanza>;
@group(2) @binding(1) var<storage, read> pezzi: array<vec4<f32>>;
@group(2) @binding(2) var<storage, read> famiglie: array<Famiglia>;
@group(2) @binding(3) var<uniform> gen: Generali;

const LEGNO: u32 = 0u;
const FOGLIA: u32 = 1u;
const FILO: u32 = 2u;
const IMMAGINE: u32 = 3u;

const GIRI: f32 = 8.0;
const ALZATE: vec4<f32> = vec4<f32>(0.0, 0.38, 0.78, 1.30);

struct Vertice {
    @location(0) p: vec4<f32>,
    @location(1) n: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) dati: vec4<u32>,
    @location(4) chi: u32,
}

struct Pianta {
    piede: vec3<f32>,
    famiglia: u32,
    tinta: f32,
    tono: f32,
    b: vec4<f32>,
}

struct Posato {
    p: vec3<f32>,
    /// Dove stava nel fotogramma prima (nello spazio di disegno di allora).
    prima: vec3<f32>,
    n: vec3<f32>,
    uv: vec2<f32>,
    /// Immagini lontane: angolo del secondo riquadro e quanto conta.
    uv2: vec2<f32>,
    misto: f32,
    /// Verso l'osservatore (immagini lontane).
    verso: vec3<f32>,
    alto: f32,
}

fn leggi_pianta(chi: u32) -> Pianta {
    let s = istanze[chi & 0xffffffu];
    var r: Pianta;
    r.piede = pezzi[s.a & 0xfffu].xyz + vec3(f32(s.xz & 0xffffu) / 65535.0 * 512.0, s.y, f32(s.xz >> 16u) / 65535.0 * 512.0);
    r.famiglia = (s.a >> 12u) & 0xffu;
    r.tinta = f32((s.a >> 20u) & 63u) / 63.0;
    r.tono = f32(s.a >> 26u) / 63.0;
    r.b = unpack4x8unorm(s.b);
    return r;
}

/// Spostamento dovuto al vento di un punto alto `h` metri su una pianta che sta in `piede`.
fn soffio(piede: vec3<f32>, q: vec3<f32>, h: f32, flette: f32, fase: f32, foglia: bool, t: f32) -> vec3<f32> {
    let forza = vento();
    let m = piede.xz + amb.origine.xz;
    // raffiche che passano sul bosco
    let raffica = 0.5 + 0.5 * sin(t * 0.55 - dot(m, vec2(0.021, 0.013))) * sin(t * 0.23 - dot(m, vec2(-0.008, 0.017)));
    let dir = vec3(0.86, 0.0, 0.51);
    let f = fract(dot(m, vec2(0.137, 0.271))) * 6.283;
    // tronco: si piega tutto, piano
    let tronco = h * h * 0.0011 * forza * (0.45 + raffica + 0.5 * sin(t * 1.15 + f));
    // rami: ognuno col suo tempo
    let ramo = flette * forza * 0.16 * sin(t * (1.7 + fase * 1.3) + f + fase * 9.0 + h * 0.4) * (0.4 + raffica);
    var s = dir * (tronco + ramo) + vec3(0.0, ramo * 0.35, 0.0);
    if foglia {
        // foglie: tremano veloci e poco
        let k = t * (5.0 + fase * 3.0) + dot(q, vec3(3.1, 2.3, 2.7));
        s += vec3(sin(k), cos(k * 1.31) * 0.7, sin(k * 0.83)) * (0.022 * forza * (0.35 + raffica) * flette);
    }
    return s;
}

/// Quanti fili d'erba restano a una certa distanza (0-1): si dirada piano e chi resta si allarga.
fn quanti_fili(d: f32) -> f32 { return min(1.0, pow(4.0 / max(d, 0.1), 1.19)) * gen.stagione.w; }

fn filo(v: Vertice, r: Pianta, t: f32) -> vec3<f32> {
    // giri di un quarto e specchi: le zolle combaciano sempre
    let g = u32(r.b.w * 255.0 + 0.5);
    var q = v.p.xyz;
    if (g & 1u) != 0u { q = vec3(q.z, q.y, q.x); }
    if (g & 2u) != 0u { q.x = -q.x; }
    if (g & 4u) != 0u { q.z = -q.z; }
    let centro = r.piede + vec3(q.x, 0.0, q.z);
    let d = distance(centro, gen.occhio.xyz);
    let resto = quanti_fili(d);
    let ordine = f32(v.dati.w) / 255.0;
    let mio = ordine * ordine;
    // gli ultimi fili si accorciano fino a sparire prima che la zolla cambi livello
    var alto = satura((resto - mio) / (resto * 0.18 + 0.004)) * r.b.z * 2.0;
    alto *= 1.0 - smoothstep(gen.occhio.w * 0.62, gen.occhio.w * 0.97, d + (r.tono - 0.5) * 8.0);
    // allargamento attorno all'asse del filo: mai più stretto di un punto dello schermo
    let u = v.uv.x - 0.5;
    let largo = 0.0075;
    let voluto = max(largo * min(pow(1.0 / max(resto, 0.02), 0.62), 7.0), d * gen.misure.y * 0.75);
    var lato = v.p.xz - (v.p.xz - vec2(0.0));
    lato = vec2(0.0);
    let ang = f32(v.dati.z) * 0.39 + ordine * 47.0;
    if v.uv.y < 0.999 { lato = vec2(cos(ang), sin(ang)) * u * (voluto - largo) * (1.0 - v.uv.y * v.uv.y * 0.7); }
    let pendenza = (r.b.xy - vec2(0.50196)) * 4.0;
    var p = centro + vec3(lato.x, 0.0, lato.y);
    p.y += dot(pendenza, vec2(q.x, q.z) + lato) + q.y * alto - 0.012;
    // vento: onde che corrono sul prato
    let m = centro.xz + amb.origine.xz;
    let onda = rumore4_livello((m - vec2(0.86, 0.51) * t * 5.0) / 55.0, 1.0).x;
    let piega = v.p.w * q.y * alto * vento() * (0.35 + 1.9 * (onda - 0.3) + 0.25 * sin(t * 3.1 + ordine * 40.0 + m.x));
    p += vec3(0.86, -0.25 * abs(piega), 0.51) * piega;
    return p;
}

/// Dimensioni inquadrate da un'immagine lontana vista da un'altezza `e` (radianti).
fn mezza_misura(f: Famiglia, e: f32) -> vec2<f32> {
    let h = (f.immagine.w - f.immagine.z) * 0.5;
    return vec2(f.immagine.y, h * cos(e) + f.immagine.y * sin(e));
}

/// Quanto si diradano gli alberi lontani, e quanto crescono quelli che restano per coprire lo stesso bosco.
fn resta_lontano(d: f32) -> f32 { return mix(1.0, 0.34, smoothstep(420.0, 1500.0, d)); }

fn posa(v: Vertice, con_prima: bool) -> Posato {
    var o: Posato;
    let r = leggi_pianta(v.chi);
    let f = famiglie[r.famiglia];
    let genere = v.dati.y;
    o.uv = v.uv;
    o.uv2 = v.uv;
    o.verso = vec3(0.0, 1.0, 0.0);
    let t = tempo();
    if genere == IMMAGINE {
        let macchia = f.autunno.w > 3.5;
        var sc = r.b.y * 2.0;
        var alto = r.b.z * 2.0;
        let da = gen.occhio.xyz - r.piede;
        let lunga = length(da);
        if !macchia {
            let cresce = pow(1.0 / resta_lontano(lunga), 0.42);
            sc *= cresce;
            alto *= mix(1.0, cresce, 0.4);
        } else {
            // verso l'orizzonte poche macchie grandi al posto di tante piccole (vedi `scarta.wesl`)
            let cresce = 1.0 + 0.85 * smoothstep(2200.0, 6500.0, lunga);
            sc *= cresce;
            alto *= mix(1.0, cresce, 0.45);
        }
        let mezzo_alto = (f.immagine.w + f.immagine.z) * 0.5 * alto;
        let c = r.piede + vec3(0.0, mezzo_alto, 0.0);
        let d = normalize(gen.occhio.xyz - c);
        // riga: l'altezza da cui è stata presa l'immagine più vicina a quella vera, con un confine diverso per ogni pianta
        let e = asin(clamp(d.y, -1.0, 1.0)) + (r.tono - 0.5) * 0.10;
        var riga = 0.0;
        if e > 0.19 { riga = 1.0; }
        if e > 0.58 { riga = 2.0; }
        if e > 1.04 { riga = 3.0; }
        let alzata = ALZATE[u32(riga)];
        // colonna: due immagini vicine, scelte punto per punto con i puntini
        let giro = fract((atan2(d.x, d.z) / (2.0 * PI)) - r.b.x + 2.0) * GIRI;
        let g0 = floor(giro);
        o.misto = smoothstep(0.25, 0.75, giro - g0);
        let q = vec2(mix(4.0 / 128.0, 124.0 / 128.0, v.uv.x), mix(4.0 / 128.0, 124.0 / 128.0, v.uv.y));
        o.uv = (vec2(g0 % GIRI, riga) + q) / vec2(GIRI, 4.0);
        o.uv2 = (vec2((g0 + 1.0) % GIRI, riga) + q) / vec2(GIRI, 4.0);
        let destra = normalize(vec3(d.z, 0.0, -d.x) + vec3(1e-5, 0.0, 0.0));
        let su = cross(d, destra);
        let m = mezza_misura(f, alzata) * vec2(sc, mix(alto, sc, sin(alzata)));
        let x = (v.uv.x * 2.0 - 1.0) * m.x;
        let y = (1.0 - v.uv.y * 2.0) * m.y;
        // un po' verso chi guarda: il piede non affonda nel pendio dietro
        let avanti = min(f.immagine.y * sc * 0.45, lunga * 0.2);
        var p = c + destra * x + su * y;
        let h = max(p.y - r.piede.y, 0.0);
        let s1 = soffio(r.piede, p, h, 0.0, r.tono, false, t);
        p = mix(p, gen.occhio.xyz, avanti / max(lunga, 1.0));
        o.p = p + s1;
        o.prima = o.p + gen.prima.xyz;
        o.n = destra;
        o.verso = d;
        o.alto = h;
        return o;
    }
    if f.autunno.w > 1.5 && f.autunno.w < 2.5 {
        if genere == FILO {
            o.p = filo(v, r, t);
            if con_prima { o.prima = filo(v, r, gen.prima.w) + gen.prima.xyz; }
        } else {
            // spighe e fiori tra l'erba: carte che seguono la zolla
            let d = distance(r.piede, gen.occhio.xyz);
            let alto = r.b.z * 2.0 * (1.0 - smoothstep(16.0, 26.0, d));
            let pendenza = (r.b.xy - vec2(0.50196)) * 4.0;
            var p = r.piede + v.p.xyz * vec3(1.0, alto, 1.0);
            p.y += dot(pendenza, v.p.xz);
            let s = soffio(r.piede + v.p.xyz, v.p.xyz, 0.0, v.p.w * alto * 0.8, f32(v.dati.z) / 255.0, false, t);
            o.p = p + s;
            if con_prima { o.prima = p + soffio(r.piede + v.p.xyz, v.p.xyz, 0.0, v.p.w * alto * 0.8, f32(v.dati.z) / 255.0, false, gen.prima.w) + gen.prima.xyz; }
        }
        o.n = v.n.xyz;
        o.alto = v.p.y;
        return o;
    }
    let sc = r.b.y * 2.0;
    let alto = r.b.z * 2.0;
    let ang = r.b.x * 2.0 * PI;
    let cs = vec2(cos(ang), sin(ang));
    var q = v.p.xyz * vec3(sc, alto, sc);
    // nessun tronco è dritto
    let pende = f.autunno.w < 2.5;
    if pende {
        let a = r.b.w * 25.1;
        q += vec3(cos(a), 0.0, sin(a)) * (q.y * 0.045 * fract(r.b.w * 7.3));
    }
    q = vec3(q.x * cs.x + q.z * cs.y, q.y, -q.x * cs.y + q.z * cs.x);
    var n = v.n.xyz;
    n = vec3(n.x * cs.x + n.z * cs.y, n.y, -n.x * cs.y + n.z * cs.x);
    o.n = normalize(n);
    let fase = f32(v.dati.w) / 255.0;
    let foglia = genere == FOGLIA;
    if foglia && f.autunno.w > 0.5 && f.autunno.w < 1.5 && fase < gen.stagione.y {
        // foglia caduta: la carta si chiude in un punto
        q = vec3(0.0);
        o.p = r.piede;
        o.prima = o.p + gen.prima.xyz;
        return o;
    }
    let p = r.piede + q;
    o.alto = q.y;
    let forte = select(0.0, 1.0, pende);
    o.p = p + soffio(r.piede, q, max(q.y, 0.0), v.p.w * forte, fase, foglia, t) * forte;
    if con_prima { o.prima = p + soffio(r.piede, q, max(q.y, 0.0), v.p.w * forte, fase, foglia, gen.prima.w) * forte + gen.prima.xyz; }
    return o;
}

/// Quale delle due immagini vicine si usa in questo punto.
fn scegli_immagine(uv: vec2<f32>, uv2: vec2<f32>, misto: f32, pixel: vec2<f32>) -> vec2<f32> {
    if puntini(pixel + vec2(37.0, 17.0)) < misto { return uv2; }
    return uv;
}
