// Vegetazione: colore e luce. La profondità è già decisa: ogni punto passa di qui una volta sola.
import package::shaders::mondo::{amb, satura, quota, rumore4_livello, ripeti, fermo, puntini, luce_volta, luci_accese, aria, PI, mat_colore, caso1};
import package::shaders::luce::{Punto, punto_nuovo, colore_finale, bagna, visibilita, lampade, faro_moto, ambiente_brdf};
import package::shaders::strati::{leggi, leggi_vario, terna, mescola_altezza};
import package::shaders::suolo::{strati, foto, lontano, FINESTRA, quanta_neve, PRATO, PRATO_ALTO, MUSCHIO, ROCCIA, colore_medio};
import package::shaders::verde::{Vertice, Pianta, Famiglia, posa, gen, famiglie, leggi_pianta, scegli_immagine, LEGNO, FOGLIA, FILO, IMMAGINE};
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(20) var carte: texture_2d_array<f32>;
@group(3) @binding(21) var carte_rilievo: texture_2d_array<f32>;
@group(3) @binding(22) var lontane: texture_2d_array<f32>;
@group(3) @binding(23) var lontane_rilievo: texture_2d_array<f32>;
@group(3) @binding(24) var camp: sampler;

const CORTECCIA_PLATANO: i32 = 34;
const CORTECCIA_BETULLA: i32 = 35;

struct Uscita {
    @invariant @builtin(position) posizione: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv2: vec2<f32>,
    /// strato, genere, famiglia, fase
    @location(4) @interpolate(flat) che: vec4<u32>,
    /// tinta della pianta, cielo visibile dentro la chioma
    @location(5) tinta: vec4<f32>,
    /// colore d'autunno, quanto
    @location(6) @interpolate(flat) autunno: vec4<f32>,
    /// misto tra immagini, raggio, neve, altezza
    @location(7) altro: vec4<f32>,
    @location(8) @interpolate(flat) verso: vec3<f32>,
}

const LUMA: vec3<f32> = vec3<f32>(0.3, 0.6, 0.1);

/// Colore d'insieme del posto (foto aerea), a grandi macchie.
fn colore_luogo(p: vec3<f32>, livello: f32) -> vec3<f32> {
    let far = textureSampleLevel(lontano, fermo, (p.xz - amb.lontana.xy) * amb.lontana.z, 0.0).rgb;
    let c = p.xz - view.world_position.xz;
    let f = smoothstep(1300.0, 1650.0, max(abs(c.x), abs(c.y)));
    if f >= 1.0 { return far; }
    let m = p.xz + amb.origine.xz;
    return mix(textureSampleLevel(foto, ripeti, m / FINESTRA, livello).rgb, far, f);
}

/// Il colore del prato in un punto: gli stessi conti di `materia_suolo`, con le immagini ridotte al loro colore medio.
fn colore_prato(p: vec3<f32>, m: vec2<f32>, y: f32, d: f32, tosata: bool) -> vec3<f32> {
    let ru = rumore4_livello(m / 61.0, 0.0);
    let rf = rumore4_livello(m / 13.0, 0.0);
    var t_inc = smoothstep(0.35, 0.75, ru.x + (rf.y - 0.5) * 0.5);
    if tosata { t_inc *= 0.25; }
    var c = mix(colore_medio(PRATO), colore_medio(PRATO_ALTO), max(t_inc, smoothstep(1500.0, 1900.0, y)));
    let k = colore_luogo(p, 1.0);
    let lk = dot(k, LUMA);
    let verso_foto = mix(0.28, 0.75, smoothstep(60.0, 420.0, d));
    c = mix(c, k / max(lk, 0.02) * dot(c, LUMA), verso_foto * 0.55);
    return c * mix(1.0, clamp(lk / 0.095, 0.55, 1.7), verso_foto * 0.6);
}

