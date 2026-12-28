// ARREDO: forme ricche, viste da vicino. Stesse posizioni, misure e versi di quelle semplici (arredo.js, dettagli.js, locarno_disegno.js):
// tutte guardano verso -z. Proprietario: subagent 9.

import * as THREE from "three";
import { nuovaForma, quad, cassa, tubo, geometria } from "./edifici_forme.js";

const memo = new Map();
function hex(h) {
  let c = memo.get(h);
  if (!c) { const k = new THREE.Color(h); c = [k.r, k.g, k.b]; memo.set(h, c); }
  return c;
}
function forma(disegna) { const f = nuovaForma(); disegna(f); return geometria(f); }

// Tubo lungo una linea di punti [x, y, z, raggio]; sezione tonda con "lati" facce
function linea(f, punti, lati, colore) {
  const base = f.pos.length / 3, n = punti.length, d = new THREE.Vector3(), a = new THREE.Vector3(), b = new THREE.Vector3();
  for (let i = 0; i < n; i++) {
    const p = punti[i], q0 = punti[Math.max(0, i - 1)], q1 = punti[Math.min(n - 1, i + 1)];
    d.set(q1[0] - q0[0], q1[1] - q0[1], q1[2] - q0[2]).normalize();
    a.set(1, 0, 0);
    if (Math.abs(d.x) > 0.9) a.set(0, 0, 1);
    a.addScaledVector(d, -a.dot(d)).normalize();
    b.crossVectors(d, a);
    for (let k = 0; k <= lati; k++) {
      const t = k / lati * Math.PI * 2, c = Math.cos(t), s = Math.sin(t), x = a.x * c + b.x * s, y = a.y * c + b.y * s, z = a.z * c + b.z * s;
      f.pos.push(p[0] + x * p[3], p[1] + y * p[3], p[2] + z * p[3]); f.nor.push(x, y, z); f.col.push(colore[0], colore[1], colore[2]);
      if (i > 0 && k < lati) { const v = base + i * (lati + 1) + k, u = v - lati - 1; f.ind.push(u, u + 1, v + 1, u, v + 1, v); }
    }
  }
}
// Solido di rotazione: profilo [[raggio, y], ...] dal basso in alto
function tornito(f, x, z, profilo, lati, colore) {
  for (let i = 0; i + 1 < profilo.length; i++) tubo(f, x, z, profilo[i][1], profilo[i + 1][1], profilo[i][0], profilo[i + 1][0], lati, colore, i === profilo.length - 2);
}

// Lampione stradale: basamento con bulloni e sportello, palo rastremato, braccio curvo, armatura a LED con alette. La lampada che si
// accende resta la forma a parte di dettagli.js (centro 0, 6.0, -1.35)
export function lampioneRicco() {
  return forma(function (f) {
    const P = hex(0x5d6168), B = hex(0x4a4d52), A = hex(0x40444a);
    cassa(f, -0.17, 0.17, 0, 0.03, -0.17, 0.17, B, "s");
    for (const x of [-0.13, 0.13]) for (const z of [-0.13, 0.13]) tubo(f, x, z, 0.03, 0.07, 0.018, 0.018, 6, P, true);
    tornito(f, 0, 0, [[0.14, 0.03], [0.125, 0.12], [0.11, 0.5], [0.082, 0.56]], 12, B);
    tornito(f, 0, 0, [[0.082, 0.56], [0.05, 5.5]], 12, P);
    cassa(f, -0.045, 0.045, 0.85, 1.25, 0.05, 0.088, A);            // sportello
    tornito(f, 0, 0, [[0.065, 5.4], [0.065, 5.52]], 12, B);
    linea(f, [[0, 5.45, 0, 0.048], [0, 5.78, -0.03, 0.045], [0, 5.98, -0.17, 0.042], [0, 6.07, -0.42, 0.038], [0, 6.09, -0.75, 0.036], [0, 6.09, -1.05, 0.036]], 8, P);
    // armatura: guscio piu' stretto in punta, dissipatore sopra, cornice attorno alla lampada
    const y0 = 5.985, y1 = 6.09, y2 = 6.13;
    const g = [[-0.13, -0.93], [0.13, -0.93], [0.23, -1.08], [0.23, -1.66], [0.15, -1.76], [-0.15, -1.76], [-0.23, -1.66], [-0.23, -1.08]];
    for (let i = 0; i < 8; i++) {
      const a = g[i], b = g[(i + 1) % 8], s = 0.82, m = function (p) { return [p[0] * s, y2, -1.35 + (p[1] + 1.35) * s]; };
      quad(f, [b[0], y0, b[1]], [a[0], y0, a[1]], [a[0], y1, a[1]], [b[0], y1, b[1]].slice(), A);
      quad(f, [b[0], y1, b[1]], [a[0], y1, a[1]], m(a), m(b), A);
    }
    quad(f, [-0.18, y2, -1.09], [0.18, y2, -1.09], [0.18, y2, -1.63], [-0.18, y2, -1.63], A);
    for (let i = 0; i < 7; i++) { const x = -0.15 + i * 0.05; cassa(f, x - 0.006, x + 0.006, y2, y2 + 0.035, -1.58, -1.14, P, "s"); }
    for (const [x0, x1, z0, z1] of [[-0.21, -0.17, -1.68, -1.02], [0.17, 0.21, -1.68, -1.02], [-0.17, 0.17, -1.72, -1.66], [-0.17, 0.17, -1.04, -0.98]]) cassa(f, x0, x1, y0 - 0.03, y0 + 0.06, z0, z1, A, "a");
  });
}

