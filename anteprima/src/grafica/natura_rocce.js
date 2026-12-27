// NATURA - massi, pietre e tronchi caduti (solo forme; il materiale lo sceglie istanze_natura.js).
// Proprietario: subagent 8 (geometria della natura).
//
// Un masso e' una sfera scolpita con una funzione: facce di spacco (piani a caso, spigoli appena smussati), strati di gneiss,
// rumore a tre scale. La stessa funzione da' le normali, quindi anche la forma da 80 triangoli prende la luce di quella da 2000.

import * as THREE from "three";
import { casualeNatura, rumore } from "./natura_forme.js";
import { STRATO } from "./natura_texture.js";

// Funzione del raggio nella direzione d (unitaria)
function scolpisci(seme, spacchi, ruvido) {
  const rnd = casualeNatura(seme * 7919), piani = [], f = seme * 0.713;
  for (let i = 0; i < spacchi; i++) {
    const v = new THREE.Vector3(rnd() * 2 - 1, (rnd() * 2 - 1) * 0.9, rnd() * 2 - 1).normalize();
    piani.push([v.x, v.y, v.z, 0.6 + rnd() * 0.24]);
  }
  const inclina = 0.35 + rnd() * 0.3;                                   // giacitura degli strati
  return function (x, y, z) {
    let r = 1.0 + 0.16 * rumore(x * 1.3 + f, y * 1.3, z * 1.3 - f);
    // minimo morbido fra la sfera e i piani
    const k = 26; let s = Math.exp(-k * r);
    for (const [a, b, c, d] of piani) { const q = x * a + y * b + z * c; if (q > 0.12) s += Math.exp(-k * d / q); }
    r = -Math.log(s) / k;
    const px = x * r, py = y * r, pz = z * r, banda = (py + px * inclina) * 5.5 + 0.8 * rumore(px * 1.6, py * 1.6 + f, pz * 1.6);
    r += 0.011 * ruvido * (Math.abs((banda % 1 + 1) % 1 - 0.5) * 4 - 1);
    r += ruvido * (0.05 * rumore(px * 3.1 - f, py * 3.1, pz * 3.1) + 0.028 * rumore(px * 7.3, py * 7.3 + f, pz * 7.3) + 0.012 * rumore(px * 16, py * 16, pz * 16 + f));
    return r;
  };
}

// seme, dettaglio (0 = 20 triangoli, 1 = 80, 4 = 500, 7 = 1280, 9 = 2000), misure sugli assi
export function formaMasso(seme, dettaglio, sx, sy, sz, opzioni) {
  const o = Object.assign({ spacchi: 11, ruvido: 1 }, opzioni), raggio = scolpisci(seme, o.spacchi, o.ruvido);
  const g = new THREE.IcosahedronGeometry(1, dettaglio), src = g.attributes.position, mappa = new Map(), p = [], n = [], c = [], ind = [];
  const punto = function (x, y, z, out) { const l = Math.hypot(x, y, z); x /= l; y /= l; z /= l; const r = raggio(x, y, z); return out.set(x * r * sx, y * r * sy, z * r * sz); };
  const a = new THREE.Vector3(), b = new THREE.Vector3(), d = new THREE.Vector3(), t1 = new THREE.Vector3(), t2 = new THREE.Vector3(), e = Math.max(0.045, 0.32 / (dettaglio + 1));
  for (let i = 0; i < src.count; i++) {
    const x = src.getX(i), y = src.getY(i), z = src.getZ(i), k = Math.round(x * 4096) + "," + Math.round(y * 4096) + "," + Math.round(z * 4096);
    let j = mappa.get(k);
    if (j === undefined) {
      j = p.length / 3;
      mappa.set(k, j);
      t1.set(-z, 0, x); if (t1.lengthSq() < 0.01) t1.set(1, 0, 0);
      t1.normalize(); t2.set(x, y, z).cross(t1).normalize();
      punto(x, y, z, a);
      punto(x + t1.x * e, y + t1.y * e, z + t1.z * e, b);
      punto(x + t2.x * e, y + t2.y * e, z + t2.z * e, d);
      b.sub(a); d.sub(a); b.cross(d).normalize();
      if (b.x * x + b.y * y + b.z * z < 0) b.negate();
      // scuro dove tocca terra e nelle rientranze
      const cavo = Math.min(1, Math.max(0, (Math.hypot(a.x / sx, a.y / sy, a.z / sz) - 0.62) / 0.3));
      const l = (0.5 + 0.5 * Math.min(1, Math.max(0, (a.y / sy + 0.55) / 0.8))) * (0.8 + 0.2 * cavo);
      p.push(a.x, a.y, a.z); n.push(b.x, b.y, b.z); c.push(l, l * 0.99, l * 0.965);
    }
    ind.push(j);
  }
  const f = new THREE.BufferGeometry();
  f.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  f.setAttribute("normal", new THREE.Float32BufferAttribute(n, 3));
  f.setAttribute("color", new THREE.Float32BufferAttribute(c, 3));
  f.setIndex(ind);
  return f;
}

