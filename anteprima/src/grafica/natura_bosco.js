// NATURA - aggancio dei boschi: quali specie, campi di istanze con quattro livelli, alberi lontani.
// Proprietario: subagent 8 (geometria della natura). Lo usa alberi.js, che continua a decidere DOVE sta ogni albero.
//
// alberi.js divide gli alberi in 12 liste (bosco/citta' x lat1, lat2, lat3, conifera...). Qui ogni albero di quelle liste diventa
// una specie vera secondo quota e un numero ricavato dalla sua tinta: nessun numero casuale in piu', nessun albero spostato.

import * as THREE from "three";
import { creaCampo, vista } from "./istanze_campo.js";
import { formaNatura, conOmbra, formaOmbra, dimenticaScheletri, SPECIE_NATURA } from "./natura_forme.js";
import { materialeNatura, ombraNatura } from "./natura_materiale.js";
import { cartelloni } from "./natura_impostor.js";
import { assicuraNatura } from "./natura_texture.js";

// Il codice (posto nell'elenco) viaggia nel blu della tinta: blu + 2 x codice. I cespugli per ultimi (lontano non si disegnano)
export const CODICI = ["castagno", "castagno2", "faggio", "betulla", "tiglio", "platano", "abete", "larice", "cipresso", "palma", "nocciolo", "alloro"];
const C = Object.fromEntries(CODICI.map(function (n, i) { return [n, i]; }));
export const E_CESPUGLIO = CODICI.map(function (n) { return SPECIE_NATURA[n].fusti > 0; });
export const E_LATIFOGLIA = CODICI.map(function (n) { return SPECIE_NATURA[n].tipo === "chioma"; });
export const E_URBANO = CODICI.map(function (n) { return n === "tiglio" || n === "platano" || n === "cipresso" || n === "palma"; });

// liste nell'ordine di alberi.js: b.lat1 b.lat2 b.lat3 b.conifera b.cespuglio c.lat1 c.lat2 c.lat3 c.conifera c.cipresso c.palma c.cespuglio;
// ogni albero e' [x, y, z, scala, giro, tinta]. Ritorna 12 liste nell'ordine di CODICI.
export function smista(liste) {
  const nuove = CODICI.map(function () { return []; });
  liste.forEach(function (lista, k) {
    for (const a of lista) {
      const y = a[1], h = (a[5] * 311.7) % 1;
      let s;
      if (k === 0) s = y > 700 ? (h < 0.72 ? C.faggio : C.betulla) : (h < 0.4 ? C.betulla : (h < 0.72 ? C.faggio : C.castagno));
      else if (k === 1) s = y > 850 ? (h < 0.8 ? C.faggio : C.castagno2) : C.castagno2;       // il castagno domina fino a 850 m, poi il faggio
      else if (k === 2) s = y > 850 ? (h < 0.7 ? C.faggio : C.betulla) : (h < 0.8 ? C.castagno : C.faggio);
      else if (k === 3) s = h < (y > 1450 ? 0.5 : 0.14) ? C.larice : C.abete;
      else if (k === 4) s = C.nocciolo;
      else if (k === 5) s = C.tiglio;
      else if (k === 6) s = C.platano;
      else if (k === 7) s = h < 0.7 ? C.tiglio : C.betulla;
      else if (k === 8) s = C.abete;
      else if (k === 9) s = C.cipresso;
      else if (k === 10) s = C.palma;
      else s = h < 0.65 ? C.alloro : C.nocciolo;
      nuove[s].push(a);
    }
  });
  return nuove;
}

// --- Ombre leggere ---------------------------------------------------------------------------------------------------
// Attorno alla telecamera un campo tiene anche gli alberi fuori dall'inquadratura, perche' la loro ombra puo' entrarci. Qui dopo ogni
// scelta le istanze si mettono in ordine: prima quelle inquadrate, poi quelle che servono solo per l'ombra. La vista ne
// disegna solo la prima parte; il passaggio delle ombre le disegna tutte, con la forma leggera in coda alla geometria.
const OMBRA_MAX = 70;            // metri: oltre, un albero fuori dall'inquadratura non puo' fare ombra nel quadro (area delle ombre: 55 m)
const RAGGIO = 10, MARGINE = 6, GIRO = 0.147;      // come in istanze_campo.js: passo e giro prima della prossima scelta

