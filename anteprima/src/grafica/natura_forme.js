// NATURA - generatore di alberi e cespugli (solo numeri: gira anche in Node per contare i triangoli).
// Proprietario: subagent 8 (geometria della natura).
//
// Ogni specie ha UNO scheletro a seme fisso (tronco, rami principali, rami secondari) e un elenco di "carte" (quadrati con un
// rametto fotografato, natura_texture.js). I livelli di dettaglio nascono tutti dallo stesso scheletro: meno lati e meno rami,
// meno carte ma piu' grandi. Cosi' la sagoma resta la stessa e i passaggi non si vedono.
//
// Vertici: position, normal (chiome: verso l'esterno della massa di foglie), uv, aNatura = (strato, vento, luce, fase) in byte.
//   vento 0-255 = quanto si muove; luce = occlusione (dentro la chioma e' buio); fase = stacca il movimento delle carte vicine

import * as THREE from "three";
import { STRATO } from "./natura_texture.js";

export function casualeNatura(seme) {
  let s = seme >>> 0;
  return function () { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; };
}

// Rumore morbido nello spazio (-1..1): masse di foglie, corteccia, rocce
function hash(x, y, z) {
  let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(z, 2147483647 - 1274126177);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
export function rumore(x, y, z) {
  const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z);
  let a = x - i, b = y - j, c = z - k;
  a = a * a * (3 - 2 * a); b = b * b * (3 - 2 * b); c = c * c * (3 - 2 * c);
  const l = function (p, q, t) { return p + (q - p) * t; };
  return 2 * l(l(l(hash(i, j, k), hash(i + 1, j, k), a), l(hash(i, j + 1, k), hash(i + 1, j + 1, k), a), b),
    l(l(hash(i, j, k + 1), hash(i + 1, j, k + 1), a), l(hash(i, j + 1, k + 1), hash(i + 1, j + 1, k + 1), a), b), c) - 1;
}

const V = function (x, y, z) { return new THREE.Vector3(x, y, z); };
const SU = V(0, 1, 0);
const morbido = function (a, b, x) { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

// --- Costruttore della geometria --------------------------------------------------------------------------------------
class Cantiere {
  constructor() { this.p = []; this.n = []; this.uv = []; this.d = []; this.i = []; }
  punto(x, y, z, nx, ny, nz, u, v, strato, vento, luce, fase) {
    this.p.push(x, y, z); this.n.push(nx, ny, nz); this.uv.push(u, v);
    this.d.push(strato, Math.round(Math.min(1, Math.max(0, vento)) * 255), Math.round(Math.min(1, Math.max(0, luce)) * 255), Math.round(fase * 255));
    return this.p.length / 3 - 1;
  }
  finisci() {
    const g = new THREE.BufferGeometry(), nn = new Int8Array(this.n.length / 3 * 4);
    for (let i = 0, j = 0; i < this.n.length; i += 3, j += 4) {
      const l = 127 / (Math.hypot(this.n[i], this.n[i + 1], this.n[i + 2]) || 1);
      nn[j] = this.n[i] * l; nn[j + 1] = this.n[i + 1] * l; nn[j + 2] = this.n[i + 2] * l;
    }
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(this.p), 3));
    g.setAttribute("normal", new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(nn, 4), 3, 0, true));
    g.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(this.uv), 2));
    g.setAttribute("aNatura", new THREE.BufferAttribute(new Uint8Array(this.d), 4));
    g.setIndex(new THREE.BufferAttribute(this.p.length / 3 > 65535 ? new Uint32Array(this.i) : new Uint16Array(this.i), 1));
    return g;
  }
}

// --- Rami ---------------------------------------------------------------------------------------------------------------
// ramo = { punti: [Vector3], raggi: [m], livello, v0, vento: [0-1] }. Il tubo usa un telaio trasportato lungo la curva: niente
// torsioni. I rami figli partono DENTRO il padre e all'attacco sono piu' larghi (colletto): la corteccia sembra continua.
function tubo(c, ramo, lati, salto, strato, metri, spec) {
  const punti = [], raggi = [], vento = [];
  const ultimo = ramo.punti.length - 1;
  for (let i = 0; i <= ultimo; i++) if (i % salto === 0 || i === ultimo) { punti.push(ramo.punti[i]); raggi.push(ramo.raggi[i]); vento.push(ramo.vento[i]); }
  const n = punti.length, t = V(), nx = V(), bz = V(), prec = V();
  let v = ramo.v0 || 0;
  const giri = Math.max(1, Math.round(raggi[0] * 6.283 / metri));          // ripetizioni della corteccia attorno al ramo
  let riga = -1;
  for (let i = 0; i < n; i++) {
    t.subVectors(punti[Math.min(n - 1, i + 1)], punti[Math.max(0, i - 1)]).normalize();
    if (i === 0) { nx.set(1, 0, 0); if (Math.abs(t.x) > 0.9) nx.set(0, 0, 1); }
    nx.addScaledVector(t, -nx.dot(t)).normalize();
    bz.crossVectors(t, nx);
    if (i > 0) v += punti[i].distanceTo(prec) / (raggi[0] * 6.283 / giri);
    prec.copy(punti[i]);
    const prima = c.p.length / 3;
    for (let k = 0; k <= lati; k++) {
      const a = k / lati * Math.PI * 2, co = Math.cos(a), si = Math.sin(a);
      let r = raggi[i];
      if (ramo.livello === 0) {
        // radici accennate: al piede il tronco si allarga in quattro-cinque costole
        const y = punti[i].y, piede = Math.max(0, 1 - y / (spec.piede || 1.1));
        r *= 1 + piede * piede * (0.35 + 0.55 * Math.pow(0.5 + 0.5 * Math.cos(a * 4.0 + 1.3 + Math.sin(a) * 1.1), 2)) + 0.07 * rumore(co * 2.2 + 7, y * 0.9, si * 2.2);
      }
      const x = nx.x * co + bz.x * si, y = nx.y * co + bz.y * si, z = nx.z * co + bz.z * si;
      const buio = ramo.luce === undefined ? 1 : ramo.luce;
      c.punto(punti[i].x + x * r, punti[i].y + y * r, punti[i].z + z * r, x, y, z, k / lati * giri, v, strato, vento[i], buio * (ramo.livello === 0 ? 0.55 + 0.45 * morbido(-0.1, 0.8, punti[i].y) : 1), 0.5);
    }
    if (riga >= 0) for (let k = 0; k < lati; k++) c.i.push(riga + k, prima + k, riga + k + 1, riga + k + 1, prima + k, prima + k + 1);
    riga = prima;
  }
}

