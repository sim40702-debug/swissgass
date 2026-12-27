// Prova automatica delle gallerie (docs/grafica/gallerie.md): percorre a tappe una galleria lunga, da fuori a fuori, e
// controlla che in profondita' non si disegni niente del mondo esterno e che fuori ci sia tutto.
//   node tools/grafica/prova_gallerie.mjs <cartella_uscita> [qualita=alta] [larghezza=640] [altezza=360]
// Esce con 1 se qualcosa non va. Variabili: STRADA=<indice in strade.lista> (senza: la galleria autostradale piu' lunga),
// VERSO=-1 (la percorre al contrario), RADICE_APP=<cartella anteprima>, FOTO=0 (niente screenshot).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", larg = "640", alt = "360"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/prova_gallerie.mjs <cartella_uscita> [qualita] [larghezza] [altezza]"); process.exit(1); }
fs.mkdirSync(uscita, { recursive: true });
const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".wasm": "application/wasm" };
const server = http.createServer((q, s) => {
  const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => {
    if (e) { s.writeHead(404); s.end("no"); return; }
    s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d);
  });
}).listen(0);
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const pagina = await browser.newPage({ viewport: { width: +larg, height: +alt } });
pagina.setDefaultTimeout(600000);
const errori = [];
pagina.on("pageerror", (e) => errori.push("pageerror: " + e.message));
pagina.on("console", (m) => { if (m.type() === "error" && !/404/.test(m.text())) errori.push(m.text()); if (m.type() === "warning" && /THREE|Gallerie|INVALID/.test(m.text())) errori.push("avviso: " + m.text()); });
await pagina.addInitScript((q) => {
  localStorage.setItem("mrw-qualita", q); localStorage.setItem("mrw-ora", "14"); localStorage.setItem("mrw-meteo", "sereno");
  localStorage.setItem("mrw-meteo-realistico", "0"); localStorage.setItem("mrw-ciclo", "0"); localStorage.removeItem("mrw-effetti");
}, qualita);
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => document.getElementById("caricamento").style.display === "none" || document.getElementById("caricamento").classList.contains("errore"));
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 3);
await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });

