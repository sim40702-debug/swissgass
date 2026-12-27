// Alberi: boschi di OpenStreetMap, alberi singoli mappati e VERDE URBANO (viali alberati, giardini, palme sul lungolago).
// I boschi sono enormi: gli alberi si creano SOLO vicino alla moto (celle da 250 m, un po' per fotogramma)
// e si tolgono quando ci si allontana. Da lontano il bosco si vede dal colore del terreno.
//
// Disegno (grafica/istanze_campo.js, istanze_alberi.js), tre livelli di dettaglio che si dissolvono uno nell'altro:
//  - vicino: le forme ricche di questo file, una chiamata per specie, con le ombre;
//  - medio: forme da 40-90 triangoli, una chiamata per specie;
//  - lontano: una sagoma da 25 triangoli, UNA chiamata per cella con tutte le specie insieme.
//
// Specie: latifoglie (3 chiome), abeti/larici, cipressi, palme, cespugli. Ogni albero ha una tinta e
// una grandezza sua, e le chiome ondeggiano al vento (programma della scheda video).
// Nel bosco le forme hanno poche facce; in citta' e per gli alberi singoli sono piu' ricche.
// Il carattere del verde cambia da paese a paese (luoghi.js): ad Ascona e Locarno molte palme,
// a Losone viali di latifoglie, a Ponte Brolla vegetazione di sasso e castagni.

import { alberiConLocarno, inPiazza, pavimentatoLocarno, pesoLocarno } from "./locarno.js";
import * as THREE from "three";
import { quotaTerreno, boscoQui } from "./terreno.js";
import { stradaVicina } from "./strade.js";
import { dentroEdificio, zonaQui, ZONA } from "./edifici.js";
import { profiloQui } from "./luoghi.js";
import { aggiungiMeteo } from "./meteo_shader.js";
import { aggiungiFogliame } from "./superfici.js";
import { usoQui } from "./uso_suolo.js";
import { creaCampo, dissolvi, scriviLod, parametri } from "./grafica/istanze_campo.js";
import { SPECIE, formaLontana, formeMedie, leggiTinta, sagomeLontane } from "./grafica/istanze_alberi.js";
import { vietato } from "./grafica/istanze_zone.js";

const CELLA = 250;            // metri
let RAGGIO = 900;             // fino a che distanza ci sono gli alberi (impostazioni)
let ALBERI_PER_CELLA = 650;   // tentativi per cella (circa 1 albero ogni 100 m2)
const QUOTA_CONIFERE = 1100;  // sopra questa quota: abeti e larici
const BLOCCO = 62.5;          // metri: dentro la cella gli alberi sono in ordine per blocco (culling e livelli)
const DISTANZA_MINIMA = 2.3;  // metri tra due tronchi
const PRONTI = 300;           // metri: dopo uno spostamento improvviso queste celle si fanno subito, le altre a rate

// Un albero = tanti pezzi (tronco, rami, chioma a "nuvole"), uniti in una sola geometria con i colori.
// Ogni faccia della chioma ha una luminosita' leggermente diversa: sembra fogliame e non plastica.
let semeForma = 5;
function rndForma() {
  semeForma = (semeForma * 1664525 + 1013904223) >>> 0;
  return semeForma / 4294967296;
}

function creaForma(parti, centroFoglie) {
  const posizioni = [];
  const coloriVertici = [];
  for (const [geometria, colore, foglie] of parti) {
    const g = geometria.index ? geometria.toNonIndexed() : geometria;
    const pos = g.attributes.position.array;
    const c = new THREE.Color(colore);
    for (let i = 0; i < pos.length; i += 9) {
      const faccia = foglie ? 0.86 + rndForma() * 0.26 : 1;   // luminosita' per faccia
      for (let k = 0; k < 9; k += 3) {
        const y = pos[i + k + 1];
        // piu' scuro in basso e all'interno: sembra ombra tra le foglie
        const luce = (foglie ? 0.78 : 0.85) + Math.min(0.36, y * 0.04);
        posizioni.push(pos[i + k], y, pos[i + k + 2]);
        coloriVertici.push(c.r * luce * faccia, c.g * luce * faccia, c.b * luce * faccia);
      }
    }
  }
  const forma = new THREE.BufferGeometry();
  forma.setAttribute("position", new THREE.Float32BufferAttribute(posizioni, 3));
  forma.setAttribute("color", new THREE.Float32BufferAttribute(coloriVertici, 3));
  forma.computeVertexNormals();
  // foglie: la luce segue il volume della chioma (normale che esce dal suo centro) e solo in parte la faccia:
  // le chiome sembrano piene e morbide, non un poliedro
  if (centroFoglie !== undefined) {
    const n = forma.attributes.normal, p = forma.attributes.position, v = new THREE.Vector3(), r = new THREE.Vector3();
    let k = 0;
    for (const [geometria, , foglie] of parti) {
      const quanti = geometria.index ? geometria.index.count : geometria.attributes.position.count;
      for (let i = k; i < k + quanti; i++) {
        if (!foglie) continue;
        r.set(p.getX(i), (p.getY(i) - centroFoglie) * 1.15, p.getZ(i)).normalize();
        v.fromBufferAttribute(n, i).multiplyScalar(0.6).addScaledVector(r, 0.4).normalize();
        n.setXYZ(i, v.x, v.y, v.z);
      }
      k += quanti;
    }
  }
  return forma;
}

