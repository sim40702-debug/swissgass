// RIFLESSI - terreno alleggerito: stessi vertici del pezzo lontano di terreno.js, ma un triangolo ogni "passo" punti.
// Non costa memoria: le forme leggere condividono gli attributi gia' sulla scheda video, cambia solo l'elenco dei triangoli
// (uno solo per tutti i pezzi, che hanno la stessa griglia). Proprietario: subagent 3.

import * as THREE from "three";

const elenchi = new Map();         // "lato,passo" -> BufferAttribute con i triangoli
const leggere = new WeakMap();     // forma del pezzo -> { passo: forma leggera }

function elenco(lato, passo) {
  const chiave = lato + "," + passo;
  if (elenchi.has(chiave)) return elenchi.get(chiave);
  const tacche = [];
  for (let i = 0; i < lato - 1; i += passo) tacche.push(i);
  tacche.push(lato - 1);
  const ind = [], k = tacche.length;
  for (let r = 0; r < k - 1; r++) for (let c = 0; c < k - 1; c++) {
    const a = tacche[r] * lato + tacche[c], b = tacche[r] * lato + tacche[c + 1], d = tacche[r + 1] * lato + tacche[c], e = tacche[r + 1] * lato + tacche[c + 1];
    ind.push(a, d, b, b, d, e);
  }
  // la "gonna" lungo i bordi (stesso giro di terreno.js): copre le fessure tra pezzi con passo diverso
  const giro = [];
  const L = lato - 1;
  for (const t of tacche) giro.push(t);
  for (const t of tacche) if (t > 0) giro.push(L + t);
  for (const t of tacche.slice().reverse()) if (t < L) giro.push(L * 2 + (L - t));
  for (const t of tacche.slice().reverse()) if (t < L) giro.push(L * 3 + (L - t));
  const vertice = function (j) {
    if (j <= L) return j;
    if (j <= 2 * L) return (j - L) * lato + L;
    if (j <= 3 * L) return L * lato + (3 * L - j);
    return (4 * L - j) * lato;
  };
  for (let j = 1; j < giro.length; j++) {
    const s1 = vertice(giro[j - 1]), s2 = vertice(giro[j]), g1 = lato * lato + giro[j - 1], g2 = lato * lato + giro[j];
    ind.push(s1, g1, s2, s2, g1, g2, s1, s2, g1, s2, g2, g1);
  }
  const at = new THREE.BufferAttribute(new Uint32Array(ind), 1);
  elenchi.set(chiave, at);
  return at;
}

export function formaTerreno(forma, passo) {
  if (passo <= 1) return forma;
  let v = leggere.get(forma);
  if (!v) { v = {}; leggere.set(forma, v); }
  if (v[passo]) return v[passo];
  // punti = lato^2 + 4 (lato - 1) + 1
  const lato = Math.round(Math.sqrt(forma.attributes.position.count + 7) - 2);
  if (lato * lato + (lato - 1) * 4 + 1 !== forma.attributes.position.count) return (v[passo] = forma);
  const g = new THREE.BufferGeometry();
  for (const nome of Object.keys(forma.attributes)) g.setAttribute(nome, forma.attributes[nome]);
  g.setIndex(elenco(lato, passo));
  if (forma.boundingSphere === null) forma.computeBoundingSphere();
  g.boundingSphere = forma.boundingSphere;
  return (v[passo] = g);
}
