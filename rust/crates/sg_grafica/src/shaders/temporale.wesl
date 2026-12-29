// Ricostruisce l'immagine piena da quella ridotta di adesso e dalla storia dei fotogrammi passati.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Parametri {
    prima_da_adesso: mat4x4<f32>,
    interna: vec2<f32>,
    piena: vec2<f32>,
    scarto: vec2<f32>,
    nuova: f32,
    // da quanti fotogrammi è tutto immobile (modalità foto), 0 = si gioca
    fermo: f32,
}
@group(0) @binding(0) var adesso: texture_2d<f32>;
@group(0) @binding(1) var storia: texture_2d<f32>;
@group(0) @binding(2) var moto: texture_2d<f32>;
@group(0) @binding(3) var profondita: texture_depth_2d;
@group(0) @binding(4) var lineare: sampler;
@group(0) @binding(5) var<uniform> par: Parametri;

struct Uscita { @location(0) colore: vec4<f32>, @location(1) storia: vec4<f32> }

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.25, 0.5, 0.25)); }
// Compressione reversibile: un punto molto luminoso non domina la media (niente sfarfallii)
fn stringi(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + luma(c)); }
fn allarga(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - luma(c), 1e-3); }
// La stessa cosa, molto più leggera: nelle foto le luci sfocate devono restare dischi pieni e luminosi
fn stringi_poco(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + luma(c) * 0.08); }
fn allarga_poco(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - luma(c) * 0.08, 1e-2); }
fn a_ycc(c: vec3<f32>) -> vec3<f32> {
    return vec3(dot(c, vec3(0.25, 0.5, 0.25)), dot(c, vec3(0.5, 0.0, -0.5)), dot(c, vec3(-0.25, 0.5, -0.25)));
}
fn da_ycc(c: vec3<f32>) -> vec3<f32> {
    let t = c.x - c.z;
    return vec3(t + c.y, c.x + c.z, t - c.y);
}

// Storia con filtro Catmull-Rom in 5 letture: non si sfoca mentre ci si muove
fn leggi_storia(uv: vec2<f32>) -> vec4<f32> {
    let dim = par.piena;
    let p = uv * dim;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (c - 1.0) / dim;
    let p3 = (c + 2.0) / dim;
    let p12 = (c + w2 / w12) / dim;
    var r = textureSampleLevel(storia, lineare, vec2(p12.x, p12.y), 0.0) * (w12.x * w12.y);
    r += textureSampleLevel(storia, lineare, vec2(p12.x, p0.y), 0.0) * (w12.x * w0.y);
    r += textureSampleLevel(storia, lineare, vec2(p0.x, p12.y), 0.0) * (w0.x * w12.y);
    r += textureSampleLevel(storia, lineare, vec2(p3.x, p12.y), 0.0) * (w3.x * w12.y);
    r += textureSampleLevel(storia, lineare, vec2(p12.x, p3.y), 0.0) * (w12.x * w3.y);
    let peso = w12.x * w12.y + w12.x * w0.y + w0.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(r / peso, vec4(0.0));
}

// Quanto è lontano un punto, a gradini del 26 % (1-62; 0 = non si sa). Sta nell'alfa della storia insieme alla durata:
// alfa = gradino * 32 + durata (0-31).
fn gradino(z: f32) -> f32 { return select(62.0, 1.0 + clamp(round(-3.0 * log2(z)), 0.0, 60.0), z > 0.0); }

