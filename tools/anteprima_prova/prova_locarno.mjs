// Controllo del dettaglio reale di Locarno (senza browser, circa un minuto):
//   1) le altre regioni non caricano niente; 2) quote delle strade contro il modello del terreno swisstopo;
//   3) quello che si VEDE (piazze, strade, marciapiedi, vie pedonali) e' dove le ruote appoggiano, senza terreno che spunta;
//   4) niente scalini entrando e uscendo dalle piazze; 5) sotto i portici si passa; 6) la presa cambia con il fondo.
//   node tools/anteprima_prova/prova_locarno.mjs
// Servono i dati della regione R_2696_1106 in anteprima/dati. Esce con codice 1 se un controllo non passa.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const radice = path.resolve(import.meta.dirname, "../../anteprima");
let centroFinto = null;
const letti = [];
globalThis.fetch = async function (url) {
  letti.push(url);
  const f = path.join(radice, url), ok = fs.existsSync(f);
  return {
    ok: ok, text: async () => "manca " + url,
    json: async () => { const d = JSON.parse(fs.readFileSync(f, "utf8")); if (centroFinto && url.endsWith("terreno.json")) d.centro_lv95 = centroFinto; return d; },
    arrayBuffer: async () => { const b = fs.readFileSync(f); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); }
  };
};
// una "tela" finta: le texture non servono, le forme si'
const contesto = new Proxy({}, { get: (_, k) => k === "createRadialGradient" || k === "createLinearGradient" ? () => ({ addColorStop() {} }) : k === "getImageData" || k === "createImageData" ? (a, b, c, d) => ({ data: new Uint8ClampedArray((c || a) * (d || b) * 4), width: c || a, height: d || b }) : k === "measureText" ? () => ({ width: 10 }) : () => {}, set: () => true });
globalThis.document = { createElement: () => ({ width: 1, height: 1, style: {}, getContext: () => contesto }) };
const modulo = (nome) => import(pathToFileURL(path.join(radice, "src", nome)).href);
const L = await modulo("locarno.js"), D = await modulo("locarno_disegno.js"), S = await modulo("strade.js"), E = await modulo("edifici.js"), T = await modulo("terreno.js"), M = await modulo("moto.js"), Lu = await modulo("luoghi.js");
const THREE = await import(pathToFileURL(path.join(radice, "node_modules/three/build/three.module.js")).href);

let falliti = 0;
function controlla(nome, ok, testo) {
  console.log((ok ? "OK       " : "FALLITO  ") + nome + ": " + testo);
  if (!ok) falliti++;
}
const percento = (l, soglia) => (100 * l.filter((v) => Math.abs(v) > soglia).length / l.length).toFixed(1) + " %";
const quantile = (l, q) => l.length === 0 ? 0 : l.slice().sort((a, b) => a - b)[Math.min(l.length - 1, Math.floor(l.length * q))];

// 1) una regione senza Locarno
centroFinto = [2716000, 1090000];
controlla("altre regioni", await L.caricaLocarno() === null && !letti.includes("locarno/locarno.json"), "nessun file letto, nessun dettaglio");
centroFinto = null;

// 2) quote delle strade: stesse posizioni, con e senza dettaglio
const loc = await L.caricaLocarno();
if (loc === null) { console.log("FALLITO  mancano i dati di Locarno in anteprima/dati"); process.exit(1); }
const vere = new Map(loc.quote);
const terreno = await T.caricaTerreno();
const strade = await S.caricaStrade(loc);
const senza = await S.caricaStrade();
function scarti(lista) {
  const ris = [];
  for (const s of lista) for (let i = 0; i < s.p.length; i += 3) {
    if (s.g || s.b || L.pesoLocarno(loc, s.p[i], s.p[i + 2]) < 0.99) continue;
    const y = vere.get(Math.round(s.p[i] * 10) + "," + Math.round(s.p[i + 2] * 10));
    if (y !== undefined && Math.abs(y - s.p[i + 1]) < 3) ris.push(s.p[i + 1] - y);
  }
  return ris;
}
const prima = scarti(senza.lista), dopo = scarti(strade.lista);
const m95 = (l) => quantile(l.map(Math.abs), 0.95);
controlla("quote strade", m95(dopo) < 0.5 && m95(dopo) < m95(prima) * 0.6, `oltre 0.5 m dal vero: prima ${percento(prima, 0.5)}, adesso ${percento(dopo, 0.5)}; 95 % entro ${m95(prima).toFixed(2)} m prima, ${m95(dopo).toFixed(2)} m adesso (${dopo.length} punti)`);
let fuori = 0;
for (let k = 0; k < senza.lista.length; k++) {
  const a = senza.lista[k].p, b = strade.lista[k].p;
  let lontana = a.length === b.length;
  for (let i = 0; i < a.length && lontana; i += 3) if (Math.hypot(Math.max(loc.rettangolo[0] - a[i], 0, a[i] - loc.rettangolo[1]), Math.max(loc.rettangolo[2] - a[i + 2], 0, a[i + 2] - loc.rettangolo[3])) < 300) lontana = false;
  if (lontana) for (let i = 1; i < a.length; i += 3) fuori = Math.max(fuori, Math.abs(a[i] - b[i]));
}
controlla("fuori dal perimetro", fuori < 0.05, `oltre 300 m dal perimetro le quote delle strade cambiano al massimo di ${(fuori * 100).toFixed(1)} cm`);

