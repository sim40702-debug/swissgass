// RILIEVO DEGLI EDIFICI - dove va ogni pezzo. Proprietario: subagent 9.
//
// edifici.js ricostruisce una casa con lo stesso seme di sempre e, al posto dei triangoli, chiama questo "disegnatore":
//   d.muro(...)  un lato con le finestre dipinte      d.negozio(...)  il piano terra con le vetrine
//   d.bordoTetto(...), d.comignolo(...), d.falda(...), d.balcone(...), d.cimaPiatta(...), d.portico(...)
// Le misure delle finestre sono quelle delle tele di facciate.js (256 x 256 punti per campata, y verso il basso): px() e py() le portano
// sul muro vero con la stessa formula dello shader (margine del 3%), e varianteCampata() e' la stessa dello shader. Cosi' ogni davanzale
// sta sopra il suo disegno.

import * as THREE from "three";
import { varianteCampata } from "../facciate.js";

const COLORI = new Map();
function colore(testo) {
  let c = COLORI.get(testo);
  if (!c) { c = new THREE.Color(testo); COLORI.set(testo, c); }
  return c;
}
const GRONDAIE = ["#7d6a58", "#8b8d8e", "#6a6f72", "#5f4a3c"];     // rame ossidato, zinco, zinco scuro, testa di moro
const PORTE = ["#5a3a24", "#3d4a35", "#2f3b48", "#6e4a2c", "#4a2a22", "#7d7f80"];

export const quotaX = function (x) { return (x / 256 - 0.03) / 0.94; };            // 0-1 lungo la campata
export const quotaY = function (y) { return (1 - y / 256 - 0.03) / 0.94; };        // 0-1 in alto nella campata