// Curva: parte in "dir", si piega verso "meta" (direzione) e ondeggia
function curvaRamo(rnd, da, dir, lung, n, meta, piega, onda) {
  const punti = [da.clone()], d = dir.clone().normalize(), p = da.clone();
  for (let i = 0; i < n; i++) {
    d.addScaledVector(meta, piega / n).add(V((rnd() - 0.5) * onda, (rnd() - 0.5) * onda, (rnd() - 0.5) * onda)).normalize();
    p.addScaledVector(d, lung / n);
    punti.push(p.clone());
  }
  return punti;
}
function rastrema(n, r0, r1, colletto, esp) {
  const r = [];
  for (let i = 0; i <= n; i++) { const t = i / n; r.push((r0 + (r1 - r0) * Math.pow(t, esp || 0.85)) * (1 + colletto * Math.max(0, 1 - t * 5))); }
  return r;
}
const sfumaVento = function (n, da, a) { const v = []; for (let i = 0; i <= n; i++) v.push(da + (a - da) * (i / n) * (i / n)); return v; };

// --- Specie ---------------------------------------------------------------------------------------------------------------
// tipo      chioma (latifoglie e cespugli), conifera, colonna (cipresso), palma
// alto      altezza (m)    fusto   metri senza rami    r  raggio del tronco    chioma [raggio, mezza altezza, quota del centro]
// rami      rami principali     gomito  0 = rami orizzontali, 1 = verticali    pende  rametti che ricadono (betulla)
// carte     numero nel livello ricco     carta  lato in metri    masse  quanto la chioma e' divisa in nuvole
export const SPECIE_NATURA = {
  // scala     misura finale (i numeri sopra restano quelli dello scheletro)
  castagno: { tipo: "chioma", scala: 0.88, seme: 11, alto: 9.4, fusto: 2.0, r: 0.3, chioma: [3.7, 3.25, 6.0], rami: 8, gomito: 0.55, pende: 0.05, carte: 640, carta: 1.15, masse: 0.44, foglia: "castagno", corteccia: "c_castagno", metri: 0.9 },
  castagno2: { tipo: "chioma", scala: 0.88, seme: 29, alto: 8.2, fusto: 1.7, r: 0.33, chioma: [4.1, 2.7, 5.4], rami: 8, gomito: 0.42, pende: 0.08, carte: 640, carta: 1.18, masse: 0.46, foglia: "castagno", corteccia: "c_castagno", metri: 0.9, storto: 1.7 },
  faggio: { tipo: "chioma", scala: 0.88, seme: 47, alto: 10.2, fusto: 2.7, r: 0.25, chioma: [3.0, 3.75, 6.5], rami: 9, gomito: 0.72, pende: 0.02, carte: 700, carta: 1.05, masse: 0.36, foglia: "faggio", corteccia: "c_faggio", metri: 0.8 },
  betulla: { tipo: "chioma", scala: 0.88, seme: 61, alto: 10.0, fusto: 2.6, r: 0.14, chioma: [2.1, 3.7, 6.4], rami: 11, gomito: 0.8, pende: 0.75, carte: 520, carta: 1.0, masse: 0.4, foglia: "betulla", corteccia: "c_betulla", metri: 0.75, punta: 0.35 },
  tiglio: { tipo: "chioma", scala: 0.88, seme: 83, alto: 8.6, fusto: 2.3, r: 0.23, chioma: [2.7, 3.15, 5.5], rami: 9, gomito: 0.66, pende: 0.05, carte: 720, carta: 1.05, masse: 0.26, foglia: "tiglio", corteccia: "c_castagno", metri: 0.8, punta: 0.25 },
  platano: { tipo: "chioma", scala: 0.88, seme: 97, alto: 8.7, fusto: 2.5, r: 0.32, chioma: [3.9, 2.85, 5.9], rami: 7, gomito: 0.5, pende: 0.04, carte: 640, carta: 1.2, masse: 0.42, foglia: "platano", corteccia: "c_platano", metri: 1.0 },
  abete: { tipo: "conifera", seme: 113, alto: 11.5, fusto: 0.9, r: 0.24, chioma: [2.55, 0, 0], passo: 0.4, giro: 6, cala: 0.3, foglia: "abete", corteccia: "c_abete", metri: 0.7, largaCarta: 0.95, pieghe: 1 },
  larice: { tipo: "conifera", seme: 131, alto: 11.0, fusto: 1.8, r: 0.21, chioma: [2.2, 0, 0], passo: 0.5, giro: 5, cala: 0.42, foglia: "larice", corteccia: "c_abete", metri: 0.7, largaCarta: 1.0, pieghe: 1, rado: true },
  cipresso: { tipo: "colonna", seme: 149, alto: 9.6, fusto: 0.35, r: 0.14, chioma: [0.82, 4.6, 5.0], carte: 420, carta: 1.0, foglia: "cipresso", corteccia: "c_castagno", metri: 0.7 },
  palma: { tipo: "palma", seme: 167, alto: 5.4, fusto: 5, r: 0.15, foglie: 34, carta: 1.75, foglia: "palma", corteccia: "c_palma", metri: 0.8 },
  nocciolo: { tipo: "chioma", seme: 181, alto: 2.0, fusto: 0.1, r: 0.035, chioma: [1.15, 0.85, 1.0], fusti: 5, rami: 0, gomito: 0.7, pende: 0.1, carte: 230, carta: 0.56, masse: 0.3, foglia: "nocciolo", corteccia: "c_castagno", metri: 0.5 },
  alloro: { tipo: "chioma", seme: 199, alto: 1.7, fusto: 0.05, r: 0.03, chioma: [1.05, 0.78, 0.82], fusti: 4, rami: 0, gomito: 0.7, pende: 0, carte: 230, carta: 0.52, masse: 0.12, foglia: "alloro", corteccia: "c_castagno", metri: 0.5 }
};

