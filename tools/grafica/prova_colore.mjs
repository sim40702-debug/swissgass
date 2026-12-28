// Prova automatica del colore: esposizione, tone mapping, look (docs/grafica/colore.md). Esce con 1 se qualcosa non va.
//   node tools/grafica/prova_colore.mjs <cartella_uscita> [qualita=alta] [larghezza=640] [altezza=360]
// Va lanciata almeno in alta e in bassa (in Bassa la catena e' spenta: contano solo i colori di ambiente.js). Controlla:
//   1. istogrammi: niente zone grandi a 0 o a 255;
//   2. fasce: il cielo cambia riga per riga senza gradini (giorno, tramonto, notte, nebbia);
//   3. semafori: il rosso resta rosso e il verde resta verde, di giorno e di notte;
//   4. continuita': luce media, colori e look non saltano mentre scorre l'ora e mentre cambia il meteo;
//   5. programmi: lo stesso numero dopo un giorno intero con tutti i tipi di tempo e con gli interruttori;
//   6. interruttori: vignettatura e grana leggere, e spariscono davvero;
//   7. console pulita.
// Variabili: RADICE_APP=<cartella anteprima>, FOTO=0 (niente screenshot).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", larg = "640", alt = "360"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/prova_colore.mjs <cartella_uscita> [bassa|media|alta|ultra] [larghezza] [altezza]"); process.exit(1); }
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
const inizio = inquadrature.find((i) => i.id === "piazza_giorno");
await pagina.addInitScript(([q, i, c]) => {
  localStorage.setItem("mrw-qualita", q); localStorage.setItem("mrw-ora", String(i.ora)); localStorage.setItem("mrw-meteo", i.meteo);
  localStorage.setItem("mrw-meteo-realistico", "0"); localStorage.setItem("mrw-ciclo", "0"); localStorage.removeItem("mrw-effetti");
  localStorage.setItem("mrw-partenza", JSON.stringify({ x: i.x, z: i.z, nome: "prova", est: c[0] + i.x, nord: c[1] - i.z }));
}, [qualita, inizio, centro]);
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => document.getElementById("caricamento").style.display === "none" || document.getElementById("caricamento").classList.contains("errore"));
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 3);
await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });
const guasti = [], esiti = {};
const controlla = (ok, testo) => { console.log((ok ? "  ok    " : "  GUASTO ") + testo); if (!ok) guasti.push(testo); };
const foto = async (n) => { if (process.env.FOTO !== "0") await pagina.screenshot({ path: path.join(uscita, n + ".png"), timeout: 900000 }); };

await pagina.evaluate(async () => {
  const THREE = await import("three"), amb = await import("./src/ambiente.js"), m = window.__mrw, cam = m.telecamera, d = m.disegnatore, gl = d.getContext();
  const T = window.__prova = { THREE: THREE, amb: amb };
  const vero = { lookAt: cam.lookAt, set: cam.position.set, copy: cam.position.copy, lerp: cam.position.lerp };
  T.fotogrammi = async (n) => { const f = m.fotogrammi + n; while (m.fotogrammi < f) await new Promise((r) => setTimeout(r, 10)); };
  T.condizioni = (ora, meteo) => { m.ambiente.ciclo = false; m.ambiente.ora = ora; amb.impostaMeteoSenzaSalvare(m.ambiente, meteo); amb.aggiornaAmbiente(m.ambiente, 0, cam.position); };
  T.vai = async (i) => {
    cam.lookAt = vero.lookAt; Object.assign(cam.position, { copy: vero.copy, lerp: vero.lerp, set: vero.set });
    m.vaiA(i.x, i.z); m.moto.velocita = 0; T.condizioni(i.ora, i.meteo); await T.fotogrammi(3);
    const c = i.cam, o = m.moto; let p, g;
    if (c.assoluto) { p = [o.x + c.dx, o.y + c.dy, o.z + c.dz]; g = [o.x + c.gx, o.y + c.gy, o.z + c.gz]; }
    else { const a = o.angolo + (c.ang || 0) * Math.PI / 180, k = c.guardaAvanti || 0; p = [o.x + Math.sin(a) * c.dist, o.y + c.alt, o.z + Math.cos(a) * c.dist]; g = [o.x - Math.sin(o.angolo) * k, o.y + (c.guardaAlt === undefined ? 1 : c.guardaAlt), o.z - Math.cos(o.angolo) * k]; }
    cam.up.set(0, 1, 0); cam.fov = c.fov || 65; cam.near = 0.3; cam.updateProjectionMatrix();
    cam.lookAt = () => {}; cam.position.copy = cam.position.lerp = cam.position.set = function () { return this; };
    vero.set.call(cam.position, p[0], p[1], p[2]); vero.lookAt.call(cam, g[0], g[1], g[2]); cam.updateMatrixWorld();
    await T.fotogrammi(8);
  };
  // fotogrammi disegnati qui dentro: il mondo resta fermo
  let istante = 1;
  T.disegna = (n = 1) => { for (let i = 0; i < n; i++) { istante += 0.016; d.info.reset(); m.post.disegna(m.scena, cam, m.ambiente.uniformi.notte.value, istante, { direzioneSole: m.ambiente.direzioneSole, grigio: m.ambiente.mix.grigio, dt: 0.016 }); } };
  T.leggi = () => { const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, a = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a); return { a: a, w: w, h: h }; };
  T.media = (p) => { let s = 0; for (let i = 0; i < p.a.length; i += 4) s += p.a[i] * 0.299 + p.a[i + 1] * 0.587 + p.a[i + 2] * 0.114; return s / (p.a.length / 4); };
});
const vai = (id) => pagina.evaluate((i) => window.__prova.vai(i), inquadrature.find((i) => i.id === id));

