// PBR - lo shader comune. rendiPBR(materiale, opzioni) aggiunge a un MeshStandardMaterial (o Physical) le mappe della
// biblioteca (pbr_texture.js): normale, ruvidita', altezza con occlusione, variazione dell'albedo, macchie, colature.
// Si concatena a onBeforeCompile come aggiungiMeteo: l'ordine delle chiamate non conta.
//
// Livelli (materiali_pbr.js li sceglie dal preset): 0 = spento, il materiale resta quello di prima (Bassa); 1 = Media;
// 2 = Alta: in piu' parallasse da vicinissimo; 3 = Ultra: in piu' antiripetizione, tre piani sfumati, distanze piene.
// COSTO: oltre la "distanza" della ricetta (x DISTANZE del livello) un ramo salta tutte le letture, dopo una sfumatura.
//
// NORMALI: niente tangenti. Ogni mappa da' la pendenza del rilievo lungo i suoi due assi; si somma tutto in "pbrDH" (di quanto
// cambia l'altezza, in metri, da un pixel al vicino) e una sola formula piega la normale. Cosi' il verso e' giusto con
// qualunque proiezione, UV specchiate e facce viste da dietro (convenzione OpenGL: verde = su).

import { uniformiPBR } from "./pbr_texture.js";
import { STRATI, INDICE_STRATO, CHIAROSCURO } from "./pbr_generatori.js";

export const livelloPBR = { valore: 0 };
const registrati = new Set();
const ascoltatori = [];

// Cambia il livello: i programmi si rifanno (solo dal menu, mai durante la guida)
export function impostaLivello(v) {
  if (v === livelloPBR.valore) return;
  livelloPBR.valore = v;
  for (const m of registrati) m.needsUpdate = true;
  for (const f of ascoltatori) f(v);
}
export function alCambioLivello(f) { ascoltatori.push(f); }

// Concatena una modifica al programma di un materiale. chiave() deve cambiare quando cambia il codice generato.
export function concatena(materiale, chiave, modifica) {
  const precedente = materiale.onBeforeCompile;
  const chiavePrec = materiale.customProgramCacheKey;
  const propria = Object.prototype.hasOwnProperty.call(materiale, "customProgramCacheKey");
  materiale.onBeforeCompile = function (shader, disegnatore) {
    if (precedente) precedente.call(this, shader, disegnatore);
    modifica(shader, disegnatore);
  };
  materiale.customProgramCacheKey = function () { return (propria ? chiavePrec.call(this) : "") + chiave(); };
  return materiale;
}

// Quanto vicino bisogna essere per avere il dettaglio, rispetto alla distanza scritta nella ricetta
export const DISTANZE = [0, 0.45, 0.6, 1];
const n3 = function (v) { return Number(v).toFixed(4); };

const INTESTAZIONE = `
  #define PBR_ATTIVO
  uniform sampler2DArray tPbrN;
  uniform sampler2DArray tPbrC;
  uniform sampler2D tPbrRumore;
  uniform vec4 uPbrMedia[${STRATI.length}];
  varying vec3 vPbrPos;
  varying vec3 vPbrNor;
  vec2 pbrDH = vec2(0.0);      // variazione dell'altezza (m) verso il pixel a destra e quello in alto
  float pbrH = 0.6;            // altezza 0-1 (le pozzanghere riempiono i punti bassi)
  float pbrRuv = 0.0;          // correzione della ruvidita'
  float pbrAO = 1.0;
  float pbrVicino = 0.0;
  const float DISTP = PBR_DISTANZA;
  vec3 pbrDx, pbrDy;           // spostamento nello spazio della proiezione da un pixel all'altro
  vec3 pbrVar(vec3 c, int s) { return clamp(c / uPbrMedia[s].rgb, 0.25, 2.4); }
  // pendenza del rilievo (dh/du, dh/dv) dalla normale scritta nella mappa
  vec2 pbrPend(vec4 t) { vec2 n = t.xy * 2.0 - 1.0; return -n / sqrt(max(0.06, 1.0 - dot(n, n))); }
  // Una fetta della biblioteca. Con PBR_DOPPIO la mappa si legge con uno spostamento a caso che cambia a chiazze: la ripetizione
  // sparisce. Due serie (pari e dispari) si alternano; ognuna cambia spostamento solo quando il suo peso e' zero, quindi le
  // derivate automatiche restano giuste e bastano letture semplici (textureGrad costa molto di piu'). La seconda lettura si fa
  // solo nella striscia dove una chiazza sfuma nell'altra.
  void pbrLeggi(int s, vec2 uv, out vec4 n, out vec3 c) {
    #ifdef PBR_DOPPIO
      float k = textureLod(tPbrRumore, uv * 0.083 + float(s) * 0.37, 0.0).r * 7.0;
      float i = floor(k), f = smoothstep(0.38, 0.62, k - i), dispari = mod(i, 2.0);
      float peso = mix(f, 1.0 - f, dispari);                                        // peso della serie dispari
      n = vec4(0.0); c = vec3(0.0);
      if (peso < 0.99) {
        vec3 a = vec3(uv + sin(vec2(3.0, 7.0) * (i + dispari)) * 0.5, float(s));
        n += texture(tPbrN, a) * (1.0 - peso); c += texture(tPbrC, a).rgb * (1.0 - peso);
      }
      if (peso > 0.01) {
        vec3 b = vec3(uv + sin(vec2(3.0, 7.0) * (i + 1.0 - dispari)) * 0.5, float(s));
        n += texture(tPbrN, b) * peso; c += texture(tPbrC, b).rgb * peso;
      }
      if (peso >= 0.99) { n /= peso; c /= peso; } else if (peso <= 0.01) { n /= 1.0 - peso; c /= 1.0 - peso; }
    #else
      n = texture(tPbrN, vec3(uv, float(s)));
      c = texture(tPbrC, vec3(uv, float(s))).rgb;
    #endif
  }
  void pbrLeggiUna(int s, vec2 uv, out vec4 n, out vec3 c) {
    n = texture(tPbrN, vec3(uv, float(s)));
    #ifdef PBR_CHIAROSCURO
      c = uPbrMedia[s].rgb * (n.a * (1.0 / 0.55));
    #else
      c = texture(tPbrC, vec3(uv, float(s))).rgb;
    #endif
  }`;