function pezzo(geometria, x, y, z, sx, sy, sz) {
  geometria.scale(sx, sy, sz);
  geometria.translate(x, y, z);
  return geometria;
}

// Sfera irregolare: i vertici sono spostati a caso (chiome meno "palloncino")
function blob(raggio, dettaglio, x, y, z, sx, sy, sz) {
  const g = new THREE.IcosahedronGeometry(raggio, dettaglio);
  const pos = g.attributes.position;
  const spostamenti = new Map();
  for (let i = 0; i < pos.count; i++) {
    const chiave = pos.getX(i).toFixed(3) + "," + pos.getY(i).toFixed(3) + "," + pos.getZ(i).toFixed(3);
    let f = spostamenti.get(chiave);
    if (f === undefined) {
      f = 1 + (rndForma() - 0.5) * (dettaglio > 0 ? 0.42 : 0.2);
      spostamenti.set(chiave, f);
    }
    pos.setXYZ(i, pos.getX(i) * f, pos.getY(i) * f, pos.getZ(i) * f);
  }
  return pezzo(g, x, y, z, sx, sy, sz);
}

const TRONCO = 0x4e3b2a;

// Latifoglia (castagno, faggio, quercia): tronco, rami, chioma fatta di "nuvole" di foglie.
// dettaglio 0 = bosco (poche facce), 1 = citta' e alberi singoli (piu' ricco); variante 1 = chioma larga e bassa
function latifoglia(verde, dettaglio, variante) {
  const tronco = pezzo(new THREE.CylinderGeometry(0.15, 0.3, 3.2, 7), 0, 1.6, 0, 1, 1, 1);
  const ramo1 = new THREE.CylinderGeometry(0.06, 0.12, 1.8, 5);
  ramo1.rotateZ(0.7);
  ramo1.translate(0.5, 3.0, 0);
  const ramo2 = new THREE.CylinderGeometry(0.06, 0.12, 1.6, 5);
  ramo2.rotateX(-0.7);
  ramo2.translate(0, 3.0, 0.45);
  const verdi = [verde, new THREE.Color(verde).offsetHSL(0.02, 0, 0.05).getHex(), new THREE.Color(verde).offsetHSL(-0.02, 0, -0.04).getHex()];
  const d = dettaglio;
  const parti = [[tronco, TRONCO], [ramo1, TRONCO], [ramo2, TRONCO]];
  if (variante === 1) {
    parti.push(
      [blob(2.4, d, 0, 4.2, 0, 1.25, 0.8, 1.25), verdi[0], true],
      [blob(1.8, d, 2.0, 3.7, 0.6, 1, 0.85, 1), verdi[1], true],
      [blob(1.8, d, -1.8, 3.8, -0.8, 1, 0.85, 1), verdi[2], true],
      [blob(1.6, d, 0.3, 3.6, 2.0, 1, 0.85, 1), verdi[1], true],
      [blob(1.5, d, -0.4, 4.1, -2.0, 1, 0.85, 1), verdi[2], true],
      [blob(1.5, d, 0.2, 5.4, 0.2, 1, 0.85, 1), verdi[0], true]
    );
  } else {
    parti.push(
      [blob(2.2, d, 0, 4.7, 0, 1, 0.95, 1), verdi[0], true],
      [blob(1.6, d, 1.4, 4.0, 0.4, 1, 0.85, 1), verdi[1], true],
      [blob(1.5, d, -1.2, 4.1, -0.6, 1, 0.85, 1), verdi[2], true],
      [blob(1.4, d, 0.2, 3.9, 1.4, 1, 0.85, 1), verdi[1], true],
      [blob(1.3, d, 0.3, 6.1, -0.3, 1, 0.9, 1), verdi[2], true],
      [blob(1.1, d, -0.9, 5.6, 0.9, 1, 0.9, 1), verdi[0], true]
    );
  }
  // forme ricche: ciuffi piccoli tutto attorno, la sagoma non e' fatta di palloni lisci
  if (d > 0) {
    const [largo, alto, centro] = variante === 1 ? [2.9, 1.5, 4.2] : [2.1, 2.0, 4.7];
    for (let i = 0; i < 12; i++) {
      const a = i * 2.399963, h = 1 - 1.55 * (i + 0.5) / 12, q = Math.sqrt(1 - h * h);     // punti sparsi in modo uniforme sulla chioma
      const r = 0.62 + rndForma() * 0.45;
      parti.push([blob(r, 0, Math.cos(a) * q * largo, centro + h * alto, Math.sin(a) * q * largo, 1.1, 0.8, 1.1), verdi[i % 3], true]);
    }
  }
  return creaForma(parti, 3.6);
}

