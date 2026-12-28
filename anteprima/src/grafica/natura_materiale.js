// NATURA - il materiale di alberi, cespugli, felci ed erba: UNA superficie per foglie e corteccia (una chiamata di disegno
// per albero, non due). Proprietario: subagent 8 (geometria della natura).
//
// Foglie: colore e trasparenza dalla foto, normale della chioma piegata da quella delle foglie, luce che le attraversa
// quando il sole e' dietro. Bordi: alpha-to-coverage (li liscia l'MSAA della scena), niente trasparenza da ordinare.
// Vento: lo stesso di sempre (alberi.js), ma ogni vertice dice quanto si muove (aNatura.y) e le foglie tremano un po'.
// Il blu della tinta dell'istanza puo' contenere il codice della specie (lo mette alberi.js): qui si toglie.

import * as THREE from "three";
import { uniformiNatura, PRIMA_CORTECCIA } from "./natura_texture.js";
import { concatena, livelloPBR, alCambioLivello } from "./pbr_shader.js";
import { vista } from "./istanze_campo.js";

// Dove si guarda: serve al passaggio delle ombre, che ha una telecamera sua (quella del sole)
export const uVistaNatura = { value: vista };

const VENTO = `
      {
        vec2 radice = vec2(0.0);
        #ifdef USE_INSTANCING
          radice = instanceMatrix[3].xz;
        #endif
        float quantoV = aNatura.y / 255.0, fase = radice.x * 0.071 + radice.y * 0.053;
        float raffica = sin(uTempoVento * 0.6 + radice.x * 0.01) * 0.5 + 0.5;
        float onda = sin(uTempoVento * 1.7 + fase + position.y * 0.5) * (0.35 + raffica * 0.9);
        transformed.x += onda * quantoV * 0.13;
        transformed.z += cos(uTempoVento * 1.3 + fase) * (0.3 + raffica * 0.6) * quantoV * 0.1;
        if (aNatura.x < ${PRIMA_CORTECCIA}.0) {
          // le foglie: tremolio piu' rapido, sfasato da rametto a rametto
          float fF = aNatura.w * 0.0246 + fase * 3.0;
          transformed += vec3(sin(uTempoVento * 4.1 + fF), sin(uTempoVento * 5.3 + fF * 1.7), cos(uTempoVento * 4.7 + fF)) * uv.y * (0.008 + raffica * 0.022);
        }
      }`;

// Trasparenza: nelle mipmap le foglie sottili sbiadiscono e la chioma si svuoterebbe da lontano: la si rinforza
const ALFA = `
  float alfaNatura(float a, vec2 punti) {
    float lv = max(0.0, 0.5 * log2(max(dot(dFdx(punti), dFdx(punti)), dot(dFdy(punti), dFdy(punti)))));
    return a * (1.0 + lv * 0.24);
  }`;

// Luce che attraversa le foglie: il sole dietro la chioma la accende di giallo-verde. "luceN" = occlusione
export const TRASLUCE = `
      #if NUM_DIR_LIGHTS > 0
      if (fogliaN > 0.5) {
        vec3 versoSole = directionalLights[0].direction;
        float dietro = max(dot(normal, -versoSole), 0.0) * 0.36 + 0.07 + pow(max(dot(normalize(vViewPosition), -versoSole), 0.0), 4.0) * 0.75;
        reflectedLight.directDiffuse += mix(directionalLights[0].color, directLight.color, 0.45) * diffuseColor.rgb * vec3(1.3, 1.22, 0.45) * dietro * luceN * RECIPROCAL_PI;
      }
      #endif`;

// Bordi con alpha-to-coverage. La trasparenza serve solo a scegliere i campioni dell'MSAA: nel quadro deve restare 1 (in qualita'
// Bassa si disegna sullo schermo e dietro si vedrebbe la pagina), quindi il canale alfa non si scrive. Resta un oggetto opaco.
export function bordiMorbidi(m) {
  m.alphaToCoverage = true;
  m.blending = THREE.CustomBlending;
  m.blendSrc = THREE.OneFactor; m.blendDst = THREE.ZeroFactor;
  m.blendSrcAlpha = THREE.ZeroFactor; m.blendDstAlpha = THREE.OneFactor;
}