// Panchina: doghe curve su due fianchi di ghisa con bracciolo (larga 1,7 m; schienale verso +z)
export function panchinaRicca() {
  return forma(function (f) {
    const L = hex(0x8a6a45), S = hex(0x7b5d3b), G = hex(0x24272a);
    const doga = function (y, z, gira, col) {      // sezione 7,5 x 3 cm girata attorno all'asse x
      const c = Math.cos(gira), s = Math.sin(gira), h = 0.036, t = 0.015, P = [[-h, -t], [h, -t], [h, t], [-h, t]].map(function (p) { return [y + p[0] * s + p[1] * c, z + p[0] * c - p[1] * s]; });
      for (let i = 0; i < 4; i++) { const a = P[i], b = P[(i + 1) % 4]; quad(f, [0.85, a[0], a[1]], [-0.85, a[0], a[1]], [-0.85, b[0], b[1]], [0.85, b[0], b[1]], col); }
      quad(f, [0.85, P[0][0], P[0][1]], [0.85, P[1][0], P[1][1]].slice(), [0.85, P[2][0], P[2][1]], [0.85, P[3][0], P[3][1]], col);
      quad(f, [-0.85, P[3][0], P[3][1]], [-0.85, P[2][0], P[2][1]], [-0.85, P[1][0], P[1][1]], [-0.85, P[0][0], P[0][1]], col);
    };
    for (let i = 0; i < 5; i++) doga(0.455 + (i === 0 ? -0.012 : 0) + (i > 3 ? 0.006 : 0), -0.185 + i * 0.085, i === 0 ? 0.25 : 0, i % 2 ? L : S);
    for (let i = 0; i < 4; i++) doga(0.58 + i * 0.105, 0.215 + i * 0.024, 1.35, i % 2 ? S : L);
    for (const x of [-0.74, 0.74]) {
      linea(f, [[x, 0.01, -0.2, 0.024], [x, 0.2, -0.15, 0.02], [x, 0.42, -0.2, 0.022]], 6, G);
      linea(f, [[x, 0.01, 0.28, 0.024], [x, 0.22, 0.17, 0.02], [x, 0.43, 0.2, 0.022], [x, 0.7, 0.27, 0.02], [x, 0.94, 0.325, 0.018]], 6, G);
      linea(f, [[x, 0.425, -0.22, 0.02], [x, 0.415, 0, 0.018], [x, 0.43, 0.2, 0.02]], 6, G);
      linea(f, [[x, 0.42, -0.19, 0.018], [x, 0.6, -0.22, 0.018], [x, 0.665, -0.16, 0.02], [x, 0.67, 0.1, 0.02], [x, 0.69, 0.26, 0.018]], 6, G);
      linea(f, [[x, 0.2, -0.15, 0.013], [x, 0.27, 0.02, 0.013], [x, 0.22, 0.17, 0.013]], 5, G);
      for (const z of [-0.2, 0.28]) cassa(f, x - 0.04, x + 0.04, 0, 0.015, z - 0.05, z + 0.05, G, "s");
    }
  });
}

