// Dettaglio delle superfici. Qualita' Bassa: macchie di colore a grande scala, grana fine, variazione di lucidita' e un rilievo
// (bump) calcolato dalla scheda video, cosi' asfalto, marciapiedi e prati non sono piani lisci con una texture sopra.
// Tutto sfuma con la distanza dalla telecamera (niente sfarfallio lontano). Si concatena a onBeforeCompile
// come aggiungiMeteo, quindi va bene chiamarlo prima o dopo.

import { concatena, rendiPBR, livelloPBR } from "./grafica/pbr_shader.js";
import { rilievoDi } from "./grafica/pbr_texture.js";

// Dalla qualita' Media in su ogni superficie (chiamata per nome) usa le mappe PBR della biblioteca (grafica/pbr_*.js):
// strato, proiezione e forza delle mappe. In Bassa, o con "Materiali: rilievo, usura e sporco" spento, resta il dettaglio
// leggero calcolato qui sotto. "disegno" = la superficie ha un disegno suo (ciottoli, lastre...): il rilievo si ricava da quello.
const CONSUMO = function (quanto) {
  // vernice consumata: a chiazze si vede l'asfalto sotto (si mescola il colore: niente bordi che sfarfallano)
  return `{
        float cons = texture2D(tPbrRumore, vPbrPos.xz * 0.83).b * 0.5 + texture2D(tPbrRumore, vPbrPos.xz * 3.1).g * 0.35 + (1.0 - pbrH) * 0.3 * pbrVicino;
        cons = smoothstep(${(0.78 - quanto).toFixed(3)}, ${(0.92 - quanto).toFixed(3)}, cons);
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.085, 0.085, 0.088), cons * 0.82);
        pbrRuv += cons * 0.22;
      }`;
};
const CARREGGIATA = `
      #ifdef USE_MAP
      {
        // al centro delle corsie (0.27 e 0.73, come nel disegno dell'asfalto) le ruote lucidano; ai bordi resta polvere chiara
        float u = fract(vMapUv.x), ruote = (abs(u - 0.5) - 0.23) / 0.1;
        ruote = exp(-ruote * ruote) * (0.5 + macB.a * 0.8);
        pbrRuv -= ruote * 0.09;
        float bordo = smoothstep(0.43, 0.5, abs(u - 0.5)) * (0.3 + macB.r * 0.9);
        diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.rgb * vec3(1.32, 1.26, 1.14), bordo * 0.55);
      }
      #endif`;
// la volta e le pareti ricevono la luce delle lampade rimandata dall'asfalto (il cielo qui non arriva)
const LUCE_GALLERIA = `
      totalEmissiveRadiance += diffuseColor.rgb * vec3(0.2, 0.19, 0.165) * (0.8 - 0.4 * normalize(vPbrNor).y * (gl_FrontFacing ? 1.0 : -1.0));`;