// Luce delle foglie: come quella di three.js, senza cio' che su una foglia non si vede e costa a ogni strato della chioma: i riflessi
// dei fari e il riflesso speculare del cielo. Sole con ombra e riflesso (in Bassa solo la parte diffusa), fari spenti saltati.
export const lucePiante = function () {
  const piena = livelloPBR.valore > 0;
  return `
      vec3 geometryPosition = -vViewPosition;
      vec3 geometryNormal = normal;
      vec3 geometryViewDir = normalize(vViewPosition);
      vec3 geometryClearcoatNormal = vec3(0.0);
      IncidentLight directLight;
      #if NUM_POINT_LIGHTS > 0
      PointLight pointLight;
      #pragma unroll_loop_start
      for (int i = 0; i < NUM_POINT_LIGHTS; i ++) {
        pointLight = pointLights[ i ];
        if (pointLight.color.r + pointLight.color.g > 0.0) {
          getPointLightInfo(pointLight, geometryPosition, directLight);
          reflectedLight.directDiffuse += max(dot(normal, directLight.direction), 0.0) * directLight.color * BRDF_Lambert(material.diffuseColor);
        }
      }
      #pragma unroll_loop_end
      #endif
      #if NUM_SPOT_LIGHTS > 0
      SpotLight spotLight;
      #pragma unroll_loop_start
      for (int i = 0; i < NUM_SPOT_LIGHTS; i ++) {
        spotLight = spotLights[ i ];
        if (spotLight.color.r + spotLight.color.g > 0.0) {
          getSpotLightInfo(spotLight, geometryPosition, directLight);
          reflectedLight.directDiffuse += max(dot(normal, directLight.direction), 0.0) * directLight.color * BRDF_Lambert(material.diffuseColor);
        }
      }
      #pragma unroll_loop_end
      #endif
      #if NUM_DIR_LIGHTS > 0
        getDirectionalLightInfo(directionalLights[0], directLight);
        ${piena ? `
        #if defined(USE_SHADOWMAP) && NUM_DIR_LIGHT_SHADOWS > 0
          if (receiveShadow) directLight.color *= getShadow(directionalShadowMap[0], directionalLightShadows[0].shadowMapSize, directionalLightShadows[0].shadowIntensity, directionalLightShadows[0].shadowBias, directionalLightShadows[0].shadowRadius, vDirectionalShadowCoord[0]);
        #endif
        RE_Direct(directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight);` : `
        reflectedLight.directDiffuse += max(dot(normal, directLight.direction), 0.0) * directLight.color * BRDF_Lambert(material.diffuseColor);`}
      #endif
      vec3 irradiance = getAmbientLightIrradiance(ambientLightColor);
      #if NUM_HEMI_LIGHTS > 0
        irradiance += getHemisphereLightIrradiance(hemisphereLights[0], normal);
      #endif
      #ifdef USE_ENVMAP
        irradiance += getIBLIrradiance(normal);
      #endif
      reflectedLight.indirectDiffuse += irradiance * BRDF_Lambert(material.diffuseColor);`;
};

