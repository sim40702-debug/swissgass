// LUCE VOLUMETRICA: raggi e foschia che rispettano le ombre.
// Anello della catena: scena HDR > [LUCE VOLUMETRICA] > bagliore > tone mapping.
// Proprietario: subagent 5 (VOLUMETRIC LIGHT). Versione base del coordinatore: solo il riverbero del sole che c'era gia'.
//
// CONTRATTO (non cambiare): creaVolumetrica(ctx) ritorna
//   glsl        testo GLSL incluso nel passaggio di COMPOSIZIONE HDR di postprocesso.js; deve definire
//                 vec3 volumetricaApplica(vec3 coloreHDR, vec2 uv, float profondita)
//               (profondita' = valore grezzo 0-1 del buffer; i nomi di uniformi e funzioni iniziano con "uVol"/"vol")
//   uniformi    oggetto di uniformi usate da quel GLSL (vengono unite a quelle del passaggio)
//   attiva      true se in questo fotogramma c'e' qualcosa da comporre (altrimenti il passaggio puo' saltare)
//   imposta(chiaveQualita)            preset + interruttore "volumetrica" (effetti.js)
//   ridimensiona(larghezza, altezza)
//   disegna(stato)                    chiamata prima della composizione: qui vanno i passaggi a risoluzione ridotta
// stato = { texScena, texProfondita, telecamera, ambiente, sole, notte, tempo, dt, larghezza, altezza, atmo }
//   atmo = { direzioneSole (Vector3), grigio (0-1) }

import * as THREE from "three";
import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { attivo: false },
  media: { attivo: true },
  alta: { attivo: true },
  ultra: { attivo: true }
};

const GLSL = `
  uniform vec3 uVolSole;       // posizione del sole sullo schermo (uv) e intensita' del riverbero
  uniform float uVolAspetto;
  vec3 volumetricaApplica(vec3 c, vec2 uv, float profondita) {
    // riverbero del sole: alone morbido nel cielo e un velo leggero sulle cose davanti
    if (uVolSole.z > 0.0) {
      float dS = length((uv - uVolSole.xy) * vec2(uVolAspetto, 1.0));
      float alone = exp(-dS * 4.5) * 0.28 + exp(-dS * 20.0) * 0.8 + exp(-dS * 90.0) * 2.5;
      float cielo = step(0.99999, profondita);
      c += vec3(1.0, 0.84, 0.6) * alone * uVolSole.z * mix(0.2, 1.0, cielo);
    }
    return c;
  }`;

export function creaVolumetrica(ctx) {
  void ctx;
  const avanti = new THREE.Vector3(), vSole = new THREE.Vector3();
  const v = {
    glsl: GLSL,
    uniformi: { uVolSole: { value: new THREE.Vector3(0.5, 0.5, 0) }, uVolAspetto: { value: 1.78 } },
    attiva: false,
    abilitata: true
  };

  v.imposta = function (chiave) {
    v.abilitata = livello(PRESET, chiave).attivo && effettoAttivo("volumetrica");
  };

  v.ridimensiona = function () {};

  v.disegna = function (stato) {
    const u = v.uniformi, telecamera = stato.telecamera, atmo = stato.atmo;
    u.uVolSole.value.z = 0;
    u.uVolAspetto.value = telecamera.aspect;
    v.attiva = false;
    if (!v.abilitata) return;
    // sole sullo schermo (solo se davanti alla telecamera, sopra l'orizzonte e non coperto dalle nuvole)
    if (atmo && atmo.direzioneSole && atmo.direzioneSole.y > 0.02) {
      telecamera.getWorldDirection(avanti);
      const davanti = avanti.dot(atmo.direzioneSole);
      if (davanti > 0.15) {
        vSole.copy(atmo.direzioneSole).multiplyScalar(1000).add(telecamera.position).project(telecamera);
        u.uVolSole.value.set(vSole.x * 0.5 + 0.5, vSole.y * 0.5 + 0.5,
          Math.pow((davanti - 0.15) / 0.85, 2.0) * (1 - atmo.grigio * 0.85) * Math.min(1, atmo.direzioneSole.y * 6) * 0.9);
        v.attiva = true;
      }
    }
  };

  return v;
}