const VERTICE = function (oggetto) {
  return oggetto ? `
    vPbrPos = transformed;
    #ifdef PBR_CON_NORMALE
      vPbrNor = objectNormal;
    #else
      vPbrNor = vec3(0.0, 1.0, 0.0);
    #endif` : `
    {
      mat4 mPbr = modelMatrix;
      #ifdef USE_INSTANCING
        mPbr = modelMatrix * instanceMatrix;
      #endif
      vPbrPos = (mPbr * vec4(transformed, 1.0)).xyz;
      vPbrNor = mat3(mPbr) * objectNormal;
    }`;
};

// Codice che legge gli strati secondo la proiezione. Scrive pbrDH, pbrH, pbrRuv, pbrAO e modula diffuseColor.
function codiceStrato(o, livello) {
  const s = STRATI[INDICE_STRATO[o.strato]], i1 = INDICE_STRATO[o.strato], k = 1 / (s.metri * o.scala), i2 = o.usurato ? INDICE_STRATO[o.usurato] : -1;
  const usa = `
      pbrH = nP.a;
      pbrRuv += (nP.b - uPbrMedia[sP].a) * ${n3(o.ruvido)} * pbrVicino;
      pbrAO *= mix(1.0, smoothstep(-0.15, 0.55, nP.a), ${n3(o.ao)} * pbrVicino);
      diffuseColor.rgb *= mix(vec3(1.0), pbrVar(cP, sP), ${n3(o.colore)} * pbrVicino);`;
  if (o.proiezione === "terra") {
    return `
    if (pbrVicino > 0.004) {
      int sP = ${i1};
      ${i2 >= 0 ? `if (macB.b > ${n3(o.sogliaUsura)}) sP = ${i2};` : ""}
      vec4 nP; vec3 cP;
      ${livello >= 3 ? "pbrLeggi" : "pbrLeggiUna"}(sP, vPbrPos.xz * ${n3(k)}, nP, cP);
      vec2 g = pbrPend(nP) * ${n3(o.normale)} * pbrVicino;
      pbrDH += vec2(dot(g, pbrDx.xz), dot(g, pbrDy.xz));${usa}
    }`;
  }
  // pareti e oggetti: i due piani piu' rivolti verso la superficie (il terzo pesa pochissimo), con stacco morbido
  return `
    if (pbrVicino > 0.004) {
      ${o.alternativa ? `int sP = ${o.alternativa.se} ? ${INDICE_STRATO[o.alternativa.strato]} : ${i1};` : `const int sP = ${i1};`}
      vec3 aP = abs(normalize(vPbrNor));
      ${livello >= 3 ? "vec3 wP = max(aP - 0.4, 0.0); wP *= wP;" : `// un piano solo, quello piu' rivolto alla superficie; due soltanto nella striscia stretta dove si danno il cambio
      vec3 wP = max(aP / max(aP.x, max(aP.y, aP.z)) - 0.86, 0.0);`} wP /= (wP.x + wP.y + wP.z);
      vec4 nP = vec4(0.0); vec3 cP = vec3(0.0); vec4 nq; vec3 cq; vec2 g;
      if (wP.y > 0.01) {
        pbrLeggiUna(sP, vPbrPos.xz * ${n3(k)}, nq, cq);
        g = pbrPend(nq) * wP.y; pbrDH += vec2(dot(g, pbrDx.xz), dot(g, pbrDy.xz)) * ${n3(o.normale)} * pbrVicino; nP += nq * wP.y; cP += cq * wP.y;
      }
      if (wP.x > 0.01) {
        pbrLeggiUna(sP, vPbrPos.zy * ${n3(k)}, nq, cq);
        g = pbrPend(nq) * wP.x; pbrDH += vec2(dot(g, pbrDx.zy), dot(g, pbrDy.zy)) * ${n3(o.normale)} * pbrVicino; nP += nq * wP.x; cP += cq * wP.x;
      }
      if (wP.z > 0.01) {
        pbrLeggiUna(sP, vPbrPos.xy * ${n3(k)}, nq, cq);
        g = pbrPend(nq) * wP.z; pbrDH += vec2(dot(g, pbrDx.xy), dot(g, pbrDy.xy)) * ${n3(o.normale)} * pbrVicino; nP += nq * wP.z; cP += cq * wP.z;
      }${usa}
    }`;
}