// opzioni: mescola (GLSL dopo il colore: l'erba ci mette il colore del terreno), vento, normali (false = una lettura in meno)
export function materialeNatura(tempo, opzioni) {
  const o = Object.assign({ mescola: "", nome: "", vento: VENTO, testaV: "", vertice: "", testaF: "", normali: true }, opzioni);
  const m = new THREE.MeshStandardMaterial({ roughness: 0.78, metalness: 0, side: THREE.DoubleSide });
  bordiMorbidi(m);
  m.name = "natura" + o.nome;
  const piena = function () { return o.normali && livelloPBR.valore > 0; };        // in Bassa niente normali delle foglie: una lettura in meno
  alCambioLivello(function () { m.needsUpdate = true; });
  concatena(m, function () { return "|natura" + o.nome + (piena() ? "" : "-") + (livelloPBR.valore > 0 ? "" : "0"); }, function (shader) {
    Object.assign(shader.uniforms, { uTempoVento: tempo, tNatura: uniformiNatura.tNatura, tNaturaN: uniformiNatura.tNaturaN }, o.uniformi);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>
        attribute vec4 aNatura;
        uniform float uTempoVento;
        varying vec2 vUvN;
        varying float vLuceN;
        flat varying float vStrato;${o.testaV}`)
      .replace("#include <begin_vertex>", "#include <begin_vertex>\n      vUvN = uv; vStrato = aNatura.x; vLuceN = aNatura.z / 255.0;" + o.vento + o.vertice)
      .replace("#include <color_vertex>", `#include <color_vertex>
        #ifdef USE_INSTANCING_COLOR
          vColor.b *= mod(instanceColor.b, 2.0) / max(instanceColor.b, 0.001);
        #endif`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        uniform highp sampler2DArray tNatura;
        uniform mediump sampler2DArray tNaturaN;
        varying vec2 vUvN;
        varying float vLuceN;
        flat varying float vStrato;
        float fogliaN, luceN;${ALFA}${o.testaF}`)
      .replace("#include <color_fragment>", `
        fogliaN = vStrato < ${PRIMA_CORTECCIA - 0.5} ? 1.0 : 0.0;
        luceN = vLuceN;
        {
          vec4 cN = texture(tNatura, vec3(vUvN, vStrato));
          if (fogliaN > 0.5) {
            float aN = alfaNatura(cN.a, vUvN * vec2(textureSize(tNatura, 0).xy));
            // le carte viste di taglio sarebbero strisce: si assottigliano fino a sparire
            vec3 facciaN = cross(dFdx(vViewPosition), dFdy(vViewPosition));
            float taglioN = abs(dot(facciaN, normalize(vViewPosition))) / max(length(facciaN), 1e-12);
            aN *= smoothstep(0.06, 0.36, taglioN);
            aN = clamp((aN - 0.42) / max(fwidth(aN), 0.05) + 0.5, 0.0, 1.0);
            if (aN < 0.06) discard;
            cN.rgb *= vec3(0.95, 1.08, 1.02);       // le foto sono di fine estate: un filo piu' verdi
            diffuseColor.a = aN;
            #ifdef USE_COLOR
              cN.rgb *= vColor;
            #endif
          } else {
            #ifdef USE_COLOR
              cN.rgb *= mix(1.0, dot(vColor, vec3(0.333)), 0.6);        // la corteccia non prende il verde della chioma
            #endif
          }
          diffuseColor.rgb *= cN.rgb * (0.72 + 0.28 * luceN);
          ${o.mescola}
        }`)
      // le due facce di una foglia prendono la stessa luce (quella della chioma)
      .replace("#include <normal_fragment_begin>", `#include <normal_fragment_begin>
        normal = normalize(vNormal);
        nonPerturbedNormal = normal;`)
      .replace("#include <normal_fragment_maps>", !piena() ? "" : `#include <normal_fragment_maps>
        {
          vec2 pN = texture(tNaturaN, vec3(vUvN, vStrato)).rg * 2.0 - 1.0;
          vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition);
          vec2 ux = dFdx(vUvN), uy = dFdy(vUvN);
          vec3 r1 = cross(sy, normal), r2 = cross(normal, sx);
          vec3 tN3 = r1 * ux.x + r2 * uy.x, bN3 = r1 * ux.y + r2 * uy.y;
          float sc = inversesqrt(max(max(dot(tN3, tN3), dot(bN3, bN3)), 1e-20));
          normal = normalize(normal + (tN3 * pN.x + bN3 * pN.y) * sc * (fogliaN > 0.5 ? 0.62 : 1.1));
        }`)
      .replace("#include <roughnessmap_fragment>", `#include <roughnessmap_fragment>
        if (fogliaN < 0.5) roughnessFactor = 0.95;`)
      .replace("#include <lights_fragment_end>", livelloPBR.valore > 0 ? TRASLUCE : "")      // in Bassa niente controluce
      .replace("#include <lights_fragment_begin>", lucePiante())
      .replace("#include <lights_fragment_maps>", "")
      // ombra letta una volta sola, non sfumata (17 letture): tra le foglie non si nota e la chioma costa un terzo in meno
      .replace("#include <shadowmap_pars_fragment>", "#undef SHADOWMAP_TYPE_PCF_SOFT\n#undef SHADOWMAP_TYPE_PCF\n#include <shadowmap_pars_fragment>")
      .replace("#include <aomap_fragment>", `#include <aomap_fragment>
        reflectedLight.indirectDiffuse *= 0.42 + 0.58 * luceN;
        reflectedLight.directDiffuse *= 0.45 + 0.55 * luceN;
        reflectedLight.directSpecular *= luceN * (fogliaN > 0.5 ? 0.35 : 1.0);`);
  });
  return m;
}

// Ombre: foglie traforate, e solo le istanze del livello giusto (uLod dello stesso livello del campo)
export function ombraNatura(tempo, uLod) {
  const m = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.DoubleSide });
  m.name = "natura-ombra";
  concatena(m, function () { return "|natura-ombra"; }, function (shader) {
    Object.assign(shader.uniforms, { uTempoVento: tempo, tNatura: uniformiNatura.tNatura, uLod: uLod, uVistaN: uVistaNatura });
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute vec4 aNatura;\nuniform float uTempoVento;\nuniform vec4 uLod;\nuniform vec3 uVistaN;\nvarying vec2 vUvN;\nflat varying float vStrato;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\n      vUvN = uv; vStrato = aNatura.x;" + VENTO)
      .replace("#include <project_vertex>", `#include <project_vertex>
        #ifdef USE_INSTANCING
        {
          float dLod = distance((modelMatrix * vec4(instanceMatrix[3].xyz, 1.0)).xz, uVistaN.xz);
          if (dLod < (uLod.x + uLod.y) * 0.5 || dLod >= (uLod.z + uLod.w) * 0.5) gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        }
        #endif`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nuniform highp sampler2DArray tNatura;\nvarying vec2 vUvN;\nflat varying float vStrato;")
      .replace("#include <alphatest_fragment>", `if (vStrato < ${PRIMA_CORTECCIA - 0.5} && textureLod(tNatura, vec3(vUvN, vStrato), 2.0).a < 0.4) discard;`);
  });
  return m;
}
