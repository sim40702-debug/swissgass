// Che cosa c'è per terra in un punto: prato, bosco, roccia, ghiaia… Lo usano il terreno, i bordi delle strade e l'erba.
import package::shaders::mondo::{amb, satura, ripeti, fermo, rumore4, rumore4_livello, mat_colore};
import package::shaders::strati::{Materia, leggi, leggi_vario, mescola, mescola_altezza};
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(10) var<storage, read> strati: array<vec4<f32>>;
@group(3) @binding(11) var foto: texture_2d<f32>;
@group(3) @binding(12) var suolo: texture_2d<f32>;
@group(3) @binding(13) var lontano: texture_2d<f32>;

// numeri degli strati: ordine di sg_forme::strato::Strato
const ASFALTO: i32 = 0;
const ASFALTO_VECCHIO: i32 = 1;
const GHIAIA: i32 = 21;
const TERRA: i32 = 23;
const PRATO: i32 = 24;
const PRATO_ALTO: i32 = 25;
const SOTTOBOSCO: i32 = 26;
const MUSCHIO: i32 = 27;
const ROCCIA: i32 = 28;
const FALESIA: i32 = 29;
const GHIAIONE: i32 = 30;
const RIVA: i32 = 31;
const NEVE: i32 = 32;

/// Finestra di foto e maschere: 4 km che si ripetono.
const FINESTRA: f32 = 4000.0;

struct Macro { colore: vec3<f32>, bosco: f32, uso: i32, abitato: f32, vicino: f32, greto: f32 }

/// Colore d'insieme e uso del suolo. `m` = coordinate vere (x, z), `d` = distanza dall'occhio.
fn macro_suolo(p: vec3<f32>, m: vec2<f32>, d: f32) -> Macro {
    var r: Macro;
    let uvl = (p.xz - amb.lontana.xy) * amb.lontana.z;
    let far = textureSampleLevel(lontano, fermo, uvl, 0.0);
    // le mappe fini valgono fino a 1700 m
    let c = p.xz - view.world_position.xz;
    let f = smoothstep(1300.0, 1650.0, max(abs(c.x), abs(c.y)));
    r.colore = far.rgb;
    r.bosco = far.a;
    r.vicino = 1.0 - f;
    if f < 1.0 {
        let uv = m / FINESTRA;
        let vicina = textureSampleGrad(foto, ripeti, uv, dpdx(p.xz) / FINESTRA, dpdy(p.xz) / FINESTRA).rgb;
        r.colore = mix(vicina, far.rgb, f);
        // bordi degli usi mossi dal rumore: mai a quadretti
        let sposta = (rumore4_livello(m / 37.0, 0.0).xy - 0.5) * 7.0 + (rumore4_livello(m / 9.0, 0.0).zy - 0.5) * 2.0;
        let q = textureSampleLevel(suolo, ripeti, (m + sposta) / FINESTRA, 0.0);
        r.bosco = mix(q.r, far.a, f);
        r.abitato = q.b;
        r.greto = q.a * (1.0 - f);
        let t = vec2<i32>(fract((m + sposta) / FINESTRA) * 1000.0);
        r.uso = i32(textureLoad(suolo, t, 0).g * 255.0 + 0.5);
    }
    return r;
}

fn colore_medio(strato: i32) -> vec3<f32> {
    return textureSampleLevel(mat_colore, ripeti, vec2(0.5), strato, 9.0).rgb;
}

fn colore_calcolato(m: vec2<f32>, y: f32, n: vec3<f32>) -> vec4<f32> {
    let pende = length(n.xz) / max(n.y, 0.05);
    let v = (rumore4_livello(m / 2900.0, 0.0).x - 0.5) * 2.0;
    let versante = smoothstep(0.06, 0.22, pende);
    let limite = 1800.0 + v * 130.0 - pende * 150.0;
    let alto = smoothstep(limite - 90.0, limite + 90.0, y);
    let sasso = max(smoothstep(2150.0, 2650.0, y), smoothstep(0.85, 1.35, pende) * (0.45 + 0.55 * smoothstep(1300.0, 2000.0, y)));
    // bosco, fondovalle, pascolo, roccia (medie delle foto di Locarno, lineari)
    var c = mix(vec3(0.168, 0.216, 0.098), vec3(0.072, 0.093, 0.051), versante);
    c = mix(c, vec3(0.216, 0.235, 0.122), alto);
    c = mix(c, vec3(0.246, 0.238, 0.209), sasso);
    return vec4(c, versante * (1.0 - alto) * (1.0 - sasso) * 0.88);
}

