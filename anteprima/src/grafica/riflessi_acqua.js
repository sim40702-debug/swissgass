// RIFLESSI - le superfici d'acqua piane: quali sono, dove sono, se si vedono davvero. Proprietario: subagent 3.
//
// Ogni specchio d'acqua orizzontale (Lago Maggiore, Lago di Vogorno, laghetti con quota unica) si registra con la sua quota.
// Per scegliere il piu' importante si lanciano pochi raggi dallo schermo sul piano dell'acqua: quanti cadono dentro il lago
// dice quanta parte dello schermo occupa. Se davanti ci sono case o colline lo dice la scheda video (occlusion query sul
// disegno vero dell'acqua): coperto = nessuna riflessione, costo zero.

import * as THREE from "three";

export const superfici = [];

// s = { nome, quota, mesh, dentro(x, z), minX, maxX, minZ, maxZ }
export function registraAcqua(s) {
  s.parte = 0;          // parte dello schermo (0-1), senza contare chi sta davanti
  s.vista = 0;          // fotogrammi dall'ultima volta che si e' vista davvero (0 = adesso)
  s.piano = new THREE.Plane(new THREE.Vector3(0, 1, 0), -s.quota);
  superfici.push(s);
  spia(s);
}

// Occlusion query attorno al disegno dell'acqua nella scena vera: il risultato arriva un paio di fotogrammi dopo.
let telecameraVera = null;
function spia(s) {
  let domanda = null, inCorso = false, aperta = false;
  s.mai = true;                                   // nessuna risposta ancora: si suppone visibile
  s.mesh.onBeforeRender = function (disegnatore, scena, telecamera) {
    if (telecamera !== telecameraVera || inCorso) return;
    const gl = disegnatore.getContext();
    if (!domanda) domanda = gl.createQuery();
    gl.beginQuery(gl.ANY_SAMPLES_PASSED_CONSERVATIVE, domanda);
    aperta = true;
  };
  s.mesh.onAfterRender = function (disegnatore) {
    if (!aperta) return;
    const gl = disegnatore.getContext();
    gl.endQuery(gl.ANY_SAMPLES_PASSED_CONSERVATIVE);
    aperta = false;
    inCorso = true;
  };
  s.leggi = function (gl) {
    s.vista++;
    if (!inCorso || !gl.getQueryParameter(domanda, gl.QUERY_RESULT_AVAILABLE)) return;
    inCorso = false;
    s.mai = false;
    if (gl.getQueryParameter(domanda, gl.QUERY_RESULT)) s.vista = 0;
  };
}

const RX = 12, RY = 9;        // raggi sullo schermo
const raggio = new THREE.Vector3(), occhio = new THREE.Vector3();

// Aggiorna "parte" di ogni superficie. vistaMassima = metri oltre i quali l'acqua non conta (nebbia compresa)
export function guardaAcqua(disegnatore, telecamera, vistaMassima, conRaggi) {
  telecameraVera = telecamera;
  const gl = disegnatore.getContext();
  for (const s of superfici) s.leggi(gl);
  if (!conRaggi) return;
  occhio.setFromMatrixPosition(telecamera.matrixWorld);
  const vicine = [];
  for (const s of superfici) {
    s.parte = 0;
    const d = Math.hypot(Math.max(s.minX - occhio.x, 0, occhio.x - s.maxX), Math.max(s.minZ - occhio.z, 0, occhio.z - s.maxZ));
    if (occhio.y > s.quota + 0.05 && d < vistaMassima) vicine.push(s);
  }
  if (vicine.length === 0) return;
  for (let i = 0; i < RX; i++) {
    for (let j = 0; j < RY; j++) {
      raggio.set((i + 0.5) / RX * 2 - 1, (j + 0.5) / RY * 2 - 1, 0.5).unproject(telecamera).sub(occhio).normalize();
      if (raggio.y > -0.0004) continue;
      for (const s of vicine) {
        const t = (s.quota - occhio.y) / raggio.y;
        if (t > vistaMassima) continue;
        const x = occhio.x + raggio.x * t, z = occhio.z + raggio.z * t;
        if (x < s.minX || x > s.maxX || z < s.minZ || z > s.maxZ || !s.dentro(x, z)) continue;
        // lontano conta meno: li' il riflesso e' quasi solo cielo e la foschia lo copre
        s.parte += (1 - 0.6 * t / vistaMassima) / (RX * RY);
      }
    }
  }
}