// Nella pagina: percorso (galleria piu' 80 m di strada prima e dopo) e registro di quello che si disegna davvero
const info = await pagina.evaluate(async ([scelta, contrario]) => {
  const m = window.__mrw, lista = m.strade.lista;
  const lunga = (s) => { let l = 0; for (let i = 3; i < s.p.length; i += 3) l += Math.hypot(s.p[i] - s.p[i - 3], s.p[i + 2] - s.p[i - 1]); return l; };
  let k = scelta;
  if (k < 0) lista.forEach((s, i) => { if (s.g && s.t === "motorway" && (k < 0 || lunga(s) > lunga(lista[k]))) k = i; });
  if (k < 0) lista.forEach((s, i) => { if (s.g && (k < 0 || lunga(s) > lunga(lista[k]))) k = i; });
  const s = lista[k], p = [];
  for (let i = 0; i < s.p.length; i += 3) { const q = contrario ? s.p.length - 3 - i : i; p.push(s.p[q], s.p[q + 1], s.p[q + 2]); }
  // un punto della strada che continua fuori: si prolunga con il tratto che comincia dove finisce la galleria
  const prolunga = (x, z) => { for (const o of lista) { if (o === s || o.g || o.riemp) continue; const n = o.p.length; if (Math.hypot(o.p[0] - x, o.p[2] - z) < 1) return Array.from(o.p); if (Math.hypot(o.p[n - 3] - x, o.p[n - 1] - z) < 1) { const r = []; for (let i = n - 3; i >= 0; i -= 3) r.push(o.p[i], o.p[i + 1], o.p[i + 2]); return r; } } return null; };
  const dopo = prolunga(p[p.length - 3], p[p.length - 1]), prima = prolunga(p[0], p[2]);
  const giro = [];
  if (prima) for (let i = prima.length - 3; i >= 3; i -= 3) giro.push(prima[i], prima[i + 1], prima[i + 2]);
  const partenza = giro.length / 3, daFuori = !!prima;
  giro.push(...p);
  if (dopo) giro.push(...dopo.slice(3));
  const metri = [0];
  for (let i = 3; i < giro.length; i += 3) metri.push(metri[metri.length - 1] + Math.hypot(giro[i] - giro[i - 3], giro[i + 2] - giro[i - 1]));
  const zero = metri[partenza];
  const { posizionaMoto } = await import("./src/moto.js");
  const amb = await import("./src/ambiente.js");
  const T = window.__prova = { disegni: null };
  T.metti = (d, velocita) => {
    d += zero;
    let i = 0;
    while (i < metri.length - 2 && metri[i + 1] < d) i++;
    const t = Math.max(0, Math.min(1, (d - metri[i]) / (metri[i + 1] - metri[i] || 1))), q = i * 3;
    posizionaMoto(m.moto, giro[q] + (giro[q + 3] - giro[q]) * t, giro[q + 1] + (giro[q + 4] - giro[q + 1]) * t, giro[q + 2] + (giro[q + 5] - giro[q + 2]) * t, giro[q + 3] - giro[q], giro[q + 5] - giro[q + 2]);
    m.moto.velocita = velocita || 0;
  };
  T.condizioni = (ora, meteo) => { m.ambiente.ciclo = false; amb.impostaOra(m.ambiente, ora); amb.impostaMeteoSenzaSalvare(m.ambiente, meteo); };
  // ogni disegno vero (ombre comprese): a quale gruppo appartiene l'oggetto?
  const vero = m.disegnatore.renderBufferDirect;
  m.disegnatore.renderBufferDirect = function (cam, scena, forma, materiale, oggetto, gruppo) {
    if (T.disegni && m.scena.getObjectByName("riscaldamento-gallerie").visible) T.disegni.riscaldamento = (T.disegni.riscaldamento || 0) + 1;
    else if (T.disegni) { let o = oggetto; while (o.parent && o.parent !== m.scena) o = o.parent; const n = o.parent === m.scena ? (o.name || o.type) : "passaggi"; T.disegni[n] = (T.disegni[n] || 0) + 1; }
    return vero.call(this, cam, scena, forma, materiale, oggetto, gruppo);
  };
  const riposo = () => new Promise((f) => setTimeout(f, 25));
  T.fotogrammi = async (n) => { const f = m.fotogrammi + n; while (m.fotogrammi < f) await riposo(); };
  T.leggi = async () => {
    const f = m.fotogrammi; T.disegni = {};
    while (m.fotogrammi < f + 3) await riposo();       // almeno due fotogrammi interi
    const d = T.disegni, i = m.disegnatore.info, g = m.grafica.gallerie; T.disegni = null;
    return { gruppi: d, chiamate: i.render.calls, triangoli: i.render.triangles, programmi: i.programs.length, esterno: m.scena.getObjectByName("esterno").visible, ...g.stato, profondo: g.profondo, distanza: +g.stato.distanza.toFixed(0), velo: g.stato.uscita >= 0 ? g.aperture[g.stato.uscita].opaco : 0, strada_sotto: m.moto.nomeStrada, galleria: !!m.moto.inGalleria };
  };
  return { daFuori: daFuori, strada: k, nome: s.n, lunga: Math.round(metri[partenza + p.length / 3 - 1] - zero), aperture: m.grafica.gallerie.aperture.length };
}, [+(process.env.STRADA || -1), process.env.VERSO === "-1"]);
console.log("galleria " + info.strada + " " + info.nome + ", " + info.lunga + " m; aperture nella regione: " + info.aperture);

