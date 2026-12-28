// CAMPO DI ISTANZE: tante copie di un oggetto sparse per la regione, disegnate con UNA chiamata per forma.
// Proprietario: subagent 1 (istanze). Usato da alberi, erba, sassi, cartelli, arredo, lampioni, paletti...
//
// Come funziona
//  - gli oggetti stanno in memoria divisi in celle e blocchi (matrici e tinte gia' pronte);
//  - quando la telecamera si sposta di qualche metro o gira di qualche grado, si scelgono i blocchi vicini e dentro
//    l'inquadratura (culling per blocchi) e si copiano in fila in un solo InstancedMesh per livello di dettaglio (LOD);
//  - ogni istanza decide da sola, nel programma della scheda video, se tocca al suo livello (distanza dalla telecamera):
//    tra un livello e l'altro, e al limite della distanza, si dissolve a puntini (dithering) invece di sparire di colpo.
//    Nessuna trasparenza da ordinare; due livelli vicini usano puntini complementari, quindi non si vedono buchi.
// Copiare le matrici costa pochi centesimi di millisecondo e succede solo quando la vista cambia davvero.

import * as THREE from "three";

const PASSO = 6;                         // metri: si riscelgono i blocchi quando la telecamera si e' spostata di tanto
const GIRO = 7 * Math.PI / 180;          // ... o e' girata di tanto
const RITARDO = 200;                     // ms: un campo cambiato mentre si guida (cella nuova in fondo) si riscrive al massimo cosi' spesso
const SEMPRE_CON_OMBRA = 110;            // metri: chi fa ombra si tiene anche fuori dall'inquadratura (l'ombra puo' entrarci)

// Valori comuni, scritti da istanze.js (tabella PRESET): valgono per tutti i campi
export const parametri = {
  dissolvenza: true,
  distanza: 1,          // moltiplica le distanze degli oggetti piccoli
  sfuma: 0.16,          // larghezza della dissolvenza (parte della distanza del livello)
  alberi: { ricco: 50, vicino: 100, medio: 350, cespugli: 220, ombreBosco: true },
  erba: { raggio: 1.6, densita: 1.8 },
  natura: { raggio: 240, densita: 1 }
};

// Punto da cui si guarda (serve anche a chi muove cabine e vetture: lontano non si aggiornano)
export const vista = { x: 0, y: 0, z: 0, pronta: false, piani: [], ultimaDir: new THREE.Vector3(), fov: 0, aspetto: 0 };

const campi = [];
const lodDi = new Map();                 // materiale -> uniforme uLod (non in userData: clone() lo romperebbe)