const PORFIDO = { fuga: [0x5b, 0x54, 0x50], tondo: 4, metriX: 6, metriY: 6, alto: 0.016, liscio: 0.62, ruvida: 0.95 };
const NOMI = {
  "asfalto": { strato: "asfalto", usurato: "asfaltoRovinato", sogliaUsura: 0.67, colore: 0.75, normale: 1.1, macchie: 0.3, ao: 0.5, extra: CARREGGIATA },
  "galleria": { strato: "asfalto", usurato: "asfaltoRovinato", sogliaUsura: 0.78, colore: 0.7, normale: 1, macchie: 0.35, ao: 0.4, cielo: 0.25, extra: CARREGGIATA },
  "righe": { strato: "asfalto", colore: 0.22, normale: 0.55, ruvido: 0.5, macchie: 0.14, ao: 0.3, extra: CONSUMO(0.1) },
  "arresto": { strato: "asfalto", colore: 0.22, normale: 0.55, ruvido: 0.5, macchie: 0.14, ao: 0.3, extra: CONSUMO(0.12) },
  "marciapiede": { strato: "cemento", scala: 0.8, colore: 0.6, normale: 1, macchie: 0.28, ao: 0.5 },
  "banchina": { strato: "ghiaia", colore: 0.8, normale: 1, macchie: 0.35, ao: 0.8 },
  "muro": { strato: "cemento", proiezione: "pareti", scala: 1.4, colore: 0.9, normale: 1.3, macchie: 0.32, colature: 0.6, ao: 0.6 },
  "parapetto": { strato: "cemento", proiezione: "pareti", colore: 0.9, normale: 1.2, macchie: 0.3, colature: 0.5, ao: 0.6 },
  "portali": { strato: "cemento", proiezione: "pareti", scala: 1.6, colore: 1, normale: 1.4, macchie: 0.36, colature: 0.75, ao: 0.6 },
  "cornici": { strato: "cemento", proiezione: "pareti", colore: 0.9, normale: 1.2, macchie: 0.28, colature: 0.6, ao: 0.6 },
  "galleria_int": { strato: "cemento", proiezione: "pareti", scala: 1.6, colore: 0.9, normale: 1.1, macchie: 0.34, colature: 0.65, ao: 0.6, cielo: 0.2, extra: LUCE_GALLERIA },
  "sasso": { strato: "roccia", proiezione: "pareti", scala: 0.45, colore: 0.9, normale: 0.9, macchie: 0.25, ao: 0.8, distanza: 60 },
  "ghiaione": { strato: "granito", proiezione: "pareti", colore: 0.6, normale: 1, macchie: 0.25, ao: 0.3, distanza: 30 },
  "tronco": { strato: "corteccia", proiezione: "oggetto", scala: 0.5, colore: 0.9, normale: 1, macchie: 0.2, ao: 0.8, distanza: 45 },
  // (la texture del selciato copre tutta la larghezza della strada, in media 4.5 m, e 8 m in lungo)
  "selciato": { strato: "granito", colore: 0.35, normale: 0.5, macchie: 0.26, ao: 0.2, distanza: 26, disegno: { fuga: [0x6b, 0x67, 0x5f], soglia: 40, tondo: 4, metriX: 4.5, metriY: 8, alto: 0.03, liscio: 0.62, ruvida: 0.97, parallasse: 0.025 } },
  "sterrato": { strato: "ghiaia", scala: 0.8, colore: 0.65, normale: 0.9, macchie: 0.3, ao: 0.7 },
  "locarno-ciottoli": { strato: "granito", colore: 0.35, normale: 0.5, macchie: 0.26, ao: 0.2, distanza: 26, disegno: { fuga: [0x71, 0x6d, 0x65], tondo: 6, metriX: 6, metriY: 6, alto: 0.03, liscio: 0.6, ruvida: 0.97, parallasse: 0.03 } },
  "locarno-porfido": { strato: "granito", colore: 0.45, normale: 0.6, macchie: 0.26, ao: 0.2, distanza: 26, disegno: Object.assign({ parallasse: 0.016 }, PORFIDO) },
  "locarno-lastre": { strato: "granito", colore: 0.75, normale: 1, macchie: 0.3, ao: 0.3, disegno: { fuga: [0x7d, 0x7a, 0x74], tondo: 3, metriX: 6, metriY: 6, alto: 0.008, liscio: 0.66, ruvida: 0.95 } },
  "locarno-legno": { strato: "granito", colore: 0.2, normale: 0.6, macchie: 0.3, ao: 0.2, disegno: { fuga: [0x4d, 0x46, 0x3c], tondo: 3, metriX: 6, metriY: 6, alto: 0.012, liscio: 0.7, ruvida: 0.95 } },
  "locarno-ghiaia": { strato: "ghiaia", scala: 0.7, colore: 0.9, normale: 1, macchie: 0.24, ao: 0.8 },
  "locarno-massicciata": { strato: "ghiaia", scala: 1.7, colore: 0.9, normale: 1.2, macchie: 0.24, ao: 0.9 },
  "locarno-asfalto": { strato: "asfalto", usurato: "asfaltoRovinato", sogliaUsura: 0.7, colore: 0.75, normale: 1.1, macchie: 0.3, ao: 0.5 }
};

// Lastre del marciapiede (2 x 2 nel disegno): il rilievo delle fughe si dipinge qui, nel colore sono quasi invisibili
function lastreMarciapiede() {
  const c = document.createElement("canvas");
  c.width = c.height = 256;
  const g = c.getContext("2d");
  g.fillStyle = "#202020";
  g.fillRect(0, 0, 256, 256);
  for (let i = 0; i < 4; i++) {
    const x = (i % 2) * 128, y = (i >> 1) * 128, v = 196 + i * 13;
    for (let k = 0; k < 4; k++) {        // bordo smussato
      const q = Math.round(v * (0.72 + k * 0.0933));
      g.fillStyle = "rgb(" + q + "," + q + "," + q + ")";
      g.fillRect(x + 2 + k, y + 2 + k, 124 - 2 * k, 124 - 2 * k);
    }
  }
  return c;
}