// Mappa disegnata apposta (rilievoDi in pbr_texture.js) con le stesse UV del colore: ciottoli, lastre, tegole...
// Con d.strato la superficie usa invece uno strato della biblioteca con le SUE UV (coppi, piode, sasso, selciato, cubetti): sostituisce
// anche la map del materiale (stesse letture di prima, o meno). d.media = albedo media lineare che aveva la map.
function codiceDisegno(d, livello) {
  const n = d.strato ? INDICE_STRATO[d.strato] : -1, m = d.strato ? STRATI[n].metri : 0;
  const rilievo = function (uv) { return d.strato ? `texture(tPbrN, vec3(${uv}, ${n}.0))` : `texture2D(tPbrD, ${uv})`; };
  const base = d.strato ? `(vMapUv * vec2(${n3(d.metriX / m)}, ${n3(d.metriY / m)}))` : "vMapUv";
  if (d.strato) d = Object.assign({}, d, { metriX: m, metriY: m });
  const parallasse = livello >= 2 && d.parallasse > 0, finoA = livello >= 3 ? 22 : 8, dist = d.distanza * DISTANZE[livello];
  return {
    mappa: `
    #ifdef USE_MAP
      vec2 pbrUv0 = ${base}, pbrUv = pbrUv0;
      vec2 pbrUvX = dFdx(pbrUv0), pbrUvY = dFdy(pbrUv0);
      float pbrVicinoD = 1.0 - smoothstep(${n3(dist * 0.4)}, ${n3(dist)}, length(vViewPosition));
      ${parallasse ? `
      float pbrVicinoP = 1.0 - smoothstep(${n3(finoA * 0.4)}, ${n3(finoA)}, length(vViewPosition));
      if (pbrVicinoP > 0.0) {
        // parallasse: il raggio entra nel rilievo e la UV scorre di quanto il punto visto sta sotto la cima
        vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition), nG = normalize(cross(sx, sy)), r = normalize(-vViewPosition);
        float giu = max(0.22, abs(dot(r, nG)));
        vec3 rt = (r - nG * dot(r, nG)) / giu;
        vec3 r1 = cross(sy, nG), r2 = cross(nG, sx); float dt = dot(sx, r1);
        vec2 passo = (dot(rt, r1) * pbrUvX + dot(rt, r2) * pbrUvY) / (abs(dt) > 1e-12 ? dt : 1e-12) * ${n3(d.parallasse)} * pbrVicinoP;
        float hP = ${rilievo("pbrUv")}.a;
        ${livello >= 3 ? `hP = mix(hP, ${rilievo("pbrUv0 + passo * (1.0 - hP)")}.a, 0.6);` : ""}
        pbrUv = pbrUv0 + passo * (1.0 - hP);
      }` : ""}
      ${d.strato ? `diffuseColor.rgb *= pbrVar(texture(tPbrC, vec3(pbrUv, ${n}.0)).rgb, ${n}) * vec3(${d.media.map(n3).join(", ")});` : "diffuseColor *= texture2D(map, pbrUv);"}
    #endif`,
    colore: `
    #ifdef USE_MAP
      if (pbrVicinoD > 0.004) {
        vec4 nD4 = ${rilievo("pbrUv")};
        vec2 g = pbrPend(nD4) * vec2(${n3(d.metriX)}, ${n3(d.metriY)}) * ${n3(d.normale === undefined ? 1 : d.normale)} * pbrVicinoD;
        pbrDH += vec2(dot(g, pbrUvX), dot(g, pbrUvY));
        pbrH = nD4.a;
        pbrRuv += (nD4.b - ${d.strato ? `uPbrMedia[${n}].a` : n3(d.ruvidaMedia || 0.8)}) * pbrVicinoD;
        pbrAO *= mix(1.0, smoothstep(-0.25, 0.7, nD4.a), pbrVicinoD);
      }
    #endif`
  };
}

