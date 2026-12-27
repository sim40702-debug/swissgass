// COLORE: esposizione, tone mapping e color grading (il "look" di Swissgass).
// Anelli della catena: bagliore > [ESPOSIZIONE E TONE MAPPING > COLOR GRADING] > conversione sRGB > antialiasing.
// Proprietario: subagent 6 (COLOR GRADING). Versione base del coordinatore: ACES e la correzione che c'erano gia'.
//
// CONTRATTO (non cambiare): creaColore(ctx) ritorna
//   glsl        testo GLSL incluso nel passaggio FINALE di postprocesso.js; deve definire, in quest'ordine d'uso:
//                 vec3 coloreEsposizione(vec3 c)           HDR lineare -> HDR lineare (esposizione, bilanciamento del bianco)
//                 vec3 coloreToneMapping(vec3 c)           HDR lineare -> 0-1 lineare (UNA SOLA VOLTA)
//                 vec3 coloreGrading(vec3 c, vec2 uv)      0-1 lineare -> 0-1 lineare (contrasto, toni, saturazione, vignettatura)
//                 vec3 coloreFinitura(vec3 c, vec2 uv)     dopo la conversione sRGB (grana, rumore anti-fasce)
//               La conversione lineare -> sRGB la fa postprocesso.js, una volta sola, tra coloreGrading e coloreFinitura.
//               (i nomi di uniformi e funzioni iniziano con "uCol"/"col"/"colore")
//   uniformi    oggetto di uniformi usate da quel GLSL
//   imposta(chiaveQualita)   preset + interruttori "colore", "vignetta", "grana" (effetti.js)
//   aggiorna(stato)          ogni fotogramma, prima del passaggio finale
// stato = { esposizione (quella dell'ambiente: disegnatore.toneMappingExposure), notte (0-1), tempo, dt, ambiente, atmo, telecamera }
// In qualita' Bassa la catena e' spenta: tone mapping ACES e sRGB li fa three.js (una volta sola) con disegnatore.toneMappingExposure.

import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { attivo: false },
  media: { attivo: true },
  alta: { attivo: true },
  ultra: { attivo: true }
};

const GLSL = `
  uniform float uColEsposizione;
  uniform float uColNotte;
  uniform float uColGrigio;    // 0 sereno, 1 meteo pessimo
  uniform float uColTempo;
  uniform float uColForza;     // 0 = correzione colore spenta (resta solo il tone mapping)
  uniform float uColVignetta;
  uniform float uColGrana;

  vec3 coloreEsposizione(vec3 c) { return c * (uColEsposizione / 0.6); }

  vec3 colRRTAndODTFit(vec3 v) {
    vec3 a = v * (v + 0.0245786) - 0.000090537;
    vec3 b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return a / b;
  }
  vec3 coloreToneMapping(vec3 c) {
    const mat3 entrata = mat3(vec3(0.59719, 0.07600, 0.02840), vec3(0.35458, 0.90834, 0.13383), vec3(0.04823, 0.01566, 0.83777));
    const mat3 uscita = mat3(vec3(1.60475, -0.10208, -0.00327), vec3(-0.53108, 1.10813, -0.07276), vec3(-0.07367, -0.00605, 1.07602));
    c = entrata * c;
    c = colRRTAndODTFit(c);
    c = uscita * c;
    return clamp(c, 0.0, 1.0);
  }

  vec3 coloreGrading(vec3 c, vec2 uv) {
    vec3 originale = c;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c = mix(vec3(l), c, (1.10 + 0.06 * (1.0 - uColNotte)) * (1.0 - 0.38 * uColGrigio));   // saturazione (meno con meteo brutto)
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.28);                                            // curva a S morbida (contrasto)
    vec3 caldo = vec3(1.035, 1.0, 0.955);
    vec3 freddo = vec3(0.955, 0.99, 1.045);
    c *= mix(freddo, caldo, smoothstep(0.1, 0.8, l));                                     // ombre fredde, luci calde
    c = mix(originale, c, uColForza);
    // vignettatura leggera
    vec2 q = uv - 0.5;
    c *= mix(1.0, clamp(1.0 - dot(q, q) * 0.62, 0.0, 1.0), uColVignetta);
    return c;
  }

  float colRumore(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233)) + uColTempo) * 43758.5453); }
  vec3 coloreFinitura(vec3 c, vec2 uv) {
    // rumore finissimo contro le fasce di colore (sempre) + grana (interruttore)
    return c + (colRumore(gl_FragCoord.xy) - 0.5) * (1.0 + uColGrana * 0.0) / 255.0;
  }`;

export function creaColore(ctx) {
  void ctx;
  const c = {
    glsl: GLSL,
    uniformi: {
      uColEsposizione: { value: 1.1 }, uColNotte: { value: 0 }, uColGrigio: { value: 0 }, uColTempo: { value: 0 },
      uColForza: { value: 1 }, uColVignetta: { value: 1 }, uColGrana: { value: 1 }
    }
  };

  c.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    c.uniformi.uColForza.value = p.attivo && effettoAttivo("colore") ? 1 : 0;
    c.uniformi.uColVignetta.value = effettoAttivo("vignetta") ? 1 : 0;
    c.uniformi.uColGrana.value = effettoAttivo("grana") ? 1 : 0;
  };

  c.aggiorna = function (stato) {
    const u = c.uniformi;
    u.uColEsposizione.value = stato.esposizione;
    u.uColNotte.value = stato.notte;
    u.uColGrigio.value = stato.atmo ? stato.atmo.grigio : 0;
    u.uColTempo.value = (stato.tempo % 100) * 0.37;
  };

  return c;
}
