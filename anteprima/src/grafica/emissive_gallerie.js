// LUCE DELLE LAMPADE SULLE PARETI DELLE GALLERIE, precalcolata una volta per vertice al caricamento. Proprietario: subagent 4.
// Nessuna luce in piu' da calcolare a ogni fotogramma: un numero per vertice (illuminamento) e una somma nello shader.
// L'attributo si chiama "luceCotta": grafica/gallerie.js copia tutti gli attributi, quindi vale anche in profondita'.

import * as THREE from "three";
import { coloreSorgente } from "./emissive_scala.js";

const SOTTO = 3.4;        // illuminamento a terra sotto la lampada: lo stesso della chiazza (LAMPADE in emissive.js)
const ALTA = 4.8;
const RIMBALZO = 0.16;    // luce che rimbalza tra pareti e volta (parte di SOTTO)

// luci = [{ x, y, z }] posizione delle plafoniere
export function cuociLuci(geometria, luci) {
  const p = geometria.attributes.position.array, nor = geometria.attributes.normal.array, n = p.length / 3;
  const E = new Float32Array(n), griglia = new Map(), C = 30;
  for (const l of luci) {
    const k = Math.floor(l.x / C) + "," + Math.floor(l.z / C);
    if (!griglia.has(k)) griglia.set(k, []);
    griglia.get(k).push(l);
  }
  const I = SOTTO * ALTA * ALTA;
  const vicine = [];
  let ux = NaN, uz = NaN;
  for (let i = 0; i < n; i++) {
    const x = p[i * 3], y = p[i * 3 + 1], z = p[i * 3 + 2];
    const cx = Math.floor(x / C), cz = Math.floor(z / C);
    if (cx !== ux || cz !== uz) {
      ux = cx; uz = cz;
      vicine.length = 0;
      for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) { const g = griglia.get((cx + a) + "," + (cz + b)); if (g) vicine.push(...g); }
    }
    let e = 0, piuVicina = 1e9;
    for (const l of vicine) {
      const dx = l.x - x, dy = l.y - 0.1 - y, dz = l.z - z;
      if (dy < -1.5 || dy > 9) continue;                          // lampada di un'altra galleria, sopra o sotto
      const d2 = Math.max(1.8, dx * dx + dy * dy + dz * dz);
      if (d2 > 900) continue;
      const d = Math.sqrt(d2);
      if (d < piuVicina) piuVicina = d;
      const incide = Math.abs(nor[i * 3] * dx + nor[i * 3 + 1] * dy + nor[i * 3 + 2] * dz) / d;
      const giu = Math.max(0, dy / d);                            // la plafoniera guarda in basso
      e += I * incide * (0.12 + 0.88 * giu) / d2;
    }
    if (piuVicina < 1e9) e += SOTTO * RIMBALZO * Math.exp(-piuVicina / 16);
    E[i] = e;
  }
  geometria.setAttribute("luceCotta", new THREE.BufferAttribute(E, 1));
}

// Il materiale delle pareti legge la luce cotta (va chiamata dopo gli altri interventi sullo shader)
export function luceCotta(materiale) {
  const prima = materiale.onBeforeCompile;
  const chiave = Object.prototype.hasOwnProperty.call(materiale, "customProgramCacheKey") ? materiale.customProgramCacheKey : null;
  const colore = { value: coloreSorgente("lampadaGalleria") };
  materiale.onBeforeCompile = function (shader, d) {
    if (prima) prima(shader, d);
    shader.uniforms.uCotta = colore;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute float luceCotta;\nvarying float vCotta;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvCotta = luceCotta;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float vCotta;\nuniform vec3 uCotta;")
      .replace("#include <lights_physical_fragment>", "totalEmissiveRadiance += diffuseColor.rgb * uCotta * vCotta * RECIPROCAL_PI;\n#include <lights_physical_fragment>");
  };
  materiale.customProgramCacheKey = function () { return (chiave ? chiave.call(this) : "") + "|luce-cotta"; };
  return materiale;
}