// Cestino: palo, contenitore a stecche di lamiera, anello, coperchio bombato con la bocca
export function cestinoRicco() {
  return forma(function (f) {
    const V = hex(0x2f5a3f), S = hex(0x24462f), N = hex(0x1f2326), P = hex(0x2d3034);
    cassa(f, -0.09, 0.09, 0, 0.015, -0.09, 0.09, P, "s");
    tubo(f, 0, 0, 0.015, 0.2, 0.03, 0.03, 10, P);
    tornito(f, 0, 0, [[0.1, 0.13], [0.19, 0.15], [0.2, 0.18], [0.212, 0.82]], 20, S);
    for (let i = 0; i < 20; i++) {                // stecche verticali
      const a = i / 20 * Math.PI * 2, c = Math.cos(a), s = Math.sin(a), k = 0.02;
      const p = function (r, t, y) { return [c * r - s * t, y, s * r + c * t]; };
      quad(f, p(0.206, k, 0.19), p(0.206, -k, 0.19), p(0.222, -k, 0.8), p(0.222, k, 0.8), V);
    }
    for (const y of [0.17, 0.78]) { tubo(f, 0, 0, y, y + 0.035, 0.226, 0.226, 20, N, true); }
    tubo(f, 0, 0, 0.82, 0.92, 0.15, 0.15, 16, hex(0x0c0e0f));
    for (let i = 0; i < 4; i++) { const a = i / 4 * Math.PI * 2 + 0.4; tubo(f, Math.cos(a) * 0.2, Math.sin(a) * 0.2, 0.8, 0.93, 0.01, 0.01, 6, N); }
    tornito(f, 0, 0, [[0.235, 0.92], [0.24, 0.94], [0.2, 0.975], [0.1, 0.995], [0.02, 1.0]], 20, N);
  });
}

// Pensilina dell'autobus: telaio, tetto con il bordo, vetri con i montanti, panca a doghe, orario
export function pensilinaRicca() {
  return forma(function (f) {
    const T = hex(0x3d4a52), V = hex(0x9bb7c4), P = hex(0x2d3034), L = hex(0x8a6a45);
    cassa(f, -1.7, 1.7, 2.56, 2.6, -0.65, 0.85, T, "");
    for (const [x0, x1, z0, z1] of [[-1.74, 1.74, -0.69, -0.63], [-1.74, 1.74, 0.83, 0.89], [-1.74, -1.68, -0.63, 0.83], [1.68, 1.74, -0.63, 0.83]]) cassa(f, x0, x1, 2.49, 2.64, z0, z1, P, "");
    for (const x of [-0.85, 0, 0.85]) cassa(f, x - 0.03, x + 0.03, 2.49, 2.56, -0.63, 0.83, P, "a");
    for (const x of [-1.62, 1.62]) for (const z of [-0.5, 0.78]) { cassa(f, x - 0.045, x + 0.045, 0, 2.5, z - 0.045, z + 0.045, P, "as"); cassa(f, x - 0.09, x + 0.09, 0, 0.015, z - 0.09, z + 0.09, P, "s"); }
    cassa(f, -1.57, 1.57, 0.55, 2.45, 0.765, 0.785, V, "");
    for (const x of [-1.62, 1.62]) cassa(f, x - 0.01, x + 0.01, 0.55, 2.45, -0.45, 0.735, V, "");
    for (const x of [-0.53, 0.53]) cassa(f, x - 0.025, x + 0.025, 0.5, 2.5, 0.75, 0.8, P, "as");
    for (const y of [0.5, 2.43]) cassa(f, -1.6, 1.6, y, y + 0.05, 0.75, 0.8, P, "");
    for (let i = 0; i < 4; i++) cassa(f, -1.1, 1.1, 0.47, 0.5, 0.36 + i * 0.1, 0.44 + i * 0.1, L, "");
    for (const x of [-0.9, 0.9]) { cassa(f, x - 0.025, x + 0.025, 0.42, 0.47, 0.36, 0.78, P, "a"); cassa(f, x - 0.025, x + 0.025, 0, 0.42, 0.6, 0.65, P, "as"); }
    cassa(f, 0.72, 1.3, 1.1, 1.95, 0.735, 0.76, P, "d"); quad(f, [1.27, 1.13, 0.732], [0.75, 1.13, 0.732], [0.75, 1.92, 0.732], [1.27, 1.92, 0.732], hex(0xe8e6dc));
  });
}

