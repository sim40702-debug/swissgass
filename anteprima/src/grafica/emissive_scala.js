// SCALA DELLE INTENSITA' EMISSIVE: una tabella sola per tutte le sorgenti luminose del gioco.
// Proprietario: subagent 4. Come regolarla: docs/grafica/bagliore.md
//
// Valori HDR in unita' della scena (lineari, prima dell'esposizione): e' la luminanza del punto piu' chiaro della sorgente.
// A schermo il valore diventa  v x esposizione / 0.6 : di notte (esposizione 1.55) x 2.6, a mezzogiorno (1.0) x 1.7.
// Confronti: asfalto al sole 0.15-0.3, muro bianco al sole 1.1-1.5, asfalto di notte 0.003, sotto un lampione 0.1.
//   giorno / notte   Media, Alta, Ultra
//   bassa            [giorno, notte] in qualita' Bassa (niente bagliore: i valori di prima; null = spenta come prima)
// Sotto 0.75 di notte una superficie non arriva alla soglia del bagliore: li' stanno le cose che si devono LEGGERE.

import * as THREE from "three";

export const SCALA = {
  spia:            { colore: 0xffffff, giorno: 0.5,  notte: 0.3,  bassa: [0.3, 0.3] },     // spie e strumenti
  schermo:         { colore: 0xffffff, giorno: 0.45, notte: 0.4,  bassa: [0.08, 0.58] },     // tabelloni, orologi, pannelli informativi (testo)
  finestra:        { colore: 0xffffff, giorno: 0,    notte: 0.75, bassa: [0, 2.2] },     // finestre delle case (la mappa "luce" fa il resto)
  vetroStazione:   { colore: 0xffd9a0, giorno: 0,    notte: 0.55, bassa: [0, 0.85] },
  vetrina:         { colore: 0xffffff, giorno: 0.25, notte: 1.15, bassa: [0, 2.2] },     // vetrine e insegne dei negozi al piano terra
  insegna:         { colore: 0xffffff, giorno: 0.6,  notte: 1.0,  bassa: [0.3, 1] },     // insegne con il testo
  sagomaLontana:   { colore: 0xffc987, giorno: 0,    notte: 0.55, bassa: null },    // punti di luce delle citta' lontane
  finestrinoTreno: { colore: 0xfff0d2, giorno: 0.1,  notte: 0.8,  bassa: [0, 0.6] },
  neonPensilina:   { colore: 0xfff2dc, giorno: 0.25, notte: 3.0,  bassa: [0.15, 2.75] },    // plafoniere e lampioni della stazione
  lampione:        { colore: 0xffc987, giorno: 0,    notte: 5.0,  bassa: [0, 6] },
  lampadaGalleria: { colore: 0xffe2a8, giorno: 4.0,  notte: 4.0,  bassa: [1, 1] },
  semaforo:        { colore: 0xffffff, giorno: 2.6,  notte: 1.5,  bassa: [0.6, 0.6] },
  fanalino:        { colore: 0xff1a10, giorno: 1.6,  notte: 3.2,  bassa: null },    // luce di posizione dietro
  stop:            { colore: 0xff1a10, giorno: 6.5,  notte: 7.5,  bassa: null },    // stessa lampada mentre si frena
  freccia:         { colore: 0xff8a10, giorno: 6.0,  notte: 6.0,  bassa: null },
  fiamma:          { colore: 0xff6a12, giorno: 3.0,  notte: 4.0,  bassa: [1, 1] },
  faro:            { colore: 0xfff0d0, giorno: 6.0,  notte: 14.0, bassa: null }     // faro della moto (acceso anche di giorno, come per legge)
};

// Stato comune: lo aggiorna emissive.js a ogni fotogramma
export const statoScala = { notte: 0, bassa: false };

export function valoreEmissivo(nome, notte, bassa) {
  const s = SCALA[nome], n = notte === undefined ? statoScala.notte : notte;
  if (bassa === undefined ? statoScala.bassa : bassa) return s.bassa === null ? 0 : s.bassa[0] + (s.bassa[1] - s.bassa[0]) * n;
  return s.giorno + (s.notte - s.giorno) * n;
}

// --- Materiali collegati alla scala -----------------------------------------------------------------------------------
// collegaEmissivo(materiale, "lampione")            accende il materiale secondo la tabella, a ogni ora
//   opzioni: colore (al posto di quello della tabella; false = lascia quello del materiale), forza (moltiplicatore)
// Cambiano solo numeri (uniforme "emissive"): mai una ricompilazione. MeshBasicMaterial: si scala "color".
const collegati = new Map();
export function collegaEmissivo(materiale, nome, opzioni) {
  const o = opzioni || {};
  const campo = materiale.emissive ? "emissive" : "color";
  if (o.colore !== false) materiale[campo].set(o.colore === undefined ? SCALA[nome].colore : o.colore);
  collegati.set(materiale, { nome: nome, forza: o.forza === undefined ? 1 : o.forza, base: materiale[campo].clone(), basico: !materiale.emissive });
  scrivi(materiale, collegati.get(materiale));
  return materiale;
}
function scrivi(m, c) {
  const v = valoreEmissivo(c.nome) * c.forza;
  if (c.basico) m.color.copy(c.base).multiplyScalar(v);
  else m.emissiveIntensity = v;
}
export function cambiaSorgente(materiale, nome) {
  const c = collegati.get(materiale);
  if (c && c.nome !== nome) { c.nome = nome; scrivi(materiale, c); }
}
export function scollegaEmissivo(materiale) { collegati.delete(materiale); }

let ultimaNotte = -1, ultimaBassa = null;
export function aggiornaScala(notte, bassa) {
  statoScala.notte = notte;
  statoScala.bassa = bassa;
  for (const u of uniformi) u.uniforme.value = valoreEmissivo(u.nome);
  if (Math.abs(notte - ultimaNotte) < 1e-4 && bassa === ultimaBassa) return;
  ultimaNotte = notte;
  ultimaBassa = bassa;
  for (const [m, c] of collegati) scrivi(m, c);
}

// Uniforme { value } che segue la tabella: per gli shader che calcolano da soli l'emissione (facciate, sagome lontane)
const uniformi = [];
export function uniformeScala(nome) {
  let u = uniformi.find(function (x) { return x.nome === nome; });
  if (!u) { u = { nome: nome, uniforme: { value: valoreEmissivo(nome) } }; uniformi.push(u); }
  return u.uniforme;
}

export function coloreSorgente(nome) { return new THREE.Color(SCALA[nome].colore); }
