// NATURA - alberi lontani: una foto dell'albero vero per specie, da 8 lati, su un cartellone rivolto alla telecamera.
// Proprietario: subagent 8 (geometria della natura).
//
// Al caricamento cuociImpostor(disegnatore) disegna ogni specie (forma "ricco", senza luci) in un atlante: colore + trasparenza
// e normale. Lo shader ricostruisce la luce dalla normale: di giorno, al tramonto e con il sole dietro l'albero lontano prende la
// stessa luce di quello vicino. Costa 2 triangoli per albero. Tra due lati vicini si passa a puntini, senza scatti.

import * as THREE from "three";
import { dissolvi } from "./istanze_campo.js";
import { livelloPBR, alCambioLivello } from "./pbr_shader.js";
import { formaNatura, dimenticaForme } from "./natura_forme.js";
import { uniformiNatura, assicuraNatura, statoNatura, PRIMA_CORTECCIA } from "./natura_texture.js";
import { TRASLUCE, lucePiante, bordiMorbidi } from "./natura_materiale.js";

const LATI = 8, GRANDE = 512;
const CELLA = function () { return statoNatura.leggera ? 56 : 112; };      // punti per foto dell'albero
export const statoImpostor = { pronto: false, ms: 0 };
const uniformi = { tImpC: { value: null }, tImpN: { value: null }, uImp: { value: [] }, uCella: { value: 112 } };
let elenco = [];             // specie, una riga dell'atlante ciascuna

// Geometria: un quadrato; x = -1..1, y = 0..1. Lo mette in piedi lo shader
let GEOMETRIA = null;
export function formaCartellone() {
  if (GEOMETRIA) return GEOMETRIA;
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute([-1, 0, 0, 1, 0, 0, -1, 1, 0, 1, 1, 0], 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1], 3));
  g.setIndex([0, 1, 2, 2, 1, 3]);
  GEOMETRIA = g;
  return g;
}

// riga = specie dell'atlante per ogni codice (12 codici della tinta); misure = [mezza larghezza, altezza] di ogni riga
function preparaElenco(codici) {
  elenco = [...new Set(codici)];
  uniformi.uImp.value = codici.map(function (n) {
    const g = formaNatura(n, "ricco");
    g.computeBoundingBox();
    const p = g.attributes.position; let r = 0;
    for (let i = 0; i < p.count; i++) r = Math.max(r, Math.hypot(p.getX(i), p.getZ(i)));
    const alto = g.boundingBox.max.y;
    return new THREE.Vector4(r * 1.01, alto * 1.01, elenco.indexOf(n), 0);
  });
}

function bersaglio(w, h, mip) {
  const t = new THREE.WebGLRenderTarget(w, h, { count: 1, depthBuffer: !mip, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, type: THREE.UnsignedByteType });
  t.texture.anisotropy = 1;
  return t;
}

