// ARREDO: le forme ricche si vedono solo da vicino; oltre restano quelle semplici di sempre, con la dissolvenza dei campi di istanze.
// In Bassa le forme ricche non si disegnano: aspetto e costo di prima. Proprietario: subagent 9. Vedi docs/grafica/edifici.md

import { livelloPBR } from "./pbr_shader.js";
import { effettoAttivo, livello } from "./effetti.js";

// Metri fino a cui si vede la forma ricca (poi moltiplicati per "distanza" di istanze.js: 0,85 in Media, 1 in Alta, 1,5 in Ultra)
export const PRESET = { bassa: { ricco: 0 }, media: { ricco: 30 }, alta: { ricco: 50 }, ultra: { ricco: 55 } };

const NIENTE = -1000;          // un livello con questa distanza non sceglie nessun blocco: nessuna chiamata di disegno
const registrati = [];
let ricco = 0;

function applica(v) {
  const da = ricco * v.fattore;
  if (v.a === 0) v.campo.distanze([[0, da > 0 ? da : NIENTE]]);                    // solo ricca: si aggiunge a cio' che c'e' gia'
  else v.campo.distanze([[0, da > 0 ? da : NIENTE], [da, v.a]].concat(v.altri));
}

// campo = primo livello la forma ricca, secondo quella semplice (visibile fino ad "a" metri), poi eventuali altri livelli [da, a].
// a = 0: il campo ha solo la forma ricca. fattore = quanto piu' in la' della distanza del preset
export function registraRicco(campo, a, fattore, altri) {
  if (!campo) return campo;
  const v = { campo: campo, a: a, fattore: fattore || 1, altri: altri || [] };
  registrati.push(v);
  applica(v);
  return campo;
}

// La chiama impostaEdifici (edifici.js) a ogni cambio di qualita', dopo grafica.imposta
export function impostaArredo(chiave) {
  ricco = livelloPBR.valore > 0 && effettoAttivo("rilievo") ? livello(PRESET, chiave).ricco : 0;
  for (const v of registrati) applica(v);
}
