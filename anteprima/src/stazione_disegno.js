// La stazione di Locarno: il modello (dati, superfici e urti sono in stazione.js).
//
// Forme e proporzioni vengono dalle fotografie dell'edificio dopo il restauro del 2019, dalla foto aerea a 10 cm e
// dalle altezze di swissSURFACE3D: due torri con il cornicione a mensole, corpo centrale con cinque arcate, ali con la
// balaustra, tettoie d'acciaio, galleria sulla piazza, ingresso FART, linea aerea, treni, bus, magazzino merci.
// Tutto finisce in poche mesh (una per materiale): "grandi" si vede da lontano, "fini" solo da vicino.

import { vestiPBR, creaMaterialePBR } from "./grafica/pbr_libreria.js";
import { aggiungiDettaglio } from "./superfici.js";
import * as THREE from "three";
import { aggiungiMeteo } from "./meteo_shader.js";
import { liberaDopoCaricamento } from "./memoria.js";
import { quotaTerreno } from "./terreno.js";
import { piazzaSotto } from "./locarno.js";
import { EDIFICIO, telaio, sulBinario, metriDaX } from "./stazione.js";
import { concatena } from "./grafica/pbr_shader.js";
import { collegaEmissivo } from "./grafica/emissive_scala.js";
import { aggiungiLampade } from "./grafica/emissive.js";

const LIVREA = 0x5a5a5a;      // fiancate dipinte: non sono pannelli luminosi (vedi "tavola")

// --- Raccoglitore di facce (colore per vertice) -----------------------------------------------------------------------
const colori = new Map();
function tinta(hex) {
  let c = colori.get(hex);
  if (!c) { c = new THREE.Color(hex); colori.set(hex, c); }
  return c;
}
class Forma {
  constructor() { this.p = []; this.c = []; this.uv = []; }
  tri(a, b, c, col) {
    const k = tinta(col);
    for (const v of [a, b, c]) { this.p.push(v[0], v[1], v[2]); this.c.push(k.r, k.g, k.b); this.uv.push(0, 0); }
  }
  quad(a, b, c, d, col) { this.tri(a, b, c, col); this.tri(a, c, d, col); }
  // rettangolo con la texture: a = in basso a sinistra, b = in basso a destra, c, d sopra; r = [u0, v0, u1, v1]
  figura(a, b, c, d, r, col) {
    this.quad(a, b, c, d, col === undefined ? 0xffffff : col);
    const n = this.uv.length;
    [r[0], r[1], r[2], r[1], r[2], r[3], r[0], r[1], r[2], r[3], r[0], r[3]].forEach((v, i) => { this.uv[n - 12 + i] = v; });
  }
  // scatola: centro della base (x, y0, z), direzione (ux, uz), lungo, largo
  scatola(x, y0, y1, z, ux, uz, lungo, largo, col, sopra) {
    const l = lungo / 2, m = largo / 2;
    this.prisma([[-l, -m], [l, -m], [l, m], [-l, m]].flatMap((q) => [x + ux * q[0] - uz * q[1], z + uz * q[0] + ux * q[1]]), y0, y1, col, sopra);
  }
  // sbarra tra due punti qualsiasi (sezione quadrata)
  sbarra(a, b, lato, col, alto) {
    const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]).normalize();
    const s = Math.abs(d.y) > 0.95 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(-d.z, 0, d.x).normalize();
    const t = new THREE.Vector3().crossVectors(d, s).multiplyScalar((alto || lato) / 2);
    s.multiplyScalar(lato / 2);
    const g = (q, i, j) => [q[0] + s.x * i + t.x * j, q[1] + s.y * i + t.y * j, q[2] + s.z * i + t.z * j];
    const giro = [[1, 1], [1, -1], [-1, -1], [-1, 1]];
    for (let k = 0; k < 4; k++) { const [i, j] = giro[k], [m, n] = giro[(k + 1) % 4]; this.quad(g(a, i, j), g(b, i, j), g(b, m, n), g(a, m, n), col); }
    for (const q of [a, b]) this.quad(g(q, 1, 1), g(q, 1, -1), g(q, -1, -1), g(q, -1, 1), col);
  }
  // contorno [x, z, x, z...] alzato da y0 a y1; "sotto" = colore dell'intradosso
  prisma(p, y0, y1, lati, sopra, sotto) {
    const n = p.length / 2;
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      this.quad([p[i * 2], y0, p[i * 2 + 1]], [p[j * 2], y0, p[j * 2 + 1]], [p[j * 2], y1, p[j * 2 + 1]], [p[i * 2], y1, p[i * 2 + 1]], lati);
    }
    const punti = [];
    for (let i = 0; i < n; i++) punti.push(new THREE.Vector2(p[i * 2], p[i * 2 + 1]));
    for (const t of THREE.ShapeUtils.triangulateShape(punti, [])) {
      const g = (y) => t.map((k) => [punti[k].x, y, punti[k].y]);
      this.tri(...g(y1), sopra === undefined ? lati : sopra);
      if (sotto !== undefined) this.tri(...g(y0), sotto);
    }
  }
  tubo(x, y0, y1, z, r0, r1, col, lati) {
    const n = lati || 8;
    for (let k = 0; k < n; k++) {
      const a = k / n * Math.PI * 2, b = (k + 1) / n * Math.PI * 2;
      const q = (r, w, y) => [x + Math.cos(w) * r, y, z + Math.sin(w) * r];
      this.quad(q(r0, a, y0), q(r0, b, y0), q(r1, b, y1), q(r1, a, y1), col);
      this.tri([x, y1, z], q(r1, a, y1), q(r1, b, y1), col);
    }
  }
  mesh(materiale, ombra) {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(this.p, 3));
    g.setAttribute("color", new THREE.Float32BufferAttribute(this.c, 3));
    if (materiale.map) g.setAttribute("uv", new THREE.Float32BufferAttribute(this.uv, 2));
    g.computeVertexNormals();
    g.computeBoundingSphere();
    liberaDopoCaricamento(g);
    const m = new THREE.Mesh(g, materiale);
    m.castShadow = ombra === true;
    m.receiveShadow = true;
    m.matrixAutoUpdate = false;
    return m;
  }
}

// --- Scritte, tabelloni e fiancate (una sola texture) -------------------------------------------------------------------
const LARGO = 2048, ALTO = 1024;
const RIQUADRI = {};
function creaTavola() {
  const c = document.createElement("canvas");
  c.width = LARGO; c.height = ALTO;
  const g = c.getContext("2d");
  g.fillStyle = "#888"; g.fillRect(0, 0, LARGO, ALTO);
  const cella = function (nome, x, y, w, h, disegna) {
    RIQUADRI[nome] = [(x + 1) / LARGO, 1 - (y + h - 1) / ALTO, (x + w - 1) / LARGO, 1 - (y + 1) / ALTO];
    g.save(); g.beginPath(); g.rect(x, y, w, h); g.clip(); g.translate(x, y); disegna(w, h); g.restore();
  };
  const testo = function (t, x, y, px, colore, allinea, stile) {
    g.fillStyle = colore; g.font = (stile || "bold") + " " + px + "px Helvetica, Arial, sans-serif"; g.textAlign = allinea || "center"; g.textBaseline = "middle"; g.fillText(t, x, y);
  };
  const fondo = function (colore) { g.fillStyle = colore; g.fillRect(0, 0, 4096, 4096); };
  const BLU = "#1d2a6b";
  cella("locarno", 0, 0, 512, 96, function (w, h) { fondo(BLU); testo("Locarno", w / 2, h / 2 + 4, 68, "#fff"); });
  cella("gas", 512, 0, 512, 96, function (w, h) { fondo("#d8141c"); testo("GAS GAS GAS", w / 2, h / 2 + 4, 62, "#fff"); });
  cella("fart", 1024, 0, 1024, 96, function (w, h) { fondo("#1b57b5"); testo("FERROVIA LOCARNO-DOMODOSSOLA", w / 2, h / 2 + 4, 50, "#fff"); });
  ["1", "2", "3", "A", "B", "C"].forEach(function (t, i) {
    cella("n" + t, i * 96, 96, 96, 96, function (w, h) { fondo(BLU); g.strokeStyle = "#fff"; g.lineWidth = 4; g.strokeRect(10, 10, w - 20, h - 20); testo(t, w / 2, h / 2 + 4, 60, "#fff"); });
  });
  const tabellone = function (nome, x, treno, colore, ora, dove, via) {
    cella(nome, x, 96, 480, 96, function (w, h) {
      fondo("#2a22b8");
      g.fillStyle = colore; g.fillRect(12, 12, 84, 30); testo(treno, 54, 28, 24, "#fff");
      testo(ora, 112, 28, 30, "#fff", "left"); testo(dove, 12, 66, 38, "#fff", "left"); testo(via, 468, 28, 18, "#fff", "right", "normal");
    });
  };
  tabellone("tab2", 576, "IR 46", "#8a4a2c", "14:45", "Zürich HB", "Göschenen, Arth-Goldau");
  tabellone("tab3", 1056, "S 20", "#1d8a4a", "14:32", "Bellinzona", "Tenero, Cadenazzo");
  cella("tab1", 1536, 96, 512, 96, function (w) { fondo("#2a22b8"); testo("1", w - 40, 48, 60, "#fff"); });
  cella("orologio", 0, 192, 192, 192, function (w) {
    fondo("#24262a");
    g.fillStyle = "#fbfbf8"; g.beginPath(); g.arc(w / 2, w / 2, 90, 0, 7); g.fill();
    g.strokeStyle = "#111";
    for (let k = 0; k < 60; k++) {
      const a = k * Math.PI / 30, r = k % 5 === 0 ? 62 : 80;
      g.lineWidth = k % 5 === 0 ? 8 : 3;
      g.beginPath(); g.moveTo(w / 2 + Math.sin(a) * r, w / 2 - Math.cos(a) * r); g.lineTo(w / 2 + Math.sin(a) * 87, w / 2 - Math.cos(a) * 87); g.stroke();
    }
  });
  cella("info", 192, 192, 120, 192, function (w) { fondo("#1f3a93"); g.fillStyle = "#fff"; g.fillRect(8, 56, w - 16, 128); testo("i", w / 2, 30, 44, "#fff"); for (let k = 0; k < 14; k++) { g.fillStyle = k % 4 === 0 ? "#c33" : "#789"; g.fillRect(16, 64 + k * 8, 40 + (k * 37) % 48, 4); } });
  cella("biglietti", 312, 192, 120, 192, function (w) { fondo("#c8161d"); g.fillStyle = "#1b2430"; g.fillRect(16, 40, w - 32, 60); g.fillStyle = "#6fa8dc"; g.fillRect(22, 46, w - 44, 48); g.fillStyle = "#ddd"; g.fillRect(16, 112, w - 32, 30); testo("Biglietti", w / 2, 22, 20, "#fff"); });
  cella("manifesto", 432, 192, 144, 192, function (w, h) {
    const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, "#5aa7d8"); s.addColorStop(0.5, "#cfe6ee"); s.addColorStop(0.55, "#2f6f4f"); s.addColorStop(0.75, "#2a6c93"); s.addColorStop(1, "#1d4a70");
    g.fillStyle = s; g.fillRect(0, 0, w, h); testo("Ticino", w / 2, 34, 32, "#fff"); testo("Lago Maggiore", w / 2, 170, 17, "#fff");
  });
  cella("P", 576, 192, 96, 96, function (w) { fondo("#1c5fc0"); testo("P", w / 2, 52, 74, "#fff"); });
  cella("taxi", 576, 288, 96, 96, function (w) { fondo("#f2c40f"); testo("TAXI", w / 2, 50, 32, "#111"); });
  // colori delle bandiere: Svizzera, Ticino, Europa, Locarno/Muralto (semplificate)
  cella("b0", 672, 192, 128, 96, function (w, h) { fondo("#d8141c"); g.fillStyle = "#fff"; g.fillRect(w / 2 - 8, 20, 16, 56); g.fillRect(w / 2 - 28, h / 2 - 8, 56, 16); });
  cella("b1", 800, 192, 128, 96, function (w, h) { fondo("#d8141c"); g.fillStyle = "#1d4fa3"; g.fillRect(0, h / 2, w, h); });
  cella("b2", 928, 192, 128, 96, function (w, h) { fondo("#1d3f94"); g.fillStyle = "#ffd617"; for (let k = 0; k < 12; k++) { g.beginPath(); g.arc(w / 2 + Math.cos(k * Math.PI / 6) * 30, h / 2 + Math.sin(k * Math.PI / 6) * 30, 5, 0, 7); g.fill(); } });
  cella("b3", 1056, 192, 128, 96, function (w, h) { fondo("#2b62b8"); g.fillStyle = "#f4f4f4"; g.fillRect(0, 0, w, h / 3); });
  cella("b4", 1184, 192, 128, 96, function (w) { fondo("#f0c419"); g.fillStyle = "#c0242b"; g.fillRect(w / 2, 0, w, 200); });
  cella("alta", 672, 288, 96, 96, function (w) { fondo("#f4c816"); g.fillStyle = "#111"; g.beginPath(); [[56, 10], [30, 52], [48, 52], [36, 88], [68, 42], [50, 42], [64, 10]].forEach(function (q) { g.lineTo(q[0], q[1]); }); g.fill(); });

  // fiancata di una carrozza: 1024 x 160 pixel = una carrozza di circa 18,6 m, dal bordo basso (0,3 m) alla gronda (3,3 m)
  const fiancata = function (nome, y, corpo, fascia, porte, striscia, logo) {
    cella(nome, 0, y, 1024, 160, function (w, h) {
      fondo(corpo);
      g.fillStyle = "#3a3c40"; g.fillRect(0, h - 14, w, 14);
      g.fillStyle = striscia; g.fillRect(0, 0, w, 12);
      g.fillStyle = fascia; g.fillRect(0, 34, w, 62);
      for (const x of [40, 158, 400, 518, 636, 878]) { const l = g.createLinearGradient(0, 38, 0, 92); l.addColorStop(0, "#5a6a78"); l.addColorStop(1, "#1a2027"); g.fillStyle = l; g.fillRect(x, 38, 106, 54); }
      for (const x of [290, 768]) {
        g.fillStyle = porte; g.fillRect(x, 24, 84, 122);
        g.fillStyle = "#1a2027"; g.fillRect(x + 8, 36, 30, 66); g.fillRect(x + 46, 36, 30, 66);
        g.fillStyle = "#111"; g.fillRect(x + 41, 24, 2, 122);
      }
      testo(logo, 560, 118, 22, "#33363b");
    });
  };
  fiancata("tilo", 384, "#d9d6cd", "#17191d", "#b3161e", "#b01c2c", "");
  // marchio inventato: niente nomi ne' emblemi delle ferrovie vere
  g.fillStyle = "#d8141c"; g.fillRect(452, 384 + 103, 216, 32); testo("GAS GAS GAS", 560, 384 + 120, 27, "#fff");
  fiancata("rame", 544, "#8d5a3b", "#17120f", "#5d3a26", "#744529", "Treno Gottardo");
  cella("busFart", 0, 704, 1024, 160, function (w, h) {
    fondo("#e9e1c4"); g.fillStyle = "#1f6fc4"; g.fillRect(0, 104, w, 60);
    g.fillStyle = "#15181c"; g.fillRect(0, 26, w, 70);
    for (let k = 0; k < 9; k++) { g.fillStyle = "#3c4a56"; g.fillRect(10 + k * 114, 30, 100, 58); }
    for (const x of [130, 460, 800]) { g.fillStyle = "#1b1f24"; g.fillRect(x, 26, 84, 126); g.fillStyle = "#46545f"; g.fillRect(x + 6, 34, 34, 104); g.fillRect(x + 44, 34, 34, 104); }
    testo("GASS", 330, 128, 34, "#fff", "center", "bold italic"); testo("Locarnese", 740, 128, 18, "#fff");
  });
  cella("busPosta", 0, 864, 1024, 160, function (w) {
    fondo("#f7c600"); g.fillStyle = "#15181c"; g.fillRect(0, 26, w, 68);
    for (let k = 0; k < 8; k++) { g.fillStyle = "#3c4a56"; g.fillRect(12 + k * 128, 30, 112, 58); }
    g.fillStyle = "#c8161d"; g.fillRect(0, 132, w, 8); testo("AuraPostale", 600, 116, 28, "#c8161d");
  });
  const muso = function (nome, x, corpo, basso, scritta) {
    cella(nome, x, 384, 192, 192, function (w, h) { fondo(corpo); g.fillStyle = "#14171b"; g.fillRect(14, 22, w - 28, 88); g.fillStyle = "#44525e"; g.fillRect(24, 40, w - 48, 62); g.fillStyle = basso; g.fillRect(0, h - 46, w, 46); g.fillStyle = "#fff6d0"; g.fillRect(16, 124, 30, 14); g.fillRect(w - 46, 124, 30, 14); testo(scritta, w / 2, 31, 18, "#ff9a2a"); });
  };
  muso("musoTilo", 1024, "#b3161e", "#33363b", "S20 Bellinzona"); muso("musoRame", 1216, "#8d5a3b", "#33363b", "IR46 Zürich"); muso("musoFart", 1408, "#1f6fc4", "#1f6fc4", "1 Ascona"); muso("musoPosta", 1600, "#f7c600", "#d9a800", "Vallemaggia");
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 8;
  return t;
}

