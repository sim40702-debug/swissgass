// Prova automatica della luce volumetrica (docs/grafica/volumetrica.md). Esce con 1 se qualcosa non va.
//   node tools/grafica/prova_volumetrica.mjs <cartella_uscita> [qualita=alta] [larghezza=640] [altezza=360]
// Controlla:
//   1. programmi: lo stesso numero dopo un giorno intero con tutti i tipi di tempo, e spegnendo e riaccendendo l'effetto;
//   2. fasce: nella nebbia il colore del cielo cambia riga per riga senza gradini;
//   3. scie: dopo una rotazione e uno spostamento la foschia e' quella che si vedrebbe stando fermi li'; da fermi non trema;
//   4. muri: dietro un muro tra il sole e la telecamera la foschia e' in ombra e il riverbero si spegne; tolto il muro torna;
//   5. galleria profonda: nessun raggio, nessun passaggio;
//   6. interruttore spento: la nebbia di scena torna quella di sempre;
//   7. console pulita.
// Variabili: RADICE_APP=<cartella anteprima>, FOTO=0 (niente screenshot).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", larg = "640", alt = "360"] = process.argv.slice(2);
if (!uscita || qualita === "bassa") { console.error("uso: node tools/grafica/prova_volumetrica.mjs <cartella_uscita> [media|alta|ultra] [larghezza] [altezza]"); process.exit(1); }
fs.mkdirSync(uscita, { recursive: true });
const inquadrature = JSON.parse(fs.readFileSync(path.join(qui, "inquadrature.json"), "utf8")).inquadrature;
const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".wasm": "application/wasm" };
const server = http.createServer((q, s) => {
  const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => { if (e) { s.writeHead(404); s.end("no"); return; } s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d); });
}).listen(0);
const centro = JSON.parse(fs.readFileSync(path.join(radice, "dati/terreno.json"), "utf8")).centro_lv95;
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const pagina = await browser.newPage({ viewport: { width: +larg, height: +alt } });
pagina.setDefaultTimeout(900000);
pagina.on("crash", () => { console.error("la pagina e' caduta (memoria): rilanciare"); process.exit(2); });
const errori = [];
pagina.on("pageerror", (e) => errori.push("pageerror: " + e.message));
pagina.on("console", (m) => { if ((m.type() === "error" || (m.type() === "warning" && /THREE|WebGL|GL_|INVALID|feedback/i.test(m.text()))) && !/404|GPU stall/.test(m.text())) errori.push(m.text().slice(0, 400)); });
const inizio = inquadrature.find((i) => i.id === "nebbia_valle");
await pagina.addInitScript(([q, i, c]) => {
  localStorage.setItem("mrw-qualita", q); localStorage.setItem("mrw-ora", String(i.ora)); localStorage.setItem("mrw-meteo", i.meteo);
  localStorage.setItem("mrw-meteo-realistico", "0"); localStorage.setItem("mrw-ciclo", "0"); localStorage.removeItem("mrw-effetti");
  localStorage.setItem("mrw-partenza", JSON.stringify({ x: i.x, z: i.z, nome: "prova", est: c[0] + i.x, nord: c[1] - i.z }));
}, [qualita, inizio, centro]);
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => document.getElementById("caricamento").style.display === "none" || document.getElementById("caricamento").classList.contains("errore"));
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 3);
await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });
const guasti = [];
const controlla = (ok, testo) => { console.log((ok ? "  ok    " : "  GUASTO ") + testo); if (!ok) guasti.push(testo); };
const foto = async (n) => { if (process.env.FOTO !== "0") await pagina.screenshot({ path: path.join(uscita, n + ".png"), timeout: 900000 }); };