// --- 1. istogrammi
// limiti in % di punti: [nero (tutti i canali <= 1), bianco (tutti >= 254)]
const LIMITI = { notte: [qualita === "bassa" ? 4 : 1.5, 1], giorno: [0.5, 1] };
esiti.istogrammi = {};
for (const id of ["piazza_giorno", "riva_giorno", "a13_pioggia", "galleria_profonda", "lungolago_tramonto", "semaforo_crepuscolo", "stazione_notte", "lampioni_notte"]) {
  await vai(id);
  await foto(id);
  const r = await pagina.evaluate(() => {
    const T = window.__prova; T.disegna(4); const { a } = T.leggi(); let n = 0, b = 0;
    for (let i = 0; i < a.length; i += 4) { const x = Math.max(a[i], a[i + 1], a[i + 2]), y = Math.min(a[i], a[i + 1], a[i + 2]); if (x <= 1) n++; if (y >= 254) b++; }
    const t = a.length / 400; return { nero: +(n / t).toFixed(2), bianco: +(b / t).toFixed(2), media: +T.media({ a: a }).toFixed(0) };
  });
  esiti.istogrammi[id] = r;
  const l = LIMITI[/notte/.test(id) ? "notte" : "giorno"];
  controlla(r.nero <= l[0] && r.bianco <= l[1], "istogramma " + id + ": nero " + r.nero + "% (limite " + l[0] + "), bianco " + r.bianco + "% (limite " + l[1] + "), media " + r.media);
}