@fragment
fn fragment(in: FullscreenVertexOutput) -> Uscita {
    let uv = in.uv;
    let scala = par.interna / par.piena;
    if par.fermo > 0.5 && par.nuova < 0.5 {
        // tutto fermo: media vera di tanti fotogrammi, ognuno con altri campioni. Niente ghigliottina sui colori vecchi.
        let q = uv * par.interna;
        var somma = vec3(0.0);
        var pesi = 0.0;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let t = clamp(vec2<i32>(floor(q)) + vec2(x, y), vec2(0), vec2<i32>(par.interna) - 1);
                let d = vec2<f32>(t) + 0.5 + par.scarto - q;
                let w = exp(-2.9 * dot(d, d));
                somma += stringi_poco(max(textureLoad(adesso, t, 0).rgb, vec3(0.0))) * w;
                pesi += w;
            }
        }
        let vecchio = textureLoad(storia, vec2<i32>(in.position.xy), 0);
        // la storia di quando ci si muoveva vale pochi fotogrammi, poi non si vede più
        let c = allarga_poco(mix(stringi_poco(vecchio.rgb), somma / max(pesi, 1e-4), 1.0 / (par.fermo + 2.0)));
        var u: Uscita;
        u.colore = vec4(c, 1.0);
        u.storia = vec4(c, 1.0);
        return u;
    }
    // dove cade questo pixel nell'immagine piccola: i campioni sono spostati di "scarto"
    let q = uv * par.interna;
    let base = floor(q);
    let limite = vec2<i32>(par.interna) - 1;

    var somma = vec3(0.0);
    var pesi = 0.0;
    var m1 = vec3(0.0);
    var m2 = vec3(0.0);
    var mn = vec3(1e9);
    var mx = vec3(-1e9);
    var vicino = 0.0;
    var dove = vec2<i32>(base);
    var migliore = 0.0;
    var mosso = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let t = clamp(vec2<i32>(base) + vec2(x, y), vec2(0), limite);
            let letto = textureLoad(adesso, t, 0);
            let c = a_ycc(stringi(max(letto.rgb, vec3(0.0))));
            // gocce, fiocchi e fumo lasciano qui quanto hanno coperto
            if abs(x) + abs(y) < 2 { mosso = max(mosso, 1.0 - letto.a); }
            // centro vero del campione: con questa proiezione il disegno si sposta di -scarto (in pixel interni)
            let d = (vec2<f32>(t) + 0.5 + par.scarto - q);
            let r2 = dot(d, d);
            // più si ingrandisce, più il filtro è stretto attorno al pixel finale
            let w = exp(-2.3 * r2);
            somma += c * w;
            pesi += w;
            migliore = max(migliore, exp(-3.2 * r2 / max(scala.x, 0.3)));
            m1 += c;
            m2 += c * c;
            mn = min(mn, c);
            mx = max(mx, c);
            let z = textureLoad(profondita, t, 0);
            if z > vicino { vicino = z; dove = t; }
        }
    }
    let ora = somma / max(pesi, 1e-4);

    // da dove viene questo pixel
    var uv_prima: vec2<f32>;
    if vicino <= 0.0 {
        let ndc = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
        let p = par.prima_da_adesso * ndc;
        uv_prima = vec2(p.x / p.w * 0.5 + 0.5, 0.5 - p.y / p.w * 0.5);
    } else {
        uv_prima = uv - textureLoad(moto, dove, 0).xy;
    }
    var ris = ora;
    var accumulo = 0.0;
    let qui = gradino(textureLoad(profondita, clamp(vec2<i32>(base), vec2(0), limite), 0));
    let fuori = any(uv_prima < vec2(0.0)) || any(uv_prima > vec2(1.0));
    if par.nuova < 0.5 && !fuori {
        let s = leggi_storia(uv_prima);
        var vecchio = a_ycc(stringi(s.rgb));
        let media = m1 / 9.0;
        let sigma = sqrt(max(m2 / 9.0 - media * media, vec3(0.0)));
        let velocita = length((uv - uv_prima) * par.piena);
        let gamma = mix(1.5, 1.0, clamp(velocita * 0.1, 0.0, 1.0));
        let lo = max(mn, media - sigma * gamma);
        let hi = min(mx, media + sigma * gamma);
        let centro = (lo + hi) * 0.5;
        let mezza = (hi - lo) * 0.5 + 1e-4;
        let v = (vecchio - centro) / mezza;
        let k = max(max(abs(v.x), abs(v.y)), abs(v.z));
        var tagliato = 0.0;
        if k > 1.0 {
            vecchio = centro + (vecchio - centro) / k;
            tagliato = clamp((k - 1.0) * 0.5, 0.0, 1.0);
        }
        let segnato = textureLoad(storia, clamp(vec2<i32>(uv_prima * par.piena), vec2(0), vec2<i32>(par.piena) - 1), 0).a;
        let prima = floor(segnato / 32.0);
        accumulo = (segnato - prima * 32.0) / 31.0 * (1.0 - tagliato * 0.6);
        // Qui prima c'era qualcosa di molto più vicino (un palo che si è spostato): il suo colore non c'entra più. Si
        // confronta con il punto più vicino dei nove attorno, così il bordo di ciò che sta fermo non perde la sua storia.
        // Da fermi no: le chiome bucherellate cambiano a ogni fotogramma e perderebbero la media.
        let scoperto = par.fermo > -0.5 && prima > 0.0 && prima + 1.5 < gradino(vicino);
        if scoperto { accumulo = 0.0; }
        // quanto conta il campione di adesso: poco dove la storia è lunga e il campione è lontano dal centro
        let n = accumulo * 32.0;
        let minimo = mix(0.045, 0.12, clamp(velocita * 0.04, 0.0, 1.0));
        let alfa = clamp(max(migliore / (n + 1.0), minimo * migliore) + 0.004, 0.0, 1.0);
        // appena scoperto c'è un campione solo: si prende la media dei vicini, se no resta una grana
        let adesso_qui = select(ora, mix(ora, media, 0.7), scoperto);
        ris = mix(vecchio, adesso_qui, max(select(alfa, 0.9, scoperto), clamp(mosso, 0.0, 1.0) * 0.55));
    }
    let lunga = min(accumulo + migliore / 32.0, 1.0);
    let c = allarga(clamp(da_ycc(ris), vec3(0.0), vec3(0.9995)));
    var u: Uscita;
    u.colore = vec4(c, 1.0);
    u.storia = vec4(c, qui * 32.0 + round(lunga * 31.0));
    return u;
}
