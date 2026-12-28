// NATURA - texture di foglie, erba e cortecce: due texture ad array condivise da alberi, cespugli, erba e felci.
// Proprietario: subagent 8 (geometria della natura).
//
// tNatura   colore (sRGB) + trasparenza, 512 x 512 per strato       tNaturaN  pendenza (R, G), 256 x 256 per strato
// I file nascono da tools/grafica/scarica_natura.py (foto CC0 di Poly Haven, vedi grafica/natura/LICENZE.md).
// Se mancano o non si leggono, gli strati si disegnano qui con foglie semplici: il gioco parte lo stesso.

import * as THREE from "three";

// Stesso ordine di STRATI in tools/grafica/scarica_natura.py. Da c_castagno in poi sono cortecce (si ripetono, niente trasparenza)
export const STRATI = ["castagno", "faggio", "betulla", "tiglio", "platano", "abete", "larice", "cipresso", "palma", "nocciolo", "alloro",
  "felci", "erba", "prato", "c_castagno", "c_faggio", "c_betulla", "c_platano", "c_abete", "c_palma"];
export const STRATO = Object.fromEntries(STRATI.map(function (n, i) { return [n, i]; }));
export const PRIMA_CORTECCIA = STRATO.c_castagno;
// In qualita' Bassa meta' risoluzione e nessuna normale: 7 MB sulla scheda video invece di 32 (vedi naturaLeggera)
const LATO = 512, LATO_N = 256;

export const uniformiNatura = { tNatura: { value: null }, tNaturaN: { value: null } };
export const statoNatura = { pronte: false, ripiego: false, ms: 0, leggera: false };
try { statoNatura.leggera = localStorage.getItem("mrw-qualita") === "bassa"; } catch (errore) { /* memoria non disponibile: misura piena */ }

function array(dati, lato, srgb) {
  const t = new THREE.DataArrayTexture(dati, lato, lato, dati.length / (lato * lato * (srgb ? 4 : 2)));
  t.format = THREE.RGBAFormat;
  t.type = THREE.UnsignedByteType;
  if (!srgb) t.format = THREE.RGFormat;
  t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = srgb ? 2 : 1;
  t.unpackAlignment = 1;
  t.onUpdate = function () { t.onUpdate = null; t.image.data = null; };      // copiata sulla scheda video: la memoria si libera
  t.needsUpdate = true;
  return t;
}

function monta(colore, forma) {
  if (uniformiNatura.tNatura.value) { uniformiNatura.tNatura.value.dispose(); uniformiNatura.tNaturaN.value.dispose(); }
  const l = statoNatura.leggera;
  uniformiNatura.tNatura.value = array(l ? dimezza(colore) : colore, l ? LATO / 2 : LATO, true);
  uniformiNatura.tNaturaN.value = l ? array(new Uint8Array([128, 128]), 1, false) : array(forma, LATO_N, false);
}

// Media di quattro punti: il colore si pesa con la trasparenza, cosi' i bordi delle foglie non scuriscono
function dimezza(c) {
  const m = LATO / 2, n = STRATI.length, r = new Uint8Array(m * m * 4 * n), riga = LATO * 4;
  for (let k = 0; k < n; k++) for (let y = 0; y < m; y++) for (let x = 0; x < m; x++) {
    const i = (k * LATO * LATO + y * 2 * LATO + x * 2) * 4, j = (k * m * m + y * m + x) * 4, p = [i, i + 4, i + riga, i + riga + 4];
    let a = 0, q = 0, rr = 0, g = 0, b = 0;
    for (const o of p) { const w = c[o + 3] + 1; a += c[o + 3]; q += w; rr += c[o] * w; g += c[o + 1] * w; b += c[o + 2] * w; }
    r[j] = rr / q; r[j + 1] = g / q; r[j + 2] = b / q; r[j + 3] = a >> 2;
  }
  return r;
}

// Pezzi in colonna -> numeri. "leggi(k)" ritorna i punti RGBA dello strato k (riga 0 = in alto nell'immagine).
function componi(leggiColore, leggiForma) {
  const n = STRATI.length, c = new Uint8Array(LATO * LATO * 4 * n), f = new Uint8Array(LATO_N * LATO_N * 2 * n);
  for (let k = 0; k < n; k++) {
    const a = leggiColore(k), b = leggiForma(k), z = LATO * LATO * 4 * k, zn = LATO_N * LATO_N * 2 * k;
    for (let y = 0; y < LATO; y++) {
      let i = y * LATO * 4, j = z + (LATO - 1 - y) * LATO * 4;               // v = 0 in basso (il piede del rametto)
      for (let x = 0; x < LATO; x++, i += 4, j += 4) { c[j] = a[i]; c[j + 1] = a[i + 1]; c[j + 2] = a[i + 2]; c[j + 3] = b[i + 2]; }
    }
    for (let y = 0; y < LATO_N; y++) for (let x = 0; x < LATO_N; x++) {
      const i = (y * 2 * LATO + x * 2) * 4, j = zn + ((LATO_N - 1 - y) * LATO_N + x) * 2;
      f[j] = (b[i] + b[i + 4] + b[i + LATO * 4] + b[i + LATO * 4 + 4]) >> 2;
      f[j + 1] = (b[i + 1] + b[i + 5] + b[i + LATO * 4 + 1] + b[i + LATO * 4 + 5]) >> 2;
    }
  }
  monta(c, f);
}

function tela(w, h) {
  if (typeof OffscreenCanvas !== "undefined") return new OffscreenCanvas(w, h);
  const c = document.createElement("canvas"); c.width = w; c.height = h; return c;
}

