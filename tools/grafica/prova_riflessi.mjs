// Prova automatica dei riflessi planari (docs/grafica/riflessi.md). Esce con 1 se qualcosa non va.
//   node tools/grafica/prova_riflessi.mjs <cartella_uscita> [qualita=alta] [larghezza=640] [altezza=360]
// Controlla:
//   1. allineamento: pali magenta piantati nel lago e sulla strada; la cima riflessa deve cadere dove dice la geometria e il
//      palo e il suo riflesso devono toccarsi alla linea d'acqua, con telecamera ferma, bassa, alta e in movimento;
//   2. nessuna ricorsione: mentre si disegna una riflessione nessun materiale legge una riflessione e l'acqua non si disegna;
//   3. mai piu' riflessioni attive di quelle del preset; nessuna quando l'acqua e' coperta e la strada asciutta, o in galleria;
//   4. nessun programma nuovo quando si accendono e si spengono; nessun errore WebGL in console;
//   5. costo del passaggio: quanto dura rispetto al resto dello stesso fotogramma.
// Variabili: RADICE_APP=<cartella anteprima>, TEMPI=0 (salta il punto 5).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const qui = import.meta.dirname;
const radice = process.env.RADICE_APP ? path.resolve(process.env.RADICE_APP) : path.resolve(qui, "../../anteprima");
const [uscita, qualita = "alta", larg = "640", alt = "360"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/prova_riflessi.mjs <cartella_uscita> [qualita] [larghezza] [altezza]"); process.exit(1); }
fs.mkdirSync(uscita, { recursive: true });
const TIPI = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".wasm": "application/wasm" };
const server = http.createServer((q, s) => {
  const f = path.join(radice, decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f.endsWith("/") ? f + "index.html" : f, (e, d) => { if (e) { s.writeHead(404); s.end("no"); return; } s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d); });
}).listen(0);
const centro = JSON.parse(fs.readFileSync(path.join(radice, "dati/terreno.json"), "utf8")).centro_lv95;
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const pagina = await browser.newPage({ viewport: { width: +larg, height: +alt } });
pagina.setDefaultTimeout(900000);
const errori = [];
pagina.on("pageerror", (e) => errori.push("pageerror: " + e.message));
pagina.on("console", (m) => { if ((m.type() === "error" || (m.type() === "warning" && /THREE|WebGL|GL_|INVALID|feedback/i.test(m.text()))) && !/404|GPU stall/.test(m.text())) errori.push(m.text().slice(0, 300)); });
const PARTENZA = { x: 1247, z: 70 };
await pagina.addInitScript(([q, i, c]) => {
  localStorage.setItem("mrw-qualita", q); localStorage.setItem("mrw-ora", "14"); localStorage.setItem("mrw-meteo", "sereno");
  localStorage.setItem("mrw-meteo-realistico", "0"); localStorage.setItem("mrw-ciclo", "0"); localStorage.removeItem("mrw-effetti");
  localStorage.setItem("mrw-partenza", JSON.stringify({ x: i.x, z: i.z, nome: "prova", est: c[0] + i.x, nord: c[1] - i.z }));
}, [qualita, PARTENZA, centro]);
await pagina.goto("http://localhost:" + server.address().port + "/index.html");
await pagina.waitForFunction(() => document.getElementById("caricamento").style.display === "none" || document.getElementById("caricamento").classList.contains("errore"));
await pagina.waitForFunction(() => window.__mrw && window.__mrw.fotogrammi > 3);
await pagina.addStyleTag({ content: "body > *:not(canvas) { visibility: hidden !important; }" });
const guasti = [];
const controlla = (ok, testo) => { console.log((ok ? "  ok    " : "  GUASTO ") + testo); if (!ok) guasti.push(testo); };
const foto = (n) => pagina.screenshot({ path: path.join(uscita, n + ".jpg"), type: "jpeg", quality: 90, timeout: 900000 });