// 3) il disegno vero (le stesse mesh del gioco) contro l'appoggio delle ruote
S.adattaTerreno(terreno, strade);
const edifici = await E.caricaEdifici();
const quantiPrima = edifici.lista.filter((e) => L.pesoLocarno(loc, e.p[0], e.p[1]) > 0).length;
E.pulisciEdifici(edifici, strade);
const quantiDopo = edifici.lista.filter((e) => L.pesoLocarno(loc, e.p[0], e.p[1]) > 0).length - loc.torri.length;
controlla("edifici", quantiDopo > quantiPrima - 25, `${quantiPrima} nei dati + ${loc.nuovi.length} mancanti, ${quantiPrima + loc.nuovi.length - quantiDopo} tolti perche' sull'asfalto`);
const scena = new THREE.Scene();
E.aggiungiEdifici(edifici, scena, { luoghi: Lu.creaLuoghi(JSON.parse(fs.readFileSync(path.join(radice, "dati/dettagli.json"))).localita || []), strade: strade, terreno: terreno, notte: { value: 0 } });
S.aggiungiStrade(strade, scena, terreno, { edifici: edifici });
D.aggiungiLocarno(scena, terreno, strade, null);
S.preparaStradeVicine(strade, 1000, -150, 900);
const griglia = new Map();
scena.updateMatrixWorld(true);
const pianiVisti = [];
for (const pezzo of strade.disegno.pezzi) if (pezzo.gruppo) for (const m of pezzo.gruppo.children) if (!m.isInstancedMesh && m.material.map) pianiVisti.push(m);
for (const m of loc.disegno.suoli.children) pianiVisti.push(m);
for (const m of pianiVisti) {
  const q = m.geometry.attributes.position.array, ind = m.geometry.index.array;
  for (let k = 0; k < ind.length; k += 3) {
    const t = [ind[k] * 3, ind[k + 1] * 3, ind[k + 2] * 3].map((a) => [q[a], q[a + 1], q[a + 2]]);
    const den = (t[1][2] - t[2][2]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][2] - t[2][2]);
    // solo superfici quasi piane (muri, cordoli e scarpatine no) dentro il rettangolo di Locarno
    const n = new THREE.Vector3().subVectors(new THREE.Vector3(...t[1]), new THREE.Vector3(...t[0])).cross(new THREE.Vector3().subVectors(new THREE.Vector3(...t[2]), new THREE.Vector3(...t[0]))).normalize();
    if (Math.abs(den) < 1e-5 || Math.abs(n.y) < 0.85 || L.pesoLocarno(loc, t[0][0], t[0][2]) === 0) continue;
    for (let cx = Math.floor(Math.min(t[0][0], t[1][0], t[2][0]) / 5); cx <= Math.floor(Math.max(t[0][0], t[1][0], t[2][0]) / 5); cx++) for (let cz = Math.floor(Math.min(t[0][2], t[1][2], t[2][2]) / 5); cz <= Math.floor(Math.max(t[0][2], t[1][2], t[2][2]) / 5); cz++) {
      const c = cx + "," + cz; if (!griglia.has(c)) griglia.set(c, []); griglia.get(c).push([t, den]);
    }
  }
}
function visto(x, z, y) {      // la superficie disegnata piu' alta vicino alla quota y
  let alto = null;
  for (const [t, den] of griglia.get(Math.floor(x / 5) + "," + Math.floor(z / 5)) || []) {
    const a = ((t[1][2] - t[2][2]) * (x - t[2][0]) + (t[2][0] - t[1][0]) * (z - t[2][2])) / den, b = ((t[2][2] - t[0][2]) * (x - t[2][0]) + (t[0][0] - t[2][0]) * (z - t[2][2])) / den;
    if (a < 0 || b < 0 || a + b > 1) continue;
    const h = a * t[0][1] + b * t[1][1] + (1 - a - b) * t[2][1];
    if (Math.abs(h - y) < 1.5 && (alto === null || h > alto)) alto = h;
  }
  return alto;
}
const gruppi = {};
const metti = (nome, x, z, y0) => {
  const s = S.stradaSotto(strade, x, z, y0);
  if (s === null || s.galleria || s.ponte) return;
  const v = visto(x, z, s.y);
  const g = gruppi[nome] || (gruppi[nome] = { scarto: [], terra: [], vuoti: 0 });
  if (v === null) { g.vuoti++; if (process.env.DBG) console.log("vuoto", nome, x.toFixed(1), z.toFixed(1), s.y.toFixed(2), s.nome, s.superficie); return; }
  if (process.env.DBG && Math.abs(v - s.y) > 0.06) console.log("scarto", nome, x.toFixed(1), z.toFixed(1), (v - s.y).toFixed(2), s.nome, s.superficie);
  g.scarto.push(v - s.y);
  g.terra.push(T.quotaTerreno(terreno, x, z) - v);
};
let caso = 1;
const rnd = () => (caso = (caso * 16807) % 2147483647) / 2147483647;
for (const area of loc.aree) for (let k = 0; k < area.i.length; k += 3) {
  const [a, b, c] = [area.i[k] * 3, area.i[k + 1] * 3, area.i[k + 2] * 3], v = area.v;
  metti("piazze", (v[a] + v[b] + v[c]) / 3, (v[a + 2] + v[b + 2] + v[c + 2]) / 3, v[a + 1]);
}
for (const [nome, lista] of [["vie pedonali", loc.pedonali], ["strade", strade.lista]]) for (const s of lista) for (let i = 0; i + 5 < s.p.length; i += 3) {
  const p = s.p;
  if (s.g || s.b || s.riemp || Math.hypot(p[i] - 1000, p[i + 2] + 150) > 850 || L.pesoLocarno(loc, p[i], p[i + 2]) < 0.99) continue;
  const t = rnd(), l = Math.hypot(p[i + 3] - p[i], p[i + 5] - p[i + 2]) || 1, w = S.larghezzaIn(s, i / 3);
  for (const f of [-0.35, 0, 0.35]) metti(nome, p[i] + (p[i + 3] - p[i]) * t - (p[i + 5] - p[i + 2]) / l * w * f, p[i + 2] + (p[i + 5] - p[i + 2]) * t + (p[i + 3] - p[i]) / l * w * f, p[i + 1]);
  if (nome === "strade") for (const lato of [-1, 1]) {
    const x = p[i] - (p[i + 5] - p[i + 2]) / l * lato * (w / 2 + 0.8), z = p[i + 2] + (p[i + 3] - p[i]) / l * lato * (w / 2 + 0.8);
    if (L.marciapiedeSotto(loc, x, z, p[i + 1]) !== null) metti("marciapiedi", x, z, p[i + 1]);
  }
}
for (const [nome, g] of Object.entries(gruppi)) {
  const oltre = g.scarto.filter((v) => Math.abs(v) > 0.06).length / g.scarto.length, sopra = g.terra.filter((v) => v > 0).length;
  controlla("visuale " + nome, oltre < 0.02 && sopra === 0 && g.vuoti < g.scarto.length * 0.01, `${g.scarto.length} punti, 99 % entro ${(100 * quantile(g.scarto.map(Math.abs), 0.99)).toFixed(1)} cm dalle ruote, oltre 6 cm ${(100 * oltre).toFixed(2)} %, terreno che spunta ${sopra}, buchi ${g.vuoti}`);
}