// Conifera (abete, larice): tronco e "piani" di rami, piu' stretti salendo
function conifera(verde, dettaglio) {
  const parti = [[pezzo(new THREE.CylinderGeometry(0.12, 0.26, 3, 7), 0, 1.5, 0, 1, 1, 1), 0x4a3524]];
  const piani = [[2.5, 2.4, 2.4], [2.1, 2.2, 3.7], [1.65, 2.0, 5.0], [1.2, 1.9, 6.2], [0.7, 1.7, 7.3]];
  for (let i = 0; i < piani.length; i++) {
    const [raggio, alto, y] = piani[i];
    const cono = new THREE.ConeGeometry(raggio, alto, dettaglio > 0 ? 12 : 8);
    cono.translate(0, y, 0);
    parti.push([cono, new THREE.Color(verde).offsetHSL(0, 0, i * 0.018).getHex(), true]);
  }
  return creaForma(parti);
}

// Cipresso / pioppo cipressino: colonna stretta e alta (tipico dei cimiteri e dei viali ticinesi)
function cipresso(verde) {
  const tronco = pezzo(new THREE.CylinderGeometry(0.1, 0.2, 1.4, 6), 0, 0.7, 0, 1, 1, 1);
  const colonna = pezzo(new THREE.IcosahedronGeometry(1, 1), 0, 4.7, 0, 0.85, 4.0, 0.85);
  const alto = pezzo(new THREE.IcosahedronGeometry(1, 1), 0, 7.0, 0, 0.55, 2.2, 0.55);
  return creaForma([[tronco, TRONCO], [colonna, verde, true], [alto, new THREE.Color(verde).offsetHSL(0, 0, 0.03).getHex(), true]], 4.5);
}

// Palma (Trachycarpus / Phoenix, comuni sul lungolago di Locarno e Ascona): tronco e ciuffo di foglie ad arco
function palma() {
  const parti = [];
  const tronco = new THREE.CylinderGeometry(0.2, 0.3, 5.2, 8);
  tronco.translate(0, 2.6, 0);
  parti.push([tronco, 0x6d5a45]);
  for (let i = 0; i < 11; i++) {
    const ang = (i / 11) * Math.PI * 2;
    const f = new THREE.ConeGeometry(0.26, 3.4, 4);
    f.scale(1, 1, 0.25);                                  // foglia piatta
    f.translate(0, 1.7, 0);                               // la punta lontano dal centro
    f.rotateZ(-(Math.PI / 2 - 0.35 + (i % 2) * 0.35));   // inclinata verso l'esterno e un po' in giu'
    f.rotateY(ang);
    f.translate(0, 5.3, 0);
    parti.push([f, i % 3 === 0 ? 0x4b7a34 : 0x3f6e2c, true]);
  }
  const cuore = new THREE.IcosahedronGeometry(0.5, 0);
  cuore.translate(0, 5.4, 0);
  parti.push([cuore, 0x6a5238]);
  return creaForma(parti);
}

// Cespuglio / siepe (basso)
function cespuglio(verde) {
  return creaForma([
    [blob(0.9, 0, 0, 0.55, 0, 1.2, 0.8, 1.1), verde, true],
    [blob(0.7, 0, 0.8, 0.45, 0.2, 1, 0.8, 1), new THREE.Color(verde).offsetHSL(0.02, 0, 0.04).getHex(), true]
  ], 0.2);
}

const FORME = {
  bosco: {
    lat1: latifoglia(0x3f6b2c, 0, 0),
    lat2: latifoglia(0x557a32, 0, 1),
    lat3: latifoglia(0x486f2a, 0, 0),
    conifera: conifera(0x2c4a2a, 0),
    cespuglio: cespuglio(0x3e6a30)
  },
  citta: {
    lat1: latifoglia(0x4a7a30, 1, 0),
    lat2: latifoglia(0x5d8836, 1, 1),
    lat3: latifoglia(0x3d6a2a, 1, 1),
    conifera: conifera(0x2f5030, 1),
    cipresso: cipresso(0x2d4a2c),
    palma: palma(),
    cespuglio: cespuglio(0x467a34)
  }
};

// Alberi del bosco visti da vicino (lungo la strada): stessi verdi, chiome piu' fitte
const BOSCO_RICCO = { lat1: latifoglia(0x3f6b2c, 1, 0), lat2: latifoglia(0x557a32, 1, 1), lat3: latifoglia(0x486f2a, 1, 0), conifera: conifera(0x2c4a2a, 1) };