// Livelli: lati dei tubi per grado di ramo (0 = quel grado non si disegna), salto = un anello ogni tanti, carte = parte delle carte,
// piega = carte piegate a V (4 triangoli invece di 2)
export const LIVELLI_NATURA = {
  ricco: { lati: [9, 5, 3], salto: [1, 1, 2], carte: 1, piega: true },
  vicino: { lati: [7, 4, 0], salto: [1, 2, 3], carte: 0.42, piega: false },
  medio: { lati: [4, 0, 0], salto: [3, 9, 9], carte: 0.17, piega: false }
};

// Raggio della chioma nella direzione (x, y, z): ellissoide con le masse di foglie
function orlo(s, x, y, z) {
  const m = s.masse || 0, f = s.seme * 0.37;
  let k = 1 + m * rumore(x * 1.9 + f, y * 1.9, z * 1.9 - f) + m * 0.5 * rumore(x * 4.3 - f, y * 4.3 + f, z * 4.3);
  if (s.punta && y > 0) k *= 1 - s.punta * 0.4 * (1 - y) * y * 4 * 0.5;
  if (y < 0) k *= 1 - 0.18 * y * y;                                          // sotto la chioma e' piu' piatta
  return k;
}

// Scheletro + carte. carta = { p, dir, su, lato, livello di luce, vento }
function scheletroChioma(s) {
  const rnd = casualeNatura(s.seme * 7919), rami = [], carte = [];
  const [R, H, yc] = s.chioma, centro = V(0, yc, 0);
  const tronchi = [];
  if (s.fusti) {
    for (let k = 0; k < s.fusti; k++) {
      const a = k / s.fusti * 6.283 + rnd(), d = V(Math.cos(a) * 0.45, 1, Math.sin(a) * 0.45);
      const p = curvaRamo(rnd, V(Math.cos(a) * 0.06, -0.15, Math.sin(a) * 0.06), d, s.alto * (0.8 + rnd() * 0.2), 6, V(Math.cos(a), 0.2, Math.sin(a)), 0.5, 0.2);
      const t = { punti: p, raggi: rastrema(6, s.r, s.r * 0.3, 0), livello: 1, vento: sfumaVento(6, 0, 0.35), luce: 0.5 };
      rami.push(t); tronchi.push(t);
    }
  } else {
    const n = 14, alto = yc + H * 0.55, storto = s.storto || 1;
    const p = curvaRamo(rnd, V(0, -0.35, 0), V((rnd() - 0.5) * 0.1 * storto, 1, (rnd() - 0.5) * 0.1 * storto), alto + 0.35, n, SU, 0.25, 0.09 * storto);
    const t = { punti: p, raggi: rastrema(n, s.r, s.r * 0.16, 0, 1.0), livello: 0, vento: sfumaVento(n, 0, 0.16), luce: 1 };
    rami.push(t); tronchi.push(t);
    for (let k = 0; k < s.rami; k++) {
      // partono sfalsati attorno al tronco, dal piu' basso (quasi orizzontale) al piu' alto (ripido)
      const q = k / (s.rami - 1), h = (s.fusto + (alto * 0.93 - s.fusto) * Math.pow(q, 0.9) + 0.35) / (alto + 0.35) * n;
      const i = Math.min(n - 1, Math.floor(h)), da = p[i].clone().lerp(p[i + 1], h - i), rp = t.raggi[i];
      const a = k * 2.399963 + rnd() * 0.5 + s.seme, ripido = s.gomito * (0.75 + 0.6 * q) + rnd() * 0.12;
      const d = V(Math.cos(a), ripido * 1.25, Math.sin(a)).normalize();
      // lungo fino quasi all'orlo della chioma
      let lung = 0.5;
      const prova = V();
      for (; lung < 9; lung += 0.15) {
        prova.copy(da).addScaledVector(d, lung).sub(centro);
        const e = V(prova.x / R, prova.y / H, prova.z / R), l = e.length();
        if (l > 0.86 && prova.dot(d) > 0) break;
      }
      const m = 9, rr = Math.min(rp * 0.72, s.r * 0.5);
      const pr = curvaRamo(rnd, da, d, lung, m, V(Math.cos(a) * 0.4, 0.75 - q * 0.4, Math.sin(a) * 0.4), 0.45, 0.17);
      const ramo = { punti: pr, raggi: rastrema(m, rr, rr * 0.18, 0.45), livello: 1, vento: sfumaVento(m, 0.08, 0.42), luce: 0.72 };
      rami.push(ramo);
      const quanti = Math.max(3, Math.round(lung * 1.7));
      for (let j = 0; j < quanti; j++) {
        const f = (0.28 + 0.66 * (j + rnd() * 0.5) / quanti) * m, i2 = Math.min(m - 1, Math.floor(f)), da2 = pr[i2].clone().lerp(pr[i2 + 1], f - i2);
        const asse = V().subVectors(pr[i2 + 1], pr[i2]).normalize(), lato = V().crossVectors(asse, SU).normalize().multiplyScalar(j % 2 ? 1 : -1);
        const d2 = asse.clone().multiplyScalar(0.65).addScaledVector(lato, 0.85).addScaledVector(SU, 0.15 + rnd() * 0.35 - s.pende * 0.5);
        const l2 = lung * (0.42 - 0.2 * j / quanti) * (0.8 + rnd() * 0.4);
        const p2 = curvaRamo(rnd, da2, d2, l2, 6, V(0, 0.4 - s.pende * 2.2, 0), 0.7, 0.24), r2 = Math.max(0.012, ramo.raggi[i2] * 0.55);
        rami.push({ punti: p2, raggi: rastrema(6, r2, r2 * 0.25, 0.4), livello: 2, vento: sfumaVento(6, 0.2, 0.55), luce: 0.6 });
        for (let c = 1; c <= 3; c++) carte.push({ p: p2[c * 2].clone(), dir: V().subVectors(p2[c * 2], p2[c * 2 - 1]), ramo: true });
      }
    }
  }
  // Il resto della chioma: carte sull'orlo delle masse di foglie, a due profondita', come le cime dei rametti
  const dalRamo = carte.length, e = V();
  for (let k = 0; dalRamo + k < s.carte * 1.02; k++) {
    const h = 1 - 1.86 * (k + 0.5) / Math.max(1, s.carte - dalRamo), q = Math.sqrt(Math.max(0, 1 - h * h)), a = k * 2.399963 + rnd() * 0.25;
    e.set(Math.cos(a) * q, h, Math.sin(a) * q);
    const prof = k % 5 === 0 ? 0.52 + rnd() * 0.18 : 0.76 + rnd() * 0.15, r0 = orlo(s, e.x, e.y, e.z), r = r0 * prof;
    // tra una massa e l'altra la chioma si apre: si vedono cielo e rami
    if (r0 < 0.93 && s.masse > 0.2 && prof > 0.7 && rnd() < (0.93 - r0) * 5) continue;
    carte.push({ p: V(e.x * R * r, yc + e.y * H * r, e.z * R * r), dir: V(e.x, e.y * 0.7 + 0.25, e.z) });
  }
  for (const c of carte) {
    e.set(c.p.x / R, (c.p.y - yc) / H, c.p.z / R);
    const l = e.length() || 1;
    e.multiplyScalar(1 / l);
    c.dir.normalize().multiplyScalar(0.7).add(V(e.x, e.y * 0.6, e.z)).add(V(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5).multiplyScalar(0.9)).addScaledVector(SU, 0.1 - s.pende * 1.5).normalize();
    c.lato = s.carta * (0.78 + rnd() * 0.44) * (s.pende > 0.5 ? 1.05 : 1);
    c.giro = rnd() * 6.283;
    c.fase = rnd();
    // il rametto parte un po' prima, verso l'interno: la punta arriva all'orlo
    c.p.addScaledVector(c.dir, -c.lato * 0.42);
  }
  // luce e normale di un punto qualsiasi della chioma
  const luce = function (p) {
    e.set(p.x / R, (p.y - yc) / H, p.z / R);
    const l = e.length() || 0.001, o = orlo(s, e.x / l, e.y / l, e.z / l);
    return (0.26 + 0.74 * morbido(0.35, 1.02, l / o)) * (0.8 + 0.2 * morbido(-1, 0.3, e.y));
  };
  const normale = function (p, su) {
    e.set(p.x / R, (p.y - yc) / H, p.z / R);
    const l = e.length() || 0.001, f = s.seme * 0.37, m = (s.masse || 0) * 2.4;
    su.set(e.x / l / R, e.y / l / H, e.z / l / R).normalize();
    // le masse di foglie: la luce ne segue i rigonfiamenti
    const x = e.x / l * 1.9, y = e.y / l * 1.9, z = e.z / l * 1.9, q = 0.25, r0 = rumore(x + f, y, z - f);
    su.x -= (rumore(x + q + f, y, z - f) - r0) * m; su.y -= (rumore(x + f, y + q, z - f) - r0) * m - 0.18; su.z -= (rumore(x + f, y, z + q - f) - r0) * m;
    return su.normalize();
  };
  return { rami: rami, carte: carte, luce: luce, normale: normale, vento: function (p) { return 0.25 + 0.45 * morbido(s.fusto, s.alto, p.y); }, verticali: false };
}