await pagina.evaluate(async () => {
  const THREE = await import("three"), amb = await import("./src/ambiente.js"), m = window.__mrw, cam = m.telecamera, d = m.disegnatore;
  const T = window.__prova = { fermo: false };
  const vero = { lookAt: cam.lookAt, set: cam.position.set, copy: cam.position.copy, lerp: cam.position.lerp };
  T.mossa = (p, g) => { vero.set.call(cam.position, p[0], p[1], p[2]); vero.lookAt.call(cam, g[0], g[1], g[2]); cam.updateMatrixWorld(); };
  T.blocca = () => { cam.up.set(0, 1, 0); cam.fov = 65; cam.near = 0.3; cam.updateProjectionMatrix(); cam.lookAt = () => {}; cam.position.copy = cam.position.lerp = cam.position.set = function () { return this; }; };
  T.libera = () => { cam.lookAt = vero.lookAt; Object.assign(cam.position, { copy: vero.copy, lerp: vero.lerp, set: vero.set }); };
  T.fotogrammi = async (n) => { const f = m.fotogrammi + n; while (m.fotogrammi < f) await new Promise((r) => setTimeout(r, 10)); };
  T.condizioni = (ora, meteo) => { m.ambiente.ciclo = false; amb.impostaOra(m.ambiente, ora); amb.impostaMeteoSenzaSalvare(m.ambiente, meteo); amb.aggiornaAmbiente(m.ambiente, 0, cam.position); };
  T.vai = async (i) => {
    T.libera(); m.vaiA(i.x, i.z); m.moto.velocita = 0; T.condizioni(i.ora, i.meteo); await T.fotogrammi(3);
    const c = i.cam, o = m.moto; let p, g;
    if (c.assoluto) { p = [o.x + c.dx, o.y + c.dy, o.z + c.dz]; g = [o.x + c.gx, o.y + c.gy, o.z + c.gz]; }
    else { const a = o.angolo + (c.ang || 0) * Math.PI / 180, k = c.guardaAvanti || 0; p = [o.x + Math.sin(a) * c.dist, o.y + c.alt, o.z + Math.cos(a) * c.dist]; g = [o.x - Math.sin(o.angolo) * k, o.y + (c.guardaAlt === undefined ? 1 : c.guardaAlt), o.z - Math.cos(o.angolo) * k]; }
    T.blocca(); T.mossa(p, g); T.posa = [p, g]; await T.fotogrammi(3);
  };
  // un fotogramma disegnato qui dentro, senza il gioco: il mondo resta fermo e cambia solo la telecamera
  T.disegna = (n = 1) => { for (let i = 0; i < n; i++) { d.info.reset(); m.post.disegna(m.scena, cam, m.ambiente.uniformi.notte.value, 1, { direzioneSole: m.ambiente.direzioneSole, grigio: m.ambiente.mix.grigio, dt: 0.016 }); } };
  T.leggi = (rt) => { const a = new Uint16Array(rt.width * rt.height * 4), f = new Float32Array(a.length); d.readRenderTargetPixels(rt, 0, 0, rt.width, rt.height, a); for (let i = 0; i < a.length; i++) f[i] = THREE.DataUtils.fromHalfFloat(a[i]); return f; };
  T.nebbia = () => T.leggi(m.grafica.volumetrica.bersagli().nebbia);
  // differenza della quota di luce punto per punto (0-1)
  T.scarto = (a, b) => { let s = 0, molti = 0, n = 0; for (let i = 0; i < a.length; i += 4) { const v = Math.abs(a[i] - b[i]); s += v; n++; if (v > 0.15) molti++; } return { media: +(s / n).toFixed(5), oltre_15_su_cento: +(molti / n * 100).toFixed(2) }; };
  T.THREE = THREE; T.amb = amb;
  T.programmi = () => d.info.programs.length;
});
const vai = (id) => pagina.evaluate((i) => window.__prova.vai(i), inquadrature.find((i) => i.id === id));