// --- Parete con i vani: griglia tagliata sui bordi delle aperture, spallette e vetro arretrato -------------------------
// origine [x, z] al livello y; dir = lungo la parete, fuori = normale verso l'esterno.
// vani: { a, b, da, a2, arco, vetro, prof, fondo } in metri lungo la parete e sopra la base
function parete(F, V, o, dir, fuori, lungo, y, alto, colore, vani, fasce) {
  const P = function (s, h, d) { return [o[0] + dir[0] * s + fuori[0] * d, y + h, o[1] + dir[1] * s + fuori[1] * d]; };
  const us = [0, lungo], hs = [0, alto];
  for (const v of vani) { us.push(v.a, v.b); hs.push(v.da, v.a2); }
  for (const f of fasce || []) hs.push(f[0]);
  const ordina = function (l, m) { return Array.from(new Set(l.map(function (v) { return Math.round(Math.min(Math.max(v, 0), m) * 1000) / 1000; }))).sort(function (p, q) { return p - q; }); };
  const U = ordina(us, lungo), H = ordina(hs, alto);
  for (let i = 0; i + 1 < U.length; i++) for (let j = 0; j + 1 < H.length; j++) {
    const mu = (U[i] + U[i + 1]) / 2, mh = (H[j] + H[j + 1]) / 2;
    if (vani.some(function (v) { return mu > v.a && mu < v.b && mh > v.da && mh < v.a2; })) continue;
    let c = colore;
    for (const f of fasce || []) if (mh < f[0]) { c = f[1]; break; }
    F.quad(P(U[i], H[j], 0), P(U[i + 1], H[j], 0), P(U[i + 1], H[j + 1], 0), P(U[i], H[j + 1], 0), c);
  }
  for (const v of vani) {
    const d = -(v.prof || 0.28), ombra = 0x8f877c, m = (v.a + v.b) / 2, r = (v.b - v.a) / 2, base = v.arco ? v.a2 - r : v.a2;
    F.quad(P(v.a, v.da, 0), P(v.a, v.da, d), P(v.a, base, d), P(v.a, base, 0), ombra);
    F.quad(P(v.b, v.da, 0), P(v.b, v.da, d), P(v.b, base, d), P(v.b, base, 0), ombra);
    F.quad(P(v.a, v.da, 0), P(v.b, v.da, 0), P(v.b, v.da, d), P(v.a, v.da, d), 0xc9c4ba);
    const vetro = v.fondo === undefined ? V : F, cv = v.fondo === undefined ? 0xffffff : v.fondo;
    vetro.quad(P(v.a, v.da, d), P(v.b, v.da, d), P(v.b, v.a2, d), P(v.a, v.a2, d), cv);
    if (v.arco) {
      const N = 14, q = function (k, rr) { const t = Math.PI * k / N; return [m - Math.cos(t) * rr, base + Math.sin(t) * rr]; };
      for (let k = 0; k < N; k++) {
        const a = q(k, r), b = q(k + 1, r), lato = k < N / 2 ? v.a : v.b;
        F.tri(P(a[0], a[1], 0), P(b[0], b[1], 0), P(lato, v.a2, 0), colore);      // pennacchi
        F.quad(P(a[0], a[1], 0), P(b[0], b[1], 0), P(b[0], b[1], d), P(a[0], a[1], d), ombra);
        if (v.ghiera) {
          const c = q(k, r + v.ghiera), e = q(k + 1, r + v.ghiera);
          F.quad(P(a[0], a[1], 0.07), P(b[0], b[1], 0.07), P(e[0], e[1], 0.07), P(c[0], c[1], 0.07), CORNICE);
          F.quad(P(c[0], c[1], 0.07), P(e[0], e[1], 0.07), P(e[0], e[1], 0), P(c[0], c[1], 0), CORNICE);
        }
      }
      F.tri(P(v.a, v.a2, 0), P(m, v.a2, 0), P(m, v.a2 - 0.001, 0), colore);
    } else F.quad(P(v.a, v.a2, 0), P(v.b, v.a2, 0), P(v.b, v.a2, d), P(v.a, v.a2, d), ombra);
    // telaio dell'infisso
    if (v.fondo === undefined) {
      const l = function (s0, s1, h0, h1) { F.quad(P(s0, h0, d + 0.03), P(s1, h0, d + 0.03), P(s1, h1, d + 0.03), P(s0, h1, d + 0.03), 0x3d3a36); };
      l(v.a, v.a + 0.07, v.da, base); l(v.b - 0.07, v.b, v.da, base); l(v.a, v.b, v.da, v.da + 0.08); l(v.a, v.b, base - 0.05, base + 0.05);
      if (!v.intero) l(m - 0.04, m + 0.04, v.da, v.a2);
      if (v.arco) for (const f of [1 / 3, 2 / 3]) l(v.a + (v.b - v.a) * f - 0.03, v.a + (v.b - v.a) * f + 0.03, v.da, base);
    }
  }
  // rilievo sporgente (cornici, davanzali, lesene)
  return function (s0, s1, h0, h1, sporge, col) {
    const a = [P(s0, h0, 0), P(s1, h0, 0), P(s1, h1, 0), P(s0, h1, 0)], b = [P(s0, h0, sporge), P(s1, h0, sporge), P(s1, h1, sporge), P(s0, h1, sporge)];
    F.quad(b[0], b[1], b[2], b[3], col);
    for (let k = 0; k < 4; k++) { const j = (k + 1) % 4; F.quad(a[k], a[j], b[j], b[k], col); }
  };
}

// Tinte lette dalle fotografie del 2022-2026 (dopo il restauro: grigio caldo, non piu' rosa)
const MURO = 0xb9afa2, MURO_BASSO = 0xb0a699, CORNICE = 0xe4e0d8, PIETRA = 0x8c857b, SCURO = 0x4b4640, TEGOLA = 0x57463c, GRANITO = 0xa9a7a2, FERRO = 0x26282b, PIETRA_ARCO = 0xb7b3ab;

