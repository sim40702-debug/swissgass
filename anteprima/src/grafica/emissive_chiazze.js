// CHIAZZE DI LUCE: la luce che lampioni, lampade di galleria e vetrine buttano a terra, senza luci vere.
// Proprietario: subagent 4. Vedi docs/grafica/bagliore.md
//
// Ogni chiazza e' un quadrato steso sull'asfalto (istanze: una chiamata per campo). Non aggiunge un colore: MOLTIPLICA quello
// che c'e' sotto, cosi' righe, tombini, foglie e crepe restano leggibili e una superficie scura resta scura.
//   immagine = albedo x luce gia' presente      vogliamo      albedo x (luce gia' presente + luce della lampada)
//   quindi si moltiplica per 1 + lampada / presente. "Presente" si calcola qui: cielo, luna, faro della moto, riserva di luci,
//   e le lampade vicine gia' sommate. Quest'ultima parte conta: due chiazze sovrapposte altrimenti si moltiplicherebbero
//   tra loro (30 x 30 invece di 30 + 30). Ogni chiazza conosce fino a 4 lampade vicine che vengono prima di lei nell'elenco:
//   (1 + A/p) x (1 + B/(p+A)) = (p + A + B) / p , cioe' la somma giusta, in qualunque ordine si disegni.
// In qualita' Bassa non c'e' il bersaglio HDR: la chiazza e' additiva come prima.

import * as THREE from "three";
import { creaCampo } from "./istanze_campo.js";

export const MAX_LUCI_VERE = 4;
export const SOPRA_VETRINA = 0.42;      // metri: il marciapiede davanti ai negozi non e' mai piatto come il terreno
const VICINE = 4, LARGA = 256;      // vicine per lampada; punti per riga della tabella
const vettori = function (n, y) { const l = []; for (let i = 0; i < n; i++) l.push(new THREE.Vector4(0, y, 0, 0)); return l; };
const vuota = new THREE.DataTexture(new Float32Array(4), 1, 1, THREE.RGBAFormat, THREE.FloatType);
vuota.needsUpdate = true;

// Uniformi comuni a tutte le chiazze (le aggiorna emissive.js)
export const comuni = {
  uChLuce: { value: new THREE.Vector3(0.05, 0.07, 0.14) },      // luce gia' presente su un piano orizzontale (cielo + sole o luna)
  uChLuceG: { value: new THREE.Vector3(0.05, 0.07, 0.14) },     // la stessa in galleria: senza sole
  uChFaroPos: { value: new THREE.Vector3() },
  uChFaroDir: { value: new THREE.Vector3(0, 0, -1) },
  uChFaro: { value: new THREE.Vector4(0, 0, 0, 0) },            // colore x intensita', portata
  uChFaroCono: { value: new THREE.Vector3(0.8, 0.9, 1.4) },     // cos esterno, cos interno, decadimento
  uChVere: { value: vettori(MAX_LUCI_VERE, -1e4) },             // riserva di luci: x, y, z della lampada, quota sostituita (0-1)
  uChVereE: { value: vettori(MAX_LUCI_VERE, 1) },               // illuminamento sotto, altezza, raggio
  uChAdditiva: { value: 0 },
  tChVicine: { value: vuota }
};
const uniformiComuni = Object.assign({}, comuni);
comuni.leggiFaro = null;                                        // funzione messa da emissive.js