// Una manciata di pietre sparse in un metro e mezzo, mezze affondate
export function formaGhiaione(seme, quante, dettaglio) {
  const rnd = casualeNatura(seme), v = { position: [], normal: [], color: [] }, ind = [];
  for (let i = 0; i < quante; i++) {
    const r = 0.06 + rnd() * rnd() * 0.24, a = rnd() * 6.283, dist = Math.sqrt(rnd()) * 0.85;
    const f = formaMasso(seme * 31 + i, dettaglio, r * (1 + rnd() * 0.4), r * (0.6 + rnd() * 0.25), r, { spacchi: 8, ruvido: 0.8 });
    f.rotateY(rnd() * 6.283);
    f.translate(Math.cos(a) * dist, r * 0.2, Math.sin(a) * dist);
    const base = v.position.length / 3, tinta = 0.82 + rnd() * 0.32;
    for (const k in v) for (const q of f.attributes[k].array) v[k].push(k === "color" ? q * tinta : q);
    for (const q of f.index.array) ind.push(q + base);
  }
  const g = new THREE.BufferGeometry();
  for (const k in v) g.setAttribute(k, new THREE.Float32BufferAttribute(v[k], 3));
  g.setIndex(ind);
  return g;
}

// Tronco caduto lungo l'asse x (lungo 1: lo allunga l'istanza), con le punte spezzate, monconi di ramo e la curva dei tronchi veri.
// Stessi vertici degli alberi: si veste con materialeNatura (corteccia) e fa ombra con ombraNatura.
export function formaTroncoCaduto(lati, anelli) {
  const rnd = casualeNatura(4711), p = [], n = [], uv = [], d = [], ind = [], ST = STRATO.c_castagno;
  const metti = function (x, y, z, nx, ny, nz, u, v, luce) { p.push(x, y, z); n.push(nx, ny, nz); uv.push(u, v); d.push(ST, 0, Math.round(255 * luce), 0); return p.length / 3 - 1; };
  let prima = -1;
  const asseY = function (t) { return 0.05 * Math.sin(t * 3.1) - 0.02; }, asseZ = function (t) { return 0.09 * Math.sin(t * 2.3 + 0.6); };
  for (let i = 0; i <= anelli; i++) {
    const t = i / anelli, capo = i === 0 || i === anelli;
    let r = 0.25 - 0.1 * t, base = p.length / 3;
    for (let k = 0; k <= lati; k++) {
      const a = k / lati * 6.28318, co = Math.cos(a), si = Math.sin(a), g = 1 + 0.12 * rumore(co * 1.7 + 5, t * 7, si * 1.7);
      const spezzato = capo ? (0.035 * rumore(co * 3 + 9, i, si * 3)) : 0;
      metti(t - 0.5 + spezzato, asseY(t) + co * r * g, asseZ(t) + si * r * g, 0, co, si, k / lati * 2, t * 5, 0.5 + 0.5 * Math.min(1, Math.max(0, co * 0.8 + 0.6)));
    }
    if (prima >= 0) for (let k = 0; k < lati; k++) ind.push(prima + k, prima + k + 1, base + k, base + k, prima + k + 1, base + k + 1);
    prima = base;
    if (capo) {            // la sezione: legno rientrato e scuro
      const verso = i === 0 ? -1 : 1, centro = metti(t - 0.5 - verso * 0.02, asseY(t), asseZ(t), verso, 0, 0, 0.5, 0.5, 0.35), orlo = [];
      for (let k = 0; k <= lati; k++) { const j = (base + k) * 3; orlo.push(metti(p[j], p[j + 1], p[j + 2], verso, 0, 0, 0.5 + 0.2 * Math.cos(k), 0.5 + 0.2 * Math.sin(k), 0.55)); }
      for (let k = 0; k < lati; k++) if (verso < 0) ind.push(centro, orlo[k + 1], orlo[k]); else ind.push(centro, orlo[k], orlo[k + 1]);
    }
  }
  if (anelli > 3) for (let m = 0; m < 4; m++) {       // monconi
    const t = 0.25 + m * 0.18, a = m * 2.1 + 0.4, co = Math.cos(a), si = Math.sin(a), lung = 0.34 + rnd() * 0.25, base = p.length / 3;
    for (let i = 0; i < 2; i++) for (let k = 0; k <= 5; k++) {
      const b = k / 5 * 6.283, r = 0.055 * (1 - 0.55 * i), ux = Math.cos(b) * r * 0.25, w = Math.sin(b) * r, h = 0.1 + i * lung;
      metti(t - 0.5 + ux + i * 0.035, asseY(t) + co * h - si * w, asseZ(t) + si * h + co * w, Math.cos(b), -si * Math.sin(b), co * Math.sin(b), k / 5, i * 0.8, 0.8);
    }
    for (let k = 0; k < 5; k++) ind.push(base + k, base + 6 + k, base + k + 1, base + k + 1, base + 6 + k, base + 7 + k);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(n, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute("aNatura", new THREE.BufferAttribute(new Uint8Array(d), 4));
  g.setIndex(ind);
  return g;
}
// Muschio sulla schiena del tronco (GLSL per l'opzione "mescola" di materialeNatura)
export const MUSCHIO_TRONCO = `
          {
            float suN = inverseTransformDirection(normalize(vNormal), viewMatrix).y;
            float chiazzaN = texture(tNatura, vec3(vUvN * 0.37, vStrato)).g * 2.2;
            diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.075, 0.1, 0.028) * (0.6 + cN.g * 3.0), smoothstep(0.45, 0.85, suN + chiazzaN * 0.5 - 0.2) * 0.85);
          }`;
