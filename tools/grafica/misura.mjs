// Misure e screenshot ripetibili delle inquadrature fisse (docs/GRAFICA.md).
//   node tools/grafica/misura.mjs <cartella_uscita> <qualita> [id1,id2,...|tutte] [larghezza=960] [altezza=540]
// Per ogni inquadratura di tools/grafica/inquadrature.json: porta la moto nel punto, imposta ora e meteo,
// blocca la telecamera, aspetta che il mondo vicino sia costruito, misura e salva lo screenshot.
// Scrive <cartella>/<qualita>/<id>.jpg (FORMATO=png per PNG) e <cartella>/misure_<qualita>.json (+ .md).
//
// Variabili: RADICE_APP=<cartella anteprima> (per misurare un worktree), UI=1 (lascia l'interfaccia nello screenshot),
//            EFFETTI=1 (dopo la misura spegne un effetto alla volta dal menu e ne scrive il costo),
//            FOTOGRAMMI=24 (fotogrammi misurati), ATTESA_MAX=90 (secondi massimi di assestamento per inquadratura).
//
// ATTENZIONE: qui la scheda video e' emulata dal processore (SwiftShader). FPS e millisecondi servono SOLO per
// confrontare due versioni sulla stessa macchina. Chiamate di disegno, triangoli e memoria GPU valgono ovunque.
// La memoria GPU e' una stima: somma dei byte chiesti a WebGL per texture, buffer e renderbuffer (vedi tracciaGL).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", quali = "tutte", larg = "960", alt = "540"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/misura.mjs <cartella_uscita> <qualita> [id,...|tutte] [larghezza] [altezza]"); process.exit(1); }
const N_FOTOGRAMMI = +(process.env.FOTOGRAMMI || 24);
const ATTESA_MAX = +(process.env.ATTESA_MAX || 90) * 1000;
let inquadrature = JSON.parse(fs.readFileSync(path.join(qui, "inquadrature.json"), "utf8")).inquadrature;
if (quali !== "tutte") { const s = quali.split(","); inquadrature = inquadrature.filter((i) => s.includes(i.id)); }
fs.mkdirSync(path.join(uscita, qualita), { recursive: true });

const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".bin": "application/octet-stream", ".glb": "model/gltf-binary", ".jpg": "image/jpeg", ".png": "image/png", ".svg": "image/svg+xml", ".ktx2": "image/ktx2", ".webp": "image/webp", ".wasm": "application/wasm" };
const server = http.createServer((q, s) => {
  const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => {
    if (e) { s.writeHead(404); s.end("no"); return; }
    s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d);
  });
}).listen(0);

