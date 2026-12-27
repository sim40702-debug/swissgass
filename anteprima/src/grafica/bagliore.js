// BAGLIORE (bloom) delle sorgenti luminose. Anello della catena: scena HDR > luce volumetrica > [BAGLIORE] > tone mapping.
// Proprietario: subagent 4 (EMISSIVE BLOOM). Parametri e regolazioni: docs/grafica/bagliore.md
//
// CONTRATTO (non cambiare): creaBagliore(ctx) ritorna
//   imposta(chiaveQualita)            preset + interruttore "bagliore" (effetti.js)
//   ridimensiona(larghezza, altezza)  quando cambia la risoluzione dell'immagine
//   disegna(texHDR, stato)            -> { texture, intensita } da SOMMARE all'immagine HDR, oppure null se spento
// stato = { notte (0-1), tempo, dt, ambiente, telecamera, larghezza, altezza }
//
// Come funziona: piramide di immagini, ognuna la meta' della precedente.
//  1. primo passo (1/2): media di 13 letture pesata alla Karis (un punto isolato molto forte pesa poco: niente lampeggi),
//     poi soglia morbida; di giorno il cielo e' escluso con la profondita' (nuvole e orizzonte non fanno alone);
//  2. discesa: 13 letture (stabile anche se la telecamera si muove di frazioni di punto);
//  3. salita: ogni livello riceve quello piu' piccolo, allargato con 9 letture, sommato sul posto (niente bersagli in piu').

import * as THREE from "three";
import { materialeSchermo, OPZIONI_HDR } from "./schermo.js";
import { effettoAttivo, livello } from "./effetti.js";
import { creaEmissive } from "./emissive.js";

// livelli  quanti gradini ha la piramide (1/2, 1/4, 1/8...): piu' gradini = alone piu' largo
// forza    moltiplica l'intensita' finale
export const PRESET = {
  bassa: { attivo: false, livelli: 0, forza: 0 },
  media: { attivo: true, livelli: 4, forza: 0.85 },
  alta: { attivo: true, livelli: 5, forza: 1 },
  ultra: { attivo: true, livelli: 6, forza: 1 }
};

// Regolazioni comuni. Soglie in unita' "a schermo" (scena x esposizione / 0.6, la stessa di colore.js): cosi' valgono a ogni ora.
export const REGOLE = {
  sogliaGiorno: 4.2,        // un muro bianco o la neve al sole arrivano a circa 2.5
  sogliaNotte: 1.9,         // finestre e insegne stanno attorno a questa, le lampade molto sopra
  ginocchio: 0.3,           // larghezza della soglia morbida (parte della soglia)
  massimo: 24,              // oltre questo valore (scena) una sorgente non fa piu' alone
  pesi: [1, 0.8, 0.62, 0.45, 0.32, 0.22],   // quanto conta ogni gradino, dal piu' stretto al piu' largo
  intensita: 0.16
};

const LETTURE_13 = `
  uniform sampler2D tDiffuse;
  uniform vec2 uPixel;
  varying vec2 vUv;
  vec3 leggi(float x, float y) { return min(texture2D(tDiffuse, vUv + vec2(x, y) * uPixel).rgb, vec3(uMassimo)); }`;