function scheletroConifera(s) {
  const rnd = casualeNatura(s.seme * 7919), rami = [], carte = [], n = 14, R = s.chioma[0];
  const p = curvaRamo(rnd, V(0, -0.35, 0), V(0, 1, 0), s.alto + 0.35, n, SU, 0.5, 0.02);
  rami.push({ punti: p, raggi: rastrema(n, s.r, 0.012, 0, 0.9), livello: 0, vento: sfumaVento(n, 0, 0.3), luce: 0.9 });
  const tronco = function (y) { const h = Math.min(n - 0.001, (y + 0.35) / (s.alto + 0.35) * n), i = Math.floor(h); return p[i].clone().lerp(p[i + 1], h - i); };
  const profilo = function (y) { const t = (y - s.fusto) / (s.alto - s.fusto); return R * Math.pow(1 - t, 0.82) * (0.72 + 0.28 * morbido(0, 0.12, t)) + 0.12; };
  let piano = 0;
  for (let y = s.fusto; y < s.alto - 0.35; y += s.passo * (1 - 0.35 * y / s.alto)) {
    const quanti = Math.max(3, Math.round(s.giro * (0.6 + 0.5 * (1 - y / s.alto))));
    for (let k = 0; k < quanti; k++) {
      const a = (k + piano * 0.5) / quanti * 6.283 + rnd() * 0.7 + piano, yy = y + (rnd() - 0.5) * s.passo * 0.9;
      const lung = profilo(yy) * (0.78 + rnd() * 0.36), t = yy / s.alto;
      if (s.rado && rnd() < 0.12) continue;
      const fuori = V(Math.cos(a), 0, Math.sin(a)), d = fuori.clone().addScaledVector(SU, 0.15 + 0.75 * t * t - s.cala * (1 - t)).normalize();
      const da = tronco(yy), pr = curvaRamo(rnd, da, d, lung * 0.9, 5, V(0, -0.25 + 0.55 * t, 0), 0.6, 0.06);
      rami.push({ punti: pr, raggi: rastrema(5, 0.012 + lung * 0.012, 0.006, 0.6), livello: 2, vento: sfumaVento(5, 0.1, 0.45), luce: 0.45 });
      const asse = V().subVectors(pr[5], pr[0]).normalize();
      // una carta grande distesa lungo il ramo, e due piu' piccole che la riempiono ai lati e sopra
      carte.push({ p: pr[0].clone().addScaledVector(asse, lung * 0.06), dir: asse.clone(), piatta: true, lato: lung * 1.02, giro: (rnd() - 0.5) * 0.35, fase: rnd(), grande: true });
      carte.push({ p: pr[1].clone(), dir: asse.clone().addScaledVector(V().crossVectors(asse, SU), (rnd() < 0.5 ? -1 : 1) * 0.55).addScaledVector(SU, 0.14).normalize(), piatta: true, lato: lung * 0.72, giro: (rnd() - 0.5) * 1.1, fase: rnd() });
      carte.push({ p: pr[2].clone(), dir: asse.clone().addScaledVector(SU, -0.3).normalize(), piatta: true, lato: lung * 0.62, giro: 1.2 + rnd() * 0.8, fase: rnd() });
    }
    piano++;
  }
  // la cima
  for (let k = 0; k < 4; k++) carte.push({ p: tronco(s.alto - 1.0 + k * 0.12), dir: V(Math.cos(k * 1.6) * 0.12, 1, Math.sin(k * 1.6) * 0.12).normalize(), lato: 1.15 - k * 0.12, giro: k * 0.8, fase: 0.5, grande: true });
  const luce = function (q) {
    const r = Math.hypot(q.x, q.z) / Math.max(0.2, profilo(Math.min(s.alto - 0.1, q.y)));
    return 0.3 + 0.7 * morbido(0.15, 0.95, r) + (q.y > s.alto - 1 ? 0.3 : 0);
  };
  const normale = function (q, su) { const r = Math.hypot(q.x, q.z) || 0.001; return su.set(q.x / r, 0.62, q.z / r).normalize(); };
  return { rami: rami, carte: carte, luce: luce, normale: normale, vento: function (q) { return 0.15 + 0.35 * q.y / s.alto; } };
}

