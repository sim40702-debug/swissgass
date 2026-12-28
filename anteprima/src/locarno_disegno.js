// Dettaglio reale di Locarno: disegno di piazze, vie pedonali, pontili, portici e arredo (dati e fisica in locarno.js).
// Poche mesh unite per materiale: fuori Locarno (oltre 2.5 km dal centro) spariscono tutte, l'arredo oltre 900 m.

import { creaMaterialePBR } from "./grafica/pbr_libreria.js";
import * as THREE from "three";
import { aggiungiMeteo } from "./meteo_shader.js";
import { aggiungiDettaglio } from "./superfici.js";
import { liberaDopoCaricamento } from "./memoria.js";
import { matrici, formaPanchina, formaCestino } from "./arredo.js";
import { unisci } from "./dettagli.js";
import { panchinaRicca, cestinoRicco, dissuasoreRicco, fontanaRicca } from "./grafica/arredo_forme.js";
import { nuoveBarriere, tendi, mettiBarriere } from "./grafica/arredo_barriere.js";
import { quotaTerreno } from "./terreno.js";
import { stradaVicina, sullAsfalto } from "./strade.js";
import { texturaSasso, murodiSasso } from "./facciate.js";
import { piazzaSotto, viaPedonaleSotto, PORTICO } from "./locarno.js";
import { aggiungiStazione, aggiornaStazione, disegnaMassicciata } from "./stazione_disegno.js";

let seme = 7;
function caso() {
  seme = (seme * 1664525 + 1013904223) >>> 0;
  return seme / 4294967296;
}

// --- Pavimentazioni -------------------------------------------------------------------------------------------
const LATO = 6;      // metri coperti da una ripetizione della texture
function tela(fondo) {
  const c = document.createElement("canvas");
  c.width = c.height = 1024;
  const g = c.getContext("2d");
  g.fillStyle = fondo;
  g.fillRect(0, 0, 1024, 1024);
  return [c, g];
}
function grigio(base, varia, caldo) {
  const v = base + caso() * varia;
  return "rgb(" + Math.round(v + caldo) + "," + Math.round(v) + "," + Math.round(v - caldo) + ")";
}
const DISEGNI = {
  // ciottoli di fiume posati a mano, con una guida di lastre di granito ogni 6 m (Piazza Grande)
  ciottoli: function () {
    const [c, g] = tela("#716d65");
    // file che ondeggiano e sassi di misure diverse: con le file dritte, da lontano la piazza sembrava una stuoia
    for (let y = 0; y < 1024; y += 16) {
      let x = caso() * 17;
      const fine = x + 1016;
      while (x < fine) {
        const w = 5.4 + caso() * 3.2, h = 5.2 + caso() * 2.6;
        const cx = x + w, cy = y + 8 + Math.sin(x * 0.0307 + y * 0.0123) * 4 + (caso() - 0.5) * 4, giro = caso() * 3;
        g.fillStyle = grigio(140 + 10 * Math.sin(x * 0.0123 + 2) * Math.cos(y * 0.0184), 58, caso() < 0.3 ? 9 : 3);
        for (const a of [0, 1024, -1024]) for (const b of [0, 1024, -1024]) {      // il disegno si ripete senza tagli ai bordi
          if (cx + a < -10 || cx + a > 1034 || cy + b < -10 || cy + b > 1034) continue;
          g.beginPath();
          g.ellipse(cx + a, cy + b, w, h, giro, 0, 7);
          g.fill();
        }
        x += w * 2 + 1.5 + caso() * 2.5;
      }
    }
    for (let y = 0; y < 1024; y += 128) {
      g.fillStyle = grigio(168, 24, 4);
      g.fillRect(470, y + 2, 84, 124);
    }
    return c;
  },
  // cubetti di porfido ad archi
  porfido: function () {
    const [c, g] = tela("#5b5450");
    for (let colonna = 0; colonna < 8; colonna++) {
      for (let y = -64; y < 1088; y += 15) {
        for (let k = 0; k < 9; k++) {
          const t = (k - 4) / 4.5;
          g.fillStyle = grigio(108, 46, 8);
          g.save();
          g.translate(colonna * 128 + 64 + t * 64, y + t * t * 40);
          g.rotate(t * 0.8);
          g.fillRect(-6.3, -6.3, 12.6, 12.6);
          g.restore();
        }
      }
    }
    return c;
  },
  // lastre di granito
  lastre: function () {
    const [c, g] = tela("#7d7a74");
    for (let r = 0; r < 8; r++) for (let k = -1; k < 5; k++) {
      g.fillStyle = grigio(166, 26, 3);
      g.fillRect(k * 256 + (r % 2) * 128 + 2, r * 128 + 2, 252, 124);
    }
    return c;
  },
  ghiaia: function () {
    const [c, g] = tela("#b3a88f");
    for (let k = 0; k < 24000; k++) {
      g.fillStyle = grigio(140, 80, 12);
      g.fillRect(caso() * 1024, caso() * 1024, 2 + caso() * 3, 2 + caso() * 2);
    }
    return c;
  },
  asfalto: function () {
    const [c, g] = tela("#6f7072");
    for (let k = 0; k < 24000; k++) {
      g.fillStyle = grigio(88, 50, 1);
      g.fillRect(caso() * 1024, caso() * 1024, 2, 2);
    }
    return c;
  },
  massicciata: function () { return disegnaMassicciata(tela, grigio, caso); },
  legno: function () {
    const [c, g] = tela("#4d463c");
    for (let y = 0; y < 1024; y += 26) { g.fillStyle = grigio(118, 34, 14); g.fillRect(0, y + 1, 1024, 23); }
    return c;
  }
};
const RILIEVI = { ciottoli: 0.05, porfido: 0.025, lastre: 0.01, ghiaia: 0.03, massicciata: 0.06, asfalto: 0.015, legno: 0.01 };

