// RILIEVO DEGLI EDIFICI: geometria vera sulle case vicine (davanzali, cornici, persiane, balconi, gronde, pluviali, comignoli,
// abbaini, porte, tende), in istanze. Proprietario: subagent 9. Vedi docs/grafica/edifici.md
//
//  - Le case vicine si "rigiocano" con lo stesso seme: edifici.js chiama il disegnatore di edifici_facciate.js invece di fare triangoli.
//    Non si salva niente per le case lontane, e il rilievo combacia sempre con la facciata dipinta.
//  - Un campo di istanze per tipo di pezzo (grafica/istanze_campo.js): una chiamata per forma, con dissolvenza in distanza.
//  - Oltre le distanze qui sotto resta la facciata dipinta di sempre. In Bassa non si costruisce niente.
//  - E' solo disegno: urti, quote e ricerca della strada non lo conoscono.

import * as THREE from "three";
import { creaCampo } from "./istanze_campo.js";
import { creaMaterialePBR } from "./pbr_libreria.js";
import { concatena, livelloPBR } from "./pbr_shader.js";
import { effettoAttivo, livello } from "./effetti.js";
import { aggiungiMeteo } from "../meteo_shader.js";
import { ringhiereVere } from "../facciate.js";
import * as F from "./edifici_forme.js";
import { creaDisegnatore, quotaX, quotaY } from "./edifici_facciate.js";

// Metri dalla telecamera. ombra = fin dove davanzali, solette e cornicioni fanno
// ombra; ricco = persiane a stecche; ringhiere = quelle a bacchette; vicino = cornici, stipiti, travetti; medio = davanzali,
// marcapiani, persiane semplici, gronde; costruisci = case preparate (deve superare "medio"); ms = lavoro per fotogramma
export const PRESET = {
  bassa: null,
  media: { ombra: 30, ricco: 20, ringhiere: 30, vicino: 42, medio: 105, costruisci: 150, ms: 1 },
  alta: { ombra: 36, ricco: 30, ringhiere: 48, vicino: 65, medio: 150, costruisci: 208, ms: 1.2 },
  ultra: { ombra: 65, ricco: 60, ringhiere: 90, vicino: 130, medio: 300, costruisci: 370, ms: 1.6 }
};

const CELLA = 60;                 // metri
const ULTIMO = 125;               // i parapetti lontani finiscono dove finivano i dettagli dei pezzi da 250 m (mezzo pezzo oltre il raggio)