// --- 2. fasce nel cielo: telecamera verso l'alto, senza nuvole, stelle e luna; ore in cui il sole non e' inquadrato (il disco ha il suo bordo)
await vai("panorama");
esiti.fasce = await pagina.evaluate(async () => {
  const T = window.__prova, m = window.__mrw, A = m.ambiente, cam = m.telecamera, r = {}, giro = cam.quaternion.clone();
  const nascosti = [A.nuvole, A.stelle, A.luna], alto = new T.THREE.Quaternion().setFromAxisAngle(new T.THREE.Vector3(1, 0, 0), 0.62);
  cam.quaternion.multiply(alto); cam.updateMatrixWorld();
  // la grana qui si spegne (vale piu' dei gradini cercati); la foschia vuole una ventina di fotogrammi per assestarsi
  const e = await import("./src/grafica/effetti.js"), grana = (si) => { e.impostaEffetto("grana", si); m.grafica.colore.imposta(m.grafica.qualita); };
  grana(false);
  const misura = function (p, f) {
    // colonne larghe 96: la media toglie il rumore. Un gradino = differenza tra due righe vicine molto diversa dalla pendenza attorno
    let peggio = 0;
    for (let c = 0; c + 96 <= p.w; c += 96) for (let k = 0; k < 3; k++) {
      const v = [];
      for (let y = Math.floor(p.h * 0.45); y < p.h; y++) { let s = 0; for (let x = c; x < c + 96; x++) s += p.a[(y * p.w + x) * 4 + k]; v.push(f(s / 96)); }
      for (let i = 4; i + 5 < v.length; i++) peggio = Math.max(peggio, Math.abs(v[i + 1] - v[i] - (v[i + 5] - v[i - 4]) / 9));
    }
    return +peggio.toFixed(2);
  };
  for (const [nome, ora, meteo] of [["giorno", 14, "sereno"], ["tramonto", 18.6, "sereno"], ["crepuscolo", 19.4, "sereno"], ["notte", 22.5, "sereno"], ["nebbia", 16, "nebbia"], ["pioggia", 16, "pioggia_intensa"]]) {
    T.condizioni(ora, meteo); for (const o of nascosti) o.visible = false;
    T.disegna(m.post.attivo ? 20 : 2); const p = T.leggi();
    r[nome] = { gradino: misura(p, (x) => x), a_fasce: misura(p, Math.round) };
  }
  cam.quaternion.copy(giro); cam.updateMatrixWorld();
  for (const o of nascosti) o.visible = true;
  grana(true);
  return r;
});
// Bassa disegna a 8 bit senza rumore: un gradino di un livello e' inevitabile, non deve essercene uno piu' grande
const limiteFasce = qualita === "bassa" ? 1.3 : 0.4;
for (const [n, v] of Object.entries(esiti.fasce)) controlla(v.gradino <= limiteFasce, "fasce, cielo " + n + ": gradino peggiore " + v.gradino + " su 255 (limite " + limiteFasce + "; la stessa sfumatura a fasce darebbe " + v.a_fasce + ")");

// --- 3. semafori: una lente vera (stesso colore e stessa intensita') davanti alla telecamera
esiti.semafori = await pagina.evaluate(async () => {
  const T = window.__prova, THREE = T.THREE, m = window.__mrw, cam = m.telecamera, S = await import("./src/grafica/emissive_scala.js"), r = {};
  const lente = new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.5), new THREE.MeshBasicMaterial({ fog: false }));
  lente.position.set(0, 0, -3).applyMatrix4(cam.matrixWorld); lente.quaternion.copy(cam.quaternion);
  m.scena.add(lente);
  for (const [quando, ora] of [["giorno", 13], ["crepuscolo", 18.9], ["notte", 22.5]]) for (const [nome, c] of [["rosso", [1, 0.03, 0.01]], ["verde", [0, 0.62, 0.17]]]) {
    T.condizioni(ora, "sereno");
    lente.material.color.setRGB(...c).multiplyScalar(S.valoreEmissivo("semaforo", m.ambiente.uniformi.notte.value));
    T.disegna(3);
    const p = T.leggi(), s = [0, 0, 0]; let n = 0;
    for (let y = (p.h >> 1) - 5; y < (p.h >> 1) + 5; y++) for (let x = (p.w >> 1) - 5; x < (p.w >> 1) + 5; x++) { for (let k = 0; k < 3; k++) s[k] += p.a[(y * p.w + x) * 4 + k]; n++; }
    const rgb = s.map((v) => Math.round(v / n)), h = new THREE.Color(rgb[0] / 255, rgb[1] / 255, rgb[2] / 255).getHSL({}, THREE.LinearSRGBColorSpace);
    r[nome + " " + quando] = { rgb: rgb, tinta: Math.round(h.h * 360), pieno: +((Math.max(...rgb) - Math.min(...rgb)) / Math.max(...rgb)).toFixed(2) };
  }
  m.scena.remove(lente); lente.geometry.dispose(); lente.material.dispose();
  return r;
});
for (const [n, v] of Object.entries(esiti.semafori)) {
  const ok = /rosso/.test(n) ? (v.tinta <= 14 || v.tinta >= 346) : (v.tinta >= 125 && v.tinta <= 175);
  controlla(ok && v.pieno >= 0.45, "semaforo " + n + ": rgb " + v.rgb.join(",") + ", tinta " + v.tinta + " gradi, purezza " + v.pieno);
}

