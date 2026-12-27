// LOD degli alberi: forme medie (poche facce) e "alberi lontani" (una sola forma per tutte le specie, 25 triangoli).
// Proprietario: subagent 1 (istanze). Le forme vicine e il materiale delle chiome restano in alberi.js.

import * as THREE from "three";
import { dissolvi } from "./istanze_campo.js";

// Codice della specie: viaggia nella tinta dell'istanza (blu + 2 x codice), cosi' la stessa cella serve a tutti i livelli
// e gli alberi lontani di OGNI specie si disegnano con una chiamata sola per cella.
export const SPECIE = ["b.lat1", "b.lat2", "b.lat3", "b.conifera", "b.cespuglio", "c.lat1", "c.lat2", "c.lat3", "c.conifera", "c.cipresso", "c.palma", "c.cespuglio"];

// Sagoma di ogni specie: quattro anelli [raggio, altezza] dal piede alla punta, e il verde medio della chioma
const TONDA = [[0.35, 0], [2.75, 3.4], [2.35, 5.6], [0.25, 7.2]];
const LARGA = [[0.35, 0], [3.5, 3.4], [2.7, 4.9], [0.3, 6.7]];
const ABETE = [[0.3, 0], [2.45, 1.5], [1.35, 4.8], [0.02, 8.2]];
const SIEPE = [[0.9, 0], [1.2, 0.5], [0.8, 1.0], [0.1, 1.3]];
const SAGOME = [
  [TONDA, 0x3f6b2c], [LARGA, 0x557a32], [TONDA, 0x486f2a], [ABETE, 0x2c4a2a], [SIEPE, 0x3e6a30],
  [TONDA, 0x4a7a30], [LARGA, 0x5d8836], [LARGA, 0x3d6a2a], [ABETE, 0x2f5030],
  [[[0.3, 0], [0.88, 3.4], [0.72, 6.6], [0.03, 9.1]], 0x2d4a2c],
  [[[0.3, 0], [0.24, 4.9], [2.6, 5.7], [0.1, 6.4]], 0x436f2f],
  [SIEPE, 0x467a34]
];

const LATI = 5;
let GEOMETRIA = null;
// position = (coseno, numero dell'anello, seno): la forma vera la fa il programma con la sagoma della specie
export function formaLontana() {
  if (GEOMETRIA) return GEOMETRIA;
  const pos = [], idx = [];
  for (let a = 0; a < 4; a++) for (let k = 0; k < LATI; k++) pos.push(Math.cos(k / LATI * Math.PI * 2), a, Math.sin(k / LATI * Math.PI * 2));
  for (let a = 0; a < 3; a++) for (let k = 0; k < LATI; k++) {
    const i = a * LATI + k, j = a * LATI + (k + 1) % LATI;
    idx.push(i, i + LATI, j);
    if (a < 2) idx.push(j, i + LATI, j + LATI);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(pos.slice(), 3));
  g.setIndex(idx);
  GEOMETRIA = g;
  return g;
}

// Toglie il codice della specie dalla tinta (materiale delle chiome vicine e medie)
export function leggiTinta(materiale) {
  const precedente = materiale.onBeforeCompile;
  materiale.onBeforeCompile = function (shader, disegnatore) {
    if (precedente) precedente(shader, disegnatore);
    shader.vertexShader = shader.vertexShader.replace("#include <color_vertex>", `#include <color_vertex>
        #ifdef USE_INSTANCING_COLOR
          vColor.b *= mod(instanceColor.b, 2.0) / instanceColor.b;
        #endif`);
  };
  return materiale;
}