// Il materiale delle chiome ondeggia al vento: l'altezza del vertice decide quanto si muove.
// "tempo" e' condiviso con l'ambiente (uniformi.tempo)
// Un materiale per livello di dettaglio (stesso programma, distanze diverse).
function materiale(tempo, ambiente) {
  const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85, metalness: 0 });
  m.onBeforeCompile = function (shader) {
    shader.uniforms.uTempoVento = tempo;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nuniform float uTempoVento;")
      .replace("#include <begin_vertex>", `#include <begin_vertex>
        {
          float alt = max(position.y - 1.8, 0.0);
          #ifdef USE_INSTANCING
            vec2 radice = instanceMatrix[3].xz;
          #else
            vec2 radice = vec2(0.0);
          #endif
          float fase = radice.x * 0.071 + radice.y * 0.053;
          float raffica = sin(uTempoVento * 0.6 + radice.x * 0.01) * 0.5 + 0.5;
          float onda = sin(uTempoVento * 1.7 + fase + position.y * 0.5) * (0.35 + raffica * 0.9);
          transformed.x += onda * alt * 0.022;
          transformed.z += cos(uTempoVento * 1.3 + fase) * (0.3 + raffica * 0.6) * alt * 0.016;
        }`);
  };
  m.customProgramCacheKey = function () { return "alberi-vento"; };
  leggiTinta(m);
  aggiungiFogliame(m);
  aggiungiMeteo(m, ambiente, { neve: 0.55, bagnato: 0.5 });
  dissolvi(m);
  return m;
}

// Alberi lontani: niente vento ne' foglie (non si vedrebbero), ma la neve e il bagnato si'
function materialeLontano(ambiente) {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 });
  aggiungiMeteo(m, ambiente, { neve: 0.55, bagnato: 0.5 });
  return { materiale: m, uLod: sagomeLontane(m) };
}

