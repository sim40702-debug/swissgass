// Prova delle sorgenti luminose e del bagliore (docs/grafica/bagliore.md). Una sola pagina, tante pose.
//   node tools/grafica/prova_bagliore.mjs <cartella> <qualita> <posa,posa,...> [larghezza=800] [altezza=450]
// Le pose sono gli id di inquadrature.json, anche con ora e meteo cambiati: "piazza_giorno@22.5", "panorama@22.5:nebbia".
// Per ogni posa: screenshot, valori HDR dell'immagine (mediana, 99%, massimo; cielo e resto), quanto bagliore si somma,
// numero di programmi. Variabili: RADICE_APP; SENZA=1 (anche lo screenshot senza bagliore); SFARFALLIO=1 (12 passi di
// telecamera da 2 cm: differenza tra fotogrammi vicini); TEMPI=1 (bagliore e luci vere acceso/spento alternati);
// INQUADRATURE=file.json (altro elenco di pose); GIORNO_NOTTE=1 (programmi compilati passando da giorno a notte); JS="..." (codice da eseguire nella pagina prima delle pose).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", quali = "stazione_notte", larg = "800", alt = "450"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/prova_bagliore.mjs <cartella> <qualita> <pose>"); process.exit(1); }
fs.mkdirSync(uscita, { recursive: true });
const tutte = JSON.parse(fs.readFileSync(process.env.INQUADRATURE || path.join(qui, "inquadrature.json"), "utf8")).inquadrature;
const pose = quali.split(",").map(function (v) {
  const [id, resto] = v.split("@"), base = tutte.find((i) => i.id === id);
  if (!base) throw new Error("posa sconosciuta: " + id);
  const [ora, meteo] = (resto || "").split(":");
  return Object.assign({}, base, { nomeFile: v.replace(/[@:.]/g, "_"), ora: ora ? +ora : base.ora, meteo: meteo || base.meteo });
});
const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".glb": "model/gltf-binary", ".jpg": "image/jpeg", ".png": "image/png", ".svg": "image/svg+xml" };
const server = http.createServer((q, s) => {
  const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => {
    if (e) { s.writeHead(404); s.end("no"); return; }
    s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d);
  });
}).listen(0);
const centro = JSON.parse(fs.readFileSync(path.join(radice, "dati/terreno.json"), "utf8")).centro_lv95;
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const pagina = await browser.newPage({ viewport: { width: +larg, height: +alt } });
pagina.setDefaultTimeout(580000);
const errori = [];
pagina.on("pageerror", (e) => errori.push("pageerror: " + e.message));
pagina.on("console", (m) => { if (["error", "warning"].includes(m.type()) && !/status of 404|GPU stall/.test(m.text())) errori.push(m.type() + ": " + m.text().slice(0, 1500)); });
await pagina.addInitScript(([q, i, c]) => {
  for (const [k, v] of Object.entries({ "mrw-qualita": q, "mrw-partenza": JSON.stringify({ x: i.x, z: i.z, nome: "prova", est: c[0] + i.x, nord: c[1] - i.z }), "mrw-ora": String(i.ora), "mrw-meteo": i.meteo, "mrw-meteo-realistico": "0", "mrw-ciclo": "0" })) localStorage.setItem(k, v);
}, [qualita, pose[0], centro]);
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => { const c = document.getElementById("caricamento"); return c.style.display === "none" || c.classList.contains("errore"); });
if (errori.length) console.log("errori al caricamento:\n" + [...new Set(errori)].join("\n"));
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 2);
await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });
if (process.env.JS) console.log("JS:", JSON.stringify(await pagina.evaluate(process.env.JS)));
const fotogrammi = async (n) => { const f = await pagina.evaluate(() => window.__mrw.fotogrammi); await pagina.waitForFunction((v) => window.__mrw.fotogrammi >= v, f + n); };
const foto = async (nome) => { await pagina.screenshot({ path: path.join(uscita, nome + ".png"), timeout: 580000 }); };