// Numeri casuali con seme fisso: la stessa cella ha sempre gli stessi oggetti
export function casuale(seme) {
  let s = seme >>> 0;
  return function () {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

// --- Dissolvenza nello shader -------------------------------------------------------------------------------------
// uLod = (inizio entrata, fine entrata, inizio uscita, fine uscita) in metri dalla telecamera, sul piano.
// Con le istanze la distanza e' quella dell'oggetto (sfuma tutto insieme) e chi e' fuori dal livello non arriva nemmeno ai
// pixel; con le forme uniche (righe e marciapiedi di un pezzo di strada) e' quella del punto.
export function dissolvi(materiale, uLod) {
  if (lodDi.has(materiale)) return lodDi.get(materiale);
  const gamma = uLod || { value: new THREE.Vector4(-2, -1, 1e8, 1e9) };
  const precedente = materiale.onBeforeCompile;
  // Chiave precedente: se il materiale ne ha una sua (vento, PBR...) si richiama la FUNZIONE a ogni uso, perche' con i materiali
  // PBR cambia con la qualita'; se ha solo quella di serie (il testo di onBeforeCompile) si fissa adesso, prima di avvolgerlo.
  const chiavePropria = Object.prototype.hasOwnProperty.call(materiale, "customProgramCacheKey") ? materiale.customProgramCacheKey : null;
  const chiaveFissa = chiavePropria ? "" : materiale.customProgramCacheKey();
  materiale.onBeforeCompile = function (shader, disegnatore) {
    if (precedente) precedente(shader, disegnatore);
    shader.uniforms.uLod = gamma;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nuniform vec4 uLod;\nvarying vec2 vSfuma;")
      .replace("#include <project_vertex>", `#include <project_vertex>
        {
          #ifdef USE_INSTANCING
            vec2 pLod = (modelMatrix * vec4(instanceMatrix[3].xyz, 1.0)).xz;
          #else
            vec2 pLod = (modelMatrix * vec4(transformed, 1.0)).xz;
          #endif
          float dLod = distance(pLod, cameraPosition.xz);
          vSfuma = vec2(clamp((dLod - uLod.x) / max(uLod.y - uLod.x, 0.001), 0.0, 1.0), clamp((uLod.w - dLod) / max(uLod.w - uLod.z, 0.001), 0.0, 1.0));
          #ifdef USE_INSTANCING
            if (min(vSfuma.x, vSfuma.y) <= 0.0) gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
          #endif
        }`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vSfuma;")
      .replace("#include <clipping_planes_fragment>", `#include <clipping_planes_fragment>
        #ifdef DISSOLVENZA
          if (min(vSfuma.x, vSfuma.y) < 1.0) {
            float nSfuma = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715))));
            if (nSfuma >= vSfuma.y || nSfuma < 1.0 - vSfuma.x) discard;
          }
        #endif`);
  };
  materiale.customProgramCacheKey = function () { return (chiavePropria ? chiavePropria.call(this) : chiaveFissa) + "|lod"; };
  materiale.defines = materiale.defines || {};
  if (parametri.dissolvenza) materiale.defines.DISSOLVENZA = "";
  lodDi.set(materiale, gamma);
  return gamma;
}

export function scriviLod(uLod, da, a) {
  const s = parametri.dissolvenza ? parametri.sfuma : 0;
  if (da > 0) uLod.value.x = da * (1 - s), uLod.value.y = da; else uLod.value.x = -2, uLod.value.y = -1;
  uLod.value.z = a * (1 - s);
  uLod.value.w = a;
}

// --- Il campo ------------------------------------------------------------------------------------------------------
// opzioni:
//   nome, genitore (scena o gruppo), ombra (fa ombra), ricevi (riceve ombra), scalaDistanza (false = distanze gia' finali)
//   livelli: [{ forma, materiale, da, a, ombra }]  distanze in metri; piu' livelli possono anche stare insieme
//            (palo + pannello + retro di un cartello: stesse posizioni, forme e materiali diversi)
export function creaCampo(opzioni) {
  const o = Object.assign({ nome: "campo", genitore: null, ombra: false, ricevi: true, scalaDistanza: true, posti: 32 }, opzioni);
  const campo = { nome: o.nome, celle: new Map(), livelli: [], sporco: true, scelto: -1e9, totale: 0, disegnate: 0, ms: 0, scelte: 0 };

  for (const l of o.livelli) {
    const liv = { da: l.da || 0, a: l.a, daVera: 0, aVera: 0, posti: o.posti, uLod: dissolvi(l.materiale), ombra: l.ombra === undefined ? o.ombra : l.ombra, mesh: null };
    const mesh = new THREE.InstancedMesh(l.forma, l.materiale, liv.posti);
    // il colore c'e' sempre: se comparisse dopo, il programma della scheda video andrebbe ricompilato durante la guida
    mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(liv.posti * 3).fill(1), 3);
    mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    mesh.instanceColor.setUsage(THREE.DynamicDrawUsage);
    mesh.count = 0;
    mesh.visible = false;
    mesh.name = "campo-" + o.nome;
    mesh.userData.campo = true;
    mesh.castShadow = liv.ombra;
    mesh.receiveShadow = o.ricevi;
    mesh.matrixAutoUpdate = false;
    mesh.frustumCulled = false;      // l'inquadratura e' gia' stata controllata blocco per blocco, qui sotto
    if (l.ordine) mesh.renderOrder = l.ordine;
    liv.mesh = mesh;
    campo.livelli.push(liv);
    if (o.genitore) o.genitore.add(mesh);
  }

  campo.ricalcola = function () {
    const k = o.scalaDistanza ? parametri.distanza : 1;
    for (const l of campo.livelli) {
      l.daVera = l.da * k;
      l.aVera = l.a * k;
      scriviLod(l.uLod, l.daVera, l.aVera);
    }
    campo.sporco = true;
  };
  campo.distanze = function (elenco) {
    for (let i = 0; i < elenco.length; i++) { campo.livelli[i].da = elenco[i][0]; campo.livelli[i].a = elenco[i][1]; }
    campo.ricalcola();
  };

  // Aggiunge una cella: mat (16 numeri per istanza) e col (3 per istanza, o null) restano di chi chiama e non si copiano.
  // blocchi = [{ inizio, quanti }]: tratti di istanze vicine tra loro; il cerchio che li contiene si calcola qui.
  campo.aggiungi = function (chiave, mat, col, blocchi, raggioForma) {
    const cella = { mat: mat, col: col, blocchi: [], x: 0, z: 0, r: 0, n: 0 };
    let minX = Infinity, maxX = -Infinity, minZ = Infinity, maxZ = -Infinity;
    for (const b of blocchi) {
      if (b.quanti === 0) continue;
      let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity, z0 = Infinity, z1 = -Infinity;
      for (let i = b.inizio; i < b.inizio + b.quanti; i++) {
        const x = mat[i * 16 + 12], y = mat[i * 16 + 13], z = mat[i * 16 + 14];
        if (x < x0) x0 = x; if (x > x1) x1 = x;
        if (y < y0) y0 = y; if (y > y1) y1 = y;
        if (z < z0) z0 = z; if (z > z1) z1 = z;
      }
      const rf = raggioForma || 3;
      cella.blocchi.push({
        inizio: b.inizio, quanti: b.quanti, x: (x0 + x1) / 2, y: (y0 + y1) / 2, z: (z0 + z1) / 2,
        piano: Math.hypot(x1 - x0, z1 - z0) / 2, r: Math.hypot(x1 - x0, y1 - y0, z1 - z0) / 2 + rf
      });
      cella.n += b.quanti;
      if (x0 < minX) minX = x0; if (x1 > maxX) maxX = x1;
      if (z0 < minZ) minZ = z0; if (z1 > maxZ) maxZ = z1;
    }
    if (cella.n === 0) return;
    cella.x = (minX + maxX) / 2;
    cella.z = (minZ + maxZ) / 2;
    cella.r = Math.hypot(maxX - minX, maxZ - minZ) / 2;
    campo.togli(chiave);
    campo.celle.set(chiave, cella);
    campo.totale += cella.n;
    campo.sporco = true;
  };
  campo.togli = function (chiave) {
    const c = campo.celle.get(chiave);
    if (!c) return;
    campo.celle.delete(chiave);
    campo.totale -= c.n;
    campo.sporco = true;
  };
  campo.svuota = function () { campo.celle.clear(); campo.totale = 0; campo.sporco = true; };

  campo.seleziona = function () {
    campo.sporco = false;
    campo.disegnate = 0;
    for (const l of campo.livelli) {
      const da = l.daVera * (1 - parametri.sfuma) - PASSO, a = l.aVera + PASSO;
      nTratti = 0;
      let n = 0;
      for (const cella of campo.celle.values()) {
        const dc = Math.hypot(cella.x - vista.x, cella.z - vista.z);
        if (dc - cella.r > a || dc + cella.r < da) continue;
        for (const b of cella.blocchi) {
          const d = Math.hypot(b.x - vista.x, b.z - vista.z);
          if (d - b.piano > a || d + b.piano < da) continue;
          if (!(l.ombra && d - b.piano < SEMPRE_CON_OMBRA) && !inquadrato(b, d)) continue;
          const ultimo = nTratti > 0 ? tratti[nTratti - 1] : null;
          if (ultimo && ultimo.cella === cella && ultimo.inizio + ultimo.quanti === b.inizio) ultimo.quanti += b.quanti;
          else {
            // i tratti si riusano: nessun oggetto nuovo da raccogliere (niente pause del garbage collector)
            const t = tratti[nTratti] || (tratti[nTratti] = { cella: null, inizio: 0, quanti: 0 });
            t.cella = cella; t.inizio = b.inizio; t.quanti = b.quanti;
            nTratti++;
          }
          n += b.quanti;
        }
      }
      scriviIstanze(l, n);
      campo.disegnate += n;
    }
  };

  campo.ricalcola();
  campi.push(campo);
  return campo;
}

const tratti = [];
let nTratti = 0;

function scriviIstanze(l, n) {
  const mesh = l.mesh;
  mesh.count = n;
  mesh.visible = n > 0;
  if (n === 0) return;
  if (n > l.posti) {
    // piu' posto (a scatti larghi: succede poche volte per partita). dispose() libera i vecchi buffer della scheda video
    mesh.dispose();
    l.posti = Math.ceil(n * 1.4 / 32) * 32;
    mesh.instanceMatrix = new THREE.InstancedBufferAttribute(new Float32Array(l.posti * 16), 16).setUsage(THREE.DynamicDrawUsage);
    mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(l.posti * 3), 3).setUsage(THREE.DynamicDrawUsage);
  }
  const m = mesh.instanceMatrix, c = mesh.instanceColor;
  let k = 0;
  for (let i = 0; i < nTratti; i++) {
    const t = tratti[i], mat = t.cella.mat, col = t.cella.col;
    copia(mat, t.inizio * 16, t.quanti * 16, m.array, k * 16);
    if (col) copia(col, t.inizio * 3, t.quanti * 3, c.array, k * 3);
    else c.array.fill(1, k * 3, (k + t.quanti) * 3);
    k += t.quanti;
  }
  m.clearUpdateRanges(); m.addUpdateRange(0, n * 16); m.needsUpdate = true;
  c.clearUpdateRanges(); c.addUpdateRange(0, n * 3); c.needsUpdate = true;
}

// Copia "n" numeri: per pochi numeri il ciclo costa meno di subarray + set
function copia(da, i, n, a, j) {
  if (n > 400) a.set(da.subarray(i, i + n), j);
  else for (const fine = i + n; i < fine; i++, j++) a[j] = da[i];
}

// Il blocco si vede, o si vedrebbe prima della prossima scelta (margine per lo spostamento e per il giro)?
function inquadrato(b, d) {
  const r = b.r + PASSO + d * GIRO * 1.2;
  for (const p of vista.piani) if (p.normal.x * b.x + p.normal.y * b.y + p.normal.z * b.z + p.constant < -r) return false;
  return true;
}

const tronco = new THREE.Frustum(), proiezione = new THREE.Matrix4(), direzione = new THREE.Vector3(), posizione = new THREE.Vector3();

// Ogni fotogramma, prima del disegno (da istanze.js)
export function aggiornaCampi(telecamera) {
  telecamera.updateMatrixWorld();
  posizione.setFromMatrixPosition(telecamera.matrixWorld);
  telecamera.getWorldDirection(direzione);
  const cambiata = !vista.pronta || Math.hypot(posizione.x - vista.x, posizione.y - vista.y, posizione.z - vista.z) > PASSO ||
    direzione.dot(vista.ultimaDir) < Math.cos(GIRO) || telecamera.fov !== vista.fov || telecamera.aspect !== vista.aspetto;
  if (cambiata) {
    vista.x = posizione.x; vista.y = posizione.y; vista.z = posizione.z;
    vista.ultimaDir.copy(direzione);
    vista.fov = telecamera.fov; vista.aspetto = telecamera.aspect;
    vista.pronta = true;
    tronco.setFromProjectionMatrix(proiezione.multiplyMatrices(telecamera.projectionMatrix, telecamera.matrixWorldInverse));
    vista.piani = tronco.planes.slice(0, 4);   // i quattro lati: vicino e lontano li fa la distanza
  }
  for (const c of campi) {
    const adesso = performance.now();
    if (c.totale === 0 && !c.sporco) continue;
    if (!cambiata && !(c.sporco && adesso - c.scelto > RITARDO)) continue;
    c.scelto = adesso;
    c.seleziona();
    c.ms += performance.now() - adesso;
    c.scelte++;
  }
}

// Dopo un cambio di qualita' o dell'interruttore: distanze, sfumature e (solo se serve) programmi
export function reimpostaCampi() {
  for (const m of lodDi.keys()) {
    const accesa = m.defines.DISSOLVENZA !== undefined;
    if (accesa === parametri.dissolvenza) continue;
    if (parametri.dissolvenza) m.defines.DISSOLVENZA = ""; else delete m.defines.DISSOLVENZA;
    m.needsUpdate = true;
  }
  for (const c of campi) c.ricalcola();
  for (const n of nastri) scriviLod(n.uLod, 0, n.a * parametri.distanza);
}

// Forme uniche divise in pezzi (righe, marciapiedi, guardrail di un chilometro di strada): oltre "a" metri si dissolvono.
// Chi disegna i pezzi li nasconde del tutto quando sono piu' lontani di "a" x parametri.distanza.
const nastri = [];
export function dissolviNastro(materiale, a) {
  const nuovo = !lodDi.has(materiale);
  const uLod = dissolvi(materiale);
  if (nuovo) nastri.push({ uLod: uLod, a: a });
  scriviLod(uLod, 0, a * parametri.distanza);
  return materiale;
}

export function elencoCampi() {
  return campi.map(function (c) { return { nome: c.nome, totale: c.totale, disegnate: c.disegnate, celle: c.celle.size, scelte: c.scelte, ms: +c.ms.toFixed(1) }; });
}

// --- Oggetti fissi (cartelli, arredo, paletti) ---------------------------------------------------------------------
const _m = new THREE.Matrix4(), _q = new THREE.Quaternion(), _p = new THREE.Vector3(), _s = new THREE.Vector3(), _asse = new THREE.Vector3(0, 1, 0);

// oggetti [{ x, y, z, angolo, s, sx, sy, sz, colore }] -> matrici ordinate per blocchi da "lato" metri.
// tinta > 0: ogni copia e' un po' piu' chiara o scura (sempre uguale: dipende dalla posizione)
export function preparaOggetti(oggetti, lato, tinta) {
  const blocchi = new Map();
  for (const o of oggetti) {
    const k = Math.floor(o.x / lato) + "," + Math.floor(o.z / lato);
    let l = blocchi.get(k);
    if (!l) { l = []; blocchi.set(k, l); }
    l.push(o);
  }
  const mat = new Float32Array(oggetti.length * 16);
  const _c = new THREE.Color();
  const col = tinta > 0 || oggetti[0].colore !== undefined ? new Float32Array(oggetti.length * 3) : null;
  const elenco = [];
  let i = 0;
  for (const lista of blocchi.values()) {
    elenco.push({ inizio: i, quanti: lista.length });
    for (const o of lista) {
      const s = o.s || 1;
      _m.compose(_p.set(o.x, o.y, o.z), _q.setFromAxisAngle(_asse, o.angolo || 0), _s.set(o.sx || s, o.sy || s, o.sz || s));
      _m.toArray(mat, i * 16);
      if (col) {
        const h = Math.abs(Math.sin(o.x * 12.9898 + o.z * 78.233) * 43758.5453) % 1, h2 = (h * 97.13) % 1;
        const v = 1 + (h - 0.5) * 2 * tinta;
        col[i * 3] = v * (1 + (h2 - 0.5) * tinta * 0.5);
        col[i * 3 + 1] = v;
        col[i * 3 + 2] = v * (1 - (h2 - 0.5) * tinta * 0.5);
        if (o.colore !== undefined) {
          _c.set(o.colore);
          col[i * 3] *= _c.r; col[i * 3 + 1] *= _c.g; col[i * 3 + 2] *= _c.b;
        }
      }
      i++;
    }
  }
  return { mat: mat, col: col, blocchi: elenco };
}

// Campo di oggetti che non cambiano mai. Opzioni di creaCampo piu': lato (blocchi, metri), tinta, raggioForma
export function campoFisso(oggetti, opzioni) {
  if (oggetti.length === 0) return null;
  const d = preparaOggetti(oggetti, opzioni.lato || 100, opzioni.tinta || 0);
  const campo = creaCampo(opzioni);
  // celle da mille metri di blocchi: chi e' lontano si salta tutto insieme
  const grandi = new Map();
  for (const b of d.blocchi) {
    const k = Math.floor(d.mat[b.inizio * 16 + 12] / 1000) + "," + Math.floor(d.mat[b.inizio * 16 + 14] / 1000);
    let l = grandi.get(k);
    if (!l) { l = []; grandi.set(k, l); }
    l.push(b);
  }
  for (const [k, l] of grandi) campo.aggiungi(k, d.mat, d.col, l, opzioni.raggioForma);
  return campo;
}