// 4) guidando lungo ogni strada e via pedonale: salto di quota sotto le ruote ogni 25 cm
function guida(rete, lista) {
  const r = { metri: 0, salti: 0, peggio: 0, dove: "" };
  for (const s of lista) {
    if (s.g || s.b || s.riemp) continue;
    let y = null;
    for (let i = 0; i + 5 < s.p.length; i += 3) {
      const p = s.p, l = Math.hypot(p[i + 3] - p[i], p[i + 5] - p[i + 2]), n = Math.max(1, Math.ceil(l / 0.25));
      if (L.pesoLocarno(loc, p[i], p[i + 2]) === 0) { y = null; continue; }
      for (let k = 0; k < n; k++) {
        const t = k / n, x = p[i] + (p[i + 3] - p[i]) * t, z = p[i + 2] + (p[i + 5] - p[i + 2]) * t;
        const q = S.stradaSotto(rete, x, z, y === null ? p[i + 1] : y);
        if (q === null) { y = null; continue; }
        r.metri += 0.25;
        const salto = y === null ? 0 : Math.abs(q.y - y);
        if (salto > 0.08 + 0.25 * 0.25) { r.salti++; if (process.env.DBG && rete === strade) console.log("salto", x.toFixed(1), z.toFixed(1), salto.toFixed(2), s.n, q.nome, q.superficie); }
        if (salto > r.peggio) { r.peggio = salto; r.dove = `${s.n || s.t || "via pedonale"} (${x.toFixed(0)}, ${z.toFixed(0)})`; }
        y = q.y;
      }
    }
  }
  return r;
}
const g0 = guida(senza, senza.lista), g1 = guida(strade, strade.lista.concat(loc.pedonali));
controlla("scalini guidando", g1.salti < g1.metri / 1000 && g1.salti < g0.salti * 0.05, `salti oltre 14 cm (un cordolo e' 12): prima ${g0.salti} in ${(g0.metri / 1000).toFixed(1)} km, adesso ${g1.salti} in ${(g1.metri / 1000).toFixed(1)} km; il peggiore ${(g1.peggio * 100).toFixed(0)} cm: ${g1.dove}`);