/// Il materiale del suolo naturale in un punto. `n` = normale, `y` = quota.
fn materia_suolo(p: vec3<f32>, m: vec2<f32>, n: vec3<f32>, y: f32, d: f32) -> Materia {
    return materia_suolo_su(p, m, m, n, y, d);
}

/// Come sopra, con le coordinate `uv` (metri) del disegno: sulle scarpate ripide la pianta lo stirerebbe.
fn materia_suolo_su(p: vec3<f32>, m: vec2<f32>, uv: vec2<f32>, n: vec3<f32>, y: f32, d: f32) -> Materia {
    var k = macro_suolo(p, m, d);
    // oltre il bordo della mappa lontana (12 km) il colore nasce da quota e pendenza, con gli stessi limiti di
    // `sg_converti::orizzonte::colore_calcolato`: se no l'ultimo punto della mappa si stira in strisce
    let bordo = abs((p.xz - amb.lontana.xy) * amb.lontana.z - 0.5);
    let fuori = smoothstep(0.44, 0.49, max(bordo.x, bordo.y));
    if fuori > 0.0 {
        let c = colore_calcolato(m, y, n);
        k.colore = mix(k.colore, c.rgb, fuori);
        k.bosco = mix(k.bosco, c.a, fuori);
    }
    let ru = rumore4(m / 61.0);
    let rf = rumore4(m / 13.0);
    let pendenza = 1.0 - n.y;
    var ris: Materia;
    if d < 420.0 {
        // --- erba: tosata nei parchi, alta nei prati e in quota
        let alto = smoothstep(1500.0, 1900.0, y);
        var a: Materia;
        let prato = leggi_vario(PRATO, uv * strati[PRATO].x, m / 23.0);
        let incolto = leggi_vario(PRATO_ALTO, uv * strati[PRATO_ALTO].x, m / 29.0);
        var t_inc = smoothstep(0.35, 0.75, ru.x + (rf.y - 0.5) * 0.5);
        if k.uso == 1 || k.uso == 3 || k.uso == 4 { t_inc *= 0.25; }
        a = mescola_altezza(prato, incolto, max(t_inc, alto), 0.9);
        // terra nuda dove l'erba si dirada; nell'abitato cortili di ghiaia
        // (il rumore sta quasi sempre tra 0,3 e 0,7: le soglie sono larghe perché le chiazze sfumino)
        let mossa = rumore4(m / 3.7).y;
        var nuda = smoothstep(0.66, 0.95, rf.x * 0.5 + ru.y * 0.35 + mossa * 0.25) * 0.8;
        if k.uso == 5 || k.uso == 6 || k.uso == 7 { nuda = max(nuda, smoothstep(0.55, 0.95, ru.x * 0.45 + rf.y * 0.35 + mossa * 0.25 + (k.abitato - 0.5) * 0.35)); }
        let quale = select(TERRA, GHIAIA, k.uso == 6 || k.uso == 7 || (k.uso == 5 && k.abitato > 0.5));
        if nuda > 0.01 { a = mescola_altezza(a, leggi(quale, uv * strati[quale].x), satura(nuda), 0.7); }
        // --- sottobosco: foglie, muschio, terra
        let b = smoothstep(0.3, 0.6, k.bosco + (rf.x - 0.5) * 0.35);
        if b > 0.01 {
            var s = leggi_vario(SOTTOBOSCO, uv * strati[SOTTOBOSCO].x, m / 17.0);
            let mu = smoothstep(0.5, 0.7, rf.y * 0.6 + ru.x * 0.4);
            if mu > 0.01 { s = mescola_altezza(s, leggi(MUSCHIO, uv * strati[MUSCHIO].x), mu, 0.25); }
            a = mescola_altezza(a, s, b, 0.3);
        }
        // --- riva
        let riva = smoothstep(1.3, 0.35, y - amb.bruma.z + (rf.y - 0.5) * 0.7);
        if riva > 0.01 { a = mescola_altezza(a, leggi_vario(RIVA, uv * strati[RIVA].x, m / 19.0), riva, 0.3); }
        // --- greto: ciottoli e ghiaia lungo i fiumi
        let greto = smoothstep(0.08, 0.35, k.greto + (rf.x - 0.5) * 0.2) * (1.0 - riva);
        if greto > 0.01 {
            let sassi = mescola_altezza(leggi_vario(RIVA, uv * strati[RIVA].x, m / 19.0), leggi(GHIAIA, uv * strati[GHIAIA].x), smoothstep(0.4, 0.6, ru.y), 0.4);
            a = mescola_altezza(a, sassi, greto, 0.3);
        }
        // il colore d'insieme della foto resta nelle grandi macchie, senza farsi riconoscere
        let verso_foto = mix(0.28, 0.75, smoothstep(60.0, 420.0, d));
        let medio = max(dot(a.colore, vec3(0.3, 0.6, 0.1)), 0.004);
        let tinta = k.colore / max(dot(k.colore, vec3(0.3, 0.6, 0.1)), 0.02);
        a.colore = mix(a.colore, tinta * medio, verso_foto * 0.55);
        a.colore *= mix(1.0, clamp(dot(k.colore, vec3(0.3, 0.6, 0.1)) / 0.095, 0.55, 1.7), verso_foto * 0.6);
        // --- roccia sulle pareti: proiettata dai lati
        let rip = smoothstep(0.24, 0.36, pendenza + (rf.x - 0.5) * 0.14 + alto * 0.05);
        if rip > 0.01 {
            let asse = abs(n);
            let quota_uv = vec2(select(m.x, m.y, asse.x > asse.z), -y);
            var r = leggi_vario(ROCCIA, quota_uv * strati[ROCCIA].x, m / 31.0);
            let gr = leggi(FALESIA, quota_uv * strati[FALESIA].x);
            r.colore = r.colore * (0.55 + 0.9 * gr.altezza);
            r.colore = mix(r.colore, tinta * dot(r.colore, vec3(0.3, 0.6, 0.1)), 0.25);
            a = mescola_altezza(a, r, rip, 0.35);
        }
        ris = a;
    }
    if d > 300.0 {
        // lontano: il colore della foto, con grana e roccia
        var g: Materia;
        let var_l = (ru.x - 0.5) * 0.35 + (rf.y - 0.5) * 0.25;
        g.colore = k.colore * (1.0 + var_l);
        // il bosco visto da lontano è scuro e mosso
        let r = smoothstep(0.3, 0.45, pendenza);
        g.colore = mix(g.colore, vec3(0.155, 0.147, 0.135) * (0.8 + ru.y * 0.5), r * 0.7);
        g.n = normalize(vec3((rf.x - 0.5) * 0.5, (rf.y - 0.5) * 0.5, 1.0));
        g.ruvido = 0.95;
        g.ao = 1.0;
        g.altezza = 0.5;
        if d >= 420.0 { ris = g; } else { ris = mescola(ris, g, smoothstep(300.0, 420.0, d)); }
    }
    return ris;
}

/// Neve: permanente in quota e caduta di fresco. Ritorna quanto copre (0-1).
fn quanta_neve(m: vec2<f32>, n: vec3<f32>, y: f32) -> f32 {
    let ru = rumore4_livello(m / 170.0, 0.0);
    let mosso = (ru.x - 0.5) * 420.0 + (ru.y - 0.5) * 160.0;
    let fissa = smoothstep(-60.0, 220.0, y - amb.nuvole.w + mosso) * smoothstep(0.45, 0.72, n.y);
    let fresca = amb.suolo.z * smoothstep(-90.0, 60.0, y - amb.suolo.w + mosso * 0.25) * smoothstep(0.35, 0.7, n.y);
    return max(fissa, fresca);
}