for (const inq of pose) {
  await pagina.evaluate(async (i) => {
    const m = window.__mrw, amb = await import("./src/ambiente.js"), cam = m.telecamera;
    if (cam.__orig) { cam.lookAt = cam.__orig.lookAt; Object.assign(cam.position, { copy: cam.__orig.copy, lerp: cam.__orig.lerp, set: cam.__orig.set }); }
    m.vaiA(i.x, i.z);
    m.moto.velocita = 0;
    m.ambiente.ciclo = false;
    amb.impostaOra(m.ambiente, i.ora);
    amb.impostaMeteo(m.ambiente, i.meteo);
    if (m.ambiente.mix) m.ambiente.mix.pronto = false;
  }, inq);
  await fotogrammi(3);
  await pagina.evaluate(async (i) => {
    const m = window.__mrw, cam = m.telecamera, c = i.cam;
    if (!cam.__orig) cam.__orig = { lookAt: cam.lookAt, copy: cam.position.copy, lerp: cam.position.lerp, set: cam.position.set };
    let p, t;
    if (c.assoluto) { p = [m.moto.x + c.dx, m.moto.y + c.dy, m.moto.z + c.dz]; t = [m.moto.x + c.gx, m.moto.y + c.gy, m.moto.z + c.gz]; }
    else {
      const a = m.moto.angolo + (c.ang || 0) * Math.PI / 180, g = c.guardaAvanti || 0;
      p = [m.moto.x + Math.sin(a) * c.dist, m.moto.y + c.alt, m.moto.z + Math.cos(a) * c.dist];
      t = [m.moto.x - Math.sin(m.moto.angolo) * g, m.moto.y + (c.guardaAlt === undefined ? 1 : c.guardaAlt), m.moto.z - Math.cos(m.moto.angolo) * g];
    }
    cam.up.set(0, 1, 0); cam.fov = c.fov || 65; cam.near = 0.3; cam.updateProjectionMatrix();
    cam.__orig.set.call(cam.position, ...p); cam.__orig.lookAt.call(cam, ...t);
    cam.lookAt = function () {};
    const fermo = function () { return this; };
    Object.assign(cam.position, { copy: fermo, lerp: fermo, set: fermo });
    // mondo vicino completo, come in misura.mjs
    const mod = async (f) => await import("./src/" + f + ".js");
    const passi = [[(await mod("edifici")).aggiornaEdifici, m.edifici, "c", m.ambiente], [(await mod("strade")).aggiornaStrade, m.strade, "c"], [(await mod("alberi")).aggiornaAlberi, m.alberi, "m"], [(await mod("terreno")).aggiornaTerreno, m.terrenoMesh, "m", true], [(await mod("locarno_disegno")).aggiornaLocarno, m.strade.locarno, "c"]];
    const t0 = performance.now();
    for (let k = 0; k < 250 && performance.now() - t0 < 40000; k++) for (const [f, o, q, extra] of passi) f(o, q === "c" ? cam.position.x : m.moto.x, q === "c" ? cam.position.z : m.moto.z, 1, extra);
  }, inq);
  await fotogrammi(4);
  await foto(inq.nomeFile);
  const dati = await pagina.evaluate(() => {
    const m = window.__mrw, d = m.disegnatore, post = m.post, b = m.grafica.bagliore, r = { programmi: d.info.programs.length, disegni: d.info.render.calls, triangoli: d.info.render.triangles };
    if (!post.attivo) return r;
    const mezza = function (h) { const e = (h >> 10) & 31, f = h & 1023; return (h & 32768 ? -1 : 1) * (e === 0 ? f / 16777216 : e === 31 ? 65504 : Math.pow(2, e - 15) * (1 + f / 1024)); };
    const statistiche = function (rt) {
      const w = rt.width, h = rt.height, t = new Uint16Array(w * h * 4); d.readRenderTargetPixels(rt, 0, 0, w, h, t);
      const v = []; for (let i = 0; i < w * h; i++) v.push(0.5 * (mezza(t[i * 4]) * 0.2126 + mezza(t[i * 4 + 1]) * 0.7152 + mezza(t[i * 4 + 2]) * 0.0722 + Math.max(mezza(t[i * 4]), mezza(t[i * 4 + 1]), mezza(t[i * 4 + 2]))));
      const meta = function (a) { a = a.slice().sort((x, y) => x - y); const q = (k) => +a[Math.min(a.length - 1, Math.floor(a.length * k))].toFixed(4); return { med: q(0.5), p90: q(0.9), p99: q(0.99), p999: q(0.999), max: q(1) }; };
      return { alto: meta(v.slice(w * Math.floor(h * 0.75))), basso: meta(v.slice(0, w * Math.floor(h * 0.75))) };
    };
    r.esposizione = +d.toneMappingExposure.toFixed(2);
    r.scena = statistiche(post.bersagli.hdr);
    return r;
  });
  console.log(inq.nomeFile, JSON.stringify(dati));
  if (process.env.SENZA) {
    await pagina.evaluate(() => { window.__mrw.grafica.bagliore.attivo = false; });
    await fotogrammi(2); await foto(inq.nomeFile + "_senza");
    await pagina.evaluate(() => { window.__mrw.grafica.bagliore.attivo = true; });
    await fotogrammi(1);
  }
  if (process.env.SFARFALLIO) {
    const s = await pagina.evaluate(async (n) => {
      const m = window.__mrw, cam = m.telecamera, c = document.createElement("canvas"), gl = m.disegnatore.domElement;
      c.width = gl.width; c.height = gl.height;
      const g = c.getContext("2d", { willReadFrequently: true }), scatti = [], o = cam.position.x;
      const disegna = m.post.disegna;
      let fine; const attesa = new Promise((r) => { fine = r; });
      m.post.disegna = function () { disegna.apply(this, arguments); g.drawImage(gl, 0, 0); scatti.push(g.getImageData(0, 0, c.width, c.height).data); cam.position.x = o + 0.02 * scatti.length; if (scatti.length >= n) { m.post.disegna = disegna; cam.position.x = o; fine(); } };
      await attesa;
      // sfarfallio = quanto un punto si scosta dalla media del prima e del dopo (il movimento regolare non conta)
      // (l'asfalto illuminato ha la sua trama che scorre: per le sorgenti conta "alto", il 45% superiore dell'immagine)
      let somma = 0, peggio = 0, sopra = 0, quanti = 0, sommaA = 0, sopraA = 0, quantiA = 0; const finoA = Math.floor(c.height * 0.45) * c.width * 4;
      for (let k = 1; k + 1 < scatti.length; k++) for (let i = 0; i < scatti[0].length; i += 4) {
        const v = Math.abs(scatti[k][i + 1] - (scatti[k - 1][i + 1] + scatti[k + 1][i + 1]) / 2);
        somma += v; quanti++; if (v > peggio) peggio = v; if (v > 12) sopra++;
        if (i < finoA) { sommaA += v; quantiA++; if (v > 12) sopraA++; }
      }
      return { media: +(somma / quanti).toFixed(3), peggiore: peggio, punti_oltre_12_su_mille: +(sopra / quanti * 1000).toFixed(2), alto: +(sommaA / quantiA).toFixed(3), alto_oltre_12_su_mille: +(sopraA / quantiA * 1000).toFixed(2) };
    }, 12);
    console.log("  sfarfallio", JSON.stringify(s));
  }
  if (process.env.TEMPI) {
    const giri = +process.env.TEMPI > 1 ? +process.env.TEMPI : 6;
    const t = await pagina.evaluate(async (giri) => {
      const m = window.__mrw, b = m.grafica.bagliore, gl = m.disegnatore.getContext(), pronto = new Uint8Array(4);
      const un = function () { return new Promise((r) => { const d = m.post.disegna; m.post.disegna = function () { gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pronto); const t0 = performance.now(); d.apply(this, arguments); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pronto); m.post.disegna = d; r(performance.now() - t0); }; }); };
      const v = { con: [], senza: [] };
      for (let k = 0; k < giri; k++) for (const a of k % 2 ? ["con", "senza"] : ["senza", "con"]) { b.attivo = a === "con"; v[a].push(await un()); }
      b.attivo = true;
      const med = (l) => +l.sort((x, y) => x - y)[l.length >> 1].toFixed(1);
      return { con_ms: med(v.con), senza_ms: med(v.senza) };
    }, giri);
    console.log("  tempi", JSON.stringify(t));
  }
}
if (process.env.GIORNO_NOTTE) {
  const esiti = [];
  for (const ora of [14, 18.6, 19.5, 22.5, 6.2, 12]) {
    await pagina.evaluate(async (o) => { (await import("./src/ambiente.js")).impostaOra(window.__mrw.ambiente, o); }, ora);
    await fotogrammi(3);
    esiti.push(ora + "h: " + await pagina.evaluate(() => window.__mrw.disegnatore.info.programs.length));
  }
  console.log("programmi: " + esiti.join(", "));
}
console.log("errori: " + (errori.length ? [...new Set(errori)].slice(0, 12).join("\n") : "nessuno"));
await browser.close(); server.close();
process.exit(errori.length ? 1 : 0);
