// PBR - generatori delle texture: solo matematica, senza three.js e senza pagina, cosi' girano sia nell'operaio
// (pbr_operaio.js, un filo a parte: il gioco non aspetta) sia nel filo principale o in Node.
//
// Ogni "strato" della biblioteca e' un quadrato che si ripete senza giunture, descritto da:
//   nrh  RGBA lineare: R, G = normale tangente (OpenGL/three.js: +X a destra, +Y in su = verso le v crescenti),
//        B = ruvidita', A = altezza (0 = fondo delle fughe, 1 = cima). L'occlusione (AO) si ricava dall'altezza.
//   col  albedo RGBA (sRGB)
//   media albedo media (lineare) e ruvidita' media: servono allo shader per usare il colore come variazione
// Le righe vanno dal basso verso l'alto (riga 0 = v 0).

export const LATO_STRATO = 512;

// Ordine degli strati nella texture ad array (l'indice e' usato dallo shader). metri = quanto copre una ripetizione,
// alto = altezza vera del rilievo in metri (da qui viene la pendenza delle normali degli strati calcolati).
// tinta = albedo media (sRGB): si vede finche' la biblioteca non e' pronta.
// foto: true = c'e' una texture fotografica CC0 in anteprima/grafica/texture/<nome>/ (tools/grafica/scarica_texture.py, fonti
// in LICENZE.md); la ricetta calcolata qui sotto (o quella di "riserva") resta per quando il file manca.
// (la foto della roccia copre 2.7 m: qui si allarga a 5, sulle pareti si vede da lontano)
export const STRATI = [
  { nome: "asfalto", tinta: [104, 104, 106], foto: true, metri: 4.04, alto: 0.0055 },
  { nome: "asfaltoRovinato", tinta: [98, 98, 100], foto: true, metri: 3, alto: 0.013 },
  { nome: "cemento", tinta: [158, 156, 150], foto: true, metri: 2.71, alto: 0.006 },
  { nome: "intonaco", tinta: [226, 224, 219], foto: true, metri: 2, alto: 0.006 },
  { nome: "erba", tinta: [96, 108, 62], foto: true, metri: 2, alto: 0.05 },
  { nome: "terra", tinta: [92, 80, 56], foto: true, metri: 2.3, alto: 0.035 },
  { nome: "roccia", tinta: [134, 130, 122], foto: true, metri: 5, alto: 0.42 },
  { nome: "ghiaia", tinta: [134, 131, 126], foto: true, metri: 2.16, alto: 0.03 },
  { nome: "granito", tinta: [166, 164, 158], metri: 2, alto: 0.004 },
  { nome: "legno", tinta: [118, 96, 74], foto: true, metri: 2, alto: 0.006 },
  { nome: "corteccia", tinta: [100, 86, 72], foto: true, metri: 2.15, alto: 0.04 },
  { nome: "metallo", tinta: [206, 206, 205], metri: 2, alto: 0.0014 },
  { nome: "fogliame", tinta: [68, 95, 36], metri: 2, alto: 0.09 },
  { nome: "cortecciaPino", tinta: [104, 82, 66], foto: true, metri: 2, alto: 0.04, riserva: "corteccia" },
  { nome: "pietrisco", tinta: [122, 118, 112], foto: true, metri: 1.8, alto: 0.03, riserva: "ghiaia" },
  { nome: "sasso", tinta: [138, 132, 120], foto: true, metri: 2.5, alto: 0.05, riserva: "roccia" },
  { nome: "coppi", tinta: [158, 96, 72], foto: true, metri: 2.5, alto: 0.06, riserva: "granito" },
  { nome: "piode", tinta: [104, 101, 97], foto: true, metri: 3, alto: 0.03, riserva: "granito" },
  { nome: "cubetti", tinta: [118, 108, 104], foto: true, metri: 2.5, alto: 0.015, riserva: "granito" },
  { nome: "selciato", tinta: [134, 131, 125], foto: true, metri: 2.4, alto: 0.04, riserva: "ghiaia" }
];
export const INDICE_STRATO = {};
STRATI.forEach(function (s, i) { INDICE_STRATO[s.nome] = i; });

// --- Numeri casuali fissi e rumori che si ripetono -------------------------------------------------------------
export function dado(seme) {
  let s = (seme * 2654435761) >>> 0 || 1;
  return function () {
    s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0;
    return s / 4294967296;
  };
}

