// BARRIERE: guardrail a doppia onda, pali a C, terminali, elementi New Jersey, ringhiere. Sono campi di istanze che da vicino vestono i
// nastri semplici di strade.js e locarno_disegno.js (che restano dove sono: lontano, e in Bassa ovunque, si vedono solo quelli).
// Proprietario: subagent 9. Vedi docs/grafica/edifici.md

import { creaCampo } from "./istanze_campo.js";
import { creaMaterialePBR } from "./pbr_libreria.js";
import { registraRicco } from "./arredo_lod.js";
import * as A from "./arredo_forme.js";

const zinco = function () { return creaMaterialePBR("zincato", { vertexColors: true }); };
const ferro = function () { return creaMaterialePBR("zincato", { vertexColors: true, roughness: 0.5, metalness: 0.4 }); };
const TIPI = {
  nastro: [function () { return A.guardrailRicco(false); }, zinco, 2.2],
  nastroDoppio: [function () { return A.guardrailRicco(true); }, zinco, 2.2],
  paloC: [A.paloGuardrail, zinco, 1.6],
  terminale: [A.terminaleGuardrail, zinco, 2],
  jersey: [A.jerseyRicca, function () { return creaMaterialePBR("cemento", { vertexColors: true }); }, 2.2],
  ringhieraPonte: [function () { return A.ringhieraRicca(1.1, 2, 0x4b5157, false); }, ferro, 1.3],
  ringhieraLago: [function () { return A.ringhieraRicca(1.0, 2, 0x4a4f52, true); }, ferro, 1.5]
};
const campi = {};

function campo(scena, tipo) {
  if (!campi[tipo]) {
    const [forma, materiale, fattore] = TIPI[tipo];
    campi[tipo] = registraRicco(creaCampo({ nome: "barriera " + tipo, genitore: scena, posti: 32, livelli: [{ forma: forma(), materiale: materiale(), a: -1000 }] }), 0, fattore);
  }
  return campi[tipo];
}

// Una raccolta di moduli per un pezzo di strada
export function nuoveBarriere() { return {}; }
function lista(b, tipo) { return b[tipo] || (b[tipo] = []); }

// Modulo teso tra due punti; (nx, nz) = da che parte guarda il davanti (z della forma); alto = scala verticale
export function tendi(b, tipo, ax, ay, az, bx, by, bz, nx, nz, alto) {
  let X = bx - ax, Y = by - ay, Z = bz - az;
  if (nz * X - nx * Z < 0) { X = -X; Y = -Y; Z = -Z; }      // terna destrorsa
  lista(b, tipo).push(X, Y, Z, 0, 0, alto || 1, 0, 0, nx, 0, nz, 0, (ax + bx) / 2, (ay + by) / 2, (az + bz) / 2, 1);
}
// Oggetto in piedi che guarda verso (nx, nz); specchio = -1 rovescia la forma lungo x
export function pianta(b, tipo, x, y, z, nx, nz) { lista(b, tipo).push(nz, 0, -nx, 0, 0, 1, 0, 0, nx, 0, nz, 0, x, y, z, 1); }

// Tratto di guardrail lungo i punti "fila" [{x, y, z}]; (lato) la strada sta dalla parte di (-fuori)
export function vestiGuardrail(b, fila, fuori) {
  let resto = 0;
  for (let i = 0; i + 1 < fila.length; i++) {
    const p = fila[i], q = fila[i + 1], l = Math.hypot(q.x - p.x, q.z - p.z);
    if (l < 0.05) continue;
    const ux = (q.x - p.x) / l, uz = (q.z - p.z) / l, s = (-uz * fuori[i][0] + ux * fuori[i][1]) > 0 ? -1 : 1, nx = -uz * s, nz = ux * s;
    tendi(b, "nastro", p.x, p.y, p.z, q.x, q.y, q.z, nx, nz);
    let d = resto;
    for (; d < l; d += 4) { const t = d / l; pianta(b, "paloC", p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t, p.z + (q.z - p.z) * t, nx, nz); }
    resto = d - l;
    if (i === 0) capo(b, p, -ux, -uz, nx, nz);
    if (i === fila.length - 2) capo(b, q, ux, uz, nx, nz);
  }
}
function capo(b, p, ux, uz, nx, nz) {      // x della forma = verso fuori dal capo (la forma e' a due facce: va bene anche specchiata)
  lista(b, "terminale").push(ux, 0, uz, 0, 0, 1, 0, 0, nx, 0, nz, 0, p.x, p.y, p.z, 1);
}

export function mettiBarriere(scena, chiave, b) {
  for (const tipo in b) {
    const mat = new Float32Array(b[tipo]), n = mat.length / 16;
    // blocchi: moduli di fila, spezzati ogni 60 m
    const blocchi = [];
    let da = 0;
    for (let i = 1; i <= n; i++) {
      if (i < n && Math.hypot(mat[i * 16 + 12] - mat[da * 16 + 12], mat[i * 16 + 14] - mat[da * 16 + 14]) < 60) continue;
      blocchi.push({ inizio: da, quanti: i - da }); da = i;
    }
    campo(scena, tipo).aggiungi(chiave, mat, null, blocchi, 10);
  }
}
export function togliBarriere(chiave) { for (const t in campi) campi[t].togli(chiave); }
// I campi si creano al caricamento, non durante la guida (i programmi si compilano tutti insieme)
export function preparaBarriere(scena, tipi) { for (const t of tipi) campo(scena, t); }
