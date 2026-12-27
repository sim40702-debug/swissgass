// Terreno: legge i dati swisstopo preparati dal passo 7 e costruisce la mesh 3D.
// Coordinate: x = est, y = quota (metri), z = sud. Il centro (0, 0) e' il centro dell'area.
//
// Il terreno e' diviso in pezzi da 2 x 2 km. Ogni pezzo ha:
// - una versione "lontana" leggera (un punto ogni 16 m), sempre presente;
// - una versione "vicina" dettagliata (un punto ogni 4 m), creata solo vicino alla moto.
// Se c'e' la foto aerea SWISSIMAGE del pezzo (passo 8), il terreno la usa come colore.
// Le foto si caricano solo per i pezzi entro la distanza di visibilita' (e si tolgono quando ci si allontana):
// con la Valle Verzasca i pezzi sono 128 e tutte le foto insieme occuperebbero circa 700 MB della scheda video.

import * as THREE from "three";
import { creaMaterialeAcqua } from "./onde.js";
import { aggiungiMeteo } from "./meteo_shader.js";
import { aggiungiDettaglio } from "./superfici.js";
import { concatena, rendiPBR, livelloPBR } from "./grafica/pbr_shader.js";
import { caricaFotoCompressa } from "./grafica/pbr_texture.js";
import { INDICE_STRATO } from "./grafica/pbr_generatori.js";
import { aggiungiFotoHD, aggiornaFotoHD, eventiStreaming } from "./terreno_hd.js";
import { usoQui } from "./uso_suolo.js";
import { liberaDopoCaricamento } from "./memoria.js";

const QUAD_PEZZO = 508;   // 508 x 3.94 m = 2000 m