function scheletroColonna(s) {
  const rnd = casualeNatura(s.seme * 7919), rami = [], carte = [], [R, , ] = s.chioma;
  const p = curvaRamo(rnd, V(0, -0.3, 0), V(0, 1, 0), s.alto * 0.9, 8, SU, 0.5, 0.02);
  rami.push({ punti: p, raggi: rastrema(8, s.r, 0.02, 0, 1), livello: 0, vento: sfumaVento(8, 0, 0.2), luce: 0.6 });
  const profilo = function (y) { const t = Math.min(1, Math.max(0, (y - s.fusto) / (s.alto - s.fusto))); return R * Math.pow(Math.sin(Math.PI * Math.min(1, 0.13 + 0.87 * Math.pow(t, 0.72))), 0.6) + 0.02; };
  for (let k = 0; k < s.carte; k++) {
    const t = Math.pow((k + 0.5) / s.carte, 1.06), y = s.fusto + (s.alto - s.fusto - 0.5) * t, a = k * 2.399963, m = 1 + 0.16 * rumore(Math.cos(a) * 1.5 + 3, y * 0.8, Math.sin(a) * 1.5);
    const r = profilo(y) * (k % 4 === 0 ? 0.35 : 0.62 + rnd() * 0.16) * m;
    carte.push({ p: V(Math.cos(a) * r, y - 0.35, Math.sin(a) * r), dir: V(Math.cos(a) * 0.2, 1, Math.sin(a) * 0.2).add(V(rnd() - 0.5, 0, rnd() - 0.5).multiplyScalar(0.16)).normalize(), lato: s.carta * (0.8 + rnd() * 0.35) * (1 - 0.35 * t * t), giro: Math.PI / 2 - a + (rnd() - 0.5) * 1.3, fase: rnd(), larga: 0.62 });
  }
  return { rami: rami, carte: carte,
    luce: function (q) { return 0.3 + 0.7 * morbido(0.25, 0.95, Math.hypot(q.x, q.z) / profilo(q.y)); },
    normale: function (q, su) { const r = Math.hypot(q.x, q.z) || 0.001; return su.set(q.x / r, 0.3, q.z / r).normalize(); },
    vento: function (q) { return 0.4 * q.y / s.alto; } };
}