function materiale(nome, ambiente, sopra) {
  const mappa = new THREE.CanvasTexture(DISEGNI[nome]());
  mappa.wrapS = mappa.wrapT = THREE.RepeatWrapping;
  mappa.colorSpace = THREE.SRGBColorSpace;
  mappa.anisotropy = 8;
  // le piazze stanno sopra i nastri delle strade (che hanno -2), le vie pedonali sotto
  const m = new THREE.MeshStandardMaterial({ map: mappa, roughness: 0.93, metalness: 0, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: sopra ? -3 : -1, polygonOffsetUnits: sopra ? -3 : -1 });
  aggiungiDettaglio(m, { macchie: 0.22, grana: 0.12, rugosita: 0.2, rilievo: RILIEVI[nome], scalaRilievo: nome === "ghiaia" ? 14 : 9, nome: "locarno-" + nome });
  if (ambiente) aggiungiMeteo(m, ambiente, { neve: 0.8, bagnato: 1, pozzanghere: nome === "asfalto" });
  return m;
}

function nuovo() { return { posizioni: [], indici: [], uv: [] }; }
function punto(g, x, y, z) {
  g.posizioni.push(x, y, z);
  g.uv.push(x / LATO, z / LATO);
  return g.posizioni.length / 3 - 1;
}
function mesh(g, mat, ombra) {
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(g.posizioni, 3));
  geo.setAttribute("uv", new THREE.Float32BufferAttribute(g.uv, 2));
  if (g.colori) geo.setAttribute("color", new THREE.Float32BufferAttribute(g.colori, 3));
  geo.setIndex(g.indici);
  geo.computeVertexNormals();
  geo.computeBoundingSphere();
  liberaDopoCaricamento(geo);
  const m = new THREE.Mesh(geo, mat);
  m.receiveShadow = true;
  m.castShadow = ombra === true;
  m.matrixAutoUpdate = false;
  return m;
}