function edificio(F, V, T, st, orologi) {
  const Y = EDIFICIO.y, est = [EDIFICIO.ux, EDIFICIO.uz], nord = [EDIFICIO.uz, -EDIFICIO.ux], sud = [-nord[0], -nord[1]], ovest = [-est[0], -est[1]];
  const Q = function (u, v) { return telaio(st, u, v); };
  const Pt = function (u, v, h) { const q = Q(u, v); return [q[0], Y + h, q[1]]; };
  const blocco = function (u0, u1, v0, v1, h0, h1, col, sopra) { F.prisma([].concat(Q(u0, v0), Q(u1, v0), Q(u1, v1), Q(u0, v1)), Y + h0, Y + h1, col, sopra); };

  // coppia di finestre con la colonnina in mezzo
  const bifora = function (vani, c, da, a2, luce) { vani.push({ a: c - luce - 0.14, b: c - 0.14, da: da, a2: a2, intero: true }, { a: c + 0.14, b: c + luce + 0.14, da: da, a2: a2, intero: true }); };
  const cornicioneTorre = function (r, l) {
    // fregio bianco, mensole e gocciolatoio: il segno piu' riconoscibile delle due torri
    r(0, l, 13.05, 13.3, 0.12, CORNICE); r(0, l, 13.3, 14.1, 0.05, CORNICE); r(0, l, 14.1, 14.6, 0.42, CORNICE);
    const n = Math.round(l / 0.62);
    for (let k = 0; k < n; k++) { const s = (k + 0.5) * l / n; r(s - 0.13, s + 0.13, 13.55, 14.1, 0.34, CORNICE); }
  };
  // una faccia di torre. lato: "fronte" (verso la piazza o i binari) oppure "fianco"
  const facciaTorre = function (o, dir, fuori, l, tipo, porta) {
    const vani = [], c = l / 2, assi = tipo === "fronte" ? [c] : [l * 0.2, l * 0.5, l * 0.8];
    for (const s of assi) bifora(vani, s, 11.45, 13.0, 0.62);
    if (tipo === "fronte") bifora(vani, c, 7.3, 9.75, 0.8);
    else for (const s of assi) vani.push({ a: s - 0.62, b: s + 0.62, da: 7.3, a2: 9.6 });
    if (porta === "piazza") vani.push({ a: c - 0.95, b: c + 0.95, da: 0, a2: 3.1, prof: 0.45 });
    if (porta === "binari") vani.push({ a: c - 2.6, b: c - 1.2, da: 0, a2: 3 }, { a: c + 1.2, b: c + 2.6, da: 0.9, a2: 3 });
    const r = parete(F, V, o, dir, fuori, l, Y, 14.6, MURO, vani, [[0.55, PIETRA], [6.1, MURO_BASSO], [14.6, MURO]]);
    r(0, l, 3.45, 3.65, 0.07, PIETRA); r(0, l, 5.95, 6.45, 0.2, PIETRA); r(0, l, 6.8, 7.05, 0.1, PIETRA); r(0, l, 11.05, 11.25, 0.1, PIETRA);
    for (const s of assi) {
      const m = tipo === "fronte" ? 1.0 : 0.85;
      if (tipo === "fronte") {
        for (const q of [-m - 0.1, 0, m + 0.1]) r(s + q - 0.13, s + q + 0.13, 7.2, 9.9, 0.1, CORNICE);
        r(s - m - 0.25, s + m + 0.25, 9.85, 10.2, 0.12, CORNICE); r(s - m - 0.35, s + m + 0.35, 6.98, 7.2, 0.2, CORNICE);
        const N = 8;      // timpano ad arco ribassato sopra la bifora
        for (let k = 0; k < N; k++) {
          const f = function (t) { return 10.35 + Math.sin(Math.PI * (0.16 + 0.68 * t)) * 0.95 - 0.45; }, a = k / N, b = (k + 1) / N, x = function (t) { return s + (t - 0.5) * 3; };
          r(x(a), x(b), (f(a) + f(b)) / 2, (f(a) + f(b)) / 2 + 0.2, 0.32, PIETRA);
        }
      } else {
        r(s - m, s - 0.62, 7.2, 9.75, 0.08, CORNICE); r(s + 0.62, s + m, 7.2, 9.75, 0.08, CORNICE); r(s - m, s + m, 9.6, 9.95, 0.08, CORNICE);
        r(s - m - 0.2, s + m + 0.2, 10.2, 10.45, 0.3, PIETRA); r(s - m - 0.1, s + m + 0.1, 7.0, 7.2, 0.16, CORNICE);
      }
      for (const q of [-0.9, 0, 0.9]) r(s + q - 0.11, s + q + 0.11, 11.25, 13.05, 0.08, CORNICE);
    }
    cornicioneTorre(r, l);
    if (porta === "piazza") { r(c - 1.15, c - 0.95, 0, 3.1, 0.06, CORNICE); r(c + 0.95, c + 1.15, 0, 3.1, 0.06, CORNICE); }
    return r;
  };
  for (const [u0, u1] of [[-16.6, -7.9], [7.9, 16.6]]) {
    const l = u1 - u0;
    facciaTorre(Q(u0, 0), est, sud, l, "fronte", "piazza");
    facciaTorre(Q(u0, 16.8), est, nord, l, "fronte", "binari");
    facciaTorre(Q(u0, 0), nord, ovest, 16.8, "fianco");
    facciaTorre(Q(u1, 0), nord, est, 16.8, "fianco");
    // tetto a padiglione, colmo nord-sud a 220,9 m, sporto di 90 cm
    const s = 0.95, h0 = 14.55, h1 = 16.15, m = (u0 + u1) / 2;
    const a = Pt(u0 - s, -s, h0), b = Pt(u1 + s, -s, h0), c = Pt(u1 + s, 16.8 + s, h0), d = Pt(u0 - s, 16.8 + s, h0), e = Pt(m, 4.4, h1), f = Pt(m, 12.4, h1);
    F.tri(a, b, e, TEGOLA); F.quad(b, c, f, e, TEGOLA); F.tri(c, d, f, TEGOLA); F.quad(d, a, e, f, TEGOLA); F.quad(a, b, c, d, 0xcfc9bf);
    for (const [p, q] of [[a, b], [b, c], [c, d], [d, a]]) F.sbarra(p, q, 0.2, 0x2f2a27);
    for (const [p, q] of [[a, e], [b, e], [c, f], [d, f], [e, f]]) F.sbarra(p, q, 0.22, 0x4a3b33);
    // file di coppi: listelli lungo le falde lunghe
    for (let k = 1; k < 28; k++) {
      const v = -s + (16.8 + 2 * s) * k / 28;
      for (const lato of [-1, 1]) {
        const x0 = lato < 0 ? u0 - s : u1 + s, largo = Math.min(1, (v + s) / (4.4 + s), (16.8 + s - v) / (16.8 + s - 12.4));
        F.sbarra(Pt(x0, v, h0 + 0.03), Pt(x0 + (m - x0) * largo, v, h0 + 0.03 + (h1 - h0) * largo), 0.09, 0x4d3e35, 0.07);
      }
    }
    // pluviali
    const w = u0 < 0 ? u1 + 0.12 : u0 - 0.12;
    F.sbarra(Pt(w, 0.45, 0), Pt(w, 0.45, 14.2), 0.12, 0x3a3733);
  }

  // corpo centrale: cinque arcate, cinque finestre, cornicione e attico arretrato
  const l = 15.8, passo = 3.08, primo = l / 2 - 2 * passo;
  for (const lato of ["piazza", "binari"]) {
    const vani = [], o = lato === "piazza" ? Q(-7.9, 0.6) : Q(-7.9, 15.2), fuori = lato === "piazza" ? sud : nord;
    for (let k = 0; k < 5; k++) {
      const s = primo + k * passo;
      vani.push({ a: s - 1.12, b: s + 1.12, da: 0, a2: 4.75, arco: true, ghiera: 0.42, prof: 0.5 }, { a: s - 0.55, b: s + 0.55, da: 7.35, a2: 9.55 });
    }
    const r = parete(F, V, o, est, fuori, l, Y, 11.5, MURO, vani, [[0.5, PIETRA], [5.9, MURO_BASSO], [11.5, MURO]]);
    r(0, l, 5.95, 6.4, 0.2, PIETRA); r(0, l, 6.8, 7.0, 0.1, PIETRA); r(0, l, 10.95, 11.15, 0.15, PIETRA); r(0, l, 11.15, 11.55, 0.45, PIETRA);
    for (let k = 0; k <= 5; k++) {      // pilastri di granito a bugne tra le arcate
      const s = primo + (k - 0.5) * passo;
      for (let j = 0; j < 8; j++) r(Math.max(s - 0.4, 0), Math.min(s + 0.4, l), 0.03 + j * 0.41, 0.4 + j * 0.41, 0.13, j % 2 ? PIETRA_ARCO : 0xaba79f);
      r(Math.max(s - 0.5, 0), Math.min(s + 0.5, l), 3.32, 3.6, 0.2, CORNICE);
    }
    for (let k = 0; k < 5; k++) {
      const s = primo + k * passo;
      r(s - 0.2, s + 0.2, 4.7, 5.95, 0.26, CORNICE); r(s - 0.28, s + 0.28, 5.45, 5.8, 0.34, PIETRA);      // chiave di volta
      r(s - 0.78, s - 0.55, 7.2, 9.75, 0.08, CORNICE); r(s + 0.55, s + 0.78, 7.2, 9.75, 0.08, CORNICE); r(s - 0.78, s + 0.78, 9.55, 9.9, 0.08, CORNICE);
      r(s - 1, s + 1, 10.15, 10.42, 0.32, PIETRA); r(s - 0.95, s + 0.95, 7.0, 7.2, 0.16, CORNICE); r(s - 0.85, s - 0.62, 9.85, 10.15, 0.2, PIETRA); r(s + 0.62, s + 0.85, 9.85, 10.15, 0.2, PIETRA);
    }
  }
  blocco(-7.9, 7.9, 0.6, 15.2, 11.45, 11.55, PIETRA, 0x8f8b83);
  blocco(-7.9, 7.9, 3, 14.6, 11.5, 13.45, 0x57534e, 0x8d8a83); blocco(-7.9, 7.9, 2.4, 14.9, 13.45, 13.65, 0xb9b6af, 0x94918a);
  // insegna e altoparlanti sopra la porta
  T.figura(Pt(-1.1, 0.05, 3.3), Pt(1.1, 0.05, 3.3), Pt(1.1, 0.05, 3.72), Pt(-1.1, 0.05, 3.72), RIQUADRI.gas);
  T.figura(Pt(1.5, 15.32, 3.35), Pt(-1.5, 15.32, 3.35), Pt(-1.5, 15.32, 3.9), Pt(1.5, 15.32, 3.9), RIQUADRI.locarno);

  // ali laterali con tre finestroni e balaustra a losanghe
  for (const [u0, u1] of [[-26.3, -16.6], [16.6, 26.3]]) {
    const e = u1 - u0, v0 = 1.9, v1 = 13.9, facce = [[Q(u0, v0), est, sud, e, 3], [Q(u0, v1), est, nord, e, 3], u0 < 0 ? [Q(u0, v0), nord, ovest, v1 - v0, 4] : [Q(u1, v0), nord, est, v1 - v0, 4]];
    for (const [o, dir, fuori, lungo, quanti] of facce) {
      const vani = [];
      for (let k = 0; k < quanti; k++) { const s = (k + 0.5) * lungo / quanti; vani.push({ a: s - 0.8, b: s + 0.8, da: 0.7, a2: 2.75, intero: true }, { a: s - 0.8, b: s + 0.8, da: 2.9, a2: 4.75, fondo: 0x948876, prof: 0.2 }); }
      const r = parete(F, V, o, dir, fuori, lungo, Y, 5.5, 0xbdb4a7, vani, [[0.5, PIETRA], [5.5, 0xbdb4a7]]);
      r(0, lungo, 5.3, 5.75, 0.3, PIETRA); r(0, lungo, 6.5, 6.7, 0.12, PIETRA); r(0, lungo, 5.75, 5.85, 0.05, PIETRA);
      for (let k = 0; k < quanti; k++) { const s = (k + 0.5) * lungo / quanti; for (const q of [-0.95, 0.8]) r(s + q, s + q + 0.15, 0.6, 4.85, 0.05, CORNICE); }
      const P = function (s, h) { return [o[0] + dir[0] * s, Y + h, o[1] + dir[1] * s]; };
      const n = quanti * 2;
      for (let k = 0; k <= n; k++) r(Math.max(k * lungo / n - 0.22, 0), Math.min(k * lungo / n + 0.22, lungo), 5.75, 6.75, 0.1, 0xa09a90);
      for (let k = 0; k < lungo / 0.62; k++) { const s = k * 0.62, t = Math.min(s + 0.62, lungo); F.sbarra(P(s, 5.86), P(t, 6.5), 0.05, FERRO); F.sbarra(P(s, 6.5), P(t, 5.86), 0.05, FERRO); }
    }
    blocco(u0, u1, v0, v1, 5.5, 5.8, PIETRA, 0x8f8b80);
    for (let k = 0; k < 5; k++) blocco(u0 + 1.2 + k * 1.7, u0 + 2.2 + k * 1.7, v0 + 2.4, v0 + 3.3, 5.8, 6.7 + (k % 2) * 0.4, 0x456b34);      // fioriere sulla terrazza
  }

  // scalinata di granito davanti alla facciata, con corrimano, e bordo del ripiano
  for (let k = 0; k < 5; k++) blocco(-17.6 - 0, 17.6, -4.9 + k * 0.38, -3, -0.84, -0.8 + (k + 1) * 0.16 + 0.004, k % 2 ? GRANITO : 0x9f9d98);
  for (const [a, b] of [[-26.4, -17.6], [17.6, 26.4]]) {
    blocco(a, b, -3.06, -2.75, -0.9, 0.22, GRANITO);
    for (let u = a + 0.3; u < b; u += 0.9) F.sbarra(Pt(u, -2.9, 0.2), Pt(u, -2.9, 1.15), 0.04, 0x8a8f94);
    for (const h of [0.5, 0.82, 1.15]) F.sbarra(Pt(a, -2.9, h), Pt(b, -2.9, h), 0.04, 0x8a8f94);
  }
  for (const u of [-2.4, 2.4, 6.6]) { F.sbarra(Pt(u, -5, 0.05), Pt(u, -3.1, 0.9), 0.05, 0x9aa0a5); F.sbarra(Pt(u, -5, -0.8), Pt(u, -5, 0.05), 0.05, 0x9aa0a5); F.sbarra(Pt(u, -3.1, 0), Pt(u, -3.1, 0.9), 0.05, 0x9aa0a5); }
  // colonnine informative rosse accanto all'ingresso
  for (const [u, f] of [[-1.9, "biglietti"], [1.9, "info"]]) {
    blocco(u - 0.35, u + 0.35, -0.9, -0.65, 0, 2, 0x9a1a1f);
    T.figura(Pt(u - 0.32, -0.92, 0.3), Pt(u + 0.32, -0.92, 0.3), Pt(u + 0.32, -0.92, 1.9), Pt(u - 0.32, -0.92, 1.9), RIQUADRI[f]);
  }
  // ombrelloni e tavolini del caffe', a ovest
  for (const [u, v] of [[-29.2, 2.5], [-29.2, 6.3], [-29.2, 10.1], [-32.4, 2.5], [-32.4, 6.3]]) {
    const c = Pt(u, v, -0.35);
    F.sbarra(c, [c[0], c[1] + 2.7, c[2]], 0.06, 0x7d7f80);
    const g = [[-1.5, -1.5], [1.5, -1.5], [1.5, 1.5], [-1.5, 1.5]].map(function (q) { return Pt(u + q[0], v + q[1], 2.05); }), cima = Pt(u, v, 2.6);
    for (let k = 0; k < 4; k++) F.tri(g[k], g[(k + 1) % 4], cima, 0xcfc8ba);
    F.tubo(c[0] + 0.9, c[1] + 0.68, c[1] + 0.72, c[2], 0.4, 0.4, 0x3b3d40); F.sbarra([c[0] + 0.9, c[1], c[2]], [c[0] + 0.9, c[1] + 0.7, c[2]], 0.06, 0x3b3d40);
    for (const s of [0.25, 1.55]) F.scatola(c[0] + s, c[1], c[1] + 0.45, c[2], 1, 0, 0.4, 0.4, 0x7a4b2d);
  }
  // orologio sulla torre est, come nella realta'
  orologi.push({ p: Pt(12.25, -0.1, 4.75), n: sud, r: 0.55 });
}

