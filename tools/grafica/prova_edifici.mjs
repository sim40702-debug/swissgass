// Prova del rilievo degli edifici e dell'arredo ricco (docs/grafica/edifici.md).
//   node tools/grafica/prova_edifici.mjs [cartella_uscita]     tutte e due le parti
//   SOLO=forma ...   senza browser (un minuto): ogni pezzo sta attaccato al suo muro, niente sotto terra, forme chiuse e rivolte in fuori
//   SOLO=browser ... console pulita, variante delle finestre uguale nello shader e nel codice, disegni e triangoli in piu' sotto il
//                    limite su 3 pose (rilievo acceso e spento nello stesso momento), programmi stabili, Bassa senza oggetti nuovi
// Esce con codice 1 se un controllo non passa.
import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import { pathToFileURL } from "node:url";

const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(import.meta.dirname, "../../anteprima");
const uscita = process.argv[2] || null, solo = process.env.SOLO || "";
const LIMITI = { disegni: 120, triangoli: 600000 };
let falliti = 0;
function controlla(nome, ok, testo) { console.log((ok ? "OK       " : "FALLITO  ") + nome + ": " + testo); if (!ok) falliti++; }

if (solo !== "browser") await provaForma();
if (solo !== "forma") await provaBrowser();
console.log(falliti ? falliti + " controlli falliti" : "Tutto a posto");
process.exit(falliti ? 1 : 0);

