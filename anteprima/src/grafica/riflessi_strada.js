// RIFLESSI - asfalto bagnato e pozzanghere: il piano locale sotto la moto e lo shader del bagnato. Proprietario: subagent 3.
//
// Le strade non sono un piano unico. Se ne sceglie uno che segue la carreggiata davanti alla telecamera (quota e pendenza,
// minimi quadrati su qualche punto della strada); dove la strada se ne scosta, o oltre qualche decina di metri, il riflesso
// sfuma nella mappa d'ambiente. Piccoli scarti non si vedono: lo shader parte dal punto vero della strada (riflessi_glsl.js).

import * as THREE from "three";
import { stradaSotto } from "../strade.js";
import { agganciaRiflesso } from "./riflessi_glsl.js";

export const uniformiStrada = { uPioggiaR: { value: 0 }, uTempoR: { value: 0 } };

// --- Shader ---------------------------------------------------------------------------------------------------------
// Viene dopo il blocco di meteo_shader.js (che scurisce l'asfalto e lo rende lucido) e usa le sue funzioni e i suoi varying.
const TESTA = `
  uniform float uPioggiaR;
  uniform float uTempoR;
  float pozzaR = 0.0;
  // cerchi delle gocce: uno per casella, ogni volta in un punto diverso
  vec2 gocceR(vec2 p, float tempo) {
    vec2 c = floor(p), f = fract(p) - 0.5;
    float h = hMeteo(c), t = tempo * 1.4 + h, giro = floor(t);
    t -= giro;
    vec2 v = f - (vec2(hMeteo(c + giro * 1.7 + 3.1), hMeteo(c + giro * 2.3 + 7.7)) - 0.5) * 0.5;
    float r = length(v), onda = r - t * 0.42;
    return v / max(r, 0.01) * sin(onda * 55.0) * exp(-abs(onda) * 20.0) * (1.0 - t);
  }`;
const PRIMA = function (pozze, righe) {
  return `
  if (uBagnato > 0.002) {
    vec3 nR = inverseTransformDirection(nonPerturbedNormal, viewMatrix);
    float piano = smoothstep(0.5, 0.9, nR.y) * uBagnato * (1.0 - smoothstep(0.93, 1.0, roughnessFactor) * float(${pozze ? 0 : 1}));
    ${pozze ? `
    // POZZANGHERE: stesso rumore di meteo_shader.js, ma solo dove il campo e' alto e con il bordo netto. L'acqua ferma e' uno
    // specchio, il resto del bagnato e' un velo che riflette sfocato: e' il contrasto tra i due che le fa leggere.
    #ifdef PBR_ATTIVO
    float bassoR = (0.6 - pbrH) * pbrVicino;
    #else
    float bassoR = 0.0;
    #endif
    float campoR = nMeteo(vMeteoPos.xz * 0.23) * 0.65 + nMeteo(vMeteoPos.xz * 0.7) * 0.35 + bassoR * 0.06;
    pozzaR = smoothstep(0.56, 0.615, campoR) * piano * (1.0 - smoothstep(0.55, 0.75, roughnessFactor) * uNeveDin);
    float orlo = smoothstep(0.5, 0.6, campoR) * piano;      // attorno alla pozza l'asfalto e' inzuppato: piu' scuro
    diffuseColor.rgb *= 1.0 - ${righe ? "0.12 * pozzaR" : "0.14 * orlo - 0.42 * pozzaR"};      // le righe si devono leggere anche sotto l'acqua
    roughnessFactor = mix(max(roughnessFactor, mix(0.34, 0.24, orlo) * piano), 0.04, pozzaR);
    normal = normalize(mix(normal, nonPerturbedNormal, pozzaR));
    float vicinoR = 1.0 - smoothstep(6.0, 18.0, length(vViewPosition));
    if (uPioggiaR * pozzaR * vicinoR > 0.01) {
      vec2 g = gocceR(vMeteoPos.xz * 2.6, uTempoR) + gocceR(vMeteoPos.zx * 3.9 + 5.3, uTempoR * 1.13);
      normal = normalize(normal + (viewMatrix * vec4(g.x, 0.0, g.y, 0.0)).xyz * 0.11 * uPioggiaR * pozzaR * vicinoR);
    }` : ""}
  }`;
};