// 5) portici: in mezzo alla campata si passa, il pilastro e la parete in fondo fermano
let passa = 0, ferma = 0, lati = 0;
for (const e of edifici.lista) for (const q of e.portici || []) {
  lati++;
  const p = e.p, n = p.length / 2, j = (q.lato + 1) % n, ax = p[q.lato * 2], az = p[q.lato * 2 + 1], bx = p[j * 2], bz = p[j * 2 + 1];
  const l = Math.hypot(bx - ax, bz - az), campate = Math.max(1, Math.round(l / L.PORTICO.campata)), k = Math.floor(campate / 2);
  let nx = (bz - az) / l, nz = -(bx - ax) / l;
  if (nx + nz > 0) { nx = -nx; nz = -nz; }      // verso l'interno: via dalla piazza
  const in_ = (s, d) => E.dentroEdificio(edifici, ax + (bx - ax) * s / l + nx * d, az + (bz - az) * s / l + nz * d, q.y + 0.5);
  if (!in_((k + 0.5) * l / campate, 0.35) && !in_((k + 0.5) * l / campate, 2)) passa++;
  if (campate < 2 || in_(Math.max(k, 1) * l / campate, 0.35)) ferma++;
}
controlla("portici", lati >= 10 && passa === lati && ferma === lati, `${lati} lati, liberi ${passa}, con pilastri solidi ${ferma}`);

// 6) fisica: spazio di frenata da 50 km/h e raggio in curva su ogni fondo (moto vera, suolo finto e piano)
const moto = M.creaMoto(scena, "sm690");
const prove = {};
for (const fondo of ["asfalto", "marciapiede", "porfido", "ciottoli", "ghiaia"]) {
  const suolo = { lista: [], griglia: new Map(), grado: [], locarno: Object.assign({}, loc, { triangoli: new Map(), marciapiedi: new Map(), vie: new Map() }) };
  const v = { n: fondo, superficie: fondo, w: 4000, ww: [4000, 4000], p: [-2000, 500, 0, 2000, 500, 0], pontile: false };
  for (let cx = -30; cx <= 30; cx++) for (let cz = -30; cz <= 30; cz++) suolo.locarno.vie.set(cx * 100003 + cz, [[v, 0]]);
  const corri = (tasti, secondi) => { for (let k = 0; k < secondi * 60 && !(tasti.frenoDietro && moto.velocita < 0.6); k++) M.aggiornaMoto(moto, tasti, 1 / 60, terreno, suolo, null); };
  M.posizionaMoto(moto, 0, 500, 0, 0, -1); moto.velocita = 50 / 3.6;
  corri({ frenoDietro: true }, 15);      // solo il dietro: cosi' conta la gomma e non il ribaltamento
  const frenata = Math.hypot(moto.x, moto.z);
  M.posizionaMoto(moto, 0, 500, 0, 0, -1); moto.velocita = 50 / 3.6;
  let angolo = moto.angolo; corri({ su: true, sinistra: true }, 1); angolo = Math.abs(moto.angolo - angolo);
  prove[fondo] = { frenata: +frenata.toFixed(1), giro: +(angolo * 180 / Math.PI).toFixed(0), caduta: moto.caduta > 0 };
}
controlla("presa per fondo", prove.asfalto.frenata < prove.porfido.frenata && prove.porfido.frenata < prove.ciottoli.frenata && prove.ciottoli.frenata < prove.ghiaia.frenata && prove.ghiaia.giro < prove.asfalto.giro,
  Object.entries(prove).map(([k, v]) => `${k} ${v.frenata} m / ${v.giro} gradi`).join(", ") + " (freno dietro da 50 km/h / svolta in 1 s)");
process.exit(falliti > 0 ? 1 : 0);