function piazza(g, area) {
  const base = g.posizioni.length / 3;
  for (let k = 0; k < area.v.length; k += 3) punto(g, area.v[k], area.v[k + 1] + 0.02, area.v[k + 2]);
  const lati = new Map();
  for (let k = 0; k < area.i.length; k += 3) {
    const t = [area.i[k], area.i[k + 1], area.i[k + 2]];
    g.indici.push(base + t[0], base + t[1], base + t[2]);
    for (let q = 0; q < 3; q++) {
      const a = t[q], b = t[(q + 1) % 3], c = Math.min(a, b) + "," + Math.max(a, b);
      if (lati.has(c)) lati.set(c, null); else lati.set(c, [a, b]);
    }
  }
  // il bordo scende di 60 cm: da fuori non si vede sotto la pavimentazione
  for (const l of lati.values()) {
    if (l === null) continue;
    const [a, b] = l.map(function (v) { return v * 3; });
    const v = area.v, i0 = punto(g, v[a], v[a + 1] + 0.02, v[a + 2]), i1 = punto(g, v[b], v[b + 1] + 0.02, v[b + 2]);
    const i2 = punto(g, v[b], v[b + 1] - 0.6, v[b + 2]), i3 = punto(g, v[a], v[a + 1] - 0.6, v[a + 2]);
    g.indici.push(i0, i1, i2, i0, i2, i3);
  }
}

// Nastro di una via pedonale (o di un pontile: con lo spessore delle assi e i pali)
function nastro(g, via, pali) {
  const p = via.p, n = p.length / 3;
  const giu = via.pontile ? 0.35 : 0.25;
  let prima = null;
  for (let i = 0; i < n; i++) {
    const a = Math.max(i - 1, 0) * 3, b = Math.min(i + 1, n - 1) * 3;
    let dx = p[b] - p[a], dz = p[b + 2] - p[a + 2];
    const l = Math.hypot(dx, dz) || 1;
    dx /= l; dz /= l;
    const m = via.ww[i] / 2, x = p[i * 3], y = p[i * 3 + 1] + (via.pontile ? 0 : -0.004), z = p[i * 3 + 2];
    const sx = x - dz * m, sz = z + dx * m, tx = x + dz * m, tz = z - dx * m;
    // il bordo del pontile e' dritto, quello della passeggiata e' una scarpatina che finisce nel prato
    const fuori = via.pontile ? 0 : 0.7, fx = -dz * fuori, fz = dx * fuori;
    const q = [punto(g, sx, y, sz), punto(g, tx, y, tz), punto(g, sx, y, sz), punto(g, sx + fx, y - giu, sz + fz), punto(g, tx, y, tz), punto(g, tx - fx, y - giu, tz - fz)];
    if (prima && !(via.coperto && via.coperto[i] && via.coperto[i - 1])) {
      for (const [c, d] of [[0, 1], [2, 3], [5, 4]]) g.indici.push(prima[c], q[c], prima[d], prima[d], q[c], q[d]);
      if (via.pontile) {
        const lung = Math.hypot(x - p[i * 3 - 3], z - p[i * 3 - 1]);
        for (let s = 1; s < lung; s += 5) for (const lato of [-1, 1]) {
          const t = s / lung;
          pali.push({ x: p[i * 3 - 3] + (x - p[i * 3 - 3]) * t - dz * lato * (m - 0.1), y: y - 3.2, z: p[i * 3 - 1] + (z - p[i * 3 - 1]) * t + dx * lato * (m - 0.1), angolo: 0 });
        }
      }
    }
    prima = q;
  }
}