// --- Tettoie --------------------------------------------------------------------------------------------------------
function tettoie(F, L, st) {
  const t = st.tetti, SOTTO = 0x6b6458;
  F.prisma(t.binario1, 209.56, 209.82, 0x3a3c3f, 0x4a4c4e, SOTTO);
  F.prisma(t.binario23, 209.5, 209.92, 0xbfc0bd, 0x8b877f, SOTTO);
  F.prisma(t.galleria, 209.9, 210.28, 0x55585b, 0xc9bfb4, 0x4b4d50);
  F.prisma(t.diagonale, 209.35, 209.7, 0xa5a7a6, 0x8b877f, 0x4b4d50);
  F.prisma(t.fart, 210.7, 211.05, 0x6d7073, 0x8b877f, 0x4b4d50);
  // colonne con le loro mensole
  const P = function (x, z) { return [x + st.dx, z + st.dz]; };
  for (const c of st.arredo.colonne) {
    if (c.tipo === "ghisa") {
      F.scatola(c.x, c.y0 - 0.1, c.y0 + 0.14, c.z, 1, 0, 0.46, 0.46, 0xc7c5bd);
      F.scatola(c.x, c.y0 + 0.14, c.y1, c.z, 1, 0, c.lato, c.lato, FERRO);
      F.scatola(c.x, c.y1 - 1.15, c.y1 - 1.02, c.z, 1, 0, 0.32, 0.32, FERRO);
      for (const [dx, dz] of [[0.0545, 1], [-0.0545, -1], [1, -0.0545], [-1, 0.0545]]) {      // saette curve
        let prima = [c.x + dx * 0.08, c.y1 - 1.1, c.z + dz * 0.08];
        for (let k = 1; k <= 5; k++) { const w = k / 5 * Math.PI / 2, r = [c.x + dx * (0.08 + (1 - Math.cos(w)) * 1.05), c.y1 - 1.1 + Math.sin(w) * 1.05, c.z + dz * (0.08 + (1 - Math.cos(w)) * 1.05)]; F.sbarra(prima, r, 0.07, FERRO); prima = r; }
      }
      F.sbarra([c.x + 0.1, c.y1 - 0.02, c.z - 1.7], [c.x - 0.2, c.y1 - 0.02, c.z + 4.6], 0.16, FERRO, 0.24);
    } else if (c.tipo === "acciaio") {
      F.scatola(c.x, c.y0 - 0.1, c.y0 + 0.5, c.z, 1, 0, 0.72, 0.72, 0xb9b7b0);
      F.scatola(c.x, c.y0 + 0.5, c.y1, c.z, 1, 0, c.lato, c.lato, FERRO);
      for (const lato of [-1, 1]) F.quad([c.x, c.y1 + 0.1, c.z], [c.x, c.y1 - 0.62, c.z], [c.x + 0.1 * lato, c.y1 - 0.1, c.z + 2.75 * lato], [c.x + 0.1 * lato, c.y1 + 0.1, c.z + 2.75 * lato], FERRO);
      F.sbarra([c.x - 0.15, c.y1 - 0.02, c.z - 2.8], [c.x + 0.15, c.y1 - 0.02, c.z + 2.8], 0.22, FERRO, 0.2);
    } else {
      F.tubo(c.x, c.y0 - 0.1, c.y1 + 0.05, c.z, c.lato / 2, c.lato / 2, 0x33363a, 8);
    }
  }
  // travi, arcarecci e luci lungo i marciapiedi
  const lungo = function (x0, z0, x1, z1, y, passo, mezza) {
    F.sbarra([...P(x0, z0)].toSpliced(1, 0, y), [...P(x1, z1)].toSpliced(1, 0, y), 0.18, FERRO, 0.26);
    const l = Math.hypot(x1 - x0, z1 - z0), n = Math.round(l / passo), dx = (x1 - x0) / l, dz = (z1 - z0) / l;
    for (let k = 0; k < n; k++) {
      const s = (k + 0.5) * l / n, x = x0 + dx * s, z = z0 + dz * s;
      for (const lato of mezza ? [-0.8, 0.8] : [0.45]) {
        const a = P(x - dx * 0.75 - dz * lato, z - dz * 0.75 + dx * lato), b = P(x + dx * 0.75 - dz * lato, z + dz * 0.75 + dx * lato);
        L.sbarra([a[0], y - 0.18, a[1]], [b[0], y - 0.18, b[1]], 0.13, 0xffffff, 0.08);
      }
      // una chiazza ogni due plafoniere: il marciapiede risulta illuminato in modo continuo
      const c = P(x, z), q = k % 2 === 0 ? sopra(st, c[0], c[1]) : null;
      if (q) st.lampade.push({ x: c[0], y: y - 0.2, z: c[1], suolo: q.y, lungo: [dx, 0, dz], forza: 0.6 });
    }
  };
  lungo(1187, -352, 1359, -342.7, 209.36, 4.2, false);
  lungo(1210, -362.8, 1374.5, -354, 209.24, 4.2, true);
  lungo(1191, -355.4, 1229, -374.2, 209.2, 4, false);
  for (const o of [-1.9, 1.9]) for (let k = 0; k < 4; k++) {      // correnti del soffitto
    F.sbarra([...P(1210, -362.8 + o + k * 0.25 * Math.sign(o))].toSpliced(1, 0, 209.46), [...P(1374.5, -354 + o + k * 0.25 * Math.sign(o))].toSpliced(1, 0, 209.46), 0.06, 0x8a8272);
  }
  // lamelle della galleria sulla piazza (si vedono da sotto)
  for (let k = 0; k <= 34; k++) {
    const f = k / 34, x = 1177.04 + 2.22 * f, z = -314.31 - 41.87 * f, a = P(x + 0.15, z), b = P(x + 7, z + 0.36);
    F.sbarra([a[0], 209.84, a[1]], [b[0], 209.84, b[1]], 0.1, 0x3d4043, 0.2);
  }
  for (const f of [0.9, 6.2]) { const a = P(1177.04 + f, -314.3), b = P(1179.26 + f, -356.1); F.sbarra([a[0], 209.7, a[1]], [b[0], 209.7, b[1]], 0.2, 0x33363a, 0.32); }
}

// Chiosco sotto la galleria, ingresso FART, magazzino delle bici, ascensori, cabine d'attesa
function minori(F, V, T, st, terreno) {
  const P = function (x, y, z) { return [x + st.dx, y, z + st.dz]; };
  const vetrina = function (p, y0, y1, base) {      // contorno di vetro con montanti
    const n = p.length / 2;
    V.prisma(p, y0 + base, y1, 0xffffff, 0xffffff);
    F.prisma(p, y0 - 0.6, y0 + base, 0xb9b8b3, 0xb9b8b3);
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n, l = Math.hypot(p[j * 2] - p[i * 2], p[j * 2 + 1] - p[i * 2 + 1]), m = Math.max(1, Math.round(l / 1.6));
      for (let k = 0; k < m; k++) F.scatola(p[i * 2] + (p[j * 2] - p[i * 2]) * k / m, y0 + base, y1, p[i * 2 + 1] + (p[j * 2 + 1] - p[i * 2 + 1]) * k / m, 1, 0, 0.1, 0.1, FERRO);
    }
  };
  vetrina(st.tetti.chiosco, 203.9, 206.9, 0.7);
  F.prisma(st.tetti.chiosco, 206.9, 207.6, 0x6f6a63, 0x7c776d);
  for (const [x, z, f] of [[1184.7, -326, "gas"], [1185.3, -339, "locarno"]]) T.figura(P(x - 0.32, 207, z - 1.6), P(x - 0.2, 207, z + 1.6), P(x - 0.2, 207.5, z + 1.6), P(x - 0.32, 207.5, z - 1.6), RIQUADRI[f]);
  // portale blu FART con la scritta, muretto e volta di vetro sopra le scale mobili
  const BLU = 0x1b57b5;
  for (const z of [-381.6, -373.4]) F.scatola(...P(1264.6, 204.7, z).toSpliced(2, 0, 208.6), 1, 0, 1, 0.5, BLU);
  F.scatola(...P(1264.6, 207.7, -377.5).toSpliced(2, 0, 208.6), 1, 0, 1, 8.6, BLU);
  T.figura(P(1264.05, 207.8, -381.7), P(1264.05, 207.8, -373.3), P(1264.05, 208.5, -373.3), P(1264.05, 208.5, -381.7), RIQUADRI.fart);
  const v = st.tetti.volta;
  F.prisma(v, 204, 205.9, 0xa9a8a3, 0x202326);
  for (let k = 0; k < 9; k++) {
    const x = 1264.4 + k * 2, za = -378.24 + k * 0.1, zb = -372.97 + k * 0.1;
    let prima = null;
    for (let i = 0; i <= 8; i++) {
      const w = Math.PI * i / 8, q = [x, 205.9 + Math.sin(w) * 1.9, (za + zb) / 2 - Math.cos(w) * (zb - za) / 2];
      if (prima) {
        F.sbarra(P(...prima), P(...q), 0.09, 0x9aa0a4);
        if (k < 8) V.quad(P(...prima), P(...q), P(q[0] + 2, q[1], q[2] + 0.1), P(prima[0] + 2, prima[1], prima[2] + 0.1), 0xffffff);
      }
      prima = q;
    }
  }
  // imbocco delle scale mobili: vano scuro, tre balaustre e i pettini metallici
  F.quad(P(1264.3, 204.8, -377.9), P(1264.3, 204.8, -373.3), P(1264.3, 205.92, -373.3), P(1264.3, 205.92, -377.9), 0x14171a);
  for (const z of [-377.7, -376.2, -375, -373.5]) { F.sbarra(P(1262.9, 205.65, z), P(1264.6, 205.6, z), 0.12, 0x1b1d20); F.sbarra(P(1262.95, 204.8, z), P(1262.95, 205.65, z), 0.1, 0x9aa0a4); F.quad(P(1262.95, 204.8, z), P(1264.4, 204.8, z), P(1264.4, 205.6, z), P(1262.95, 205.6, z), 0x8f979c); }
  for (const z of [-376.95, -374.25]) F.scatola(...P(1263.6, 204.7, z).toSpliced(2, 0, 204.86), 1, 0, 1.5, 1.05, 0x6b7074);
  // biglietterie arancioni accanto all'ingresso
  for (const z of [-375.2, -379.4]) { F.scatola(...P(1258.6, 204.7, z).toSpliced(2, 0, 206.7), 1, 0, 0.8, 1, 0xd9d6cf); F.scatola(...P(1258.6, 206.7, z).toSpliced(2, 0, 206.95), 1, 0, 0.84, 1.04, 0xd96a28); }

  // tettoia dell'ex scalo: piano di carico, pilastri di legno, tetto marrone a due falde, rastrelliere a due piani
  const m = st.tetti.magazzino, basso = 209.7, colmo = 210.95;
  F.prisma(m, 204.5, 206.2, 0x9b978e, 0xa5a199);
  const A = [m[0], m[1]], B = [m[2], m[3]], C = [m[4], m[5]], D = [m[m.length - 2], m[m.length - 1]];      // nord-est, sud-est, sud-ovest, nord-ovest
  const mez = function (a, b, t) { return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]; };
  const e0 = mez(A, B, 0.5), e1 = mez(D, C, 0.5), q3 = function (p, y) { return [p[0], y, p[1]]; };
  F.quad(q3(A, basso), q3(D, basso), q3(e1, colmo), q3(e0, colmo), 0x7a4a35); F.quad(q3(B, basso), q3(C, basso), q3(e1, colmo), q3(e0, colmo), 0x714430);
  F.tri(q3(A, basso), q3(B, basso), q3(e0, colmo), 0x8a6a4a); F.tri(q3(D, basso), q3(C, basso), q3(e1, colmo), 0x8a6a4a);
  for (const [a, b] of [[A, D], [B, C]]) {
    F.sbarra(q3(a, basso), q3(b, basso), 0.2, 0x5a3d2a);
    for (let k = 0; k <= 9; k++) {
      const p = mez(mez(a, b, 0.02 + k * 0.96 / 9), mez(e0, e1, k / 9), 0.12);
      F.sbarra(q3(p, 206.2), q3(p, basso + 0.1), 0.2, 0x6d4c33);
    }
  }
  for (let k = 0; k < 70; k++) for (const [f, y] of [[0.32, 206.25], [0.32, 207.35], [0.68, 206.25], [0.68, 207.35]]) {
    const t = 0.03 + k * 0.94 / 70, a = mez(mez(A, D, t), mez(B, C, t), f), col = [0xa33a2c, 0x2f5f9a, 0x222222, 0x3f7f55, 0xc9c9c9][(k * 7 + Math.round(y)) % 5];
    if ((k * 13 + Math.round(f * 10) + Math.round(y)) % 5 === 0) continue;
    F.sbarra([a[0], y + 0.35, a[1] - 0.45], [a[0], y + 0.8, a[1] + 0.35], 0.04, col); F.sbarra([a[0], y + 0.35, a[1] + 0.45], [a[0], y + 0.8, a[1] - 0.2], 0.04, col);
    for (const w of [-0.5, 0.5]) F.quad([a[0], y, a[1] + w], [a[0], y + 0.33, a[1] + w - 0.33], [a[0], y + 0.66, a[1] + w], [a[0], y + 0.33, a[1] + w + 0.33], 0x1b1b1b);
  }
  // ascensori in fondo ai marciapiedi
  for (const q of st.arredo.ascensori) {
    const y = 205.55;
    V.scatola(q[0], y, y + 2.7, q[1], 1, 0, 3, 2.4, 0xffffff); F.scatola(q[0], y + 2.7, y + 3.1, q[1], 1, 0, 3.4, 2.8, 0x6d7073); F.scatola(q[0], y - 1.2, y + 0.3, q[1], 1, 0, 3.1, 2.5, 0xa9a8a3);
    for (const dx of [-1.5, 1.5]) for (const dz of [-1.2, 1.2]) F.scatola(q[0] + dx, y, y + 2.7, q[1] + dz, 1, 0, 0.12, 0.12, FERRO);
  }
  for (const c of st.arredo.cabine) {
    const s = piazzaSotto(st.loc, c.x, c.z, 205), y = s ? s.y : 205, ux = 0.9985, uz = 0.0545;
    F.scatola(c.x, y - 0.05, y + 0.75, c.z, ux, uz, c.lungo, c.largo, 0xcac9c4); V.scatola(c.x, y + 0.75, y + 2.25, c.z, ux, uz, c.lungo - 0.1, c.largo - 0.1, 0xffffff); F.scatola(c.x, y + 2.25, y + c.alto, c.z, ux, uz, c.lungo + 0.1, c.largo + 0.1, 0x33363a);
    for (let k = 0; k <= 5; k++) for (const lato of [-1, 1]) F.scatola(c.x + ux * (k / 5 - 0.5) * c.lungo - uz * lato * c.largo / 2, y + 0.75, y + 2.25, c.z + uz * (k / 5 - 0.5) * c.lungo + ux * lato * c.largo / 2, ux, uz, 0.08, 0.08, FERRO);
  }
  magazzinoMerci(F, V, st, terreno);
}