// uChForza = illuminamento al centro (unita' della scena); alta, raggio = metri della lampada
// striscia = luce che esce da una vetrina: la forma ha gia' le uv (u da -1 a 1 lungo il muro, v da 0 al muro a 1 in fondo),
//            nel colore (quante vetrine accese 0-1, nx / fino, nz / fino: normale del muro diviso la profondita'),
//            e in "seme" l'illuminamento dei lampioni li' vicino
export function materialeChiazza(opzioni) {
  const o = Object.assign({ alta: 6, raggio: 13, colore: 0xffffff, striscia: false, galleria: false }, opzioni);
  const uForza = { value: 0 }, uPrima = { value: 0 }, uNotte = { value: 0 };
  const m = new THREE.MeshBasicMaterial({
    color: o.striscia ? 0xffffff : o.colore, transparent: true, depthWrite: false, fog: true, toneMapped: false, vertexColors: o.striscia, side: o.striscia ? THREE.DoubleSide : THREE.FrontSide,
    polygonOffset: true, polygonOffsetFactor: -7, polygonOffsetUnits: -7,
    blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.DstColorFactor, blendDst: THREE.OneFactor,
    blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor
  });
  m.userData.chiazza = { forza: uForza, prima: uPrima, notte: uNotte };
  const testa = `
    uniform vec4 uChVere[${MAX_LUCI_VERE}]; uniform vec4 uChVereE[${MAX_LUCI_VERE}]; uniform sampler2D tChVicine;
    varying vec3 vChMondo; varying vec3 vChCentro; varying float vChPropria; varying vec2 vChUv; varying float vChLampioni;
    flat varying vec4 vChV[${VICINE}];`;
  m.onBeforeCompile = function (shader) {
    Object.assign(shader.uniforms, uniformiComuni, o.galleria ? { uChLuce: comuni.uChLuceG } : {}, { uChForza: uForza, uChPrima: uPrima, uChNotte: uNotte });
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\n" + testa + (o.striscia ? "\nattribute float seme;" : `
        // quota che la riserva di luci vere ha gia' preso a questa lampada
        float chPresa(vec2 p) { float q = 0.0; for (int i = 0; i < ${MAX_LUCI_VERE}; i++) if (distance(uChVere[i].xz, p) < 1.0) q = max(q, uChVere[i].w); return q; }`))
      .replace("#include <project_vertex>", `#include <project_vertex>
        {
          vec4 pM = vec4(transformed, 1.0), pC = vec4(0.0, 0.0, 0.0, 1.0);
          #ifdef USE_INSTANCING
            pM = instanceMatrix * pM; pC = instanceMatrix * pC;
          #endif
          vChMondo = (modelMatrix * pM).xyz; vChCentro = (modelMatrix * pC).xyz;
          vChUv = uv; vChPropria = 1.0; vChLampioni = 0.0;
          for (int i = 0; i < ${VICINE}; i++) vChV[i] = vec4(0.0);
          ${o.striscia ? "vChLampioni = seme;" : `
          #ifdef USE_INSTANCING_COLOR
            int riga = int(instanceColor.r + 0.5) * ${VICINE};
            for (int i = 0; i < ${VICINE}; i++) {
              vec4 v = texelFetch(tChVicine, ivec2((riga + i) % ${LARGA}, (riga + i) / ${LARGA}), 0);      // x, z (dal centro), forza, raggio
              if (v.w > 0.0) vChV[i] = vec4(vChCentro.xz + v.xy, v.z * (1.0 - chPresa(vChCentro.xz + v.xy)), v.w);
            }
            vChPropria = instanceColor.g * (1.0 - chPresa(vChCentro.xz));
          #endif`}
        }`)
      .replace("#include <color_vertex>", o.striscia ? "#include <color_vertex>" : "vColor = vec3(1.0);");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        uniform vec3 uChLuce; uniform vec3 uChFaroPos; uniform vec3 uChFaroDir; uniform vec4 uChFaro; uniform vec3 uChFaroCono;
        uniform float uChAdditiva; uniform float uChForza; uniform float uChPrima; uniform float uChNotte;
        ${testa}
        // lampada puntiforme ad altezza h sopra un piano, chiusa a zero al raggio r
        float chDisegno(vec2 d, float h, float r) {
          float d2 = dot(d, d), bordo = max(0.0, 1.0 - d2 / (r * r)), q = 1.0 + d2 / (h * h);
          return bordo * bordo / (q * sqrt(q));
        }`)
      .replace("#include <color_fragment>", o.striscia ? "diffuseColor.rgb *= vec3(1.0, 0.8, 0.56) * vColor.r;" : "#include <color_fragment>")
      .replace("#include <fog_fragment>", `
        ${o.striscia ? `
        // la striscia sta "SOPRA" metri sopra il marciapiede: si cerca il punto di terra che si vede li' sotto. Senza, dietro la striscia
        // finirebbe il piede della vetrina accesa, che moltiplicato diventa una riga bianca
        vec3 vR = vChMondo - cameraPosition;
        float vT = vChUv.y + clamp(${SOPRA_VETRINA.toFixed(2)} / max(-vR.y, 0.05), 0.0, 1.0) * dot(vR.xz, vColor.gb);
        float bordo = clamp(1.0 - vT, 0.0, 1.0) * clamp(1.0 - pow(abs(vChUv.x), 8.0), 0.0, 1.0);
        float disegno = bordo * bordo * (3.0 - 2.0 * bordo) * smoothstep(0.0, 0.15, vT);` : `
        float disegno = chDisegno(vChMondo.xz - vChCentro.xz, ${o.alta.toFixed(2)}, ${o.raggio.toFixed(2)}) * vChPropria;`}
        if (disegno <= 0.0005) discard;
        vec3 lampada = diffuseColor.rgb * uChForza * disegno;
        // lampade vicine (stesso tipo di luce: basta la loro forza) e riserva di luci vere
        float altre = vChLampioni * uChNotte;
        for (int i = 0; i < ${VICINE}; i++) if (vChV[i].w > 0.0) altre += vChV[i].z * uChForza * chDisegno(vChMondo.xz - vChV[i].xy, ${o.alta.toFixed(2)}, vChV[i].w);
        for (int i = 0; i < ${MAX_LUCI_VERE}; i++) {
          vec3 dV = uChVere[i].xyz - vChMondo;
          if (uChVere[i].w > 0.0 && dV.y > 0.0 && dV.y < 14.0) altre += uChVere[i].w * uChVereE[i].x * chDisegno(dV.xz, uChVereE[i].y, uChVereE[i].z);
        }
        vec3 presente = uChLuce + diffuseColor.rgb * altre;
        // luce del faro della moto in questo punto (stessa formula di three.js)
        vec3 vF = vChMondo - uChFaroPos;
        float dF = max(length(vF), 0.5);
        float cF = smoothstep(uChFaroCono.x, uChFaroCono.y, dot(vF, uChFaroDir) / dF);
        float tF = clamp(1.0 - pow(dF / max(uChFaro.w, 1.0), 4.0), 0.0, 1.0);
        presente += uChFaro.rgb * cF * tF * tF * pow(dF, -uChFaroCono.z) * clamp(-vF.y / dF, 0.0, 1.0);
        float nebbiaC = 1.0 - smoothstep(fogNear, fogFar, vFogDepth);
        vec3 volte = min(lampada / max(presente, vec3(0.004)), vec3(${o.striscia ? "7.0" : "150.0"})) * nebbiaC;      // (le strisce possono incrociarsi agli angoli delle case)
        gl_FragColor = vec4(mix(volte, mix(vec3(1.0), diffuseColor.rgb, 0.3) * uChPrima * disegno * nebbiaC, uChAdditiva), 1.0);`);
  };
  // il faro si muove dopo gli aggiornamenti del mondo: la sua posizione si legge all'ultimo momento
  m.onBeforeRender = function () { if (comuni.leggiFaro) comuni.leggiFaro(); };
  m.customProgramCacheKey = function () { return "chiazza" + [o.alta, o.raggio, o.striscia, o.galleria].join(","); };
  materiali.push(m);
  return m;
}
const materiali = [];