// Dettaglio vicino del terreno (dalla qualita' Media): sopra la foto aerea si aggiungono erba, sottobosco, terra e ghiaia,
// scelti dal colore della foto; sui versanti ripidi, dove la foto vista dall'alto si stira, c'e' roccia proiettata di fianco.
// La foto da' sempre la tinta: le mappe da vicino la variano soltanto, cosi' non si vede dove cominciano.
function codiceTerreno(livello) {
  const S = INDICE_STRATO;
  const parete = function (uv, dx, dy, peso, grande) {
    // un piano verticale: roccia da vicino (5 m) e bancate grandi (31 m), queste visibili anche lontano
    return `
          if (${peso} > 0.05) {
            vec2 uvR = ${uv}, gxR = ${dx}, gyR = ${dy};
            vec4 nG = texture(tPbrN, vec3(uvR.yx * 0.032 + 0.37, ${S.roccia}.0));
            ${livello >= 3 ? `vec3 cG = texture(tPbrC, vec3(uvR.yx * 0.032 + 0.37, ${S.roccia}.0)).rgb;` : `vec3 cG = uPbrMedia[${S.roccia}].rgb * (0.45 + nG.a * 1.15);`}
            vec2 gG = pbrPend(nG) * ${grande};
            pbrDH += (vec2(dot(gG, gxR.yx), dot(gG, gyR.yx))) * ${peso} * roccia;
            cRoc += cG * ${peso}; hRoc += nG.a * ${peso};
            if (vicR > 0.004) {
              vec4 nq; vec3 cq;
              pbrLeggiUna(${S.roccia}, uvR * 0.2, nq, cq);
              vec2 g = pbrPend(nq) * ${peso} * roccia * vicR;
              pbrDH += vec2(dot(g, gxR), dot(g, gyR));
              cVic += pbrVar(cq, ${S.roccia}) * ${peso}; hVic += nq.a * ${peso};
            }
          }`;
  };
  return `
      {
        vec3 nT = normalize(vPbrNor);
        vec3 foto = diffuseColor.rgb;
        float lumT = dot(foto, vec3(0.3, 0.59, 0.11));
        float verde = smoothstep(0.02, 0.2, (foto.g - max(foto.r, foto.b)) / (foto.g + 0.01));
        float distT = length(vViewPosition);
        // la foschia nelle foto aeree rende i prati grigio-azzurri: si toglie il velo blu dal verde (vicino e lontano)
        #ifdef USE_MAP
          vec3 tolto = mix(vec3(1.0), vec3(1.04, 1.03, 0.62), verde);
        #else
          vec3 tolto = vec3(1.0);        // senza foto i colori sono calcolati: nessun velo da togliere
        #endif
        diffuseColor.rgb *= tolto;
        // piu' vario a media scala: ciuffi e chiazze di qualche metro (dove la foto a 2 m per punto e' liscia)
        float medioT = (dot(macB.rg, vec2(0.6, 0.4)) - 0.5) * mezzoP;
        diffuseColor.rgb *= 1.0 + medioT * 0.5 * (1.0 - smoothstep(40.0, ${livello >= 3 ? "160.0" : "90.0"}, distT)) * (1.0 - hdPeso * 0.7);
        // roccia: dove il versante e' ripido; il verde (cespugli, prati ripidi) la copre finche' non diventa parete
        float roccia = smoothstep(0.24, 0.44, 1.0 - nT.y + macchiaP * 0.22 + medioT * 0.1 - verde * 0.09);
        // da lontano la foto basta (e il disegno della roccia si vedrebbe ripetuto)
        float lonR = smoothstep(250.0, 1300.0, distT);
        roccia *= 1.0 - 0.75 * lonR;
        if (roccia < 0.99 && pbrVicino > 0.004) {
          // al confine tra due fondi i granelli si mescolano (quadretti da 8 cm): nessuna linea netta
          float orlo = (fract(sin(dot(floor(vPbrPos.xz * 12.0), vec2(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.35 + medioT;
          int sP = verde > 0.42 + orlo * 0.5 ? (lumT < 0.045 + orlo * 0.03 ? ${S.terra} : ${S.erba}) : (lumT > 0.23 + orlo * 0.14 ? ${S.ghiaia} : ${S.terra});
          vec4 nP; vec3 cP;
          ${livello >= 3 ? "pbrLeggi" : "pbrLeggiUna"}(sP, vPbrPos.xz * 0.5, nP, cP);
          float kP = pbrVicino * (1.0 - roccia);
          vec2 g = pbrPend(nP) * kP * (sP == ${S.erba} ? 0.55 : 0.85);
          pbrDH += vec2(dot(g, pbrDx.xz), dot(g, pbrDy.xz));
          pbrH = mix(0.6, nP.a, kP);
          pbrRuv += (nP.b - 0.96) * kP * 0.6;
          pbrAO = mix(1.0, smoothstep(-0.3, 0.5, nP.a), kP * 0.7);
          // la foto a 2 m per punto da vicino e' solo chiazze sfocate: si usa la sua media e il disegno lo mettono gli strati
          #ifdef USE_MAP
            diffuseColor.rgb = mix(diffuseColor.rgb, textureLod(map, vMapUv, 3.0).rgb * tolto * (1.0 + medioT * 0.35), 0.7 * kP * (1.0 - hdPeso));
          #endif
          // la foto da' la luminosita', la tinta e' a meta' tra la foto e lo strato (erba, foglie secche, sassi)
          float lumQ = dot(diffuseColor.rgb, vec3(0.3, 0.59, 0.11)), lumS = dot(uPbrMedia[sP].rgb, vec3(0.3, 0.59, 0.11));
          vec3 cF = diffuseColor.rgb * pbrVar(cP, sP), cS = cP * clamp(lumQ / lumS, 0.6, 1.6);
          diffuseColor.rgb = mix(diffuseColor.rgb, mix(cF, cS, 0.55), 0.9 * kP);
        }
        if (roccia > 0.01) {
          // i piani si scelgono con la normale vera della faccia: quella sfumata tra i vertici stirava il disegno sui cigli
          vec3 wR = abs(normalize(cross(pbrDx, pbrDy)));
          ${livello >= 3 ? "wR = max(wR - vec3(0.35, 0.45, 0.35), 0.0); wR *= wR;" : "wR.y *= 0.8; wR = max(wR / max(wR.x, max(wR.y, wR.z)) - 0.86, 0.0);"} wR /= (wR.x + wR.y + wR.z + 1e-5);
          float vicR = 1.0 - smoothstep(DISTP * ${livello >= 3 ? "0.35" : "0.25"}, DISTP * ${livello >= 3 ? "1.0" : "0.65"}, distT), hRoc = 0.0, hVic = 0.0;
          vec3 cRoc = vec3(0.0), cVic = vec3(0.0);
          ${parete("vPbrPos.zy", "pbrDx.zy", "pbrDy.zy", "wR.x", "0.75")}
          ${parete("vPbrPos.xy", "pbrDx.xy", "pbrDy.xy", "wR.z", "0.75")}
          ${parete("vPbrPos.xz", "pbrDx.xz", "pbrDy.xz", "wR.y", "0.75")}
          // tinta e luminosita' dalla foto molto sfocata: le strisce della foto stirata spariscono
          #ifdef USE_MAP
            vec3 larga = textureLod(map, vMapUv, 4.5).rgb;
          #else
            vec3 larga = foto;
          #endif
          float lumL = dot(larga, vec3(0.3, 0.59, 0.11));
          vec3 cR = cRoc * mix(1.0, clamp(lumL / 0.14, 0.45, 1.08), 0.7) * 0.75 * mix(vec3(1.0), larga * tolto / (lumL + 0.004), 0.2);
          cR = mix(cR, uPbrMedia[${S.roccia}].rgb * (lumL / 0.17), lonR * 0.8);
          cR *= mix(vec3(1.0), cVic, vicR * 0.85);
          // muschio e arbusti nelle cenge: dove la foto e' verde e la roccia fa gradino
          float cengia = smoothstep(0.42, 0.72, hRoc + medioT * 0.5) * smoothstep(0.1, 0.45, (larga.g - max(larga.r, larga.b)) / (larga.g + 0.01) + 0.12) * smoothstep(0.35, 0.6, nT.y);
          cR = mix(cR, larga * tolto * (0.75 + 0.5 * hRoc), cengia * 0.8);
          diffuseColor.rgb = mix(diffuseColor.rgb, cR, roccia);
          pbrAO *= mix(1.0, smoothstep(-0.25, 0.5, mix(hRoc, hRoc * 0.4 + hVic * 0.6, vicR)), roccia * 0.85);
          pbrH = mix(pbrH, 0.5, roccia);
          pbrRuv -= 0.09 * roccia;
        }
      }`;
}