@vertex
fn vertex(v: Vertice) -> Uscita {
    var o: Uscita;
    let s = posa(v, false);
    o.posizione = view.clip_from_world * vec4(s.p, 1.0);
    o.p = s.p;
    o.n = s.n;
    o.uv = s.uv;
    o.uv2 = s.uv2;
    o.verso = s.verso;
    let r = leggi_pianta(v.chi);
    let f = famiglie[r.famiglia];
    o.che = vec4(v.dati.x, v.dati.y, r.famiglia, v.dati.w);
    if v.dati.y == IMMAGINE { o.che.x = u32(max(f.immagine.x, 0.0)); }
    let m = r.piede.xz + amb.origine.xz;
    let y = quota(r.piede);
    // da pianta a pianta: più chiara o scura, più gialla o più azzurra
    let caldo = r.tinta * 2.0 - 1.0;
    var tinta = vec3(1.0 + 0.20 * caldo, 1.0 + 0.03 * caldo, 1.0 - 0.22 * caldo) * mix(0.70, 1.32, r.tono);
    let ramo = (f32(v.dati.z) - 128.0) / 128.0;
    var autunno = 0.0;
    if v.dati.y == FILO {
        let d = distance(s.p, view.world_position);
        let tosata = f.forma.y < 0.12;
        let suolo = colore_prato(s.p, s.p.xz + amb.origine.xz, y, d, tosata);
        // alla base il colore del terreno, in punta più chiaro e più secco
        let secco = satura((r.tinta - 0.55) * 1.2 + ramo * 0.35) * select(1.0, 0.25, tosata);
        let punta = mix(suolo * vec3(1.30, 1.34, 1.0), dot(suolo, LUMA) * vec3(2.2, 1.65, 0.75), secco * 0.75 * v.uv.y);
        tinta = mix(suolo * 0.85, punta, v.uv.y) * (1.0 + 0.32 * ramo * (0.4 + 0.6 * v.uv.y));
        autunno = gen.stagione.x * 0.45 * step(0.0, 1.0 - 0.0);
        autunno = max(autunno, smoothstep(1700.0, 2200.0, y) * 0.5);
    } else if v.dati.y != LEGNO {
        // i grandi toni del versante vengono dalla foto: ogni bosco ha i suoi
        let k = colore_luogo(r.piede, 4.0);
        let lk = max(dot(k, LUMA), 0.004);
        tinta *= pow(clamp(lk / 0.042, 0.45, 2.2), 0.45) * mix(vec3(1.0), clamp(k / lk / vec3(0.95, 1.08, 0.72), vec3(0.6), vec3(1.5)), 0.35);
        tinta *= vec3(1.0 + 0.24 * ramo, 1.0 + 0.18 * ramo, 1.0 + 0.08 * ramo);
        if (f.autunno.w > 0.5 && f.autunno.w < 1.5) || f.autunno.w > 3.5 {
            // ogni albero ingiallisce a modo suo, prima in alto sul monte
            let anticipo = r.tinta * 0.5 + ramo * 0.12 + smoothstep(500.0, 1500.0, y) * 0.35;
            autunno = smoothstep(0.65, 1.15, gen.stagione.x * 1.15 + anticipo - 0.12) * select(1.0, 0.75, f.autunno.w > 3.5);
            // qualche pianta mostra già foglie secche d'estate
            autunno = max(autunno, smoothstep(0.94, 1.0, r.tinta) * 0.16);
            tinta = mix(tinta, tinta * vec3(1.35, 1.30, 0.75), gen.stagione.z * 0.7);
        }
    }
    o.tinta = vec4(tinta, v.n.w);
    o.autunno = vec4(f.autunno.rgb, autunno);
    let neve = quanta_neve(m, vec3(0.0, 1.0, 0.0), y);
    o.altro = vec4(s.misto, f.immagine.y, neve, s.alto);
    return o;
}

/// Il sole su una foglia: diffusa un po' avvolgente, luce che attraversa, lucido tenue. Niente Fresnel radente: su migliaia di
/// foglie girate a caso diventerebbe un velo bianco controluce.
fn sole_su_foglia(s: Punto, l: vec3<f32>, e: vec3<f32>) -> vec3<f32> {
    let nl = dot(s.n, l);
    let davanti = satura((nl + 0.15) / 1.15);
    let dietro = pow(satura(dot(-s.v, l)), 5.0);
    let attraversa = satura((0.55 - nl) / 1.55) * 0.75 + 0.9 * dietro;
    let nh = satura(dot(s.n, normalize(l + s.v)));
    let a = s.ruvido * s.ruvido;
    let d = (nh * a * a - nh) * nh + 1.0;
    let lucido = 0.035 * a * a / (PI * d * d) * 0.14 * satura(nl * 2.0) * s.ao;
    return (s.colore / PI * davanti + s.passa / PI * attraversa + vec3(lucido)) * e;
}

