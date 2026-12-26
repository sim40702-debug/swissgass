// Controllo della stazione di Locarno (senza browser, pochi secondi):
//   1) i binari sono lisci e hanno lo scartamento giusto; 2) i vecchi binari storti non si disegnano piu';
//   3) marciapiedi, ripiano e scalinata sono alle quote misurate; 4) edificio, treni e colonne fermano, il marciapiede e' libero;
//   5) quello che si vede sta dove deve stare e non pesa troppo.
//   node tools/anteprima_prova/prova_stazione.mjs
// Servono i dati della regione R_2696_1106 in anteprima/dati. Esce con codice 1 se un controllo non passa.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const radice = path.resolve(import.meta.dirname, "../../anteprima");
globalThis.fetch = async function (url) {
  const f = path.join(radice, url), ok = fs.existsSync(f);
  return {
    ok: ok, text: async () => "manca " + url,
    json: async () => { const d = JSON.parse(fs.readFileSync(f, "utf8")); return d; },
    arrayBuffer: async () => { const b = fs.readFileSync(f); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); }
  };
};
// una "tela" finta: le texture non servono, le forme si'
const contesto = new Proxy({}, { get: (_, k) => k === "createRadialGradient" || k === "createLinearGradient" ? () => ({ addColorStop() {} }) : k === "getImageData" || k === "createImageData" ? (a, b, c, d) => ({ data: new Uint8ClampedArray((c || a) * (d || b) * 4), width: c || a, height: d || b }) : k === "measureText" ? () => ({ width: 10 }) : () => {}, set: () => true });
globalThis.document = { createElement: () => ({ width: 1, height: 1, style: {}, getContext: () => contesto }) };
const modulo = (nome) => import(pathToFileURL(path.join(radice, "src", nome)).href);
const L = await modulo("locarno.js"), D = await modulo("locarno_disegno.js"), S = await modulo("strade.js"), E = await modulo("edifici.js"), T = await modulo("terreno.js"), St = await modulo("stazione.js"), Tr = await modulo("trasporti.js");
const THREE = await import(pathToFileURL(path.join(radice, "node_modules/three/build/three.module.js")).href);

let falliti = 0;
function controlla(nome, ok, testo) {
  console.log((ok ? "OK       " : "FALLITO  ") + nome + ": " + testo);
  if (!ok) falliti++;
}

const loc = await L.caricaLocarno();
if (loc === null || !loc.stazione) { console.log("FALLITO  mancano i dati di Locarno in anteprima/dati"); process.exit(1); }
const st = loc.stazione, terreno = await T.caricaTerreno(), strade = await S.caricaStrade(loc);
S.adattaTerreno(terreno, strade);
const edifici = await E.caricaEdifici();
E.pulisciEdifici(edifici, strade);

// 1) angolo massimo tra due pezzi di rotaia lunghi 3 m, e pendenza
function angoli(p) {
  let peggio = 0;
  for (let i = 3; i + 3 < p.length; i += 3) {
    const a = Math.atan2(p[i + 2] - p[i - 1], p[i] - p[i - 3]), b = Math.atan2(p[i + 5] - p[i + 2], p[i + 3] - p[i]);
    peggio = Math.max(peggio, Math.abs(Math.atan2(Math.sin(b - a), Math.cos(b - a))));
  }
  return peggio * 180 / Math.PI;
}
let storto = 0, ripido = 0, metri = 0;
for (const b of Object.values(st.binari)) {
  const p = [];
  for (let s = 0; s <= b.lungo; s += 3) { const q = St.sulBinario(b, s); p.push(q[0], q[1], q[2]); }
  storto = Math.max(storto, angoli(p)); metri += b.lungo;
  for (let i = 3; i < p.length; i += 3) ripido = Math.max(ripido, Math.abs(p[i + 1] - p[i - 2]) / 3);
}
controlla("binari lisci", storto < 1.5 && ripido < 0.03, `${Object.keys(st.binari).length} binari, ${metri.toFixed(0)} m: svolta massima ${storto.toFixed(2)} gradi ogni 3 m, pendenza massima ${(ripido * 100).toFixed(1)} %`);