// Muro di sostegno: dove il bordo di una via pedonale resta sospeso (la strada accanto e' piu' bassa) scende fino al
// terreno. Sopra una carreggiata non si mette: li' la via e' una passerella.
const VUOTO_M = 0.45, MURO_MAX_M = 8;
function muriSostegno(g, via, terreno, strade) {
  const p = via.p, n = p.length / 3;
  for (const lato of [-1, 1]) {
    const bordo = [];
    let lungo = 0;
    for (let i = 0; i < n; i++) {
      const a = Math.max(i - 1, 0) * 3, b = Math.min(i + 1, n - 1) * 3, l = Math.hypot(p[b] - p[a], p[b + 2] - p[a + 2]) || 1;
      const m = lato * (via.ww[i] / 2 - 0.02), x = p[i * 3] - (p[b + 2] - p[a + 2]) / l * m, z = p[i * 3 + 2] + (p[b] - p[a]) / l * m;
      if (i > 0) lungo += Math.hypot(p[i * 3] - p[i * 3 - 3], p[i * 3 + 2] - p[i * 3 - 1]);
      bordo.push({ x: x, y: p[i * 3 + 1] - 0.01, z: z, terra: quotaTerreno(terreno, x, z), v: lungo });
    }
    for (let i = 1; i < n; i++) {
      const a = bordo[i - 1], b = bordo[i], mx = (a.x + b.x) / 2, mz = (a.z + b.z) / 2;
      if (via.coperto && via.coperto[i] && via.coperto[i - 1]) continue;
      const vuoto = Math.max(a.y - a.terra, b.y - b.terra, (a.y + b.y) / 2 - quotaTerreno(terreno, mx, mz));
      if (vuoto < VUOTO_M || vuoto > MURO_MAX_M || sullAsfalto(strade, mx, mz, 0) || sullAsfalto(strade, a.x, a.z, 0)) continue;
      const giu = Math.min(a.terra, b.terra, quotaTerreno(terreno, mx, mz)) - 0.4, k = g.posizioni.length / 3;
      for (const q of [a, b]) for (const y of [q.y, Math.min(giu, q.y - 0.3)]) { g.posizioni.push(q.x, y, q.z); g.uv.push(q.v / 2, y / 2); }
      g.indici.push(k, k + 1, k + 2, k + 2, k + 1, k + 3);
    }
  }
}

// --- Barriere vere (siepi, ringhiere, guardrail, muri) ------------------------------------------------------------
const COLORI_BARRIERE = [[0.13, 0.22, 0.09], [0.17, 0.19, 0.2], [0.62, 0.64, 0.66], [0.5, 0.48, 0.44]];
function scatola(g, ax, ay, az, bx, by, bz, da, a, spesso, colore) {
  const l = Math.hypot(bx - ax, bz - az) || 1, nx = -(bz - az) / l * spesso / 2, nz = (bx - ax) / l * spesso / 2;
  const q = [[ax + nx, ay, az + nz], [bx + nx, by, bz + nz], [bx - nx, by, bz - nz], [ax - nx, ay, az - nz]];
  const faccia = function (v) {
    const i = v.map(function (c) { g.colori.push(colore[0], colore[1], colore[2]); return punto(g, c[0], c[1], c[2]); });
    g.indici.push(i[0], i[1], i[2], i[0], i[2], i[3]);
  };
  const h = function (c, y) { return [c[0], c[1] + y, c[2]]; };
  for (const [i, j] of [[0, 1], [1, 2], [2, 3], [3, 0]]) faccia([h(q[i], da), h(q[j], da), h(q[j], a), h(q[i], a)]);
  faccia([h(q[0], a), h(q[1], a), h(q[2], a), h(q[3], a)]);
}

// Quota su cui appoggiare un oggetto: piazza, via pedonale, marciapiede o terreno. null = in mezzo alla carreggiata
function appoggio(loc, strade, terreno, x, z) {
  const y = quotaTerreno(terreno, x, z);
  const s = piazzaSotto(loc, x, z, y) || viaPedonaleSotto(loc, x, z, y);
  if (s !== null) return s.y;
  if (sullAsfalto(strade, x, z, 0.1)) return null;
  const via = stradaVicina(strade, x, z, 12);
  if (via !== null && !via.galleria && !via.ponte && via.distanza < via.larghezza / 2 + 1.9) return via.y + 0.12;
  return y;
}