// --- 4. continuita'. Prima i numeri (tutto il giorno a passi di 36 secondi, tutti i cambi di meteo), poi le immagini
esiti.continuita = await pagina.evaluate(() => {
  const T = window.__prova, m = window.__mrw, A = m.ambiente, col = m.grafica.colore, d = m.disegnatore, u = A.cielo.material.uniforms, r = { ora: { salto: 0 }, meteo: { salto: 0 }, luce: { salto: 0 } };
  const stato = () => ({ esposizione: d.toneMappingExposure, notte: A.uniformi.notte.value, tempo: 1, dt: 0.016, ambiente: A, atmo: null });
  const vettore = function () {
    col.aggiorna(stato());
    const c = col.uniformi, k = d.toneMappingExposure;
    const o = { guadagno: c.uColGuadagno.value.toArray(), toni: c.uColToni.value.toArray(), scure: c.uColScure.value.toArray(), chiare: c.uColChiare.value.toArray(), finale: c.uColFinale.value.toArray().slice(0, 2).map((v) => v / 3),
      nebbia: A.colore.nebbia.toArray().map((v) => v * k), sole: A.sole.color.toArray().map((v) => v * A.sole.intensity * k / 3), emisfero: A.hemi.color.toArray().map((v) => v * A.hemi.intensity * k), volta: u.uVolta.value.toArray(), buio: u.uBuio.value.toArray().map((v) => v * 10) };
    return o;
  };
  const confronta = (a, b, dove, quando) => { for (const k in a) for (let i = 0; i < a[k].length; i++) { const s = Math.abs(a[k][i] - b[k][i]); if (s > dove.salto) { dove.salto = +s.toFixed(4); dove.chi = k; dove.quando = quando; } } };
  let prima = null;
  for (let i = 0; i <= 2400; i++) { T.condizioni((i / 100) % 24, "sereno"); const v = vettore(); if (prima) confronta(prima, v, r.ora, (i / 100).toFixed(2)); prima = v; }
  // meteo: transizione vera (dt = 1/30 s) da ogni tipo di tempo al successivo
  const tempi = ["sereno", "pioggia_intensa", "nebbia", "neve_intensa", "variabile", "nuvoloso", "sereno"];
  for (const ora of [13, 18.5, 22.5]) {
    T.condizioni(ora, tempi[0]); prima = vettore();
    for (const t of tempi.slice(1)) { A.meteo = t; for (let i = 0; i < 90; i++) { T.amb.aggiornaAmbiente(A, 1 / 30, m.telecamera.position); const v = vettore(); confronta(prima, v, r.meteo, ora + " " + t); prima = v; } }
  }
  // immagini: alba e tramonto a passi di 1,8 minuti (nel ciclo del gioco: 0,6 s)
  const luce = []; let vecchia = null;
  for (const [da, a] of [[5, 7.2], [17.4, 19.8]]) { vecchia = null; for (let o = da; o <= a; o += 0.03) { T.condizioni(o, "sereno"); T.disegna(); const v = T.media(T.leggi()); luce.push(+v.toFixed(1)); if (vecchia !== null && Math.abs(v - vecchia) > r.luce.salto) { r.luce.salto = +Math.abs(v - vecchia).toFixed(2); r.luce.quando = o.toFixed(2); } vecchia = v; } }
  r.luce.serie = luce;
  return r;
});
controlla(esiti.continuita.ora.salto < 0.03, "l'ora scorre senza salti: il piu' grande in 36 secondi e' " + JSON.stringify(esiti.continuita.ora) + " (limite 0.03)");
controlla(esiti.continuita.meteo.salto < 0.05, "il meteo cambia senza salti: il piu' grande in un fotogramma e' " + JSON.stringify(esiti.continuita.meteo) + " (limite 0.05)");
controlla(esiti.continuita.luce.salto < 6, "luce media dell'immagine all'alba e al tramonto: salto peggiore " + esiti.continuita.luce.salto + " su 255 alle " + esiti.continuita.luce.quando + " (limite 6 ogni 1,8 minuti = 0,6 s nel ciclo del gioco)");