// 2) binari di OpenStreetMap nella stazione: sostituiti; gli altri restano, raddrizzati di pochi centimetri
const dati = JSON.parse(fs.readFileSync(path.join(radice, "dati/ferrovie.json"), "utf8"));
const rete = Array.isArray(dati) ? dati : dati.ferrovie || dati.lista;
const vecchi = rete.filter((f) => f.t === "rail" && St.binarioDellaStazione(st, f.p));
// (i binari di scambio che si staccano verso est restano: conta come doppione solo chi corre SOPRA uno dei nostri)
const accanto = function (x, z) {
  for (const b of Object.values(st.binari)) for (let k = 0; k + 5 < b.p.length; k += 3) {
    const q = b.p, bx = q[k + 3] - q[k], bz = q[k + 5] - q[k + 2], t = Math.min(1, Math.max(0, ((x - q[k]) * bx + (z - q[k + 2]) * bz) / (bx * bx + bz * bz || 1)));
    if (Math.hypot(q[k] + bx * t - x, q[k + 2] + bz * t - z) < 1) return true;
  }
  return false;
};
const doppi = rete.filter((f) => f.t === "rail" && !f.g && !vecchi.includes(f) && f.p.filter((v, i) => i % 3 === 0 && accanto(v, f.p[i + 2])).length > f.p.length / 3 * 0.6);
controlla("binari vecchi", vecchi.length > 0 && doppi.length === 0, `${vecchi.length} pezzi storti tolti, ${doppi.length} rimasti sotto quelli nuovi`);

// 3) quote (telaio dell'edificio: u verso est, v verso i binari)
const quota = (x, z, y) => { const q = S.stradaSotto(strade, x, z, y); return q ? q.y : NaN; };
const [rx, rz] = St.telaio(st, 0, -1.5), [px, pz] = St.telaio(st, 0, -8);
const ripiano = quota(rx, rz, 205), piazza = quota(px, pz, 204);
controlla("ripiano e piazza", Math.abs(ripiano - 204.82) < 0.05 && ripiano - piazza > 0.5 && ripiano - piazza < 1.1, `ripiano a ${ripiano.toFixed(2)} m, piazza ${(ripiano - piazza).toFixed(2)} m piu' in basso`);
let scale = 0, y0 = piazza;
for (let v = -8; v <= -1.5; v += 0.1) { const [x, z] = St.telaio(st, 0, v), y = quota(x, z, y0); scale = Math.max(scale, Math.abs(y - y0)); y0 = y; }
controlla("scalinata", scale < 0.1, `salendo dalla piazza al massimo ${(scale * 100).toFixed(0)} cm ogni 10 cm`);
const alti = [];
for (const [n, lato, x0, x1] of [["1", 1, 1220, 1430], ["2", -1, 1225, 1440], ["3", 1, 1245, 1440]]) for (let x = x0; x < x1; x += 5) {
  const b = st.binari[n], q = St.sulBinario(b, St.metriDaX(b, x + st.dx)), y = quota(q[0] - q[4] * 2.4 * lato, q[2] + q[3] * 2.4 * lato, q[1] + 0.6);
  alti.push(y - q[1]);
}
controlla("marciapiedi", alti.every((v) => v > 0.25 && v < 0.85), `${alti.length} punti lungo i binari 1, 2 e 3: da ${Math.min(...alti).toFixed(2)} a ${Math.max(...alti).toFixed(2)} m sopra il letto`);

// 4) urti
const [ex, ez] = St.telaio(st, 0, 8), c = st.arredo.colonne[5], t = st.arredo.treni[2];
const fermano = E.dentroEdificio(edifici, ex, ez, 206) && E.dentroEdificio(edifici, c.x, c.z, c.y0 + 0.5) && E.dentroEdificio(edifici, t.x, t.z, t.y + 1);
controlla("urti", fermano === true, "edificio, colonna e treno fermano la moto");
let libero = 0, prove = 0;
for (let x = 1240; x < 1430; x += 1) { const b = st.binari["1"], q = St.sulBinario(b, St.metriDaX(b, x + st.dx)); prove++; if (!E.dentroEdificio(edifici, q[0] - q[4] * 4.1, q[2] + q[3] * 4.1, q[1] + 1)) libero++; }
controlla("marciapiede 1 libero", libero === prove, `${libero} punti su ${prove}`);

// 5) il disegno
const scena = new THREE.Scene();
D.aggiungiLocarno(scena, terreno, strade, null);
let triangoli = 0, rotti = 0;
const mesh = [];
for (const g of [st.disegno.grandi, st.disegno.fini]) g.traverse((o) => { if (o.isMesh) mesh.push(o); });
for (const m of mesh) {
  const p = m.geometry.attributes.position, n = (m.geometry.index ? m.geometry.index.count : p.count) / 3 * (m.isInstancedMesh ? m.count : 1);
  triangoli += n;
  for (let i = 0; i < p.array.length; i++) if (!Number.isFinite(p.array[i])) rotti++;
}
controlla("modello", rotti === 0 && triangoli < 400000, `${mesh.length} mesh, ${Math.round(triangoli / 1000)} mila triangoli, ${rotti} coordinate rotte`);
console.log(falliti === 0 ? "Tutto a posto." : falliti + " controlli falliti");
process.exit(falliti === 0 ? 0 : 1);
