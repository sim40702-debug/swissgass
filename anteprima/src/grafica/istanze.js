// ISTANZE: oggetti ripetuti disegnati dalla scheda video in gruppi (istanze GPU), con livelli di dettaglio (LOD),
// esclusione per blocchi (culling) e dissolvenza in distanza.
// Proprietario: subagent 1 (PROCEDURAL INSTANCING). Versione base del coordinatore: vuota (il gioco usa gia' InstancedMesh
// in alberi.js, erba.js, arredo.js, dettagli.js, segnali.js, strade.js, opere.js, trasporti.js, lontano.js).
//
// CONTRATTO (non cambiare): creaIstanze(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "dissolvenza" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato (mondo: vedi docs/GRAFICA.md)
//   aggiorna(stato)          ogni fotogramma, prima del disegno
// stato = { dt, tempo, telecamera, moto, ambiente, mondo, x, z } (x, z = punto attorno a cui si costruisce il mondo)
// Qui vanno anche le funzioni comuni che gli altri file del subagent importano (distribuzione con seme fisso, LOD, ...).

import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { dissolvenza: false },
  media: { dissolvenza: true },
  alta: { dissolvenza: true },
  ultra: { dissolvenza: true }
};

export function creaIstanze(ctx) {
  void ctx;
  const i = { dissolvenza: true };
  i.imposta = function (chiave) {
    i.dissolvenza = livello(PRESET, chiave).dissolvenza && effettoAttivo("dissolvenza");
  };
  i.prepara = function () {};
  i.aggiorna = function () {};
  return i;
}