let promessa = null;
// Da aspettare durante il caricamento, insieme agli altri dati. Non fallisce mai: se i file mancano disegna il ripiego.
export function caricaNatura(cartella) {
  if (promessa) return promessa;
  const base = cartella || "grafica/natura/", t0 = performance.now();
  const immagine = async function (nome) {
    const r = await fetch(base + nome);
    if (!r.ok) throw new Error(nome + ": " + r.status);
    const b = await createImageBitmap(await r.blob(), { colorSpaceConversion: "none", premultiplyAlpha: "none" });
    if (b.width !== LATO || b.height !== LATO * STRATI.length) throw new Error(nome + ": misura sbagliata");
    return b;
  };
  promessa = Promise.all([immagine("colore.webp"), immagine("forma.webp")]).then(function (due) {
    const g = tela(LATO, LATO).getContext("2d", { willReadFrequently: true });
    const leggi = function (b) { return function (k) { g.drawImage(b, 0, -k * LATO); return g.getImageData(0, 0, LATO, LATO).data; }; };
    componi(leggi(due[0]), leggi(due[1]));
    due.forEach(function (b) { b.close(); });
    statoNatura.pronte = true;
  }).catch(function (e) {
    console.warn("Natura: texture non disponibili, uso quelle disegnate (" + e.message + ")");
    ripiego();
  }).then(function () { statoNatura.ms = Math.round(performance.now() - t0); return statoNatura; });
  return promessa;
}

// Cambio di qualita' dal menu: se serve l'altra misura si rileggono i file (promessa vera = texture nuove, foto da rifare)
export function naturaLeggera(si) {
  if (si === statoNatura.leggera) return Promise.resolve(false);
  statoNatura.leggera = si;
  promessa = null;
  return caricaNatura().then(function () { return true; });
}

// Se nessuno ha aspettato caricaNatura (prove, errori) le forme hanno comunque una texture
export function assicuraNatura() { if (!uniformiNatura.tNatura.value) ripiego(); }

// --- Ripiego: rametti e fili disegnati --------------------------------------------------------------------------------
const VERDI = [[84, 108, 46], [78, 106, 46], [98, 122, 54], [86, 114, 50], [96, 118, 56], [62, 84, 44], [100, 122, 62], [58, 82, 46], [70, 98, 44], [90, 118, 50], [58, 86, 40],
  [74, 100, 44], [92, 114, 50], [98, 116, 54], [104, 92, 78], [128, 124, 116], [196, 190, 178], [146, 134, 112], [104, 82, 66], [112, 94, 72]];

function ripiego() {
  statoNatura.ripiego = true;
  const g = tela(LATO, LATO).getContext("2d", { willReadFrequently: true });
  let s = 9;
  const rnd = function () { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; };
  const punti = [];
  for (let k = 0; k < STRATI.length; k++) {
    const v = VERDI[k], tinta = function (l) { return "rgb(" + v.map(function (n) { return Math.round(Math.min(255, n * l)); }).join(",") + ")"; };
    g.clearRect(0, 0, LATO, LATO);
    if (k >= PRIMA_CORTECCIA) {
      g.fillStyle = tinta(1); g.fillRect(0, 0, LATO, LATO);
      for (let i = 0; i < 500; i++) { g.fillStyle = tinta(0.7 + rnd() * 0.5); g.fillRect(rnd() * LATO, rnd() * LATO, 3 + rnd() * 5, 20 + rnd() * 60); }
    } else if (STRATI[k] === "erba" || STRATI[k] === "prato") {
      for (let i = 0; i < 70; i++) {
        const x = 40 + rnd() * 432, h = 160 + rnd() * 300, p = (rnd() - 0.5) * 120;
        g.fillStyle = tinta(0.7 + rnd() * 0.5);
        g.beginPath(); g.moveTo(x - 4, LATO); g.quadraticCurveTo(x + p * 0.2, LATO - h * 0.6, x + p, LATO - h); g.quadraticCurveTo(x + p * 0.2 + 4, LATO - h * 0.6, x + 4, LATO); g.fill();
      }
    } else {
      g.strokeStyle = "rgb(92,74,56)"; g.lineWidth = 5;
      g.beginPath(); g.moveTo(256, 512); g.lineTo(256, 60); g.stroke();
      for (let i = 0; i < 190; i++) {
        const q = rnd(), largo = 210 * Math.pow(1 - q, 0.6) + 24, lung = 26 + rnd() * 20, largaF = k >= 5 && k <= 7 ? 3 : 11;
        g.save(); g.translate(256 + (rnd() * 2 - 1) * largo, 430 - q * 390); g.rotate(rnd() * 6.283); g.fillStyle = tinta(0.65 + rnd() * 0.6);
        g.beginPath(); g.ellipse(0, 0, largaF, lung, 0, 0, 6.283); g.fill(); g.restore();
      }
    }
    const d = g.getImageData(0, 0, LATO, LATO).data, col = new Uint8ClampedArray(d.length), forma = new Uint8ClampedArray(d.length);
    for (let i = 0; i < d.length; i += 4) {
      const pieno = d[i + 3] > 40;
      for (let c = 0; c < 3; c++) col[i + c] = pieno ? d[i + c] : v[c] * 0.8;
      forma[i] = forma[i + 1] = 128; forma[i + 2] = d[i + 3];
    }
    punti.push([col, forma]);
  }
  componi(function (k) { return punti[k][0]; }, function (k) { return punti[k][1]; });
}
