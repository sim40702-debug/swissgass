// BAGLIORE (bloom) delle sorgenti luminose. Anello della catena: scena HDR > luce volumetrica > [BAGLIORE] > tone mapping.
// Proprietario: subagent 4 (EMISSIVE BLOOM). Versione base del coordinatore: i due livelli che c'erano gia'.
//
// CONTRATTO (non cambiare): creaBagliore(ctx) ritorna
//   imposta(chiaveQualita)            preset + interruttore "bagliore" (effetti.js)
//   ridimensiona(larghezza, altezza)  quando cambia la risoluzione dell'immagine
//   disegna(texHDR, stato)            -> { texture, intensita } da SOMMARE all'immagine HDR, oppure null se spento
// stato = { notte (0-1), tempo, dt, ambiente, telecamera, larghezza, altezza }

import * as THREE from "three";
import { materialeSchermo, OPZIONI_HDR } from "./schermo.js";
import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { attivo: false, forza: 0 },
  media: { attivo: true, forza: 0.8 },
  alta: { attivo: true, forza: 1 },
  ultra: { attivo: true, forza: 1 }
};

// Luci forti: soglia morbida sulla luminosita' HDR, con media di 4 campioni (evita scintillii)
const FRAMMENTO_LUCI = `
  uniform sampler2D tDiffuse;
  uniform vec2 uPixel;
  uniform float uSoglia;
  varying vec2 vUv;
  vec3 campione(vec2 o) { return min(texture2D(tDiffuse, vUv + o * uPixel).rgb, vec3(24.0)); }
  void main() {
    vec3 c = (campione(vec2(-1.0, -1.0)) + campione(vec2(1.0, -1.0)) + campione(vec2(-1.0, 1.0)) + campione(vec2(1.0, 1.0))) * 0.25;
    float l = max(c.r, max(c.g, c.b));
    float k = clamp((l - uSoglia) / max(l, 1e-4), 0.0, 1.0);
    gl_FragColor = vec4(c * k, 1.0);
  }`;

// Sfocatura gaussiana separabile a 9 campioni (5 letture con il trucco dei campioni lineari)
const FRAMMENTO_SFOCA = `
  uniform sampler2D tDiffuse;
  uniform vec2 uDir;
  varying vec2 vUv;
  void main() {
    vec3 s = texture2D(tDiffuse, vUv).rgb * 0.2270270270;
    s += texture2D(tDiffuse, vUv + uDir * 1.3846153846).rgb * 0.3162162162;
    s += texture2D(tDiffuse, vUv - uDir * 1.3846153846).rgb * 0.3162162162;
    s += texture2D(tDiffuse, vUv + uDir * 3.2307692308).rgb * 0.0702702703;
    s += texture2D(tDiffuse, vUv - uDir * 3.2307692308).rgb * 0.0702702703;
    gl_FragColor = vec4(s, 1.0);
  }`;

// Somma dei due livelli in una sola texture (quella che la catena aggiunge all'immagine)
const FRAMMENTO_UNISCI = `
  uniform sampler2D tA;
  uniform sampler2D tB;
  varying vec2 vUv;
  void main() { gl_FragColor = vec4(texture2D(tA, vUv).rgb * 0.65 + texture2D(tB, vUv).rgb * 0.9, 1.0); }`;

export function creaBagliore(ctx) {
  const schermo = ctx.schermo;
  const b = { attivo: true, forza: 1 };
  const uLuci = { tDiffuse: { value: null }, uPixel: { value: new THREE.Vector2() }, uSoglia: { value: 1.0 } };
  const uSfoca = { tDiffuse: { value: null }, uDir: { value: new THREE.Vector2() } };
  const uUnisci = { tA: { value: null }, tB: { value: null } };
  const matLuci = materialeSchermo(FRAMMENTO_LUCI, uLuci);
  const matSfoca = materialeSchermo(FRAMMENTO_SFOCA, uSfoca);
  const matUnisci = materialeSchermo(FRAMMENTO_UNISCI, uUnisci);
  const rtA1 = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const rtB1 = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const rtA2 = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const rtB2 = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const risultato = { texture: rtB1.texture, intensita: 0 };

  b.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    b.attivo = p.attivo && effettoAttivo("bagliore");
    b.forza = p.forza;
  };

  b.ridimensiona = function (w, h) {
    const w1 = Math.max(2, (w / 4) | 0), h1 = Math.max(2, (h / 4) | 0);
    const w2 = Math.max(2, (w / 16) | 0), h2 = Math.max(2, (h / 16) | 0);
    rtA1.setSize(w1, h1);
    rtB1.setSize(w1, h1);
    rtA2.setSize(w2, h2);
    rtB2.setSize(w2, h2);
  };

  b.disegna = function (texHDR, stato) {
    if (!b.attivo || b.forza <= 0) return null;
    const notte = stato.notte;
    // luci forti -> 1/4 -> sfocatura -> 1/16 -> sfocatura
    uLuci.tDiffuse.value = texHDR;
    uLuci.uPixel.value.set(2 / stato.larghezza, 2 / stato.altezza);
    uLuci.uSoglia.value = 1.15 - notte * 0.55;
    schermo.passaggio(matLuci, rtA1);
    uSfoca.tDiffuse.value = rtA1.texture;
    uSfoca.uDir.value.set(1 / rtA1.width, 0);
    schermo.passaggio(matSfoca, rtB1);
    uSfoca.tDiffuse.value = rtB1.texture;
    uSfoca.uDir.value.set(0, 1 / rtA1.height);
    schermo.passaggio(matSfoca, rtA1);
    // livello piu' largo: parte da quello sfocato
    uLuci.tDiffuse.value = rtA1.texture;
    uLuci.uPixel.value.set(2 / rtA1.width, 2 / rtA1.height);
    uLuci.uSoglia.value = 0.0;
    schermo.passaggio(matLuci, rtA2);
    uSfoca.tDiffuse.value = rtA2.texture;
    uSfoca.uDir.value.set(1 / rtA2.width, 0);
    schermo.passaggio(matSfoca, rtB2);
    uSfoca.tDiffuse.value = rtB2.texture;
    uSfoca.uDir.value.set(0, 1 / rtA2.height);
    schermo.passaggio(matSfoca, rtA2);
    uUnisci.tA.value = rtA1.texture;
    uUnisci.tB.value = rtA2.texture;
    schermo.passaggio(matUnisci, rtB1);
    risultato.texture = rtB1.texture;
    risultato.intensita = 0.2 * b.forza * (1 + notte * 0.9);
    return risultato;
  };

  return b;
}
