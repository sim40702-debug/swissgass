// CITTA' LONTANE DI NOTTE: le sagome di lontano.js (un parallelepipedo per cella da 250 m) si riempiono di punti di luce.
// Proprietario: subagent 4. Niente oggetti in piu': e' un termine nello shader del materiale che c'e' gia'.
//
// Contro lo sfarfallio la griglia dei punti si allarga con la distanza (ogni punto copre sempre almeno qualche punto dello schermo)
// e quando nemmeno questo basta sfuma nella sua media.

import { uniformeScala, SCALA } from "./emissive_scala.js";
import * as THREE from "three";

export function accendiSagome(materiale) {
  if (!materiale || materiale.userData.luciNotte) return;
  materiale.userData.luciNotte = true;
  const prima = materiale.onBeforeCompile, chiave = Object.prototype.hasOwnProperty.call(materiale, "customProgramCacheKey") ? materiale.customProgramCacheKey : null;
  const uForza = uniformeScala("sagomaLontana"), colore = { value: new THREE.Color(SCALA.sagomaLontana.colore) };
  materiale.onBeforeCompile = function (shader, d) {
    if (prima) prima(shader, d);
    shader.uniforms.uSagLuce = uForza;
    shader.uniforms.uSagColore = colore;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vSagM;\nvarying vec3 vSagN;")
      .replace("#include <project_vertex>", `#include <project_vertex>
        #ifdef USE_INSTANCING
          vSagM = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
        #else
          vSagM = (modelMatrix * vec4(transformed, 1.0)).xyz;
        #endif
        vSagN = normal;`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        varying vec3 vSagM; varying vec3 vSagN; uniform float uSagLuce; uniform vec3 uSagColore;
        float sagH(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }`)
      .replace("#include <emissivemap_fragment>", `#include <emissivemap_fragment>
        if (uSagLuce > 0.001) {
          // sul tetto le luci delle vie, sui fianchi quelle delle finestre
          vec2 p = abs(vSagN.y) > 0.5 ? vSagM.xz : vec2(abs(vSagN.x) > 0.5 ? vSagM.z : vSagM.x, vSagM.y * 2.2);
          vec2 g = fwidth(p);
          float passo = exp2(ceil(log2(max(max(g.x, g.y) * 5.0, 14.0))));      // metri tra una luce e l'altra
          vec2 q = p / passo, c = floor(q);
          float h = sagH(c + 0.5);
          vec2 o = fract(q) - 0.5 - (vec2(sagH(c + 3.1), sagH(c + 7.7)) - 0.5) * 0.4;
          float largo = clamp(max(g.x, g.y) / passo * 1.2, 0.1, 0.35);
          float punto = smoothstep(largo, 0.0, length(o)) * step(0.45, h);
          totalEmissiveRadiance += mix(uSagColore, vec3(1.0, 0.95, 0.86), sagH(c + 1.3) * 0.7) * uSagLuce * punto * (0.5 + h);
        }`);
  };
  materiale.customProgramCacheKey = function () { return (chiave ? chiave.call(this) : "") + "|luci-sagome"; };
  materiale.needsUpdate = true;
}