// Numeri casuali "fissi": la stessa cella ha sempre gli stessi alberi
function casuale(seme) {
  let s = seme >>> 0;
  return function () {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

function postoLibero(mondo, x, z, distanzaStrada) {
  const y = quotaTerreno(mondo.terreno, x, z);
  if (y < mondo.terreno.info.livello_lago + 0.5) return null;   // lago
  // niente alberi sulla strada: almeno 3.5 m dal bordo dell'asfalto
  const strada = stradaVicina(mondo.strade, x, z, 16);
  if (strada !== null && strada.distanza < strada.larghezza / 2 + (distanzaStrada !== undefined ? distanzaStrada : 3.5)) return null;
  if (dentroEdificio(mondo.edifici, x, z, y + 1)) return null;  // edificio
  return y;
}

// Sceglie i posti di una cella. Lavora a passi (ogni "yield" il gioco puo' respirare) e ritorna la lista per specie
function* postiCella(mondo, cx, cz) {
  // posti gia' presi, in una griglia larga quanto la distanza minima
  const presi = new Map();
  const occupato = function (x, z) {
    const ix = Math.floor(x / DISTANZA_MINIMA), iz = Math.floor(z / DISTANZA_MINIMA);
    for (let a = ix - 1; a <= ix + 1; a++) for (let b = iz - 1; b <= iz + 1; b++) {
      const q = presi.get(a * 20011 + b);
      if (q && Math.hypot(q[0] - x, q[1] - z) < DISTANZA_MINIMA) return true;
    }
    return false;
  };
  const prendi = function (x, z) { presi.set(Math.floor(x / DISTANZA_MINIMA) * 20011 + Math.floor(z / DISTANZA_MINIMA), [x, z]); };
  // liste per specie: [x, y, z, scala, giro, tinta]
  const bosco = { lat1: [], lat2: [], lat3: [], conifera: [], cespuglio: [] };
  const scarti = { lat1: [], lat2: [], lat3: [], conifera: [], cipresso: [], palma: [], cespuglio: [] };
  const tutti = { lat1: [], lat2: [], lat3: [], conifera: [], cipresso: [], palma: [], cespuglio: [] };
  const rnd = casuale(cx * 73856093 ^ cz * 19349663);

  // Alberi nel bosco (con un sottobosco di cespugli)
  for (let i = 0; i < ALBERI_PER_CELLA; i++) {
    if (i % 60 === 59) yield;
    const x = (cx + rnd()) * CELLA;
    const z = (cz + rnd()) * CELLA;
    const scala = 0.7 + rnd() * 0.8;
    const giro = rnd() * Math.PI * 2;
    const tinta = rnd();
    if (!boscoQui(mondo.terreno, x, z)) continue;
    const y = postoLibero(mondo, x, z);
    if (y === null) continue;
    // troppo vicino a un altro tronco, sui binari o in acqua: l'albero non si mette, ma i numeri si estraggono lo stesso
    // (cosi' tutti gli altri alberi della cella restano dove sono sempre stati)
    const salta = occupato(x, z) || vietato(x, z, 2.5);
    let dove;
    if (y > QUOTA_CONIFERE) dove = bosco.conifera;
    else if (y > 800 && rnd() < 0.35) dove = bosco.conifera;   // conifere sparse in quota
    else {
      const r = rnd();
      dove = r < 0.34 ? bosco.lat2 : (r < 0.7 ? bosco.lat3 : bosco.lat1);
    }
    if (!salta) {
      prendi(x, z);
      dove.push([x, y, z, scala, giro, tinta]);
    }
    if (rnd() < 0.22) {
      const sx = x + (rnd() - 0.5) * 6, sz = z + (rnd() - 0.5) * 6;
      if (boscoQui(mondo.terreno, sx, sz)) {
        const basso = [sx, quotaTerreno(mondo.terreno, sx, sz), sz, 0.6 + rnd() * 0.7, rnd() * 6, rnd()];
        if (!vietato(sx, sz, 1.5) && postoLibero(mondo, sx, sz, 1.6) !== null) bosco.cespuglio.push(basso);
      }
    }
  }

  // Alberi singoli di OpenStreetMap che cadono in questa cella
  yield;
  const citta = tutti;
  const singoli = mondo.alberiSingoli.get(cx + "," + cz) || [];
  for (const [x, z] of singoli) {
    if (mondo.specie.size > 0 && pavimentatoLocarno(mondo.strade.locarno, x, z, -0.3) && !inPiazza(mondo.strade.locarno, x, z)) continue;   // non in mezzo a una via pedonale
    const y = quotaTerreno(mondo.terreno, x, z);
    const strada = stradaVicina(mondo.strade, x, z, 10);
    if (strada !== null && strada.distanza < strada.larghezza / 2 + 0.5) continue;
    prendi(x, z);
    const info = profiloQui(mondo.luoghi, x, z);
    const specie = mondo.specie.get(x + "," + z);
    if (specie !== undefined) {      // Locarno: specie vera (OpenStreetMap); i platani e i tigli sono latifoglie
      const nome = specie === 1 ? "palma" : (specie === 2 ? "conifera" : (rnd() < 0.5 ? "lat1" : "lat2"));
      citta[nome].push([x, y, z, 0.85 + rnd() * 0.35, rnd() * 6, rnd()]);
      continue;
    }
    scegliUrbano(citta, info, x, y, z, rnd, y < mondo.terreno.info.livello_lago + 9);
  }

  // Verde urbano: viali lungo le strade abitate e giardini negli isolati (non nei boschi veri)
  const base = (zonaQui(mondo.edifici, (cx + 0.5) * CELLA, (cz + 0.5) * CELLA));
  if (base.densita > 0.015 || mondo.terreno.uso) {
    const tentativi = Math.round(420 * (ALBERI_PER_CELLA / 650));
    for (let i = 0; i < tentativi; i++) {
      if (i % 60 === 59) yield;
      const x = (cx + rnd()) * CELLA;
      const z = (cz + rnd()) * CELLA;
      const info = zonaQui(mondo.edifici, x, z);
      const uso = usoQui(mondo.terreno, x, z);
      if (uso === 3) continue;   // campo sportivo: erba libera
      if (uso === 0 && (info.densita < 0.03 || info.zona === ZONA.INDUSTRIALE) || boscoQui(mondo.terreno, x, z)) continue;
      const profilo = profiloQui(mondo.luoghi, x, z);
      const stradaVic = stradaVicina(mondo.strade, x, z, 14);
      const quota = quotaTerreno(mondo.terreno, x, z);
      let ok = false;
      if (uso === 1) {
        // parco: alberi sparsi con radure, cespugli e qualche conifera
        ok = rnd() < 0.09 * (0.6 + profilo.alberi);
      } else if (uso === 4) {
        ok = rnd() < 0.06;   // cimitero: cipressi e siepi
      } else if (stradaVic !== null && !stradaVic.galleria) {
        // viale: a 2.6-3.6 m dal bordo dell'asfalto, un po' alla volta (non ovunque)
        const d = stradaVic.distanza - stradaVic.larghezza / 2;
        ok = d > 2.4 && d < 3.7 && rnd() < 0.12 * profilo.alberi * (info.zona === ZONA.STORICO ? 0.35 : 1);
      }
      if (!ok && uso === 0 && info.densita < 0.3 && info.zona !== ZONA.STORICO) {
        // giardini degli isolati abitati
        ok = rnd() < 0.05 * profilo.alberi * (0.4 + info.densita * 4);
      }
      if (!ok) continue;
      const y = postoLibero(mondo, x, z, 2.2);
      if (y === null) continue;
      if (mondo.strade.locarno) {      // Locarno: niente alberi sulle piazze ne' tra la passeggiata e il lago (li' solo quelli veri)
        if (pavimentatoLocarno(mondo.strade.locarno, x, z, 1.5)) continue;
        if (y < mondo.terreno.info.livello_lago + 4 && pesoLocarno(mondo.strade.locarno, x, z) > 0) continue;
      }
      void quota;
      // come nel bosco: chi non ci sta finisce in una lista che si butta, gli altri non si spostano
      const salta = occupato(x, z) || vietato(x, z, 2.5);
      if (!salta) prendi(x, z);
      const citta = salta ? scarti : tutti;
      if (uso === 4) citta[rnd() < 0.7 ? "cipresso" : "cespuglio"].push([x, y, z, 0.9 + rnd() * 0.4, rnd() * 6, rnd()]);
      else scegliUrbano(citta, profilo, x, y, z, rnd, y < mondo.terreno.info.livello_lago + 9);
    }
  }

  yield;
  return [bosco.lat1, bosco.lat2, bosco.lat3, bosco.conifera, bosco.cespuglio, citta.lat1, citta.lat2, citta.lat3, citta.conifera, citta.cipresso, citta.palma, citta.cespuglio];
}

const E_CESPUGLIO = SPECIE.map(function (n) { return n.endsWith("cespuglio"); });
const _matrice = new THREE.Matrix4(), _giro = new THREE.Quaternion(), _pende = new THREE.Quaternion(), _su = new THREE.Vector3(0, 1, 0), _asse = new THREE.Vector3();
const _posto = new THREE.Vector3(), _scala = new THREE.Vector3(), _colore = new THREE.Color();

// Dalle liste alle matrici: UNA sola lista per cella (prima gli alberi, in fondo i cespugli), che serve sia alla sagoma
// lontana sia ai campi vicini (che ne copiano i blocchi vicini alla telecamera)
function costruisciCella(mondo, cx, cz, liste) {
  let quanti = 0, alberi = 0;
  liste.forEach(function (l, k) { quanti += l.length; if (!E_CESPUGLIO[k]) alberi += l.length; });
  const cella = { lontani: null, x: (cx + 0.5) * CELLA, z: (cz + 0.5) * CELLA, campi: [] };
  if (quanti === 0) return cella;
  const mesh = new THREE.InstancedMesh(formaLontana(), mondo.matLontano, quanti);
  mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(quanti * 3), 3);
  const mat = mesh.instanceMatrix.array, col = mesh.instanceColor.array;
  const ordine = SPECIE.map(function (_, k) { return k; }).sort(function (a, b) { return E_CESPUGLIO[a] - E_CESPUGLIO[b]; });
  const blocchi = SPECIE.map(function () { return []; });
  const chiave = cx + "," + cz;
  let i = 0, bassa = Infinity, alta = -Infinity;
  for (const k of ordine) {
    const lista = liste[k];
    if (lista.length === 0) continue;
    const nome = SPECIE[k].slice(2);
    for (const a of lista) a[6] = Math.floor(a[0] / BLOCCO) * 1000 + Math.floor(a[2] / BLOCCO);
    lista.sort(function (a, b) { return a[6] - b[6]; });
    let blocco = null, ultimo = null;
    for (const [x, y, z, scala, giro, tinta, qui] of lista) {
      if (qui !== ultimo) { ultimo = qui; blocco = { inizio: i, quanti: 0 }; blocchi[k].push(blocco); }
      blocco.quanti++;
      // numeri in piu' ricavati dalla tinta (non spostano gli alberi rispetto a prima)
      const h1 = (tinta * 97.13) % 1, h2 = (tinta * 613.7) % 1;
      _giro.setFromAxisAngle(_su, giro);
      if (!E_CESPUGLIO[k]) _giro.premultiply(_pende.setFromAxisAngle(_asse.set(Math.cos(h1 * 6.283), 0, Math.sin(h1 * 6.283)), h2 * 0.055));   // nessun tronco e' dritto
      const sy = nome === "palma" || nome === "cipresso" ? scala * (0.9 + tinta * 0.3) : scala * (0.9 + h2 * 0.24);
      _matrice.compose(_posto.set(x, y - 0.2, z), _giro, _scala.set(scala, sy, scala));
      _matrice.toArray(mat, i * 16);
      // tinta: da verde piu' giallo a piu' scuro (e un po' di autunno nelle latifoglie)
      _colore.setHSL(0.0 + (tinta - 0.5) * 0.04, 0.0, 0.88 + tinta * 0.24);
      const caldo = (h1 - 0.5) * (nome.startsWith("lat") ? 0.34 : 0.14);
      _colore.r *= 1 + caldo;
      _colore.b *= 1 - caldo * 0.6;
      if (nome.startsWith("lat") && tinta > 0.93) _colore.setRGB(1.35, 1.0, 0.7);   // qualche albero ingiallito
      col[i * 3] = _colore.r;
      col[i * 3 + 1] = _colore.g;
      col[i * 3 + 2] = _colore.b + 2 * k;      // blu + codice della specie (istanze_alberi.js)
      if (y < bassa) bassa = y;
      if (y > alta) alta = y;
      i++;
    }
  }
  mesh.count = alberi;
  mesh.castShadow = false;
  mesh.receiveShadow = false;
  mesh.matrixAutoUpdate = false;
  mesh.name = "alberi-lontani";
  mesh.boundingSphere = new THREE.Sphere(new THREE.Vector3(cella.x, (bassa + alta) / 2 + 5, cella.z), Math.hypot(CELLA * 0.7072, (alta - bassa) / 2 + 9));
  cella.lontani = mesh;
  blocchi.forEach(function (b, k) {
    if (b.length === 0) return;
    mondo.campi[k].aggiungi(chiave, mat, col, b, 9);
    cella.campi.push(mondo.campi[k]);
  });
  return cella;
}

// Sceglie la specie per un albero di citta' in base al carattere del paese e alla vicinanza al lago
function scegliUrbano(citta, profilo, x, y, z, rnd, vicinoLago) {
  const scala = 0.8 + rnd() * 0.55;
  const giro = rnd() * Math.PI * 2;
  const tinta = rnd();
  const r = rnd();
  const palme = vicinoLago ? profilo.palme : profilo.palme * 0.25;
  let specie;
  if (r < palme * 0.6) specie = "palma";
  else if (r < palme * 0.6 + 0.07) specie = "cipresso";
  else if (r < palme * 0.6 + 0.11) specie = "conifera";
  else if (r < palme * 0.6 + 0.34) specie = "cespuglio";
  else specie = rnd() < 0.4 ? "lat2" : (rnd() < 0.5 ? "lat3" : "lat1");
  const s = specie === "cespuglio" ? 0.7 + rnd() * 0.8 : (specie === "palma" ? 0.85 + rnd() * 0.5 : scala);
  citta[specie].push([x, y, z, s, giro, tinta]);
}

export function creaAlberi(scena, terreno, strade, edifici, alberiSingoli, contesto) {
  // Alberi singoli divisi per cella
  const conLocarno = alberiConLocarno(strade.locarno, alberiSingoli);
  alberiSingoli = conLocarno.alberi;
  const perCella = new Map();
  for (let i = 0; i + 1 < alberiSingoli.length; i += 2) {
    const chiave = Math.floor(alberiSingoli[i] / CELLA) + "," + Math.floor(alberiSingoli[i + 1] / CELLA);
    if (!perCella.has(chiave)) perCella.set(chiave, []);
    perCella.get(chiave).push([alberiSingoli[i], alberiSingoli[i + 1]]);
  }
  const mondo = {
    scena: scena,
    terreno: terreno,
    strade: strade,
    edifici: edifici,
    luoghi: contesto.luoghi,
    tempo: contesto.ambiente.uniformi.tempo,
    ambiente: contesto.ambiente,
    alberiSingoli: perCella,
    specie: conLocarno.specie,
    celle: new Map(),
    statistiche: { ms: 0, celle: 0 },   // costo medio di una cella di alberi (si legge nel benchmark)
    attesa: 0,
    lavoro: null,          // cella in costruzione: { chiave, cx, cz, passi }
    coda: [],              // celle da costruire, dalla piu' vicina
    ultimoX: 1e9, ultimoZ: 1e9
  };
  const lontano = materialeLontano(mondo.ambiente);
  mondo.matLontano = lontano.materiale;
  mondo.lodLontano = lontano.uLod;
  const medie = formeMedie(creaForma, blob);
  // un campo per specie, due livelli; i cespugli spariscono prima e hanno materiali loro
  const mat = [0, 1, 2, 3, 4, 5].map(function () { return materiale(mondo.tempo, mondo.ambiente); });
  mondo.campi = SPECIE.map(function (nome, k) {
    const [gruppo, forma] = nome.split(".");
    const m = E_CESPUGLIO[k] ? 2 : 0;
    const normale = FORME[gruppo === "b" ? "bosco" : "citta"][forma];
    const livelli = [
      { forma: normale, materiale: mat[m], da: 0, a: 100, ombra: true },
      { forma: medie[k], materiale: mat[m + 1], da: 100, a: 350, ombra: false }
    ];
    // nel bosco un livello in piu': da vicino la forma ricca, poi quella normale
    if (gruppo === "b" && BOSCO_RICCO[forma]) {
      livelli.unshift({ forma: BOSCO_RICCO[forma], materiale: mat[4], da: 0, a: 50, ombra: true });
      livelli[1].materiale = mat[5];
    }
    return creaCampo({ nome: "alberi-" + nome, genitore: scena, ricevi: false, scalaDistanza: false, livelli: livelli });
  });
  // una cella vuota tiene pronto il programma degli alberi lontani (si compila al caricamento, non guidando)
  const seme = new THREE.InstancedMesh(formaLontana(), mondo.matLontano, 1);
  seme.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(3), 3);
  seme.count = 0;
  seme.visible = false;
  scena.add(seme);
  return mondo;
}