// Rumore a griglia: px x py celle nel lato (si ripete); somma "peso" x rumore in "uscita"
function rumore(uscita, L, px, py, seme, peso) {
  const r = dado(seme + px * 31 + py * 131);
  for (let i = 0; i < 20; i++) r();
  const g = new Float32Array(px * py);
  for (let i = 0; i < g.length; i++) g[i] = r();
  const xi = new Int32Array(L), xj = new Int32Array(L), xf = new Float32Array(L);
  for (let x = 0; x < L; x++) {
    const v = x * px / L, a = Math.floor(v), f = v - a;
    xi[x] = a; xj[x] = (a + 1) % px; xf[x] = f * f * (3 - 2 * f);
  }
  for (let y = 0; y < L; y++) {
    const v = y * py / L, a = Math.floor(v), t = v - a, f = t * t * (3 - 2 * t);
    const r0 = a * px, r1 = ((a + 1) % py) * px, riga = y * L;
    for (let x = 0; x < L; x++) {
      const i = xi[x], j = xj[x], k = xf[x];
      const su = g[r0 + i] + (g[r0 + j] - g[r0 + i]) * k, giu = g[r1 + i] + (g[r1 + j] - g[r1 + i]) * k;
      uscita[riga + x] += (su + (giu - su) * f) * peso;
    }
  }
  return uscita;
}
// Somma di ottave, risultato attorno a 0-1
function fbm(L, base, ottave, seme, tieni, bx, by) {
  const u = new Float32Array(L * L);
  let peso = 1, somma = 0, p = base;
  for (let o = 0; o < ottave && p <= L; o++) {
    rumore(u, L, Math.max(1, Math.round(p * (bx || 1))), Math.max(1, Math.round(p * (by || 1))), seme + o * 17, peso);
    somma += peso; peso *= tieni || 0.5; p *= 2;
  }
  for (let i = 0; i < u.length; i++) u[i] /= somma;
  return u;
}
// Celle (Worley): distanza dal centro piu' vicino, dal secondo, e numero casuale della cella
function celle(L, n, seme, disordine) {
  const r = dado(seme);
  for (let i = 0; i < 9; i++) r();
  const cx = new Float32Array(n * n), cy = new Float32Array(n * n), id = new Float32Array(n * n);
  for (let i = 0; i < n * n; i++) { cx[i] = 0.5 + (r() - 0.5) * disordine; cy[i] = 0.5 + (r() - 0.5) * disordine; id[i] = r(); }
  const f1 = new Float32Array(L * L), f2 = new Float32Array(L * L), chi = new Float32Array(L * L);
  for (let y = 0; y < L; y++) {
    const v = y * n / L, gy = Math.floor(v), fy = v - gy;
    for (let x = 0; x < L; x++) {
      const u = x * n / L, gx = Math.floor(u), fx = u - gx;
      let a = 9, b = 9, q = 0;
      for (let dy = -1; dy <= 1; dy++) {
        const ry = ((gy + dy + n) % n) * n;
        for (let dx = -1; dx <= 1; dx++) {
          const k = ry + (gx + dx + n) % n;
          const ex = dx + cx[k] - fx, ey = dy + cy[k] - fy, d = ex * ex + ey * ey;
          if (d < a) { b = a; a = d; q = k; } else if (d < b) b = d;
        }
      }
      const i = y * L + x;
      f1[i] = Math.sqrt(a); f2[i] = Math.sqrt(b); chi[i] = id[q];
    }
  }
  return { f1: f1, f2: f2, id: chi };
}
// Sposta i punti di una mappa seguendo due rumori (contorni irregolari, non poligoni)
function deforma(m, L, a, b, forza) {
  const u = new Float32Array(m.length);
  for (let y = 0; y < L; y++) for (let x = 0; x < L; x++) {
    const i = y * L + x;
    const X = ((Math.round(x + (a[i] - 0.5) * forza) % L) + L) % L, Y = ((Math.round(y + (b[i] - 0.5) * forza) % L) + L) % L;
    u[i] = m[Y * L + X];
  }
  return u;
}
const lim = function (v, a, b) { return v < a ? a : v > b ? b : v; };
const liscio = function (a, b, v) { const t = lim((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const mesci = function (a, b, t) { return a + (b - a) * t; };

// Segni sottili (fili d'erba, crepe, aghi): linee spezzate che si ripetono; "scrivi(indice, forza, t)"
function tratto(L, x, y, dx, dy, passi, largo, scrivi) {
  for (let s = 0; s < passi; s++) {
    const t = s / passi, w = largo * (1 - t * 0.7);
    const px = x + dx * s, py = y + dy * s, r = Math.ceil(w);
    for (let j = -r; j <= r; j++) for (let i = -r; i <= r; i++) {
      const d = Math.hypot(Math.floor(px) + i - px, Math.floor(py) + j - py);
      if (d > w + 0.5) continue;
      const k = ((Math.floor(py) + j) % L + L) % L * L + ((Math.floor(px) + i) % L + L) % L;
      scrivi(k, lim(w + 0.5 - d, 0, 1), t);
    }
  }
}

// --- Gli strati ------------------------------------------------------------------------------------------------
// Ogni ricetta riempie h (altezza 0-1), r (ruvidita' 0-1) e c (colore sRGB 0-255, tre numeri per punto)
const RICETTE = {
  asfalto: function (L, h, r, c) {
    // conglomerato: sassolini di pochi millimetri annegati nel bitume, con qualche buco
    const a = celle(L, 150, 11, 0.95), b = celle(L, 78, 12, 0.95), m = fbm(L, 4, 4, 13, 0.55);
    for (let i = 0; i < h.length; i++) {
      const s1 = 1 - liscio(0.18, 0.62, a.f1[i]), s2 = (1 - liscio(0.2, 0.55, b.f1[i])) * (b.id[i] > 0.55 ? 1 : 0);
      const buco = b.id[i] < 0.07 ? 1 - liscio(0.1, 0.42, b.f1[i]) : 0;
      h[i] = lim(0.34 + s1 * 0.34 * (0.5 + a.id[i] * 0.5) + s2 * 0.34 + (m[i] - 0.5) * 0.2 - buco * 0.6, 0, 1);
      const sasso = Math.max(s1 * 0.8, s2);
      const v = 86 + (m[i] - 0.5) * 34 + sasso * (a.id[i] - 0.28) * 54 + (b.id[i] - 0.5) * s2 * 34 - buco * 34;
      const caldo = (a.id[i] > 0.86 ? 7 : 0) * sasso;
      c[i * 3] = v + caldo; c[i * 3 + 1] = v + caldo * 0.4; c[i * 3 + 2] = v + 2 - caldo;
      r[i] = 0.93 - sasso * 0.13 + buco * 0.05 + (m[i] - 0.5) * 0.14;
    }
  },
  asfaltoRovinato: function (L, h, r, c) {
    RICETTE.asfalto(L, h, r, c);
    // pelle di coccodrillo: crepe tra placche, bordi sbrecciati
    const g = celle(L, 9, 21, 1), f = celle(L, 25, 22, 1), w = fbm(L, 12, 4, 23, 0.6), zona = fbm(L, 3, 3, 24, 0.5);
    const wa = fbm(L, 7, 5, 25, 0.6), wb = fbm(L, 7, 5, 26, 0.6);
    for (const q of [g, f]) for (const k of ["f1", "f2", "id"]) q[k] = deforma(q[k], L, wa, wb, 46);
    for (let i = 0; i < h.length; i++) {
      const dove = liscio(0.4, 0.62, zona[i]);
      const c1 = 1 - liscio(0.0, 0.05, g.f2[i] - g.f1[i] + (w[i] - 0.5) * 0.09);
      const c2 = (1 - liscio(0.0, 0.085, f.f2[i] - f.f1[i] + (w[i] - 0.5) * 0.14)) * dove;
      const crepa = Math.max(c1 * liscio(0.3, 0.5, zona[i]), c2);
      h[i] = lim(h[i] * 0.42 + 0.5 - crepa * 0.62 + (f.id[i] - 0.5) * 0.1 * dove, 0, 1);
      for (let k = 0; k < 3; k++) c[i * 3 + k] = mesci(c[i * 3 + k] + 10 + (f.id[i] - 0.5) * 16 * dove, 40, crepa * 0.85);
      r[i] = lim(r[i] + 0.04 + crepa * 0.04, 0, 1);
    }
  },
  cemento: function (L, h, r, c) {
    const m = fbm(L, 3, 5, 31, 0.55), f = fbm(L, 48, 4, 32, 0.7), p = celle(L, 52, 33, 1), col = fbm(L, 9, 4, 34, 0.55, 1.6, 0.2);
    for (let i = 0; i < h.length; i++) {
      const poro = p.id[i] < 0.07 ? 1 - liscio(0.03, 0.14 + p.id[i] * 3, p.f1[i]) : 0;
      h[i] = lim(0.62 + (m[i] - 0.5) * 0.36 + (f[i] - 0.5) * 0.34 - poro * 0.45, 0, 1);
      const v = 158 + (m[i] - 0.5) * 46 + (f[i] - 0.5) * 26 - poro * 26 - liscio(0.52, 0.78, col[i]) * 24;
      c[i * 3] = v + 3; c[i * 3 + 1] = v + 1; c[i * 3 + 2] = v - 6;
      r[i] = 0.86 + (f[i] - 0.5) * 0.16 + poro * 0.08 - (m[i] - 0.5) * 0.12;
    }
  },
  intonaco: function (L, h, r, c) {
    // intonaco civile: grana di sabbia e segni larghi del frattazzo
    const g = fbm(L, 96, 3, 41, 0.75), m = fbm(L, 5, 4, 42, 0.5), a = fbm(L, 14, 3, 43, 0.5, 1.8, 0.6);
    for (let i = 0; i < h.length; i++) {
      h[i] = lim(0.5 + (g[i] - 0.5) * 0.85 + (a[i] - 0.5) * 0.34 + (m[i] - 0.5) * 0.2, 0, 1);
      const v = 226 + (g[i] - 0.5) * 26 + (m[i] - 0.5) * 22;
      c[i * 3] = v; c[i * 3 + 1] = v - 1; c[i * 3 + 2] = v - 5;
      r[i] = 0.9 + (g[i] - 0.5) * 0.1;
    }
  },
  erba: function (L, h, r, c) {
    const m = fbm(L, 4, 4, 51, 0.55), d = dado(52);
    for (let i = 0; i < h.length; i++) {
      const v = m[i];
      h[i] = 0.05 + v * 0.12;
      c[i * 3] = 58 + v * 26; c[i * 3 + 1] = 62 + v * 24; c[i * 3 + 2] = 32 + v * 14;
      r[i] = 0.96;
    }
    // fili d'erba: dal basso (scuri) alla punta (chiari); i ciuffi seguono la direzione della macchia in cui nascono
    const n = Math.round(L * L / 21);
    for (let k = 0; k < n; k++) {
      const x = d() * L, y = d() * L, macchia = m[Math.floor(y) * L + Math.floor(x)];
      const ang = macchia * 9 + d() * 2.6, lungo = (9 + d() * 15) * (0.6 + macchia * 0.8) * L / 512;
      const secco = d() < 0.13 ? 1 : 0, tono = d(), alto = 0.3 + d() * 0.35 + macchia * 0.3;
      tratto(L, x, y, Math.cos(ang), Math.sin(ang), lungo, 1.05, function (i, forza, t) {
        const q = 0.18 + alto * Math.sin(Math.min(1, t * 1.25) * 1.5708);
        if (q < h[i]) return;
        h[i] = mesci(h[i], q, forza);
        const luce = 0.62 + t * 0.5;
        const rr = (secco ? 152 : 72 + tono * 44) * luce, gg = (secco ? 140 : 104 + tono * 42) * luce, bb = (secco ? 82 : 36 + tono * 20) * luce;
        c[i * 3] = mesci(c[i * 3], rr, forza); c[i * 3 + 1] = mesci(c[i * 3 + 1], gg, forza); c[i * 3 + 2] = mesci(c[i * 3 + 2], bb, forza);
        r[i] = 0.8 - t * 0.1;
      });
    }
  },
  terra: function (L, h, r, c) {
    // sottobosco: terriccio, foglie secche, rametti e sassolini
    const m = fbm(L, 5, 6, 61, 0.6), s = celle(L, 26, 62, 1), d = dado(63);
    for (let i = 0; i < h.length; i++) {
      const sasso = s.id[i] > 0.8 ? 1 - liscio(0.12, 0.34, s.f1[i]) : 0;
      h[i] = lim(0.12 + m[i] * 0.45 + sasso * 0.3, 0, 1);
      const v = 0.62 + m[i] * 0.62;
      c[i * 3] = mesci(96 * v, 142, sasso * 0.8); c[i * 3 + 1] = mesci(78 * v, 136, sasso * 0.8); c[i * 3 + 2] = mesci(56 * v, 126, sasso * 0.8);
      r[i] = 0.97 - sasso * 0.15;
    }
    for (let k = 0; k < L * L / 330; k++) {
      const x = d() * L, y = d() * L, a = d() * 6.283, lungo = (6 + d() * 9) * L / 512, largo = (2 + d() * 2.6) * L / 512, tono = d(), alto = 0.45 + d() * 0.4;
      const ca = Math.cos(a), sa = Math.sin(a), R = Math.ceil(lungo);
      for (let j = -R; j <= R; j++) for (let i2 = -R; i2 <= R; i2++) {
        const u = (i2 * ca + j * sa) / lungo, v = (-i2 * sa + j * ca) / largo, dd = u * u + Math.abs(v) * (1 + Math.abs(u) * 0.8);
        if (dd > 1) continue;
        const i = ((Math.floor(y) + j) % L + L) % L * L + ((Math.floor(x) + i2) % L + L) % L;
        const q = alto + (1 - dd) * 0.12 - Math.abs(v) * 0.08;
        if (q < h[i]) continue;
        h[i] = q;
        const nerv = Math.abs(v) < 0.14 ? 0.82 : 1;
        c[i * 3] = (108 + tono * 58) * nerv; c[i * 3 + 1] = (74 + tono * 46) * nerv; c[i * 3 + 2] = (42 + tono * 26) * nerv;
        r[i] = 0.82;
      }
    }
  },
  roccia: function (L, h, r, c) {
    // gneiss: bancate inclinate a gradini, fratture irregolari, grana cristallina, ruggine e licheni
    const w = fbm(L, 3, 5, 71, 0.5), g = fbm(L, 20, 5, 72, 0.62), lich = fbm(L, 7, 5, 75, 0.6), wa = fbm(L, 4, 6, 76, 0.6), wb = fbm(L, 4, 6, 77, 0.6);
    const f = celle(L, 4, 73, 1), f2 = celle(L, 11, 74, 1);
    for (const k of ["f1", "f2", "id"]) { f[k] = deforma(f[k], L, wa, wb, 190); f2[k] = deforma(f2[k], L, wb, wa, 110); }
    for (let y = 0; y < L; y++) for (let x = 0; x < L; x++) {
      const i = y * L + x;
      const banda = (y / L) * 9 + (x / L) * 2 + (w[i] - 0.5) * 3.4 + f.id[i] * 1.7, passo = banda - Math.floor(banda);
      const dente = liscio(0, 0.7, passo) * (1 - liscio(0.88, 1, passo));
      const fr = (1 - liscio(0.0, 0.055, f.f2[i] - f.f1[i])) * liscio(0.42, 0.6, wa[i]), fr2 = (1 - liscio(0.0, 0.06, f2.f2[i] - f2.f1[i])) * liscio(0.45, 0.6, wb[i]);
      h[i] = lim(0.12 + w[i] * 0.26 + dente * 0.24 + f.id[i] * 0.2 + f2.id[i] * 0.1 + (g[i] - 0.5) * 0.26 - fr * 0.14 - fr2 * 0.07, 0, 1);
      const vena = Math.sin(banda * 21 + g[i] * 6) * 6;
      const v = 128 + (g[i] - 0.5) * 78 + (f.id[i] - 0.5) * 26 + (f2.id[i] - 0.5) * 22 + vena - fr * 34 - fr2 * 18 - (1 - liscio(0, 0.16, passo)) * 22;
      const ruggine = liscio(0.56, 0.75, w[i]) * 11, l = liscio(0.58, 0.72, lich[i]) * 0.4;
      c[i * 3] = mesci(v + 4 + ruggine, 138, l); c[i * 3 + 1] = mesci(v + 1 + ruggine * 0.25, 142, l); c[i * 3 + 2] = mesci(v - 5 - ruggine * 0.7, 114, l);
      r[i] = 0.84 + (g[i] - 0.5) * 0.16 + fr * 0.08;
    }
  },
  ghiaia: function (L, h, r, c) {
    const a = celle(L, 30, 81, 0.9), b = celle(L, 62, 82, 0.95), m = fbm(L, 24, 4, 83, 0.6);
    for (let i = 0; i < h.length; i++) {
      const grande = a.id[i] > 0.38 ? Math.sqrt(Math.max(0, 1 - Math.pow(a.f1[i] / 0.56, 2))) : 0, piccolo = Math.sqrt(Math.max(0, 1 - Math.pow(b.f1[i] / 0.58, 2)));
      const su = grande > 0.12, q = su ? a.id[i] : b.id[i];
      h[i] = lim((su ? 0.36 + grande * 0.52 * (0.6 + a.id[i] * 0.5) : 0.08 + piccolo * 0.32) + (m[i] - 0.5) * 0.12, 0, 1);
      const bordo = su ? liscio(0.05, 0.5, grande) : liscio(0.0, 0.6, piccolo) * 0.82;
      const v = (96 + ((q * 7.13) % 1) * 92 + (m[i] - 0.5) * 26) * (0.45 + 0.55 * bordo), caldo = ((q * 13.7) % 1) * 16 - 3;
      c[i * 3] = v + caldo; c[i * 3 + 1] = v + caldo * 0.45; c[i * 3 + 2] = v - caldo * 0.8;
      r[i] = 0.84 + (1 - bordo) * 0.12;
    }
  },
  granito: function (L, h, r, c) {
    // superficie bocciardata: cristalli bianchi, grigi e neri
    const a = celle(L, 128, 91, 1), g = fbm(L, 64, 3, 92, 0.7), m = fbm(L, 4, 4, 93, 0.5);
    for (let i = 0; i < h.length; i++) {
      const q = a.id[i], v = (q < 0.14 ? 92 : q < 0.6 ? 158 : 186) + (g[i] - 0.5) * 30 + (m[i] - 0.5) * 34;
      h[i] = lim(0.5 + (g[i] - 0.5) * 0.7 + (q - 0.5) * 0.26, 0, 1);
      c[i * 3] = v + 2; c[i * 3 + 1] = v; c[i * 3 + 2] = v - 4;
      r[i] = 0.78 + (g[i] - 0.5) * 0.16 - (q < 0.14 ? 0.12 : 0);
    }
  },
  legno: function (L, h, r, c) {
    // tavole da 25 cm lungo v, vene e nodi
    const v1 = fbm(L, 6, 4, 101, 0.6, 5, 0.34), v2 = fbm(L, 40, 3, 102, 0.6, 3, 0.1), d = dado(103), toni = [];
    for (let k = 0; k < 8; k++) toni.push(d());
    for (let y = 0; y < L; y++) for (let x = 0; x < L; x++) {
      const i = y * L + x, p = x / L * 8, t = Math.floor(p), f = p - t, fuga = 1 - liscio(0.0, 0.03, Math.min(f, 1 - f));
      const vena = v1[i] * 0.6 + v2[i] * 0.4;
      h[i] = lim(0.55 + (vena - 0.5) * 0.7 - fuga * 0.55, 0, 1);
      const q = (0.72 + toni[t] * 0.42) * (0.62 + vena * 0.72) * (1 - fuga * 0.7);
      c[i * 3] = 142 * q; c[i * 3 + 1] = 112 * q; c[i * 3 + 2] = 82 * q;
      r[i] = 0.78 + (0.5 - vena) * 0.2 + fuga * 0.1;
    }
  },
  corteccia: function (L, h, r, c) {
    const a = fbm(L, 9, 4, 111, 0.55, 2.2, 0.45), b = fbm(L, 30, 4, 112, 0.6, 1.5, 0.6), k = celle(L, 12, 113, 1);
    for (let i = 0; i < h.length; i++) {
      const solco = 1 - Math.abs(a[i] - 0.5) * 5, s = liscio(0.1, 0.95, lim(solco, 0, 1));
      h[i] = lim(0.82 - s * 0.62 + (b[i] - 0.5) * 0.42 + (k.id[i] - 0.5) * 0.1, 0, 1);
      const v = 0.42 + h[i] * 0.75, l = liscio(0.6, 0.72, b[i]) * 0.35;
      c[i * 3] = mesci(104 * v, 118, l); c[i * 3 + 1] = mesci(88 * v, 122, l); c[i * 3 + 2] = mesci(72 * v, 96, l);
      r[i] = 0.93 - (h[i] - 0.5) * 0.08;
    }
  },
  metallo: function (L, h, r, c) {
    // lamiera verniciata: leggera buccia d'arancia, graffi, ditate, punti di ruggine
    const o = fbm(L, 60, 2, 121, 0.5), m = fbm(L, 5, 5, 122, 0.6), u = fbm(L, 30, 4, 123, 0.65), d = dado(124), g = new Float32Array(L * L);
    for (let k = 0; k < 190; k++) {
      const a = d() * 6.283;
      tratto(L, d() * L, d() * L, Math.cos(a), Math.sin(a), 14 + d() * 60, 0.45, function (i, f) { g[i] = Math.max(g[i], f * 0.8); });
    }
    for (let i = 0; i < h.length; i++) {
      const rug = liscio(0.72, 0.8, u[i] * 0.72 + m[i] * 0.34);
      h[i] = lim(0.6 + (o[i] - 0.5) * 0.5 - g[i] * 0.3 - rug * 0.3, 0, 1);
      const v = 206 + (m[i] - 0.5) * 34 + g[i] * 18;
      c[i * 3] = mesci(v, 128, rug); c[i * 3 + 1] = mesci(v, 82, rug); c[i * 3 + 2] = mesci(v, 54, rug);
      r[i] = lim(0.42 + (m[i] - 0.5) * 0.34 + g[i] * 0.14 + rug * 0.42, 0, 1);
    }
  }
};

RICETTE.fogliame = function (L, h, r, c) {
  // chioma vista da fuori: foglie sovrapposte a piu' strati, buchi scuri tra i rametti
  const m = fbm(L, 7, 4, 131, 0.55), d = dado(132);
  for (let i = 0; i < h.length; i++) { h[i] = 0; r[i] = 0.95; c[i * 3] = 26; c[i * 3 + 1] = 36; c[i * 3 + 2] = 18; }
  for (let k = 0; k < L * L / 26; k++) {
    const x = d() * L, y = d() * L, a = d() * 6.283, lungo = (7 + d() * 6) * L / 512, largo = lungo * (0.42 + d() * 0.14), tono = d();
    const ciuffo = m[Math.floor(y) * L + Math.floor(x)], alto = lim((ciuffo - 0.2) * 1.05 + (d() - 0.5) * 0.34, 0.06, 0.94);
    const ca = Math.cos(a), sa = Math.sin(a), R = Math.ceil(lungo), piega = (d() - 0.5) * 0.12;
    for (let j = -R; j <= R; j++) for (let i2 = -R; i2 <= R; i2++) {
      const u = (i2 * ca + j * sa) / lungo, v = (-i2 * sa + j * ca) / largo;
      if (Math.abs(u) > 1 || Math.abs(v) > (1 - u * u) * (1 - u * 0.25)) continue;      // foglia a punta
      const i = ((Math.floor(y) + j) % L + L) % L * L + ((Math.floor(x) + i2) % L + L) % L;
      const q = alto + u * piega + (1 - Math.abs(v)) * 0.045;
      if (q < h[i]) continue;
      h[i] = lim(q, 0, 1);
      const luce = (0.42 + alto * 0.85) * (Math.abs(v) < 0.1 ? 1.16 : 1 - Math.abs(v) * 0.08);
      c[i * 3] = (62 + tono * 48) * luce; c[i * 3 + 1] = (100 + tono * 40) * luce; c[i * 3 + 2] = (34 + tono * 18) * luce;
      r[i] = 0.62 + (1 - alto) * 0.25;
    }
  }
};

// Dall'altezza alle normali: pendenza vera (alto = metri, passo = metri per punto), +Y verso le righe crescenti
export function impacchetta(h, r, largo, altoPx, metriX, metriY, alto) {
  const out = new Uint8Array(largo * altoPx * 4);
  const kx = alto * largo / metriX / 2, ky = alto * altoPx / metriY / 2;
  for (let y = 0; y < altoPx; y++) {
    const su = ((y + 1) % altoPx) * largo, giu = ((y + altoPx - 1) % altoPx) * largo, q = y * largo;
    for (let x = 0; x < largo; x++) {
      const i = q + x, dx = (h[q + (x + 1) % largo] - h[q + (x + largo - 1) % largo]) * kx, dy = (h[su + x] - h[giu + x]) * ky;
      const n = 1 / Math.sqrt(dx * dx + dy * dy + 1);
      out[i * 4] = Math.round((-dx * n * 0.5 + 0.5) * 255);
      out[i * 4 + 1] = Math.round((-dy * n * 0.5 + 0.5) * 255);
      out[i * 4 + 2] = Math.round(lim(r[i], 0, 1) * 255);
      out[i * 4 + 3] = Math.round(lim(h[i], 0, 1) * 255);
    }
  }
  return out;
}

export function creaStrato(indice, L) {
  const s = STRATI[indice], n = L * L;
  const h = new Float32Array(n), r = new Float32Array(n), c = new Float32Array(n * 3);
  RICETTE[s.riserva || s.nome](L, h, r, c);
  const col = new Uint8Array(n * 4), media = [0, 0, 0, 0];
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 3; k++) {
      const v = lim(Math.round(c[i * 3 + k]), 0, 255);
      col[i * 4 + k] = v;
      media[k] += Math.pow(v / 255, 2.2);
    }
    col[i * 4 + 3] = 255;
    media[3] += r[i];
  }
  return { nrh: impacchetta(h, r, L, L, s.metri, s.metri, s.alto), col: col, media: media.map(function (v) { return v / n; }) };
}

// Strato da una texture fotografica: colore, rilievo (normale + ruvidita') e altezza, tre immagini RGBA L x L con la riga 0 in alto
export function stratoDaFoto(colore, rilievo, altezza, L) {
  const nrh = new Uint8Array(L * L * 4), col = new Uint8Array(L * L * 4), media = [0, 0, 0, 0], lin = new Float32Array(256);
  for (let i = 0; i < 256; i++) lin[i] = Math.pow(i / 255, 2.2);
  for (let y = 0; y < L; y++) for (let x = 0; x < L; x++) {
    const a = ((L - 1 - y) * L + x) * 4, i = (y * L + x) * 4;
    col[i] = colore[a]; col[i + 1] = colore[a + 1]; col[i + 2] = colore[a + 2]; col[i + 3] = 255;
    nrh[i] = rilievo[a]; nrh[i + 1] = rilievo[a + 1]; nrh[i + 2] = rilievo[a + 2]; nrh[i + 3] = altezza[a];
    media[0] += lin[colore[a]]; media[1] += lin[colore[a + 1]]; media[2] += lin[colore[a + 2]]; media[3] += rilievo[a + 2] / 255;
  }
  return { nrh: nrh, col: col, media: media.map(function (v) { return v / (L * L); }) };
}

// Strati quasi grigi: il chiaroscuro dell'albedo si scrive nel canale dell'altezza (0.55 = albedo media), cosi' fino all'Alta
// colore e rilievo si leggono insieme. Lo shader lo riporta a colore moltiplicando per 1 / 0.55.
export const CHIAROSCURO = ["asfalto", "asfaltoRovinato", "cemento", "intonaco", "metallo", "fogliame"];
export function conChiaroscuro(s) {
  const n = s.nrh.length / 4, m = 0.3 * s.media[0] + 0.59 * s.media[1] + 0.11 * s.media[2], lin = new Float32Array(256);
  for (let i = 0; i < 256; i++) lin[i] = Math.pow(i / 255, 2.2);
  for (let i = 0; i < n; i++) {
    const l = (0.3 * lin[s.col[i * 4]] + 0.59 * lin[s.col[i * 4 + 1]] + 0.11 * lin[s.col[i * 4 + 2]]) / m;
    s.nrh[i * 4 + 3] = Math.round(lim(l * 0.55, 0, 1) * 255 * 0.85 + s.nrh[i * 4 + 3] * 0.15);
  }
  return s;
}

// Rumore di servizio per lo shader (macchie grandi, colature, posizione delle toppe): 4 canali indipendenti
export function creaRumore(L) {
  const canali = [fbm(L, 6, 5, 201, 0.55), fbm(L, 6, 5, 202, 0.55), fbm(L, 12, 5, 203, 0.6), fbm(L, 4, 3, 204, 0.45)];
  const out = new Uint8Array(L * L * 4);
  canali.forEach(function (c, k) {
    let a = 1, b = 0;
    for (const v of c) { if (v < a) a = v; if (v > b) b = v; }
    for (let i = 0; i < c.length; i++) out[i * 4 + k] = Math.round((c[i] - a) / (b - a) * 255);
  });
  return out;
}

// --- Rilievo da un disegno ---------------------------------------------------------------------------------------
// Per le superfici disegnate su canvas (ciottoli, porfido, lastre, selciato, assi): nel disegno le pietre sono chiare e
// le fughe scure. Si separano pietra e fuga con una soglia locale, poi la distanza dalla fuga da' la bombatura.
// pixel = RGBA con la riga 0 in ALTO (come il canvas); il risultato ha la riga 0 in basso.
// o: { fuga: [r, g, b] colore del fondo, soglia, tondo: raggio della bombatura in punti, metriX, metriY, alto, liscio, ruvida }
export function rilievoDaDisegno(pixel, W, H, o) {
  const n = W * H, d = new Float32Array(n), lum = new Float32Array(n), h = new Float32Array(n), r = new Float32Array(n);
  const [fr, fg, fb] = o.fuga, tondo = o.tondo || 5;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const a = ((H - 1 - y) * W + x) * 4, i = y * W + x;
    lum[i] = (pixel[a] * 0.3 + pixel[a + 1] * 0.59 + pixel[a + 2] * 0.11) / 255;
    const dist = Math.abs(pixel[a] - fr) + Math.abs(pixel[a + 1] - fg) + Math.abs(pixel[a + 2] - fb);
    d[i] = dist > (o.soglia || 26) ? 1e4 : 0;
  }
  // distanza dalla fuga (due passate, con ripetizione ai bordi: si fanno due giri)
  for (let giro = 0; giro < 2; giro++) {
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const i = y * W + x; if (d[i] === 0) continue;
      const s = ((y + H - 1) % H) * W, xs = (x + W - 1) % W, xd = (x + 1) % W;
      d[i] = Math.min(d[i], d[y * W + xs] + 1, d[s + x] + 1, d[s + xs] + 1.414, d[s + xd] + 1.414);
    }
    for (let y = H - 1; y >= 0; y--) for (let x = W - 1; x >= 0; x--) {
      const i = y * W + x; if (d[i] === 0) continue;
      const s = ((y + 1) % H) * W, xs = (x + W - 1) % W, xd = (x + 1) % W;
      d[i] = Math.min(d[i], d[y * W + xd] + 1, d[s + x] + 1, d[s + xs] + 1.414, d[s + xd] + 1.414);
    }
  }
  for (let i = 0; i < n; i++) {
    const t = Math.min(1, d[i] / tondo), cupola = Math.sqrt(1 - (1 - t) * (1 - t));
    h[i] = 0.06 + cupola * 0.8 + (lum[i] - 0.5) * 0.2 * t;
    r[i] = mesci(o.ruvida || 0.96, o.liscio || 0.72, cupola) + (0.5 - lum[i]) * 0.12;
  }
  // una passata di sfocatura leggera: niente scalini tra i punti
  const g = new Float32Array(n);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const a = ((y + 1) % H) * W, b = ((y + H - 1) % H) * W, q = y * W, xs = (x + W - 1) % W, xd = (x + 1) % W;
    g[q + x] = h[q + x] * 0.4 + (h[q + xs] + h[q + xd] + h[a + x] + h[b + x]) * 0.15;
  }
  return impacchetta(g, r, W, H, o.metriX, o.metriY, o.alto);
}