export function creaRilievo(scena, ambiente, edifici, rigioca, suolo) {
  const r = { attivo: false, preset: null, celle: new Map(), campi: {}, daFare: [], x: 1e9, z: 1e9, fatte: 0, ms: 0 };

  // --- Materiali: ogni campo ha il suo (la distanza di dissolvenza sta nel materiale) ---
  const intonaco = function () { return creaMaterialePBR("intonaco", { vertexColors: true, roughness: 0.9 }); };
  const legno = function () { return creaMaterialePBR("legno", { vertexColors: true, roughness: 0.62 }, { colore: 0.35, normale: 0.7 }); };
  const ferro = function () { return creaMaterialePBR("zincato", { vertexColors: true, roughness: 0.5, metalness: 0.35 }); };
  const veste = function (m, neve) { return aggiungiMeteo(m, ambiente, { neve: neve, bagnato: 0.7 }); };
  const telo = concatena(creaMaterialePBR("tessuto", { vertexColors: true, roughness: 0.85 }, { proiezione: "pareti" }), function () { return "|telo"; }, function (shader) {
    // righe chiare larghe 22 cm lungo la tenda (la lunghezza vera sta nella matrice dell'istanza)
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying float vTelo;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\n#ifdef USE_INSTANCING\n vTelo = position.x * length(instanceMatrix[0].xyz);\n#else\n vTelo = position.x;\n#endif");
    shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying float vTelo;")
      .replace("#include <color_fragment>", `#include <color_fragment>
        {
          float t = abs(fract(vTelo / 0.44) - 0.5) * 2.0, w = fwidth(vTelo) / 0.22 + 0.001;
          float luce = max(vColor.r, max(vColor.g, vColor.b)) * 1.55;
          diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.86, 0.83, 0.75) * luce, smoothstep(0.5 - w, 0.5 + w, t));
        }`);
  });

  // nome: [ombra, livelli (forma, materiale)]
  const px = function (x) { return quotaX(x) * 3; }, py = function (y) { return quotaY(y) * 3; };
  const TIPI = {
    vicini: [false, [[F.formaBlocco(), veste(intonaco(), 0.5)]]],
    // l'ombra solo da vicino: chi fa ombra si disegna due volte e anche alle spalle della telecamera
    medi: [true, [[F.formaBlocco(), veste(intonaco(), 0.8)], [F.formaBloccoLontano(), veste(intonaco(), 0.8), false]]],
    persiane: [false, [[F.formaPersiana(12), veste(legno(), 0)], [F.formaPersianaSemplice(), veste(legno(), 0)]]],
    archi: [false, [[F.formaArco(px, py), veste(intonaco(), 0)]]],
    porte: [false, [[F.formaPorta(), veste(legno(), 0)]]],
    ringhiere: [false, [[F.formaRinghiera(9), veste(ferro(), 0)]]],
    parapetti: [false, [[F.formaScatola(), veste(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.75, metalness: 0.15 }), 0.85)]]],
    tubi: [false, [[F.formaCilindro(8), veste(ferro(), 0)]]],
    gronde: [false, [[F.formaGronda(), veste(ferro(), 0)]]],
    comignoli: [false, [[F.formaComignolo(), veste(intonaco(), 1)]]],
    abbaini: [false, [[F.formaAbbaino(), veste(intonaco(), 0)]]],
    tettucci: [false, [[F.formaTettoAbbaino(), veste(intonaco(), 1)]]],
    tende: [false, [[F.formaTenda(), veste(telo, 0.8)]]],
    fiori: [false, [[F.formaFiori(), veste(creaMaterialePBR("fogliame", { vertexColors: true, side: THREE.DoubleSide }, { colore: 0.3 }), 0)]]]
  };
  // "ordine": il rilievo si disegna PRIMA delle facciate. Cosi' i punti di muro che copre non si calcolano due volte (lo shader delle
  // facciate e' il piu' caro): in Piazza Grande vale quasi tutto il costo del rilievo
  const NOMI = Object.keys(TIPI);
  for (const nome of NOMI) {
    const [ombra, livelli] = TIPI[nome];
    r.campi[nome] = creaCampo({
      nome: "rilievo " + nome, genitore: scena, ombra: ombra, scalaDistanza: false, posti: 64,
      livelli: livelli.map(function (l) { return { forma: l[0], materiale: l[1], a: -1000, ordine: nome === "parapetti" ? 0 : -1, ombra: l[2] === undefined ? ombra : l[2] }; })
    });
  }

  // --- Raccolta: matrici e tinte di una cella, divise per campo e per blocco (una casa, o un muro lungo) ---
  let liste = {};
  const raccolta = {
    metti: function (campo, x, y, z, a, b, c, d, e, f, g, h, i, col) {
      const l = liste[campo] || (liste[campo] = { mat: [], col: [], blocchi: [], da: 0 });
      l.mat.push(a, b, c, 0, d, e, f, 0, g, h, i, 0, x, y, z, 1);
      l.col.push(col.r, col.g, col.b);
    },
    apri: function () {},
    taglia: function () { raccolta.chiudi(); },
    chiudi: function () {
      for (const k in liste) {
        const l = liste[k], n = l.col.length / 3;
        if (n > l.da) { l.blocchi.push({ inizio: l.da, quanti: n - l.da }); l.da = n; }
      }
    }
  };

  // Un altro edificio copre il punto? Ritorna la quota della sua cima (-Infinity = libero)
  const coperto = function (x, z, casa) {
    const vicini = edifici.griglia.get(Math.floor(x / 40) + "," + Math.floor(z / 40));
    let cima = -Infinity;
    if (vicini) for (const i of vicini) {
      const e = edifici.lista[i];
      if (i === casa || e.invisibile || e.h <= cima) continue;
      const p = e.p;
      let dentro = false;
      for (let a = 0, n = p.length / 2, b = n - 1; a < n; b = a++) {
        const xi = p[a * 2], zi = p[a * 2 + 1], xj = p[b * 2], zj = p[b * 2 + 1];
        if ((zi > z) !== (zj > z) && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) dentro = !dentro;
      }
      if (dentro) cima = e.h;
    }
    return cima;
  };
  const disegnatore = creaDisegnatore(raccolta, { suolo: suolo, coperto: coperto });

  // --- Celle da 60 m con le loro case ---
  for (let i = 0; i < edifici.lista.length; i++) {
    const e = edifici.lista[i];
    if (e.p.length < 6 || e.invisibile) continue;
    const k = Math.floor(e.cx / CELLA) + "," + Math.floor(e.cz / CELLA);
    let c = r.celle.get(k);
    if (!c) { c = { chiave: k, case: [], x: (Math.floor(e.cx / CELLA) + 0.5) * CELLA, z: (Math.floor(e.cz / CELLA) + 0.5) * CELLA, raggio: 0, pronta: false, prossima: 0, liste: null, d: 0 }; r.celle.set(k, c); }
    c.case.push(i);
    for (let q = 0; q < e.p.length; q += 2) c.raggio = Math.max(c.raggio, Math.hypot(e.p[q] - c.x, e.p[q + 1] - c.z));
  }

  function togli(c) {
    if (c.pronta) for (const nome of NOMI) if (nome !== "parapetti") r.campi[nome].togli(c.chiave);
    if (c.pronta) r.fatte--;
    c.pronta = false; c.prossima = 0; c.liste = null;
  }

  // Costruisce una cella fino alla scadenza; true = finita
  function costruisci(c, scadenza) {
    if (!c.liste) c.liste = {};
    liste = c.liste;
    while (c.prossima < c.case.length) {
      const i = c.case[c.prossima++];
      disegnatore.inizia(i, edifici.lista[i]);
      rigioca(i, disegnatore);
      disegnatore.finisci();
      if (c.prossima < c.case.length && performance.now() > scadenza) return false;
    }
    for (const nome in liste) {
      const l = liste[nome];
      if (l.col.length) r.campi[nome].aggiungi(c.chiave, new Float32Array(l.mat), new Float32Array(l.col), l.blocchi, RAGGI[nome] || 1.5);
    }
    c.liste = null; c.pronta = true; r.fatte++;
    return true;
  }
  const RAGGI = { medi: 8, vicini: 4, gronde: 8, tubi: 6, tende: 3 };

  // Chiamata da impostaEdifici dopo grafica.imposta. raggioDettagli = metri dei dettagli delle case (impostazioni.js)
  r.imposta = function (chiave, raggioDettagli) {
    const p = livelloPBR.valore > 0 && effettoAttivo("rilievo") ? livello({ bassa: { spento: true }, media: PRESET.media, alta: PRESET.alta, ultra: PRESET.ultra }, chiave) : { spento: true };
    r.attivo = !p.spento;
    r.preset = r.attivo ? p : null;
    const fino = raggioDettagli + ULTIMO, NO = [[0, -1000]];
    for (const nome of NOMI) if (nome !== "parapetti" && !r.attivo) r.campi[nome].distanze(TIPI[nome][1].length > 1 ? [[0, -1000], [0, -1000]] : NO);
    ringhiereVere.value = r.attivo ? p.ringhiere : 0;      // le bacchette dipinte si spengono dove ci sono quelle vere
    r.campi.parapetti.distanze([[r.attivo ? p.ringhiere : 0, fino]]);
    if (!r.attivo) { for (const c of r.celle.values()) togli(c); r.daFare = []; return; }
    r.campi.vicini.distanze([[0, p.vicino]]);
    r.campi.medi.distanze([[0, p.ombra], [p.ombra, p.medio]]);
    r.campi.persiane.distanze([[0, p.ricco], [p.ricco, p.medio * 0.95]]);
    r.campi.archi.distanze([[0, p.vicino * 0.85]]);
    r.campi.porte.distanze([[0, p.medio * 0.7]]);
    r.campi.ringhiere.distanze([[0, p.ringhiere]]);
    r.campi.tubi.distanze([[0, p.medio * 0.6]]);
    r.campi.gronde.distanze([[0, p.medio * 0.75]]);
    r.campi.comignoli.distanze([[0, p.medio]]);
    r.campi.abbaini.distanze([[0, p.medio * 1.05]]);
    r.campi.tettucci.distanze([[0, p.medio * 1.05]]);
    r.campi.tende.distanze([[0, p.medio * 0.8]]);
    r.campi.fiori.distanze([[0, p.vicino]]);
    r.x = 1e9;                     // si rifa' l'elenco delle celle
  };

  // Ogni fotogramma: case nuove davanti, via quelle lontane. millisecondi = quanto si puo' lavorare
  r.aggiorna = function (x, z, millisecondi) {
    if (!r.attivo) return 0;
    if (Math.hypot(x - r.x, z - r.z) > 12) {
      r.x = x; r.z = z;
      r.daFare = [];
      const R = r.preset.costruisci;
      for (const c of r.celle.values()) {
        c.d = Math.hypot(c.x - x, c.z - z) - c.raggio;
        if (c.pronta) { if (c.d > R + 60) togli(c); } else if (c.d < R) r.daFare.push(c); else if (c.liste) togli(c);
      }
      r.daFare.sort(function (a, b) { return b.d - a.d; });      // la piu' vicina in fondo: si prende da li'
    }
    if (r.daFare.length === 0) return 0;
    const t = performance.now(), scadenza = t + millisecondi;
    while (r.daFare.length > 0) {
      if (costruisci(r.daFare[r.daFare.length - 1], scadenza)) r.daFare.pop();
      if (performance.now() > scadenza) break;
    }
    r.ms += performance.now() - t;
    return r.daFare.length;
  };

  // Parapetti dei balconi visti da lontano: li mette edifici.js quando costruisce un pezzo da 500 m (c'erano gia', in tutte le qualita')
  r.parapetti = function (chiave, elenco) {
    if (elenco.length === 0) return;
    // blocchi da 80 m, cosi' quelli lontani o fuori dall'inquadratura non si disegnano
    const mat = [], col = [], blocchi = [], zona = function (v) { return Math.floor(v[0] / 80) + "," + Math.floor(v[2] / 80); };
    const ordinati = elenco.map(function (v) { return [zona(v), v]; }).sort(function (a, b) { return a[0] < b[0] ? -1 : (a[0] > b[0] ? 1 : 0); });
    for (let i = 0, da = 0; i < ordinati.length; i++) if (i + 1 === ordinati.length || ordinati[i + 1][0] !== ordinati[i][0]) { blocchi.push({ inizio: da, quanti: i + 1 - da }); da = i + 1; }
    for (const [, [x, y, z, lx, ly, lz, ang, c]] of ordinati) {
      const C = Math.cos(ang), S = Math.sin(ang);
      mat.push(C * lx, 0, S * lx, 0, 0, ly, 0, 0, -S * lz, 0, C * lz, 0, x, y, z, 1);
      col.push(c.r, c.g, c.b);
    }
    r.campi.parapetti.aggiungi("pezzo " + chiave, new Float32Array(mat), new Float32Array(col), blocchi, 3);
  };
  r.togliParapetti = function (chiave) { r.campi.parapetti.togli("pezzo " + chiave); };
  return r;
}