// contesto = { suolo(x, z), coperto(x, z) } : quota del terreno; fin dove un altro edificio copre quel punto (-Infinity = libero)
export function creaDisegnatore(raccolta, contesto) {
  const d = { casa: 0, cM: new THREE.Color() };
  const _c = new THREE.Color(), _w = new THREE.Color();
  let caso = 0;                      // seme della casa: numeri a caso che non toccano quelli di edifici.js
  const a01 = function (k) { return Math.abs(Math.sin((caso + 1) * 12.9898 + k * 78.233) * 43758.5453) % 1; };

  // Un pezzo dritto contro un muro: centro (s metri da A), da y0 a y1, da "dietro" a "dietro + fuori" metri dal muro
  let M = null;                      // il muro attuale
  function pezzo(campo, s, y0, y1, largo, fuori, col, dietro) {
    const o = dietro || 0;
    // sui pendii una parte del muro sta sotto terra: li' niente
    if (y1 < M.terra && y1 < contesto.suolo(M.ax + M.dx * s + M.nx * 0.3, M.az + M.dz * s + M.nz * 0.3) + 0.02) return;
    raccolta.metti(campo, M.ax + M.dx * s + M.nx * o, y0, M.az + M.dz * s + M.nz * o, M.nz * largo, 0, -M.nx * largo, 0, y1 - y0, 0, M.nx * fuori, 0, M.nz * fuori, col);
  }
  const tinta = function (testo, muro) { return _c.copy(colore(testo)).multiply(muro); };

  d.inizia = function (i, e) { d.casa = i; d.e = e; caso = (i * 7919) % 100003; d.portaFatta = false; d.pluviale = GRONDAIE[Math.floor(a01(1) * GRONDAIE.length)]; raccolta.apri(); };
  d.finisci = function () { raccolta.chiudi(); };

  function prepara(ax, az, bx, bz, nx, nz) {
    const lungo = Math.hypot(bx - ax, bz - az);
    M = { ax: ax, az: az, bx: bx, bz: bz, nx: nx, nz: nz, dx: (bx - ax) / lungo, dz: (bz - az) / lungo, lungo: lungo };
    M.terra = 1 + Math.max(contesto.suolo(ax + nx * 0.3, az + nz * 0.3), contesto.suolo(bx + nx * 0.3, bz + nz * 0.3), contesto.suolo((ax + bx) / 2 + nx * 0.3, (az + bz) / 2 + nz * 0.3));
    if (lungo > 12) raccolta.taglia();
    return M;
  }

  // Muro con finestre: campate e piani come in edifici.js. alto(y) = quota della riga 0 e altezza di un piano
  d.muro = function (tipo, colMuro, ax, az, bx, bz, nx, nz, basso, alto, seme, piani, opz) {
    const o = opz || {};
    prepara(ax, az, bx, bz, nx, nz);
    if (M.lungo < 1.2 || alto - basso < 1) return;
    const campate = Math.max(1, Math.round(M.lungo / 3)), bw = M.lungo / campate;
    const bh = o.piano || (alto - basso) / piani, base = o.piano ? alto - piani * bh : basso;
    const sInt = Math.floor(seme * 10 + 0.5), W = _w.copy(colMuro);
    let coperti = 0;
    const suolo = [], tetto = [];
    for (let k = 0; k < campate; k++) {
      const s = (k + 0.5) * bw, x = M.ax + M.dx * s, z = M.az + M.dz * s;
      const copre = contesto.coperto(x + nx * 0.35, z + nz * 0.35, d.casa);
      suolo.push(contesto.suolo(x + nx * 0.3, z + nz * 0.3)); tetto.push(copre);
      if (copre >= alto - 0.5) coperti++;
    }
    if (coperti === campate) return;           // muro in comune con la casa accanto: non si vede
    const libero = coperti === 0;
    const terra = Math.max(basso, Math.min(...suolo));

    // la porta d'ingresso: una per casa, sul primo muro abbastanza lungo, dove la finestra dipinta ci sta tutta sotto
    let porta = -1;
    if (o.terra && !d.portaFatta && !d.e.k && M.lungo > 5 && libero && PORTA[tipo] !== undefined && bh > 2.5) {
      for (let q = 0; q < campate; q++) {
        const k = (Math.floor(campate / 2) + q) % campate;
        if (Math.abs(suolo[k] - basso) > 0.55 || !(PORTA[tipo] < 0 || varianteCampata(k, 0, sInt) === PORTA[tipo])) continue;
        porta = k; break;
      }
    }

    for (let riga = 0; riga < piani; riga++) {
      const y0 = base + riga * bh, X = function (k, x) { return (k + quotaX(x)) * bw; }, Y = function (y) { return y0 + quotaY(y) * bh; };
      if (y0 + bh < terra) continue;
      const fascia = FASCE[tipo];
      if (fascia && libero) fascia(W, Y, riga, piani, y0, bh);
      if (!FINESTRE[tipo]) continue;
      for (let k = 0; k < campate; k++) {
        if (tetto[k] > y0 + bh * 0.4 || y0 + bh * 0.45 < suolo[k]) continue;        // coperta dalla casa accanto o sotto terra
        if (riga === 0 && k === porta) continue;
        const q = function (campo, x0, x1, yAlto, yBasso, fuori, testo, dietro) {
          const a = X(k, x0), b = X(k, x1);
          pezzo(campo, (a + b) / 2, Y(yBasso), Y(yAlto), b - a, fuori, tinta(testo, W), dietro);
        };
        FINESTRE[tipo](q, varianteCampata(k, riga, sInt), k, X, Y, W, bw, bh);
      }
    }
    if (porta >= 0) { d.portaFatta = true; ingresso(porta, bw, bh, basso, Math.min(suolo[porta], basso), W); }

    if (libero && o.terra && tipo !== "capannone" && tipo !== "uffici" && tipo !== "pietra" && tipo !== "rustico" && M.lungo > 2.5) {
      pezzo("medi", M.lungo / 2, basso - 0.3, basso + 0.73, M.lungo + 0.1, 0.055, _c.copy(W).multiplyScalar(0.62));       // zoccolo
    }
  };

  // Portone: stipiti e architrave di granito, gradino, due ante incassate di 10 cm
  function ingresso(k, bw, bh, basso, terra, W) {
    const s = (k + 0.5) * bw, alta = Math.min(2.55, bh * 0.9), larga = Math.min(1.5, bw * 0.5), G = tinta("#a8a298", W), t = 0.17, y1 = basso + alta;
    pezzo("vicini", s - larga / 2 + t / 2, terra - 0.2, y1 - 0.2, t, 0.13, G);
    pezzo("vicini", s + larga / 2 - t / 2, terra - 0.2, y1 - 0.2, t, 0.13, G);
    pezzo("vicini", s, y1 - 0.2, y1, larga + 0.06, 0.15, G);
    pezzo("medi", s, y1, y1 + 0.06, larga + 0.16, 0.22, G);
    pezzo("medi", s, terra - 0.3, basso + 0.1, larga + 0.1, 0.36, G);
    pezzo("porte", s, basso + 0.1, y1 - 0.2, larga - 2 * t, 0.07, colore(PORTE[Math.floor(a01(7) * PORTE.length)]));
  }

  // --- Fasce orizzontali: tutto il muro in un pezzo solo per piano ---
  const fila = function (campo, y0, y1, fuori, col) { pezzo(campo, M.lungo / 2, y0, y1, M.lungo + 2 * Math.min(fuori, 0.1), fuori, col); };
  const FASCE = {
    storico: function (W, Y) { fila("medi", Y(24), Y(9), 0.1, tinta("#e6dfcf", W)); fila("vicini", Y(27), Y(24), 0.06, tinta("#d8d0c0", W)); },
    moderno: function (W, Y) { fila("medi", Y(198), Y(176), 0.17, tinta("#c9c9c4", W)); },
    uffici: function (W, Y) {
      fila("vicini", Y(24.5), Y(19.5), 0.07, tinta("#b5bbc0", W)); fila("medi", Y(211.5), Y(205.5), 0.09, tinta("#b5bbc0", W));
    },
    capannone: function (W, Y) { fila("medi", Y(97), Y(93), 0.07, tinta("#b9bdbf", W)); fila("vicini", Y(54), Y(51), 0.05, tinta("#b9bdbf", W)); },
    persiane: function (W, Y, riga, piani, y0) { if (riga === 1 && piani > 2 && a01(3) < 0.45) fila("medi", y0 - 0.09, y0 + 0.09, 0.07, tinta("#efe9db", W)); },
    finestre: function (W, Y, riga, piani, y0) { if (riga === 1 && piani > 2 && a01(3) < 0.35) fila("medi", y0 - 0.07, y0 + 0.07, 0.05, tinta("#dcd8ce", W)); }
  };

  // Persiana aperta o chiusa: la ricca da vicino e quella semplice da lontano stanno nello stesso campo (due livelli)
  const anta = function (q, x0, x1, y0, y1, fuori, col, dietro) { q("persiane", x0, x1, y0, y1, fuori, col, dietro); };
  const contorno = function (q, x, y, w, h, t, fuori, col) {
    q("vicini", x - t, x + w + t, y - t, y, fuori + 0.006, col);
    q("vicini", x - t, x, y, y + h, fuori, col);
    q("vicini", x + w, x + w + t, y, y + h, fuori, col);
  };
  const VERDI = ["#4f7a55", "#6b4a32", "#6d8a62", "#5a6a52"];

  const FINESTRE = {
    persiane: function (q, v, k, X, Y, W, bw, bh) {
      const x = 88, y = 56, w = 80, h = 140;
      contorno(q, x, y, w, h, 7, 0.045, "#f1eee6");
      if (v === 2) { anta(q, x - 3, x + w / 2 - 0.5, y - 1, y + h + 5, 0.05, VERDI[v], 0.012); anta(q, x + w / 2 + 0.5, x + w + 3, y - 1, y + h + 5, 0.05, VERDI[v], 0.012); }
      else { anta(q, x - 40, x - 7.5, y - 2, y + h + 2, 0.045, VERDI[v], 0.012); anta(q, x + w + 7.5, x + w + 40, y - 2, y + h + 2, 0.045, VERDI[v], 0.012); }
      q("medi", x - 9, x + w + 9, y + h + 5, y + h + 12, 0.14, "#c4c0b7");
      if (v === 0 || v === 3) {      // fioriera con i gerani, sopra quella dipinta
        q("medi", x - 4, x + w + 4, y + h + 11, y + h + 28.5, 0.2, "#6b4a32");
        const s = (X(k, x) + X(k, x + w)) / 2, t = 0.85 + 0.3 * a01(k * 3 + v);
        pezzo("fiori", s, Y(y + h + 14), Y(y + h + 14) + 0.42, X(k, x + w) - X(k, x), 0.2, _c.setRGB(t, t, t));
      }
    },
    finestre: function (q, v) {
      const x = 84, y = 70, w = 88, h = 118;
      q("vicini", x - 10, x + w + 10, y - 30, y - 4, 0.04, "#d8d4ca");
      contorno(q, x, y, w, h, 5, 0.03, "#c9c5bb");
      q("medi", x - 9, x + w + 9, y + h + 3.5, y + h + 12, 0.13, "#c4c0b7");
    },
    moderno: function (q, v, k, X, Y) {
      const x = 40, y = 52, w = 176, h = 118;
      contorno(q, x, y, w, h, 4, 0.05, "#9a9d9e");
      if (v === 1) tenda(X(k, x - 6), X(k, x + w + 6), Y(y - 1), 0.5, 0.75, colore("#c4503a"));
    },
    storico: function (q, v, k, X, Y, W, bw, bh) {
      const x = 98, y = 62, w = 60, h = 134, s = X(k, 128);
      // l'arco e' una forma unica in metri di campata: si allarga e si alza con la campata vera
      raccolta.metti("archi", M.ax + M.dx * s, Y(0) - quotaY(0) * bh, M.az + M.dz * s, M.nz * bw / 3, 0, -M.nx * bw / 3, 0, bh / 3, 0, M.nx, 0, M.nz, tinta("#dcd4c2", W));
      if (v === 2) { anta(q, x, x + w / 2 - 0.4, y + 12, y + h, 0.05, "#6b4a32", 0.01); anta(q, x + w / 2 + 0.4, x + w, y + 12, y + h, 0.05, "#6b4a32", 0.01); }
      q("medi", x - 17, x + w + 17, y + h + 3.5, y + h + 12.5, 0.2, "#c4c0b7");
      if (v !== 3) {      // ringhierina davanti alla finestra
        const a = X(k, x - 9), b = X(k, x + w + 9);
        pezzo("ringhiere", (a + b) / 2, Y(y + h + 3), Y(y + h - 41), b - a, 1, colore("#1f2326"), 0.15);
      }
    },
    pietra: function (q, v) {
      const x = 100, y = 78, w = 56, h = 84, g = "#969084";
      q("vicini", x - 14, x + w + 14, y - 14, y, 0.06, g);
      q("vicini", x - 12, x, y, y + h, 0.04, g); q("vicini", x + w, x + w + 12, y, y + h, 0.04, g);
      q("medi", x - 14, x + w + 14, y + h, y + h + 11, 0.12, g);
      if (v === 2) { anta(q, x, x + w / 2 - 0.4, y, y + h, 0.035, "#6b4a32", 0.004); anta(q, x + w / 2 + 0.4, x + w, y, y + h, 0.035, "#6b4a32", 0.004); }
      else if (v !== 1) { anta(q, x - 38, x - 12.5, y, y + h, 0.045, "#6b4a32", 0.012); anta(q, x + w + 12.5, x + w + 38, y, y + h, 0.045, "#6b4a32", 0.012); }
    },
    rustico: function (q, v) {
      if (v === 1) return;                   // muro cieco
      const g = "#a39e94";
      if (v === 3) { q("vicini", 94, 162, 82, 96, 0.07, g); return; }
      const x = 98, y = 82, w = 60, h = 78;
      q("vicini", x - 17, x + w + 17, y - 15, y, 0.08, g);
      q("vicini", x - 9, x, y, y + h, 0.045, g); q("vicini", x + w, x + w + 9, y, y + h, 0.045, g);
      q("medi", x - 13, x + w + 13, y + h, y + h + 10, 0.14, g);
      if (v === 2) q("vicini", x, x + w, y, y + h, 0.025, "#5b4330");
    },
    uffici: function (q, v, k, X, Y, W) {
      for (const x of [0, 85, 170]) q("vicini", x + (x === 0 ? 8 : 0), x + (x === 0 ? 11 : 4), 20, 206, 0.11, "#b5bbc0");
    },
    capannone: function (q, v) {
      if (v !== 0) return;
      q("medi", 62, 194, 122, 130, 0.14, "#8f979b");      // portone: architrave e guide
      q("vicini", 63, 70, 130, 249, 0.1, "#8f979b"); q("vicini", 186, 193, 130, 249, 0.1, "#8f979b");
    }
  };
  // In quale variante la porta copre tutta la finestra dipinta (-1 = in tutte)
  const PORTA = { persiane: 2, finestre: -1, storico: -1 };

  function tenda(s0, s1, alto, giu, fuori, col) { pezzo("tende", (s0 + s1) / 2, alto - giu, alto, s1 - s0, fuori, col); }

  // Piano terra con le vetrine: pilastrini tra una campata e l'altra, zoccolo sotto il vetro, insegna incorniciata, tende
  d.negozio = function (colMuro, ax, az, bx, bz, nx, nz, basso, alto, seme) {
    prepara(ax, az, bx, bz, nx, nz);
    const campate = Math.max(1, Math.round(M.lungo / 3)), bw = M.lungo / campate, bh = alto - basso, sInt = Math.floor(seme * 10 + 0.5), W = _w.copy(colMuro);
    if (contesto.coperto((ax + bx) / 2 + nx * 0.35, (az + bz) / 2 + nz * 0.35, d.casa) > alto) return;
    const Y = function (y) { return basso + quotaY(y) * bh; }, X = function (k, x) { return (k + quotaX(x)) * bw; };
    fila("medi", Y(57), Y(51), 0.14, tinta("#5a5f63", W));       // sotto l'insegna
    fila("medi", alto - 0.07, alto + 0.06, 0.2, tinta("#d8d2c4", W));      // cornice tra negozio e casa
    for (let k = 0; k < campate; k++) {
      const v = varianteCampata(k, 0, sInt), telaio = tinta("#4a4e52", W);
      const q = function (campo, x0, x1, y0, y1, fuori, dietro) { const a = X(k, x0), b = X(k, x1); pezzo(campo, (a + b) / 2, Y(y1), Y(y0), b - a, fuori, telaio, dietro); };
      const destra = v === 3 ? 164 : 242;
      q("vicini", 9, destra + 5, 58.5, 64, 0.075); q("vicini", 9, 14, 64, 232, 0.075); q("vicini", destra, destra + 5, 64, 232, 0.075);
      q("medi", 9, destra + 5, 232, 249, 0.1);
      if (v === 3) { q("vicini", 176, 240, 70, 76, 0.075); q("vicini", 176, 182, 76, 248, 0.075); q("vicini", 234, 240, 76, 248, 0.075); }
      if (v === 1 || v === 2) tenda(X(k, 9), X(k, 247), Y(51), 0.62, 0.95, colore(v === 1 ? "#b8342d" : "#2b6a4a"));
    }
    for (let k = 0; k <= campate; k++) {      // pilastrini di pietra
      const s = Math.min(M.lungo - 0.09, Math.max(0.09, k * bw));
      pezzo("medi", s, basso - 0.3, Y(57), 0.17, 0.12, tinta("#b9b3a6", W));
    }
  };

  // Cima dei tetti piatti: "cornicione" (storico, commerciale) oppure "parapetto" (gli altri)
  d.cimaPiatta = function (tipo, colMuro, ax, az, bx, bz, nx, nz, cima) {
    prepara(ax, az, bx, bz, nx, nz);
    if (contesto.coperto((ax + bx) / 2 + nx * 0.35, (az + bz) / 2 + nz * 0.35, d.casa) > cima - 0.5) return;
    if (tipo === "cornicione") {
      _w.copy(colMuro).lerp(BIANCO, 0.45);
      pezzo("medi", M.lungo / 2, cima + 0.08, cima + 0.17, M.lungo + 0.6, 0.62, _w, -0.28);
      pezzo("medi", M.lungo / 2, cima - 0.68, cima - 0.55, M.lungo + 0.1, 0.13, _w);
      const n = Math.max(2, Math.round(M.lungo / 0.62));
      for (let k = 0; k < n; k++) pezzo("vicini", (k + 0.5) * M.lungo / n, cima - 0.74, cima - 0.55, 0.15, 0.25, _w);      // modiglioni
    } else {
      pezzo("medi", M.lungo / 2, cima + 0.53, cima + 0.59, M.lungo + 0.1, 0.34, _c.setRGB(0.3, 0.31, 0.32), -0.27);      // copertina di lamiera
    }
    if (M.lungo > 6 && a01(Math.round(ax * 3)) < 0.5) scendi(0.22, tipo === "cornicione" ? cima - 0.55 : cima, 0);
  };

  // Pluviale: dal tetto alla terra lungo lo spigolo (s = metri da A), con il gomito se la gronda sporge "fuori" metri
  function scendi(s, alto, fuori) {
    const col = colore(d.pluviale), r = 0.045, x = M.ax + M.dx * s, z = M.az + M.dz * s, p = 0.1;
    const giu = contesto.suolo(x + M.nx * p, z + M.nz * p) - 0.1, cima = fuori > 0 ? alto - 0.5 : alto;
    if (cima - giu < 1.5 || contesto.coperto(x + M.nx * 0.15, z + M.nz * 0.15, d.casa) > giu + 0.5) return;
    raccolta.metti("tubi", x + M.nx * p, giu, z + M.nz * p, M.nz * r, 0, -M.nx * r, 0, cima - giu, 0, M.nx * r, 0, M.nz * r, col);
    if (fuori > 0) raccolta.metti("tubi", x + M.nx * p, cima, z + M.nz * p, M.nz * r, 0, -M.nx * r, M.nx * (fuori - p), alto - cima, M.nz * (fuori - p), M.nx * r, 0, M.nz * r, col);
    for (let y = giu + 0.5; y < cima; y += 2.4) raccolta.metti("tubi", x + M.nx * p, y, z + M.nz * p, M.nz * r * 1.35, 0, -M.nx * r * 1.35, 0, 0.05, 0, M.nx * r * 1.35, 0, M.nz * r * 1.35, col);
  }

  // Gronda: P e Q = capi del bordo basso della falda; (nx, nz) verso fuori; sporge = metri dal muro; sale = pendenza della falda
  d.gronda = function (px, py, pz, qx, qz, nx, nz, sporge, sale, colMuro, legno) {
    prepara(px, pz, qx, qz, nx, nz);
    if (M.lungo < 1.5 || contesto.coperto((px + qx) / 2 - nx * sporge * 0.2, (pz + qz) / 2 - nz * sporge * 0.2, d.casa) > py - 0.3) return;
    const r = 0.075, col = colore(legno ? "#5b4a3a" : d.pluviale);
    if (!legno) raccolta.metti("gronde", (px + qx) / 2 + nx * r * 0.9, py - 0.02, (pz + qz) / 2 + nz * r * 0.9, nz * M.lungo, 0, -nx * M.lungo, 0, r, 0, nx * r, 0, nz * r, col);
    const scuro = _c.copy(colore(legno ? "#8d8a84" : "#6b5340"));
    pezzo("medi", M.lungo / 2, py - 0.15, py - 0.015, M.lungo, 0.03, scuro, -0.035);                            // frontalino
    if (sporge > 0.25) {                                                                                       // travetti a vista sotto lo sporto
      const n = Math.max(2, Math.round(M.lungo / 0.75)), L = sporge + 0.05;
      for (let k = 0; k < n; k++) {
        const s = (k + 0.5) * M.lungo / n, x = M.ax + M.dx * s - nx * (L + 0.03), z = M.az + M.dz * s - nz * (L + 0.03);
        raccolta.metti("vicini", x, py - 0.14 + L * sale, z, nz * 0.09, 0, -nx * 0.09, 0, 0.11, 0, nx * L, -L * sale, nz * L, scuro);
      }
    }
    // cornice sotto la gronda, sul muro
    if (sporge > 0.25 && colMuro) pezzo("medi", M.lungo / 2, py - 0.2 + Math.min(0, sporge * sale - 0.1), py - 0.02 + sporge * sale - 0.13, M.lungo - 0.3, 0.09, _w.copy(colMuro).lerp(BIANCO, 0.35), -sporge);
    if (!legno && M.lungo > 3) {
      M.ax -= nx * sporge; M.az -= nz * sporge;                                                                 // il muro sta "sporge" metri piu' dentro
      scendi(a01(Math.round(px * 7 + pz)) < 0.5 ? 0.42 : M.lungo - 0.42, py - 0.05, Math.max(sporge + r, 0.12));
    }
  };

  // Bordo inclinato della falda sul timpano: tavola (o lastra) lungo la pendenza, da P (basso) a Q (alto)
  d.bordoFalda = function (px, py, pz, qx, qy, qz, nx, nz, pietra) {
    const X = qx - px, Y = qy - py, Z = qz - pz, l = Math.hypot(X, Y, Z);
    if (l < 0.8 || contesto.coperto((px + qx) / 2 + nx * 0.1, (pz + qz) / 2 + nz * 0.1, d.casa) > Math.min(py, qy)) return;
    const segno = nz * X - nx * Z > 0 ? 1 : -1;       // la terna deve restare destrorsa
    raccolta.metti("medi", (px + qx) / 2 - nx * 0.03, (py + qy) / 2 - 0.15, (pz + qz) / 2 - nz * 0.03, X * segno, Y * segno, Z * segno, 0, 0.17, 0, nx * 0.05, 0, nz * 0.05, colore(pietra ? "#8d8a84" : "#6b5340"));
  };

  // Testa del comignolo: "y" = cima della canna disegnata da edifici.js, largo = lato, (cx, sx) = direzione
  d.comignolo = function (x, y, z, largo, ang, col) {
    const c = Math.cos(ang) * largo, s = Math.sin(ang) * largo;
    raccolta.metti("comignoli", x, y, z, c, 0, s, 0, largo, 0, -s, 0, c, col);
  };

  // Abbaini sulla falda: (px, py, pz)-(qx, qz) bordo basso, verso fuori (nx, nz), pendenza, profondita' orizzontale fino al colmo
  d.abbaini = function (px, py, pz, qx, qz, nx, nz, sale, fondo, colMuro, colTetto) {
    const lungo = Math.hypot(qx - px, qz - pz), alzata = fondo * sale;
    if (alzata < 2 || lungo < 7 || sale < 0.35 || a01(11) > 0.4) return;
    const largo = 1.35, alto = Math.min(1.25, alzata * 0.5), n = Math.min(4, Math.floor(lungo / 4.2));
    const dentro = fondo * 0.3, y = py + dentro * sale, lungoIndietro = Math.min(fondo - dentro - 0.2, alto * 1.45 / sale);
    // il colore della falda si moltiplica per la foto dei coppi o delle piode (facciate.js): qui la foto non c'e', si usa la sua media
    const grigia = Math.max(colTetto.r, colTetto.g, colTetto.b) - Math.min(colTetto.r, colTetto.g, colTetto.b) < 0.02 && colTetto.r > 0.7;
    const tetto = grigia ? _w.setRGB(0.114, 0.109, 0.105).multiply(colTetto) : _w.setRGB(0.34, 0.105, 0.056).multiply(colTetto);
    for (let k = 0; k < n; k++) {
      const s = (k + 0.5) / n, x = px + (qx - px) * s - nx * dentro, z = pz + (qz - pz) * s - nz * dentro;
      if (contesto.coperto(x, z, d.casa) > y) continue;
      for (const [campo, col] of [["abbaini", colMuro], ["tettucci", tetto]]) {
        raccolta.metti(campo, x, y, z, nz * largo, 0, -nx * largo, 0, alto, 0, nx * lungoIndietro, 0, nz * lungoIndietro, col);
      }
    }
  };

  // Balcone: la soletta e il parapetto lontano sono di edifici.js; qui ringhiera vera, mensole, bordo e fianchi
  d.balcone = function (x, y, z, ux, uz, nx, nz, largo, profondo, moderno, colMuro) {
    if (contesto.coperto(x + nx * profondo * 0.7, z + nz * profondo * 0.7, d.casa) > y) return;
    if (contesto.suolo(x + nx * profondo, z + nz * profondo) > y - 0.2) return;      // balcone a filo del pendio
    prepara(x - ux * largo / 2, z - uz * largo / 2, x + ux * largo / 2, z + uz * largo / 2, nx, nz);
    if (moderno) {
      const vetro = colore("#9fb0b8"), ferro = colore("#5d6468");
      for (const s of [0.03, largo - 0.03]) pezzo("vicini", s, y + 0.08, y + 1.03, 0.05, profondo - 0.07, vetro);
      pezzo("medi", largo / 2, y + 1.02, y + 1.08, largo + 0.04, 0.09, ferro, profondo - 0.085);
      for (const s of [0.03, largo - 0.03]) pezzo("vicini", s, y + 1.02, y + 1.08, 0.08, profondo - 0.08, ferro);
      const n = Math.max(2, Math.round(largo / 1.2));
      for (let k = 0; k <= n; k++) pezzo("vicini", Math.min(largo - 0.05, Math.max(0.05, k * largo / n)), y, y + 1.03, 0.05, 0.05, ferro, profondo - 0.01);
      pezzo("medi", largo / 2, y - 0.1, y - 0.06, largo + 0.06, profondo + 0.03, _w.copy(colore("#b9b7b0")));       // gocciolatoio
      return;
    }
    const ferro = colore("#24282b"), n = Math.max(1, Math.round(largo));
    for (let k = 0; k < n; k++) pezzo("ringhiere", (k + 0.5) * largo / n, y + 0.08, y + 1.02, largo / n, 1, ferro, profondo - 0.04);
    for (const s of [0.025, largo - 0.025]) {      // fianchi: la ringhiera girata di 90 gradi
      const m = (profondo - 0.04) / 2, X = M.ax + ux * s + nx * m, Z = M.az + uz * s + nz * m;
      raccolta.metti("ringhiere", X, y + 0.08, Z, nx * (profondo - 0.04), 0, nz * (profondo - 0.04), 0, 0.94, 0, -nz, 0, nx, ferro);
    }
    _w.copy(colMuro).lerp(colore("#b5afa3"), 0.6);
    pezzo("medi", largo / 2, y + 0.03, y + 0.085, largo + 0.1, profondo + 0.05, _w);                               // lastra di granito
    for (const s of [0.28, largo - 0.28]) {      // mensole
      pezzo("vicini", s, y - 0.24, y - 0.08, 0.13, profondo * 0.78, _w); pezzo("vicini", s, y - 0.44, y - 0.24, 0.13, profondo * 0.42, _w);
    }
  };

  // Portico: basi e capitelli dei pilastri (piano e profondita' come in disegnaPortico)
  d.portico = function (y, ax, az, bx, bz, nx, nz, campata, pilastro, colMuro) {
    prepara(ax, az, bx, bz, nx, nz);
    const n = Math.max(1, Math.round(M.lungo / campata)), passo = M.lungo / n;
    _w.copy(colMuro).lerp(colore("#b8b2a6"), 0.6);
    for (let k = 0; k <= n; k++) {
      const m = k === 0 || k === n ? pilastro / 2 : pilastro, s = k === 0 ? m / 2 : (k === n ? M.lungo - m / 2 : k * passo);
      pezzo("medi", s, y - 0.4, y + 0.42, m + 0.1, pilastro + 0.1, _w, -pilastro - 0.05);
      pezzo("medi", s, y + 2.27, y + 2.41, m + 0.12, pilastro + 0.12, _w, -pilastro - 0.06);
    }
    fila("medi", y + 3.86, y + 4.04, 0.09, _w);      // marcapiano sopra gli archi
  };
  return d;
}
const BIANCO = new THREE.Color(1, 1, 1);
