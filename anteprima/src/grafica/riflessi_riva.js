// RIFLESSI - la riva del lago. Nei dati il pelo dell'acqua e' un piatto con un punto ogni 4 m: dove il foglio incontra il
// terreno il contorno e' una scala di triangoli. Qui l'acqua si ferma un poco prima, lungo un contorno morbido, e tra l'acqua
// e la terra c'e' il bagnasciuga (ghiaia bagnata che sfuma nel terreno). Solo disegno: fisica e mappa leggono sempre i dati.
// Proprietario: subagent 3.
//
// Una maschera di 2 km attorno alla telecamera (1 = lago, 0 = terra, un punto ogni 4 m) si sfoca sulla scheda video con un
// punto ogni 2 m; il materiale dell'acqua (onde.js) la legge. Si rifa' ogni 250 m percorsi, a rate di poche righe per
// fotogramma. Oltre 900 m dalla telecamera gli scalini sono piu' piccoli di un punto dello schermo e la maschera non serve.

import * as THREE from "three";
import { materialeSchermo } from "./schermo.js";
import { concatena } from "./pbr_shader.js";
import { dipendeDaiRiflessi, riflessiNegliShader } from "./riflessi_glsl.js";

const LATO = 512;               // punti della maschera (uno per ogni punto del terreno: circa 4 m)
const RIFAI = 250;              // metri dal centro oltre i quali la maschera si rifa'
const RIGHE = 64;               // righe per fotogramma
const SFOCA = 1.45;             // larghezza della sfocatura in punti del terreno (piu' alta = contorno piu' tondo, riva piu' larga)

const piena = new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1);
piena.needsUpdate = true;

// uRivaPosto = (x, z dell'angolo, 1 / lato in metri, quota del foglio); quota -1e6 = riva spenta
export const uniformiRiva = { tRiva: { value: piena }, uRivaPosto: { value: new THREE.Vector4(0, 0, 1, -1e6) } };

// Legge la maschera: 1 = acqua aperta. P = punto - telecamera
export const GLSL_RIVA = `
  uniform sampler2D tRiva;
  uniform vec4 uRivaPosto;
  float rivaAcqua(vec3 P) {
    vec3 M = P + cameraPosition;
    if (abs(M.y - uRivaPosto.w) > 0.05) return 1.0;
    vec2 uv = (M.xz - uRivaPosto.xy) * uRivaPosto.z;
    vec2 b = min(uv, 1.0 - uv);
    return mix(1.0, texture2D(tRiva, uv).r, smoothstep(0.0, 0.03, min(b.x, b.y)) * (1.0 - smoothstep(550.0, 740.0, length(P))));
  }`;

// Il bagnasciuga e' colore del TERRENO, non del foglio d'acqua: la ghiaia segue la maschera morbida e copre allo stesso modo i
// triangoli che salgono e il piatto a pelo d'acqua, quindi lo scalino tra i due non si legge piu'. Costa un confronto di quota
// per i punti lontani dal lago. Si aggancia da qui (dopo il meteo) senza toccare terreno.js.
export function agganciaRiva(materiale) {
  if (!dipendeDaiRiflessi(materiale)) return;
  concatena(materiale, function () { return riflessiNegliShader.valore ? "|riva" : ""; }, function (shader) {
    if (!riflessiNegliShader.valore) return;
    Object.assign(shader.uniforms, uniformiRiva);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <lights_physical_pars_fragment>", `#include <lights_physical_pars_fragment>
        uniform sampler2D tRiva;
        uniform vec4 uRivaPosto;`)
      .replace("#include <lights_physical_fragment>", `
        {
          float sopraR = vMeteoPos.y - uRivaPosto.w;
          if (sopraR < 1.9 && sopraR > -3.0) {
            vec2 uvR = (vMeteoPos.xz - uRivaPosto.xy) * uRivaPosto.z;
            vec2 bR = min(uvR, 1.0 - uvR);
            float mR = texture2D(tRiva, uvR).r * smoothstep(0.0, 0.03, min(bR.x, bR.y)) * (1.0 - smoothstep(550.0, 740.0, length(vViewPosition)));
            if (mR > 0.04) {
              float grossa = nMeteo(vMeteoPos.xz * 0.35), media = nMeteo(vMeteoPos.xz * 2.3), fina = nMeteo(vMeteoPos.xz * 11.0);
              float ghiaiaR = smoothstep(0.1, 0.4, mR + (grossa - 0.5) * 0.28 + (media - 0.5) * 0.1) * (1.0 - smoothstep(0.7, 1.9, sopraR + (grossa - 0.5) * 0.6));
              float bagnataR = smoothstep(0.5, 0.72, mR + (media - 0.5) * 0.08);
              vec3 sassi = vec3(0.25, 0.23, 0.195) * (0.45 + 0.6 * media + 0.55 * fina * (1.0 - smoothstep(20.0, 90.0, length(vViewPosition))));
              diffuseColor.rgb = mix(diffuseColor.rgb, sassi * mix(1.0, 0.42, bagnataR), ghiaiaR);
              roughnessFactor = mix(roughnessFactor, mix(0.9, 0.38, bagnataR), ghiaiaR);
              normal = normalize(mix(normal, (viewMatrix * vec4(0.0, 1.0, 0.0, 0.0)).xyz, ghiaiaR * 0.75));      // niente spigoli tra piatto e salita
            }
          }
        }
        #include <lights_physical_fragment>`);
  });
}