function scambia(v, passo, i, j) {
  for (let k = 0; k < passo; k++) { const t = v[i * passo + k]; v[i * passo + k] = v[j * passo + k]; v[j * passo + k] = t; }
}
// Gli alberi inquadrati si disegnano dal piu' vicino: quelli dietro si scartano con la profondita' senza calcolarne la luce
let copiaM = new Float32Array(16 * 512), copiaC = new Float32Array(3 * 512);
function davantiPrima(mesh) {
  const n = mesh.count;
  if (n < 2) return;
  const m = mesh.instanceMatrix.array, c = mesh.instanceColor.array, ordine = [];
  if (copiaC.length < n * 3) { copiaM = new Float32Array(n * 24); copiaC = new Float32Array(Math.ceil(n * 4.5)); }
  for (let i = 0; i < n; i++) ordine.push([(m[i * 16 + 12] - vista.x) ** 2 + (m[i * 16 + 14] - vista.z) ** 2, i]);
  ordine.sort(function (a, b) { return a[0] - b[0]; });
  copiaM.set(m.subarray(0, n * 16)); copiaC.set(c.subarray(0, n * 3));
  for (let k = 0; k < n; k++) {
    const i = ordine[k][1];
    for (let q = 0; q < 16; q++) m[k * 16 + q] = copiaM[i * 16 + q];
    c[k * 3] = copiaC[i * 3]; c[k * 3 + 1] = copiaC[i * 3 + 1]; c[k * 3 + 2] = copiaC[i * 3 + 2];
  }
}
export function ombreLeggere(campo) {
  const scegli = campo.seleziona;
  const vedi = function (m, i) {
    const x = m[i * 16 + 12], y = m[i * 16 + 13] + 4, z = m[i * 16 + 14], r = RAGGIO + MARGINE + Math.hypot(x - vista.x, z - vista.z) * GIRO;
    for (const p of vista.piani) if (p.normal.x * x + p.normal.y * y + p.normal.z * z + p.constant < -r) return false;
    return true;
  };
  campo.seleziona = function () {
    scegli();
    for (const l of campo.livelli) {
      const mesh = l.mesh, n = mesh.count;
      mesh.userData.tutte = mesh.userData.viste = n;
      if (!l.ombra || n === 0) continue;
      const m = mesh.instanceMatrix.array, c = mesh.instanceColor.array;
      let a = 0, fine = n;
      for (let i = 0; i < fine;) {          // [0, a) inquadrate, [a, i) solo ombra, [fine, n) da buttare
        if (vedi(m, i)) { if (i !== a) { scambia(m, 16, i, a); scambia(c, 3, i, a); } a++; i++; }
        else if (Math.hypot(m[i * 16 + 12] - vista.x, m[i * 16 + 14] - vista.z) > OMBRA_MAX) { fine--; scambia(m, 16, i, fine); scambia(c, 3, i, fine); }
        else i++;
      }
      mesh.userData.viste = a;
      mesh.userData.tutte = fine;
      mesh.count = a;
    }
    for (const l of campo.livelli) davantiPrima(l.mesh);
  };
  for (const l of campo.livelli) {
    l.mesh.onBeforeShadow = function (_d, o, _c, _s, g) { o.count = o.userData.tutte || 0; if (g.userData.ombra) g.setDrawRange(g.userData.ombra[0], g.userData.ombra[1]); };
    l.mesh.onAfterShadow = function (_d, o, _c, _s, g) { o.count = o.userData.viste || 0; if (g.userData.vista) g.setDrawRange(g.userData.vista[0], g.userData.vista[1]); };
  }
  return campo;
}

// vesti(m) aggiunge il meteo (lo sa fare alberi.js); ritorna un campo per specie, nell'ordine di CODICI
export function campiAlberi(scena, tempo, vesti) {
  assicuraNatura();
  // un materiale per livello (stesso programma, distanze diverse): tre per gli alberi, due per i cespugli
  const mat = [0, 1, 2, 3, 4].map(function () { return vesti(materialeNatura(tempo)); }), ombre = [];
  return CODICI.map(function (nome, k) {
    const basso = E_CESPUGLIO[k], m0 = basso ? 3 : 0, ricco = formaNatura(nome, "ricco"), vicino = formaNatura(nome, "vicino"), medio = formaNatura(nome, "medio");
    const forme = basso ? [conOmbra(ricco, medio), vicino] : [conOmbra(ricco, medio), conOmbra(vicino, formaOmbra(nome)), medio];
    const campo = ombreLeggere(creaCampo({
      nome: "alberi-" + nome, genitore: scena, ricevi: false, scalaDistanza: false,
      livelli: forme.map(function (f, i) { return { forma: f, materiale: mat[m0 + i], da: i * 100, a: i * 100 + 100, ombra: i < forme.length - 1 }; })
    }));
    campo.livelli.forEach(function (l, i) {
      if (i === forme.length - 1) return;
      l.mesh.receiveShadow = true;                                           // da vicino la chioma si fa ombra da sola
      l.mesh.customDepthMaterial = ombre[m0 + i] || (ombre[m0 + i] = ombraNatura(tempo, l.uLod));
    });
    return campo;
  });
}

// Alberi lontani: "materiale" gia' vestito (meteo). Ritorna uLod
export function alberiLontani(materiale) {
  const u = cartelloni(materiale, CODICI.map(function (n, k) { return E_CESPUGLIO[k] ? "castagno" : n; }));
  dimenticaScheletri();
  return u;
}

// p = parametri.alberi (tabella PRESET di istanze.js)
export function distanzeAlberi(campi, p) {
  campi.forEach(function (c, k) {
    if (E_CESPUGLIO[k]) c.distanze([[0, p.vicino * 0.55], [p.vicino * 0.55, p.cespugli]]);
    else c.distanze([[0, p.ricco], [p.ricco, p.vicino], [p.vicino, p.medio]]);
    if (!E_URBANO[k]) for (const l of c.livelli.slice(0, -1)) l.ombra = l.mesh.castShadow = p.ombreBosco;
    c.sporco = true;
  });
}