// Il magazzino merci di fine Ottocento: intonaco grigio-azzurro, lesene di mattoni, sopralzo di legno sotto il colmo
function magazzinoMerci(F, V, st, terreno) {
  const cx = 1477 + st.dx, cz = -326 + st.dz, ex = 0.9985, ez = -0.0535, l = 21.6, w = 12.6;      // asse est-ovest
  const Q = function (s, d) { return [cx + ex * s - ez * d, cz + ez * s + ex * d]; }, P = function (s, h, d) { const q = Q(s, d); return [q[0], h, q[1]]; };
  const LEGNO = 0xa9783f, MATTONE = 0x9c4a34, base = 205.2, gronda = 210.7;
  const dir = [ex, ez], su = [ez, -ex], giu = [-ez, ex];
  const suolo = Math.min(quotaTerreno(terreno, ...Q(-l / 2, w / 2)), quotaTerreno(terreno, ...Q(l / 2, w / 2)), base) - 0.5;
  F.prisma([].concat(Q(-l / 2, -w / 2), Q(l / 2, -w / 2), Q(l / 2, w / 2), Q(-l / 2, w / 2)), suolo, base, 0x8a867e, 0x8a867e);
  for (const [o, d, f, lungo, n] of [[Q(-l / 2, w / 2), dir, giu, l, 6], [Q(-l / 2, -w / 2), dir, su, l, 6], [Q(l / 2, w / 2), su, dir, w, 2], [Q(-l / 2, w / 2), su, [-ex, -ez], w, 2]]) {
    const vani = [];
    for (let k = 0; k < n; k++) { const s = (k + 0.5) * lungo / n; vani.push(n === 6 ? { a: s - 0.6, b: s + 0.6, da: 0.3, a2: 3.6, arco: true, fondo: 0xe6e4df, prof: 0.12 } : { a: s - 1, b: s + 1, da: 2.2, a2: 4 }); }
    const r = parete(F, V, o, d, f, lungo, base, gronda - base, 0x7d8791, vani, []);
    for (let k = 0; k <= 3; k++) { const s = k * lungo / 3; r(Math.max(s - 0.4, 0), Math.min(s + 0.4, lungo), 0, gronda - base, 0.08, MATTONE); }
    r(0, lungo, gronda - base - 0.35, gronda - base, 0.1, MATTONE);
  }
  const falda = function (s0, s1, d0, h0, d1, h1) { for (const lato of [-1, 1]) { F.quad(P(s0, h0, d0 * lato), P(s1, h0, d0 * lato), P(s1, h1, d1 * lato), P(s0, h1, d1 * lato), 0x6b4a3a); F.quad(P(s0, h0 - 0.12, d0 * lato), P(s1, h0 - 0.12, d0 * lato), P(s1, h1 - 0.12, d1 * lato), P(s0, h1 - 0.12, d1 * lato), LEGNO); F.sbarra(P(s0, h0 - 0.05, d0 * lato), P(s1, h0 - 0.05, d0 * lato), 0.16, 0x8a6235); } };
  const a = -l / 2 - 0.8, b = l / 2 + 0.8, m = -1.5;
  falda(a, m, 7.1, 210.5, 0, 213.55);
  falda(m, b, 7.1, 210.5, 3.4, 212.05);
  falda(m - 0.5, b, 4.3, 213.75, 0, 215.4);
  for (const lato of [-1, 1]) {      // sopralzo: assito verticale e finestre a coppie
    const o = Q(m, 3.4 * lato), vani = [], n = 4, lungo = l / 2 - m;
    for (let k = 0; k < n; k++) { const s = (k + 0.5) * lungo / n; vani.push({ a: s - 0.7, b: s + 0.7, da: 0.6, a2: 1.9 }); }
    parete(F, V, o, dir, lato > 0 ? giu : su, lungo, 211.9, 2.25, LEGNO, vani, []);
  }
  for (const s of [m, l / 2]) {
    F.quad(P(s, 211.8, -3.4), P(s, 211.8, 3.4), P(s, 214.1, 3.4), P(s, 214.1, -3.4), LEGNO); F.tri(P(s, 214.1, -3.4), P(s, 214.1, 3.4), P(s, 215.3, 0), LEGNO);
    F.quad(P(s, 210.6, -6.3), P(s, 210.6, 6.3), P(s, 212, 3.4), P(s, 212, -3.4), LEGNO);
  }
  F.tri(P(-l / 2, 210.6, -6.3), P(-l / 2, 210.6, 6.3), P(-l / 2, 213.4, 0), LEGNO);
  for (let k = -11; k <= 11; k++) F.sbarra(P(l / 2 + 0.03, 210.7 + 0.0, k * 0.3), P(l / 2 + 0.03, 214 + (1 - Math.abs(k) / 11) * 1.1, k * 0.3), 0.05, 0x8a6235);
  V.quad(P(l / 2 + 0.05, 212.5, -1.2), P(l / 2 + 0.05, 212.5, 1.2), P(l / 2 + 0.05, 214, 1.2), P(l / 2 + 0.05, 214, -1.2), 0xffffff);
}

// --- Binari, respingenti e linea aerea -----------------------------------------------------------------------------------
function binari(F, R, st, traverse) {
  for (const n of Object.keys(st.binari)) {
    const b = st.binari[n], punti = Math.ceil(b.lungo / 3);
    let prima = null;
    for (let k = 0; k <= punti; k++) {
      const q = sulBinario(b, b.lungo * k / punti);
      if (prima) for (const lato of [-1, 1]) {
        const g = function (v, o, h) { return [v[0] - v[4] * o, v[1] + h, v[2] + v[3] * o]; }, c = lato * 0.755;
        // rotaia a fungo: suola, gambo e testa lucida
        for (const [m, h0, h1, col] of [[0.07, 0.02, 0.06, 0x5a4334], [0.012, 0.06, 0.15, 0x4d3a2e], [0.036, 0.15, 0.19, 0x6b625b]]) {
          for (const f of [-1, 1]) F.quad(g(prima, c + m * f, h0), g(q, c + m * f, h0), g(q, c + m * f, h1), g(prima, c + m * f, h1), col);
          F.quad(g(prima, c - m, h1), g(q, c - m, h1), g(q, c + m, h1), g(prima, c + m, h1), col);
        }
        R.quad(g(prima, c - 0.03, 0.192), g(q, c - 0.03, 0.192), g(q, c + 0.03, 0.192), g(prima, c + 0.03, 0.192), 0xc4c8cc);
      }
      prima = q;
    }
    for (let s = 0.4; s < b.lungo; s += 0.62) {
      // agli scambi le traverse di due binari si sovrappongono: quelle del binario di servizio si saltano
      const q = sulBinario(b, s);
      if (n !== "1" && Object.keys(st.binari).some(function (o) { if (o >= n) return false; const p = st.binari[o].p; for (let i = 0; i < p.length; i += 3) if (Math.hypot(p[i] - q[0], p[i + 2] - q[2]) < 1.1) return true; return false; })) continue;
      traverse.push({ x: q[0], y: q[1] - 0.07, z: q[2], angolo: Math.atan2(-q[4], q[3]), cemento: (n === "1" || n === "2") && s > 330 });
    }
  }
}
function respingente(F, q) {
  const [x, y, z, dx, dz] = q, P = function (s, h, o) { return [x + dx * s - dz * o, y + h, z + dz * s + dx * o]; };
  for (const o of [-0.78, 0.78]) {
    F.sbarra(P(-1.5, 0.2, o), P(0.55, 1.25, o), 0.2, 0x34363a, 0.3); F.sbarra(P(0.55, 0.2, o), P(0.55, 1.4, o), 0.22, 0x2e3034, 0.34); F.sbarra(P(-1.6, 0.22, o), P(1.6, 0.22, o), 0.24, 0x3c3e42, 0.12);
    F.sbarra(P(0.7, 1.05, o * 1.1), P(1.15, 1.05, o * 1.1), 0.18, 0x777b80); F.sbarra(P(1.15, 1.05, o * 1.1), P(1.22, 1.05, o * 1.1), 0.45, 0x9b9fa4);
  }
  F.sbarra(P(0.6, 1.05, -1.25), P(0.6, 1.05, 1.25), 0.26, 0x2a2c30, 0.42); F.sbarra(P(-0.6, 0.3, -0.8), P(-0.6, 0.3, 0.8), 0.18, 0x3c3e42);
  for (let k = 0; k < 5; k++) F.sbarra(P(0.745, 1.05, -1.1 + k * 0.45), P(0.745, 1.05, -0.9 + k * 0.45), 0.02, k % 2 ? 0xffffff : 0xc8161d, 0.34);
}
function lineaAerea(F, T, st, fili) {
  const ACCIAIO = 0x8b9196, ALTO = 211.75;
  for (const [x, za, zb] of st.portali) {
    for (const z of [za, zb]) {
      const y0 = 204.2;
      F.scatola(x, y0, y0 + 0.9, z, 1, 0, 0.8, 0.8, 0xb3b1aa);
      for (const o of [-0.17, 0.17]) F.sbarra([x + o, y0 + 0.8, z], [x + o * 0.6, ALTO + 0.9, z], 0.1, ACCIAIO);
      for (let k = 0; k < 12; k++) F.sbarra([x - 0.17 * (k % 2 ? 1 : -1), y0 + 1 + k * 0.6, z], [x + 0.17 * (k % 2 ? 1 : -1), y0 + 1.6 + k * 0.6, z], 0.05, ACCIAIO);
    }
    for (const h of [ALTO, ALTO + 0.55]) F.sbarra([x, h, za + 0.3], [x, h, zb - 0.3], 0.11, ACCIAIO);
    const n = Math.max(4, Math.round((za - zb) / 1.1));
    for (let k = 0; k < n; k++) { const z0 = za + (zb - za) * k / n, z1 = za + (zb - za) * (k + 1) / n; F.sbarra([x, ALTO, z0], [x, ALTO + 0.55, z1], 0.06, ACCIAIO); F.sbarra([x, ALTO, z1], [x, ALTO + 0.55, z1], 0.06, ACCIAIO); }
    T.figura([x - 0.09, ALTO + 0.02, za - 0.9], [x - 0.09, ALTO + 0.02, za - 0.35], [x - 0.09, ALTO + 0.55, za - 0.35], [x - 0.09, ALTO + 0.55, za - 0.9], RIQUADRI.alta);
  }
  for (const n of ["1", "2", "3", "4", "5"]) {
    const b = st.binari[n], fine = metriDaX(b, 1504.5 + st.dx), pali = [2.2];
    for (const q of st.portali) { const s = metriDaX(b, q[0]); if (s > 6 && s < b.lungo - 1) pali.push(s); }
    if (n === "1" || n === "2") for (let s = fine + 48; s < b.lungo; s += 48) pali.push(s);
    for (let k = 0; k + 1 < pali.length; k++) {
      const l = pali[k + 1] - pali[k], pezzi = Math.max(3, Math.round(l / 7));
      let prima = null;
      for (let i = 0; i <= pezzi; i++) {
        const q = sulBinario(b, pali[k] + l * i / pezzi), t = i / pezzi, filo = q[1] + 5.75, fune = filo + 1.15 - 4 * 0.75 * t * (1 - t);
        if (prima) { fili.push(prima[0], prima[1], prima[2], q[0], filo, q[2], prima[0], prima[3], prima[2], q[0], fune, q[2]); }
        if (i < pezzi) fili.push(q[0], filo, q[2], q[0], fune, q[2]);
        prima = [q[0], filo, q[2], fune];
      }
      const q = sulBinario(b, pali[k + 1]);      // sospensione con gli isolatori
      if (pali[k + 1] <= fine + 1) { F.sbarra([q[0], ALTO, q[2]], [q[0], q[1] + 6.95, q[2]], 0.05, 0x5a3a2a); F.sbarra([q[0], q[1] + 7.05, q[2]], [q[0], q[1] + 7.3, q[2]], 0.13, 0x6b3b26); F.sbarra([q[0], q[1] + 6.95, q[2] - 0.7], [q[0], q[1] + 5.85, q[2]], 0.05, ACCIAIO); }
      else if (n === "1") {      // piu' a est: pali singoli a sud del binario
        F.sbarra([q[0], q[1] - 0.6, q[2] + 3], [q[0], q[1] + 7.6, q[2] + 3], 0.24, ACCIAIO); F.sbarra([q[0], q[1] + 7, q[2] + 3], [q[0], q[1] + 7, q[2] - 5], 0.09, ACCIAIO);
        F.sbarra([q[0], q[1] + 7.5, q[2] + 3], [q[0], q[1] + 7, q[2] - 4.4], 0.05, ACCIAIO);
      }
    }
  }
}

// --- Bordi dei marciapiedi, segnaletica orizzontale, ringhiere --------------------------------------------------------------
function sopra(st, x, z, y) { const s = piazzaSotto(st.loc, x, z, y === undefined ? 205 : y); return s === null || s.differenza > 3 ? null : s; }
function striscia(F, st, x0, z0, x1, z1, largo, col, alza) {
  const l = Math.hypot(x1 - x0, z1 - z0), n = Math.max(1, Math.ceil(l / 1.5)), nx = -(z1 - z0) / l * largo / 2, nz = (x1 - x0) / l * largo / 2;
  let prima = null;
  for (let k = 0; k <= n; k++) {
    const x = x0 + (x1 - x0) * k / n, z = z0 + (z1 - z0) * k / n, a = sopra(st, x + nx, z + nz), b = sopra(st, x - nx, z - nz);
    const ora = a && b ? [[x + nx, a.y + (alza || 0.035), z + nz], [x - nx, b.y + (alza || 0.035), z - nz]] : null;
    if (prima && ora) F.quad(prima[0], ora[0], ora[1], prima[1], col);
    prima = ora;
  }
}
function bordi(F, S, st) {
  for (const [n, lato, x0, x1] of [["1", 1, 1208, 1436], ["2", -1, 1212, 1446], ["3", 1, 1234, 1446]]) {
    const b = st.binari[n], da = metriDaX(b, x0 + st.dx), a = metriDaX(b, x1 + st.dx);
    let prima = null;
    for (let s = da; s <= a; s += 1.5) {
      const q = sulBinario(b, s), g = function (o) { return [q[0] - q[4] * o * lato, q[2] + q[3] * o * lato]; };
      const w = g(2.0), sotto = sopra(st, w[0], w[1], q[1] + 0.6);
      const ok = sotto !== null && /binar/.test(sotto.nome);
      const y = ok ? sotto.y : 0, ora = ok ? { a: g(1.69), b: g(2.05), c: g(2.62), d: g(2.72), e: g(2.84), f: g(3.14), y: y, l: q[1] } : null;
      if (prima && ora) {
        const f = function (k, h, k2, h2, col) { S.quad([prima[k][0], prima.y + h, prima[k][1]], [ora[k][0], ora.y + h, ora[k][1]], [ora[k2][0], ora.y + h2, ora[k2][1]], [prima[k2][0], prima.y + h2, prima[k2][1]], col); };
        F.quad([prima.a[0], prima.l - 0.1, prima.a[1]], [ora.a[0], ora.l - 0.1, ora.a[1]], [ora.a[0], ora.y + 0.03, ora.a[1]], [prima.a[0], prima.y + 0.03, prima.a[1]], 0xa39e93);
        f("a", 0.03, "b", 0.03, 0xc3beb3);      // cordolo di cemento
        f("c", 0.034, "d", 0.034, 0xf2f2ee);      // linea di sicurezza
        f("e", 0.034, "f", 0.034, 0xd9d9d4);      // guida tattile
      }
      prima = ora;
    }
  }
  // stalli del posteggio e della piazza, strisce gialle dei bus
  const BIANCO = 0xe9e9e4, GIALLO = 0xe5c421, a = st.arredo;
  for (const q of a.stalli.concat([a.stalliPiazza])) {
    const l = Math.hypot(q[2] - q[0], q[3] - q[1]), ux = (q[2] - q[0]) / l, uz = (q[3] - q[1]) / l;
    striscia(S, st, q[0], q[1], q[2], q[3], 0.12, BIANCO);
    for (let s = 0; s <= l; s += 2.5) { const x = q[0] + ux * s, z = q[1] + uz * s; striscia(S, st, x, z, x - uz * q[4], z + ux * q[4], 0.12, BIANCO); }
  }
  const zeta = function (x0, z0, x1, z1) {      // fermata: zigzag giallo
    const l = Math.hypot(x1 - x0, z1 - z0), n = Math.round(l / 2.4), ux = (x1 - x0) / l, uz = (z1 - z0) / l;
    let p = [x0 + uz * 0.4, z0 - ux * 0.4];
    for (let k = 1; k <= n; k++) { const s = k * l / n, o = k % 2 ? -2 : -0.4, r = [x0 + ux * s - uz * o, z0 + uz * s + ux * o]; striscia(S, st, p[0] + st.dx, p[1] + st.dz, r[0] + st.dx, r[1] + st.dz, 0.14, GIALLO); p = r; }
  };
  zeta(1193, -359.6, 1226, -376.4); zeta(1218, -376.2, 1246, -390.4); zeta(1283, -377.4, 1300, -376.6);
  for (let k = 0; k < 6; k++) striscia(S, st, 1213.5 + k * 1.05 + st.dx, -371 - k * 1.9 + st.dz, 1217.6 + k * 1.05 + st.dx, -373 - k * 1.9 + st.dz, 0.55, GIALLO);      // passaggio pedonale
  // isola spartitraffico tra le due corsie dei bus
  for (const [x0, z0, x1, z1] of [[1201, -371.4, 1212, -377], [1219, -380.6, 1231, -386.8]]) {
    const l = Math.hypot(x1 - x0, z1 - z0), g = sopra(st, (x0 + x1) / 2 + st.dx, (z0 + z1) / 2 + st.dz);
    if (g) F.scatola((x0 + x1) / 2 + st.dx, g.y - 0.5, g.y + 0.14, (z0 + z1) / 2 + st.dz, (x1 - x0) / l, (z1 - z0) / l, l, 1.5, 0xb3b0a8, 0x9d8578);
  }
  for (const r of a.ringhiere) for (let i = 0; i + 3 < r.length; i += 2) {
    const l = Math.hypot(r[i + 2] - r[i], r[i + 3] - r[i + 1]), n = Math.max(1, Math.round(l / 1.8)), dx = (r[i + 2] - r[i]) / l, dz = (r[i + 3] - r[i + 1]) / l;
    F.scatola((r[i] + r[i + 2]) / 2, 204.2, 205, (r[i + 1] + r[i + 3]) / 2, dx, dz, l, 0.3, 0xaeaca5);      // muretto di cemento
    for (let k = 0; k <= n; k++) { const x = r[i] + dx * l * k / n, z = r[i + 1] + dz * l * k / n; F.sbarra([x, 204.9, z], [x, 206, z], 0.07, 0x4b5054, 0.05); }
    for (const h of [205.25, 205.5, 205.75, 206.02]) F.sbarra([r[i], h, r[i + 1]], [r[i + 2], h, r[i + 3]], 0.045, 0x4b5054);
  }
}