const attesi = await pagina.evaluate(async () => {
  const THREE = await import("three"), m = window.__mrw, cam = m.telecamera, amb = await import("./src/ambiente.js");
  const { canali, TEXTURE_VUOTA } = await import("./src/grafica/riflessi_glsl.js");
  const { superfici } = await import("./src/grafica/riflessi_acqua.js");
  const vero = { lookAt: cam.lookAt, set: cam.position.set };
  const T = window.__prova = { spia: { ricorsioni: 0, acquaNeiRiflessi: 0, disegni: 0 }, muovi: null };
  const lago = superfici.find((s) => s.nome === "lago");
  // telecamera bloccata: la muove solo la prova
  T.posa = (p, g) => { cam.up.set(0, 1, 0); vero.set.call(cam.position, p[0], p[1], p[2]); vero.lookAt.call(cam, g[0], g[1], g[2]); cam.updateMatrixWorld(); };
  T.blocca = () => { cam.fov = 65; cam.near = 0.3; cam.updateProjectionMatrix(); cam.lookAt = () => {}; cam.position.copy = cam.position.lerp = cam.position.set = function () { return this; }; };
  T.condizioni = (ora, meteo, bagnato) => { m.ambiente.ciclo = false; m.ambiente.realistico = false; amb.impostaOra(m.ambiente, ora); amb.impostaMeteoSenzaSalvare(m.ambiente, meteo); m.ambiente.uniformi.bagnato.value = bagnato; m.ambiente.pioggia = 0; };
  T.fotogrammi = async (n) => { const f = m.fotogrammi + n; while (m.fotogrammi < f) await new Promise((r) => setTimeout(r, 10)); };
  // spia dei disegni veri
  const rbd = m.disegnatore.renderBufferDirect, spec = m.grafica.riflessi.specchio;
  m.disegnatore.renderBufferDirect = function (c, s, f, mat, o, gr) {
    if (c !== cam && c.isPerspectiveCamera && s === m.scena) {
      T.spia.disegni++;
      if (canali.acqua.tRifl.value !== TEXTURE_VUOTA || canali.strada.tRifl.value !== TEXTURE_VUOTA) T.spia.ricorsioni++;
      if (mat.userData.acqua) T.spia.acquaNeiRiflessi++;
    }
    return rbd.call(this, c, s, f, mat, o, gr);
  };
  // ogni fotogramma, prima delle riflessioni: movimento della prova
  const aggiorna = m.grafica.riflessi.aggiorna;
  m.grafica.riflessi.aggiorna = function (stato) { if (T.muovi) T.muovi(); aggiorna.call(this, stato); };
  // pali magenta molto luminosi: un colore che nella scena non c'e' (il rosso della moto riflesso nell'asfalto falsava la misura)
  const mat = new THREE.MeshBasicMaterial({ color: new THREE.Color(12, 0, 12), fog: false });
  T.palo = (x, y, z, h, r) => { const p = new THREE.Mesh(new THREE.CylinderGeometry(r, r, h * 2, 10), mat); p.position.set(x, y, z); p.updateMatrixWorld(); m.grafica.ctx.gruppi.esterno.add(p); return p; };
  T.togli = (p) => p.removeFromParent();
  // acqua liscia: normali piatte, stessa texture come tipo (nessuna ricompilazione)
  const piatta = new THREE.DataTexture(new Uint8Array([128, 128, 255, 255]), 1, 1); piatta.needsUpdate = true;
  let onde = null;
  T.liscia = (si) => { const w = lago.mesh.material; if (si) { onde = w.normalMap; w.normalMap = piatta; } else w.normalMap = onde; };
  const p3 = new THREE.Vector3();
  const schermo = (x, y, z, w, h) => { p3.set(x, y, z).project(cam); return [(p3.x + 1) / 2 * w, (p3.y + 1) / 2 * h]; };   // y dal basso
  // legge l'immagine HDR e misura il palo: ultima riga magenta sotto la linea d'acqua, buchi, scarto orizzontale
  T.misura = (x, y, z, h, piano, forte = 2.2) => {
    const rt = m.post.bersagli.hdr, w = rt.width, H = rt.height;
    const base = schermo(x, y, z, w, H), n = piano ? piano.normal : { x: 0, y: 1, z: 0 };
    const q = piano ? piano.distanceToPoint(new THREE.Vector3(x, y + h, z)) * 2 : 2 * h;
    const cima = schermo(x - n.x * q, y + h - n.y * q, z - n.z * q, w, H);
    const X0 = Math.max(0, Math.round(base[0]) - 14), L = Math.min(29, w - X0), buf = new Uint16Array(L * H * 4);
    m.disegnatore.readRenderTargetPixels(rt, X0, 0, L, H, buf);
    const f = THREE.DataUtils.fromHalfFloat, viola = (c, r) => { const k = (r * L + c) * 4, a = Math.min(f(buf[k]), f(buf[k + 2])), g = f(buf[k + 1]); return a > 0.1 && a > forte * g ? a - g : 0; };   // quanto magenta c'e' nel punto
    let ultima = null, buchi = 0, sx = 0, ns = 0;
    for (let r = Math.floor(base[1]); r >= Math.max(0, Math.floor(cima[1]) - 12); r--) {
      // media pesata con l'intensita': un alone debole non sposta il centro. Il palo in prospettiva pende
      let c = 0; for (let k = 0; k < L; k++) { const e = viola(k, r); if (e) { c++; sx += e * (k + X0 + 0.5 - (base[0] + (cima[0] - base[0]) * (base[1] - r) / (base[1] - cima[1]))); ns += e; } }
      if (c) ultima = r; else if (r > cima[1] + 3 && (!piano || r > (base[1] + cima[1]) / 2)) buchi++;   // sulla strada il riflesso si sfuma salendo: conta la meta' vicina al contatto
    }
    return { atteso: cima[1], trovato: ultima, errore: ultima === null ? null : +(ultima + 0.5 - cima[1]).toFixed(1), buchi: buchi, scartoX: ns ? +(sx / ns).toFixed(1) : null, lungo: +(base[1] - cima[1]).toFixed(0) };
  };
  T.stato = () => { const r = m.grafica.riflessi; return { attive: r.stato.attive.slice(), forza: [r.stato.canale.acqua.forza, r.stato.canale.strada.forza], disegni: r.stato.disegni, programmi: m.disegnatore.info.programs.length, massimo: r.preset.massimo, attivo: r.attivo }; };
  T.quota = lago ? lago.quota : null; T.canali = canali;
  return { lago: lago ? lago.quota : null, attivo: m.grafica.riflessi.attivo, massimo: m.grafica.riflessi.preset.massimo, k: m.post.altezza ? Math.max(1, m.post.altezza / 360) : 1, scala: m.grafica.riflessi.preset.scala || 1 };
});
// tolleranze per un'immagine alta 360 punti (Ultra disegna a piu' punti dello schermo); un punto della riflessione vale 1/scala punti
// quindi l'errore ammesso e' 2 punti piu' mezzo punto della riflessione (3 in Alta, 3,5 in Media)
const TOL = (2 + 0.5 / attesi.scala) * attesi.k, BUCHI = Math.ceil(attesi.k / attesi.scala) + 1;
console.log("qualita' " + qualita + ": lago a " + attesi.lago + " m, riflessi " + (attesi.attivo ? "accesi" : "spenti") + ", massimo " + attesi.massimo);
const P = (f, a) => pagina.evaluate(f, a);

