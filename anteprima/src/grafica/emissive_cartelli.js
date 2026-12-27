// CARTELLI STRADALI: pellicola retroriflettente. Con il faro addosso il cartello rimanda la luce verso chi guida e il disegno
// si legge da lontano, senza diventare una lampada (resta sotto la soglia del bagliore). Proprietario: subagent 4.

import { comuni } from "./emissive_chiazze.js";

const MASSIMO = 0.5;      // luminanza massima del bianco (scena): a schermo 1.3 di notte

// grigio: per il retro del cartello (lamiera): il colore del disegno si butta, resta la sagoma. Non riflette il faro.
export function pellicola(materiale, grigio) {
  const prima = materiale.onBeforeCompile;
  materiale.onBeforeCompile = function (shader, d) {
    if (prima) prima(shader, d);
    if (grigio !== undefined) {
      shader.fragmentShader = shader.fragmentShader.replace("#include <map_fragment>", `
        #ifdef USE_MAP
          diffuseColor.a *= texture2D(map, vMapUv).a;
        #endif`);
      return;
    }
    Object.assign(shader.uniforms, { uChFaroPos: comuni.uChFaroPos, uChFaroDir: comuni.uChFaroDir, uChFaro: comuni.uChFaro, uChFaroCono: comuni.uChFaroCono });
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vPelM;")
      .replace("#include <project_vertex>", `#include <project_vertex>
        #ifdef USE_INSTANCING
          vPelM = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
        #else
          vPelM = (modelMatrix * vec4(transformed, 1.0)).xyz;
        #endif`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vPelM;\nuniform vec3 uChFaroPos; uniform vec3 uChFaroDir; uniform vec4 uChFaro; uniform vec3 uChFaroCono;")
      .replace("#include <emissivemap_fragment>", `#include <emissivemap_fragment>
        if (uChFaro.r > 0.5) {
          vec3 vP = vPelM - uChFaroPos;
          float dP = max(length(vP), 1.0);
          // il fascio vero e' piu' largo ai bordi (luce diffusa della parabola): i cartelli stanno a lato della strada
          float cP = smoothstep(uChFaroCono.x - 0.05, uChFaroCono.y, dot(vP, uChFaroDir) / dP);
          vec3 eP = uChFaro.rgb * cP * pow(dP, -uChFaroCono.z) * 0.6;
          totalEmissiveRadiance += diffuseColor.rgb * eP / (1.0 + eP / ${MASSIMO.toFixed(2)});
        }`);
  };
  const chiave = "|pellicola" + (grigio !== undefined ? "Retro" : "");
  materiale.customProgramCacheKey = function () { return chiave; };
  if (grigio !== undefined) materiale.color.set(grigio);
  return materiale;
}
