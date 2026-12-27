// RISERVA DI LUCI VERE: poche SpotLight sempre in scena, date alle lampade piu' vicine alla moto. Proprietario: subagent 4.
// Illuminano moto, pilota, muri e oggetti con riflessi veri; a terra sostituiscono la chiazza finta della stessa lampada.
//
// Il numero e' fisso per qualita' (PRESET in emissive.js): cambiarlo fa ricompilare i programmi, quindi succede solo dal menu.
// Una luce spenta resta in scena con intensita' 0. Il passaggio da una lampada all'altra non si vede: la quota di ogni lampada
// dipende solo dalle distanze e vale zero proprio quando un'altra la supera in classifica (niente tempi, niente scatti).

import * as THREE from "three";
import { comuni, MAX_LUCI_VERE } from "./emissive_chiazze.js";

const CELLA = 60;            // metri della griglia di ricerca
const PORTATA = 34;          // oltre questa distanza dalla moto una lampada resta finta
const SFUMA = 0.35;          // parte finale della distanza in cui la quota scende a zero

export function creaRiserva(scena) {
  const r = { luci: [], griglia: new Map(), quante: 0, tipi: {} };

  // tipo = { colore, illuminamento (a terra sotto la lampada), alta (m), sempre (true = anche di giorno) }
  // punti = numeri in fila x, y, z (posizione della lampada)
  r.registra = function (nome, tipo, punti) {
    r.tipi[nome] = Object.assign({ nome: nome, quota: 1, colore: new THREE.Color(1, 1, 1) }, tipo);
    for (let i = 0; i < punti.length; i += 3) {
      const k = Math.floor(punti[i] / CELLA) + "," + Math.floor(punti[i + 2] / CELLA);
      let l = r.griglia.get(k);
      if (!l) { l = []; r.griglia.set(k, l); }
      l.push({ x: punti[i], y: punti[i + 1], z: punti[i + 2], tipo: r.tipi[nome] });
      r.quante++;
    }
  };

  r.numero = function (n) {
    n = Math.min(n, MAX_LUCI_VERE);
    while (r.luci.length > n) { const l = r.luci.pop(); scena.remove(l, l.target); l.dispose(); }
    while (r.luci.length < n) {
      const l = new THREE.SpotLight(0xffffff, 0, 30, 1.25, 0.6, 2);
      l.castShadow = false;
      l.position.set(0, -500, 0);
      l.target.position.set(0, -510, 0);
      scena.add(l, l.target);
      r.luci.push(l);
    }
    for (let i = n; i < MAX_LUCI_VERE; i++) comuni.uChVere.value[i].set(0, -1e4, 0, 0);
  };

  const vicine = [];
  r.aggiorna = function (x, y, z, notte) {
    const n = r.luci.length;
    if (n === 0) return;
    vicine.length = 0;
    const cx = Math.floor(x / CELLA), cz = Math.floor(z / CELLA);
    for (let ix = cx - 1; ix <= cx + 1; ix++) for (let iz = cz - 1; iz <= cz + 1; iz++) {
      const l = r.griglia.get(ix + "," + iz);
      if (!l) continue;
      for (const s of l) {
        if (!s.tipo.sempre && notte < 0.02) continue;
        // il dislivello conta di piu': la lampada della strada di sopra (o della galleria di sotto) non e' "vicina"
        const dy = Math.max(0, Math.abs(s.y - s.tipo.alta - y) - 2) * 4;
        const d = Math.hypot(s.x - x, s.z - z, dy);
        if (d >= PORTATA) continue;
        s.d = d;
        // tiene in fila solo le n + 1 piu' vicine
        let i = vicine.length;
        while (i > 0 && vicine[i - 1].d > d) i--;
        if (i <= n) { vicine.splice(i, 0, s); if (vicine.length > n + 1) vicine.pop(); }
      }
    }
    const limite = vicine.length > n ? vicine[n].d : PORTATA;
    for (let i = 0; i < n; i++) {
      const luce = r.luci[i], s = i < vicine.length ? vicine[i] : null, v = comuni.uChVere.value[i];
      if (!s) { luce.intensity = 0; v.set(0, -1e4, 0, 0); continue; }
      let q = Math.min(1, Math.max(0, (limite - s.d) / (limite * SFUMA)));
      q = q * q * (3 - 2 * q);
      const t = s.tipo;
      luce.position.set(s.x, s.y - 0.12, s.z);
      luce.target.position.set(s.x, s.y - 10, s.z);
      luce.color.copy(t.colore);
      luce.intensity = t.illuminamento * t.quota * t.alta * t.alta * q * (t.sempre ? 1 : notte);   // candele: E = I / h2
      v.set(s.x, s.y, s.z, q);
      comuni.uChVereE.value[i].set(t.illuminamento * (t.sempre ? 1 : notte), t.alta, t.raggio, 0);
    }
  };
  return r;
}