// ---- 1. allineamento sul lago ----
await P(async (i) => { const T = __prova; T.condizioni(14, "sereno", 0); __mrw.vaiA(i.x, i.z); await T.fotogrammi(2); T.blocca(); T.liscia(true); }, PARTENZA);
const pose = [["bassa", 1.2, 0], ["media", 4, 0], ["alta", 14, 0], ["girata", 3, 0.35]];
const X = PARTENZA.x + 160, Z = PARTENZA.z + 60;
console.log("1. allineamento");
for (const [nome, h, gira] of pose) {
  const r = await P(async ([X, Z, h, gira]) => {
    const T = __prova, q = T.quota, y = q + h;
    T.posa([X, y, Z], [X + 30, q + 1.0 - h * 0.2, Z + 30 * (0.3 + gira)]);
    const a = T.palo(X + 18, q, Z + 9, 2.2, 0.16), b = T.palo(X + 45, q, Z + 14, 5, 0.4);
    await T.fotogrammi(8);
    const v = { vicino: T.misura(X + 18, q, Z + 9, 2.2), lontano: T.misura(X + 45, q, Z + 14, 5), stato: T.stato() };
    T.pali = [a, b];
    return v;
  }, [X, Z, h, gira]);
  if (attesi.attivo) for (const k of ["vicino", "lontano"]) controlla(r[k].errore !== null && Math.abs(r[k].errore) <= TOL && r[k].buchi <= 1 && Math.abs(r[k].scartoX) <= TOL / 2, `lago, telecamera ${nome}, palo ${k}: ${JSON.stringify(r[k])}`);
  await foto("lago_" + nome);
  await P(() => { for (const p of __prova.pali) __prova.togli(p); });
}
if (attesi.attivo) {
  // in movimento: 0,5 m e 0,6 gradi per fotogramma (a 60 FPS: 108 km/h e 36 gradi al secondo)
  const r = await P(async ([X, Z]) => {
    const T = __prova, q = T.quota, a = T.palo(X + 18, q, Z + 9, 2.2, 0.16), ris = [];
    let k = 0;
    T.muovi = () => { k++; T.posa([X - 8 + k * 0.5, q + 3, Z], [X - 8 + k * 0.5 + 30 * Math.cos(0.2 + k * 0.0105), q + 0.5, Z + 30 * Math.sin(0.2 + k * 0.0105)]); };
    await T.fotogrammi(4);
    for (let i = 0; i < 8; i++) { await T.fotogrammi(1); ris.push(T.misura(X + 18, q, Z + 9, 2.2)); }
    T.muovi = null; T.togli(a);
    return ris;
  }, [X, Z]);
  controlla(r.every((v) => v.errore !== null && Math.abs(v.errore) <= TOL && v.buchi <= 1 && Math.abs(v.scartoX) <= TOL / 2), "lago, telecamera in movimento, errori in punti: " + JSON.stringify(r.map((v) => [v.errore, v.scartoX, v.buchi])));

  // strada bagnata + lago insieme (con "alterna" ogni riflessione e' vecchia di un fotogramma una volta su due)
  const s = await P(async () => {
    const T = __prova, m = __mrw, mt = m.moto, A = mt.angolo, d = [-Math.sin(A), -Math.cos(A)];
    T.condizioni(14, "pioggia_leggera", 1);
    const pos = (av, lato = 1.7) => [mt.x + d[0] * av - d[1] * lato, mt.z + d[1] * av + d[0] * lato];
    const { stradaSotto } = await import("./src/strade.js");
    const [px, pz] = pos(5), sotto = stradaSotto(m.strade, px, pz, mt.y), y = sotto ? sotto.y : mt.y;
    // il riflesso giusto e' quello della strada vera sotto il palo, non quello del piano locale (che ne e' una media): pendenza qui
    const THREE = await import("three"), qui = (dx, dz) => { const v = stradaSotto(m.strade, px + dx, pz + dz, y); return v ? v.y : y; };
    const normale = new THREE.Vector3(-(qui(1.5, 0) - qui(-1.5, 0)) / 3, 1, -(qui(0, 1.5) - qui(0, -1.5)) / 3).normalize();
    const pianoVero = new THREE.Plane().setFromNormalAndCoplanarPoint(normale, new THREE.Vector3(px, y, pz));
    const palo = T.palo(px, y, pz, 1.3, 0.12), ris = [];
    let k = 0;
    T.muovi = () => { k++; const [cx, cz] = pos(-6 + (k % 40) * 0.15), [gx, gz] = pos(10); T.posa([cx, mt.y + 2.2, cz], [gx + 0.1 * (k % 40), mt.y + 0.6, gz]); };
    await T.fotogrammi(12);
    for (let i = 0; i < 6; i++) { await T.fotogrammi(1); ris.push(T.misura(px, y, pz, 1.3, pianoVero, 1.25)); }
    T.muovi = null; T.palStrada = palo;
    return { ris, stato: T.stato() };
  });
  controlla(s.ris.every((v) => v.trovato !== null && Math.abs(v.scartoX) <= TOL && v.buchi <= BUCHI), "strada bagnata, telecamera in movimento [scarto x, buchi]: " + JSON.stringify(s.ris.map((v) => [v.scartoX, v.buchi])) + " attive " + s.stato.attive);
  await foto("strada_palo");
  await P(() => __prova.togli(__prova.palStrada));
}

