// RILIEVO DEGLI EDIFICI - le forme unitarie, ripetute con le istanze (edifici_rilievo.js). Proprietario: subagent 9.
//
// Convenzione: x = lungo il muro (da -0,5 a 0,5), y = in alto (da 0 a 1), z = fuori dal muro (0 = piano del muro).
// Ogni istanza la allunga con la sua matrice fino alla misura vera in metri. Il lato contro il muro non si disegna: non si vede mai.
// Il colore dei vertici si moltiplica per quello dell'istanza (di norma 1 = tutto il colore dell'istanza).

import * as THREE from "three";

export function nuovaForma() { return { pos: [], nor: [], col: [], ind: [] }; }

// Quadrilatero a, b, c, d in senso antiorario visto da fuori; la normale si calcola
export function quad(f, a, b, c, d, colore) {
  const k = f.pos.length / 3, u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], v = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
  let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  const l = Math.hypot(n[0], n[1], n[2]) || 1;
  n = [n[0] / l, n[1] / l, n[2] / l];
  const t = colore || 1, q = typeof t === "number" ? [t, t, t] : t;
  for (const p of [a, b, c, d]) { f.pos.push(p[0], p[1], p[2]); f.nor.push(n[0], n[1], n[2]); f.col.push(q[0], q[1], q[2]); }
  f.ind.push(k, k + 1, k + 2, k, k + 2, k + 3);
}

// Scatola; salta = facce che non servono ("d" dietro, "s" sotto, "a" alto, "l" lati)
export function cassa(f, x0, x1, y0, y1, z0, z1, colore, salta) {
  const no = salta === undefined ? "d" : salta;
  quad(f, [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], colore);
  if (!no.includes("l")) {
    quad(f, [x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], colore);
    quad(f, [x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], colore);
  }
  if (!no.includes("a")) quad(f, [x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0], colore);
  if (!no.includes("s")) quad(f, [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], colore);
  if (!no.includes("d")) quad(f, [x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], colore);
}

// Tronco di cono in piedi (o un anello con r diversi), lati lisci
export function tubo(f, cx, cz, y0, y1, r0, r1, lati, colore, coperchio) {
  const k = f.pos.length / 3, t = colore || 1, q = typeof t === "number" ? [t, t, t] : t;
  for (let i = 0; i <= lati; i++) {
    const a = i / lati * Math.PI * 2, c = Math.cos(a), s = Math.sin(a);
    f.pos.push(cx + c * r0, y0, cz + s * r0, cx + c * r1, y1, cz + s * r1);
    f.nor.push(c, 0, s, c, 0, s);
    f.col.push(q[0], q[1], q[2], q[0], q[1], q[2]);
    if (i < lati) { const b = k + i * 2; f.ind.push(b, b + 1, b + 3, b, b + 3, b + 2); }
  }
  if (coperchio) {
    const b = f.pos.length / 3;
    for (let i = 0; i < lati; i++) {
      const a = i / lati * Math.PI * 2;
      f.pos.push(cx + Math.cos(a) * r1, y1, cz + Math.sin(a) * r1); f.nor.push(0, 1, 0); f.col.push(q[0], q[1], q[2]);
      if (i > 1) f.ind.push(b, b + i, b + i - 1);
    }
  }
}