// Da chiamare a texture pronte (istanze_natura.js, che riceve il disegnatore). Rifarla e' lecito: riusa gli stessi uniform.
export function cuociImpostor(disegnatore) {
  if (elenco.length === 0) return;
  assicuraNatura();
  const t0 = performance.now(), cella = CELLA();
  uniformi.uCella.value = cella;
  const scena = new THREE.Scene(), camera = new THREE.OrthographicCamera(-1, 1, 1, 0, 0.1, 60);
  const mat = new THREE.ShaderMaterial({
    glslVersion: THREE.GLSL3, side: THREE.DoubleSide,
    uniforms: { tNatura: uniformiNatura.tNatura, uCosa: { value: 0 } },
    vertexShader: "in vec4 aNatura; out vec2 vUv; out vec3 vN; out float vL; flat out float vS; void main() { vUv = uv; vN = normal; vL = aNatura.z / 255.0; vS = aNatura.x; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
    // colore in radice quadrata (otto bit bastano) con dentro l'occlusione; normale nello spazio dell'albero, occlusione nel quarto canale
    fragmentShader: `precision highp sampler2DArray; uniform sampler2DArray tNatura; uniform float uCosa; in vec2 vUv; in vec3 vN; in float vL; flat in float vS; out vec4 esce;
      void main() {
        vec4 c = texture(tNatura, vec3(vUv, vS), -1.5);      // foglie piene come da vicino
        if (vS < ${PRIMA_CORTECCIA - 0.5} && c.a < 0.36) discard;
        esce = uCosa < 0.5 ? vec4(sqrt(c.rgb * (0.72 + 0.28 * vL) * (0.55 + 0.45 * vL)), 1.0) : vec4(normalize(vN) * 0.5 + 0.5, 1.0);
      }`
  });
  const copia = new THREE.ShaderMaterial({
    glslVersion: THREE.GLSL3, depthTest: false, depthWrite: false, uniforms: { t: { value: null }, uFondo: { value: new THREE.Vector3() } },
    vertexShader: "out vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }",
    // riduce di quattro volte; fuori dall'albero resta il colore medio (niente orlo nero nelle mipmap)
    fragmentShader: `uniform sampler2D t; uniform vec3 uFondo; in vec2 vUv; out vec4 esce;
      void main() { vec4 c = textureLod(t, vUv, ${Math.log2(GRANDE / cella).toFixed(2)}); vec4 g = textureLod(t, vUv, 5.0);
        vec3 f = g.a > 0.02 ? g.rgb / g.a : uFondo; vec2 b = min(vUv, 1.0 - vUv) * ${cella}.0; float orlo = step(1.0, min(b.x, b.y));
        esce = vec4(c.rgb + f * (1.0 - c.a), c.a * orlo); }`
  });
  const quadro = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), copia), scena2 = new THREE.Scene();
  quadro.frustumCulled = false;
  scena2.add(quadro);
  const prima = { bersaglio: disegnatore.getRenderTarget(), colore: disegnatore.getClearColor(new THREE.Color()).clone(), alfa: disegnatore.getClearAlpha(), auto: disegnatore.autoClear, tono: disegnatore.toneMapping, ombre: disegnatore.shadowMap.autoUpdate };
  disegnatore.toneMapping = THREE.NoToneMapping;
  disegnatore.shadowMap.autoUpdate = false;
  disegnatore.autoClear = false;
  const provvisorio = bersaglio(GRANDE, GRANDE, false);
  const finali = [bersaglio(cella * LATI, cella * elenco.length, true), bersaglio(cella * LATI, cella * elenco.length, true)];
  for (const f of finali) { f.texture.wrapS = f.texture.wrapT = THREE.ClampToEdgeWrapping; disegnatore.setRenderTarget(f); disegnatore.setClearColor(0x000000, 0); disegnatore.clear(); }
  elenco.forEach(function (nome, riga) {
    const forma = formaNatura(nome, "ricco"), mesh = new THREE.Mesh(forma, mat);
    mesh.frustumCulled = false;
    scena.add(mesh);
    const m = uniformi.uImp.value.find(function (v) { return v.z === riga; });
    camera.left = -m.x; camera.right = m.x; camera.top = m.y; camera.bottom = 0;
    camera.updateProjectionMatrix();
    for (let k = 0; k < LATI; k++) {
      const a = k / LATI * Math.PI * 2;
      camera.position.set(Math.sin(a) * 30, 0, Math.cos(a) * 30);
      camera.lookAt(0, 0, 0);
      for (let cosa = 0; cosa < 2; cosa++) {
        mat.uniforms.uCosa.value = cosa;
        disegnatore.setRenderTarget(provvisorio);
        disegnatore.setClearColor(0x000000, 0);
        disegnatore.clear();
        disegnatore.render(scena, camera);
        copia.uniforms.t.value = provvisorio.texture;
        copia.uniforms.uFondo.value.set(cosa ? 0.5 : 0.28, cosa ? 0.8 : 0.36, cosa ? 0.5 : 0.18);
        const f = finali[cosa];
        f.viewport.set(k * cella, riga * cella, cella, cella);
        f.scissor.set(k * cella, riga * cella, cella, cella);
        f.scissorTest = true;
        f.texture.generateMipmaps = riga === elenco.length - 1 && k === LATI - 1;
        disegnatore.setRenderTarget(f);
        disegnatore.render(scena2, camera);
      }
    }
    scena.remove(mesh);
  });
  for (const f of finali) { f.scissorTest = false; f.viewport.set(0, 0, f.width, f.height); f.scissor.set(0, 0, f.width, f.height); }
  if (uniformi.tImpC.value) { uniformi.vecchi.forEach(function (v) { v.dispose(); }); }
  uniformi.tImpC.value = finali[0].texture;
  uniformi.tImpN.value = finali[1].texture;
  uniformi.vecchi = finali;
  provvisorio.dispose(); mat.dispose(); copia.dispose(); quadro.geometry.dispose();
  disegnatore.setRenderTarget(prima.bersaglio);
  disegnatore.setClearColor(prima.colore, prima.alfa);
  disegnatore.autoClear = prima.auto;
  disegnatore.toneMapping = prima.tono;
  disegnatore.shadowMap.autoUpdate = prima.ombre;
  dimenticaForme();
  statoImpostor.pronto = true;
  statoImpostor.ms = Math.round(performance.now() - t0);
}

