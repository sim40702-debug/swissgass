// LUCE VOLUMETRICA - la mappa dei monti. Proprietario: subagent 5.
//
// Una texture piccola che copre tutta la regione (24 km):
//   R = quota sotto la quale il sole e' nascosto dai monti   G = quota del fondovalle li' attorno
// La prima si ricalcola sulla scheda video solo quando il sole si e' spostato di un terzo di grado: cosi' al mattino la bruma in
// valle resta in ombra e i raggi entrano sopra le creste, anche dove la mappa delle ombre (55 m attorno alla moto) non arriva.
// La seconda serve alla bruma, che segue il fondo di ogni valle e il lago, non una quota unica.

import * as THREE from "three";
import { materialeSchermo } from "./schermo.js";
import { quotaTerreno } from "../terreno.js";

const LATO = 384;          // punti per lato delle quote (uno ogni 64 m)
const VALLE = 4;           // il fondovalle e' il punto piu' basso entro 4 x 64 m, poi sfumato

const OMBRA_MONTI = `
  uniform sampler2D tQuote;
  uniform vec3 uVerso;       // direzione del sole
  uniform float uLato;       // metri
  varying vec2 vUv;
  void main() {
    float piano = max(length(uVerso.xz), 0.05), sale = uVerso.y / piano;
    vec2 verso = uVerso.xz / piano / uLato;
    float coperto = 0.0, t = 90.0;
    for (int i = 0; i < 36; i++) {
      vec2 uv = vUv + verso * t;
      if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) break;
      coperto = max(coperto, texture2D(tQuote, uv).r - t * sale);
      t = t * 1.09 + 45.0;
    }
    gl_FragColor = vec4(coperto, texture2D(tQuote, vUv).g, 0.0, 1.0);
  }`;

export function creaTerra(ctx) {
  const uniformi = { tQuote: { value: null }, uVerso: { value: new THREE.Vector3(0, 1, 0) }, uLato: { value: 1 } };
  const materiale = materialeSchermo(OMBRA_MONTI, uniformi);
  const t = { pronta: false, angoloX: 0, angoloZ: 0, lato: 1, texture: null, rifatte: 0, bersaglio: null };
  const ultimo = new THREE.Vector3();
  let quoteDi = null, fondo = null, terreno = null;

  t.prepara = function (terrenoMondo) { terreno = terrenoMondo || null; };

  function leggiQuote() {
    quoteDi = terreno.quote;
    t.lato = Math.max(terreno.metaX, terreno.metaZ) * 2;
    t.angoloX = -t.lato / 2;
    t.angoloZ = -t.lato / 2;
    const n = LATO, quote = new Float32Array(n * n), a = new Float32Array(n * n), b = new Float32Array(n * n);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
      quote[j * n + i] = quotaTerreno(terreno, t.angoloX + (i + 0.5) / n * t.lato, t.angoloZ + (j + 0.5) / n * t.lato);
    }
    // minimo in un quadrato, poi media: prima in orizzontale e poi in verticale
    const passata = function (da, verso, passo, minimo) {
      for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
        let v = minimo ? Infinity : 0;
        const k = passo === 1 ? i : j, base = passo === 1 ? j * n : i;
        for (let s = -VALLE; s <= VALLE; s++) {
          const q = da[base + Math.min(n - 1, Math.max(0, k + s)) * passo];
          if (minimo) { if (q < v) v = q; } else v += q;
        }
        verso[j * n + i] = minimo ? v : v / (VALLE * 2 + 1);
      }
    };
    passata(quote, a, 1, true); passata(a, b, n, true);
    passata(b, a, 1, false); passata(a, b, n, false);
    fondo = b;
    const dati = new Uint16Array(n * n * 2);
    for (let i = 0; i < n * n; i++) { dati[i * 2] = THREE.DataUtils.toHalfFloat(quote[i]); dati[i * 2 + 1] = THREE.DataUtils.toHalfFloat(b[i]); }
    if (uniformi.tQuote.value) uniformi.tQuote.value.dispose();
    const tex = new THREE.DataTexture(dati, n, n, THREE.RGFormat, THREE.HalfFloatType);
    tex.minFilter = tex.magFilter = THREE.LinearFilter;
    tex.needsUpdate = true;
    uniformi.tQuote.value = tex;
    uniformi.uLato.value = t.lato;
    ultimo.set(0, 0, 0);
  }

  // verso = direzione della luce che fa le ombre. Va chiamata dentro un passaggio della catena (cambia il bersaglio).
  t.aggiorna = function (verso) {
    if (!terreno || !terreno.quote || !(terreno.metaX > 0)) { t.pronta = false; return; }
    if (terreno.quote !== quoteDi) leggiQuote();
    if (ultimo.dot(verso) < 0.99998) {        // un terzo di grado
      if (!t.bersaglio) {
        t.bersaglio = new THREE.WebGLRenderTarget(256, 256, { type: THREE.HalfFloatType, format: THREE.RGFormat, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, depthBuffer: false });
        t.texture = t.bersaglio.texture;
      }
      ultimo.copy(verso);
      uniformi.uVerso.value.copy(verso);
      ctx.schermo.passaggio(materiale, t.bersaglio);
      t.rifatte++;
    }
    t.pronta = true;
  };

  t.fondovalle = function (x, z) {
    if (!fondo) return 0;
    const n = LATO, i = Math.min(n - 1, Math.max(0, Math.floor((x - t.angoloX) / t.lato * n))), j = Math.min(n - 1, Math.max(0, Math.floor((z - t.angoloZ) / t.lato * n)));
    return fondo[j * n + i];
  };

  t.libera = function () { if (t.bersaglio) { t.bersaglio.dispose(); ultimo.set(0, 0, 0); } };
  return t;
}