// ---- 2-4. accendi e spegni, con telecamera verso il lago, verso le case, con strada asciutta e bagnata ----
console.log("2-4. accensioni, ricorsione, programmi");
const giro = await P(async ([X, Z]) => {
  const T = __prova, q = T.quota, ris = [], m = __mrw, mt = m.moto;
  T.liscia(false);
  const viste = { lago: [[X, q + 3, Z], [X + 30, q, Z + 10]], cielo: [[X, q + 3, Z], [X + 30, q + 60, Z + 10]], strada: [[mt.x + 6, mt.y + 2.5, mt.z + 3], [mt.x - 6, mt.y, mt.z - 3]] };
  let prog = 0;
  for (let g = 0; g < 3; g++) for (const [nome, v] of Object.entries(viste)) for (const b of [0, 1]) {
    T.condizioni(14, b ? "pioggia_leggera" : "sereno", b);
    T.posa(v[0], v[1]);
    await T.fotogrammi(9);
    const s = T.stato();
    if (g === 0) prog = Math.max(prog, s.programmi);
    ris.push({ g, vista: nome, bagnato: b, attive: s.attive, programmi: s.programmi });
  }
  return { ris, prog, spia: T.spia, massimo: T.stato().massimo };
}, [X, Z]);
for (const v of giro.ris.filter((v) => v.g === 2)) console.log(`     ${v.vista}, ${v.bagnato ? "bagnato" : "asciutto"}: ${v.attive.join(" + ") || "nessuna riflessione"} (${v.programmi} programmi)`);
controlla(giro.ris.every((v) => v.attive.length <= giro.massimo), "mai piu' di " + giro.massimo + " riflessioni insieme");
controlla(giro.ris.filter((v) => v.g > 0).every((v) => v.programmi === giro.prog), "programmi stabili dopo il primo giro: " + giro.prog);
controlla(giro.spia.ricorsioni === 0 && giro.spia.acquaNeiRiflessi === 0, "nessuna ricorsione: " + JSON.stringify(giro.spia));
if (attesi.attivo) {
  controlla(giro.ris.some((v) => v.attive.includes("acqua")) && giro.ris.some((v) => v.attive.includes("strada")), "acqua e strada si accendono");
  controlla(giro.ris.filter((v) => v.vista === "cielo" && !v.bagnato).every((v) => v.attive.length === 0), "nessuna riflessione se l'acqua non e' inquadrata e la strada e' asciutta");
} else controlla(giro.ris.every((v) => v.attive.length === 0) && giro.spia.disegni === 0, "riflessi spenti: nessun disegno in piu'");
// in profondita' in galleria (con la strada "bagnata" apposta)
const galleria = await P(async () => {
  const T = __prova, m = __mrw;
  m.vaiA(777, -973);
  m.moto.velocita = 0;
  T.condizioni(12.5, "pioggia_intensa", 1);
  const d = [-Math.sin(m.moto.angolo), -Math.cos(m.moto.angolo)];
  T.muovi = () => T.posa([m.moto.x - d[0] * 6, m.moto.y + 2.2, m.moto.z - d[1] * 6], [m.moto.x + d[0] * 4, m.moto.y + 1.2, m.moto.z + d[1] * 4]);
  await T.fotogrammi(45);
  const n = T.spia.disegni; await T.fotogrammi(4); T.muovi = null;
  return { profondo: m.grafica.gallerie.profondo, attive: T.stato().attive, disegni: T.spia.disegni - n };
});
controlla(galleria.attive.length === 0 && galleria.disegni === 0, "in galleria nessuna riflessione: " + JSON.stringify(galleria));