function scheletroPalma(s) {
  const rnd = casualeNatura(s.seme * 7919), rami = [], carte = [];
  const p = curvaRamo(rnd, V(0, -0.3, 0), V(0.05, 1, 0.02), s.fusto + 0.4, 12, SU, 0.3, 0.03), cima = p[12];
  const raggi = p.map(function (q, i) { const t = i / 12; return s.r * (0.86 + 0.42 * Math.pow(t, 2.5)) * (i === 12 ? 0.5 : 1); });       // il tronco si gonfia di fibre in alto
  rami.push({ punti: p, raggi: raggi, livello: 0, vento: sfumaVento(12, 0, 0.16), luce: 0.95 });
  for (let k = 0; k < s.foglie; k++) {
    const q = k / (s.foglie - 1), a = k * 2.399963, alto = 1.35 - 2.35 * Math.pow(q, 0.8);        // dalle giovani in piedi alle vecchie che pendono
    const d = V(Math.cos(a), Math.tan(Math.max(-1.25, Math.min(1.35, alto))) , Math.sin(a)).normalize();
    carte.push({ p: cima.clone().addScaledVector(V(Math.cos(a), 0, Math.sin(a)), 0.1).addScaledVector(SU, 0.05 - q * 0.5), dir: d, lato: s.carta * (0.72 + 0.34 * Math.min(1, q * 2.5)) * (0.9 + rnd() * 0.2), giro: (rnd() - 0.5) * 0.5, fase: rnd(), piatta: true, ventaglio: true, vecchia: q });
  }
  return { rami: rami, carte: carte,
    luce: function (q, c) { return (0.5 + 0.5 * morbido(0.2, 1.1, Math.hypot(q.x - cima.x, q.y - cima.y + 0.3, q.z - cima.z))) * (1 - 0.35 * Math.max(0, c.vecchia - 0.7) / 0.3); },
    normale: function (q, su) { return su.set(q.x - cima.x, q.y - cima.y + 0.9, q.z - cima.z).normalize(); },
    vento: function () { return 0.45; } };
}

const SCHELETRI = { chioma: scheletroChioma, conifera: scheletroConifera, colonna: scheletroColonna, palma: scheletroPalma };
const memoria = new Map();
function scheletro(nome) {
  if (memoria.has(nome)) return memoria.get(nome);
  const s = SPECIE_NATURA[nome], q = SCHELETRI[s.tipo](s), rnd = casualeNatura(s.seme * 31337);
  // ordine a caso ma fisso: prendendo le prime N carte si resta sparsi su tutta la chioma (le grandi delle conifere per prime)
  for (let i = q.carte.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); const t = q.carte[i]; q.carte[i] = q.carte[j]; q.carte[j] = t; }
  q.carte.sort(function (a, b) { return (b.grande ? 1 : 0) - (a.grande ? 1 : 0); });
  memoria.set(nome, q);
  return q;
}
const ricche = new Map();                 // le forme "ricco" servono tre volte al caricamento (campi, misure, foto): si fanno una volta
export function dimenticaForme() { memoria.clear(); for (const g of ricche.values()) g.dispose(); ricche.clear(); }