export function aggiungiLocarno(scena, terreno, strade, ambiente) {
  const loc = strade.locarno;
  if (!loc) return null;
  const suoli = new THREE.Group(), fini = new THREE.Group();
  // ---- pavimentazioni ----
  const gruppi = {};
  const di = function (nome) { return gruppi[nome] || (gruppi[nome] = nuovo()); };
  const pali = [];
  for (const area of loc.aree) piazza(di(area.superficie + ",1"), area);
  for (const via of loc.pedonali.concat(loc.moli)) nastro(di(via.superficie + ",0"), via, pali);
  for (const k of Object.keys(gruppi)) {
    const [nome, sopra] = k.split(",");
    suoli.add(mesh(gruppi[k], materiale(nome, ambiente, sopra === "1")));
  }

  // ---- muri di sostegno delle vie pedonali ----
  const muri = nuovo();
  const soloStrade = Object.assign({}, strade, { locarno: null });      // "sull'asfalto" qui vuol dire su una carreggiata
  for (const via of loc.pedonali) muriSostegno(muri, via, terreno, soloStrade);
  if (muri.indici.length > 0) suoli.add(mesh(muri, murodiSasso(new THREE.MeshStandardMaterial({ map: texturaSasso(), roughness: 0.95, metalness: 0, side: THREE.DoubleSide })), true));

  // ---- arredo ----
  const ferro = creaMaterialePBR("metalloVerniciato", { vertexColors: true, roughness: 0.7, metalness: 0.1 });
  const posa = function (nome, lista, forma, ricca, giro) {
    const oggetti = [];
    for (const [x, z, dato] of lista) {
      const y = appoggio(loc, strade, terreno, x, z);
      if (y !== null) oggetti.push({ x: x, y: y, z: z, angolo: giro ? giro(dato) : 0 });
    }
    matrici(oggetti, forma, ferro, fini, true, { nome: nome + " di Locarno", lato: 50, ricca: [ricca, creaMaterialePBR("metalloVerniciato", { vertexColors: true, roughness: 0.65, metalness: 0.1 })] });
    return oggetti.length;
  };
  // lo schienale della panchina e' verso +z: chi siede guarda verso -z
  const conti = {
    panchine: posa("panchine", loc.panchine, formaPanchina(), panchinaRicca(), function (gradi) { return gradi * Math.PI / 180 + Math.PI; }),
    cestini: posa("cestini", loc.cestini, formaCestino(), cestinoRicco()),
    dissuasori: posa("dissuasori", loc.dissuasori, formaDissuasore(), dissuasoreRicco()),
    fontane: posa("fontane", loc.fontane, formaFontana(), fontanaRicca())
  };
  const formaPalo = new THREE.CylinderGeometry(0.11, 0.11, 3.4, 6);
  formaPalo.translate(0, 1.7, 0);
  matrici(pali, unisci([[formaPalo, 0x5b5145]]), ferro, fini, true, { nome: "pali dei moli", lato: 50 });

  // ---- barriere ----
  const barriere = Object.assign(nuovo(), { colori: [] }), ricche = nuoveBarriere();
  for (const b of loc.barriere) {
    const colore = COLORI_BARRIERE[b.tipo];
    for (let i = 0; i + 3 < b.p.length; i += 2) {
      const lungo = Math.hypot(b.p[i + 2] - b.p[i], b.p[i + 3] - b.p[i + 1]), pezzi = Math.max(1, Math.ceil(lungo / 2.5));
      for (let k = 0; k < pezzi; k++) {
        const x = function (t) { return b.p[i] + (b.p[i + 2] - b.p[i]) * t; }, z = function (t) { return b.p[i + 1] + (b.p[i + 3] - b.p[i + 1]) * t; };
        const t0 = k / pezzi, t1 = (k + 1) / pezzi;
        const y0 = appoggio(loc, strade, terreno, x(t0), z(t0)), y1 = appoggio(loc, strade, terreno, x(t1), z(t1));
        if (y0 === null || y1 === null || sullAsfalto(strade, x((t0 + t1) / 2), z((t0 + t1) / 2), 0.1)) continue;
        const q = [x(t0), y0, z(t0), x(t1), y1, z(t1)];
        if (b.tipo === 0) scatola(barriere, ...q, -0.3, b.alto, 0.6, colore);
        else if (b.tipo === 3) scatola(barriere, ...q, -0.5, b.alto, 0.35, colore);
        else if (b.tipo === 2) scatola(barriere, ...q, b.alto - 0.32, b.alto, 0.06, colore);
        else for (const a of [0.15, b.alto * 0.55, b.alto - 0.05]) scatola(barriere, ...q, a, a + 0.05, 0.05, colore);
        // da vicino: ringhiera con mancorrente e bacchette, nastro a doppia onda (grafica/arredo_barriere.js)
        const lq = Math.hypot(q[3] - q[0], q[5] - q[2]);
        if (b.tipo === 1 && lq > 0.2) tendi(ricche, "ringhieraLago", ...q, -(q[5] - q[2]) / lq, (q[3] - q[0]) / lq, b.alto);
        else if (b.tipo === 2 && lq > 0.2) { const su = b.alto - 0.81; tendi(ricche, "nastroDoppio", q[0], q[1] + su, q[2], q[3], q[4] + su, q[5], -(q[5] - q[2]) / lq, (q[3] - q[0]) / lq); }
        if (b.tipo === 1 || b.tipo === 2) {      // montante
          const ux = (q[3] - q[0]) / Math.hypot(q[3] - q[0], q[5] - q[2]) * 0.06, uz = (q[5] - q[2]) / Math.hypot(q[3] - q[0], q[5] - q[2]) * 0.06;
          scatola(barriere, q[0], y0, q[2], q[0] + ux, y0, q[2] + uz, -0.2, b.alto, 0.06, colore);
        }
      }
    }
  }
  if (barriere.indici.length > 0) fini.add(mesh(barriere, creaMaterialePBR("pietra", { vertexColors: true, roughness: 0.85, metalness: 0.05, side: THREE.DoubleSide }), true));

  mettiBarriere(fini, "locarno", ricche);
  scena.add(suoli, fini);
  aggiungiStazione(scena, loc, terreno, ambiente);
  const r = loc.rettangolo;
  loc.disegno = { suoli: suoli, fini: fini, attesa: 0, x0: r[0], x1: r[1], z0: r[2], z1: r[3], conti: conti };
  return loc.disegno;
}

