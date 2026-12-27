// RIFLESSI - la parte che legge: uniformi dei due canali e GLSL con cui un materiale prende la propria riflessione.
// Proprietario: subagent 3. Chi disegna le riflessioni e' riflessi_specchio.js, chi decide quali e' riflessi_planari.js.
//
// Due canali fissi (quindi mai piu' di due riflessioni insieme): "acqua" (il lago o il bacino piu' importante) e
// "strada" (il piano dell'asfalto bagnato sotto la moto). Un materiale legge un canale solo: una texture in piu'.
//
// Come si trova il punto riflesso (niente slittamenti): la texture tiene nel canale alfa 1/distanza dell'oggetto dalla
// telecamera specchiata. Dal punto P della superficie parte il raggio riflesso R (con la normale vera, onde comprese), si
// arriva all'oggetto Q = P + R * d e si guarda dove sta Q nella texture. Dove l'oggetto tocca la superficie d = 0: la
// distorsione si annulla da sola e oggetto e riflesso si toccano, anche se la superficie non e' esattamente sul piano.
//
// Con i riflessi spenti (Bassa o interruttore) il codice non c'e' proprio: gli shader sono quelli di prima.
// Una riflessione che si accende o si spegne cambia solo dei numeri (uniformi): nessuna ricompilazione.

import * as THREE from "three";
import { concatena } from "./pbr_shader.js";

// texture segnaposto: finche' non c'e' una riflessione (e mentre se ne disegna una) i materiali leggono questa
const vuota = new THREE.DataTexture(new Uint8Array([0, 0, 0, 0]), 1, 1);
vuota.needsUpdate = true;
export const TEXTURE_VUOTA = vuota;

function creaCanale() {
  return {
    tRifl: { value: vuota },
    uRiflMat: { value: new THREE.Matrix4() },       // da "punto - telecamera" alla texture della riflessione
    uRiflOcchio: { value: new THREE.Vector3() },    // telecamera specchiata - telecamera
    uRiflPiano: { value: new THREE.Vector4(0, 1, 0, 0) },   // normale e costante del piano, rispetto alla telecamera
    uRiflDati: { value: new THREE.Vector4() },      // forza 0-1, punti della texture per radiante, ultimo livello, raggi (1, 3 o 5)
    uRiflLimiti: { value: new THREE.Vector4(1, 2, 1, 2) },  // sfuma: scarto dal piano (da, a), distanza (da, a) in metri
    uRiflCielo: { value: 1 }                        // quanto alzare la mappa d'ambiente perche' valga come la scena vera
  };
}
export const canali = { acqua: creaCanale(), strada: creaCanale() };

// 1 = gli shader contengono i riflessi. Cambia solo dal menu (qualita' o interruttore), come i livelli dei materiali PBR.
export const riflessiNegliShader = { valore: 0 };
const registrati = new Set();
// Un materiale il cui codice dipende da questo interruttore (acqua e strade si registrano da sole)
export function dipendeDaiRiflessi(materiale) {
  if (registrati.has(materiale)) return false;
  registrati.add(materiale);
  materiale.addEventListener("dispose", function () { registrati.delete(materiale); });
  return true;
}
export function impostaRiflessiNegliShader(v) {
  if (v === riflessiNegliShader.valore) return;
  riflessiNegliShader.valore = v;
  for (const m of registrati) m.needsUpdate = true;
}