const _x = V(), _z = V(), _q = V(), _n = V();
function carta(c, s, k, sk, strato, scala, piega) {
  // telaio: dir = verso la punta del rametto, x = larghezza, z = faccia
  const dir = k.dir, l = k.lato * scala, w = l * (k.larga || (s.tipo === "conifera" ? s.largaCarta : 1)) / 2;
  _x.crossVectors(dir, Math.abs(dir.y) > 0.95 ? V(1, 0, 0) : SU).normalize();
  _z.crossVectors(_x, dir).normalize();
  const co = Math.cos(k.giro), si = Math.sin(k.giro);
  const x = V().copy(_x).multiplyScalar(co).addScaledVector(_z, si), z = V().copy(_z).multiplyScalar(co).addScaledVector(_x, -si);
  if (z.y < 0 && k.piatta) z.negate();
  const vento = sk.vento(k.p), metti = function (a, b, giu, u, v) {
    _q.copy(k.p).addScaledVector(x, a * w).addScaledVector(dir, b * l).addScaledVector(z, giu * l);
    sk.normale(_q, _n);
    if (k.piatta) _n.addScaledVector(z, k.ventaglio ? 1.2 : 0.7); else _n.addScaledVector(z, 0.12 * Math.sign(z.dot(_n) || 1));
    // la punta si muove piu' del piede
    return c.punto(_q.x, _q.y, _q.z, _n.x, _n.y, _n.z, u, v, strato, vento + (k.vento || 0) + 0.18 * b, sk.luce(_q, k), k.fase);
  };
  if (k.ventaglio && piega) {
    // foglia di palma: gambo e ventaglio, aperta a V e con la punta che ricade
    const g = [];
    for (const [b, giu] of [[0, 0], [0.55, 0.03], [1, -0.1 - 0.12 * k.vecchia]]) g.push(metti(-1, b, giu + 0.09, 0, b), metti(0, b, giu, 0.5, b), metti(1, b, giu + 0.09, 1, b));
    for (const r of [0, 3]) c.i.push(g[r], g[r + 1], g[r + 3], g[r + 3], g[r + 1], g[r + 4], g[r + 1], g[r + 2], g[r + 4], g[r + 4], g[r + 2], g[r + 5]);
    return;
  }
  const u0 = k.fase > 0.5 ? 0 : 1, u1 = 1 - u0;                             // meta' delle carte sono specchiate
  if (piega) {
    const v = k.piatta ? -0.13 : 0.12;                                      // conifere: i rami ricadono ai lati
    const a = metti(-1, 0, v, u0, 0), b = metti(0, 0, 0, 0.5, 0), d = metti(1, 0, v, u1, 0), e = metti(-1, 1, v, u0, 1), f = metti(0, 1, 0, 0.5, 1), g = metti(1, 1, v, u1, 1);
    c.i.push(a, b, e, e, b, f, b, d, f, f, d, g);
  } else {
    const a = metti(-1, 0, 0, u0, 0), b = metti(1, 0, 0, u1, 0), d = metti(-1, 1, 0, u0, 1), e = metti(1, 1, 0, u1, 1);
    c.i.push(a, b, d, d, b, e);
  }
}

// La geometria di una specie a un livello ("ricco", "vicino", "medio")
export function formaNatura(nome, livello) {
  if (livello !== "ricco") return costruisci(nome, livello);
  if (!ricche.has(nome)) ricche.set(nome, costruisci(nome, livello));
  return ricche.get(nome);
}
function costruisci(nome, livello) {
  const s = SPECIE_NATURA[nome], sk = scheletro(nome), L = LIVELLI_NATURA[livello], c = new Cantiere();
  const corteccia = STRATO[s.corteccia], foglia = STRATO[s.foglia];
  let quota = L.carte, scala = 1, piega = L.piega;
  if (s.tipo === "conifera") { quota = { ricco: 1, vicino: 0.6, medio: 0.24 }[livello]; scala = { ricco: 1, vicino: 1.12, medio: 1.4 }[livello]; }
  else if (s.tipo === "palma") { quota = { ricco: 1, vicino: 0.9, medio: 0.6 }[livello]; scala = { ricco: 1, vicino: 1.02, medio: 1.12 }[livello]; }
  else if (s.tipo === "colonna") { quota = { ricco: 1, vicino: 0.5, medio: 0.2 }[livello]; scala = { ricco: 1, vicino: 1.25, medio: 1.7 }[livello]; }
  else {
    if (s.fusti) quota = { ricco: 1, vicino: 0.55, medio: 0.17 }[livello];
    scala = Math.pow(1 / quota, 0.4);                                       // meno carte, piu' grandi: la chioma resta piena uguale
  }
  const n = Math.round(sk.carte.length * quota);
  // Prima le carte esterne, poi quelle interne, i rami per ultimi: cio' che resta nascosto si scarta con la profondita' e non si
  // calcola (la chioma ha 3-4 strati di foglie uno sull'altro)
  const usate = sk.carte.slice(0, n), yc = s.chioma ? (s.tipo === "chioma" ? s.chioma[2] : null) : s.alto;
  const fuori = function (k) { const x = k.p.x + k.dir.x * k.lato / 2, y = k.p.y + k.dir.y * k.lato / 2, z = k.p.z + k.dir.z * k.lato / 2; return Math.hypot(x, yc === null ? 0 : (y - yc) * 0.8, z); };
  usate.sort(function (a, b) { return fuori(b) - fuori(a); });
  for (const k of usate) carta(c, s, k, sk, foglia, scala, piega);
  for (const r of sk.rami) if (L.lati[r.livello] > 0) tubo(c, r, L.lati[r.livello], Math.min(L.salto[r.livello], r.punti.length - 1), corteccia, s.metri, s);
  const g = c.finisci();
  if (s.scala) g.scale(s.scala, s.scala, s.scala);
  g.computeBoundingSphere();
  return g;
}