// Quali materiali: quelli con il blocco del meteo stesi per terra (la chiave dice con che opzioni e' stato chiamato
// aggiungiMeteo). Ritorna true se il materiale e' stato agganciato.
const visti = new WeakSet();
function esamina(materiale, strade) {
  if (visti.has(materiale)) return;
  visti.add(materiale);
  if (!materiale.isMeshStandardMaterial || materiale.side !== THREE.DoubleSide || !materiale.polygonOffset) return;
  const q = /\|meteo([\d.]+)-([\d.]+)(p?)/.exec(materiale.customProgramCacheKey());
  if (!q) return;
  const righe = strade && q[1] === "0" && q[2] === "0.2";
  if (!righe && +q[2] < 0.8) return;
  if (strade && materiale.polygonOffsetFactor > -2) return;           // banchine e muri
  const pozze = q[3] === "p" || righe || !strade || materiale.polygonOffsetFactor === -2;      // non sui marciapiedi
  agganciaRiflesso(materiale, "strada", {
    chiave: pozze ? (righe ? "r" : "p") : "", testa: TESTA, uniformi: uniformiStrada, prima: PRIMA(pozze, righe),
    // la grana dell'asfalto sposta poco il riflesso (se no diventa rumore): lo allarga gia' la ruvidita'
    normale: "inverseTransformDirection(normalize(mix(nonPerturbedNormal, normal, mix(0.25, 1.0, pozzaR))), viewMatrix)",
    // il velo d'acqua e soprattutto le pozze riflettono un po' piu' del vero (4%): viste da una moto, dall'alto, si perderebbero
    materiale: "material.specularColor += vec3((0.025 + 0.07 * pozzaR) * uBagnato);"
  });
}
export function agganciaStrade(gruppo, strade) {
  gruppo.traverse(function (o) { if (o.isMesh && o.material && !Array.isArray(o.material)) esamina(o.material, strade); });
}

// --- Piano locale ----------------------------------------------------------------------------------------------------
const AVANTI = [-5, 0, 5, 11, 18, 27, 38], LATI = [-1.6, 1.6];
const dir = new THREE.Vector3(), nuovo = new THREE.Vector3();

export function creaPianoStrada() {
  const p = { piano: new THREE.Plane(new THREE.Vector3(0, 1, 0), 0), pronto: false, scarto: 0 };
  let a = 0, b = 0, c = 0, cx = 0, cz = 0;        // y = a + b (x - cx) + c (z - cz)

  // Cerca la strada attorno alla moto e adagia il piano. Ritorna false se la moto non e' su una strada all'aperto.
  p.aggiorna = function (strade, moto, telecamera, dt) {
    const sotto = stradaSotto(strade, moto.x, moto.z, moto.y);
    if (!sotto || sotto.galleria || Math.abs(sotto.y - moto.y) > 4) { p.pronto = false; return false; }
    // si campiona verso dove si guarda: e' quella la strada che riempie lo schermo
    telecamera.getWorldDirection(dir);
    dir.y = 0;
    if (dir.lengthSq() < 1e-4) dir.set(-Math.sin(moto.angolo), 0, -Math.cos(moto.angolo));
    dir.normalize();
    // minimi quadrati pesati, con una leggera preferenza per il piano orizzontale (serve quando i punti sono in fila)
    let sw = 0, sx = 0, sz = 0, sy = 0, sxx = 1.5, szz = 1.5, sxz = 0, sxy = 0, szy = 0;
    for (const lato of LATI) {
      let y = sotto.y, dPrec = 0;
      for (const d of AVANTI) {
        const x = moto.x + dir.x * d - dir.z * lato, z = moto.z + dir.z * d + dir.x * lato;
        const s = stradaSotto(strade, x, z, y);
        if (!s || s.galleria || Math.abs(s.y - y) > 0.35 + 0.16 * Math.abs(d - dPrec)) continue;
        if (d >= 0) { y = s.y; dPrec = d; }
        const w = 1 / (1 + d * d / 160), rx = x - moto.x, rz = z - moto.z, ry = s.y - sotto.y;
        sw += w; sx += w * rx; sz += w * rz; sy += w * ry;
        sxx += w * rx * rx; szz += w * rz * rz; sxz += w * rx * rz; sxy += w * rx * ry; szy += w * rz * ry;
      }
    }
    if (sw < 0.5) { p.pronto = false; return false; }
    sxx -= sx * sx / sw; szz -= sz * sz / sw; sxz -= sx * sz / sw; sxy -= sx * sy / sw; szy -= sz * sy / sw;
    const det = sxx * szz - sxz * sxz;
    const nb = (sxy * szz - szy * sxz) / det, nc = (szy * sxx - sxy * sxz) / det;
    const na = sotto.y + (sy - nb * sx - nc * sz) / sw;
    // segue la strada in modo morbido; dopo un salto (partenza, R) si riparte da capo
    const qui = a + b * (moto.x - cx) + c * (moto.z - cz);
    const k = !p.pronto || Math.abs(qui - na) > 0.6 ? 1 : 1 - Math.exp(-dt * 9);
    a = qui + (na - qui) * k;
    b += (nb - b) * k;
    c += (nc - c) * k;
    if (k === 1) a = na;
    cx = moto.x; cz = moto.z;
    nuovo.set(-b, 1, -c).normalize();
    p.piano.normal.copy(nuovo);
    p.piano.constant = -(nuovo.x * cx + nuovo.y * a + nuovo.z * cz);
    p.scarto = sotto.y - a;
    p.pronto = true;
    return true;
  };
  return p;
}