const BASE = {
  strato: null, proiezione: "terra", scala: 1, normale: 1, colore: 0.6, ruvido: 1, ao: 0.6, distanza: 70,
  macchie: 0.25, colature: 0, usurato: null, sogliaUsura: 0.66, disegno: null, codice: null, extra: "", cielo: 1, nome: ""
};

// opzioni:
//  strato      nome in STRATI (asfalto, cemento, intonaco, erba, terra, roccia, ghiaia, granito, legno, corteccia, metallo)
//  proiezione  "terra" = dall'alto (strade, piazze), "pareti" = tre piani nel mondo (muri, rocce), "oggetto" = tre piani nello
//              spazio dell'oggetto (tutto cio' che si muove o e' piccolo)
//  scala       > 1 = disegno piu' grande       normale, colore, ruvido, ao = forza di ogni mappa (0 = spenta)
//  distanza    metri entro cui si legge il dettaglio (sfuma da 0.35 x distanza)
//  macchie     variazione dell'albedo a grande scala     colature = strisce di sporco sulle superfici verticali
//  scalaMedia  frequenza (1/m) della seconda scala delle macchie (di norma 32 m; il terreno usa 6 m)
//  usurato     strato che sostituisce il primo a chiazze (asfaltoRovinato), sogliaUsura 0-1 = quanto e' raro
//  cielo       quanto riflette il cielo (0-1): basso per cio' che sta sempre al chiuso (gallerie)
//  alternativa { strato, se: "condizione GLSL" } = un altro strato dove vale la condizione (proiezioni pareti e oggetto)
//  disegno     { uniform: rilievoDi(...), metriX, metriY (metri per unita' di UV), parallasse (m), distanza, normale, ruvidaMedia }
//              oppure { strato, media: [r, g, b], metriX, metriY, parallasse... } = uno strato della biblioteca al posto della map
//  soloUltra   true = lo strato si aggiunge al disegno solo in Ultra (due letture in meno in Alta)
//  codice(livello)  GLSL proprio al posto della lettura dello strato (terreno, facciate); extra = GLSL dopo il colore
export function rendiPBR(materiale, opzioni) {
  const o = Object.assign({}, BASE, opzioni);
  registrati.add(materiale);
  materiale.addEventListener("dispose", function () { registrati.delete(materiale); });
  const firma = "|pbr" + JSON.stringify(o, function (k, v) { return k === "uniform" || k === "uniformi" ? undefined : typeof v === "function" ? (o.nome || String(v).length) : v; });
  return concatena(materiale, function () { return firma + livelloPBR.valore; }, function (shader) {
    const livello = livelloPBR.valore;
    // Le uniform si aggiungono SEMPRE, anche a livello 0: quando si torna a un livello gia' usato three.js riprende il
    // programma pronto ma tiene le uniform dell'ultima compilazione (senza, Alta -> Bassa -> Alta faceva sparire il mondo).
    Object.assign(shader.uniforms, { tPbrN: uniformiPBR.tPbrN, tPbrC: uniformiPBR.tPbrC, tPbrRumore: uniformiPBR.tPbrRumore, uPbrMedia: uniformiPBR.uPbrMedia });
    if (o.disegno && o.disegno.uniform) shader.uniforms.tPbrD = o.disegno.uniform;
    if (o.uniformi) Object.assign(shader.uniforms, o.uniformi);
    if (livello === 0) return;
    const oggetto = o.proiezione === "oggetto", disegno = o.disegno ? codiceDisegno(Object.assign({ distanza: 60, parallasse: 0 }, o.disegno), livello) : null;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\n#define PBR_CON_NORMALE\nvarying vec3 vPbrPos;\nvarying vec3 vPbrNor;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>" + VERTICE(oggetto));
    let f = shader.fragmentShader;
    f = f.replace("#include <common>", "#include <common>\n" + (livello >= 3 ? "#define PBR_DOPPIO\n" : (CHIAROSCURO.includes(o.strato) ? "#define PBR_CHIAROSCURO\n" : "")) +
      "#define PBR_DISTANZA " + n3(o.distanza * DISTANZE[livello]) + "\n" + INTESTAZIONE + (disegno && !o.disegno.strato ? "\nuniform sampler2D tPbrD;" : "") + (o.testa || ""));
    if (disegno) f = f.replace("#include <map_fragment>", disegno.mappa);
    f = f.replace("#include <color_fragment>", `#include <color_fragment>
      ${oggetto ? "pbrDx = dFdx(vPbrPos); pbrDy = dFdy(vPbrPos);" : `
      // derivate dalla posizione rispetto alla telecamera: a 10 km dal centro quelle della posizione nel mondo tremano
      pbrDx = dFdx(-vViewPosition) * mat3(viewMatrix); pbrDy = dFdy(-vViewPosition) * mat3(viewMatrix);`}
      float distP = length(vViewPosition);
      pbrVicino = 1.0 - smoothstep(DISTP * 0.35, DISTP, distP);
      vec2 pianoP = ${o.proiezione === "terra" ? "vPbrPos.xz" : "vec2(vPbrPos.x + vPbrPos.z, vPbrPos.y)"};
      vec4 macA = texture2D(tPbrRumore, pianoP * ${oggetto ? "0.21" : "0.0047"});
      // la seconda scala delle macchie si legge solo entro 160 m, poi sfuma nella prima (90 m in Media e Alta)
      vec4 macB = macA.garb;
      float mezzoP = 1.0 - smoothstep(${livello >= 3 ? "90.0, 160.0" : "45.0, 90.0"}, distP);
      if (mezzoP > 0.0) macB = mix(macB, texture2D(tPbrRumore, pianoP.yx * ${o.scalaMedia || (oggetto ? "0.9" : "0.031")}), mezzoP);
      float macchiaP = macA.r * 0.55 + macB.g * 0.45 - 0.5;
      diffuseColor.rgb *= 1.0 + macchiaP * ${n3(o.macchie * 1.5)};
      pbrRuv += macchiaP * ${n3(o.ruvido * 0.16)};
      ${disegno ? disegno.colore : ""}
      ${o.codice ? o.codice(livello) : (o.strato && !(o.soloUltra && livello < 3) ? codiceStrato(o, livello) : "")}
      ${o.colature > 0 ? `
      {
        // sporco che cola: strisce strette in orizzontale e lunghe in verticale, solo sulle superfici in piedi
        float verticale = (1.0 - smoothstep(0.25, 0.6, abs(normalize(vPbrNor).y))) * mezzoP;
        float cola = verticale > 0.0 ? texture2D(tPbrRumore, vec2(pianoP.x * 0.29, pianoP.y * 0.017)).b * 0.8 + macB.g * 0.2 : 0.0;
        cola = smoothstep(0.5, 0.82, cola) * verticale * ${n3(o.colature)};
        diffuseColor.rgb *= mix(vec3(1.0), vec3(0.56, 0.55, 0.5), cola);
        pbrRuv += cola * 0.06;
      }` : ""}
      ${o.extra}`);
    f = f.replace("#include <roughnessmap_fragment>", `#include <roughnessmap_fragment>
      roughnessFactor = clamp(roughnessFactor + pbrRuv, 0.045, 1.0);`);
    f = f.replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
      if (abs(pbrDH.x) + abs(pbrDH.y) > 0.0) {
        vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition);
        vec3 r1 = cross(sy, normal), r2 = cross(normal, sx);
        float dt = dot(sx, r1);
        normal = normalize(abs(dt) * normal - sign(dt) * (pbrDH.x * r1 + pbrDH.y * r2));
      }`);
    f = f.replace("#include <aomap_fragment>", `#include <aomap_fragment>
      reflectedLight.indirectDiffuse *= pbrAO;
      reflectedLight.indirectSpecular *= pbrAO * ${n3(o.cielo)};
      reflectedLight.directDiffuse *= mix(1.0, pbrAO, 0.35);   // il fondo delle fughe prende meno luce anche al sole`);
    shader.fragmentShader = f;
  });
}

// Erba e fogliame a piani incrociati: le due facce del piano devono prendere la stessa luce (la normale della geometria
// guarda in alto; three.js sulle facce viste da dietro la gira verso terra e meta' dei ciuffi diventava nera)
export function normaleUnica(materiale) {
  return concatena(materiale, function () { return "|unica"; }, function (shader) {
    shader.fragmentShader = shader.fragmentShader.replace("#include <normal_fragment_begin>", "#include <normal_fragment_begin>\n  normal = normalize(vNormal);\n  nonPerturbedNormal = normal;");
  });
}
