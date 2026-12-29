// Pioggia e neve: una scatola di gocce che segue la telecamera. Le gocce stanno ferme nel mondo (cadono, non ci inseguono):
// si ripetono ogni 8, 16 o 32 m, che dividono i 1024 m dell'origine mobile.
import package::shaders::mondo::{amb, satura, quota, leggi_vicina, luce_volta, pioggia, nevicata, tempo, caso1, notte};
import package::shaders::luce::{luce_in_aria};
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_world_to_clip};

struct Testata { velocita: vec4<f32>, altro: vec4<f32> }
@group(3) @binding(10) var<storage, read> effetti: Testata;

struct Esce {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colore: vec4<f32>,
    @location(2) @interpolate(flat) fiocco: f32,
}

@vertex
fn vertex(@location(0) q: vec3<f32>) -> Esce {
    var o: Esce;
    o.clip = vec4(0.0, 0.0, -1.0, 1.0);
    let id = u32(q.x + 0.5);
    let quale = (q.x + 0.5) / effetti.altro.w;
    let piove = pioggia() * effetti.velocita.w;
    let nevica = nevicata() * effetti.velocita.w;
    let neve = quale >= piove;
    if neve && quale >= piove + nevica { return o; }
    let c = vec3(caso1(id * 3u), caso1(id * 3u + 1u), caso1(id * 3u + 2u));
    let k = id % 3u;
    var lato = select(select(32.0, 16.0, k == 1u), 8.0, k == 0u);
    let vario = 0.8 + 0.4 * fract(c.x * 7.13 + c.y * 3.1);
    let vento = vec3(effetti.altro.y, 0.0, effetti.altro.z) * 1.6;
    var cade = vento + vec3(0.0, -8.6 * vario, 0.0);
    if neve { cade = vento + vec3(0.0, -1.15 * vario, 0.0); }
    let occhio = view.world_position;
    let t = tempo();
    var p = (fract(c + (cade * t - occhio) / lato) - 0.5) * lato + occhio;
    // il fiocco ondeggia
    if neve { p += vec3(sin(t * 1.3 + c.x * 40.0), 0.0, cos(t * 1.1 + c.z * 40.0)) * 0.22; }
    let verso = p - occhio;
    let d = length(verso);
    if d < 0.35 { return o; }
    // sotto un tetto o un albero non piove
    let v = leggi_vicina(p);
    if quota(p) < v.z - 1.0 && v.y < 0.25 { return o; }

    // scia: quanto si muove rispetto alla telecamera mentre l'otturatore è aperto
    let mossa = (cade - effetti.velocita.xyz) * select(1.0 / 45.0, 1.0 / 60.0, neve);
    let lunga = length(mossa);
    let asse = mossa / max(lunga, 1e-4);
    let dir = verso / d;
    var lato_q = cross(asse, dir);
    lato_q = lato_q / max(length(lato_q), 1e-3);
    let pixel = d * 2.0 / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
    let vero = select(0.0015, 0.0105 * vario, neve);
    let largo = max(vero, pixel * select(0.62, 0.85, neve));
    let corto = select(lunga * 0.5, max(lunga * 0.5, largo), neve);
    p += lato_q * q.y * largo + asse * q.z * (corto + select(0.0, largo, neve));
    o.clip = position_world_to_clip(p);
    o.uv = q.yz;
    o.fiocco = select(0.0, 1.0, neve);
    let bordo = satura((lato * 0.5 - max(abs(verso.x), max(abs(verso.y), abs(verso.z)))) / (lato * 0.12));
    // chi è più piccolo di un punto dello schermo sbiadisce, ma non sparisce: da lontano una nevicata si vede eccome
    let resta = satura(vero / largo);
    var alfa = select(pow(resta, 0.8), sqrt(resta), neve) * bordo * satura((d - 0.35) * 1.5);
    let luce = luce_in_aria(p, -dir, select(1.6, 0.4, neve));
    if neve {
        o.colore = vec4(luce * 1.35, alfa * satura(largo * 2.2 / max(corto, largo)));
    } else {
        // la goccia è una lente: prende la luce di tutto il cielo e la concentra
        o.colore = vec4(luce * 1.5, alfa * mix(0.85, 0.9, notte()));
    }
    return o;
}

@fragment
fn fragment(i: Esce) -> @location(0) vec4<f32> {
    var a: f32;
    if i.fiocco > 0.5 {
        a = smoothstep(1.0, 0.35, length(i.uv));
    } else {
        a = (1.0 - i.uv.x * i.uv.x) * smoothstep(1.0, 0.4, abs(i.uv.y));
    }
    return vec4(min(i.colore.rgb, vec3(300.0)), i.colore.a * a);
}