export async function caricaAlberiSingoli() {
  const risposta = await fetch("dati/alberi.json");
  if (!risposta.ok) return [];
  const dati = await risposta.json();
  return dati.alberi;
}

function liberaCella(mondo, chiave, cella) {
  if (cella.lontani) {
    mondo.scena.remove(cella.lontani);
    cella.lontani.dispose();
  }
  for (const c of cella.campi) c.togli(chiave);
}

// Distanza dal punto piu' vicino e dal piu' lontano della cella
function distanzaCella(ix, iz, x, z) {
  return Math.hypot(Math.max(ix * CELLA - x, 0, x - (ix + 1) * CELLA), Math.max(iz * CELLA - z, 0, z - (iz + 1) * CELLA));
}
function distanzaMassima(cella, x, z) {
  return Math.hypot(Math.abs(cella.x - x) + CELLA / 2, Math.abs(cella.z - z) + CELLA / 2);
}

// Porta avanti la costruzione fino a "scadenza"; ritorna true se la cella e' finita
function lavora(mondo, scadenza) {
  if (!mondo.lavoro) {
    const c = mondo.coda.shift();
    mondo.lavoro = { chiave: c.chiave, cx: c.cx, cz: c.cz, passi: postiCella(mondo, c.cx, c.cz) };
  }
  const l = mondo.lavoro, inizio = performance.now();
  let r = l.passi.next();
  while (!r.done && performance.now() < scadenza) r = l.passi.next();
  if (r.done) {
    const cella = costruisciCella(mondo, l.cx, l.cz, r.value);
    if (cella.lontani) mondo.scena.add(cella.lontani);
    mondo.celle.set(l.chiave, cella);
    mondo.lavoro = null;
    mondo.statistiche.celle++;
  }
  mondo.statistiche.ms += performance.now() - inizio;
  return r.done;
}