// --- Cartelli, orologi, panchine, cestini, tabelloni ----------------------------------------------------------------------------
function arredo(F, T, S, st, orologi) {
  const doppio = function (x, y, z, ux, uz, w, h, nome) {      // cartello leggibile dalle due parti
    const sin = [x - ux * w / 2, z - uz * w / 2], des = [x + ux * w / 2, z + uz * w / 2], nx = -uz * 0.05, nz = ux * 0.05;
    F.scatola(x, y, y + h, z, ux, uz, w + 0.05, 0.09, 0x202226);
    T.figura([sin[0] + nx, y + 0.02, sin[1] + nz], [des[0] + nx, y + 0.02, des[1] + nz], [des[0] + nx, y + h - 0.02, des[1] + nz], [sin[0] + nx, y + h - 0.02, sin[1] + nz], RIQUADRI[nome]);
    T.figura([des[0] - nx, y + 0.02, des[1] - nz], [sin[0] - nx, y + 0.02, sin[1] - nz], [sin[0] - nx, y + h - 0.02, sin[1] - nz], [des[0] - nx, y + h - 0.02, des[1] - nz], RIQUADRI[nome]);
  };
  const ghisa = st.arredo.colonne.filter(function (c) { return c.tipo === "ghisa"; }), acciaio = st.arredo.colonne.filter(function (c) { return c.tipo === "acciaio"; });
  const appendi = function (x, z, y) { for (const o of [-0.5, 0.5]) F.sbarra([x, y, z + o], [x, 209.5, z + o], 0.04, FERRO); };
  // cartelli "Locarno" paralleli ai binari, sulle colonne
  ghisa.forEach(function (c, k) {
    if (k % 3 === 1) doppio(c.x, 207.35, c.z - 0.2, 0.9985, 0.0545, 1.75, 0.34, "locarno");
    if (k % 6 === 3) orologi.push({ p: [c.x + 1.6, 208.1, c.z + 1], n: [-1, 0], r: 0.42, due: true });
    if (k % 5 === 2) { appendi(c.x + 2, c.z + 1.2, 208.5); doppio(c.x + 2, 208.05, c.z + 0.9, 0, 1, 0.5, 0.5, "n1"); doppio(c.x + 2, 208.05, c.z + 1.45, 0, 1, 0.5, 0.5, "n" + "ABC"[Math.min(2, Math.floor(k / 8))]); }
    if (k === 1 || k === 12) { appendi(c.x + 1, c.z + 1.6, 208.5); doppio(c.x + 1, 207.9, c.z + 1.6, 0, 1, 2.6, 0.55, "tab1"); }
  });
  acciaio.forEach(function (c, k) {
    if (k % 2 === 1) for (const o of [-0.24, 0.24]) doppio(c.x, 207.35, c.z + o, 0.9985, 0.0545, 1.75, 0.34, "locarno");
    if (k % 6 === 1) orologi.push({ p: [c.x + 1.5, 208.1, c.z], n: [-1, 0], r: 0.42, due: true });
    if (k % 4 === 0) for (const [o, t] of [[-1.35, "n3"], [-0.8, "n" + "ABC"[Math.min(2, Math.floor(k / 7))]], [0.8, "n" + "ABC"[Math.min(2, Math.floor(k / 7))]], [1.35, "n2"]]) { F.sbarra([c.x + 0.9, 208.4, c.z + o], [c.x + 0.9, 209.4, c.z + o], 0.04, FERRO); doppio(c.x + 0.9, 207.95, c.z + o, 0, 1, 0.5, 0.5, t); }
    if (k === 0 || k === 9) for (const [o, t] of [[-1.55, "tab3"], [1.55, "tab2"]]) { F.sbarra([c.x - 0.6, 208.4, c.z + o], [c.x - 0.6, 209.4, c.z + o], 0.06, FERRO); doppio(c.x - 0.6, 207.95, c.z + o, 0, 1, 2.5, 0.52, t); }
  });
  const panca = function (x, z, ux, uz) {
    const s = sopra(st, x, z); if (!s) return;
    const y = s.y;
    for (const o of [-0.7, 0.7]) F.scatola(x + ux * o, y, y + 0.42, z + uz * o, ux, uz, 0.08, 0.45, 0x55585c);
    for (let k = 0; k < 4; k++) F.scatola(x - uz * (-0.18 + k * 0.12), y + 0.42, y + 0.46, z + ux * (-0.18 + k * 0.12), ux, uz, 1.8, 0.09, 0x8a5a35);
    for (let k = 0; k < 2; k++) F.scatola(x + uz * 0.24, y + 0.62 + k * 0.16, y + 0.73 + k * 0.16, z - ux * 0.24, ux, uz, 1.8, 0.04, 0x8a5a35);
  };
  const cestino = function (x, z) { const s = sopra(st, x, z); if (s) { F.scatola(x, s.y, s.y + 1.05, z, 0.9985, 0.0545, 1.5, 0.5, 0x9a9da0); [0x2c5fa8, 0xd9b51c, 0x3b8a4a, 0x55585c].forEach(function (c, k) { F.scatola(x - 0.54 + k * 0.36, s.y + 0.82, s.y + 0.98, z + 0.24, 1, 0, 0.3, 0.06, c); }); } };
  const pannello = function (x, z, nome, ux, uz) { const s = sopra(st, x, z); if (s) { F.sbarra([x - ux * 0.62, s.y, z - uz * 0.62], [x - ux * 0.62, s.y + 2.1, z - uz * 0.62], 0.06, 0x8d9195); F.sbarra([x + ux * 0.62, s.y, z + uz * 0.62], [x + ux * 0.62, s.y + 2.1, z + uz * 0.62], 0.06, 0x8d9195); doppio(x, s.y + 0.55, z, ux, uz, 1.1, 1.5, nome); } };
  ghisa.forEach(function (c, k) { if (k % 4 === 1 && k > 8) panca(c.x + 3, c.z + 2.2, 0.9985, 0.0545); if (k % 6 === 4) cestino(c.x + 1, c.z + 1.4); if (k % 7 === 5) pannello(c.x + 2.8, c.z + 0.9, k % 2 ? "manifesto" : "info", 0.9985, 0.0545); });
  acciaio.forEach(function (c, k) { if (k % 3 === 1) { panca(c.x + 3.4, c.z + 0.25, 0.9985, 0.0545); panca(c.x + 3.4, c.z - 0.35, -0.9985, -0.0545); } if (k % 5 === 2) cestino(c.x + 1.9, c.z); if (k === 0 || k === 13) pannello(c.x + 1.8, c.z, "info", 0.9985, 0.0545); });
  // le due fontanelle del marciapiede 2-3 (posizioni di OpenStreetMap)
  for (const [x, z] of st.arredo.fontanelle) {
    const s = sopra(st, x, z); if (!s) continue;
    F.tubo(x, s.y, s.y + 0.85, z, 0.16, 0.12, 0x9a9da0, 10); F.tubo(x, s.y + 0.85, s.y + 0.95, z, 0.14, 0.24, 0xb9bcbe, 12);
  }
  // sotto la galleria: panchine alle fermate, manifesti, taxi
  for (const z of [-317, -325, -333, -341]) { panca(1177.4 + (-314 - z) * 0.053 + st.dx + 1.2, z + st.dz, 0.05, -1); }
  pannello(1181.8 + st.dx, -315.4 + st.dz, "manifesto", 1, 0); pannello(1184 + st.dx, -350.5 + st.dz, "info", 0.05, -1);
  for (const [x, z, n] of [[1216.6, -325.2, "taxi"], [1184.6, -309, "P"], [1277.5, -386, "P"]]) {
    const s = sopra(st, x + st.dx, z + st.dz); if (!s) continue;
    F.sbarra([x + st.dx, s.y, z + st.dz], [x + st.dx, s.y + 2.8, z + st.dz], 0.07, 0x9a9da0); doppio(x + st.dx, s.y + 2.1, z + st.dz, 0.95, -0.3, 0.62, 0.62, n);
  }
  // lampioni del piazzale (testa chiara che si accende di notte: materiale "S")
  for (const [x, z, h] of [[1204, -327.4, 4.5], [1222, -324.4, 4.5], [1243, -323.6, 4.5], [1262, -322.6, 4.5], [1295.6, -396.5, 9], [1330, -394.2, 9], [1368, -390, 9], [1402, -386, 9], [1438, -384, 9], [1400, -374, 9]]) {
    const s = sopra(st, x + st.dx, z + st.dz); if (!s) continue;
    F.tubo(x + st.dx, s.y - 0.1, s.y + h, z + st.dz, 0.09, 0.06, 0x9a9da0, 6); F.tubo(x + st.dx, s.y + h, s.y + h + 0.14, z + st.dz, 0.14, 0.5, 0x8d9195, 10); st.luci.tubo(x + st.dx, s.y + h - 0.06, s.y + h, z + st.dz, 0.4, 0.4, 0xffffff, 10);
    st.lampade.push({ x: x + st.dx, y: s.y + h - 0.06, z: z + st.dz, suolo: s.y });
  }
}