export const GLSL_RIFLESSI = `
  uniform sampler2D tRifl;
  uniform mat4 uRiflMat;
  uniform vec3 uRiflOcchio;
  uniform vec4 uRiflPiano;
  uniform vec4 uRiflDati;
  uniform vec4 uRiflLimiti;
  uniform float uRiflCielo;
  // colore riflesso lungo R dal punto P (rispetto alla telecamera); .a = quanto e' lontano dal bordo della texture (0-1)
  vec4 riflLeggi(vec3 P, vec3 R, float d, float lod) {
    vec4 c = uRiflMat * vec4(P + R * d, 1.0);
    vec2 uv = c.xy / max(c.w, 1e-4);
    vec2 b = min(uv, 1.0 - uv);
    return vec4(textureLod(tRifl, uv, lod).rgb, smoothstep(0.0, 0.035, min(b.x, b.y)) * step(1e-4, c.w));
  }
  float riflDistanza(vec3 P, vec3 R, float d) {
    vec4 c = uRiflMat * vec4(P + R * d, 1.0);
    float a = textureLod(tRifl, clamp(c.xy / max(c.w, 1e-4), 0.002, 0.998), 1.0).a;
    return clamp(1.0 / max(a, 2.5e-4) - length(P - uRiflOcchio), 0.0, 4000.0);
  }
  // P = punto - telecamera, N = normale nel mondo, V = verso l'occhio, larghezza = apertura del riflesso (0 = specchio).
  // Ritorna colore (lineare, HDR) e peso 0-1: il resto lo mette la mappa d'ambiente.
  vec4 riflessoPlanare(vec3 P, vec3 N, vec3 V, float larghezza) {
    float lontano = length(P);
    float peso = uRiflDati.x * (1.0 - smoothstep(uRiflLimiti.z, uRiflLimiti.w, lontano))
      * (1.0 - smoothstep(uRiflLimiti.x, uRiflLimiti.y, abs(dot(uRiflPiano.xyz, P) + uRiflPiano.w)));
    if (peso < 0.004) return vec4(0.0);
    vec3 su = uRiflPiano.xyz;
    vec3 R = reflect(-V, N);
    R = normalize(R + su * max(0.0, 0.015 - dot(R, su)));      // mai sotto la superficie
    float d = riflDistanza(P, R, 0.0);
    d = riflDistanza(P, R, d);
    // quanto si allarga il riflesso: niente al contatto, sempre di piu' con la distanza dell'oggetto
    float punti = larghezza * uRiflDati.y * d / (lontano + d);
    // le superfici ruvide viste di striscio allungano i riflessi in verticale: piu' raggi con la normale inclinata
    vec3 avanti = V - su * dot(V, su);
    avanti /= max(length(avanti), 1e-3);
    vec4 s;
    if (uRiflDati.w < 2.0 || punti < 1.0) {
      s = riflLeggi(P, R, d, clamp(log2(max(punti, 1.0)), 0.0, uRiflDati.z));
    } else {
      s = vec4(0.0);
      float lod = clamp(log2(max(punti * 0.55, 1.0)), 0.0, uRiflDati.z), pesi = 0.0;
      int raggi = int(uRiflDati.w);
      for (int i = 0; i < raggi; i++) {
        float t = (float(i) + 0.5) / float(raggi) * 2.0 - 1.0;
        vec3 Ri = reflect(-V, normalize(N + avanti * t * larghezza * 0.9));
        Ri = normalize(Ri + su * max(0.0, 0.015 - dot(Ri, su)));
        float w = 1.0 - 0.75 * t * t;
        s += riflLeggi(P, Ri, d, lod) * w;
        pesi += w;
      }
      s /= pesi;
    }
    return vec4(s.rgb, peso * s.a);
  }`;

// Aggiunge a un MeshStandardMaterial la lettura di un canale. Dopo la luce della mappa d'ambiente "radiance" diventa il
// riflesso planare (dove c'e'): Fresnel e ruvidita' li applica three.js come per ogni altro riflesso (split-sum GGX).
//   prima       GLSL prima di lights_physical_fragment (puo' cambiare diffuseColor, roughnessFactor, normal)
//   materiale   GLSL subito dopo (puo' cambiare material.*)
//   larghezza   espressione GLSL: apertura del riflesso; normale: espressione GLSL della normale nel mondo
//   dopo        GLSL subito dopo il riflesso (vede "riflesso", vec4)
export function agganciaRiflesso(materiale, canale, opzioni) {
  const o = Object.assign({ testa: "", prima: "", materiale: "", larghezza: "material.roughness * material.roughness", normale: "inverseTransformDirection(normal, viewMatrix)", dopo: "", uniformi: null, chiave: "" }, opzioni);
  if (!dipendeDaiRiflessi(materiale)) return materiale;
  return concatena(materiale, function () { return riflessiNegliShader.valore ? "|rifl-" + canale + o.chiave : ""; }, function (shader) {
    if (!riflessiNegliShader.valore) return;
    Object.assign(shader.uniforms, canali[canale], o.uniformi || {});
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <lights_physical_pars_fragment>", "#include <lights_physical_pars_fragment>\n" + GLSL_RIFLESSI + o.testa)
      .replace("#include <lights_physical_fragment>", o.prima + "\n#include <lights_physical_fragment>\n" + o.materiale)
      .replace("#include <lights_fragment_maps>", `#include <lights_fragment_maps>
        {
          radiance *= uRiflCielo;
          vec4 riflesso = vec4(0.0);
          if (uRiflDati.x > 0.0) {
            vec3 vMondoR = inverseTransformDirection(geometryViewDir, viewMatrix);
            riflesso = riflessoPlanare(-vViewPosition * mat3(viewMatrix), ${o.normale}, vMondoR, ${o.larghezza});
            radiance = mix(radiance, riflesso.rgb, riflesso.a);
          }
          ${o.dopo}
        }`);
  });
}