// Rilievo da un'altezza dipinta (canvas grigio) e una ruvidita' dipinta (canale verde): facciate e tetti
export function rilievoDaAltezza(alt, ruv, W, H, o) {
  const n = W * H, h = new Float32Array(n), r = new Float32Array(n);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const a = ((H - 1 - y) * W + x) * 4, i = y * W + x;
    h[i] = alt[a] / 255;
    r[i] = ruv ? ruv[a + 1] / 255 : o.ruvida;
  }
  // varianti affiancate: la pendenza non deve attraversare il confine tra una variante e l'altra (lo copre il margine del 3%)
  return impacchetta(h, r, W, H, o.metriX, o.metriY, o.alto);
}

// --- Compressione BC1 (DXT1): 4 bit per punto invece di 32 -------------------------------------------------------
export function riduci(p, W, H) {
  const w = Math.max(1, W >> 1), h = Math.max(1, H >> 1), out = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    const a = Math.min(H - 1, y * 2) * W, b = Math.min(H - 1, y * 2 + 1) * W;
    for (let x = 0; x < w; x++) {
      const s = Math.min(W - 1, x * 2), d = Math.min(W - 1, x * 2 + 1), i = (y * w + x) * 4;
      for (let k = 0; k < 4; k++) out[i + k] = (p[(a + s) * 4 + k] + p[(a + d) * 4 + k] + p[(b + s) * 4 + k] + p[(b + d) * 4 + k] + 2) >> 2;
    }
  }
  return out;
}
export function comprimiBC1(p, W, H) {
  const bw = Math.max(1, (W + 3) >> 2), bh = Math.max(1, (H + 3) >> 2);
  const out = new Uint8Array(bw * bh * 8), rr = new Int32Array(16), gg = new Int32Array(16), bb = new Int32Array(16);
  let o = 0;
  for (let by = 0; by < bh; by++) for (let bx = 0; bx < bw; bx++, o += 8) {
    let mr = 0, mg = 0, mb = 0;
    for (let k = 0; k < 16; k++) {
      const x = Math.min(W - 1, bx * 4 + (k & 3)), y = Math.min(H - 1, by * 4 + (k >> 2)), i = (y * W + x) * 4;
      mr += rr[k] = p[i]; mg += gg[k] = p[i + 1]; mb += bb[k] = p[i + 2];
    }
    mr /= 16; mg /= 16; mb /= 16;
    // asse principale del colore del blocco (una iterazione dalla covarianza)
    let xx = 0, yy = 0, zz = 0, xy = 0, xz = 0, yz = 0;
    for (let k = 0; k < 16; k++) { const a = rr[k] - mr, b = gg[k] - mg, c = bb[k] - mb; xx += a * a; yy += b * b; zz += c * c; xy += a * b; xz += a * c; yz += b * c; }
    let ax = xx + xy + xz + 1e-3, ay = xy + yy + yz + 1e-3, az = xz + yz + zz + 1e-3;
    for (let g = 0; g < 2; g++) {
      const a = ax * xx + ay * xy + az * xz, b = ax * xy + ay * yy + az * yz, c = ax * xz + ay * yz + az * zz, m = Math.max(Math.abs(a), Math.abs(b), Math.abs(c)) || 1;
      ax = a / m; ay = b / m; az = c / m;
    }
    const l = Math.hypot(ax, ay, az) || 1; ax /= l; ay /= l; az /= l;
    let t0 = 1e9, t1 = -1e9;
    for (let k = 0; k < 16; k++) { const t = (rr[k] - mr) * ax + (gg[k] - mg) * ay + (bb[k] - mb) * az; if (t < t0) t0 = t; if (t > t1) t1 = t; }
    const s = (t1 - t0) / 32; t0 += s; t1 -= s;
    const q565 = function (t) {
      const r = lim(Math.round((mr + ax * t) * 31 / 255), 0, 31), g = lim(Math.round((mg + ay * t) * 63 / 255), 0, 63), b = lim(Math.round((mb + az * t) * 31 / 255), 0, 31);
      return (r << 11) | (g << 5) | b;
    };
    let c0 = q565(t1), c1 = q565(t0);
    if (c0 < c1) { const t = c0; c0 = c1; c1 = t; }
    out[o] = c0 & 255; out[o + 1] = c0 >> 8; out[o + 2] = c1 & 255; out[o + 3] = c1 >> 8;
    if (c0 === c1) continue;                      // blocco di un colore solo: indici a 0
    const r0 = (c0 >> 11) * 255 / 31, g0 = ((c0 >> 5) & 63) * 255 / 63, b0 = (c0 & 31) * 255 / 31;
    const dr = (c1 >> 11) * 255 / 31 - r0, dg = ((c1 >> 5) & 63) * 255 / 63 - g0, db = (c1 & 31) * 255 / 31 - b0, dd = 3 / (dr * dr + dg * dg + db * db);
    for (let k = 0; k < 16; k++) {
      const t = Math.round(((rr[k] - r0) * dr + (gg[k] - g0) * dg + (bb[k] - b0) * db) * dd);
      out[o + 4 + (k >> 2)] |= (t <= 0 ? 0 : t >= 3 ? 1 : t === 1 ? 2 : 3) << ((k & 3) * 2);
    }
  }
  return out;
}
// Catena completa di mipmap compresse: [{ data, width, height }]
export function catenaBC1(p, W, H) {
  const mip = [];
  for (;;) {
    mip.push({ data: comprimiBC1(p, W, H), width: W, height: H });
    if (W === 1 && H === 1) return mip;
    p = riduci(p, W, H); W = Math.max(1, W >> 1); H = Math.max(1, H >> 1);
  }
}