// --- Treni, bus, auto ------------------------------------------------------------------------------------------------------------
function treni(F, T, V, st) {
  const TINTE = { tilo: [0xd9d6cd, 0xa3202e, 0x9c9d9a], rame: [0x8d5a3b, 0x6e4128, 0x6f655e] };
  for (const c of st.arredo.treni) {
    const [corpo, spalla, tetto] = TINTE[c.tipo], m = 1.42, l = c.lungo / 2 - 0.25;
    const P = function (s, h, o) { return [c.x + c.ux * s - c.uz * o, c.y + h, c.z + c.uz * s + c.ux * o]; };
    const naso = 2.3, a = c.capo === -1 ? -l + naso : -l, b = c.capo === 1 ? l - naso : l;
    const profilo = [[m, 3.3], [m * 0.9, 3.72], [m * 0.6, 3.98], [0, 4.06], [-m * 0.6, 3.98], [-m * 0.9, 3.72], [-m, 3.3]];
    for (const o of [-m, m]) {
      const u0 = (a + l) / (2 * l), u1 = (b + l) / (2 * l), q = RIQUADRI[c.tipo], w = q[2] - q[0];
      // la fiancata si legge da sinistra a destra da entrambe le parti
      if (o > 0) T.figura(P(a, 0.3, o), P(b, 0.3, o), P(b, 3.3, o), P(a, 3.3, o), [q[0] + w * u0, q[1], q[0] + w * u1, q[3]], LIVREA);
      else T.figura(P(b, 0.3, o), P(a, 0.3, o), P(a, 3.3, o), P(b, 3.3, o), [q[0] + w * (1 - u1), q[1], q[0] + w * (1 - u0), q[3]], LIVREA);
    }
    for (let k = 0; k + 1 < profilo.length; k++) F.quad(P(a, profilo[k][1], profilo[k][0]), P(b, profilo[k][1], profilo[k][0]), P(b, profilo[k + 1][1], profilo[k + 1][0]), P(a, profilo[k + 1][1], profilo[k + 1][0]), k === 0 || k === 5 ? spalla : tetto);
    F.quad(P(a, 0.3, -m), P(b, 0.3, -m), P(b, 0.3, m), P(a, 0.3, m), 0x222428);
    for (const [s, capo] of [[a, c.capo === -1], [b, c.capo === 1]]) {
      const v = s === a ? -1 : 1;
      if (!capo) {      // testata piatta e soffietto
        for (let k = 0; k + 1 < profilo.length; k++) F.tri(P(s, profilo[k][1], profilo[k][0]), P(s, profilo[k + 1][1], profilo[k + 1][0]), P(s, 3.3, 0), 0x2a2c30);
        F.quad(P(s, 0.3, -m), P(s, 0.3, m), P(s, 3.3, m), P(s, 3.3, -m), 0x2a2c30);
        F.quad(P(s, 0.6, -0.9), P(s + v * 0.27, 0.6, -0.9), P(s + v * 0.27, 3.1, -0.9), P(s, 3.1, -0.9), 0x1c1e21); F.quad(P(s, 0.6, 0.9), P(s + v * 0.27, 0.6, 0.9), P(s + v * 0.27, 3.1, 0.9), P(s, 3.1, 0.9), 0x1c1e21);
        F.quad(P(s, 3.1, -0.9), P(s + v * 0.27, 3.1, -0.9), P(s + v * 0.27, 3.1, 0.9), P(s, 3.1, 0.9), 0x1c1e21);
        continue;
      }
      // muso: punta bassa e arrotondata, parabrezza inclinato
      const n = s + v * naso, muso = c.tipo === "tilo" ? 0xb3161e : corpo;
      const basso = [P(s, 0.3, -m), P(n - v * 0.5, 0.3, -m * 0.8), P(n, 0.3, 0), P(n - v * 0.5, 0.3, m * 0.8), P(s, 0.3, m)], medio = [P(s, 1.7, -m), P(n - v * 0.45, 1.6, -m * 0.8), P(n, 1.6, 0), P(n - v * 0.45, 1.6, m * 0.8), P(s, 1.7, m)], alto = [P(s, 3.3, -m), P(n - v * 1.4, 3.25, -m * 0.72), P(n - v * 1.2, 3.3, 0), P(n - v * 1.4, 3.25, m * 0.72), P(s, 3.3, m)];
      for (let k = 0; k < 4; k++) { F.quad(basso[k], basso[k + 1], medio[k + 1], medio[k], muso); (k === 0 || k === 3 ? F : V).quad(medio[k], medio[k + 1], alto[k + 1], alto[k], k === 0 || k === 3 ? corpo : 0xffffff); }
      const cima = [P(s, 3.72, -m * 0.9), P(s, 3.98, -m * 0.6), P(s, 4.06, 0), P(s, 3.98, m * 0.6), P(s, 3.72, m * 0.9)];
      F.quad(alto[0], alto[1], cima[1], cima[0], spalla); F.quad(alto[1], alto[2], cima[2], cima[1], spalla); F.quad(alto[2], alto[3], cima[3], cima[2], spalla); F.quad(alto[3], alto[4], cima[4], cima[3], spalla);
      for (const o of [-0.75, 0.75]) { const f = P(n - v * 0.28, 1.25, o); st.luci.scatola(f[0], f[1], f[1] + 0.14, f[2], c.uz, -c.ux, 0.3, 0.16, 0xffffff); }
      F.sbarra(P(n - v * 0.1, 0.75, -0.2), P(n + v * 0.12, 0.75, -0.2), 0.36, 0x26282b); F.sbarra(P(n - v * 0.1, 0.75, 0.2), P(n + v * 0.12, 0.75, 0.2), 0.36, 0x26282b);
    }
    // carrelli, casse sul tetto, pantografo
    for (const s of [-l + 3.2, l - 3.2]) {
      F.scatola(P(s, 0, 0)[0], c.y + 0.2, c.y + 0.62, P(s, 0, 0)[2], c.ux, c.uz, 3.2, 2.3, 0x25272b);
      for (const d of [-1.05, 1.05]) for (const o of [-0.76, 0.76]) {
        const N = 10; for (let k = 0; k < N; k++) { const w0 = k / N * 6.2832, w1 = (k + 1) / N * 6.2832, q = function (w) { return P(s + d + Math.cos(w) * 0.42, 0.43 + Math.sin(w) * 0.42, o * 1.07); }; F.tri(P(s + d, 0.43, o * 1.07), q(w0), q(w1), 0x55504b); }
      }
    }
    for (const s of [-l * 0.45, l * 0.42]) F.scatola(P(s, 0, 0)[0], c.y + 3.95, c.y + 4.22, P(s, 0, 0)[2], c.ux, c.uz, 3.4, 1.5, 0x85888a);
    if (c.capo === -1 || (c.tipo === "rame" && c.capo === 1)) { const s = l * 0.05; for (const o of [-0.5, 0.5]) { F.sbarra(P(s, 4.1, o), P(s + 1.3, 4.9, o * 0.8), 0.05, 0x7a2f2a); F.sbarra(P(s + 1.3, 4.9, o * 0.8), P(s + 0.2, 5.52, o), 0.04, 0x7a2f2a); } F.sbarra(P(s + 0.2, 5.54, -0.8), P(s + 0.2, 5.54, 0.8), 0.07, 0x33363a); }
  }
}
function autobus(F, T, V, st) {
  for (const c of st.arredo.bus) {
    const g = sopra(st, c.x, c.z); if (!g) continue;
    const y = g.y, m = 1.27, fart = c.tipo === "fart", n = fart ? "busFart" : "busPosta", tetto = fart ? 0xe9e1c4 : 0xf1efe8;
    const P = function (s, h, o) { return [c.x + c.ux * s - c.uz * o, y + h, c.z + c.uz * s + c.ux * o]; };
    const pezzi = fart ? [[-c.lungo / 2, 0.2, 0, 0.45], [1.2, c.lungo / 2, 0.52, 1]] : [[-c.lungo / 2, c.lungo / 2, 0, 1]];
    const q = RIQUADRI[n], w = q[2] - q[0];
    for (const [a, b, u0, u1] of pezzi) {
      T.figura(P(a, 0.32, m), P(b, 0.32, m), P(b, 3, m), P(a, 3, m), [q[0] + w * u0, q[1], q[0] + w * u1, q[3]], LIVREA);
      T.figura(P(b, 0.32, -m), P(a, 0.32, -m), P(a, 3, -m), P(b, 3, -m), [q[0] + w * (1 - u1), q[1], q[0] + w * (1 - u0), q[3]], LIVREA);
      F.quad(P(a, 3, -m), P(b, 3, -m), P(b, 3.06, m * 0.96), P(a, 3.06, m * 0.96), tetto); F.quad(P(a, 0.32, -m), P(b, 0.32, -m), P(b, 0.32, m), P(a, 0.32, m), 0x1b1d20);
      for (const s of [a, b]) F.quad(P(s, 0.32, -m), P(s, 0.32, m), P(s, 3, m), P(s, 3, -m), fart ? 0x1f6fc4 : 0xf7c600);
      const x = P((a + b) / 2, 0, 0); F.scatola(x[0], y + 3.05, y + 3.28, x[2], c.ux, c.uz, (b - a) * 0.55, 1.7, tetto);
    }
    const f = c.lungo / 2 + 0.02, k = RIQUADRI[fart ? "musoFart" : "musoPosta"];
    T.figura(P(f, 0.32, m), P(f, 0.32, -m), P(f, 3, -m), P(f, 3, m), k, LIVREA);
    V.quad(P(-c.lungo / 2 - 0.02, 1.55, -1.05), P(-c.lungo / 2 - 0.02, 1.55, 1.05), P(-c.lungo / 2 - 0.02, 2.7, 1.05), P(-c.lungo / 2 - 0.02, 2.7, -1.05), 0xffffff);
    for (const o of [-1, 1]) F.sbarra(P(-c.lungo / 2 - 0.03, 0.8, o), P(-c.lungo / 2 - 0.03, 1.2, o), 0.14, 0xb5161c);
    if (fart) F.prisma([P(0.1, 0, -1.15), P(1.3, 0, -1.15), P(1.3, 0, 1.15), P(0.1, 0, 1.15)].flatMap(function (v) { return [v[0], v[2]]; }), y + 0.4, y + 2.95, 0x5d6063);
    for (const s of fart ? [-c.lungo / 2 + 2.6, -1.9, c.lungo / 2 - 2.7] : [-c.lungo / 2 + 3, c.lungo / 2 - 2.7]) for (const o of [-1, 1]) for (let i = 0; i < 12; i++) {
      const a0 = i / 12 * 6.2832, a1 = (i + 1) / 12 * 6.2832, r = function (a, R, d) { return P(s + Math.cos(a) * R, 0.48 + Math.sin(a) * R, o * (m + d)); };
      F.tri(P(s, 0.48, o * (m + 0.02)), r(a0, 0.48, 0.02), r(a1, 0.48, 0.02), 0x17181a); F.tri(P(s, 0.48, o * (m + 0.03)), r(a0, 0.28, 0.03), r(a1, 0.28, 0.03), 0xb9b6a6);
    }
  }
}
// Auto parcheggiata generica (una forma sola, sette colori): cofano, abitacolo di vetro, ruote
function formaAuto() {
  const F = new Forma(), B = 0xffffff, N = 0x14171b, m = 0.88;
  const lato = [[-2.05, 0.32], [2.1, 0.32], [2.12, 0.72], [1.95, 0.86], [1.0, 0.98], [-1.85, 1.02], [-2.08, 0.85]];
  const fascia = function (a, b, col, wa, wb) { F.quad([a[0], a[1], -wa], [b[0], b[1], -wb], [b[0], b[1], wb], [a[0], a[1], wa], col); };
  for (let k = 0; k < lato.length; k++) fascia(lato[k], lato[(k + 1) % lato.length], k === 0 ? N : B, m, m);
  for (const s of [-1, 1]) for (let k = 1; k + 1 < lato.length; k++) F.tri([lato[0][0], lato[0][1], s * m], [lato[k][0], lato[k][1], s * m], [lato[k + 1][0], lato[k + 1][1], s * m], B);
  const cab = [[1.0, 0.98], [0.25, 1.44], [-1.25, 1.46], [-1.85, 1.02]], w = [0.84, 0.66, 0.66, 0.84];
  fascia(cab[0], cab[1], N, w[0], w[1]); fascia(cab[1], cab[2], B, w[1], w[2]); fascia(cab[2], cab[3], N, w[2], w[3]);
  for (const s of [-1, 1]) F.quad(...cab.map(function (q, k) { return [q[0], q[1], s * w[k]]; }), N);
  for (const x of [-1.3, 1.32]) for (const s of [-1, 1]) for (let i = 0; i < 10; i++) { const a = i / 10 * 6.2832, b = (i + 1) / 10 * 6.2832; F.tri([x, 0.32, s * 0.9], [x + Math.cos(a) * 0.32, 0.32 + Math.sin(a) * 0.32, s * 0.9], [x + Math.cos(b) * 0.32, 0.32 + Math.sin(b) * 0.32, s * 0.9], N); F.tri([x, 0.32, s * 0.91], [x + Math.cos(a) * 0.19, 0.32 + Math.sin(a) * 0.19, s * 0.91], [x + Math.cos(b) * 0.19, 0.32 + Math.sin(b) * 0.19, s * 0.91], 0x9a9da0); }
  for (const s of [-0.62, 0.62]) { F.quad([2.13, 0.6, s - 0.17], [2.13, 0.6, s + 0.17], [2.05, 0.76, s + 0.17], [2.05, 0.76, s - 0.17], 0xf5f2e4); F.quad([-2.09, 0.7, s - 0.17], [-2.09, 0.7, s + 0.17], [-2.09, 0.84, s + 0.17], [-2.09, 0.84, s - 0.17], 0xb5161c); }
  return F;
}