/// Luce sulle foglie: come `illumina`, ma il riflesso è quello diffuso della volta (una foglia è ruvida) e costa la metà.
/// `chiuso` = quanto il punto sta dentro la chioma: dove non ci sono più le ombre vere fa ombra lui.
fn luce_foglia(s: Punto, chiuso: f32, scosta: f32) -> vec3<f32> {
    let l = amb.luce_dir.xyz;
    let d = distance(s.p, view.world_position);
    // si guarda l'ombra un po' più verso il sole: una foglia del guscio non si fa ombra con la carta accanto
    let vis = visibilita(s.p + l * scosta, normalize(s.n * 0.4 + l), s.pixel, true);
    let lontano = smoothstep(gen.misure.z * 0.75, gen.misure.z, d);
    let sole = vis.sole * mix(1.0, smoothstep(0.05, 0.62, 1.0 - chiuso), 0.25 + 0.75 * lontano);
    let f0 = vec3(0.16 * s.riflettanza * s.riflettanza);
    var c = sole_su_foglia(s, l, amb.luce.rgb * sole);
    // la mappa della visibilità conta le chiome come piene: per le foglie stesse sarebbe buio due volte
    let aperto = mix(vis.cielo, 1.0, 0.5);
    let cielo = aperto * s.ao;
    let volta = luce_volta(s.n);
    let sole_a_terra = amb.luce.rgb * max(l.y, 0.0) / PI;
    let sopra = luce_volta(vec3(0.0, 1.0, 0.0));
    // dentro una chioma la luce rimbalza verde da foglia a foglia
    let rimbalzo = (sole_a_terra * vis.attorno + sopra * vis.cielo) * vec3(0.15, 0.16, 0.10) * (0.35 + 0.65 * satura(0.55 - 0.45 * s.n.y)) * (0.35 + 0.65 * s.ao);
    let tra_foglie = amb.luce.rgb / PI * (vis.sole * 0.6 + vis.attorno * 0.4) * (s.colore + s.passa * 0.7) * 0.42 * (0.4 + 0.6 * s.ao);
    c += s.colore * (volta * cielo + rimbalzo + tra_foglie);
    c += s.passa * luce_volta(-s.n) * cielo * 0.6;
    // una chioma non ha un bordo liscio: niente alone chiaro di Fresnel sui contorni
    let nv = max(dot(s.n, s.v), 0.4);
    c += luce_volta(reflect(-s.v, s.n)) * cielo * ambiente_brdf(f0, s.ruvido, nv) * 0.8;
    if luci_accese() > 0.0 { c += lampade(s, f0, s.colore); }
    c += faro_moto(s, f0, s.colore);
    return c;
}

fn innevata(c: vec3<f32>, quanto: f32) -> vec3<f32> { return mix(c, vec3(0.80, 0.83, 0.88), quanto); }