// Materiale del terreno: i colori vengono dai vertici (o dalla foto aerea); un programma della scheda video aggiunge
// una grana fine e macchie di colore a due scale (qualita' Bassa) oppure il dettaglio PBR qui sopra.
function materialeTerreno(ambiente) {
  const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.96, metalness: 0 });
  concatena(m, function () { return livelloPBR.valore > 0 ? "terreno-pbr" : "terreno-grana"; }, function (shader) {
    const semplice = livelloPBR.valore === 0;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vTerrenoXZ;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvTerrenoXZ = (modelMatrix * vec4(transformed, 1.0)).xz;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        varying vec2 vTerrenoXZ;
        float hdPeso = 0.0;   // quanto la foto di dettaglio (terreno_hd.js) ha preso il posto di quella a 2 m
        float hT(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
        float nT(vec2 p) {
          vec2 i = floor(p); vec2 f = fract(p); f = f * f * (3.0 - 2.0 * f);
          return mix(mix(hT(i), hT(i + vec2(1.0, 0.0)), f.x), mix(hT(i + vec2(0.0, 1.0)), hT(i + vec2(1.0, 1.0)), f.x), f.y);
        }`);
    if (!semplice) return;
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <color_fragment>", `#include <color_fragment>
        {
          // distanza dalla camera: vicino grana fine, lontano solo macchie grandi (niente "sfarfallio")
          float d = length(vViewPosition);
          float vicino = (1.0 - smoothstep(60.0, 380.0, d)) * (1.0 - hdPeso * 0.9);
          float macro = nT(vTerrenoXZ * 0.045) * 0.6 + nT(vTerrenoXZ * 0.13) * 0.4;
          float micro = nT(vTerrenoXZ * 1.7) * 0.5 + nT(vTerrenoXZ * 5.3) * 0.5;
          float k = 0.84 + macro * 0.32 + (micro - 0.5) * 0.26 * vicino;
          diffuseColor.rgb *= k;
        }`);
  });
  aggiungiDettaglio(m, { macchie: 0, grana: 0, rugosita: 0.12, rilievo: 0.09, scalaRilievo: 2.2, nome: "terreno",
    pbr: { nome: "terreno", codice: codiceTerreno, macchie: 0.22, distanza: 170, scalaMedia: "0.17" } });
  aggiungiFotoHD(m);
  return aggiungiMeteo(m, ambiente, { neve: 1, bagnato: 0.8 });
}

// Se manca un file dei dati l'app e' installata male (es. aggiornamento interrotto): dico cosa fare
const COME_RIMEDIARE = " — L'installazione e' incompleta: scarica di nuovo l'ultima versione da GitHub" +
  " (pagina Releases di sim40702-debug/swissgass) e installala sopra a questa.";

export async function caricaTerreno() {
  const rispostaInfo = await fetch("dati/terreno.json");
  if (!rispostaInfo.ok) {
    throw new Error("Mancano i dati del terreno: " + (await rispostaInfo.text()) + COME_RIMEDIARE);
  }
  const info = await rispostaInfo.json();
  // I dati vecchi (fino alla 0.7) erano quadrati: "punti" e "lato_m"
  const colonne = info.colonne || info.punti;
  const righe = info.righe || info.punti;
  const latoX = info.lato_x_m || info.lato_m;
  const latoZ = info.lato_z_m || info.lato_m;

  const rispostaBin = await fetch("dati/terreno.bin");
  if (!rispostaBin.ok) {
    throw new Error("Mancano i dati del terreno: " + (await rispostaBin.text()) + COME_RIMEDIARE);
  }
  const valori = new Uint16Array(await rispostaBin.arrayBuffer());

  // Trasformo i numeri del file in quote in metri
  const quote = new Float32Array(valori.length);
  for (let i = 0; i < valori.length; i++) {
    quote[i] = info.quota_base + valori[i] * info.scala_quota;
  }

  // Boschi (facoltativo): 1 = bosco, 0 = niente
  let bosco = null;
  const rispostaBosco = await fetch("dati/bosco.bin");
  if (rispostaBosco.ok) {
    bosco = new Uint8Array(await rispostaBosco.arrayBuffer());
  }

  return {
    info: info,
    colonne: colonne,
    righe: righe,
    passo: info.passo_m,
    metaX: latoX / 2,
    metaZ: latoZ / 2,
    quote: quote,
    bosco: bosco
  };
}

// La moto (o un oggetto) e' dentro l'area del terreno? (con un margine in metri)
export function dentroArea(terreno, x, z, margine) {
  return Math.abs(x) < terreno.metaX - margine && Math.abs(z) < terreno.metaZ - margine;
}

// C'e' bosco nel punto (x, z)?
export function boscoQui(terreno, x, z) {
  if (terreno.bosco === null) return false;
  const colonna = Math.round((x + terreno.metaX) / terreno.passo);
  const riga = Math.round((z + terreno.metaZ) / terreno.passo);
  if (colonna < 0 || riga < 0 || colonna >= terreno.colonne || riga >= terreno.righe) return false;
  return terreno.bosco[riga * terreno.colonne + colonna] === 1;
}

// Quota del terreno in un punto qualsiasi (media tra i 4 punti vicini)
export function quotaTerreno(terreno, x, z) {
  const n = terreno.colonne;
  let colonna = (x + terreno.metaX) / terreno.passo;
  let riga = (z + terreno.metaZ) / terreno.passo;
  colonna = Math.min(Math.max(colonna, 0), terreno.colonne - 1.001);
  riga = Math.min(Math.max(riga, 0), terreno.righe - 1.001);
  const c0 = Math.floor(colonna);
  const r0 = Math.floor(riga);
  const fx = colonna - c0;
  const fy = riga - r0;
  const q = terreno.quote;
  const sopra = q[r0 * n + c0] * (1 - fx) + q[r0 * n + c0 + 1] * fx;
  const sotto = q[(r0 + 1) * n + c0] * (1 - fx) + q[(r0 + 1) * n + c0 + 1] * fx;
  return sopra * (1 - fy) + sotto * fy;
}

// Colore di un punto (solo se manca la foto aerea): prati, bosco, roccia, ghiaia, riva, neve
function rumore2(a, b) {
  const v = Math.sin(a * 12.9898 + b * 78.233) * 43758.5453;
  return v - Math.floor(v);
}
function coloreTerreno(quota, pendenza, livelloLago, bosco, colore, x, z, uso) {
  const grana = rumore2(Math.floor(x / 9), Math.floor(z / 9));          // macchie da 9 m
  const macchia = Math.sin(x * 0.011 + Math.cos(z * 0.009) * 2) * Math.cos(z * 0.013 - x * 0.004);   // zone grandi
  if (quota < livelloLago - 0.3) {
    // sotto il livello del lago: dal fondo sabbioso (riva) al blu-verde scuro (fondale)
    const fondo = Math.min(1, (livelloLago - quota) / 18);
    colore.setRGB(0.56 - fondo * 0.46, 0.52 - fondo * 0.36, 0.38 - fondo * 0.22);
  } else if (quota < livelloLago + 0.7) {
    colore.setRGB(0.66 + grana * 0.06, 0.6 + grana * 0.05, 0.47);   // spiaggia e riva di ghiaia
  } else if (uso === 1 || uso === 3) {
    // parco e campo sportivo: prato curato, verde brillante e uniforme
    const v = grana * 0.03;
    colore.setRGB(0.17 + v, 0.4 + v, 0.13);
  } else if (uso === 4) {
    colore.setRGB(0.22 + grana * 0.03, 0.36, 0.16);   // cimitero: prato e ghiaietto
  } else if (bosco && pendenza < 1.5) {
    const v = (Math.sin(quota * 0.11) + 1) * 0.02 + grana * 0.03;
    colore.setRGB(0.14 + v, 0.26 + v, 0.11 + v * 0.5);
  } else if (quota > 2150 + macchia * 120 && pendenza < 1.1) {
    colore.setRGB(0.5, 0.5, 0.47);       // pietraia d'alta quota (la neve la mette il meteo)
  } else if (pendenza > 1.0) {
    const v = grana * 0.08;
    colore.setRGB(0.44 + v, 0.42 + v, 0.39 + v);   // roccia
  } else if (pendenza > 0.72) {
    colore.setRGB(0.4 + grana * 0.06, 0.38 + grana * 0.05, 0.31);   // detriti e prati sassosi
  } else if (quota > 1700) {
    const v = grana * 0.05;
    colore.setRGB(0.5 + v, 0.54 + v, 0.4);     // pascoli d'alta quota
  } else {
    // prato: varia da verde fresco a prato secco con la zona e le macchie
    const secco = Math.max(0, macchia) * 0.18 + grana * 0.05;
    colore.setRGB(0.19 + secco + (Math.sin(quota * 0.05) + 1) * 0.02, 0.33 + secco * 0.5 + grana * 0.03, 0.12);
  }
}

// Crea la geometria di un pezzo di terreno, prendendo un punto ogni "salto"
// Costruisce un pezzo di terreno A PASSI: ogni "yield" lascia respirare il gioco (un pezzo dettagliato ha 260 000 punti:
// fatto tutto insieme bloccava il gioco per 100-300 ms ogni volta che ci si avvicinava a un pezzo nuovo).
// Le normali (la luce) si calcolano dalle quote vicine, senza passare da computeVertexNormals (molto piu' lento).
function* costruisciPezzo(terreno, inizioColonna, inizioRiga, salto, centroX, centroZ) {
  const n = terreno.colonne;
  const lato = QUAD_PEZZO / salto + 1;
  const totale = lato * lato + (lato - 1) * 4 + 1;
  const pos2 = new Float32Array(totale * 3);
  const col2 = new Float32Array(totale * 3);
  const nor2 = new Float32Array(totale * 3);
  const uv2 = new Float32Array(totale * 2);
  const colore = new THREE.Color();
  const q = terreno.quote;
  const passo = terreno.passo;

  for (let r = 0; r < lato; r++) {
    for (let c = 0; c < lato; c++) {
      const riga = inizioRiga + r * salto;
      const colonna = inizioColonna + c * salto;
      let quota = q[riga * n + colonna];
      if (salto > 1) {
        // da lontano: il punto piu' basso dei vicini, cosi' il terreno non copre le strade
        for (let dr = -1; dr <= 1; dr++) {
          for (let dc = -1; dc <= 1; dc++) {
            const rr = Math.min(Math.max(riga + dr, 0), terreno.righe - 1);
            const cc = Math.min(Math.max(colonna + dc, 0), n - 1);
            quota = Math.min(quota, q[rr * n + cc]);
          }
        }
      }
      const indice = (r * lato + c) * 3;
      const mx = colonna * passo - terreno.metaX;
      const mz = riga * passo - terreno.metaZ;
      pos2[indice] = mx - centroX;
      pos2[indice + 1] = quota;
      pos2[indice + 2] = mz - centroZ;
      uv2[(r * lato + c) * 2] = c / (lato - 1);
      uv2[(r * lato + c) * 2 + 1] = r / (lato - 1);

      // normale dalle quote dei vicini
      const cL = Math.max(colonna - salto, 0), cR = Math.min(colonna + salto, n - 1);
      const rU = Math.max(riga - salto, 0), rD = Math.min(riga + salto, terreno.righe - 1);
      const dx = (q[riga * n + cR] - q[riga * n + cL]) / ((cR - cL) * passo || 1);
      const dz = (q[rD * n + colonna] - q[rU * n + colonna]) / ((rD - rU) * passo || 1);
      const l = Math.sqrt(dx * dx + dz * dz + 1);
      nor2[indice] = -dx / l;
      nor2[indice + 1] = 1 / l;
      nor2[indice + 2] = -dz / l;

      const destra = q[riga * n + Math.min(colonna + 1, n - 1)];
      const sotto = q[Math.min(riga + 1, terreno.righe - 1) * n + colonna];
      const pendenza = Math.hypot(destra - quota, sotto - quota) / passo;
      const bosco = terreno.bosco !== null && terreno.bosco[riga * n + colonna] === 1;
      coloreTerreno(quota, pendenza, terreno.info.livello_lago, bosco, colore, mx, mz, terreno.uso ? usoQui(terreno, mx, mz) : 0);
      col2[indice] = colore.r;
      col2[indice + 1] = colore.g;
      col2[indice + 2] = colore.b;
    }
    if (r % 24 === 23) yield;
  }

  // "Gonna": lungo i 4 bordi una striscia che scende di 40 m (copre le fessure tra pezzi)
  const bordo = [];
  for (let i = 0; i < lato; i++) bordo.push(i);
  for (let i = 1; i < lato; i++) bordo.push(i * lato + lato - 1);
  for (let i = lato - 2; i >= 0; i--) bordo.push((lato - 1) * lato + i);
  for (let i = lato - 2; i >= 0; i--) bordo.push(i * lato);
  yield;

  const indici = new Uint32Array((lato - 1) * (lato - 1) * 6 + bordo.length * 12);
  let k = 0;
  for (let r = 0; r < lato - 1; r++) {
    for (let c = 0; c < lato - 1; c++) {
      const a = r * lato + c;
      const b = a + 1;
      const d = a + lato;
      const e = d + 1;
      indici[k++] = a; indici[k++] = d; indici[k++] = b; indici[k++] = b; indici[k++] = d; indici[k++] = e;
    }
    if (r % 96 === 95) yield;
  }
  for (let j = 0; j < bordo.length; j++) {
    const da = bordo[j];
    const a = lato * lato + j;
    for (let m = 0; m < 3; m++) {
      pos2[a * 3 + m] = pos2[da * 3 + m];
      col2[a * 3 + m] = col2[da * 3 + m];
      nor2[a * 3 + m] = nor2[da * 3 + m];
    }
    pos2[a * 3 + 1] -= 40;
    uv2[a * 2] = uv2[da * 2];
    uv2[a * 2 + 1] = uv2[da * 2 + 1];
    if (j > 0) {
      const sopra1 = bordo[j - 1];
      const sopra2 = bordo[j];
      const sotto1 = lato * lato + j - 1;
      const sotto2 = lato * lato + j;
      indici[k++] = sopra1; indici[k++] = sotto1; indici[k++] = sopra2; indici[k++] = sopra2; indici[k++] = sotto1; indici[k++] = sotto2;
      indici[k++] = sopra1; indici[k++] = sopra2; indici[k++] = sotto1; indici[k++] = sopra2; indici[k++] = sotto2; indici[k++] = sotto1;
    }
  }

  const geometria = new THREE.BufferGeometry();
  geometria.setAttribute("position", new THREE.BufferAttribute(pos2, 3));
  geometria.setAttribute("color", new THREE.BufferAttribute(col2, 3));
  geometria.setAttribute("normal", new THREE.BufferAttribute(nor2, 3));
  geometria.setAttribute("uv", new THREE.BufferAttribute(uv2, 2));
  geometria.setIndex(new THREE.BufferAttribute(indici.subarray(0, k), 1));
  geometria.computeBoundingSphere();
  return liberaDopoCaricamento(geometria);
}

// Versione "tutto subito" (i pezzi lontani, leggeri, e la partenza)
function creaGeometriaPezzo(terreno, inizioColonna, inizioRiga, salto, centroX, centroZ) {
  const g = costruisciPezzo(terreno, inizioColonna, inizioRiga, salto, centroX, centroZ);
  let r = g.next();
  while (!r.done) r = g.next();
  return r.value;
}

export function aggiungiTerreno(terreno, scena, disegnatore, ambiente) {
  const colonnePezzi = Math.floor((terreno.colonne - 1) / QUAD_PEZZO);
  const righePezzi = Math.floor((terreno.righe - 1) / QUAD_PEZZO);
  const latoPezzo = QUAD_PEZZO * terreno.passo;
  const pezzi = [];

  for (let py = 0; py < righePezzi; py++) {
    for (let px = 0; px < colonnePezzi; px++) {
      const centroX = (px + 0.5) * latoPezzo - terreno.metaX;
      const centroZ = (py + 0.5) * latoPezzo - terreno.metaZ;
      // Il terreno si vede solo da sopra: cosi' dentro le gallerie non copre il tubo
      const materiale = materialeTerreno(ambiente);
      const lontano = new THREE.Mesh(
        creaGeometriaPezzo(terreno, px * QUAD_PEZZO, py * QUAD_PEZZO, 4, centroX, centroZ), materiale);
      lontano.position.set(centroX, 0, centroZ);
      scena.add(lontano);
      const pezzo = { px: px, py: py, centroX: centroX, centroZ: centroZ, materiale: materiale, lontano: lontano, vicino: null, foto: null, statoFoto: "no" };
      pezzi.push(pezzo);
    }
  }

  // Lago Maggiore: una superficie d'acqua alla quota del lago, con onde e riflessi del cielo.
  // E' un po' trasparente: vicino a riva si vede il fondo sabbioso.
  const lago = new THREE.Mesh(
    new THREE.PlaneGeometry(terreno.metaX * 2, terreno.metaZ * 2),
    creaMaterialeAcqua(ambiente, { colore: 0x2b6f95, opacita: 0.86, scala: 22, velocita: 0.018, polygonOffset: 0 })
  );
  lago.rotation.x = -Math.PI / 2;
  lago.position.y = terreno.info.livello_lago;
  lago.receiveShadow = false;
  scena.add(lago);

  return {
    terreno: terreno, scena: scena, pezzi: pezzi, latoPezzo: latoPezzo, fattore: 1.2, attesa: 0, pieno: 1000, lavoro: null,
    caricatore: new THREE.TextureLoader(), anisotropia: disegnatore ? disegnatore.capabilities.getMaxAnisotropy() : 1,
    raggioFoto: 6000, fotoCaricate: 0, foto2mInCorso: 0
  };
}

// Foto aeree SWISSIMAGE: si caricano per i pezzi entro "raggioFoto" e si tolgono oltre raggioFoto + 1.5 km
// (la differenza evita di caricare e togliere di continuo la stessa foto). Senza foto restano i colori calcolati.
function gestisciFoto(terrenoMesh, x, z) {
  const scarico = terrenoMesh.raggioFoto + 1500;
  // si caricano i pezzi piu' vicini per primi, al massimo 2 alla volta (niente picchi di rete, decodifica e VRAM)
  let candidati = [];
  for (const p of terrenoMesh.pezzi) {
    const distanza = Math.hypot(p.centroX - x, p.centroZ - z);
    if (distanza < terrenoMesh.raggioFoto && p.statoFoto === "no") candidati.push({ p: p, d: distanza });
    else if (distanza > scarico && (p.statoFoto === "si" || p.statoFoto === "carico")) {
      if (p.foto) {
        p.materiale.map = null;
        p.materiale.vertexColors = true;
        p.materiale.needsUpdate = true;
        p.foto.dispose();
        p.foto = null;
        terrenoMesh.fotoCaricate--;
        eventiStreaming.foto2mScaricate++;
      }
      p.statoFoto = "no";
    }
  }
  candidati.sort(function (a, b) { return a.d - b.d; });
  for (const c of candidati) {
    if (terrenoMesh.foto2mInCorso >= 2) break;
    const p = c.p;
    p.statoFoto = "carico";
    terrenoMesh.foto2mInCorso++;
    eventiStreaming.foto2mInCorso = terrenoMesh.foto2mInCorso;
    caricaFotoCompressa("dati/foto/foto_x" + p.px + "_y" + p.py + ".jpg", terrenoMesh.caricatore, function (foto) {
      terrenoMesh.foto2mInCorso--;
      if (p.statoFoto !== "carico") {
        foto.dispose();   // nel frattempo ci si e' allontanati
        return;
      }
      foto.flipY = false;
      foto.colorSpace = THREE.SRGBColorSpace;
      foto.anisotropy = terrenoMesh.anisotropia;
      p.foto = foto;
      p.statoFoto = "si";
      p.materiale.map = foto;
      p.materiale.vertexColors = false;
      p.materiale.needsUpdate = true;
      terrenoMesh.fotoCaricate++;
      eventiStreaming.foto2mCaricate++;
    }, function () {
      terrenoMesh.foto2mInCorso--;
      p.statoFoto = "manca";   // nessuna foto per questo pezzo: restano i colori calcolati
    });
  }
}

// Crea i pezzi dettagliati vicino a (x, z) e toglie quelli lontani.
// Al massimo un pezzo nuovo alla volta, cosi' il gioco non si blocca.
export function aggiornaTerreno(terrenoMesh, x, z, dt, sincrono) {
  aggiornaFotoHD(x, z, dt);
  // un pezzo in costruzione: si avanza per qualche millisecondo per fotogramma (mai piu' di 3 ms)
  const lavoro = terrenoMesh.lavoro;
  if (lavoro) {
    const fine = performance.now() + (sincrono ? 1e9 : 3);
    let r = { done: false };
    while (!r.done && performance.now() < fine) r = lavoro.gen.next();
    if (!r.done) return;
    terrenoMesh.lavoro = null;
    const p = lavoro.pezzo;
    p.vicino = new THREE.Mesh(r.value, p.materiale);
    p.vicino.userData.salto = lavoro.salto;
    p.vicino.receiveShadow = true;   // ombra della moto sul terreno
    p.vicino.position.set(p.centroX, 0, p.centroZ);
    terrenoMesh.scena.add(p.vicino);
    p.lontano.visible = false;
    return;
  }
  terrenoMesh.attesa -= dt;
  if (terrenoMesh.attesa > 0) return;
  terrenoMesh.attesa = 0.25;
  gestisciFoto(terrenoMesh, x, z);
  const raggio = terrenoMesh.latoPezzo * terrenoMesh.fattore;
  let daCreare = null;
  let distanzaMinima = Infinity;
  for (const pezzo of terrenoMesh.pezzi) {
    const distanza = Math.hypot(pezzo.centroX - x, pezzo.centroZ - z);
    // un pezzo vicino "a meta' dettaglio" (un punto ogni 8 m) torna a dettaglio pieno quando ci si avvicina
    if (pezzo.vicino !== null && pezzo.vicino.userData.salto === 2 && distanza < terrenoMesh.pieno * 0.9) {
      terrenoMesh.scena.remove(pezzo.vicino);
      pezzo.vicino.geometry.dispose();
      pezzo.vicino = null;
      pezzo.lontano.visible = true;
    }
    if (pezzo.vicino === null && distanza < raggio && distanza < distanzaMinima) {
      daCreare = pezzo;
      distanzaMinima = distanza;
    }
    if (pezzo.vicino !== null && distanza > raggio + 600) {
      terrenoMesh.scena.remove(pezzo.vicino);
      pezzo.vicino.geometry.dispose();
      pezzo.vicino = null;
      pezzo.lontano.visible = true;
    }
  }
  if (daCreare !== null) {
    const p = daCreare;
    // vicino alla moto un punto ogni 4 m; piu' lontano un punto ogni 8 m: un quarto dei triangoli
    const salto = Math.hypot(p.centroX - x, p.centroZ - z) < terrenoMesh.pieno ? 1 : 2;
    terrenoMesh.lavoro = { gen: costruisciPezzo(terrenoMesh.terreno, p.px * QUAD_PEZZO, p.py * QUAD_PEZZO, salto, p.centroX, p.centroZ), pezzo: p, salto: salto };
    if (sincrono) aggiornaTerreno(terrenoMesh, x, z, 0, true);
  }
}

// Crea subito i pezzi dettagliati attorno a un punto (alla partenza)
export function preparaTerrenoVicino(terrenoMesh, x, z) {
  for (let i = 0; i < 9; i++) {
    terrenoMesh.attesa = 0;
    aggiornaTerreno(terrenoMesh, x, z, 0, true);
  }
}

// Fino a che distanza il terreno usa il dettaglio pieno (menu Impostazioni) e fino a dove servono le foto aeree
export function impostaDettaglioTerreno(terrenoMesh, fattore, pieno, visibilita, raggioFoto) {
  terrenoMesh.fattore = fattore;
  terrenoMesh.pieno = pieno || 1000;   // entro questa distanza (m) il terreno ha un punto ogni 4 m, oltre ogni 8 m
  // il centro di un pezzo puo' stare 1.4 km piu' in la' del suo bordo: le foto arrivano un po' oltre la visibilita'
  // raggio delle foto a 2 m: per profilo (ogni pezzo da 1 km caricato costa circa 5.3 MB di VRAM); senza valore, come prima
  if (raggioFoto) terrenoMesh.raggioFoto = raggioFoto;
  else if (visibilita) terrenoMesh.raggioFoto = visibilita + 1500;
  terrenoMesh.attesa = 0;
}