// Bassa = additiva (schermo a 8 bit), altrimenti moltiplicativa. Cambia solo lo stato di fusione: nessuna ricompilazione.
export function modoChiazze(additiva) {
  comuni.uChAdditiva.value = additiva ? 1 : 0;
  for (const m of materiali) m.blendSrc = additiva ? THREE.OneFactor : THREE.DstColorFactor;
}

// --- Elenco di tutte le lampade e tabella delle vicine --------------------------------------------------------------
// l = { x, y (terra), z, raggio, forza, illuminamento }. Ritorna il numero della lampada (va nel colore dell'istanza).
const elenco = [], griglia = new Map(), CELLA = 40;
let tabella = null;
export function numeroLampada(l) {
  const n = elenco.length, k = Math.floor(l.x / CELLA) + "," + Math.floor(l.z / CELLA);
  elenco.push(l);
  if (!griglia.has(k)) griglia.set(k, []);
  griglia.get(k).push(n);
  if (tabella) tabella.vecchia = true;
  return n;
}
function vicineA(x, y, z, entro) {
  const cx = Math.floor(x / CELLA), cz = Math.floor(z / CELLA), r = [];
  for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (const n of griglia.get((cx + a) + "," + (cz + b)) || []) {
    const l = elenco[n], d = Math.hypot(l.x - x, l.z - z);
    if (d < entro + l.raggio && Math.abs(l.y - y) < 3) r.push([d, n]);
  }
  return r;
}
// Da chiamare a mondo costruito: per ogni lampada le (al massimo 4) piu' vicine con un numero minore del suo
export function preparaVicine() {
  if (elenco.length === 0 || (tabella && !tabella.vecchia)) return;
  const righe = Math.max(1, Math.ceil(elenco.length * VICINE / LARGA)), d = new Float32Array(LARGA * righe * 4);
  elenco.forEach(function (l, n) {
    const v = vicineA(l.x, l.y, l.z, l.raggio).filter(function (q) { return q[1] < n; }).sort(function (a, b) { return a[0] - b[0]; }).slice(0, VICINE);
    v.forEach(function (q, i) {
      const w = elenco[q[1]];
      d.set([w.x - l.x, w.z - l.z, w.forza * w.illuminamento / l.illuminamento, w.raggio], (n * VICINE + i) * 4);
    });
  });
  if (tabella) tabella.texture.dispose();
  tabella = { texture: new THREE.DataTexture(d, LARGA, righe, THREE.RGBAFormat, THREE.FloatType), vecchia: false };
  tabella.texture.needsUpdate = true;
  comuni.tChVicine.value = tabella.texture;
}
// Illuminamento dei lampioni in un punto (per le strisce delle vetrine, che nascono dopo)
export function luceLampade(x, y, z) {
  let e = 0;
  for (const [d, n] of vicineA(x, y, z, 0)) {
    const l = elenco[n], bordo = Math.max(0, 1 - d * d / (l.raggio * l.raggio));
    e += l.illuminamento * l.forza * bordo * bordo / Math.pow(1 + d * d / (l.alta * l.alta), 1.5);
  }
  return e;
}

