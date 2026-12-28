// Acqua: materiale con onde (mappa delle normali disegnata dal codice, che scorre) e riflessi del cielo.
// Lo stesso materiale serve per il lago, i fiumi e gli stagni.
// Dalla qualita' Media le superfici piane (lago, bacini) riflettono anche la scena: grafica/riflessi_*.js.

import * as THREE from "three";
import { agganciaRiflesso } from "./grafica/riflessi_glsl.js";
import { GLSL_RIVA, uniformiRiva } from "./grafica/riflessi_riva.js";

// Mappa delle normali che si ripete senza giunture: somma di onde con frequenze intere
function texturaOnde(lato) {
  const c = document.createElement("canvas");
  c.width = c.height = lato;
  const g = c.getContext("2d");
  const imm = g.createImageData(lato, lato);
  const onde = [];
  let s = 31337;
  const r = function () { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  for (let i = 0; i < 14; i++) {
    const kx = Math.floor(r() * 9) - 4, ky = Math.floor(r() * 9) - 4;
    if (kx === 0 && ky === 0) { i--; continue; }
    onde.push({ kx: kx, ky: ky, a: 1 / (1 + Math.hypot(kx, ky) * 0.9), f: r() * 6.28 });
  }
  for (let y = 0; y < lato; y++) {
    for (let x = 0; x < lato; x++) {
      let dx = 0, dy = 0;
      for (const o of onde) {
        const fase = (o.kx * x + o.ky * y) / lato * 6.2832 + o.f;
        const d = Math.cos(fase) * o.a;
        dx += d * o.kx;
        dy += d * o.ky;
      }
      const nx = -dx * 0.16, ny = -dy * 0.16;
      const l = Math.sqrt(nx * nx + ny * ny + 1);
      const k = (y * lato + x) * 4;
      imm.data[k] = Math.round((nx / l * 0.5 + 0.5) * 255);
      imm.data[k + 1] = Math.round((ny / l * 0.5 + 0.5) * 255);
      imm.data[k + 2] = Math.round((1 / l * 0.5 + 0.5) * 255);
      imm.data[k + 3] = 255;
    }
  }
  g.putImageData(imm, 0, 0);
  const t = new THREE.CanvasTexture(c);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.anisotropy = 8;
  return t;
}

let NORMALI = null;

// Riflesso planare dell'acqua (grafica/riflessi_glsl.js). Fresnel e' quello di three.js (F0 = 0,04, quasi quello dell'acqua).
//  - larghezza: vicino il riflesso e' nitido e lo muovono le onde; lontano le onde sono piu' piccole di un punto dello
//    schermo e al loro posto il riflesso si allarga (soprattutto in verticale, come sull'acqua vera)
//  - dopo: dove riflette tanto l'acqua non e' piu' trasparente (di striscio non si vede il fondo)
//  - prima: acqua calma. Con uno specchio vero le onde di prima (alte e tutte uguali) spezzavano l'immagine: qui sono piu'
//    basse, con chiazze di vento e chiazze quasi ferme (centinaia di metri) e un'increspatura fine vicino. Il colore proprio
//    dell'acqua e' piu' scuro, perche' la luce che si vede sull'acqua e' soprattutto riflessa
//  - riva (solo il lago, grafica/riflessi_riva.js): maschera morbida 0-1. Da terra verso l'acqua: niente (si vede la ghiaia del
//    terreno), un filo di schiuma che va e viene, acqua bassa trasparente, acqua aperta. Gli scalini del terreno (da 4 m) restano fuori
const RIFLESSO = {
  testa: GLSL_RIVA + `
  float acquaR = 1.0;`,
  uniformi: uniformiRiva,
  prima: `
  float rivaR = rivaAcqua(-vViewPosition * mat3(viewMatrix));
  {
    // il contorno segue anche un disegno piu' fine (sassi, piccole lingue d'acqua) e il respiro lento delle onde
    float rotto = texture2D(normalMap, vMondoXZ * 0.045).x * 0.6 + texture2D(normalMap, vMondoXZ * 0.21).y * 0.4 - 0.5;
    float m = rivaR + (rotto * 0.16 + sin(uTempoOnde * 0.7 + vMondoXZ.x * 0.05 + vMondoXZ.y * 0.07) * 0.008) * (1.0 - smoothstep(0.93, 1.0, rivaR));
    acquaR = smoothstep(0.735, 0.765, m);
    float vento = smoothstep(0.3, 0.75, texture2D(normalMap, vMondoXZ * 0.0019 + 0.31).x * 0.6 + texture2D(normalMap, vMondoXZ * 0.0083).y * 0.4);
    vec2 fine = (texture2D(normalMap, vMondoXZ * uScalaOnde * 6.7 + uTempoOnde * uVelocita * vec2(-1.9, 1.3)).xy * 2.0 - 1.0) * (1.0 - smoothstep(12.0, 70.0, length(vViewPosition)));
    normal = normalize(mix(nonPerturbedNormal, normal, mix(0.13, 0.4, vento) * acquaR) + (viewMatrix * vec4(fine.x, 0.0, fine.y, 0.0)).xyz * mix(0.012, 0.05, vento) * acquaR);
    diffuseColor.rgb *= vec3(0.34, 0.42, 0.42);
    if (rivaR < 0.999) {
      float bassa = 1.0 - smoothstep(0.75, 0.985, m);
      diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.055, 0.085, 0.07), bassa);        // acqua bassa: verde sporco e trasparente
      diffuseColor.a *= mix(1.0, 0.45, bassa);
      float schiuma = smoothstep(0.735, 0.75, m) * (1.0 - smoothstep(0.75, 0.785, m)) * smoothstep(0.42, 0.6, texture2D(normalMap, vMondoXZ * 0.33 + uTempoOnde * 0.01).x);
      diffuseColor = mix(diffuseColor, vec4(0.55, 0.57, 0.56, 0.75), schiuma * 0.6);
      // prima dell'acqua il foglio sparisce: la ghiaia bagnata e' del terreno
      diffuseColor.a *= acquaR;
      roughnessFactor = mix(0.5, roughnessFactor, acquaR);
    }
  }`,
  larghezza: "mix(material.roughness * material.roughness, mix(0.006, 0.05, smoothstep(15.0, 500.0, length(vViewPosition))), acquaR)",
  dopo: `
          float fresnelR = pow(1.0 - saturate(dot(geometryNormal, geometryViewDir)), 5.0);
          diffuseColor.a = mix(diffuseColor.a, 1.0, fresnelR * acquaR);`
};

// opzioni: colore, opacita', scala (metri per ripetizione della mappa), velocita'
export function creaMaterialeAcqua(ambiente, opzioni) {
  const o = Object.assign({ colore: 0x2a6489, opacita: 1, scala: 18, velocita: 0.02 }, opzioni || {});
  if (!NORMALI) NORMALI = texturaOnde(256);
  const normali = NORMALI.clone();
  normali.needsUpdate = true;
  const m = new THREE.MeshStandardMaterial({
    color: o.colore, roughness: 0.06, metalness: 0.0, normalMap: normali, normalScale: new THREE.Vector2(0.55, 0.55),
    transparent: o.opacita < 1, opacity: o.opacita, envMapIntensity: 1.6,
    polygonOffset: true, polygonOffsetFactor: o.polygonOffset !== undefined ? o.polygonOffset : -1, polygonOffsetUnits: -1, side: THREE.DoubleSide
  });
  // la mappa si ripete ogni "scala" metri: uso le coordinate del mondo (non le UV)
  m.onBeforeCompile = function (shader) {
    shader.uniforms.uScalaOnde = { value: 1 / o.scala };
    shader.uniforms.uTempoOnde = ambiente.uniformi.tempo;
    shader.uniforms.uVelocita = { value: o.velocita };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vMondoXZ;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvMondoXZ = (modelMatrix * vec4(transformed, 1.0)).xz;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vMondoXZ;\nuniform float uScalaOnde;\nuniform float uTempoOnde;\nuniform float uVelocita;")
      .replace("#include <normal_fragment_maps>", `
        {
          vec2 p = vMondoXZ * uScalaOnde;
          vec3 n1 = texture2D(normalMap, p + vec2(uTempoOnde * uVelocita, uTempoOnde * uVelocita * 0.6)).xyz * 2.0 - 1.0;
          vec3 n2 = texture2D(normalMap, p * 2.3 - vec2(uTempoOnde * uVelocita * 1.1, -uTempoOnde * uVelocita * 0.7)).xyz * 2.0 - 1.0;
          vec3 mappaN = normalize(vec3((n1.xy + n2.xy * 0.6) * normalScale, n1.z + n2.z * 0.6));
          // normale "su" nel mondo -> in vista: uso la normale geometrica e la inclino con le onde
          normal = normalize(normal + (viewMatrix * vec4(mappaN.x, 0.0, mappaN.y, 0.0)).xyz * 0.9);
        }`);
  };
  m.customProgramCacheKey = function () { return "acqua-onde"; };
  // un disegno solo: con DoubleSide + trasparenza three.js disegna tutto due volte (e l'acqua e' un foglio, non un volume)
  m.forceSinglePass = true;
  m.userData.acqua = true;
  return agganciaRiflesso(m, "acqua", RIFLESSO);
}