// --- 2. fasce
await vai("nebbia_valle");
await foto("nebbia_valle");
const fasce = await pagina.evaluate(() => {
  const T = window.__prova, m = window.__mrw, gl = m.disegnatore.getContext(), w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
  m.ambiente.nuvole.visible = false;      // le nuvole hanno i loro bordi: qui conta solo la foschia
  T.disegna(6);
  const a = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a);
  m.ambiente.nuvole.visible = true;
  // strisce verticali nella parte alta, media su 96 colonne: toglie il rumore anti-fasce (che vale fino a 0.3 con 24)
  const misura = function (v) {
    let peggio = 0;
    for (let c = 0; c + 96 <= w; c += 96) {
      const r = [];
      for (let y = Math.floor(h * 0.72); y < h; y++) { let s = 0; for (let x = c; x < c + 96; x++) { const i = (y * w + x) * 4; s += v(a[i]) + v(a[i + 1]) + v(a[i + 2]); } r.push(s / 288); }
      // un gradino = differenza tra due righe vicine molto diversa dalla pendenza li' attorno
      for (let k = 4; k + 5 < r.length; k++) peggio = Math.max(peggio, Math.abs(r[k + 1] - r[k] - (r[k + 5] - r[k - 4]) / 9));
    }
    return +peggio.toFixed(2);
  };
  // controprova: la stessa immagine con un quarto dei livelli deve risultare a fasce
  return { gradino_peggiore: misura((x) => x), controprova: misura((x) => Math.round(x / 4) * 4) };
});
controlla(fasce.gradino_peggiore < 0.3 && fasce.controprova > fasce.gradino_peggiore * 2, "fasce: gradino peggiore " + fasce.gradino_peggiore + " su 255 (limite 0.3; la stessa immagine a fasce darebbe " + fasce.controprova + ")");

// --- 3. scie
await vai("raggi_bosco_mattino");
await foto("raggi_bosco_mattino");
const scie = await pagina.evaluate(() => {
  const T = window.__prova, [p, g] = T.posa, r = {};
  const metti = function (k, tipo) {
    const a = tipo === "gira" ? k * 0.03 : 0, s = tipo === "avanza" ? k * 0.45 : 0, dx = g[0] - p[0], dz = g[2] - p[2];     // 0,45 m a fotogramma = 100 km/h a 60 FPS
    T.mossa([p[0] + s, p[1], p[2]], [p[0] + s + dx * Math.cos(a) - dz * Math.sin(a), g[1], p[2] + dx * Math.sin(a) + dz * Math.cos(a)]);
  };
  metti(0); T.disegna(24);
  const x = T.nebbia(); T.disegna(); r.fermo = T.scarto(x, T.nebbia());
  for (const tipo of ["gira", "avanza"]) {
    metti(0, tipo); T.disegna(10);
    for (let k = 1; k <= 8; k++) { metti(k, tipo); T.disegna(); }
    const mosso = T.nebbia(); T.disegna(24);
    r[tipo] = T.scarto(mosso, T.nebbia());
  }
  metti(0);
  return r;
});
controlla(scie.fermo.media < 0.002, "telecamera ferma: la foschia non trema (" + JSON.stringify(scie.fermo) + ", limite media 0.002)");
for (const t of ["gira", "avanza"]) controlla(scie[t].media < 0.012 && scie[t].oltre_15_su_cento < 1, "scie, la telecamera " + t + ": " + JSON.stringify(scie[t]) + " (limiti 0.012 e 1%)");

// --- 4. muri
const muro = await pagina.evaluate(() => {
  const T = window.__prova, THREE = T.THREE, m = window.__mrw, v = m.grafica.volumetrica, cam = m.telecamera, sole = m.ambiente.direzioneSole;
  const o = m.moto, p = new THREE.Vector3(o.x, o.y + 1.6, o.z);
  T.mossa(p.toArray(), p.clone().addScaledVector(sole, 30).toArray());
  const misura = function () {
    T.disegna(24);
    const rt = v.bersagli().nebbia, n = T.nebbia(), w = rt.width, h = rt.height; let s = 0, q = 0;
    for (let y = Math.floor(h * 0.4); y < h * 0.6; y++) for (let x = Math.floor(w * 0.4); x < w * 0.6; x++) { s += n[(y * w + x) * 4]; q++; }
    return { luce: +(s / q).toFixed(3), sole: +T.leggi(v.bersagli().sole)[0].toFixed(3) };
  };
  const r = { senza: misura() };
  const lastra = new THREE.Mesh(new THREE.BoxGeometry(60, 60, 0.4), new THREE.MeshStandardMaterial());
  lastra.position.copy(p).addScaledVector(sole, 14); lastra.lookAt(p); lastra.castShadow = true;
  m.scena.add(lastra);
  r.con = misura();
  m.scena.remove(lastra); lastra.geometry.dispose(); lastra.material.dispose();
  r.dopo = misura();
  return r;
});
controlla(muro.con.luce < 0.12 && muro.con.sole < 0.05, "muro davanti al sole: foschia in ombra e niente riverbero " + JSON.stringify(muro.con));
controlla(muro.dopo.luce > muro.con.luce + 0.1 || muro.senza.luce < 0.2, "senza muro la luce torna " + JSON.stringify([muro.senza, muro.dopo]));