@fragment
fn fragment(in: Uscita) -> @location(0) vec4<f32> {
    var s = punto_nuovo();
    s.p = in.p;
    s.v = normalize(view.world_position - in.p);
    s.pixel = in.posizione;
    let n0 = normalize(in.n);
    s.ng = n0;
    s.n = n0;
    let neve = in.altro.z;
    if in.che.y == LEGNO {
        let strato = i32(in.che.x);
        let uv = in.uv * strati[strato].x;
        var m = leggi(strato, uv);
        let mondo = in.p.xz + amb.origine.xz;
        if strato == ROCCIA {
            // muschio e licheni sulle facce che guardano in alto
            let r = rumore4_livello(mondo / 3.1 + in.p.y * 0.13, 0.0);
            let t = smoothstep(0.45, 0.8, n0.y + (r.y - 0.5) * 0.9);
            m = mescola_altezza(m, leggi(MUSCHIO, in.uv * strati[MUSCHIO].x), t, 0.3);
        } else if strato == CORTECCIA_BETULLA {
            // corteccia bianca con le strisce scure, nera e spaccata al piede
            let r = rumore4_livello(vec2(in.uv.x * 0.35, in.uv.y * 1.9) * 0.6, 1.0);
            let righe = smoothstep(0.60, 0.70, r.y) * 0.75;
            let piede = smoothstep(1.6, 0.2, in.altro.w + (r.x - 0.5) * 2.2);
            m.colore = mix(vec3(0.44, 0.42, 0.37) * (0.8 + 0.4 * r.z), vec3(0.028, 0.025, 0.022), max(righe, piede));
        } else if strato == CORTECCIA_PLATANO {
            // scaglie: chiare dove la corteccia è caduta, grigio oliva dove resta
            let r = rumore4_livello(in.uv * vec2(0.42, 0.30), 0.5);
            m.colore *= mix(vec3(0.62, 0.62, 0.52), vec3(1.35, 1.30, 1.05), smoothstep(0.46, 0.54, r.y));
        }
        s.n = normalize(terna(n0, in.p, uv) * m.n);
        s.colore = innevata(m.colore * mix(0.8, 1.15, in.tinta.g * 0.7), neve * smoothstep(0.35, 0.8, s.n.y));
        s.ruvido = max(m.ruvido, 0.6);
        s.riflettanza = 0.35;
        s.ao = m.ao * in.tinta.a;
        bagna(&s, amb.suolo.x * 0.8 * (1.0 - neve), 0.8);
        return colore_finale(s);
    }
    var chiuso = 1.0 - in.tinta.a;
    var scosta = 0.0;
    if in.che.y == FOGLIA {
        let c = textureSampleBias(carte, camp, in.uv, i32(in.che.x), view.mip_bias);
        let r = textureSampleBias(carte_rilievo, camp, in.uv, i32(in.che.x), view.mip_bias);
        var col = c.rgb * in.tinta.rgb;
        // l'autunno non tocca il legno dei rametti: si riconosce perché non lascia passare luce
        let secca = in.autunno.a * satura(r.b * 4.0);
        col = mix(col, in.autunno.rgb * (0.45 + 0.8 * satura(dot(c.rgb, LUMA) / 0.055)) * in.tinta.g, secca);
        // ciuffi di 20-40 cm più chiari o più scuri e girati diversamente: una carta grande non è mai un colore solo.
        // (0,21875 x 1024 m è intero: il disegno non salta quando si sposta l'origine)
        let ciuffi = rumore4_livello(vec2(in.p.x + in.p.y * 0.5, in.p.z + in.p.y * 0.25) * 0.21875, 0.0);
        col *= 0.52 + 0.96 * ciuffi.y;
        let xy = r.rg * 2.0 - 1.0 + (ciuffi.xz - 0.5) * 0.9;
        s.n = normalize(terna(n0, in.p, in.uv) * vec3(xy * vec2(1.0, -1.0) * 1.15, 1.0));
        s.passa = col * vec3(1.02, 1.06, 0.66) * r.b * 1.12;
        s.colore = innevata(col, neve * smoothstep(0.1, 0.7, n0.y) * 0.85);
        s.ruvido = 0.62;
        s.riflettanza = 0.42;
        s.ao = in.tinta.a * mix(0.45, 1.0, r.a);
        scosta = 0.75;
    } else if in.che.y == FILO {
        let col = mix(in.tinta.rgb, in.autunno.rgb, in.autunno.a);
        s.colore = innevata(col, neve);
        s.passa = col * vec3(1.05, 1.15, 0.6) * 0.75 * in.uv.y;
        s.ruvido = 0.6;
        s.riflettanza = 0.4;
        s.ao = in.tinta.a;
        chiuso = 1.0 - satura(in.tinta.a * 1.3);
        s.n = n0;
    } else {
        let dx = dpdx(in.uv);
        let dy = dpdy(in.uv);
        let uv = scegli_immagine(in.uv, in.uv2, in.altro.x, in.posizione.xy);
        let c = textureSampleGrad(lontane, camp, uv, i32(in.che.x), dx * 0.8, dy * 0.8);
        let r = textureSampleGrad(lontane_rilievo, camp, uv, i32(in.che.x), dx * 0.8, dy * 0.8);
        let xy = r.rg * 2.0 - 1.0;
        let z = sqrt(max(1.0 - dot(xy, xy), 0.03));
        let destra = n0;
        let su = cross(in.verso, destra);
        s.n = normalize(destra * xy.x + su * xy.y + in.verso * z);
        var col = c.rgb * mix(vec3(1.0), in.tinta.rgb, satura(r.b * 5.0));
        let secca = in.autunno.a * satura(r.b * 4.0);
        col = mix(col, in.autunno.rgb * (0.45 + 0.8 * satura(dot(c.rgb, LUMA) / 0.055)) * in.tinta.g, secca);
        // d'inverno i rami spogli: grigio bruno
        col = mix(col, vec3(0.055, 0.046, 0.038), gen.stagione.y * step(0.01, in.autunno.a) * 0.9);
        s.passa = col * vec3(1.02, 1.06, 0.66) * r.b * 1.0;
        s.colore = innevata(col, neve * smoothstep(0.1, 0.8, s.n.y) * 0.8);
        s.ruvido = 0.7;
        s.riflettanza = 0.35;
        s.ao = r.a;
        // il punto vero sta davanti al piano dell'immagine
        s.p += in.verso * z * in.altro.y * 0.4;
        chiuso = 1.0 - r.a;
    }
    s.ng = s.n;
    let b = amb.suolo.x * (1.0 - neve);
    s.colore *= mix(1.0, 0.78, b);
    s.ruvido = mix(s.ruvido, 0.34, b * 0.8);
    return vec4(min(aria(luce_foglia(s, chiuso, scosta), s.p), vec3(600.0)), 1.0);
}