// Primo passo: 5 gruppi da 4 letture, ognuno pesato 1 / (1 + luminosita')
const FRAMMENTO_PRIMO = `
  uniform float uMassimo;
  uniform sampler2D tProfondita;
  uniform vec3 uSoglia;        // soglia, ginocchio (in unita' della scena), soglia in piu' per il cielo
  ${LETTURE_13}
  float forte(vec3 c) { return 0.5 * (dot(c, vec3(0.2126, 0.7152, 0.0722)) + max(c.r, max(c.g, c.b))); }
  vec4 gruppo(vec3 a, vec3 b, vec3 c, vec3 d, float peso) {
    vec3 m = (a + b + c + d) * 0.25;
    float w = peso / (1.0 + forte(m));
    return vec4(m * w, w);
  }
  void main() {
    vec3 a = leggi(-2.0, 2.0), b = leggi(0.0, 2.0), c = leggi(2.0, 2.0);
    vec3 d = leggi(-2.0, 0.0), e = leggi(0.0, 0.0), f = leggi(2.0, 0.0);
    vec3 g = leggi(-2.0, -2.0), h = leggi(0.0, -2.0), i = leggi(2.0, -2.0);
    vec3 j = leggi(-1.0, 1.0), k = leggi(1.0, 1.0), l = leggi(-1.0, -1.0), m = leggi(1.0, -1.0);
    vec4 s = gruppo(j, k, l, m, 0.5) + gruppo(a, b, d, e, 0.125) + gruppo(b, c, e, f, 0.125)
           + gruppo(d, e, g, h, 0.125) + gruppo(e, f, h, i, 0.125);
    vec3 col = s.rgb / max(s.a, 1e-5);
    // soglia morbida: sotto (soglia - ginocchio) niente, poi una curva, sopra (soglia + ginocchio) tutto quello che avanza
    float soglia = uSoglia.x;
    if (uSoglia.z > 0.0) soglia += uSoglia.z * step(0.99999, texture2D(tProfondita, vUv).x);
    float v = forte(col);
    float q = clamp(v - soglia + uSoglia.y, 0.0, 2.0 * uSoglia.y);
    q = q * q / (4.0 * uSoglia.y + 1e-5);
    gl_FragColor = vec4(col * max(q, v - soglia) / max(v, 1e-4), 1.0);
  }`;

const FRAMMENTO_SCENDI = `
  const float uMassimo = 100.0;
  ${LETTURE_13}
  void main() {
    vec3 s = leggi(0.0, 0.0) * 0.125;
    s += (leggi(-2.0, 2.0) + leggi(2.0, 2.0) + leggi(-2.0, -2.0) + leggi(2.0, -2.0)) * 0.03125;
    s += (leggi(0.0, 2.0) + leggi(-2.0, 0.0) + leggi(2.0, 0.0) + leggi(0.0, -2.0)) * 0.0625;
    s += (leggi(-1.0, 1.0) + leggi(1.0, 1.0) + leggi(-1.0, -1.0) + leggi(1.0, -1.0)) * 0.125;
    gl_FragColor = vec4(s, 1.0);
  }`;

// Salita: tenda 3 x 3 sul gradino piu' piccolo; si somma (blending) al gradino piu' grande, che la GPU moltiplica per uPeso
const FRAMMENTO_SALI = `
  uniform sampler2D tDiffuse;
  uniform vec2 uPixel;
  uniform float uPeso;
  uniform float uSotto;
  varying vec2 vUv;
  vec3 leggi(float x, float y) { return texture2D(tDiffuse, vUv + vec2(x, y) * uPixel).rgb; }
  void main() {
    vec3 s = leggi(0.0, 0.0) * 0.25;
    s += (leggi(-1.0, 0.0) + leggi(1.0, 0.0) + leggi(0.0, -1.0) + leggi(0.0, 1.0)) * 0.125;
    s += (leggi(-1.0, -1.0) + leggi(1.0, -1.0) + leggi(-1.0, 1.0) + leggi(1.0, 1.0)) * 0.0625;
    gl_FragColor = vec4(s * uPeso, uSotto);
  }`;