const FILTRO = `
  uniform sampler2D tDa;
  uniform vec2 uPasso;
  varying vec2 vUv;
  void main() {
    float s = 0.0, p = 0.0;
    for (int i = -8; i <= 8; i++) {
      float t = float(i) * 0.5, w = exp(-0.5 * t * t / ${(SFOCA * SFOCA).toFixed(3)});
      s += texture2D(tDa, vUv + uPasso * t).r * w;
      p += w;
    }
    gl_FragColor = vec4(s / p, 0.0, 0.0, 1.0);
  }`;

export function creaRiva(ctx) {
  const v = { pronta: false, rifatte: 0, ms: 0 };
  const dati = new Uint8Array(LATO * LATO);
  const cruda = new THREE.DataTexture(dati, LATO, LATO, THREE.RedFormat, THREE.UnsignedByteType);
  cruda.minFilter = cruda.magFilter = THREE.LinearFilter;
  const opzioni = { format: THREE.RedFormat, type: THREE.UnsignedByteType, depthBuffer: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter };
  const mezza = new THREE.WebGLRenderTarget(LATO * 2, LATO * 2, opzioni), finita = new THREE.WebGLRenderTarget(LATO * 2, LATO * 2, opzioni);
  const u = { tDa: { value: null }, uPasso: { value: new THREE.Vector2() } };
  const filtro = materialeSchermo(FILTRO, u, { blending: THREE.NoBlending });
  let lavoro = null, cx = 1e9, cz = 1e9;

  v.spegni = function () { uniformiRiva.uRivaPosto.value.w = -1e6; uniformiRiva.tRiva.value = piena; v.pronta = false; lavoro = null; cx = cz = 1e9; };
  v.libera = function () { v.spegni(); mezza.dispose(); finita.dispose(); cruda.dispose(); };

  // Una volta per fotogramma, solo se c'e' il lago. x, z = telecamera
  v.aggiorna = function (terreno, quota, x, z) {
    const d = Math.max(Math.abs(x - cx), Math.abs(z - cz));
    if (!lavoro && d > RIFAI) {
      // angolo agganciato ai punti del terreno: il contorno non si muove quando la maschera si rifa'
      const c0 = Math.round((x + terreno.metaX) / terreno.passo) - LATO / 2, r0 = Math.round((z + terreno.metaZ) / terreno.passo) - LATO / 2;
      lavoro = { c0: c0, r0: r0, riga: 0, x: x, z: z };
    }
    if (!lavoro) return;
    const t0 = performance.now(), n = terreno.colonne, q = terreno.quote;
    // dopo un salto (partenza, R) tutta subito: sono pochi millisecondi e non c'e' niente da mostrare nel frattempo
    const fine = Math.min(LATO, lavoro.riga + (d > 700 || !v.pronta ? LATO : RIGHE));
    for (let r = lavoro.riga; r < fine; r++) {
      const rr = Math.min(Math.max(lavoro.r0 + r, 0), terreno.righe - 1) * n;
      for (let c = 0; c < LATO; c++) dati[r * LATO + c] = q[rr + Math.min(Math.max(lavoro.c0 + c, 0), n - 1)] < quota ? 255 : 0;
    }
    lavoro.riga = fine;
    if (fine === LATO) {
      cruda.needsUpdate = true;
      const prima = ctx.disegnatore.getRenderTarget();
      u.tDa.value = cruda; u.uPasso.value.set(1 / LATO, 0);
      ctx.schermo.passaggio(filtro, mezza);
      u.tDa.value = mezza.texture; u.uPasso.value.set(0, 1 / LATO);
      ctx.schermo.passaggio(filtro, finita);
      ctx.disegnatore.setRenderTarget(prima);
      // il centro del punto (0, 0) della texture e' il punto (c0, r0) del terreno
      uniformiRiva.uRivaPosto.value.set((lavoro.c0 - 0.5) * terreno.passo - terreno.metaX, (lavoro.r0 - 0.5) * terreno.passo - terreno.metaZ, 1 / (LATO * terreno.passo), quota);
      uniformiRiva.tRiva.value = finita.texture;
      cx = lavoro.x; cz = lavoro.z;
      lavoro = null;
      v.pronta = true;
      v.rifatte++;
    }
    v.ms = Math.max(v.ms, performance.now() - t0);
  };
  return v;
}