// Semaforo: palo con piastra, tre moduli con la visiera, pannello di contrasto col bordo bianco. Le lenti accese (quota 3.3, passo 0.3,
// raggio 0.1, z -0.132) sono la forma di emissive_semafori.js e restano davanti a tutto
export function semaforoRicco() {
  return forma(function (f) {
    const P = hex(0x3b3d40), N = hex(0x161718), B = hex(0xd8d8d4);
    cassa(f, -0.14, 0.14, 0, 0.025, -0.14, 0.14, P, "s");
    tornito(f, 0, 0, [[0.085, 0.025], [0.075, 0.9], [0.058, 0.96], [0.05, 3.5]], 12, P);
    tornito(f, 0, 0, [[0.055, 3.5], [0.03, 3.54]], 12, P);
    for (let k = 0; k < 3; k++) {
      const y = 3.3 - k * 0.3;
      cassa(f, -0.15, 0.15, y - 0.143, y + 0.143, -0.12, 0.1, N, "");
      const R = 0.125, n = 10, z0 = -0.12, z1 = -0.33;      // visiera: tre quarti di tubo, piu' lunga in alto
      for (let i = 0; i < n; i++) {
        const a = -0.35 + (Math.PI + 0.7) * i / n, b = -0.35 + (Math.PI + 0.7) * (i + 1) / n;
        const fine = function (t) { return z0 + (z1 - z0) * (0.35 + 0.65 * Math.max(0, Math.sin(t))); };
        const A = function (z) { return [Math.cos(a) * R, y + Math.sin(a) * R, z]; }, C = function (z) { return [Math.cos(b) * R, y + Math.sin(b) * R, z]; };
        quad(f, A(z0), A(fine(a)), C(fine(b)), C(z0), N);
        quad(f, C(z0), C(fine(b)), A(fine(a)), A(z0), N);
      }
    }
    cassa(f, -0.27, 0.27, 2.42, 3.58, 0.0, 0.012, B, "");
    cassa(f, -0.24, 0.24, 2.45, 3.55, -0.008, 0.02, N, "");
    for (const y of [2.62, 3.38]) cassa(f, -0.05, 0.05, y - 0.03, y + 0.03, 0.02, 0.11, P, "");
  });
}

// Palo di un cartello, alto 1 (l'istanza lo allunga): tondo, col tappo e il collare di cemento a terra
export function paloRicco(raggio, altezza) {
  const h = altezza || 1;
  return forma(function (f) {
    const Z = hex(0x8d9096);
    tubo(f, 0, 0, 0, h * 0.992, raggio, raggio, 12, Z);
    tornito(f, 0, 0, [[raggio * 1.12, h * 0.985], [raggio * 1.12, h * 0.996], [raggio * 0.4, h]], 12, hex(0x4a4d52));
    tornito(f, 0, 0, [[raggio * 2.6, 0], [raggio * 2.4, h * 0.012], [raggio, h * 0.018]], 12, hex(0x9a978f));
  });
}