// Sagoma piena per le ombre oltre i primi metri: un guscio un po' piu' stretto della chioma e il tronco, senza foglie traforate.
// Costa un decimo delle carte (niente texture, due strati invece di otto) e le foglie esterne, fuori dal guscio, restano al sole.
export function formaOmbra(nome) {
  const s = SPECIE_NATURA[nome];
  if (s.tipo === "palma") return formaNatura(nome, "medio");
  const sk = scheletro(nome), c = new Cantiere(), ST = STRATO[s.corteccia], vento = function (y) { return 0.3 * Math.max(0, y) / s.alto; };
  tubo(c, sk.rami[0], 4, 4, ST, s.metri, s);
  if (s.tipo === "chioma") {
    const g = new THREE.IcosahedronGeometry(1, 1), p = g.attributes.position, [R, H, yc] = s.chioma, base = c.p.length / 3;
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i), y = p.getY(i), z = p.getZ(i), r = orlo(s, x, y, z) * 0.8, q = yc + y * H * r;
      c.punto(x * R * r, q, z * R * r, x, y, z, 0, 0, ST, vento(q), 1, 0);
      c.i.push(base + i);
    }
  } else {
    const anelli = s.tipo === "colonna" ? [[0.02, 0.5], [0.3, 0.78], [0.65, 0.66], [0.97, 0.05]] : [[0.04, 0.72], [0.1, 0.8], [0.5, 0.45], [0.97, 0.03]], lati = 7;
    anelli.forEach(function (a, i) {
      const y = s.fusto + (s.alto - s.fusto) * a[0], base = c.p.length / 3;
      for (let k = 0; k <= lati; k++) { const b = k / lati * 6.28319, x = Math.cos(b), z = Math.sin(b); c.punto(x * s.chioma[0] * a[1], y, z * s.chioma[0] * a[1], x, 0.2, z, 0, 0, ST, vento(y), 1, 0); }
      if (i > 0) for (let k = 0; k < lati; k++) { const q = base + k, w = q - lati - 1; c.i.push(w, q, w + 1, w + 1, q, q + 1); }
    });
  }
  const g = c.finisci();
  if (s.scala) g.scale(s.scala, s.scala, s.scala);
  return g;
}

// Forma con la sua ombra: in coda ai vertici c'e' una forma piu' leggera, che si usa SOLO nel passaggio delle ombre
// (natura_bosco.js cambia drawRange in quel momento). L'ombra di un albero non ha bisogno di quattromila triangoli.
export function conOmbra(forma, leggera) {
  const g = new THREE.BufferGeometry(), nv = forma.attributes.position.count, mv = leggera.attributes.position.count;
  for (const nome of ["position", "uv", "aNatura"]) {
    const a = forma.attributes[nome], b = leggera.attributes[nome], v = new a.array.constructor(a.array.length + b.array.length);
    v.set(a.array); v.set(b.array, a.array.length);
    g.setAttribute(nome, new THREE.BufferAttribute(v, a.itemSize));
  }
  const na = forma.attributes.normal.data.array, nb = leggera.attributes.normal.data.array, n = new Int8Array(na.length + nb.length);
  n.set(na); n.set(nb, na.length);
  g.setAttribute("normal", new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(n, 4), 3, 0, true));
  const ia = forma.index.array, ib = leggera.index.array, i = nv + mv > 65535 ? new Uint32Array(ia.length + ib.length) : new Uint16Array(ia.length + ib.length);
  i.set(ia);
  for (let k = 0; k < ib.length; k++) i[ia.length + k] = ib[k] + nv;
  g.setIndex(new THREE.BufferAttribute(i, 1));
  g.setDrawRange(0, ia.length);
  g.userData.vista = [0, ia.length];
  g.userData.ombra = [ia.length, ib.length];
  g.computeBoundingSphere();
  return g;
}

export function triangoli(g) { return g.index.count / 3; }