// Contabilita' della memoria chiesta a WebGL (gira nella pagina, prima del gioco)
function tracciaGL() {
  const BPP = { 0x83F0: 0.5, 0x83F1: 0.5, 0x8C4C: 0.5, 0x8C4D: 0.5, /* BC1 (DXT1), anche sRGB: mezzo byte per punto */ 0x8058: 4, 0x8C43: 4, 0x8051: 4, 0x8C41: 4, 0x881A: 8, 0x881B: 8, 0x8814: 16, 0x8815: 16, 0x8229: 1, 0x822B: 2, 0x822D: 2, 0x822E: 4, 0x822F: 4, 0x8230: 8,
    0x81A5: 2, 0x81A6: 4, 0x8CAC: 4, 0x88F0: 4, 0x8CAD: 8, 0x8C3A: 4, 0x8059: 4, 0x1908: 4, 0x1907: 4, 0x1909: 1, 0x190A: 2, 0x1903: 1, 0x1902: 4, 0x8D48: 1 };
  const stato = { tex: new Map(), buf: new Map(), rb: new Map() };
  window.__gl = stato;
  window.__glMemoria = function () {
    const somma = (m) => { let t = 0; for (const v of m.values()) t += v.b * (v.mip ? 1.3333 : 1); return t; };
    const mb = (b) => +(b / 1048576).toFixed(1);
    const t = somma(stato.tex), b = somma(stato.buf), r = somma(stato.rb);
    return { texture_MB: mb(t), buffer_MB: mb(b), renderbuffer_MB: mb(r), totale_MB: mb(t + b + r), n_texture: stato.tex.size, n_buffer: stato.buf.size };
  };
  const P = WebGL2RenderingContext.prototype;
  const avvolgi = (nome, prima) => { const o = P[nome]; if (!o) return; P[nome] = function () { try { prima.apply(this, arguments); } catch (e) { /* la contabilita' non deve mai rompere il gioco */ } return o.apply(this, arguments); }; };
  const dati = (gl) => gl.__t || (gl.__t = { unita: 0, legate: {}, buffer: {}, rb: null });
  avvolgi("activeTexture", function (u) { dati(this).unita = u; });
  avvolgi("bindTexture", function (bersaglio, t) { const d = dati(this); d.legate[d.unita + ":" + bersaglio] = t; });
  const attuale = (gl, bersaglio) => {
    const d = dati(gl);
    const b = (bersaglio >= 0x8515 && bersaglio <= 0x851A) ? 0x8513 : bersaglio;
    return d.legate[d.unita + ":" + b];
  };
  const segna = (gl, bersaglio, livello, byte, sostituisci) => {
    const t = attuale(gl, bersaglio); if (!t) return;
    let v = stato.tex.get(t); if (!v) { v = { b: 0, facce: {}, mip: false }; stato.tex.set(t, v); }
    if (sostituisci) { v.facce[bersaglio + ":" + livello] = byte; v.b = 0; for (const k in v.facce) v.b += v.facce[k]; } else v.b = byte;
  };
  avvolgi("texStorage2D", function (bersaglio, livelli, f, w, h) { segna(this, bersaglio, 0, w * h * (BPP[f] || 4) * (bersaglio === 0x8513 ? 6 : 1) * (livelli > 1 ? 1.3333 : 1)); });
  avvolgi("texStorage3D", function (bersaglio, livelli, f, w, h, p) { segna(this, bersaglio, 0, w * h * p * (BPP[f] || 4) * (livelli > 1 ? 1.3333 : 1)); });
  avvolgi("texImage2D", function (bersaglio, livello, f) {
    let w, h;
    if (arguments.length >= 9) { w = arguments[3]; h = arguments[4]; } else { const s = arguments[5]; w = s ? (s.videoWidth || s.naturalWidth || s.width || 0) : 0; h = s ? (s.videoHeight || s.naturalHeight || s.height || 0) : 0; }
    segna(this, bersaglio, livello, w * h * (BPP[f] || 4), true);
  });
  avvolgi("texImage3D", function (bersaglio, livello, f, w, h, p) { segna(this, bersaglio, livello, w * h * p * (BPP[f] || 4), true); });
  avvolgi("compressedTexImage2D", function (bersaglio, livello, f, w, h, bordo, d) { segna(this, bersaglio, livello, d && d.byteLength ? d.byteLength : (typeof d === "number" ? d : 0), true); });
  avvolgi("generateMipmap", function (bersaglio) { const t = attuale(this, bersaglio); const v = t && stato.tex.get(t); if (v) v.mip = true; });
  avvolgi("deleteTexture", function (t) { stato.tex.delete(t); });
  avvolgi("bindBuffer", function (bersaglio, b) { dati(this).buffer[bersaglio] = b; });
  avvolgi("bufferData", function (bersaglio, d) { const b = dati(this).buffer[bersaglio]; if (b) stato.buf.set(b, { b: typeof d === "number" ? d : (d ? d.byteLength : 0) }); });
  avvolgi("deleteBuffer", function (b) { stato.buf.delete(b); });
  avvolgi("bindRenderbuffer", function (bersaglio, r) { dati(this).rb = r; });
  avvolgi("renderbufferStorage", function (bersaglio, f, w, h) { const r = dati(this).rb; if (r) stato.rb.set(r, { b: w * h * (BPP[f] || 4) }); });
  avvolgi("renderbufferStorageMultisample", function (bersaglio, n, f, w, h) { const r = dati(this).rb; if (r) stato.rb.set(r, { b: w * h * (BPP[f] || 4) * Math.max(1, n) }); });
  avvolgi("deleteRenderbuffer", function (r) { stato.rb.delete(r); });
  // tempi dei fotogrammi: ogni chiamata di requestAnimationFrame segna l'istante
  window.__tf = [];
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = function (f) { return raf(function (t) { if (window.__tf.length < 20000) window.__tf.push(performance.now()); f(t); }); };
}