// Dissuasore di pietra: base, fusto con due scanalature, testa tonda
export function dissuasoreRicco() {
  return forma(function (f) {
    const G = hex(0x9c9a93), S = hex(0x6d6b66);
    tornito(f, 0, 0, [[0.185, 0], [0.185, 0.05], [0.16, 0.08], [0.147, 0.5]], 18, G);
    tornito(f, 0, 0, [[0.136, 0.5], [0.136, 0.52]], 18, S);
    tornito(f, 0, 0, [[0.148, 0.52], [0.145, 0.6]], 18, G);
    tornito(f, 0, 0, [[0.134, 0.6], [0.134, 0.62]], 18, S);
    const cupola = [[0.146, 0.62], [0.15, 0.7]];
    for (let i = 1; i <= 6; i++) { const a = i / 6 * Math.PI / 2; cupola.push([Math.max(0.004, 0.15 * Math.cos(a)), 0.7 + 0.2 * Math.sin(a)]); }
    tornito(f, 0, 0, cupola, 18, G);
  });
}

// Fontana di granito: vasca con il bordo, colonna con cimasa e due cannelle
export function fontanaRicca() {
  return forma(function (f) {
    const G = hex(0xa9a59b), C = hex(0x99958b), O = hex(0x8a6f3c);
    tornito(f, 0, 0, [[0.78, 0], [0.78, 0.08], [0.62, 0.14], [0.66, 0.3], [0.74, 0.46], [0.8, 0.5], [0.8, 0.62], [0.77, 0.64]], 24, G);
    tubo(f, 0, 0, 0.6, 0.645, 0.645, 0.645, 24, hex(0x3f6673), true);
    tornito(f, 0, 0, [[0.2, 0.62], [0.2, 0.74], [0.15, 0.8], [0.12, 1.16], [0.18, 1.22], [0.18, 1.27], [0.1, 1.33], [0.03, 1.4]], 14, C);
    for (const s of [-1, 1]) linea(f, [[s * 0.11, 1.05, 0, 0.018], [s * 0.26, 1.06, 0, 0.016], [s * 0.31, 1.0, 0, 0.016]], 7, O);
  });
}