export function geometria(f) {
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(f.pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(f.nor, 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(f.col, 3));
  g.setIndex(f.ind);
  return g;
}

function forma(disegna) { const f = nuovaForma(); disegna(f); return geometria(f); }

// Blocco: davanzali, stipiti, marcapiani, cornicioni, solette, zoccoli, travetti (10 triangoli)
export function formaBlocco() { return forma(function (f) { cassa(f, -0.5, 0.5, 0, 1, 0, 1); }); }

// Lo stesso blocco visto da oltre 40 m, senza le due testate (6 triangoli): fronte, sopra e sotto
export function formaBloccoLontano() { return forma(function (f) { cassa(f, -0.5, 0.5, 0, 1, 0, 1, 1, "dl"); }); }

// Pannello pieno: tutte e sei le facce (parapetti dei balconi visti da lontano)
export function formaScatola() { return forma(function (f) { cassa(f, -0.5, 0.5, 0, 1, -0.5, 0.5, 1, "s"); }); }

// Un'anta di persiana: telaio e stecche inclinate, con il fondo in ombra
export function formaPersiana(stecche) {
  return forma(function (f) {
    const B = 0.1, H = 0.035, buio = 0.34;
    quad(f, [-0.5 + B, H, 0.3], [0.5 - B, H, 0.3], [0.5 - B, 1 - H, 0.3], [-0.5 + B, 1 - H, 0.3], buio);
    cassa(f, -0.5, -0.5 + B, 0, 1, 0, 1);
    cassa(f, 0.5 - B, 0.5, 0, 1, 0, 1);
    cassa(f, -0.5 + B, 0.5 - B, 1 - H, 1, 0.1, 1, 1, "dla");
    cassa(f, -0.5 + B, 0.5 - B, 0, H, 0.1, 1, 1, "dls");
    cassa(f, -0.5 + B, 0.5 - B, 0.49, 0.515, 0.1, 1, 1, "dl");
    for (const [da, a] of [[H, 0.49], [0.515, 1 - H]]) {
      const n = Math.round(stecche / 2), p = (a - da) / n;
      for (let i = 0; i < n; i++) {
        const y = da + i * p;
        quad(f, [-0.5 + B, y + p * 0.1, 0.92], [0.5 - B, y + p * 0.1, 0.92], [0.5 - B, y + p * 0.95, 0.42], [-0.5 + B, y + p * 0.95, 0.42]);
        quad(f, [-0.5 + B, y - p * 0.05, 0.92], [0.5 - B, y - p * 0.05, 0.92], [0.5 - B, y + p * 0.1, 0.92], [-0.5 + B, y + p * 0.1, 0.92], 0.9);
      }
    }
  });
}

// Anta vista da oltre 40 m: telaio in luce e campo un po' piu' scuro (stesso colore medio della persiana ricca)
export function formaPersianaSemplice() {
  return forma(function (f) { cassa(f, -0.5, 0.5, 0, 1, 0, 1, 0.84, "das"); });
}

// Porta d'ingresso: due ante a specchiature, sopraluce di vetro scuro e maniglia
export function formaPorta() {
  return forma(function (f) {
    const vetro = [0.1, 0.13, 0.16];
    cassa(f, -0.5, 0.5, 0, 0.8, 0, 0.35, 0.8);
    cassa(f, -0.5, 0.5, 0.8, 0.84, 0, 0.8);
    quad(f, [-0.5, 0.84, 0.1], [0.5, 0.84, 0.1], [0.5, 1, 0.1], [-0.5, 1, 0.1], vetro);
    cassa(f, -0.012, 0.012, 0, 1, 0, 0.75);
    for (const x of [-0.25, 0.25]) for (const [a, b] of [[0.06, 0.3], [0.35, 0.74]]) cassa(f, x - 0.17, x + 0.17, a, b, 0.35, 0.7);
    cassa(f, 0.03, 0.055, 0.36, 0.46, 0.35, 1.5, [2.2, 2, 1.5]);
  });
}

// Cornice ad arco dei palazzi storici. Misure in metri di una campata da 3 m, centrate sulla finestra dello shader.
// px(x), py(y) = dai punti della tela di facciate.js (256 x 256) ai metri della campata
export function formaArco(px, py) {
  return forma(function (f) {
    const cx = 128, r1 = 30, r2 = 40, spalla = 86, giu = 200, Z = 0.075, N = 8;
    const dentro = [], fuori = [];
    const metti = function (l, x, y) { l.push([px(x) - 1.5, py(y)]); };
    metti(dentro, cx - r1, giu); metti(fuori, cx - r2, giu);
    for (let i = 0; i <= N; i++) {
      const a = Math.PI - Math.PI * i / N;
      metti(dentro, cx + Math.cos(a) * r1, spalla - Math.sin(a) * r1);
      metti(fuori, cx + Math.cos(a) * r2, spalla - Math.sin(a) * r2);
    }
    metti(dentro, cx + r1, giu); metti(fuori, cx + r2, giu);
    for (let i = 0; i + 1 < dentro.length; i++) {
      const a = dentro[i], b = dentro[i + 1], c = fuori[i + 1], d = fuori[i];
      const P = function (p, z) { return [p[0], p[1], z]; };
      quad(f, P(a, Z), P(b, Z), P(c, Z), P(d, Z));
      quad(f, P(d, Z), P(c, Z), P(c, 0), P(d, 0), 0.94);
      quad(f, P(b, Z), P(a, Z), P(a, 0), P(b, 0), 0.9);
    }
    // concio di chiave
    const k = py(spalla - r2);
    cassa(f, -0.075, 0.075, k - 0.17, k + 0.06, 0, Z + 0.035);
  });
}

// Un metro di ringhiera in ferro: corrente sotto, mancorrente, nove bacchette (la profondita' e' centrata su z = 0)
export function formaRinghiera(bacchette) {
  return forma(function (f) {
    cassa(f, -0.5, 0.5, 0.955, 1, -0.026, 0.026, 1, "");
    cassa(f, -0.5, 0.5, 0.07, 0.1, -0.012, 0.012, 1, "l");
    cassa(f, -0.5, 0.5, 0.84, 0.865, -0.012, 0.012, 1, "l");
    for (let i = 0; i < bacchette; i++) {
      const x = -0.5 + (i + 0.5) / bacchette;
      // bacchetta a tre facce
      const A = [x - 0.009, 0.007], B = [x + 0.009, 0.007], C = [x, -0.011];
      for (const [p, q] of [[A, B], [B, C], [C, A]]) quad(f, [p[0], 0, p[1]], [q[0], 0, q[1]], [q[0], 0.96, q[1]], [p[0], 0.96, p[1]]);
    }
  });
}

export function formaCilindro(lati) { return forma(function (f) { tubo(f, 0, 0, 0, 1, 1, 1, lati, 1, true); }); }

// Un metro di canale di gronda (mezzo tubo aperto in alto, raggio 1): dentro e fuori
export function formaGronda() {
  return forma(function (f) {
    const N = 6;
    for (let i = 0; i < N; i++) {
      const a = Math.PI * i / N, b = Math.PI * (i + 1) / N;
      const A = [-Math.cos(a), -Math.sin(a)], B = [-Math.cos(b), -Math.sin(b)];      // da z = -1 a z = 1, passando sotto
      quad(f, [-0.5, A[1], A[0]], [0.5, A[1], A[0]], [0.5, B[1], B[0]], [-0.5, B[1], B[0]]);
      quad(f, [-0.5, B[1] * 0.9, B[0] * 0.9], [0.5, B[1] * 0.9, B[0] * 0.9], [0.5, A[1] * 0.9, A[0] * 0.9], [-0.5, A[1] * 0.9, A[0] * 0.9], 0.6);
    }
    for (const s of [-1, 1]) {          // testate
      const k = f.pos.length / 3;
      for (let i = 0; i <= N; i++) { const a = Math.PI * i / N; f.pos.push(s * 0.5, -Math.sin(a), -Math.cos(a)); f.nor.push(s, 0, 0); f.col.push(1, 1, 1); }
      for (let i = 1; i < N; i++) if (s > 0) f.ind.push(k, k + i + 1, k + i); else f.ind.push(k, k + i, k + i + 1);
    }
    quad(f, [-0.5, 0.12, 1.08], [0.5, 0.12, 1.08], [0.5, 0.12, 0.82], [-0.5, 0.12, 0.82]);      // bordo arrotolato
    cassa(f, -0.5, 0.5, -0.1, 0.12, 0.98, 1.1);
  });
}

// Testa del comignolo (misure per un camino largo 1): collare, pilastrini, lastra, due canne di cotto
export function formaComignolo() {
  return forma(function (f) {
    cassa(f, -0.62, 0.62, -0.12, 0, -0.62, 0.62, 0.9, "");
    for (const x of [-0.42, 0.42]) for (const z of [-0.42, 0.42]) cassa(f, x - 0.1, x + 0.1, 0, 0.36, z - 0.1, z + 0.1, 0.95, "as");
    cassa(f, -0.4, 0.4, 0, 0.3, -0.4, 0.4, 0.12, "s");
    cassa(f, -0.72, 0.72, 0.36, 0.47, -0.72, 0.72, 0.8, "");
    for (const x of [-0.26, 0.26]) { tubo(f, x, 0, 0.47, 0.95, 0.19, 0.16, 8, [0.95, 0.5, 0.34]); tubo(f, x, 0, 0.93, 1.03, 0.21, 0.21, 8, [0.95, 0.5, 0.34], true); }
  });
}

// Abbaino (larghezza 1, altezza del fronte 1, profondita' 1 verso il colmo = -z): corpo con la finestra
export function formaAbbaino() {
  return forma(function (f) {
    const vetro = [0.09, 0.12, 0.16], telaio = [1.05, 1.05, 1.02];
    quad(f, [-0.5, -0.4, 0], [0.5, -0.4, 0], [0.5, 1, 0], [-0.5, 1, 0]);
    const k = f.pos.length / 3;      // timpano
    f.pos.push(-0.5, 1, 0, 0.5, 1, 0, 0, 1.38, 0); f.nor.push(0, 0, 1, 0, 0, 1, 0, 0, 1); f.col.push(1, 1, 1, 1, 1, 1, 1, 1, 1); f.ind.push(k, k + 1, k + 2);
    quad(f, [0.5, -0.4, 0], [0.5, -0.4, -1], [0.5, 1, -1], [0.5, 1, 0], 0.95);
    quad(f, [-0.5, -0.4, -1], [-0.5, -0.4, 0], [-0.5, 1, 0], [-0.5, 1, -1], 0.95);
    quad(f, [-0.33, 0.2, 0.012], [0.33, 0.2, 0.012], [0.33, 0.92, 0.012], [-0.33, 0.92, 0.012], vetro);
    cassa(f, -0.39, -0.31, 0.16, 0.96, 0, 0.05, telaio); cassa(f, 0.31, 0.39, 0.16, 0.96, 0, 0.05, telaio);
    cassa(f, -0.31, 0.31, 0.9, 0.96, 0, 0.05, telaio, "dl"); cassa(f, -0.025, 0.025, 0.2, 0.92, 0, 0.035, telaio, "das");
    cassa(f, -0.44, 0.44, 0.1, 0.17, 0, 0.12, telaio);
  });
}
// ... e il suo tettuccio a due falde
export function formaTettoAbbaino() {
  return forma(function (f) {
    const L = 0.64, Z = 0.16, D = -1, giu = 0.893, su = 1.4, s = 0.06;
    for (const v of [-1, 1]) {
      const a = [v * L, giu, Z], b = [v * L, giu, D], c = [0, su, D], d = [0, su, Z];
      const A = function (p, k) { return [p[0], p[1] + k, p[2]]; };
      if (v > 0) { quad(f, A(a, s), A(b, s), A(c, s), A(d, s)); quad(f, d, c, b, a, 0.45); quad(f, a, b, A(b, s), A(a, s), 0.8); quad(f, a, A(a, s), A(d, s), d, 0.8); }
      else { quad(f, A(b, s), A(a, s), A(d, s), A(c, s)); quad(f, c, d, a, b, 0.45); quad(f, b, a, A(a, s), A(b, s), 0.8); quad(f, A(a, s), a, d, A(d, s), 0.8); }
    }
  });
}

// Tenda da sole: telo inclinato (da y = 1 al muro a y = 0,22 in fuori) con la mantovana; sotto e' in ombra
export function formaTenda() {
  return forma(function (f) {
    const N = 4;
    for (let i = 0; i < N; i++) {      // telo un po' cadente
      const z0 = i / N, z1 = (i + 1) / N, y = function (z) { return 1 - 0.78 * z - 0.05 * Math.sin(z * Math.PI); };
      quad(f, [-0.5, y(z1), z1], [0.5, y(z1), z1], [0.5, y(z0), z0], [-0.5, y(z0), z0]);
      quad(f, [-0.5, y(z0) - 0.01, z0], [0.5, y(z0) - 0.01, z0], [0.5, y(z1) - 0.01, z1], [-0.5, y(z1) - 0.01, z1], 0.5);
    }
    quad(f, [-0.5, -0.1, 1.005], [0.5, -0.1, 1.005], [0.5, 0.22, 1.005], [-0.5, 0.22, 1.005], 0.93);
    quad(f, [0.5, -0.1, 1], [-0.5, -0.1, 1], [-0.5, 0.22, 1], [0.5, 0.22, 1], 0.5);
    cassa(f, -0.5, 0.5, 0.96, 1.12, 0, 0.14, 0.75);      // cassonetto
  });
}

// Gerani: ciuffi di foglie e fiori in una fioriera larga 1
export function formaFiori() {
  return forma(function (f) {
    let s = 91;
    const caso = function () { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; };
    const colori = [[0.09, 0.2, 0.05], [0.13, 0.27, 0.07], [0.62, 0.035, 0.05], [0.72, 0.09, 0.16]];
    for (let i = 0; i < 24; i++) {
      const x = caso() - 0.5, z = 0.15 + caso() * 0.9, fiore = i > 11, y = (fiore ? 0.35 : 0) + caso() * 0.55, r = fiore ? 0.05 : 0.075, a = caso() * 6.3, c = Math.cos(a) * r, d = Math.sin(a) * r * 4;
      const q = colori[(fiore ? 2 : 0) + (caso() < 0.5 ? 0 : 1)], h = r * 5;
      quad(f, [x - c, y, z - d], [x + c, y, z + d], [x + c * 0.7, y + h, z + d * 0.7 + 0.12], [x - c * 0.7, y + h, z - d * 0.7 + 0.12], q);
    }
  });
}