// "materiale" e' uno Standard gia' pronto (meteo compreso): qui si aggiunge la sagoma. Va chiamato per ULTIMO.
export function sagomeLontane(materiale) {
  const sagoma = [], verde = [];
  for (const [anelli, colore] of SAGOME) {
    for (const [r, y] of anelli) sagoma.push(new THREE.Vector2(r, y));
    verde.push(new THREE.Color(colore));
  }
  const uLod = dissolvi(materiale);
  const precedente = materiale.onBeforeCompile;
  const chiavePrec = materiale.customProgramCacheKey;   // la funzione, non il testo (vedi istanze_campo.js)
  materiale.onBeforeCompile = function (shader, disegnatore) {
    precedente(shader, disegnatore);
    shader.uniforms.uSagoma = { value: sagoma };
    shader.uniforms.uVerde = { value: verde };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>
        uniform vec2 uSagoma[${SAGOME.length * 4}];
        uniform vec3 uVerde[${SAGOME.length}];`)
      .replace("#include <uv_vertex>", `#include <uv_vertex>
        int specieA = int(instanceColor.b * 0.5);
        int anelloA = int(position.y + 0.5);
        vec2 quiA = uSagoma[specieA * 4 + anelloA];
        vec2 sottoA = uSagoma[specieA * 4 + max(anelloA - 1, 0)];
        vec2 sopraA = uSagoma[specieA * 4 + min(anelloA + 1, 3)];
        // ogni albero ha la chioma un po' storta (sempre uguale: dipende da dove sta)
        float stortoA = 0.86 + 0.28 * fract(sin(dot(instanceMatrix[3].xz + position.xz * 3.7, vec2(12.9898, 78.233)) + position.y * 5.1) * 43758.5453);
        vec3 puntoA = vec3(position.x * quiA.x * stortoA, quiA.y, position.z * quiA.x * stortoA);
        vec2 versoA = sopraA - sottoA;
        vec3 normaleA = normalize(vec3(position.x * versoA.y, -versoA.x + 0.001, position.z * versoA.y));`)
      .replace("#include <beginnormal_vertex>", "vec3 objectNormal = normaleA;")
      .replace("#include <begin_vertex>", "vec3 transformed = puntoA;")
      .replace("#include <color_vertex>", `
        {
          float luceA = 0.78 + min(0.36, quiA.y * 0.04);
          bool fustoA = anelloA == 0 || (specieA == 10 && anelloA == 1);
          vec3 baseA = fustoA ? vec3(0.045, 0.035, 0.022) : uVerde[specieA] * luceA;
          vColor = baseA * vec3(instanceColor.rg, mod(instanceColor.b, 2.0));
        }`);
  };
  materiale.customProgramCacheKey = function () { return chiavePrec.call(this) + "|sagome"; };
  return uLod;
}

// --- Forme medie ---------------------------------------------------------------------------------------------------
// "creaForma" e "blob" sono quelli di alberi.js: stessi colori e stessa luce per faccia delle forme vicine
export function formeMedie(creaForma, blob) {
  const TRONCO = 0x4e3b2a;
  const fusto = function (r0, r1, alto) {
    const g = new THREE.CylinderGeometry(r0, r1, alto, 4, 1, true);
    g.translate(0, alto / 2, 0);
    return g;
  };
  const tinta = function (verde, h, l) { return new THREE.Color(verde).offsetHSL(h, 0, l).getHex(); };
  const tonda = function (verde) {
    return creaForma([[fusto(0.16, 0.3, 3.2), TRONCO],
      [blob(2.35, 0, 0, 4.7, 0, 1.05, 1, 1.05), verde, true],
      [blob(1.75, 0, 1.4, 4.0, 0.5, 1.05, 0.9, 1.05), tinta(verde, 0.02, 0.05), true],
      [blob(1.7, 0, -1.2, 4.1, -0.5, 1.05, 0.9, 1.1), tinta(verde, -0.02, -0.04), true],
      [blob(1.45, 0, 0, 6.0, 0.1, 1.05, 0.95, 1.05), tinta(verde, -0.02, -0.02), true]], 3.6);
  };
  const larga = function (verde) {
    return creaForma([[fusto(0.16, 0.3, 3.0), TRONCO],
      [blob(2.6, 0, 0, 4.2, 0, 1.25, 0.82, 1.25), verde, true],
      [blob(2.0, 0, 1.9, 3.8, 0.9, 1.05, 0.88, 1.1), tinta(verde, 0.02, 0.05), true],
      [blob(2.0, 0, -1.8, 3.9, -0.9, 1.05, 0.88, 1.1), tinta(verde, -0.02, -0.04), true],
      [blob(1.6, 0, 0.1, 5.4, 0.1, 1.05, 0.9, 1.05), verde, true]], 3.6);
  };
  const abete = function (verde) {
    const parti = [[fusto(0.14, 0.26, 2.0), 0x4a3524]];
    for (const [r, alto, y, l] of [[2.5, 2.9, 2.55, 0], [2.0, 3.0, 4.4, 0.025], [1.2, 3.0, 6.6, 0.05]]) {
      const c = new THREE.ConeGeometry(r, alto, 6, 1, true);
      c.rotateY(y);
      c.translate(0, y, 0);
      parti.push([c, tinta(verde, 0, l), true]);
    }
    return creaForma(parti);
  };
  const siepe = function (verde) { return creaForma([[blob(1.0, 0, 0.25, 0.55, 0.05, 1.35, 0.85, 1.1), verde, true]], 0.2); };
  const cipresso = function (verde) {
    return creaForma([[fusto(0.12, 0.2, 1.4), TRONCO],
      [blob(1, 0, 0, 4.7, 0, 0.9, 4.1, 0.9), verde, true],
      [blob(1, 0, 0, 7.0, 0, 0.6, 2.2, 0.6), tinta(verde, 0, 0.03), true]], 4.5);
  };
  const palma = function () {
    const parti = [[fusto(0.2, 0.3, 5.2), 0x6d5a45]];
    for (let i = 0; i < 9; i++) {
      const f = new THREE.ConeGeometry(0.32, 3.4, 3, 1, true);
      f.scale(1, 1, 0.3);
      f.translate(0, 1.7, 0);
      f.rotateZ(-(Math.PI / 2 - 0.35 + (i % 2) * 0.35));
      f.rotateY(i / 9 * Math.PI * 2);
      f.translate(0, 5.3, 0);
      parti.push([f, i % 3 === 0 ? 0x4b7a34 : 0x3f6e2c, true]);
    }
    return creaForma(parti);
  };
  return [tonda(0x3f6b2c), larga(0x557a32), tonda(0x486f2a), abete(0x2c4a2a), siepe(0x3e6a30),
    tonda(0x4a7a30), larga(0x5d8836), larga(0x3d6a2a), abete(0x2f5030), cipresso(0x2d4a2c), palma(), siepe(0x467a34)];
}