// --- Verde: la palma delle Canarie con l'aiuola, le bandiere, il cedro alto 30 metri accanto al binario 1 ------------------------------
let seme = 5;
function caso() { seme = (seme * 16807) % 2147483647; return seme / 2147483647; }
function verde(F, T, st, terreno) {
  const [x, z] = st.arredo.palma, y = quotaTerreno(terreno, x, z);
  F.tubo(x, y - 0.4, y + 0.35, z, 3.1, 2.9, 0x8d8a83, 18); F.tubo(x, y + 0.3, y + 0.42, z, 2.8, 2.6, 0x4a6a33, 18);
  for (let k = 0; k < 46; k++) { const a = caso() * 6.283, r = 1.2 + caso() * 1.4; F.tubo(x + Math.cos(a) * r, y + 0.4, y + 0.62 + caso() * 0.3, z + Math.sin(a) * r, 0.2, 0.05, [0xd23b2e, 0xe8c12c, 0x3f7a34, 0xd86a9a][k % 4], 5); }
  for (let k = 0; k < 12; k++) F.tubo(x, y + 0.4 + k * 0.3, y + 0.72 + k * 0.3, z, 0.46, 0.38, k % 2 ? 0x6d5640 : 0x5e4a37, 10);
  const cima = y + 4.1;
  for (let k = 0; k < 74; k++) {      // fronde lunghe 4,5 m, ad arco; foglioline a nastro sui due lati
    const giro = k * 2.39996, su = 1.25 - 1.55 * (k / 74), L = 4 + caso() * 0.8;
    let r = 0.1, h = cima + 0.1, w = su, prima = null;
    for (let i = 0; i <= 8; i++) {
      const q = [x + Math.cos(giro) * r, h, z + Math.sin(giro) * r], m = 0.6 * Math.sin(Math.PI * Math.min(0.12 + i / 8.6, 1)), sx = -Math.sin(giro) * m, sz = Math.cos(giro) * m;
      if (prima) for (const lato of [-1, 1]) F.quad(prima.q, q, [q[0] + sx * lato, q[1] - m * 0.55, q[2] + sz * lato], [prima.q[0] + prima.sx * lato, prima.q[1] - prima.m * 0.55, prima.q[2] + prima.sz * lato], k % 3 ? 0x3f5a28 : 0x4f6b30);
      prima = { q: q, sx: sx, sz: sz, m: m };
      r += Math.cos(w) * L / 8; h += Math.sin(w) * L / 8; w -= 0.27;
    }
  }
  for (let k = 0; k < 5; k++) { const a = k * 1.26; F.tubo(x + Math.cos(a) * 0.8, cima - 1, cima - 0.1, z + Math.sin(a) * 0.8, 0.14, 0.34, 0xc9771f, 6); }
  // bandiere
  st.arredo.bandiere.forEach(function (b, k) {
    const s = sopra(st, b[0], b[1], 204), y0 = s ? s.y : quotaTerreno(terreno, b[0], b[1]);
    F.tubo(b[0], y0 - 0.3, y0 + 9, b[1], 0.07, 0.035, 0xc9ccce, 6);
    let p = null;
    for (let i = 0; i <= 5; i++) {
      const o = i / 5, q = [b[0] + 0.05 + o * 0.5, b[1] + Math.sin(o * 5 + k) * 0.1 + o * 0.28], h = -o * 0.55;
      if (p) { const u = RIQUADRI["b" + k]; T.figura([p[0], y0 + 6.9 + p[3], p[1]], [q[0], y0 + 6.9 + h, q[1]], [q[0], y0 + 8.8 + h, q[1]], [p[0], y0 + 8.8 + p[3], p[1]], [u[0] + (u[2] - u[0]) * p[2], u[1], u[0] + (u[2] - u[0]) * o, u[3]]); }
      p = [q[0], q[1], o, h];
    }
  });
  // aiuola rotonda in mezzo alla piazza, con il lampione
  const a = st.arredo.aiuola, g = sopra(st, a[0], a[1], 203.5);
  if (g) {
    F.tubo(a[0], g.y - 0.3, g.y + 0.32, a[1], 2.35, 2.25, 0xa9a7a2, 20); F.tubo(a[0], g.y + 0.3, g.y + 0.4, a[1], 2.1, 1.9, 0x4f7436, 20);
    for (let k = 0; k < 20; k++) { const w = caso() * 6.283, r = 0.5 + caso() * 1.2; F.tubo(a[0] + Math.cos(w) * r, g.y + 0.35, g.y + 0.7 + caso() * 0.5, a[1] + Math.sin(w) * r, 0.32, 0.1, k % 3 ? 0x47702f : 0x6b8f3d, 6); }
    F.tubo(a[0], g.y, g.y + 6, a[1], 0.09, 0.06, 0x9a9da0, 6);
    for (const o of [-0.7, 0.7]) { F.sbarra([a[0], g.y + 5.9, a[1]], [a[0] + o, g.y + 6, a[1]], 0.05, 0x9a9da0); st.luci.tubo(a[0] + o, g.y + 5.8, g.y + 6.05, a[1], 0.2, 0.24, 0xffffff, 8); }
    st.lampade.push({ x: a[0], y: g.y + 5.8, z: a[1], suolo: g.y });
  }
  // cedro: tronco e palchi orizzontali larghi, piu' stretti verso la cima (misurato: cima a 234,6 m)
  const cx = 1329.4 + st.dx, cz = -331.6 + st.dz, cy = quotaTerreno(terreno, cx, cz), alto = 234.4 - cy;
  F.tubo(cx, cy - 0.5, cy + alto * 0.5, cz, 0.75, 0.45, 0x5b4a3c, 9); F.tubo(cx, cy + alto * 0.5, cy + alto * 0.96, cz, 0.45, 0.1, 0x5b4a3c, 7);
  for (let k = 0; k < 120; k++) {
    const t = 0.2 + 0.78 * Math.pow(k / 120, 0.9), R = 7.2 * Math.sqrt(Math.max(0.02, 1 - Math.pow((t - 0.2) / 0.82, 2.2))), w = k * 2.39996 + caso() * 0.4, r = R * (0.35 + 0.5 * caso()), yy = cy + alto * t, px = cx + Math.cos(w) * r, pz = cz + Math.sin(w) * r, l = 1.3 + R * 0.24, col = [0x2f4a35, 0x39573d, 0x273f2f, 0x456345][k % 4];
    F.sbarra([cx, yy - 0.7, cz], [px, yy, pz], 0.12, 0x5b4a3c);
    const N = 9, giro = [];
    for (let i = 0; i < N; i++) { const a0 = i / N * 6.283, q = l * (0.72 + caso() * 0.5); giro.push([px + Math.cos(a0) * q, yy - 0.25 - caso() * 0.45, pz + Math.sin(a0) * q]); }
    for (let i = 0; i < N; i++) { F.tri([px, yy + 0.55, pz], giro[i], giro[(i + 1) % N], col); F.tri([px, yy - 0.5, pz], giro[i], giro[(i + 1) % N], 0x203326); }
  }
}

// Texture della massicciata: pietrisco grigio scuro (la usa locarno_disegno.js)
export function disegnaMassicciata(tela, grigio, caso1) {
  const [c, g] = tela("#4e4a45");
  for (let k = 0; k < 15000; k++) {
    const x = caso1() * 1024, y = caso1() * 1024, r = 3 + caso1() * 5;
    g.fillStyle = grigio(62, 88, caso1() < 0.25 ? 9 : 3);
    g.beginPath();
    for (let i = 0; i < 5; i++) { const a = i * 1.2566 + caso1() * 0.7; g.lineTo(x + Math.cos(a) * r, y + Math.sin(a) * r * 0.8); }
    g.fill();
  }
  return c;
}

export function aggiungiStazione(scena, loc, terreno, ambiente) {
  const st = loc.stazione;
  if (!st) return null;
  st.loc = loc;
  const mappa = creaTavola();
  const grandi = new THREE.Group(), fini = new THREE.Group();
  const muri = new Forma(), dettagli = new Forma(), vetri = new Forma(), scritte = new Forma(), lucide = new Forma(), segni = new Forma(), traverse = [], fili = [], orologi = [];
  st.luci = new Forma();
  st.lampade = [];      // { x, y, z, suolo, forza }: chiazze di luce e luci vere (grafica/emissive.js)

  edificio(muri, vetri, scritte, st, orologi);
  tettoie(muri, st.luci, st);
  minori(muri, vetri, scritte, st, terreno);
  treni(muri, scritte, vetri, st);
  autobus(muri, scritte, vetri, st);
  verde(muri, scritte, st, terreno);
  lineaAerea(muri, scritte, st, fili);
  binari(dettagli, lucide, st, traverse);
  for (const q of st.arredo.respingenti) respingente(dettagli, q);
  bordi(dettagli, segni, st);
  arredo(dettagli, scritte, segni, st, orologi);
  for (const o of orologi) {      // quadranti (le lancette sono a parte: segnano l'ora del gioco)
    const ux = -o.n[1], uz = o.n[0];
    for (const v of o.due ? [1, -1] : [1]) {
      const c = [o.p[0] + o.n[0] * 0.08 * v, o.p[1], o.p[2] + o.n[1] * 0.08 * v], P = function (a, b) { return [c[0] - ux * a * v * o.r, c[1] + b * o.r, c[2] - uz * a * v * o.r]; };
      scritte.figura(P(1, -1), P(-1, -1), P(-1, 1), P(1, 1), RIQUADRI.orologio);
    }
    dettagli.scatola(o.p[0], o.p[1] - o.r, o.p[1] + o.r, o.p[2], ux, uz, o.r * 2, o.due ? 0.15 : 0.1, 0x24262a);
    if (o.due) dettagli.sbarra([o.p[0], o.p[1] + o.r, o.p[2]], [o.p[0], 209.5, o.p[2]], 0.05, 0x24262a);
  }

  const opaco = function (nome, ruvido, extra) {
    const m = new THREE.MeshStandardMaterial(Object.assign({ vertexColors: true, roughness: ruvido, metalness: 0, side: THREE.DoubleSide }, extra || {}));
    if (nome === "segni") aggiungiDettaglio(m, { macchie: 0.08, grana: 0.1, rugosita: 0.1, rilievo: 0, nome: "arresto" });
    else vestiPBR(m, nome === "muri" ? "intonaco" : "metalloVerniciato", nome === "muri" ? {} : { proiezione: "pareti" });
    if (ambiente) aggiungiMeteo(m, ambiente, { neve: nome === "muri" ? 0.8 : 0, bagnato: 0.7 });
    return m;
  };
  // vetri, neon e tavole si accendono secondo la scala comune (grafica/emissive_scala.js)
  const vetro = collegaEmissivo(creaMaterialePBR("vetro", { color: 0x2b3942, roughness: 0.12, metalness: 0.35, side: THREE.DoubleSide }), "vetroStazione");
  const luce = collegaEmissivo(creaMaterialePBR("plastica", { color: 0xe9ebea, roughness: 0.6, side: THREE.DoubleSide }), "neonPensilina");
  const tavola = collegaEmissivo(creaMaterialePBR("cartello", { map: mappa, roughness: 0.5, side: THREE.DoubleSide, emissiveMap: mappa }), "schermo");
  // il colore dei vertici dice quanto si illumina: cartelli e orologi tutto, fiancate di treni e bus (LIVREA) solo un riflesso
  concatena(tavola, function () { return "|tavole-stazione"; }, function (shader) {
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute vec3 color;\nvarying float vQuanto;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvQuanto = color.r;");
    shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying float vQuanto;").replace("#include <emissivemap_fragment>", "#include <emissivemap_fragment>\ntotalEmissiveRadiance *= vQuanto;");
  });
  grandi.add(muri.mesh(opaco("muri", 0.85), true), vetri.mesh(vetro), scritte.mesh(tavola), st.luci.mesh(luce));
  fini.add(dettagli.mesh(opaco("dettagli", 0.75), true), lucide.mesh(creaMaterialePBR("acciaio", { vertexColors: true, roughness: 0.28, metalness: 0.8, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -7, polygonOffsetUnits: -7 })), segni.mesh(opaco("segni", 0.8, { polygonOffset: true, polygonOffsetFactor: -5, polygonOffsetUnits: -5 })));

  const linee = new THREE.BufferGeometry();
  linee.setAttribute("position", new THREE.Float32BufferAttribute(fili, 3));
  linee.computeBoundingSphere();
  fini.add(new THREE.LineSegments(linee, new THREE.LineBasicMaterial({ color: 0x2a2622 })));

  // traverse (legno e cemento) e auto: copie della stessa forma
  const matrice = new THREE.Matrix4(), giro = new THREE.Quaternion(), su = new THREE.Vector3(0, 1, 0), uno = new THREE.Vector3(1, 1, 1), pos = new THREE.Vector3(), col = new THREE.Color();
  const copie = function (forma, materiale, lista, colora) {
    const m = new THREE.InstancedMesh(forma, materiale, lista.length);
    lista.forEach(function (o, i) {
      matrice.compose(pos.set(o.x, o.y, o.z), giro.setFromAxisAngle(su, o.angolo), uno.setScalar(o.s || 1));
      m.setMatrixAt(i, matrice);
      m.setColorAt(i, colora(o, i));
    });
    m.computeBoundingSphere();
    m.receiveShadow = true;
    fini.add(m);
    return m;
  };
  const traversa = new THREE.BoxGeometry(0.25, 0.2, 2.6);
  traversa.translate(0, 0.05, 0);
  // (il pietrisco e' disegnato con polygonOffset: senza lo stesso scarto da lontano coprirebbe traverse e rotaie)
  copie(traversa, creaMaterialePBR("legnoMobile", { roughness: 0.95, polygonOffset: true, polygonOffsetFactor: -5, polygonOffsetUnits: -5 }), traverse, function (o, i) { return o.cemento ? col.setHex(0x97938a).multiplyScalar(0.9 + (i * 7 % 10) / 60) : col.setHex(0x5b4a3b).multiplyScalar(0.8 + (i * 13 % 17) / 34); });
  const COLORI = [0xd9dadb, 0x1b1d20, 0x8d9195, 0xa81c20, 0x24406e, 0x4d5257, 0xe9e9e6];
  const auto = [];
  for (const a of st.arredo.auto) { const s = sopra(st, a.x, a.z, 204.5); if (s) auto.push({ x: a.x, y: s.y + 0.02, z: a.z, angolo: Math.atan2(-a.uz, a.ux), s: a.s, colore: a.colore }); }
  const forma = formaAuto().mesh(new THREE.MeshBasicMaterial()).geometry;
  copie(forma, creaMaterialePBR("carrozzeria", { vertexColors: true, roughness: 0.35, metalness: 0.25, side: THREE.DoubleSide }), auto, function (o) { return col.setHex(COLORI[o.colore]); }).castShadow = true;

  // lancette
  st.lancette = [];
  const nero = creaMaterialePBR("metalloVerniciato", { color: 0x111111, roughness: 0.6, side: THREE.DoubleSide });
  for (const o of orologi) for (const v of o.due ? [1, -1] : [1]) for (const [lungo, largo, tipo] of [[0.55, 0.13, "ore"], [0.85, 0.09, "minuti"]]) {
    const g = new THREE.PlaneGeometry(largo * o.r, (lungo + 0.18) * o.r);
    g.translate(0, (lungo - 0.18) / 2 * o.r, 0);
    const m = new THREE.Mesh(g, nero);
    m.position.set(o.p[0] + o.n[0] * 0.1 * v, o.p[1], o.p[2] + o.n[1] * 0.1 * v);
    m.rotation.order = "YXZ";
    m.rotation.y = Math.atan2(o.n[0] * v, o.n[1] * v);
    fini.add(m);
    st.lancette.push({ m: m, tipo: tipo });
  }
  scena.add(grandi, fini);
  aggiungiLampade(scena, "neonPensilina", st.lampade);
  st.centro = [1330 + st.dx, -355 + st.dz];
  st.disegno = { grandi: grandi, fini: fini, vetro: vetro, luce: luce, tavola: tavola, ambiente: ambiente };
  return st.disegno;
}

// Quattro volte al secondo (da aggiornaLocarno): cosa si vede, luci di notte, lancette
export function aggiornaStazione(loc, x, z) {
  const st = loc.stazione, d = st && st.disegno;
  if (!d) return;
  const lontano = Math.hypot(x - st.centro[0], z - st.centro[1]);
  d.grandi.visible = lontano < 2200;
  d.fini.visible = lontano < 700;
  if (!d.ambiente) return;
  const ora = d.ambiente.ora || 0;
  for (const l of st.lancette) l.m.rotation.z = -(l.tipo === "ore" ? ora / 12 : ora % 1) * Math.PI * 2;
}