// opzioni:
//  macchie: quanto variano i colori a grande scala (0-1)      grana: grana fine del colore (0-1)
//  rugosita: variazione della lucidita' (0-1)                rilievo: altezza del bump in metri (0.005 = 5 mm)
//  scalaRilievo: frequenza del rilievo (piu' alto = grana piu' fine)
//  nome: sceglie la ricetta PBR qui sopra (nome nuovo = si aggiunge una riga a NOMI); pbr: ricetta passata direttamente
export function aggiungiDettaglio(materiale, opzioni) {
  const o = Object.assign({ macchie: 0.25, grana: 0.2, rugosita: 0.2, rilievo: 0.012, scalaRilievo: 9, usura: 0, nome: "d" }, opzioni || {});
  const ricetta = o.pbr || NOMI[o.nome];
  if (ricetta) {
    const r = Object.assign({}, ricetta);
    const tela = materiale.map && materiale.map.image;
    if (r.disegno) {
      if (tela && tela.getContext) r.disegno = Object.assign({}, r.disegno, { uniform: rilievoDi({ colore: tela }, r.disegno) });
      else delete r.disegno;
    }
    if (o.nome === "marciapiede" && typeof document !== "undefined" && tela) {
      const m = { metriX: 2, metriY: 2, alto: 0.01, ruvida: 0.86 };
      r.disegno = Object.assign({ ruvidaMedia: 0.86 }, m, { uniform: rilievoDi({ altezza: lastreMarciapiede() }, m) });
    }
    rendiPBR(materiale, r);
  }
  const chiave = "|dett" + o.nome + o.macchie + o.grana + o.rugosita + o.rilievo + o.scalaRilievo + o.usura;
  return concatena(materiale, function () { return ricetta && livelloPBR.valore > 0 ? "" : chiave; }, function (shader) {
    if (ricetta && livelloPBR.valore > 0) return;      // ci pensano le mappe PBR
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vDettXZ;")
      .replace("#include <begin_vertex>", `#include <begin_vertex>
        {
          #ifdef USE_INSTANCING
            vDettXZ = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xz;
          #else
            vDettXZ = (modelMatrix * vec4(transformed, 1.0)).xz;
          #endif
        }`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        varying vec2 vDettXZ;
        float hD(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
        float nD(vec2 p) {
          vec2 i = floor(p); vec2 f = fract(p); f = f * f * (3.0 - 2.0 * f);
          return mix(mix(hD(i), hD(i + vec2(1.0, 0.0)), f.x), mix(hD(i + vec2(0.0, 1.0)), hD(i + vec2(1.0, 1.0)), f.x), f.y);
        }
        float macroD(vec2 p) { return nD(p * 0.045) * 0.5 + nD(p * 0.17) * 0.3 + nD(p * 0.61) * 0.2; }
        float rilievoD(vec2 p) { return nD(p * ${o.scalaRilievo.toFixed(2)}) * 0.55 + nD(p * ${(o.scalaRilievo * 3.1).toFixed(2)}) * 0.45; }`)
      .replace("#include <color_fragment>", `#include <color_fragment>
        float vicinoD = 1.0 - smoothstep(35.0, 230.0, length(vViewPosition));
        float macroV = macroD(vDettXZ);
        diffuseColor.rgb *= 1.0 + (macroV - 0.5) * ${(o.macchie * 1.4).toFixed(3)};
        diffuseColor.rgb *= 1.0 + (nD(vDettXZ * 3.3) * 0.5 + nD(vDettXZ * 11.0) * 0.5 - 0.5) * ${(o.grana).toFixed(3)} * vicinoD;
        ${o.usura > 0 ? `
        // segni consumati: macchie dove la vernice e' saltata (si vede l'asfalto sotto)
        if (nD(vDettXZ * 6.5) * 0.55 + nD(vDettXZ * 21.0) * 0.45 > ${(0.93 - o.usura * 1.3).toFixed(3)}) discard;` : ""}`)
      .replace("#include <roughnessmap_fragment>", `#include <roughnessmap_fragment>
        roughnessFactor = clamp(roughnessFactor + (macroV - 0.5) * ${o.rugosita.toFixed(3)} + (nD(vDettXZ * 5.7) - 0.5) * ${(o.rugosita * 0.6).toFixed(3)} * vicinoD, 0.04, 1.0);`)
      .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
        {
          // bump: la pendenza di un'altezza casuale, con le derivate dello schermo (come perturbNormalArb di three)
          float hh = rilievoD(vDettXZ) * ${o.rilievo.toFixed(4)} * vicinoD;
          vec3 sx = dFdx(-vViewPosition);
          vec3 sy = dFdy(-vViewPosition);
          vec3 r1 = cross(sy, normal);
          vec3 r2 = cross(normal, sx);
          float det = dot(sx, r1);
          vec3 grad = sign(det) * (dFdx(hh) * r1 + dFdy(hh) * r2);
          normal = normalize(abs(det) * normal - grad);
        }`);
  });
}

// Fogliame (qualita' Bassa; dalla Media lo strato "fogliame" della biblioteca): le chiome sono forme morbide a "nuvola"; da vicino il programma della scheda video aggiunge puntini di foglie
// chiari e scuri, grumi di colore e una normale ruvida (la luce si frange come tra foglie vere). Sfuma con la distanza.
export function aggiungiFogliame(materiale) {
  rendiPBR(materiale, {
    // tronco e rami stanno nella stessa forma: si riconoscono dal colore (piu' rosso che verde) e prendono la corteccia
    strato: "fogliame", alternativa: { strato: "corteccia", se: "vColor.r > vColor.g * 1.03" },
    proiezione: "pareti", colore: 0.85, normale: 0.9, ruvido: 0.8, macchie: 0.3, ao: 0.9, scala: 1.5, distanza: 105,
    extra: `
      if (pbrVicino > 0.0 && vColor.g >= vColor.r) {
        // luce che attraversa le foglie: le cime dei ciuffi tendono al giallo-verde
        diffuseColor.rgb *= mix(vec3(1.0), vec3(1.16, 1.08, 0.74), clamp(pbrH - 0.45, 0.0, 1.0) * pbrVicino);
        // sagoma frastagliata: dove la chioma gira di lato restano solo le foglie piu' sporgenti (niente triangoli in piu')
        float taglioF = abs(dot(normalize(cross(dFdx(vViewPosition), dFdy(vViewPosition))), normalize(vViewPosition)));
        if (pbrH < (0.5 - taglioF * 2.0) * pbrVicino) discard;
      }`
  });
  return concatena(materiale, function () { return livelloPBR.valore > 0 ? "" : "|fogliame"; }, function (shader) {
    if (livelloPBR.valore > 0) return;      // foglie vere dalla biblioteca
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vFogPos;")
      .replace("#include <begin_vertex>", `#include <begin_vertex>
        #ifdef USE_INSTANCING
          vFogPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
        #else
          vFogPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
        #endif`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        varying vec3 vFogPos;
        float hF(vec3 p) { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
        float nF(vec3 p) {
          vec3 i = floor(p); vec3 f = fract(p); f = f * f * (3.0 - 2.0 * f);
          return mix(mix(mix(hF(i), hF(i + vec3(1,0,0)), f.x), mix(hF(i + vec3(0,1,0)), hF(i + vec3(1,1,0)), f.x), f.y),
                     mix(mix(hF(i + vec3(0,0,1)), hF(i + vec3(1,0,1)), f.x), mix(hF(i + vec3(0,1,1)), hF(i + vec3(1,1,1)), f.x), f.y), f.z);
        }
        float vicinoF;`)
      .replace("#include <color_fragment>", `#include <color_fragment>
        vicinoF = 1.0 - smoothstep(18.0, 110.0, length(vViewPosition));
        {
          float punti = hF(floor(vFogPos * 6.0));
          float grumi = nF(vFogPos * 0.8) * 0.5 + nF(vFogPos * 2.6) * 0.5;
          diffuseColor.rgb *= (0.9 + 0.2 * grumi) * (1.0 + (punti - 0.5) * 0.55 * vicinoF);
          // un po' di giallo-verde sulle punte illuminate
          diffuseColor.rgb += vec3(0.02, 0.03, -0.005) * punti * vicinoF;
        }`)
      .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
        {
          vec3 cF = floor(vFogPos * 5.0);
          vec3 j = vec3(hF(cF + 1.1), hF(cF + 2.2), hF(cF + 3.3)) - 0.5;
          normal = normalize(normal + j * 0.6 * vicinoF);
        }`);
  });
}