// Lontano da Locarno non si disegna niente (si controlla quattro volte al secondo)
export function aggiornaLocarno(loc, x, z, dt) {
  const d = loc && loc.disegno;
  if (!d) return;
  d.attesa -= dt;
  if (d.attesa > 0) return;
  d.attesa = 0.25;
  aggiornaStazione(loc, x, z);
  const lontano = Math.hypot(Math.max(d.x0 - x, 0, x - d.x1), Math.max(d.z0 - z, 0, z - d.z1));
  d.suoli.visible = lontano < 2500;
  d.fini.visible = lontano < 150;
  if (d.fini.visible) for (const m of d.fini.children) {
    if (m.userData.campo) continue;      // campi di istanze: scelgono gia' da soli i blocchi vicini
    const s = m.boundingSphere || m.geometry.boundingSphere;
    m.visible = Math.hypot(s.center.x - x, s.center.z - z) - s.radius < 350;
  }
}

function formaDissuasore() {
  const c = new THREE.CylinderGeometry(0.13, 0.16, 0.75, 10);
  c.translate(0, 0.37, 0);
  const cima = new THREE.SphereGeometry(0.14, 10, 6);
  cima.translate(0, 0.76, 0);
  return unisci([[c, 0x9c9a93], [cima, 0x9c9a93]]);
}
function formaFontana() {
  const vasca = new THREE.CylinderGeometry(0.75, 0.6, 0.6, 12);
  vasca.translate(0, 0.3, 0);
  const acqua = new THREE.CylinderGeometry(0.64, 0.64, 0.02, 12);
  acqua.translate(0, 0.6, 0);
  const colonna = new THREE.CylinderGeometry(0.12, 0.18, 1.25, 8);
  colonna.translate(0, 0.62, 0);
  return unisci([[vasca, 0xa9a59b], [acqua, 0x3f6673], [colonna, 0x99958b]]);
}