// --- 1) Forma, senza browser ------------------------------------------------------------------------------------------------------
async function provaForma() {
  globalThis.fetch = async function (url) {
    const f = path.join(radice, url);
    return { ok: fs.existsSync(f), text: async () => "manca", json: async () => JSON.parse(fs.readFileSync(f, "utf8")), arrayBuffer: async () => { const b = fs.readFileSync(f); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); } };
  };
  const contesto = new Proxy({}, { get: (_, k) => k === "createRadialGradient" || k === "createLinearGradient" ? () => ({ addColorStop() {} }) : k === "getImageData" || k === "createImageData" ? (a, b, c, d) => ({ data: new Uint8ClampedArray((c || a) * (d || b) * 4), width: c || a, height: d || b }) : k === "measureText" ? () => ({ width: 10 }) : () => {}, set: () => true });
  globalThis.document = { createElement: () => ({ width: 1, height: 1, style: {}, getContext: () => contesto }) };
  const modulo = (n) => import(pathToFileURL(path.join(radice, "src", n)).href);
  const THREE = await import(pathToFileURL(path.join(radice, "node_modules/three/build/three.module.js")).href);

  // 1a) le forme: numeri buoni, triangoli rivolti come le normali
  for (const file of ["edifici_forme.js", "arredo_forme.js"]) {
    const m = await modulo("grafica/" + file);
    let storti = 0, quanti = 0, cattivi = 0;
    for (const nome of Object.keys(m)) {
      if (["nuovaForma", "quad", "cassa", "tubo", "geometria"].includes(nome)) continue;
      const arg = { formaPersiana: [18], formaArco: [(x) => x / 85, (y) => 3 - y / 85], formaRinghiera: [9], formaCilindro: [8], paloRicco: [0.035, 1], ringhieraRicca: [1, 2, 0x333333, true] }[nome] || [];
      const g = m[nome](...arg), p = g.attributes.position.array, n = g.attributes.normal.array, ix = g.index.array;
      for (const v of p) if (!Number.isFinite(v)) cattivi++;
      for (let i = 0; i < ix.length; i += 3) {
        const P = [0, 1, 2].map((k) => new THREE.Vector3().fromArray(p, ix[i + k] * 3)), N = new THREE.Vector3().fromArray(n, ix[i] * 3);
        const v = P[1].sub(P[0]).cross(P[2].sub(P[0]));
        quanti++;
        if (v.length() > 1e-9 && v.normalize().dot(N) < 0.05) storti++;
      }
      if (process.env.VERBOSO) console.log("   " + nome + ": " + ix.length / 3 + " triangoli");
    }
    controlla("forme di " + file, storti === 0 && cattivi === 0, quanti + " triangoli, " + storti + " girati al contrario, " + cattivi + " numeri non validi");
  }

  // 1b) tutte le case attorno a sei punti della regione
  const L = await modulo("locarno.js"), S = await modulo("strade.js"), E = await modulo("edifici.js"), T = await modulo("terreno.js"), Lu = await modulo("luoghi.js"), pbr = await modulo("grafica/pbr_shader.js");
  const terreno = await T.caricaTerreno(), strade = await S.caricaStrade(await L.caricaLocarno());
  T.adattaTerreno ? T.adattaTerreno(terreno, strade) : S.adattaTerreno(terreno, strade);
  const edifici = await E.caricaEdifici();
  E.pulisciEdifici(edifici, strade);
  const dettagli = JSON.parse(fs.readFileSync(path.join(radice, "dati/dettagli.json"), "utf8"));
  const v = { value: 0 }, ambiente = { uniformi: new Proxy({}, { get: () => v }), direzioneLuce: new THREE.Vector3(0, 1, 0), osservatori: [] };
  pbr.livelloPBR.valore = 2;
  const s = E.aggiungiEdifici(edifici, new THREE.Group(), { ambiente: ambiente, luoghi: Lu.creaLuoghi(dettagli.localita), strade: strade, terreno: terreno, notte: v, anisotropia: 1 });
  const r = s.rilievo, conti = {}, brutti = {};
  r.imposta("alta", 520);
  const esempi = [], campo = await modulo("grafica/istanze_campo.js"), cam = new THREE.PerspectiveCamera(65, 16 / 9, 0.3, 9000);
  let ms = 0, case_ = 0, peggio = 0;
  for (const [x, z, nome] of [[804, -18, "Locarno, Piazza Grande"], [1151, -281, "Locarno, stazione"], [437, 253, "Solduno"], [5756, -381, "Tenero"], [3938, -10048, "Lavertezzo"], [551, -1102, "Orselina"]]) {
    const prima = r.ms; r.ms = 0;
    r.aggiorna(x, z, Infinity);
    ms += r.ms; r.ms += prima;
    let n = 0;
    for (const c of r.celle.values()) if (c.pronta) case_ += c.case.length;
    for (const tipo of Object.keys(r.campi)) for (const cella of r.campi[tipo].celle.values()) for (let i = 0; i < cella.mat.length / 16; i++) { n++; esamina(tipo, cella.mat, i * 16, nome); }
    // quanto si disegnerebbe da qui (altezza del pilota), guardando in otto direzioni; chi fa ombra conta due volte
    let max = 0, testo = "";
    for (let g = 0; g < 8; g++) {
      cam.position.set(x, T.quotaTerreno(terreno, x, z) + 2.5, z); cam.lookAt(x + Math.cos(g * Math.PI / 4) * 10, cam.position.y + 1, z + Math.sin(g * Math.PI / 4) * 10); cam.updateMatrixWorld();
      campo.vista.pronta = false; campo.aggiornaCampi(cam);
      let tri = 0, dis = 0; const per = [];
      for (const t of Object.keys(r.campi)) for (const l of r.campi[t].livelli) if (l.mesh.visible) { const q = l.mesh.count * l.mesh.geometry.index.count / 3 * (l.ombra ? 2 : 1); tri += q; dis += l.ombra ? 2 : 1; per.push(t + " " + l.mesh.count + "=" + Math.round(q / 1000) + "k"); }
      if (tri > max) { max = tri; testo = Math.round(tri / 1000) + "k triangoli, " + dis + " disegni: " + per.join(", "); }
    }
    peggio = Math.max(peggio, max);
    console.log("   " + nome + ": " + n + " pezzi; vista peggiore " + testo);
  }
  // Distanza dal contorno di casa piu' vicino (cerca nella griglia degli urti)
  function dalMuro(x, z) {
    let m = 1e9;
    for (const dx of [-3, 3]) for (const dz of [-3, 3]) for (const i of edifici.griglia.get(Math.floor((x + dx) / 40) + "," + Math.floor((z + dz) / 40)) || []) {
      const p = edifici.lista[i].p;
      for (let a = 0, n = p.length / 2; a < n; a++) {
        const b = (a + 1) % n, ax = p[a * 2], az = p[a * 2 + 1], ex = p[b * 2] - ax, ez = p[b * 2 + 1] - az;
        const t = Math.min(1, Math.max(0, ((x - ax) * ex + (z - az) * ez) / (ex * ex + ez * ez || 1)));
        m = Math.min(m, Math.hypot(x - ax - ex * t, z - az - ez * t));
      }
    }
    return m;
  }
  function esamina(tipo, m, k, dove) {
    conti[tipo] = (conti[tipo] || 0) + 1;
    const x = m[k + 12], y = m[k + 13], z = m[k + 14], alto = m[k + 5], terra = T.quotaTerreno(terreno, x, z), d = dalMuro(x, z);
    const male = function (perche) { brutti[tipo + " " + perche] = (brutti[tipo + " " + perche] || 0) + 1; if (esempi.length < 12) esempi.push(tipo + " " + perche + " a " + dove + " (" + x.toFixed(1) + ", " + y.toFixed(1) + ", " + z.toFixed(1) + ") muro a " + d.toFixed(2) + " terra " + terra.toFixed(1)); };
    for (let q = 0; q < 16; q++) if (!Number.isFinite(m[k + q])) return male("numero non valido");
    // quanto puo' stare lontano dal muro il punto d'appoggio: i pezzi delle finestre niente, quelli dei tetti la sporgenza
    const LONTANO = { persiane: 0.03, archi: 0.02, porte: 0.02, fiori: 0.02, tende: 0.02, tubi: 0.2, ringhiere: 1.5, vicini: 1.45, medi: 1.45, gronde: 1.2 };
    if (LONTANO[tipo] !== undefined && d > LONTANO[tipo]) male("staccato dal muro");
    if (tipo !== "tubi" && y + Math.max(alto, 0.1) * (tipo === "archi" ? 3 : 1) < terra - 0.35 && !(tipo === "medi" && alto > 0.5)) male("sotto terra");
    const det = m[k] * (m[k + 5] * m[k + 10] - m[k + 6] * m[k + 9]) - m[k + 1] * (m[k + 4] * m[k + 10] - m[k + 6] * m[k + 8]) + m[k + 2] * (m[k + 4] * m[k + 9] - m[k + 5] * m[k + 8]);
    if (!(det > 0)) male("rovesciato");
  }
  const tot = Object.values(conti).reduce((a, b) => a + b, 0), male = Object.values(brutti).reduce((a, b) => a + b, 0);
  console.log("   pezzi per tipo: " + JSON.stringify(conti) + "\n   " + case_ + " case, " + (ms / case_).toFixed(3) + " ms per casa");
  if (male) console.log("   " + JSON.stringify(brutti) + "\n   " + esempi.join("\n   "));
  controlla("triangoli in Alta", peggio <= LIMITI.triangoli, Math.round(peggio / 1000) + "k nella vista peggiore, ombre comprese");
  controlla("pezzi attaccati ai muri", male <= tot * 0.002, male + " fuori posto su " + tot);

  // 1c) la stessa casa rifatta e' identica; in Bassa non si costruisce niente
  const foto = function () { let h = 0; for (const c of r.campi.medi.celle.values()) for (const q of c.mat) h = (Math.imul(h, 31) + Math.round(q * 1000)) | 0; return h + ":" + r.campi.medi.totale; };
  const uno = foto(); r.imposta("bassa", 150);
  const vuoti = Object.keys(r.campi).filter((n) => n !== "parapetti" && r.campi[n].totale > 0);
  r.aggiorna(551, -1102, Infinity);
  controlla("Bassa", vuoti.length === 0 && r.fatte === 0, "nessun pezzo costruito");
  r.imposta("alta", 520); r.aggiorna(551, -1102, Infinity);
  controlla("sempre uguale", foto() === uno, "stesso risultato rifacendo le case");
}