// --- Barriere: moduli lunghi 1 lungo x (l'istanza li allunga); y in metri; z = verso la strada ---
// Nastro a doppia onda (0,31 m), davanti al nastro piatto lontano che sta su z = 0
export function guardrailRicco(dueLati) {
  return forma(function (f) {
    const Z = hex(0xc9ccd0);
    const onda = [[0.495, 0.012], [0.515, 0.05], [0.56, 0.083], [0.595, 0.075], [0.632, 0.022], [0.668, 0.022], [0.705, 0.075], [0.74, 0.083], [0.785, 0.05], [0.805, 0.012]];
    for (const v of dueLati ? [1, -1] : [1]) for (let i = 0; i + 1 < onda.length; i++) {
      const a = onda[i], b = onda[i + 1];
      if (v > 0) quad(f, [-0.5, a[0], a[1]], [0.5, a[0], a[1]], [0.5, b[0], b[1]], [-0.5, b[0], b[1]], Z);
      else quad(f, [0.5, a[0], -a[1]], [-0.5, a[0], -a[1]], [-0.5, b[0], -b[1]], [0.5, b[0], -b[1]], Z);
    }
    if (!dueLati) for (const y of [0.495, 0.805]) quad(f, [-0.5, y, -0.004], [0.5, y, -0.004], [0.5, y, 0.012], [-0.5, y, 0.012], Z);
  });
}
// Palo a C con il distanziatore e il bullone, dietro il nastro
export function paloGuardrail() {
  return forma(function (f) {
    const Z = hex(0x9ea1a6);
    cassa(f, -0.06, 0.06, -0.5, 0.78, -0.135, -0.13, Z, "s");
    for (const x of [-0.06, 0.055]) cassa(f, x, x + 0.005, -0.5, 0.78, -0.13, -0.05, Z, "s");
    for (const x of [-0.055, 0.035]) cassa(f, x, x + 0.02, -0.5, 0.78, -0.055, -0.05, Z, "s");
    cassa(f, -0.05, 0.05, 0.55, 0.75, -0.05, 0.02, Z, "");
    tubo(f, 0, 0.03, 0.638, 0.662, 0.02, 0.02, 8, hex(0x6f7276), true);
  });
}
// Terminale a coda di pesce: allarga e chiude il nastro (x da 0 a 0,45 fuori dal capo)
export function terminaleGuardrail() {
  return forma(function (f) {
    const Z = hex(0xb9bcc0), N = 5;
    for (let i = 0; i < N; i++) {
      const p = function (k) { const t = k / N, a = t * Math.PI * 0.62; return { x: Math.sin(a) * 0.3, z: 0.05 - (1 - Math.cos(a)) * 0.17, m: 0.155 + 0.05 * Math.sin(t * Math.PI) }; }, a = p(i), b = p(i + 1);
      quad(f, [a.x, 0.65 - a.m, a.z], [b.x, 0.65 - b.m, b.z], [b.x, 0.65 + b.m, b.z], [a.x, 0.65 + a.m, a.z], Z);
      quad(f, [b.x, 0.65 - b.m, b.z], [a.x, 0.65 - a.m, a.z], [a.x, 0.65 + a.m, a.z], [b.x, 0.65 + b.m, b.z], Z);
    }
  });
}
// Elemento New Jersey: piede verticale, scarpa, parete; contiene il profilo semplice di strade.js (mezza base 0,26, testa 0,10, alto 0,85)
export function jerseyRicca() {
  return forma(function (f) {
    const C = hex(0xb9b7b0), S = hex(0x9d9b94), g = 0.4985;
    const p = [[0.315, -0.05], [0.31, 0.08], [0.21, 0.32], [0.125, 0.84], [0.105, 0.875]];
    for (const v of [1, -1]) for (let i = 0; i + 1 < p.length; i++) {
      const a = p[i], b = p[i + 1], x = g * v;
      quad(f, [-x, a[1], a[0] * v], [x, a[1], a[0] * v], [x, b[1], b[0] * v], [-x, b[1], b[0] * v], i === 0 ? S : C);
    }
    quad(f, [-g, 0.875, 0.105], [g, 0.875, 0.105], [g, 0.875, -0.105], [-g, 0.875, -0.105], C);
    for (const v of [1, -1]) for (let i = 0; i + 1 < p.length; i++) {      // testate del giunto
      const a = p[i], b = p[i + 1], x = g * v;
      quad(f, [x, a[1], a[0] * v], [x, a[1], -a[0] * v], [x, b[1], -b[0] * v], [x, b[1], b[0] * v], S);
    }
  });
}
// Ringhiera con mancorrente tondo e bacchette: alta = altezza in metri, passo giusto per un modulo da "largo" metri
export function ringhieraRicca(alta, largo, colore, montante) {
  return forma(function (f) {
    const F = hex(colore), n = Math.round(largo / 0.125), k = 1 / largo;
    const tondo = function (y, r) {      // tubo lungo x: 8 facce
      for (let i = 0; i < 8; i++) {
        const a = i / 8 * Math.PI * 2, b = (i + 1) / 8 * Math.PI * 2;
        quad(f, [-0.5, y + Math.sin(a) * r, Math.cos(a) * r], [0.5, y + Math.sin(a) * r, Math.cos(a) * r], [0.5, y + Math.sin(b) * r, Math.cos(b) * r], [-0.5, y + Math.sin(b) * r, Math.cos(b) * r], F);
      }
    };
    tondo(alta, 0.036);
    cassa(f, -0.5, 0.5, 0.13, 0.165, -0.028, 0.028, F, "l");
    cassa(f, -0.5, 0.5, alta - 0.14, alta - 0.11, -0.018, 0.018, F, "l");
    for (let i = 0; i < n; i++) { const x = -0.5 + (i + 0.5) / n; cassa(f, x - 0.008 * k, x + 0.008 * k, 0.16, alta - 0.12, -0.008, 0.008, F, "as"); }
    if (montante) {
      cassa(f, -0.5, -0.5 + 0.06 * k, -0.2, alta - 0.03, -0.035, 0.035, F, "as");
      cassa(f, -0.5 - 0.03 * k, -0.5 + 0.09 * k, 0, 0.02, -0.07, 0.07, F, "s");
    }
  });
}