export function creaBagliore(ctx) {
  const schermo = ctx.schermo, disegnatore = ctx.disegnatore;
  const b = { attivo: true, forza: 1, livelli: 5, regole: REGOLE, emissive: creaEmissive(ctx) };
  const uPrimo = { tDiffuse: { value: null }, tProfondita: { value: null }, uPixel: { value: new THREE.Vector2() }, uSoglia: { value: new THREE.Vector3() }, uMassimo: { value: 24 } };
  const uScendi = { tDiffuse: { value: null }, uPixel: { value: new THREE.Vector2() } };
  const uSali = { tDiffuse: { value: null }, uPixel: { value: new THREE.Vector2() }, uPeso: { value: 1 }, uSotto: { value: 1 } };
  const matPrimo = materialeSchermo(FRAMMENTO_PRIMO, uPrimo);
  const matScendi = materialeSchermo(FRAMMENTO_SCENDI, uScendi);
  const matSali = materialeSchermo(FRAMMENTO_SALI, uSali, {
    transparent: true, blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.SrcAlphaFactor
  });
  const gradini = [];      // bersagli, dal piu' grande (1/2) al piu' piccolo
  let larga = 0, alta = 0;
  const risultato = { texture: null, intensita: 0 };

  b.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    b.attivo = p.attivo && effettoAttivo("bagliore");
    b.forza = p.forza;
    if (b.livelli !== p.livelli || !b.attivo) {
      b.livelli = p.livelli;
      libera();
    }
    b.emissive.imposta(chiave);
  };

  b.prepara = function (mondo) { b.emissive.prepara(mondo); };

  function libera() {
    for (const r of gradini) r.dispose();
    gradini.length = 0;
  }

  b.ridimensiona = function (w, h) {
    larga = w;
    alta = h;
    libera();
  };

  // Ogni gradino e' ESATTAMENTE la meta' del precedente: le misure si arrotondano all'insu' a multipli di 2^(n-1).
  // Con misure dispari i gradini piccoli "nuotano" quando la telecamera si muove.
  function costruisci() {
    let n = b.livelli;
    while (n > 2 && alta / Math.pow(2, n) < 8) n--;      // finestre minuscole: l'ultimo gradino resta alto almeno 8 punti
    const passo = Math.pow(2, n - 1);
    let w = Math.max(1, Math.ceil(larga / 2 / passo)) * passo, h = Math.max(1, Math.ceil(alta / 2 / passo)) * passo;
    for (let i = 0; i < n; i++) {
      const r = new THREE.WebGLRenderTarget(w, h, OPZIONI_HDR);
      r.texture.generateMipmaps = false;
      gradini.push(r);
      w = Math.max(1, w / 2);
      h = Math.max(1, h / 2);
    }
  }

  b.disegna = function (texHDR, stato) {
    if (!b.attivo || b.forza <= 0) return null;
    if (gradini.length === 0) costruisci();
    const n = gradini.length, notte = stato.notte, r = REGOLE;
    const scala = 0.6 / Math.max(0.05, stato.esposizione || 1);      // da unita' a schermo a unita' della scena
    const soglia = (r.sogliaGiorno + (r.sogliaNotte - r.sogliaGiorno) * notte) * scala;
    uPrimo.tDiffuse.value = texHDR;
    uPrimo.tProfondita.value = stato.texProfondita;
    uPrimo.uPixel.value.set(1 / stato.larghezza, 1 / stato.altezza);
    uPrimo.uSoglia.value.set(soglia, soglia * r.ginocchio, stato.texProfondita ? 12 * (1 - notte) : 0);
    uPrimo.uMassimo.value = r.massimo;
    schermo.passaggio(matPrimo, gradini[0]);
    for (let i = 1; i < n; i++) {
      uScendi.tDiffuse.value = gradini[i - 1].texture;
      uScendi.uPixel.value.set(1 / gradini[i - 1].width, 1 / gradini[i - 1].height);
      schermo.passaggio(matScendi, gradini[i]);
    }
    const pulizia = disegnatore.autoClear;
    disegnatore.autoClear = false;      // la salita si somma a quello che c'e' gia' nel gradino
    let somma = 0;
    for (let i = 0; i < n; i++) somma += r.pesi[i];
    for (let i = n - 1; i > 0; i--) {
      uSali.tDiffuse.value = gradini[i].texture;
      uSali.uPixel.value.set(1 / gradini[i].width, 1 / gradini[i].height);
      uSali.uPeso.value = i === n - 1 ? r.pesi[i] / somma : 1;
      uSali.uSotto.value = r.pesi[i - 1] / somma;
      schermo.passaggio(matSali, gradini[i - 1]);
    }
    disegnatore.autoClear = pulizia;
    risultato.texture = gradini[0].texture;
    risultato.intensita = r.intensita * b.forza * somma;
    return risultato;
  };

  return b;
}