// ---- 5. costo ----
if (attesi.attivo && process.env.TEMPI !== "0") {
  console.log("5. costo del passaggio (mediana di 20 fotogrammi, grafica software)");
  for (const [nome, ora, meteo, b] of [["lago", 14, "sereno", 0], ["strada", 16, "pioggia_leggera", 1], ["lago + strada", 16, "pioggia_leggera", 1], ["diga", 10, "sereno", 0], ["autostrada nel bosco", 16, "pioggia_intensa", 1]]) {
    const r = await P(async ([i, X, Z, nome, ora, meteo, b]) => {
      const T = __prova, m = __mrw, mt = m.moto; if (nome === "diga") m.vaiA(4800, -3100); else if (nome === "autostrada nel bosco") m.vaiA(5756, -381); else m.vaiA(i.x, i.z); mt.velocita = 0; T.condizioni(ora, meteo, b);
      if (nome === "lago") T.posa([X - 130, T.quota + 5, Z - 40], [X - 100, T.quota, Z - 100]);
      else if (nome === "diga") { const a = mt.angolo + Math.PI / 3; T.posa([mt.x + Math.sin(a) * 14, mt.y + 6, mt.z + Math.cos(a) * 14], [mt.x - Math.sin(mt.angolo) * 30, mt.y, mt.z - Math.cos(mt.angolo) * 30]); }      // come diga_verzasca
      else if (nome === "autostrada nel bosco") { const a = mt.angolo + Math.PI / 15; T.posa([mt.x + Math.sin(a) * 9, mt.y + 2.6, mt.z + Math.cos(a) * 9], [mt.x - Math.sin(mt.angolo) * 25, mt.y + 1.2, mt.z - Math.cos(mt.angolo) * 25]); }      // come a13_pioggia
      else if (nome === "strada") T.posa([mt.x + 7, mt.y + 2.8, mt.z + 2], [mt.x - 10, mt.y, mt.z - 4]);
      else T.posa([mt.x - 9, mt.y + 3.2, mt.z - 7], [mt.x + 40, mt.y - 1.5, mt.z + 6]);
      await T.fotogrammi(14);
      // in ogni fotogramma si aspetta la scheda video dopo il passaggio delle riflessioni e dopo il resto: i due tempi sono
      // presi nello stesso momento, quindi il rapporto vale anche se la macchina e' carica
      const gl = m.disegnatore.getContext(), px = new Uint8Array(4), attendi = () => gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
      const agg = m.grafica.riflessi.aggiorna, dis = m.post.disegna, t = [];
      let a = 0, c = 0;
      m.grafica.riflessi.aggiorna = function (stato) { m.disegnatore.setRenderTarget(null); attendi(); a = performance.now(); agg.call(this, stato); m.disegnatore.setRenderTarget(null); attendi(); c = performance.now(); };
      m.post.disegna = function () { const v = dis.apply(this, arguments); m.disegnatore.setRenderTarget(null); attendi(); t.push([c - a, performance.now() - c]); return v; };
      await T.fotogrammi(22);
      m.grafica.riflessi.aggiorna = agg; m.post.disegna = dis;
      const med = (v) => { v.sort((x, y) => x - y); return v[v.length >> 1]; };
      t.splice(0, 2);
      return { attive: T.stato().attive, passaggio: med(t.map((v) => v[0])), resto: med(t.map((v) => v[1])), rapporto: med(t.map((v) => v[0] / v[1])), disegni: T.stato().disegni };
    }, [PARTENZA, X, Z, nome, ora, meteo, b]);
    console.log(`     ${nome}: attive ${r.attive.join(" + ") || "nessuna"}; passaggio ${r.passaggio.toFixed(0)} ms, resto del fotogramma ${r.resto.toFixed(0)} ms: +${(r.rapporto * 100).toFixed(0)}%; ` + r.attive.map((a) => `${a}: ${r.disegni[a].chiamate} disegni, ${Math.round(r.disegni[a].triangoli / 1000)}k triangoli`).join("; "));
    if (qualita === "alta") controlla(r.rapporto <= 0.12, `${nome}: passaggio entro il 10% del fotogramma (12% con il rumore della misura)`);
    await foto("costo_" + nome.replace(/[ +]+/g, "_"));
  }
}
controlla(errori.length === 0, "console pulita" + (errori.length ? ": " + JSON.stringify([...new Set(errori)].slice(0, 5)) : ""));
await browser.close(); server.close();
console.log(guasti.length ? "GUASTI: " + guasti.length : "Tutto a posto.");
process.exit(guasti.length ? 1 : 0);