// --- Forme --------------------------------------------------------------------------------------------------------------
export function formaChiazza() {
  return new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2);
}

// Matrice di una chiazza stesa sulla strada: o = { x, y, z, raggio, lungo: [dx, dy, dz] direzione della strada con la pendenza }
const _m = new THREE.Matrix4(), _a = new THREE.Vector3(), _b = new THREE.Vector3(), _n = new THREE.Vector3();
export function matriceChiazza(o, m) {
  const l = o.lungo || [0, 0, 1], r = o.raggio * 2;
  _b.set(l[0], l[1], l[2]).normalize();
  _a.set(_b.z, 0, -_b.x).normalize();
  _n.crossVectors(_b, _a);
  if (_n.y < 0) { _n.negate(); _a.negate(); }
  return (m || _m).makeBasis(_a.multiplyScalar(r), _n, _b.multiplyScalar(r)).setPosition(o.x, o.y, o.z);
}

// Campo di chiazze all'aperto: solo quelle vicine e inquadrate (istanze_campo.js), una chiamata.
// lista = [{ x, y, z, lungo, raggio, numero, forza }]
export function campoChiazze(lista, materiale, opzioni) {
  if (lista.length === 0) return null;
  const lato = 150, celle = new Map();
  for (const o of lista) {
    const k = Math.floor(o.x / lato) + "," + Math.floor(o.z / lato);
    if (!celle.has(k)) celle.set(k, []);
    celle.get(k).push(o);
  }
  const campo = creaCampo(Object.assign({ nome: "chiazze di luce", ombra: false, ricevi: false, livelli: [{ forma: formaChiazza(), materiale: materiale, da: 0, a: 600, ordine: 2 }] }, opzioni));
  for (const [k, l] of celle) {
    const mat = new Float32Array(l.length * 16), col = new Float32Array(l.length * 3);
    l.forEach(function (o, i) {
      matriceChiazza(o).toArray(mat, i * 16);
      col[i * 3] = o.numero;
      col[i * 3 + 1] = o.forza;
    });
    campo.aggiungi(k, mat, col, [{ inizio: 0, quanti: l.length }], l[0].raggio * 1.42);
  }
  return campo;
}

// Chiazze ferme in un InstancedMesh semplice: per le gallerie (aggiungiOpere), dove grafica/gallerie.js copia le istanze gia' scritte
export function meshChiazze(lista, materiale) {
  const mesh = new THREE.InstancedMesh(formaChiazza(), materiale, lista.length), c = new THREE.Color(), m = new THREE.Matrix4();
  lista.forEach(function (o, i) {
    mesh.setMatrixAt(i, matriceChiazza(o, m));
    c.r = o.numero; c.g = o.forza; c.b = 0;
    mesh.setColorAt(i, c);
  });
  mesh.computeBoundingSphere();
  mesh.renderOrder = 2;
  mesh.name = "chiazze-galleria";
  return mesh;
}
