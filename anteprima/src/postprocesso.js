// Catena UNICA di post-elaborazione. Ordine (vincolante, vedi docs/GRAFICA.md):
//
//   1. scena HDR            la scena e' disegnata in lineare su un bersaglio a mezza precisione (HalfFloat), con MSAA
//   2. luce volumetrica     src/grafica/volumetrica.js  (dentro il passaggio di COMPOSIZIONE HDR, insieme all'AO)
//   3. bagliore (bloom)     src/grafica/bagliore.js
//   4. esposizione e tone mapping   src/grafica/colore.js   (una volta sola)
//   5. color grading                src/grafica/colore.js
//   6. conversione sRGB     qui, una volta sola (lineareASRGB nel passaggio FINALE)
//   7. antialiasing         FXAA sull'immagine sRGB (qui)
//
// Note sul motore (three.js): l'MSAA non e' un passaggio ma si risolve quando si legge il bersaglio della scena,
// quindi sta al punto 1 (bordi delle geometrie); l'FXAA del punto 7 pulisce quello che resta dopo il tone mapping.
// Quando si disegna su un bersaglio three.js non applica ne' tone mapping ne' sRGB: lo fanno solo i punti 4 e 6.
// In qualita' Bassa la catena e' spenta (post.attivo = false): si disegna direttamente sullo schermo e tone mapping
// ACES + sRGB li fa three.js nei materiali (anche li' una volta sola), esattamente come prima.
// Proprietario: coordinatore. I moduli della catena hanno ciascuno il proprio proprietario (docs/GRAFICA.md).

import * as THREE from "three";
import { materialeSchermo, OPZIONI_HDR } from "./grafica/schermo.js";
import { effettoAttivo, livello } from "./grafica/effetti.js";

// msaa = campioni dell'anti-aliasing della scena; ao = ombre di contatto; fxaa = antialiasing finale
export const PRESET = {
  bassa: { attivo: false, msaa: 0, ao: false, fxaa: false },
  media: { attivo: true, msaa: 4, ao: true, fxaa: false },
  alta: { attivo: true, msaa: 4, ao: true, fxaa: true },
  ultra: { attivo: true, msaa: 4, ao: true, fxaa: true }
};

// Occlusione ambientale (AO) dallo spazio schermo: le zone dove due superfici si incontrano (muri e strada,
// sotto le moto, vicino ai marciapiedi) ricevono meno luce ambiente. Usa solo la profondita' della scena.
const FRAMMENTO_AO = `
  uniform sampler2D tProfondita;
  uniform vec2 uProj;        // tan(fov/2) * aspetto, tan(fov/2)
  uniform vec2 uNearFar;
  uniform float uRaggio;     // metri
  uniform float uFrame;
  varying vec2 vUv;
  float zVista(vec2 uv) {
    float d = texture2D(tProfondita, uv).x;
    return (uNearFar.x * uNearFar.y) / ((uNearFar.y - uNearFar.x) * d - uNearFar.y);
  }
  vec3 posVista(vec2 uv, float z) { return vec3((uv * 2.0 - 1.0) * uProj * (-z), z); }
  void main() {
    float d0 = texture2D(tProfondita, vUv).x;
    if (d0 >= 0.99999) { gl_FragColor = vec4(1.0); return; }
    float z0 = zVista(vUv);
    if (-z0 > 160.0) { gl_FragColor = vec4(1.0); return; }
    vec3 pc = posVista(vUv, z0);
    vec2 px = vec2(1.0) / vec2(textureSize(tProfondita, 0));
    vec2 ux = vec2(px.x * 2.0, 0.0), uy = vec2(0.0, px.y * 2.0);
    vec3 pr = posVista(vUv + ux, zVista(vUv + ux)), pl = posVista(vUv - ux, zVista(vUv - ux));
    vec3 pu = posVista(vUv + uy, zVista(vUv + uy)), pd = posVista(vUv - uy, zVista(vUv - uy));
    vec3 dx = abs(pr.z - pc.z) < abs(pc.z - pl.z) ? pr - pc : pc - pl;
    vec3 dy = abs(pu.z - pc.z) < abs(pc.z - pd.z) ? pu - pc : pc - pd;
    vec3 n = normalize(cross(dx, dy));
    if (n.z < 0.0) n = -n;
    float rnd = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + uFrame);
    float raggioUv = clamp(uRaggio / (-z0 * uProj.y) * 0.5, 0.002, 0.09);
    float occ = 0.0;
    const int N = 10;
    for (int i = 0; i < N; i++) {
      float t = (float(i) + 0.5) / float(N);
      float a = (float(i) + rnd) * 2.39996323;
      vec2 o = vec2(cos(a) / (uProj.x / uProj.y), sin(a)) * (t * t * 0.8 + 0.2) * raggioUv;
      vec2 uv = vUv + o;
      vec3 ps = posVista(uv, zVista(uv));
      vec3 v = ps - pc;
      float l = length(v);
      float nv = dot(n, v) / max(l, 1e-4);
      float peso = 1.0 - smoothstep(uRaggio * 0.9, uRaggio * 2.2, l);
      occ += max(0.0, nv - 0.12) * peso;
    }
    float ao = 1.0 - clamp(occ / float(N) * 1.9, 0.0, 0.85);
    ao = mix(ao, 1.0, smoothstep(90.0, 160.0, -z0));
    gl_FragColor = vec4(ao, ao, ao, 1.0);
  }`;