const centro = JSON.parse(fs.readFileSync(path.join(radice, "dati/terreno.json"), "utf8")).centro_lv95;
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--enable-precise-memory-info"] });
const pagina = await browser.newPage({ viewport: { width: +larg, height: +alt } });
pagina.setDefaultTimeout(600000);
const errori = [];
pagina.on("pageerror", (e) => errori.push("pageerror: " + e.message));
pagina.on("console", (m) => { if (m.type() === "error" && !/status of 404|GPU stall/.test(m.text())) errori.push("console: " + m.text()); if (m.type() === "warning" && /THREE|WebGL: INVALID|GL_INVALID/.test(m.text()) && !/GPU stall/.test(m.text())) errori.push("avviso: " + m.text()); });
await pagina.addInitScript(tracciaGL);
const prima = inquadrature[0];
await pagina.addInitScript(([q, i, c]) => {
  localStorage.setItem("mrw-qualita", q);
  localStorage.setItem("mrw-partenza", JSON.stringify({ x: i.x, z: i.z, nome: "misura", est: c[0] + i.x, nord: c[1] - i.z }));
  localStorage.setItem("mrw-ora", String(i.ora));
  localStorage.setItem("mrw-meteo", i.meteo);
  localStorage.setItem("mrw-meteo-realistico", "0");
  localStorage.setItem("mrw-ciclo", "0");
}, [qualita, prima, centro]);
const t0 = Date.now();
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => document.getElementById("caricamento").style.display === "none" || document.getElementById("caricamento").classList.contains("errore"));
const caricamento_s = +((Date.now() - t0) / 1000).toFixed(1);
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 3);
if (!process.env.UI) await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });

const fotogrammiDopo = async (n) => { const f = await pagina.evaluate(() => window.__mrw.fotogrammi); await pagina.waitForFunction((v) => window.__mrw.fotogrammi >= v, f + n); };
const risultati = [];
for (const inq of inquadrature) {
  const tInizio = Date.now();
  // 1) moto nel punto, ora e meteo fissi, telecamera libera (per far costruire il mondo attorno)
  await pagina.evaluate(async (i) => {
    const m = window.__mrw;
    const amb = await import("./src/ambiente.js");
    const cam = m.telecamera;
    if (cam.__orig) { cam.lookAt = cam.__orig.lookAt; cam.position.copy = cam.__orig.copy; cam.position.lerp = cam.__orig.lerp; cam.position.set = cam.__orig.set; }
    m.vaiA(i.x, i.z);
    m.moto.velocita = 0;
    m.ambiente.ciclo = false;
    m.ambiente.realistico = false;
    amb.impostaOra(m.ambiente, i.ora);
    if (amb.impostaMeteoSenzaSalvare) amb.impostaMeteoSenzaSalvare(m.ambiente, i.meteo); else amb.impostaMeteo(m.ambiente, i.meteo);
  }, inq);
  await fotogrammiDopo(6);
  // 2) telecamera bloccata nella posa dell'inquadratura (angolo relativo alla direzione della strada)
  const posa = await pagina.evaluate((i) => {
    const m = window.__mrw, cam = m.telecamera, c = i.cam;
    if (!cam.__orig) cam.__orig = { lookAt: cam.lookAt, copy: cam.position.copy, lerp: cam.position.lerp, set: cam.position.set };
    let px, py, pz, tx, ty, tz;
    if (c.assoluto) {
      // posa in metri rispetto alla moto, lungo gli assi del mondo (x = est, y = su, z = sud): non dipende dalla direzione della strada
      px = m.moto.x + c.dx; py = m.moto.y + c.dy; pz = m.moto.z + c.dz;
      tx = m.moto.x + c.gx; ty = m.moto.y + c.gy; tz = m.moto.z + c.gz;
    } else {
      const a = m.moto.angolo + (c.ang || 0) * Math.PI / 180;
      px = m.moto.x + Math.sin(a) * c.dist; pz = m.moto.z + Math.cos(a) * c.dist; py = m.moto.y + c.alt;
      const g = (c.guardaAvanti || 0);
      tx = m.moto.x - Math.sin(m.moto.angolo) * g; tz = m.moto.z - Math.cos(m.moto.angolo) * g; ty = m.moto.y + (c.guardaAlt === undefined ? 1.0 : c.guardaAlt);
    }
    cam.up.set(0, 1, 0);
    cam.fov = c.fov || 65; cam.near = 0.3; cam.updateProjectionMatrix();
    cam.__orig.set.call(cam.position, px, py, pz);
    cam.__orig.lookAt.call(cam, tx, ty, tz);
    cam.lookAt = function () {};
    cam.position.copy = function () { return this; };
    cam.position.lerp = function () { return this; };
    cam.position.set = function () { return this; };
    return { moto: [m.moto.x, m.moto.y, m.moto.z].map((v) => +v.toFixed(1)), telecamera: [px, py, pz].map((v) => +v.toFixed(1)), strada: m.moto.strada ? m.moto.strada.n : "" };
  }, inq);
  // 2b) costruzione forzata del mondo attorno: nel gioco alberi, erba, edifici, strade e terreno si costruiscono a poco a poco
  //     mentre si guida (poche celle ogni tanto, legate al tempo di gioco). Con la grafica software servirebbero centinaia di
  //     fotogrammi: qui si chiamano le stesse funzioni del gioco finche' non c'e' piu' niente da costruire, cosi' ogni misura
  //     vede lo STESSO mondo completo (confronti prima/dopo validi).
  const forzata = await pagina.evaluate(async () => {
    const m = window.__mrw, cam = m.telecamera, mancanti = [];
    const prova = async (file, nome, args) => {
      try { const mod = await import(file); if (typeof mod[nome] !== "function") { mancanti.push(nome); return null; } return function () { mod[nome].apply(null, args()); }; } catch (e) { mancanti.push(nome + ": " + e.message); return null; }
    };
    const passi = [
      await prova("./src/alberi.js", "aggiornaAlberi", () => [m.alberi, m.moto.x, m.moto.z, 1]),
      await prova("./src/erba.js", "aggiornaErba", () => [m.erba, m.moto.x, m.moto.z, 1]),
      await prova("./src/edifici.js", "aggiornaEdifici", () => [m.edifici, cam.position.x, cam.position.z, 1, m.ambiente]),
      await prova("./src/strade.js", "aggiornaStrade", () => [m.strade, cam.position.x, cam.position.z, 1]),
      await prova("./src/lontano.js", "aggiornaLontano", () => [m.lontano, m.edifici, cam.position.x, cam.position.z, 1]),
      await prova("./src/locarno_disegno.js", "aggiornaLocarno", () => [m.strade.locarno, cam.position.x, cam.position.z, 1]),
      await prova("./src/terreno.js", "aggiornaTerreno", () => [m.terrenoMesh, m.moto.x, m.moto.z, 1, true])
    ].filter(Boolean);
    // massi, ghiaioni e tronchi (grafica/istanze_natura.js) si costruiscono dentro grafica.istanze: stessa regola
    const natura = m.grafica && m.grafica.istanze && m.grafica.istanze.natura;
    if (natura && typeof natura.aggiorna === "function") passi.push(function () { natura.aggiorna(cam.position.x, cam.position.z, 1); });
    const conta = () => {
      let n = 0; m.scena.traverse(() => { n++; });
      // le istanze non cambiano il numero di oggetti in scena: si contano a parte
      let ist = "";
      try { const campi = m.grafica.istanze.campi && m.grafica.istanze.campi(); if (campi) ist = JSON.stringify(campi).length + ":" + JSON.stringify(campi).slice(0, 4000); } catch (e) { ist = ""; }
      return n + ":" + m.disegnatore.info.memory.geometries + ":" + ist;
    };
    let ultimo = "", uguali = 0, giri = 0;
    const t0 = performance.now();
    while (giri < 1500 && uguali < 3 && performance.now() - t0 < 120000) {
      for (let k = 0; k < 12; k++) { for (const p of passi) { try { p(); } catch (e) { if (!mancanti.includes(e.message)) mancanti.push(e.message); } } giri++; }
      const c = conta();
      if (c === ultimo) uguali++; else uguali = 0;
      ultimo = c;
      await new Promise((r) => setTimeout(r, 0));
    }
    return { giri: giri, ms: Math.round(performance.now() - t0), oggetti: ultimo.slice(0, 60), mancanti: mancanti };
  });
  if (forzata.mancanti.length) console.log("  costruzione forzata, avvisi: " + JSON.stringify(forzata.mancanti));
  // 3) assestamento: foto aeree caricate, meteo arrivato; finche' triangoli e chiamate non cambiano piu'
  let ultimo = "", stabile = 0;
  const minimo = (inq.attesa || 0) * 1000;
  while (Date.now() - tInizio < ATTESA_MAX + minimo) {
    await fotogrammiDopo(3);
    const s = await pagina.evaluate(() => { const i = window.__mrw.disegnatore.info; const t = window.__mrw.terrenoMesh; return { k: i.render.triangles + ":" + i.memory.geometries + ":" + i.memory.textures, foto: !t || t.fotoCaricate === undefined || t.fotoCaricate >= 1 }; });
    if (s.k === ultimo && s.foto) stabile++; else stabile = 0;
    ultimo = s.k;
    if (stabile >= 3 && Date.now() - tInizio > minimo) break;
  }
  // 4) misura: N fotogrammi veri del gioco (tutta la catena)
  const misura = await pagina.evaluate(async (n) => {
    const m = window.__mrw;
    const f0 = m.fotogrammi, i0 = window.__tf.length;
    if (m.tempi) { m.tempi.js.length = 0; m.tempi.render.length = 0; }
    await new Promise((fine) => { const v = () => { if (m.fotogrammi >= f0 + n) fine(); else setTimeout(v, 30); }; v(); });
    const t = window.__tf.slice(i0), d = [];
    for (let i = 1; i < t.length; i++) d.push(t[i] - t[i - 1]);
    d.sort((a, b) => a - b);
    const media = d.reduce((a, c) => a + c, 0) / Math.max(1, d.length);
    const med = (v) => v.length ? v.reduce((a, c) => a + c, 0) / v.length : 0;
    const i = m.disegnatore.info;
    return {
      fps: +(1000 / media).toFixed(2), ms_fotogramma: +media.toFixed(1), ms_mediana: +(d[Math.floor(d.length / 2)] || 0).toFixed(1), ms_p95: +(d[Math.floor(d.length * 0.95)] || 0).toFixed(1),
      ms_cpu_js: +med(m.tempi ? m.tempi.js : []).toFixed(2), ms_cpu_invio_disegni: +med(m.tempi ? m.tempi.render : []).toFixed(2),
      chiamate: i.render.calls, triangoli: i.render.triangles, geometrie: i.memory.geometries, texture: i.memory.textures, programmi: i.programs ? i.programs.length : 0,
      gpu: window.__glMemoria(), heap_js_MB: performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1048576) : 0,
      pixel: [m.disegnatore.domElement.width, m.disegnatore.domElement.height]
    };
  }, N_FOTOGRAMMI);
  if (process.env.FORMATO === "png") await pagina.screenshot({ path: path.join(uscita, qualita, inq.id + ".png"), timeout: 600000 });
  else await pagina.screenshot({ path: path.join(uscita, qualita, inq.id + ".jpg"), type: "jpeg", quality: 90, timeout: 600000 });
  const r = { id: inq.id, nome: inq.nome, ora: inq.ora, meteo: inq.meteo, ...misura, posa, costruzione_forzata: forzata, assestamento_s: +((Date.now() - tInizio) / 1000).toFixed(0) };
  // 5) EFFETTI=1: costo di ogni effetto, spegnendolo dal menu (acceso, spento, acceso: la media dei due "acceso" contro "spento")
  if (process.env.EFFETTI) {
    // tempo medio per fotogramma contato sul contatore del gioco (non su requestAnimationFrame: lo usano anche le attese di Playwright)
    const mediana = (n) => pagina.evaluate(async (n) => {
      const m = window.__mrw;
      const aspetta = (f) => new Promise((fine) => { const v = () => { if (m.fotogrammi >= f) fine(); else setTimeout(v, 4); }; v(); });
      await aspetta(m.fotogrammi + 1);
      const f0 = m.fotogrammi, t0 = performance.now();
      await aspetta(f0 + n);
      return (performance.now() - t0) / (m.fotogrammi - f0);
    }, n);
    const caselle = await pagina.evaluate(() => [...document.querySelectorAll("#sceltaEffetti input")].map((c, i) => ({ i: i, nome: c.parentElement.textContent.trim(), attivo: c.checked })));
    const premi = async (i) => { await pagina.evaluate((k) => document.querySelectorAll("#sceltaEffetti input")[k].click(), i); await fotogrammiDopo(6); };
    r.costo_effetti = [];
    for (const c of caselle) {
      if (!c.attivo) continue;
      const a1 = await mediana(N_FOTOGRAMMI);
      await premi(c.i);
      const spento = await mediana(N_FOTOGRAMMI);
      await premi(c.i);
      const a2 = await mediana(N_FOTOGRAMMI);
      const acceso = (a1 + a2) / 2;
      r.costo_effetti.push({ effetto: c.nome, acceso_ms: +acceso.toFixed(1), spento_ms: +spento.toFixed(1), costo_percento: +((acceso / Math.max(1, spento) - 1) * 100).toFixed(1) });
      console.log("    " + c.nome.padEnd(58), (acceso.toFixed(0) + " ms acceso").padStart(16), (spento.toFixed(0) + " ms spento").padStart(16), ((acceso / Math.max(1, spento) - 1) * 100).toFixed(1).padStart(7) + " %");
    }
  }
  risultati.push(r);
  console.log(inq.id.padEnd(22), (r.fps + " FPS").padStart(10), (r.ms_fotogramma + " ms").padStart(10), (r.chiamate + " disegni").padStart(13), (Math.round(r.triangoli / 1000) + "k tri").padStart(10), (r.gpu.totale_MB + " MB GPU").padStart(14), " cpu js " + r.ms_cpu_js + " ms");
}
const ambiente = await pagina.evaluate(() => {
  const gl = window.__mrw.disegnatore.getContext(); const e = gl.getExtension("WEBGL_debug_renderer_info");
  return { scheda_video: e ? gl.getParameter(e.UNMASKED_RENDERER_WEBGL) : "?", browser: navigator.userAgent, core: navigator.hardwareConcurrency };
});
const rapporto = { data: new Date().toISOString(), qualita, finestra: larg + "x" + alt, caricamento_s, fotogrammi_misurati: N_FOTOGRAMMI, ambiente, nota: "Grafica software (SwiftShader): FPS e ms valgono solo come confronto sulla stessa macchina.", errori: [...new Set(errori)].slice(0, 30), inquadrature: risultati };
fs.writeFileSync(path.join(uscita, "misure_" + qualita + ".json"), JSON.stringify(rapporto, null, 1));
const righe = ["| Inquadratura | FPS | ms | ms p95 | CPU JS ms | Disegni | Triangoli | GPU MB (tex/buf/rb) |", "|---|---|---|---|---|---|---|---|"];
for (const r of risultati) righe.push(`| ${r.id} | ${r.fps} | ${r.ms_fotogramma} | ${r.ms_p95} | ${r.ms_cpu_js} | ${r.chiamate} | ${Math.round(r.triangoli / 1000)}k | ${r.gpu.totale_MB} (${r.gpu.texture_MB}/${r.gpu.buffer_MB}/${r.gpu.renderbuffer_MB}) |`);
fs.writeFileSync(path.join(uscita, "misure_" + qualita + ".md"), `Qualita' ${qualita}, ${larg}x${alt}, ${ambiente.scheda_video}\n\n` + righe.join("\n") + "\n\nErrori: " + (rapporto.errori.length ? rapporto.errori.join("; ") : "nessuno") + "\n");
console.log("caricamento " + caricamento_s + " s; errori: " + (rapporto.errori.length ? JSON.stringify(rapporto.errori) : "nessuno"));
await browser.close(); server.close();
