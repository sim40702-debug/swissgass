// Passaggi a schermo intero per la catena di post-elaborazione (un triangolo che copre lo schermo).
// Lo usano postprocesso.js e i moduli bagliore.js, volumetrica.js, riflessi_planari.js. Proprietario: coordinatore.

import * as THREE from "three";

export const VERTICE_SCHERMO = `
  varying vec2 vUv;
  void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;

// Funzioni GLSL comuni sulla profondita'. uNearFar = (near, far) della telecamera.
//  distanzaVista(d): da profondita' grezza (0-1) a metri davanti alla telecamera (positivi).
export const GLSL_PROFONDITA = `
  float distanzaVista(float d, vec2 nearFar) {
    return (nearFar.x * nearFar.y) / (nearFar.y - (nearFar.y - nearFar.x) * d);
  }`;

export function materialeSchermo(frammento, uniformi, opzioni) {
  return new THREE.ShaderMaterial(Object.assign({
    uniforms: uniformi, vertexShader: VERTICE_SCHERMO, fragmentShader: frammento,
    depthTest: false, depthWrite: false, toneMapped: false
  }, opzioni || {}));
}

export function creaSchermo(disegnatore) {
  const geometria = new THREE.BufferGeometry();
  geometria.setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3));
  geometria.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 2, 0, 0, 2], 2));
  const triangolo = new THREE.Mesh(geometria, null);
  triangolo.frustumCulled = false;
  const scena = new THREE.Scene();
  scena.add(triangolo);
  const telecamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  return {
    // Disegna "materiale" su tutto il bersaglio (null = schermo)
    passaggio: function (materiale, bersaglio) {
      triangolo.material = materiale;
      disegnatore.setRenderTarget(bersaglio);
      disegnatore.render(scena, telecamera);
    }
  };
}

// Opzioni per un bersaglio HDR senza profondita' (mezza precisione, filtro lineare)
export const OPZIONI_HDR = { type: THREE.HalfFloatType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, depthBuffer: false };