// Sfocatura che rispetta i bordi (usa la profondita'): toglie il rumore dell'AO senza sbavare sugli spigoli
const FRAMMENTO_SFOCA_AO = `
  uniform sampler2D tDiffuse;
  uniform sampler2D tProfondita;
  uniform vec2 uDir;
  uniform vec2 uNearFar;
  varying vec2 vUv;
  float zVista(vec2 uv) {
    float d = texture2D(tProfondita, uv).x;
    return (uNearFar.x * uNearFar.y) / ((uNearFar.y - uNearFar.x) * d - uNearFar.y);
  }
  void main() {
    float zc = zVista(vUv);
    float somma = 0.0, pesi = 0.0;
    for (int i = -3; i <= 3; i++) {
      vec2 uv = vUv + uDir * float(i);
      float w = (1.0 - abs(float(i)) / 4.0) / (1.0 + abs(zVista(uv) - zc) * 6.0 / max(-zc, 1.0) * 40.0);
      somma += texture2D(tDiffuse, uv).r * w;
      pesi += w;
    }
    float v = somma / pesi;
    gl_FragColor = vec4(v, v, v, 1.0);
  }`;

// COMPOSIZIONE HDR: scena x ombre di contatto, poi la luce volumetrica (GLSL del modulo volumetrica.js)
function frammentoComposizione(glslVolumetrica) {
  return `
  uniform sampler2D tScena;
  uniform sampler2D tAO;
  uniform sampler2D tProfondita;
  uniform float uAO;
  varying vec2 vUv;
  ${glslVolumetrica}
  void main() {
    vec3 c = texture2D(tScena, vUv).rgb;
    // AO: scurisce soprattutto le zone in ombra/ambiente; le luci molto forti ne risentono meno
    float ao = mix(1.0, texture2D(tAO, vUv).r, uAO);
    c *= mix(ao, 1.0, clamp((max(c.r, max(c.g, c.b)) - 1.2) * 0.4, 0.0, 0.6));
    c = volumetricaApplica(c, vUv, texture2D(tProfondita, vUv).x);
    gl_FragColor = vec4(max(c, 0.0), 1.0);
  }`;
}

