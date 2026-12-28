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

import * as THREE from "three";
import { effettoAttivo, livello } from "./effetti.js";
import { LOOK, mescolaLook, lookNeutro, pesiLook, sfumaPeso } from "./colore_look.js";

// grana e vignetta: forza per preset (l'interruttore le porta a zero)
export const PRESET = {
  bassa: { attivo: false, grana: 0, vignetta: 0 },
  media: { attivo: true, grana: 0.8, vignetta: 1 },
  alta: { attivo: true, grana: 1, vignetta: 1 },
  ultra: { attivo: true, grana: 1, vignetta: 1 }
};
const VIGNETTA = 0.4;       // quanto si scuriscono gli angoli: x 0.5 (0.4 = -20% di luce, circa -9% a schermo)

const GLSL = `
  uniform vec3 uColGuadagno;    // esposizione x bilanciamento del bianco
  uniform vec3 uColToni;        // x ombre alzate, y contrasto, z saturazione
  uniform vec3 uColScure;       // tinta delle zone scure
  uniform vec3 uColChiare;      // tinta delle zone chiare
  uniform vec3 uColFinale;      // x vignettatura, y grana (livelli su 255), z istante (cambia il disegno del rumore)

  vec3 coloreEsposizione(vec3 c) {
    c *= uColGuadagno;
    // ombre: guadagno sulla luminanza, pieno nel nero e nullo nei mezzitoni (i colori non cambiano tinta)
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722)) * 9.0;
    return c * (1.0 + uColToni.x / (1.0 + l * l));
  }

  // Curva ACES (la stessa di three.js in Bassa), senza la costante che tagliava a zero tutto quello che sta sotto 0.0033:
  // cosi' i neri conservano dettaglio.
  vec3 colCurva(vec3 v) { return v * (v + 0.0245786) / (v * (0.983729 * v + 0.4329510) + 0.238081); }
  vec3 coloreToneMapping(vec3 c) {
    const mat3 entrata = mat3(vec3(0.59719, 0.07600, 0.02840), vec3(0.35458, 0.90834, 0.13383), vec3(0.04823, 0.01566, 0.83777));
    const mat3 uscita = mat3(vec3(1.60475, -0.10208, -0.00327), vec3(-0.53108, 1.10813, -0.07276), vec3(-0.07367, -0.00605, 1.07602));
    vec3 aces = clamp(uscita * colCurva(entrata * c), 0.0, 1.0);
    // ACES porta le luci colorate forti verso un'altra tinta (rosso -> arancione, verde -> giallo). Per quelle, e solo per
    // quelle, la curva si applica al canale piu' forte e gli altri lo seguono in proporzione: la tinta resta.
    float p = max(c.r, max(c.g, c.b));
    float s = 1.0 - min(c.r, min(c.g, c.b)) / max(p, 1e-4);
    float forte = smoothstep(0.6, 0.95, s) * smoothstep(0.35, 1.3, p);
    float f = colCurva(vec3(p)).x;
    float bianca = p / (p + 12.0);                                    // le luci fortissime sbiancano un po', mai del tutto
    vec3 tinta = mix(c / max(p, 1e-4), vec3(1.0), bianca * bianca) * min(f, 1.0);
    return mix(aces, tinta, forte);
  }

  vec3 coloreGrading(vec3 c, vec2 uv) {
    vec3 r = sqrt(c);                                                 // spazio quasi percettivo: il perno e' il grigio medio
    r = mix(r, r * r * (3.0 - 2.0 * r), uColToni.y);
    c = r * r;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float p = max(c.r, max(c.g, c.b));
    float s = (p - min(c.r, min(c.g, c.b))) / max(p, 1e-4);
    c = max(mix(vec3(l), c, mix(uColToni.z, 1.0, s * s)), 0.0);       // i colori gia' pieni non si caricano oltre
    c *= mix(uColScure, uColChiare, smoothstep(0.02, 0.5, l));
    vec2 q = uv - 0.5;
    return c * (1.0 - dot(q, q) * uColFinale.x);
  }

  float colCaso(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + uColFinale.z);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
  }
  vec3 coloreFinitura(vec3 c, vec2 uv) {
    // rumore di un livello contro le fasce (sempre) + grana: piena nei grigi scuri, nulla nel nero e verso il bianco
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    float grana = uColFinale.y * (1.0 - l) * (1.0 - l) * smoothstep(0.0, 0.12, l);
    return c + (colCaso(gl_FragCoord.xy) - 0.5) * (1.0 + 2.0 * grana) / 255.0;
  }`;

export function creaColore(ctx) {
  const uniformi = {
    uColGuadagno: { value: new THREE.Vector3(1.7, 1.7, 1.7) }, uColToni: { value: new THREE.Vector3(0, 0, 1) },
    uColScure: { value: new THREE.Vector3(1, 1, 1) }, uColChiare: { value: new THREE.Vector3(1, 1, 1) },
    uColFinale: { value: new THREE.Vector3(0, 0, 0) }
  };
  const c = { glsl: GLSL, uniformi: uniformi, look: {}, pesi: null, galleria: 0 };     // look, pesi: letti dalle prove
  let correzione = true, vignetta = 1, grana = 1, ultimo = -1e9, senzaCatena = false;
  lookNeutro(c.look);

  c.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    senzaCatena = !p.attivo;
    correzione = p.attivo && effettoAttivo("colore");
    vignetta = effettoAttivo("vignetta") ? VIGNETTA * p.vignetta : 0;
    grana = effettoAttivo("grana") ? p.grana : 0;
  };

  c.aggiorna = function (stato) {
    const u = uniformi, l = c.look;
    const p = c.pesi = pesiLook(stato.ambiente, ctx.grafica && ctx.grafica.gallerie);
    // dopo una pausa (mappa aperta, primo fotogramma) si parte dal valore giusto
    c.galleria = p.galleria = sfumaPeso(c.galleria, p.galleria, stato.dt, Math.abs(stato.tempo - ultimo) > 1);
    ultimo = stato.tempo;
    if (correzione) mescolaLook(p, l); else lookNeutro(l);
    const b = l.bianco, k = stato.esposizione / 0.6 * l.espo / (0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2]);
    u.uColGuadagno.value.set(b[0] * k, b[1] * k, b[2] * k);
    u.uColToni.value.set(l.ombre, l.contrasto, l.satura);
    u.uColScure.value.fromArray(l.scure);
    u.uColChiare.value.fromArray(l.chiare);
    u.uColFinale.value.set(vignetta, grana * l.grana, stato.tempo * 7.13 % 1);
  };

  // In Bassa la catena non c'e': dell'intero look resta solo la luce della galleria, sull'esposizione che usa three.js
  // (un numero: nessun costo). ambiente.js la riscrive a ogni fotogramma e poi chiama i suoi osservatori.
  if (ctx.ambiente && ctx.ambiente.osservatori) ctx.ambiente.osservatori.push(function (amb) {
    if (!senzaCatena) return;
    c.galleria = sfumaPeso(c.galleria, pesiLook(amb, ctx.grafica && ctx.grafica.gallerie).galleria, amb.tempo - ultimo, Math.abs(amb.tempo - ultimo) > 1);
    ultimo = amb.tempo;
    ctx.disegnatore.toneMappingExposure *= 1 + (LOOK.galleria.espo - 1) * c.galleria;
  });

  return c;
}