// Il materiale: "materiale" e' uno Standard gia' pronto (meteo compreso). Va chiamato per ULTIMO. Ritorna uLod (dissolvenza).
// codici = nome della specie per ogni codice scritto nel blu della tinta (blu + 2 x codice)
export function cartelloni(materiale, codici) {
  preparaElenco(codici);
  bordiMorbidi(materiale);
  const uLod = dissolvi(materiale);
  const precedente = materiale.onBeforeCompile, chiavePrec = materiale.customProgramCacheKey;
  materiale.onBeforeCompile = function (shader, disegnatore) {
    precedente(shader, disegnatore);
    Object.assign(shader.uniforms, { tImpC: uniformi.tImpC, tImpN: uniformi.tImpN, uImp: uniformi.uImp, uCella: uniformi.uCella });
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>
        uniform vec4 uImp[${codici.length}];
        varying vec2 vCella;
        flat varying vec4 vLati;       // lato A, lato B, quanto B, riga
        flat varying vec2 vGiro;       // coseno e seno del giro dell'albero`)
      .replace("#include <begin_vertex>", "vec3 transformed = vec3(0.0, position.y * uImp[int(instanceColor.b * 0.5)].y, 0.0);")
      .replace("#include <color_vertex>", "vColor = vec3(instanceColor.rg, mod(instanceColor.b, 2.0));")
      .replace("#include <project_vertex>", `
        vec4 datiI = uImp[int(instanceColor.b * 0.5)];
        vec3 radiceI = (modelMatrix * vec4(instanceMatrix[3].xyz, 1.0)).xyz;
        float scalaXI = length(instanceMatrix[0].xyz), scalaYI = length(instanceMatrix[1].xyz);
        vec2 giroI = normalize(instanceMatrix[0].xz);                  // asse x dell'albero visto dall'alto
        vGiro = vec2(giroI.x, -giroI.y);
        vec3 versoI = cameraPosition - (radiceI + vec3(0.0, datiI.y * scalaYI * 0.5, 0.0));
        float pianoI = max(length(versoI.xz), 0.01);
        vec2 dI = versoI.xz / pianoI;
        // angolo da cui si guarda, nello spazio dell'albero (0 = asse z)
        vec2 dA = vec2(dI.x * vGiro.x - dI.y * vGiro.y, dI.x * vGiro.y + dI.y * vGiro.x);
        float latoI = fract(atan(dA.x, dA.y) / 6.2831853 + 1.0) * ${LATI}.0;
        vLati = vec4(mod(floor(latoI), ${LATI}.0), mod(floor(latoI) + 1.0, ${LATI}.0), smoothstep(0.25, 0.75, fract(latoI)), datiI.z);
        vCella = vec2(position.x * 0.5 + 0.5, position.y);
        // dall'alto il cartellone si inclina verso chi guarda e si accorcia (si vede la chioma da sopra)
        float senI = clamp(versoI.y / length(versoI), -0.2, 0.95), cosI = sqrt(1.0 - senI * senI);
        vec3 destraI = vec3(dI.y, 0.0, -dI.x), suI = vec3(-dI.x * senI, cosI, -dI.y * senI);
        float altoI = datiI.y * scalaYI * (cosI + max(senI, 0.0) * 0.45);
        vec4 mvPosition = viewMatrix * vec4(radiceI + destraI * position.x * datiI.x * scalaXI + suI * position.y * altoI, 1.0);
        gl_Position = projectionMatrix * mvPosition;`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        uniform sampler2D tImpC;
        uniform sampler2D tImpN;
        uniform float uCella;
        varying vec2 vCella;
        flat varying vec4 vLati;
        flat varying vec2 vGiro;
        vec4 normaleI;
        float fogliaN = 1.0, luceN = 1.0;`)
      .replace("#include <color_fragment>", `
        {
          float nI = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy) + 17.0, vec2(0.06711056, 0.00583715))));
          vec2 pI = (vec2(nI < vLati.z ? vLati.y : vLati.x, vLati.w) + clamp(vCella, 0.004, 0.996)) / vec2(${LATI}.0, ${elenco.length}.0);
          vec2 gx = dFdx(vCella) / vec2(${LATI}.0, ${elenco.length}.0), gy = dFdy(vCella) / vec2(${LATI}.0, ${elenco.length}.0);
          vec4 cI = textureGrad(tImpC, pI, gx, gy);
          normaleI = textureGrad(tImpN, pI, gx, gy);
          float lvI = max(0.0, 0.5 * log2(max(dot(dFdx(vCella), dFdx(vCella)), dot(dFdy(vCella), dFdy(vCella))) * uCella * uCella));
          float aI = cI.a * (1.0 + lvI * 0.12);
          aI = clamp((aI - 0.4) / max(fwidth(vCella.y) * 3.0, 0.25) + 0.5, 0.0, 1.0);
          if (aI < 0.06) discard;
          diffuseColor.a = aI;
          // la tinta dell'albero, tranne sul tronco (poco verde)
          vec3 coI = cI.rgb * cI.rgb;
          float verdeI = smoothstep(1.0, 1.25, coI.g / max(coI.r, 0.001));
          diffuseColor.rgb *= coI * mix(vec3(1.0), vec3(0.95, 1.08, 1.02), verdeI) * mix(vec3(1.0), vColor, 0.25 + 0.75 * verdeI);
        }`)
      .replace("#include <normal_fragment_begin>", `
        float faceDirection = 1.0;
        vec3 nAlbero = normalize(normaleI.xyz * 2.0 - 1.0);
        vec3 normal = normalize((viewMatrix * vec4(nAlbero.x * vGiro.x + nAlbero.z * vGiro.y, nAlbero.y, -nAlbero.x * vGiro.y + nAlbero.z * vGiro.x, 0.0)).xyz);
        normal = normalize(normal + 0.35 * normalize(vViewPosition));   // meno contrasto fra cima e pancia: nel fitto la luce rimbalza
        vec3 nonPerturbedNormal = normal;`)
      .replace("#include <lights_fragment_begin>", lucePiante())
      .replace("#include <lights_fragment_maps>", "")
      .replace("#include <lights_fragment_end>", livelloPBR.valore > 0 ? TRASLUCE : "");
  };
  materiale.customProgramCacheKey = function () { return chiavePrec.call(this) + "|cartelloni" + elenco.length + "/" + codici.length + (livelloPBR.valore > 0 ? "" : "-0"); };
  alCambioLivello(function () { materiale.needsUpdate = true; });
  return uLod;
}