// FINALE: nitidezza, + bagliore, esposizione, tone mapping, color grading, sRGB (GLSL del modulo colore.js)
function frammentoFinale(glslColore) {
  return `
  uniform sampler2D tHDR;
  uniform sampler2D tBagliore;
  uniform float uBagliore;
  uniform vec2 uPixel;
  uniform float uLumaInAlfa;   // 1 = dopo c'e' l'FXAA (vuole la luminosita' nel canale alfa)
  varying vec2 vUv;
  ${glslColore}
  vec3 lineareASRGB(vec3 c) {
    return mix(c * 12.92, 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
  }
  void main() {
    vec3 c = texture2D(tHDR, vUv).rgb;
    // nitidezza: la differenza con i vicini, limitata (niente aloni)
    vec3 vic = (texture2D(tHDR, vUv + vec2(uPixel.x, 0.0)).rgb + texture2D(tHDR, vUv - vec2(uPixel.x, 0.0)).rgb +
                texture2D(tHDR, vUv + vec2(0.0, uPixel.y)).rgb + texture2D(tHDR, vUv - vec2(0.0, uPixel.y)).rgb) * 0.25;
    // lo scurimento e' limitato in proporzione al punto stesso: attorno a un punto molto piu' chiaro (stella, lampada)
    // non nasce l'anello scuro a "+" che lo faceva sembrare una crocetta
    c += clamp(c - vic, -0.35 * c, vec3(0.6)) * 0.28;
    c += texture2D(tBagliore, vUv).rgb * uBagliore;          // 3. bagliore
    c = coloreEsposizione(max(c, 0.0));                      // 4. esposizione
    c = coloreToneMapping(c);                                //    tone mapping (una volta sola)
    c = coloreGrading(clamp(c, 0.0, 1.0), vUv);              // 5. color grading
    c = lineareASRGB(clamp(c, 0.0, 1.0));                    // 6. sRGB (una volta sola)
    c = clamp(coloreFinitura(c, vUv), 0.0, 1.0);
    gl_FragColor = vec4(c, mix(1.0, dot(c, vec3(0.299, 0.587, 0.114)), uLumaInAlfa));
  }`;
}

// 7. ANTIALIASING: FXAA (Timothy Lottes, versione compatta) sull'immagine gia' in sRGB; la luminosita' e' nel canale alfa
const FRAMMENTO_FXAA = `
  uniform sampler2D tDiffuse;
  uniform vec2 uPixel;
  varying vec2 vUv;
  void main() {
    vec4 m = texture2D(tDiffuse, vUv);
    float lNO = texture2D(tDiffuse, vUv + vec2(-1.0, 1.0) * uPixel).a;
    float lNE = texture2D(tDiffuse, vUv + vec2(1.0, 1.0) * uPixel).a;
    float lSO = texture2D(tDiffuse, vUv + vec2(-1.0, -1.0) * uPixel).a;
    float lSE = texture2D(tDiffuse, vUv + vec2(1.0, -1.0) * uPixel).a;
    float lM = m.a;
    float lMin = min(lM, min(min(lNO, lNE), min(lSO, lSE)));
    float lMax = max(lM, max(max(lNO, lNE), max(lSO, lSE)));
    float soglia = max(0.0312, lMax * 0.125);
    if (lMax - lMin < soglia) { gl_FragColor = vec4(m.rgb, 1.0); return; }
    // un solo campione diverso dagli altri quattro e' un punto isolato (stella, lampada lontana), non un bordo:
    // senza questa uscita i punti diventavano crocette
    float a1 = min(lNO, lNE), a2 = max(lNO, lNE), b1 = min(lSO, lSE), b2 = max(lSO, lSE);
    float max2 = max(max(min(a2, b2), max(a1, b1)), min(max(a2, b2), lM));
    float min2 = min(min(max(a1, b1), min(a2, b2)), max(min(a1, b1), lM));
    if (max2 - lMin < soglia || lMax - min2 < soglia) { gl_FragColor = vec4(m.rgb, 1.0); return; }
    vec2 dir = vec2(-((lNO + lNE) - (lSO + lSE)), (lNO + lSO) - (lNE + lSE));
    float riduci = max((lNO + lNE + lSO + lSE) * 0.03125, 0.0078125);
    dir = clamp(dir / (min(abs(dir.x), abs(dir.y)) + riduci), vec2(-8.0), vec2(8.0)) * uPixel;
    vec4 a = 0.5 * (texture2D(tDiffuse, vUv + dir * (1.0 / 3.0 - 0.5)) + texture2D(tDiffuse, vUv + dir * (2.0 / 3.0 - 0.5)));
    vec4 b = a * 0.5 + 0.25 * (texture2D(tDiffuse, vUv + dir * -0.5) + texture2D(tDiffuse, vUv + dir * 0.5));
    vec4 r = (b.a < lMin || b.a > lMax) ? a : b;
    // il punto non cambia piu' di meta' del contrasto locale: righe e fili larghi un punto non spariscono
    float quanto = clamp(0.5 * (lMax - lMin) / max(abs(r.a - lM), 0.0001), 0.0, 1.0);
    gl_FragColor = vec4(mix(m.rgb, r.rgb, quanto), 1.0);
  }`;