// Ogni fotogramma: costruisce qualche decina di alberi delle celle che si avvicinano; ogni tanto rifa' l'elenco e toglie
// le celle lontane
export function aggiornaAlberi(mondo, x, z, dt) {
  mondo.attesa -= dt;
  if (mondo.attesa <= 0) {
    mondo.attesa = 0.4;
    const salto = Math.hypot(x - mondo.ultimoX, z - mondo.ultimoZ) > 200;
    mondo.ultimoX = x;
    mondo.ultimoZ = z;
    mondo.coda.length = 0;
    const quante = Math.ceil(RAGGIO / CELLA);
    const cx = Math.floor(x / CELLA), cz = Math.floor(z / CELLA);
    for (let ix = cx - quante; ix <= cx + quante; ix++) {
      for (let iz = cz - quante; iz <= cz + quante; iz++) {
        const d = distanzaCella(ix, iz, x, z);
        const chiave = ix + "," + iz;
        if (d > RAGGIO || mondo.celle.has(chiave) || (mondo.lavoro && mondo.lavoro.chiave === chiave)) continue;
        if (Math.abs(ix * CELLA) > mondo.terreno.metaX + CELLA || Math.abs(iz * CELLA) > mondo.terreno.metaZ + CELLA) continue;
        mondo.coda.push({ chiave: chiave, cx: ix, cz: iz, d: d });
      }
    }
    mondo.coda.sort(function (a, b) { return a.d - b.d; });
    const quasi = parametri.alberi.medio * (1 - parametri.sfuma) - 40;
    for (const [chiave, cella] of mondo.celle) {
      if (distanzaMassima(cella, x, z) > RAGGIO + CELLA * 2.2) {
        liberaCella(mondo, chiave, cella);
        mondo.celle.delete(chiave);
      } else if (cella.lontani) cella.lontani.visible = distanzaMassima(cella, x, z) > quasi;   // tutta vicina: ci pensano i campi
    }
    // partenza, tasto R, scelta sulla mappa: gli alberi attorno ci sono subito
    if (salto) {
      mondo.lavoro = null;
      while (mondo.coda.length > 0 && mondo.coda[0].d < Math.min(PRONTI, RAGGIO)) lavora(mondo, Infinity);
    }
  }
  if (!mondo.lavoro && mondo.coda.length === 0) return;
  // al massimo un ottavo del fotogramma: 2 ms a 60 FPS. Con dt >= 0.5 (solo gli strumenti di misura) si finisce tutto subito
  const scadenza = dt >= 0.5 ? Infinity : performance.now() + Math.min(Math.max(dt * 1000, 8), 50) * 0.125;
  do { if (!lavora(mondo, scadenza)) break; } while (mondo.coda.length > 0 && performance.now() < scadenza);
}