// --- 6. interruttori: vignettatura e grana
esiti.interruttori = await pagina.evaluate(async () => {
  const T = window.__prova, m = window.__mrw, e = await import("./src/grafica/effetti.js"), col = m.grafica.colore, q = m.grafica.qualita;
  if (!m.post.attivo) return null;
  T.condizioni(22.5, "sereno");
  const metti = (id, si) => { e.impostaEffetto(id, si); col.imposta(q); T.disegna(2); };
  // angoli: luce media del 6% piu' esterno rispetto a senza vignettatura; grana: differenza tra due fotogrammi vicini a mondo fermo
  const angoli = () => { const p = T.leggi(); let s = 0, n = 0; for (let y = 0; y < p.h; y++) for (let x = 0; x < p.w; x++) { const u = (x + 0.5) / p.w - 0.5, v = (y + 0.5) / p.h - 0.5; if (u * u + v * v > 0.4) { const i = (y * p.w + x) * 4; s += p.a[i] + p.a[i + 1] + p.a[i + 2]; n += 3; } } return s / n; };
  // (la vignettatura si misura sul cielo del giorno, la grana di notte)
  const trema = () => { T.disegna(1); const a = T.leggi().a; T.disegna(1); const b = T.leggi().a; let s = 0; for (let i = 0; i < a.length; i += 4) s += Math.abs(a[i + 1] - b[i + 1]); return s / (a.length / 4); };
  const r = {};
  const vol = m.grafica.volumetrica; e.impostaEffetto("volumetrica", false); vol.imposta(q);    // il rumore della foschia non deve contare
  metti("grana", true); r.grana = +trema().toFixed(3); metti("grana", false); r.senza_grana = +trema().toFixed(3); metti("grana", true);
  T.condizioni(13, "sereno"); T.disegna(2);
  const con = angoli(); metti("vignetta", false); const senza = angoli(); metti("vignetta", true);
  r.vignetta = +(con / senza).toFixed(3);
  metti("colore", false); r.senza_colore = m.grafica.colore.look.contrasto; metti("colore", true);
  e.impostaEffetto("volumetrica", true); vol.imposta(q);
  return r;
});
if (esiti.interruttori) {
  const i = esiti.interruttori;
  controlla(i.grana > i.senza_grana * 1.3 && i.grana < 3, "grana di notte: differenza media tra due fotogrammi " + i.grana + " livelli, senza " + i.senza_grana + " (deve esserci, sotto 3)");
  controlla(i.vignetta < 0.99 && i.vignetta > 0.85, "vignettatura: gli angoli tengono il " + Math.round(i.vignetta * 100) + "% della luce a schermo (tra 85 e 99)");
  controlla(i.senza_colore === 0, "interruttore della correzione colore: spento resta solo il tone mapping");
}

// --- 5. programmi
const programmi = await pagina.evaluate(async () => {
  const T = window.__prova, m = window.__mrw, e = await import("./src/grafica/effetti.js"), n = () => m.disegnatore.info.programs.length;
  const tempi = ["sereno", "variabile", "nuvoloso", "nebbia", "pioggia_leggera", "pioggia_intensa", "neve_leggera", "neve_intensa"];
  const giro = async function () { const l = []; let k = 0; for (let ora = 0.5; ora < 24; ora += 2) { T.condizioni(ora, tempi[k++ % tempi.length]); await T.fotogrammi(1); l.push(n()); } return l; };
  await giro();
  const prima = n(), lista = await giro(), commuta = [];
  for (const id of ["colore", "vignetta", "grana"]) for (const si of [false, true]) { e.impostaEffetto(id, si); m.grafica.colore.imposta(m.grafica.qualita); await T.fotogrammi(1); commuta.push(n()); }
  return { prima: prima, giorno: lista, commuta: commuta };
});
esiti.programmi = programmi;
controlla(programmi.giorno.concat(programmi.commuta).every((n) => n === programmi.prima), "programmi stabili (ora, meteo, interruttori): " + programmi.prima + " -> " + programmi.giorno.concat(programmi.commuta).join(" "));

controlla(errori.length === 0, "console pulita" + (errori.length ? ": " + [...new Set(errori)].slice(0, 6).join(" | ") : ""));
console.log(guasti.length ? guasti.length + " controlli falliti" : "tutto a posto");
fs.writeFileSync(path.join(uscita, "prova_colore_" + qualita + ".json"), JSON.stringify({ qualita, ...esiti, errori, guasti }, null, 1));
await browser.close(); server.close();
process.exit(guasti.length ? 1 : 0);