// --- 2) Nel browser -------------------------------------------------------------------------------------------------------------
async function provaBrowser() {
  const { chromium } = await import("playwright");
  const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".glb": "model/gltf-binary", ".jpg": "image/jpeg", ".png": "image/png", ".svg": "image/svg+xml" };
  const server = http.createServer((q, s) => {
    const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
    fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => { if (e) { s.writeHead(404); s.end("no"); return; } s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d); });
  }).listen(0);
  const inq = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, "inquadrature.json"), "utf8")).inquadrature;
  const pose = ["piazza_giorno", "vetrine_notte", "lampioni_notte"].map((id) => inq.find((i) => i.id === id));
  const centro = JSON.parse(fs.readFileSync(path.join(radice, "dati/terreno.json"), "utf8")).centro_lv95;
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const pagina = await browser.newPage({ viewport: { width: 480, height: 270 } });
  pagina.setDefaultTimeout(590000);
  const errori = new Set();
  pagina.on("pageerror", (e) => errori.add("pageerror: " + e.message));
  pagina.on("console", (m) => { if (["error", "warning"].includes(m.type()) && !/404|GPU stall/.test(m.text())) errori.add(m.text().slice(0, 800)); });
  await pagina.addInitScript(([i, c]) => { for (const [k, v] of Object.entries({ "mrw-qualita": "alta", "mrw-partenza": JSON.stringify({ x: i.x, z: i.z, nome: "prova", est: c[0] + i.x, nord: c[1] - i.z }), "mrw-ora": "14", "mrw-meteo": "sereno", "mrw-meteo-realistico": "0", "mrw-ciclo": "0" })) localStorage.setItem(k, v); }, [pose[0], centro]);
  await pagina.goto("http://localhost:" + server.address().port + "/index.html");
  await pagina.waitForFunction(() => { const c = document.getElementById("caricamento"); return c.style.display === "none" || c.classList.contains("errore"); });
  await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 1);
  const fotogrammi = async (n) => { const f = await pagina.evaluate(() => window.__mrw.fotogrammi); await pagina.waitForFunction((v) => window.__mrw.fotogrammi >= v, f + n); };
  const conta = () => pagina.evaluate(() => { const i = window.__mrw.disegnatore.info; return { disegni: i.render.calls, tri: i.render.triangles, programmi: i.programs.length, nuovi: window.__mrw.grafica.istanze.campi().filter((c) => /^(rilievo (?!parapetti)|barriera)/.test(c.nome)).reduce((a, c) => a + c.disegnate, 0) }; });

  // la variante della campata: stesso numero nello shader (WebGL) e nel codice
  const diversi = await pagina.evaluate(async () => {
    const F = await import("./src/facciate.js"), testo = await (await fetch("src/facciate.js")).text();
    const glsl = testo.match(/const VARIANTE_GLSL = `([\s\S]*?)`/)[1], gl = document.createElement("canvas").getContext("webgl2");
    const S = (t, x) => { const s = gl.createShader(t); gl.shaderSource(s, x); gl.compileShader(s); return s; }, p = gl.createProgram();
    gl.attachShader(p, S(gl.VERTEX_SHADER, "#version 300 es\nvoid main(){vec2 v=vec2(gl_VertexID&1,gl_VertexID>>1)*4.0-1.0;gl_Position=vec4(v,0,1);}"));
    gl.attachShader(p, S(gl.FRAGMENT_SHADER, "#version 300 es\nprecision highp float;out vec4 c;" + glsl + "void main(){vec2 q=floor(gl_FragCoord.xy);c=vec4(varianteF(vec2(mod(q.x,16.0),q.y-8.0),floor(q.x/16.0)*37.0+q.y)/255.0,0,0,1);}"));
    gl.linkProgram(p); gl.useProgram(p); gl.viewport(0, 0, 256, 64); gl.canvas.width = 256; gl.canvas.height = 64; gl.drawArrays(gl.TRIANGLES, 0, 3);
    const d = new Uint8Array(256 * 64 * 4); gl.readPixels(0, 0, 256, 64, gl.RGBA, gl.UNSIGNED_BYTE, d);
    let n = 0;
    for (let y = 0; y < 64; y++) for (let x = 0; x < 256; x++) if (d[(y * 256 + x) * 4] !== F.varianteCampata(x % 16, y - 8, Math.floor(x / 16) * 37 + y)) n++;
    return n;
  });
  controlla("finestre dello shader e del rilievo", diversi === 0, diversi + " campate diverse su 16384");

  const porta = (i) => pagina.evaluate(async (i) => {
    const m = window.__mrw, amb = await import("./src/ambiente.js"), ed = await import("./src/edifici.js"), st = await import("./src/strade.js"), cam = m.telecamera, c = i.cam;
    if (!cam.__o) cam.__o = { lookAt: cam.lookAt, copy: cam.position.copy, lerp: cam.position.lerp, set: cam.position.set };
    cam.lookAt = cam.__o.lookAt; Object.assign(cam.position, { copy: cam.__o.copy, lerp: cam.__o.lerp, set: cam.__o.set });
    m.vaiA(i.x, i.z); m.moto.velocita = 0; amb.impostaOra(m.ambiente, i.ora); amb.impostaMeteo(m.ambiente, i.meteo);
    let p, t;
    if (c.assoluto) { p = [m.moto.x + c.dx, m.moto.y + c.dy, m.moto.z + c.dz]; t = [m.moto.x + c.gx, m.moto.y + c.gy, m.moto.z + c.gz]; }
    else { const a = m.moto.angolo + (c.ang || 0) * Math.PI / 180, g = c.guardaAvanti || 0; p = [m.moto.x + Math.sin(a) * c.dist, m.moto.y + c.alt, m.moto.z + Math.cos(a) * c.dist]; t = [m.moto.x - Math.sin(m.moto.angolo) * g, m.moto.y + (c.guardaAlt || 1), m.moto.z - Math.cos(m.moto.angolo) * g]; }
    cam.fov = c.fov || 65; cam.updateProjectionMatrix(); cam.position.set(...p); cam.lookAt(...t);
    cam.lookAt = () => {}; for (const k of ["copy", "lerp", "set"]) cam.position[k] = function () { return this; };
    for (let k = 0; k < 30; k++) { ed.aggiornaEdifici(m.edifici, p[0], p[2], 1); st.aggiornaStrade(m.strade, p[0], p[2], 1); }
  }, i);
  const accendi = (si) => pagina.evaluate(async (si) => {
    // si toglie solo il lavoro di questa prova: rilievo e forme ricche dell'arredo
    const m = window.__mrw, A = await import("./src/grafica/arredo_lod.js"), r = m.edifici.sistema.rilievo;
    r.imposta(si ? "alta" : "bassa", 520); A.impostaArredo(si ? "alta" : "bassa");
    r.aggiorna(m.telecamera.position.x, m.telecamera.position.z, Infinity);
  }, si);
  let programmi = 0;
  for (const i of pose) {
    await porta(i); await fotogrammi(4);
    if (uscita) { fs.mkdirSync(uscita, { recursive: true }); await pagina.screenshot({ path: path.join(uscita, i.id + ".png"), timeout: 590000 }); }
    const con = await conta();
    await accendi(false); await fotogrammi(3); const senza = await conta(); await accendi(true); await fotogrammi(3);
    controlla(i.id, con.nuovi > 0 && con.disegni - senza.disegni <= LIMITI.disegni && con.tri - senza.tri <= LIMITI.triangoli,
      (con.disegni - senza.disegni) + " disegni in piu' (da " + senza.disegni + "), +" + Math.round((con.tri - senza.tri) / 1000) + "k triangoli (da " + Math.round(senza.tri / 1000) + "k)");
    programmi = (await conta()).programmi;
  }
  // tornando alla prima posa non si compila piu' niente
  await porta(pose[0]); await fotogrammi(4);
  const dopo = (await conta()).programmi;
  controlla("programmi stabili", dopo === programmi, programmi + " -> " + dopo);
  await pagina.evaluate(() => { localStorage.setItem("mrw-qualita", "bassa"); });
  await pagina.evaluate(async () => { const I = await import("./src/impostazioni.js"), m = window.__mrw.mondo || {}; const b = document.querySelector('#sceltaQualita button[data-qualita="bassa"]'); if (b) b.click(); void I; void m; });
  await fotogrammi(4);
  const bassa = await conta();
  controlla("Bassa senza oggetti nuovi", bassa.nuovi === 0, bassa.nuovi + " pezzi nuovi disegnati, " + bassa.disegni + " disegni");
  controlla("console", errori.size === 0, errori.size ? [...errori].join(" | ") : "pulita");
  await browser.close(); server.close();
}
