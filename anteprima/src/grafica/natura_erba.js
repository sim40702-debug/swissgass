// NATURA - forme dell'erba, delle erbe alte con i fiori e delle felci. Proprietario: subagent 8 (geometria della natura).
// Stessi vertici e stesso materiale degli alberi (natura_materiale.js). Le usa erba.js con i campi di istanze.
//
// Il colore si fonde col terreno: alla base il filo prende la tinta del prato sotto (uniforme verdeTerra) e la normale guarda
// in alto come quella del terreno, quindi luce e ombra sono le stesse del prato: niente ciuffi neri ne' fluorescenti.

import * as THREE from "three";
import { STRATO } from "./natura_texture.js";
import { casualeNatura } from "./natura_forme.js";
import { vista } from "./istanze_campo.js";
import { materialeNatura } from "./natura_materiale.js";

// carte = [{ strato, x, z, giro, largo, alto, fuori (inclinazione), u0, u1, tagli }]
function mazzo(carte) {
  const p = [], n = [], uv = [], d = [], ind = [];
  for (const c of carte) {
    const co = Math.cos(c.giro), si = Math.sin(c.giro), tagli = c.tagli || 1, base = p.length / 3;
    for (let k = 0; k <= tagli; k++) {
      const v = k / tagli, fuori = c.fuori * Math.pow(v, 1.6), y = c.alto * v * (1 - 0.35 * Math.abs(c.fuori) / c.alto * v);
      for (const lato of [-1, 1]) {
        const x = lato * c.largo / 2;
        p.push(c.x + co * x + si * fuori, y, c.z - si * x + co * fuori);
        // quasi verso l'alto, appena aperta: il ciuffo ha un po' di volume
        const nx = co * lato * 0.22 + si * 0.25, nz = -si * lato * 0.22 + co * 0.25, l = Math.hypot(nx, 1, nz);
        n.push(nx / l, 1 / l, nz / l);
        uv.push(lato < 0 ? c.u0 || 0 : (c.u1 === undefined ? 1 : c.u1), v);
        d.push(c.strato, Math.round(255 * v * v), Math.round(255 * (0.62 + 0.38 * Math.min(1, v * 1.6))), Math.round(c.giro * 40) & 255);
      }
      if (k < tagli) { const i = base + k * 2; ind.push(i, i + 1, i + 2, i + 2, i + 1, i + 3); }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(n, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute("aNatura", new THREE.BufferAttribute(new Uint8Array(d), 4));
  g.setIndex(ind);
  return g;
}

// Ciuffo di prato: "vicino" cinque carte piegate, "lontano" due incrociate e piu' larghe
export function formaErba(lontano) {
  const r = casualeNatura(71), c = [];
  if (lontano) for (let k = 0; k < 2; k++) c.push({ strato: STRATO.erba, x: 0, z: 0, giro: k * 1.6 + 0.3, largo: 1.15, alto: 0.42, fuori: 0 });
  else for (let k = 0; k < 5; k++) c.push({ strato: STRATO.erba, x: (r() - 0.5) * 0.45, z: (r() - 0.5) * 0.45, giro: k * 1.257 + r() * 0.5, largo: 0.62 + r() * 0.25, alto: 0.3 + r() * 0.16, fuori: 0.08 + r() * 0.16, tagli: 2, u0: k % 2, u1: 1 - k % 2 });
  return mazzo(c);
}
// Erbe alte con spighe e fiori
export function formaPrato() {
  const r = casualeNatura(83), c = [];
  for (let k = 0; k < 3; k++) c.push({ strato: STRATO.prato, x: (r() - 0.5) * 0.3, z: (r() - 0.5) * 0.3, giro: k * 1.05 + r() * 0.3, largo: 0.8, alto: 0.6 + r() * 0.16, fuori: 0.05 + r() * 0.1, tagli: 2, u0: k % 2, u1: 1 - k % 2 });
  return mazzo(c);
}
// Felce: fronde ad arco attorno a un punto (quattro fronde diverse nello strato)
export function formaFelce(lontano) {
  const r = casualeNatura(97), c = [], n = lontano ? 6 : 11;
  for (let k = 0; k < n; k++) {
    const f = k % 4, alto = 0.62 + r() * 0.24;
    c.push({ strato: STRATO.felci, x: 0, z: 0, giro: k / n * 6.283 + r() * 0.35, largo: 0.21 * (lontano ? 1.4 : 1), alto: alto, fuori: 0.42 + r() * 0.22, tagli: lontano ? 2 : 3, u0: f / 4, u1: (f + 1) / 4 });
  }
  return mazzo(c);
}

// Le celle si disegnano dalla piu' vicina: l'erba dietro si scarta con la profondita' (in un prato i ciuffi si coprono piu' volte)
export function celleVicinePrima(campo) {
  const scegli = campo.seleziona;
  campo.seleziona = function () {
    const e = [...campo.celle.entries()];
    e.sort(function (a, b) { return Math.hypot(a[1].x - vista.x, a[1].z - vista.z) - Math.hypot(b[1].x - vista.x, b[1].z - vista.z); });
    campo.celle.clear();
    for (const [k, c] of e) campo.celle.set(k, c);
    scegli();
  };
  return campo;
}

const VENTO_ERBA = `
      {
        vec2 radice = vec2(0.0);
        #ifdef USE_INSTANCING
          radice = instanceMatrix[3].xz;
        #endif
        float punta = aNatura.y / 255.0;
        float raffica = sin(uTempoVento * 0.6 + radice.x * 0.02) * 0.5 + 0.5;
        float onda = sin(uTempoVento * 2.4 + radice.x * 0.9 + radice.y * 0.7 + aNatura.w * 0.0246) * (0.25 + raffica * 0.6);
        transformed.x += onda * punta * 0.11;
        transformed.z += cos(uTempoVento * 2.0 + radice.y * 0.8) * (0.15 + raffica * 0.35) * punta * 0.09;
      }`;

// Tinta del prato in lineare: la scrive erba.js secondo ora e stagione se serve; di serie il verde medio delle foto aeree
export const verdeTerra = { value: new THREE.Color(0.115, 0.165, 0.065) };

export function materialeErba(tempo) {
  return materialeNatura(tempo, {
    nome: "-erba", normali: false, vento: VENTO_ERBA, uniformi: { uVerdeTerra: verdeTerra }, testaF: "\n        uniform vec3 uVerdeTerra;",
    // piede = colore del prato (con la tinta dell'istanza), punta = colore del filo
    mescola: `{
            vec3 terraN = uVerdeTerra;
            #ifdef USE_COLOR
              terraN *= vColor;
            #endif
            diffuseColor.rgb = mix(terraN, diffuseColor.rgb, 0.3 + 0.55 * smoothstep(0.0, 0.7, vUvN.y));
          }`
  });
}