// Cambia distanza e densita' degli alberi (menu Impostazioni) e ricrea quelli vicini
export function impostaAlberi(mondo, raggio, densita) {
  const p = parametri.alberi;
  RAGGIO = raggio;
  const nuova = Math.round(650 * densita);
  const rifai = nuova !== ALBERI_PER_CELLA;
  ALBERI_PER_CELLA = nuova;
  mondo.campi.forEach(function (c, k) {
    if (E_CESPUGLIO[k]) c.distanze([[0, p.vicino * 0.6], [p.vicino * 0.6, p.cespugli]]);
    else if (c.livelli.length === 3) c.distanze([[0, p.ricco], [p.ricco, p.vicino], [p.vicino, p.medio]]);
    else c.distanze([[0, p.vicino], [p.vicino, p.medio]]);
    if (SPECIE[k].startsWith("b.")) for (const l of c.livelli.slice(0, -1)) l.ombra = l.mesh.castShadow = p.ombreBosco;
  });
  scriviLod(mondo.lodLontano, p.medio, raggio);
  if (rifai) {
    for (const [chiave, cella] of mondo.celle) liberaCella(mondo, chiave, cella);
    mondo.celle.clear();
    mondo.lavoro = null;
    mondo.ultimoX = 1e9;
  }
  mondo.attesa = 0;
}
