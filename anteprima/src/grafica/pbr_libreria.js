// PBR - libreria di materiali pronti per gli oggetti. Una riga basta:
//   vestiPBR(materiale, "legno")                         aggiunge le mappe a un materiale che c'e' gia' (colore, map ed
//                                                        emissive restano i suoi; ruvidita' e metallo solo se si passa base: true)
//   creaMaterialePBR("acciaio", { color: 0x8d9096 })     crea un MeshStandardMaterial con i valori fisici della ricetta
// Terzo parametro: correzioni della ricetta (vedi le opzioni di rendiPBR in pbr_shader.js), es. { scala: 0.5 }.
// Il meteo si aggiunge dopo come sempre: aggiungiMeteo(materiale, ambiente, {...}).
// In qualita' Bassa (livello 0) le ricette non fanno nulla: resta il materiale semplice.

import * as THREE from "three";
import { rendiPBR } from "./pbr_shader.js";

// fisico = valori del materiale; mappe = ricetta. "oggetto" segue l'oggetto (anche InstancedMesh: ogni copia ha lo stesso
// disegno); "pareti" e' fissa nel mondo (cose ferme e grandi: le copie vicine risultano diverse).
export const PRONTI = {
  // natura
  corteccia: { fisico: { roughness: 0.94, metalness: 0 }, mappe: { strato: "corteccia", proiezione: "pareti", scala: 0.6, colore: 0.9, normale: 1.1, macchie: 0.3, ao: 0.8, distanza: 45 } },
  cortecciaPino: { fisico: { roughness: 0.92, metalness: 0 }, mappe: { strato: "cortecciaPino", proiezione: "pareti", scala: 0.6, colore: 0.9, normale: 1.1, macchie: 0.25, ao: 0.8, distanza: 45 } },
  fogliame: { fisico: { roughness: 0.8, metalness: 0 }, mappe: { strato: "fogliame", proiezione: "pareti", colore: 0.85, normale: 0.9, macchie: 0.3, ao: 0.9, distanza: 130 } },
  terriccio: { fisico: { roughness: 0.97, metalness: 0 }, mappe: { strato: "terra", colore: 0.9, macchie: 0.25, ao: 0.8, distanza: 50 } },
  prato: { fisico: { roughness: 0.9, metalness: 0 }, mappe: { strato: "erba", colore: 0.9, normale: 0.6, macchie: 0.35, ao: 0.8, distanza: 70 } },
  ghiaia: { fisico: { roughness: 0.92, metalness: 0 }, mappe: { strato: "ghiaia", colore: 0.9, macchie: 0.25, ao: 0.8 } },
  pietrisco: { fisico: { roughness: 0.92, metalness: 0 }, mappe: { strato: "pietrisco", colore: 0.9, normale: 1.1, macchie: 0.25, ao: 0.8 } },
  muroDiSasso: { fisico: { roughness: 0.9, metalness: 0 }, mappe: { strato: "sasso", proiezione: "pareti", colore: 0.95, normale: 1.1, macchie: 0.3, colature: 0.4, ao: 0.7, distanza: 80 } },
  roccia: { fisico: { roughness: 0.88, metalness: 0 }, mappe: { strato: "roccia", proiezione: "pareti", scala: 0.6, colore: 0.9, macchie: 0.3, ao: 0.8, distanza: 120 } },
  // costruzioni
  pietra: { fisico: { roughness: 0.85, metalness: 0 }, mappe: { strato: "granito", proiezione: "pareti", colore: 0.8, normale: 1.1, macchie: 0.25, colature: 0.35, ao: 0.3 } },
  cemento: { fisico: { roughness: 0.9, metalness: 0 }, mappe: { strato: "cemento", proiezione: "pareti", colore: 0.9, normale: 1.2, macchie: 0.3, colature: 0.5 } },
  intonaco: { fisico: { roughness: 0.92, metalness: 0 }, mappe: { strato: "intonaco", proiezione: "pareti", colore: 0.7, normale: 1.1, macchie: 0.24, colature: 0.35, distanza: 60 } },
  asfalto: { fisico: { roughness: 0.93, metalness: 0 }, mappe: { strato: "asfalto", usurato: "asfaltoRovinato", sogliaUsura: 0.67, colore: 0.75, normale: 1.1, macchie: 0.3, ao: 0.5 } },
  // legno: le tavole vanno in verticale (v = alto); per le assi orizzontali usare UV proprie o "legnoMobile"
  legno: { fisico: { roughness: 0.8, metalness: 0 }, mappe: { strato: "legno", proiezione: "pareti", colore: 0.85, macchie: 0.2, ao: 0.6, distanza: 45 } },
  legnoMobile: { fisico: { roughness: 0.62, metalness: 0 }, mappe: { strato: "legno", proiezione: "oggetto", scala: 0.45, colore: 0.6, normale: 0.8, macchie: 0.08, ao: 0.5, distanza: 25 } },
  // metalli e vernici
  metalloVerniciato: { fisico: { roughness: 0.48, metalness: 0 }, mappe: { strato: "metallo", proiezione: "oggetto", scala: 0.6, colore: 0.6, macchie: 0.08, ao: 0.2, distanza: 28 } },
  acciaio: { fisico: { roughness: 0.42, metalness: 0.85 }, mappe: { strato: "metallo", proiezione: "oggetto", scala: 0.6, colore: 0.55, macchie: 0.12, ao: 0.2, distanza: 32 } },
  zincato: { fisico: { roughness: 0.5, metalness: 0.7 }, mappe: { strato: "metallo", proiezione: "pareti", colore: 0.5, macchie: 0.2, colature: 0.2, ao: 0.2, distanza: 40 } },
  ghisa: { fisico: { roughness: 0.66, metalness: 0.55 }, mappe: { strato: "granito", proiezione: "oggetto", scala: 0.4, colore: 0.35, normale: 1.2, macchie: 0.12, ao: 0.4, distanza: 25 } },
  carrozzeria: { fisico: { roughness: 0.28, metalness: 0.2 }, mappe: { strato: "metallo", proiezione: "oggetto", scala: 0.8, colore: 0, normale: 0.35, ruvido: 0.3, macchie: 0.05, ao: 0, distanza: 20 } },
  // il resto
  plastica: { fisico: { roughness: 0.55, metalness: 0 }, mappe: { strato: "intonaco", proiezione: "oggetto", scala: 0.14, colore: 0.12, normale: 0.4, ruvido: 0.6, macchie: 0.04, ao: 0.2, distanza: 14 } },
  gomma: { fisico: { roughness: 0.88, metalness: 0 }, mappe: { strato: "asfalto", proiezione: "oggetto", scala: 0.15, colore: 0.35, normale: 0.6, ruvido: 0.6, macchie: 0.1, ao: 0.3, distanza: 14 } },
  tessuto: { fisico: { roughness: 0.75, metalness: 0 }, mappe: { strato: "intonaco", proiezione: "oggetto", scala: 0.1, colore: 0.25, normale: 0.6, ruvido: 0.6, macchie: 0.08, ao: 0.3, distanza: 12 } },
  // cartelli e insegne: pellicola rifrangente, pulita: solo lucidita' irregolare e un velo di sporco
  cartello: { fisico: { roughness: 0.42, metalness: 0 }, mappe: { strato: "metallo", proiezione: "oggetto", scala: 1, colore: 0.12, normale: 0.35, ruvido: 0.6, macchie: 0.08, ao: 0, distanza: 25 } },
  vetro: { fisico: { roughness: 0.08, metalness: 0.15 }, mappe: { strato: null, proiezione: "pareti", ruvido: 0.35, macchie: 0.06 } },
  // vernice stradale consumata (strisce, frecce): meglio aggiungiDettaglio(m, { nome: "righe" }) di superfici.js
  verniceStrada: { fisico: { roughness: 0.65, metalness: 0 }, mappe: { strato: "asfalto", colore: 0.22, normale: 0.55, ruvido: 0.5, macchie: 0.14, ao: 0.3 } }
};

export function vestiPBR(materiale, nome, correzioni) {
  const r = PRONTI[nome];
  if (!r) throw new Error("PBR: materiale sconosciuto " + nome);
  const c = Object.assign({}, correzioni);
  if (c.base) Object.assign(materiale, r.fisico);
  delete c.base;
  return rendiPBR(materiale, Object.assign({}, r.mappe, c));
}

export function creaMaterialePBR(nome, parametri, correzioni) {
  const r = PRONTI[nome];
  if (!r) throw new Error("PBR: materiale sconosciuto " + nome);
  return vestiPBR(new THREE.MeshStandardMaterial(Object.assign({}, r.fisico, parametri)), nome, correzioni);
}