// grafica = l'oggetto creato da src/grafica/indice.js (moduli bagliore, volumetrica, colore; schermo)
export function creaPostprocesso(disegnatore, grafica) {
  const post = { attivo: true, ao: true, fxaa: true, msaa: 4, larghezza: 0, altezza: 0, qualita: "media" };
  const schermo = grafica.schermo;
  const bagliore = grafica.bagliore, volumetrica = grafica.volumetrica, colore = grafica.colore;
  const dimensione = new THREE.Vector2();

  const uAO = {
    tProfondita: { value: null }, uProj: { value: new THREE.Vector2(1, 1) }, uNearFar: { value: new THREE.Vector2(0.3, 9000) },
    uRaggio: { value: 1.6 }, uFrame: { value: 0 }
  };
  const uSfocaAO = { tDiffuse: { value: null }, tProfondita: { value: null }, uDir: { value: new THREE.Vector2() }, uNearFar: uAO.uNearFar };
  const uComposizione = Object.assign({ tScena: { value: null }, tAO: { value: null }, tProfondita: { value: null }, uAO: { value: 0.9 } }, volumetrica.uniformi);
  const uFinale = Object.assign({
    tHDR: { value: null }, tBagliore: { value: null }, uBagliore: { value: 0 }, uPixel: { value: new THREE.Vector2() }, uLumaInAlfa: { value: 0 }
  }, colore.uniformi);
  const uFxaa = { tDiffuse: { value: null }, uPixel: { value: new THREE.Vector2() } };
  const matAO = materialeSchermo(FRAMMENTO_AO, uAO);
  const matSfocaAO = materialeSchermo(FRAMMENTO_SFOCA_AO, uSfocaAO);
  const matComposizione = materialeSchermo(frammentoComposizione(volumetrica.glsl), uComposizione);
  const matFinale = materialeSchermo(frammentoFinale(colore.glsl), uFinale);
  const matFxaa = materialeSchermo(FRAMMENTO_FXAA, uFxaa);

  // 1. scena HDR (lineare, mezza precisione) con profondita' leggibile dai passaggi successivi
  const rtScena = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, depthBuffer: true, samples: 4 });
  rtScena.texture.generateMipmaps = false;
  rtScena.depthTexture = new THREE.DepthTexture(4, 4);
  rtScena.depthTexture.type = THREE.UnsignedIntType;
  const rtAO = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const rtAO2 = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);
  const rtHDR = new THREE.WebGLRenderTarget(4, 4, OPZIONI_HDR);           // scena composta (AO + luce volumetrica)
  const rtSRGB = new THREE.WebGLRenderTarget(4, 4, { minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, depthBuffer: false });   // 8 bit, gia' sRGB
  const nero = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
  nero.needsUpdate = true;
  const bianco = new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1);
  bianco.needsUpdate = true;
  post.bersagli = { scena: rtScena, hdr: rtHDR, srgb: rtSRGB, ao: rtAO };   // (per prove e strumenti)

  // statistiche: con piu' passaggi "info.render" ripartirebbe da zero ad ogni disegno; lo azzera gioco.js a inizio fotogramma
  disegnatore.info.autoReset = false;

  // Qualita' e interruttori (chiamata da impostazioni.js)
  post.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    post.qualita = chiave;
    post.attivo = p.attivo;
    post.ao = p.ao && effettoAttivo("ao");
    post.fxaa = p.fxaa && effettoAttivo("antialias");
    if (p.attivo && rtScena.samples !== p.msaa) {
      rtScena.samples = p.msaa;
      rtScena.dispose();   // si ricrea al prossimo disegno con i nuovi campioni
    }
    post.msaa = p.msaa;
  };

  function ridimensiona() {
    disegnatore.getDrawingBufferSize(dimensione);
    const w = Math.max(2, dimensione.x | 0), h = Math.max(2, dimensione.y | 0);
    if (w === post.larghezza && h === post.altezza) return;
    post.larghezza = w;
    post.altezza = h;
    rtScena.setSize(w, h);
    rtHDR.setSize(w, h);
    rtSRGB.setSize(w, h);
    rtAO.setSize(Math.max(2, (w / 2) | 0), Math.max(2, (h / 2) | 0));
    rtAO2.setSize(rtAO.width, rtAO.height);
    bagliore.ridimensiona(w, h);
    volumetrica.ridimensiona(w, h);
  }

  // Disegna un fotogramma. atmo = { direzioneSole, grigio, dt }
  post.disegna = function (scena, telecamera, notte, tempo, atmo) {
    if (!post.attivo) {
      disegnatore.setRenderTarget(null);
      disegnatore.render(scena, telecamera);
      return;
    }
    ridimensiona();
    const w = post.larghezza, h = post.altezza;
    const stato = {
      texScena: rtScena.texture, texProfondita: rtScena.depthTexture, telecamera: telecamera, ambiente: grafica.ctx.ambiente,
      sole: grafica.ctx.sole, notte: notte, tempo: tempo, dt: atmo && atmo.dt ? atmo.dt : 0.016, larghezza: w, altezza: h, atmo: atmo || null,
      esposizione: disegnatore.toneMappingExposure
    };

    // 1. scena HDR
    disegnatore.setRenderTarget(rtScena);
    disegnatore.render(scena, telecamera);

    // ombre di contatto (AO) dalla profondita', a meta' risoluzione
    if (post.ao) {
      uAO.tProfondita.value = rtScena.depthTexture;
      uSfocaAO.tProfondita.value = rtScena.depthTexture;
      const tg = Math.tan(telecamera.fov * Math.PI / 360);
      uAO.uProj.value.set(tg * telecamera.aspect, tg);
      uAO.uNearFar.value.set(telecamera.near, telecamera.far);
      uAO.uFrame.value = (tempo * 7.31) % 1;
      schermo.passaggio(matAO, rtAO);
      uSfocaAO.tDiffuse.value = rtAO.texture;
      uSfocaAO.uDir.value.set(1.6 / rtAO.width, 0);
      schermo.passaggio(matSfocaAO, rtAO2);
      uSfocaAO.tDiffuse.value = rtAO2.texture;
      uSfocaAO.uDir.value.set(0, 1.6 / rtAO.height);
      schermo.passaggio(matSfocaAO, rtAO);
    }

    // 2. luce volumetrica + composizione HDR (se non c'e' niente da comporre si usa direttamente la scena)
    volumetrica.disegna(stato);
    let texHDR = rtScena.texture;
    if (post.ao || volumetrica.attiva) {
      uComposizione.tScena.value = rtScena.texture;
      uComposizione.tProfondita.value = rtScena.depthTexture;
      uComposizione.tAO.value = post.ao ? rtAO.texture : bianco;
      uComposizione.uAO.value = post.ao ? 0.9 : 0;
      schermo.passaggio(matComposizione, rtHDR);
      texHDR = rtHDR.texture;
    }

    // 3. bagliore
    const b = bagliore.disegna(texHDR, stato);

    // 4-6. esposizione, tone mapping, color grading, sRGB
    colore.aggiorna(stato);
    uFinale.tHDR.value = texHDR;
    uFinale.tBagliore.value = b ? b.texture : nero;
    uFinale.uBagliore.value = b ? b.intensita : 0;
    uFinale.uPixel.value.set(1 / w, 1 / h);
    uFinale.uLumaInAlfa.value = post.fxaa ? 1 : 0;
    schermo.passaggio(matFinale, post.fxaa ? rtSRGB : null);

    // 7. antialiasing
    if (post.fxaa) {
      uFxaa.tDiffuse.value = rtSRGB.texture;
      uFxaa.uPixel.value.set(1 / w, 1 / h);
      schermo.passaggio(matFxaa, null);
    }
  };

  return post;
}