let fallite = 0;
const esito = (nome, ok, extra) => { if (!ok) fallite++; console.log((ok ? "  ok   " : "  NO   ") + nome + (extra ? "  " + extra : "")); };
const foto = async (nome) => { if (process.env.FOTO !== "0") await pagina.screenshot({ path: path.join(uscita, nome + ".jpg"), type: "jpeg", quality: 88, timeout: 600000 }); };
const FUORI = ["esterno", "strade", "opere"];
const tappa = async (nome, metri, voluto, attesa = 6, velocita = 0) => {
  await pagina.evaluate(async ([d, n, v]) => { window.__prova.metti(d, v); await window.__prova.fotogrammi(n); }, [metri, attesa, velocita]);
  const r = await pagina.evaluate(() => window.__prova.leggi());
  const daFuori = FUORI.reduce((t, n) => t + (r.gruppi[n] || 0), 0);
  console.log(nome.padEnd(20), (metri + " m").padStart(7), (r.chiamate + " disegni").padStart(13), (Math.round(r.triangoli / 1000) + "k tri").padStart(10), "esterno " + (r.esterno ? "acceso" : "spento"), " apertura a " + r.distanza + " m, velo " + r.velo.toFixed(2) + ", ombre " + r.ombre.toFixed(2) + (r.gruppi.riscaldamento ? ", riscaldamento " + r.gruppi.riscaldamento : "") + (r.sospeso ? ", cantiere sospeso" : r.uscita >= 0 ? ", cantiere all'uscita" : ""), " programmi " + r.programmi);
  if (voluto === "profondo") esito("niente dell'esterno disegnato", !r.esterno && daFuori === 0, JSON.stringify(r.gruppi));
  if (voluto === "fuori") esito("mondo esterno presente", r.esterno && (r.gruppi.esterno || 0) > 0 && (r.gruppi["interno-gallerie"] || 0) === 0, JSON.stringify(r.gruppi));
  await foto(nome);
  return r;
};
const L = info.lunga;
// (una galleria che comincia in un bivio sotterraneo non ha un "fuori" da quella parte)
if (info.daFuori) await tappa("01_fuori", -50, "fuori", 12);
await tappa("02_portale", 4, "", 6);
await tappa("03_appena_dentro", 45, "");
await tappa("04_dentro", 160, "");
const m1 = await tappa("05_profondita", Math.round(L * 0.5), "profondo");
esito("a meta' galleria il cantiere e' sospeso", m1.sospeso || L < 1250);
const lontana = await tappa("06_300_all_uscita", L - 300, "profondo", 8);
esito("300 m prima dell'uscita il cantiere lavora gia' all'uscita", !lontana.sospeso && lontana.uscita >= 0);
// tappe vicine (meno di 60 m l'una dall'altra): qui valgono le dissolvenze, non il teletrasporto
for (const d of [255, 230, 200, 160, 120, 80, 40]) await tappa("07_uscita_" + String(300 - d).padStart(3, "0"), L - d, d <= 200 ? "fuori" : "", 8);
await tappa("08_fuori", L + 40, "fuori");

console.log("teletrasporti e programmi");
const programmi = [];
for (let giro = 0; giro < 3; giro++) {
  await tappa("09_diretto_dentro", Math.round(L * 0.5), "profondo", 4);
  programmi.push((await tappa("10_diretto_fuori", L + 40, "fuori", 4)).programmi);
}
esito("nessun programma nuovo negli ultimi passaggi", programmi[2] === programmi[1], programmi.join(", "));

console.log("interruttore spento, in profondita'");
const interruttore = (si) => pagina.evaluate(async (v) => { const e = await import("./src/grafica/effetti.js"); e.impostaEffetto("gallerie", v); window.__mrw.grafica.imposta(window.__mrw.grafica.qualita); }, si);
await interruttore(false);
const spento = await tappa("11_interruttore_spento", Math.round(L * 0.5), "fuori");
esito("spento: cantiere e ombre come prima", !spento.sospeso && spento.ombre === 1 && spento.velo === 0);
await interruttore(true);
await tappa("12_di_nuovo_acceso", Math.round(L * 0.5), "profondo");

console.log("luce in fondo con ore e meteo diversi");
for (const [nome, ora, meteo] of [["notte", 22.5, "sereno"], ["tramonto", 18.4, "sereno"], ["pioggia", 16, "pioggia_intensa"], ["nebbia", 7.5, "nebbia"]]) {
  await pagina.evaluate(([o, w]) => window.__prova.condizioni(o, w), [ora, meteo]);
  await tappa("13_velo_" + nome, L - 260, "", 8);
  await tappa("14_aperto_" + nome, L - 105, "fuori", 8);
}
esito("nessun errore in console", errori.length === 0, [...new Set(errori)].slice(0, 5).join("; "));
console.log(fallite === 0 ? "TUTTO BENE" : fallite + " controlli falliti");
await browser.close(); server.close();
process.exit(fallite > 0 ? 1 : 0);
