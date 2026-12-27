// SEMAFORI ACCESI: tre lenti con una sola accesa, e finestrini illuminati di treni e cabine. Proprietario: subagent 4.
//
// Il colore acceso lo sceglie lo shader dalla posizione, dall'orientamento e dal tempo: le strade che si incrociano hanno la fase
// opposta. E' solo disegno: nel gioco i semafori non hanno regole ne' traffico.

import * as THREE from "three";
import { uniformeScala, collegaEmissivo } from "./emissive_scala.js";

const LENTI = [[1.0, 0.045, 0.02], [1.0, 0.5, 0.03], [0.05, 0.85, 0.32]];      // rosso, giallo, verde (lineari)
const CICLO = 46;                                                              // secondi: verde 19, giallo 3, rosso 24

// Tre dischi (rosso in alto) rivolti a -z; quota = altezza del rosso, passo = distanza tra le lenti
export function formaLuciSemaforo(quota, passo, raggio, z) {
  const pos = [], col = [], quale = [], ind = [], lati = 12;
  for (let k = 0; k < 3; k++) {
    const base = pos.length / 3, y = quota - k * passo;
    for (let i = 0; i <= lati; i++) {
      const a = i / lati * Math.PI * 2, r = i === lati ? 0 : raggio;           // l'ultimo punto e' il centro
      pos.push(Math.cos(a) * r, y + Math.sin(a) * r, z);
      col.push(...LENTI[k]);
      quale.push(k);
      if (i < lati) ind.push(base + lati, base + (i + 1) % lati, base + i);    // la faccia guarda -z
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
  g.setAttribute("lente", new THREE.Float32BufferAttribute(quale, 1));
  g.setIndex(ind);
  return g;
}

export function materialeLuciSemaforo(ambiente) {
  const m = new THREE.MeshBasicMaterial({ vertexColors: true });
  const uLuce = uniformeScala("semaforo");
  m.onBeforeCompile = function (shader) {
    shader.uniforms.uSemLuce = uLuce;
    shader.uniforms.uSemTempo = ambiente.uniformi.tempo;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute float lente;\nuniform float uSemTempo;\nuniform float uSemLuce;\nvarying float vSemLuce;")
      .replace("#include <begin_vertex>", `#include <begin_vertex>
        {
          #ifdef USE_INSTANCING
            vec3 cS = instanceMatrix[3].xyz; vec2 dS = instanceMatrix[2].xz;
          #else
            vec3 cS = vec3(0.0); vec2 dS = vec2(0.0, 1.0);
          #endif
          // stesso incrocio (entro 60 m) = stesso orologio; strade di traverso = mezzo ciclo dopo
          vec2 kS = floor(cS.xz / 60.0 + 0.5);
          float fase = fract(sin(dot(kS, vec2(12.9898, 78.233))) * 43758.5453) + (abs(dS.x) > abs(dS.y) ? 0.5 : 0.0);
          float t = fract(uSemTempo / ${CICLO.toFixed(1)} + fase) * ${CICLO.toFixed(1)};
          float accesa = t < 19.0 ? 2.0 : (t < 22.0 ? 1.0 : 0.0);
          vSemLuce = abs(lente - accesa) < 0.5 ? uSemLuce : 0.0;
        }`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float vSemLuce;")
      .replace("#include <color_fragment>", "#include <color_fragment>\n diffuseColor.rgb = diffuseColor.rgb * vSemLuce + vColor * 0.035 + 0.006;");
  };
  m.customProgramCacheKey = function () { return "luci-semaforo"; };
  return m;
}

// Vetture e cabine fatte con una scatola: una fascia di finestrini accesi sui fianchi.
// y0, y1 = altezza della fascia in metri dal centro; passo = larghezza di un finestrino (0 = vetro unico)
export function accendiFinestrini(materiale, y0, y1, passo) {
  collegaEmissivo(materiale, "finestrinoTreno");
  materiale.onBeforeCompile = function (shader) {
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vFinP;\nvarying vec3 vFinN;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvFinP = position;\nvFinN = normal;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vFinP;\nvarying vec3 vFinN;")
      .replace("#include <emissivemap_fragment>", `
        float lungoF = abs(vFinN.x) > 0.5 ? vFinP.z : vFinP.x;
        float vetroF = step(${y0.toFixed(2)}, vFinP.y) * step(vFinP.y, ${y1.toFixed(2)}) * step(abs(vFinN.y), 0.5);
        ${passo > 0 ? `vetroF *= step(0.14, fract(lungoF / ${passo.toFixed(2)} + 0.5));` : ""}
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.05, 0.06, 0.07), vetroF);
        totalEmissiveRadiance *= vetroF;`);
  };
  materiale.customProgramCacheKey = function () { return "finestrini" + y0 + "," + y1 + "," + passo; };
  return materiale;
}