// --- 1. programmi: un giro per scaldare (materiali accesi solo di notte, pioggia, neve), poi non deve nascere piu' niente
const programmi = await pagina.evaluate(async () => {
  const T = window.__prova, m = window.__mrw, [p, g] = T.posa, e = await import("./src/grafica/effetti.js");
  T.mossa(p, g);
  const tempi = ["sereno", "variabile", "nuvoloso", "nebbia", "pioggia_leggera", "pioggia_intensa", "neve_leggera", "neve_intensa"];
  const giro = async function () { const l = []; let k = 0; for (let ora = 0.5; ora < 24; ora += 2) { T.condizioni(ora, tempi[k++ % tempi.length]); await T.fotogrammi(1); l.push(T.programmi()); } return l; };
  await giro();
  const prima = T.programmi(), lista = await giro();
  const v = m.grafica.volumetrica, q = m.grafica.qualita, commuta = [], nebbia = {};
  T.condizioni(12, "sereno"); await T.fotogrammi(1);
  nebbia.accesa = m.scena.fog.near / m.scena.fog.far;
  for (const acceso of [false, true, false, true]) {
    e.impostaEffetto("volumetrica", acceso); v.imposta(q); await T.fotogrammi(2); commuta.push(T.programmi());
    if (!acceso) { nebbia.spenta = m.scena.fog.near / m.scena.fog.far; nebbia.attiva = v.attiva; nebbia.passaggi = v.passaggi; }
  }
  return { prima: prima, giorno: lista, commuta: commuta, nebbia: nebbia };
});
controlla(programmi.giorno.every((n) => n === programmi.prima), "programmi stabili nelle 24 ore: " + programmi.prima + " -> " + programmi.giorno.join(" "));
controlla(new Set(programmi.commuta).size === 1, "programmi stabili accendendo e spegnendo: " + programmi.commuta.join(" "));
// --- 6. interruttore
controlla(Math.abs(programmi.nebbia.spenta - 0.18) < 0.001 && !programmi.nebbia.attiva && programmi.nebbia.passaggi === 0, "spenta: nebbia di scena originale e nessun passaggio " + JSON.stringify(programmi.nebbia));

// --- 5. galleria profonda
await vai("galleria_profonda");
await pagina.evaluate(() => window.__prova.fotogrammi(4));
await pagina.waitForFunction(() => window.__mrw.grafica.gallerie.profondo, null, { timeout: 300000 }).catch(() => {});
await pagina.evaluate(() => window.__prova.fotogrammi(8));
await foto("galleria_profonda");
const galleria = await pagina.evaluate(() => { const v = window.__mrw.grafica.volumetrica; return { profondo: window.__mrw.grafica.gallerie.profondo, attiva: v.attiva, passaggi: v.passaggi, forza: v.uniformi.uVolForza.value, riverbero: v.uniformi.uVolSole.value.z }; });
controlla(galleria.profondo && !galleria.attiva && galleria.passaggi === 0 && galleria.forza === 0 && galleria.riverbero === 0, "galleria profonda: niente raggi, niente foschia " + JSON.stringify(galleria));

controlla(errori.length === 0, "console pulita" + (errori.length ? ": " + [...new Set(errori)].slice(0, 6).join(" | ") : ""));
console.log(guasti.length ? guasti.length + " controlli falliti" : "tutto a posto");
fs.writeFileSync(path.join(uscita, "prova_volumetrica_" + qualita + ".json"), JSON.stringify({ qualita, fasce, scie, muro, programmi, galleria, errori, guasti }, null, 1));
await browser.close(); server.close();
process.exit(guasti.length ? 1 : 0);