// --- Portici ------------------------------------------------------------------------------------------------------
// Un lato di casa con portico: pilastri, archi, soffitto a 4 m e in fondo la parete con le vetrine.
// "vertice(gruppo, x, y, z, colore, u, v)" e "muro(...)" sono quelli di edifici.js (stessi materiali della casa).
export function disegnaPortico(q, gruppi, colore, ax, az, bx, bz, nx, nz, vertice, muro, semeCasa) {
  const l = Math.hypot(bx - ax, bz - az), ux = (bx - ax) / l, uz = (bz - az) / l;
  const campate = Math.max(1, Math.round(l / PORTICO.campata)), passo = l / campate;
  const alto = q.y + PORTICO.alto, m = PORTICO.pilastro / 2, g = gruppi.liscio;
  const P = function (s, y, d) { return [ax + ux * s - nx * d, y, az + uz * s - nz * d]; };      // d = metri verso l'interno
  const quad = function (a, b, c, d, col) { for (const v of [a, b, c, a, c, d]) vertice(g, v[0], v[1], v[2], col, 0, 0, semeCasa); };
  const pietra = colore.clone().lerp(new THREE.Color(0xb8b2a6), 0.6), ombra = colore.clone().multiplyScalar(0.82);
  const luce = passo - 2 * m, imposta = q.y + 2.35, freccia = Math.min(luce / 2, 1.25), sotto = q.y - 0.4;
  for (let k = 0; k < campate; k++) {
    const s0 = k * passo, s1 = s0 + passo;
    // mezzo pilastro da una parte e dall'altra: davanti, dietro e dentro la luce
    for (const [a, b, dentro] of [[s0, s0 + m, s0 + m], [s1 - m, s1, s1 - m]]) {
      for (const d of [0, PORTICO.pilastro]) quad(P(a, sotto, d), P(b, sotto, d), P(b, imposta, d), P(a, imposta, d), pietra);
      quad(P(dentro, sotto, 0), P(dentro, sotto, PORTICO.pilastro), P(dentro, imposta, PORTICO.pilastro), P(dentro, imposta, 0), pietra);
      for (const d of [0, PORTICO.pilastro]) quad(P(a, imposta, d), P(b, imposta, d), P(b, alto, d), P(a, alto, d), colore);
    }
    const N = 10;
    const arco = function (i) { const t = Math.PI * i / N; return [s0 + passo / 2 - Math.cos(t) * luce / 2, imposta + Math.sin(t) * freccia]; };
    for (let i = 0; i < N; i++) {
      const [sa, ya] = arco(i), [sb, yb] = arco(i + 1);
      for (const d of [0, PORTICO.pilastro]) quad(P(sa, ya, d), P(sb, yb, d), P(sb, alto, d), P(sa, alto, d), colore);
      quad(P(sa, ya, 0), P(sb, yb, 0), P(sb, yb, PORTICO.pilastro), P(sa, ya, PORTICO.pilastro), pietra);
    }
  }
  quad(P(-0.3, alto - 0.01, 0), P(l + 0.3, alto - 0.01, 0), P(l + 0.3, alto - 0.01, PORTICO.profondo), P(-0.3, alto - 0.01, PORTICO.profondo), ombra);
  const A = P(-0.3, 0, PORTICO.profondo), B = P(l + 0.3, 0, PORTICO.profondo);
  muro(gruppi.negozio, new THREE.Color(1, 1, 1).lerp(colore, 0.4), A[0], A[2], B[0], B[2], q.y - 0.05, alto, semeCasa, 1);
}
