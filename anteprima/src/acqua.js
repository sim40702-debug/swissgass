// Acqua da OpenStreetMap: fiumi larghi e stagni (superfici) e torrenti (nastri).
// Il Lago Maggiore e' la superficie piatta creata in terreno.js.

import * as THREE from "three";
import { quotaTerreno } from "./terreno.js";
import { creaMaterialeAcqua } from "./onde.js";
import { registraAcqua } from "./grafica/riflessi_acqua.js";

const SOPRA = 0.25;   // l'acqua sta 25 cm sopra il terreno, cosi' si vede

export async function caricaAcqua() {
  const risposta = await fetch("dati/acqua.json");
  if (!risposta.ok) return { poligoni: [], fiumi: [] };
  return risposta.json();
}

function vettori(lista) {
  const punti = [];
  for (let i = 0; i + 1 < lista.length; i += 2) {
    punti.push(new THREE.Vector2(lista[i], lista[i + 1]));
  }
  return punti;
}

// Le superfici piane abbastanza grandi (Lago di Vogorno, laghetti) hanno una forma propria, una per quota: possono
// riflettere la scena (grafica/riflessi_acqua.js). Tutto il resto (fiumi in pendenza, torrenti) e' diviso in quadrati, cosi' si
// disegna solo quello inquadrato: prima ogni fotogramma disegnava due volte l'acqua di tutta la regione.
const LATO_ACQUA = 4000;        // metri: lato dei quadrati
const AREA_SPECCHIO = 2500;     // metri quadrati: sotto e' uno stagno, gli basta la mappa d'ambiente

function area(lista) {
  let somma = 0;
  const n = lista.length / 2;
  for (let i = 0, j = n - 1; i < n; j = i++) somma += lista[j * 2] * lista[i * 2 + 1] - lista[i * 2] * lista[j * 2 + 1];
  return Math.abs(somma) / 2;
}
function dentroContorno(p, x, z) {
  let dentro = false;
  const n = p.length / 2;
  for (let i = 0, j = n - 1; i < n; j = i++) {
    const zi = p[i * 2 + 1], zj = p[j * 2 + 1];
    if ((zi > z) !== (zj > z) && x < (p[j * 2] - p[i * 2]) * (z - zi) / (zj - zi) + p[i * 2]) dentro = !dentro;
  }
  return dentro;
}
function registraSpecchio(mesh, quota, poligoni) {
  const s = { nome: "bacino a " + quota + " m", quota: quota, mesh: mesh, minX: Infinity, maxX: -Infinity, minZ: Infinity, maxZ: -Infinity };
  for (const p of poligoni) {
    for (let i = 0; i < p.o.length; i += 2) {
      s.minX = Math.min(s.minX, p.o[i]); s.maxX = Math.max(s.maxX, p.o[i]);
      s.minZ = Math.min(s.minZ, p.o[i + 1]); s.maxZ = Math.max(s.maxZ, p.o[i + 1]);
    }
  }
  s.dentro = function (x, z) {
    for (const p of poligoni) if (dentroContorno(p.o, x, z) && !p.f.some(function (f) { return dentroContorno(f, x, z); })) return true;
    return false;
  };
  registraAcqua(s);
}

export function aggiungiAcqua(acqua, scena, terreno, ambiente) {
  const quadrati = new Map();                      // "colonna,riga" -> posizioni
  const piani = new Map();                         // quota -> { posizioni, poligoni }
  const quadratoDi = function (x, z) {
    const k = Math.floor(x / LATO_ACQUA) + "," + Math.floor(z / LATO_ACQUA);
    let v = quadrati.get(k);
    if (!v) { v = []; quadrati.set(k, v); }
    return v;
  };

  // 1) Superfici (fiumi larghi, stagni): il contorno diviso in triangoli
  for (const poligono of acqua.poligoni) {
    const contorno = vettori(poligono.o);
    const buchi = poligono.f.map(vettori);
    if (contorno.length < 3) continue;
    const tutti = contorno.concat(...buchi);
    let posizioni;
    if (poligono.piatto !== null && area(poligono.o) >= AREA_SPECCHIO) {
      let v = piani.get(poligono.piatto);
      if (!v) { v = { posizioni: [], poligoni: [] }; piani.set(poligono.piatto, v); }
      v.poligoni.push(poligono);
      posizioni = v.posizioni;
    } else posizioni = quadratoDi(contorno[0].x, contorno[0].y);
    const triangoli = THREE.ShapeUtils.triangulateShape(contorno, buchi);
    for (const triangolo of triangoli) {
      for (const indice of triangolo) {
        const punto = tutti[indice];
        const y = poligono.piatto !== null ? poligono.piatto : quotaTerreno(terreno, punto.x, punto.y) + SOPRA;
        posizioni.push(punto.x, y, punto.y);
      }
    }
  }

  // 2) Torrenti e fiumi stretti: nastri che seguono il terreno
  for (const fiume of acqua.fiumi) {
    const p = fiume.p;
    const punti = p.length / 2;
    let prima = null;
    for (let i = 0; i < punti; i++) {
      const a = Math.max(i - 1, 0) * 2;
      const b = Math.min(i + 1, punti - 1) * 2;
      let dx = p[b] - p[a];
      let dz = p[b + 1] - p[a + 1];
      const lunghezza = Math.hypot(dx, dz) || 1;
      const latoX = (-dz / lunghezza) * fiume.w / 2;
      const latoZ = (dx / lunghezza) * fiume.w / 2;
      const x = p[i * 2];
      const z = p[i * 2 + 1];
      const y = quotaTerreno(terreno, x, z) + SOPRA;
      const posizioni = quadratoDi(x, z);
      const ora = [x + latoX, y, z + latoZ, x - latoX, y, z - latoZ];
      if (prima !== null) {
        posizioni.push(prima[0], prima[1], prima[2], ora[0], ora[1], ora[2], prima[3], prima[4], prima[5]);
        posizioni.push(prima[3], prima[4], prima[5], ora[0], ora[1], ora[2], ora[3], ora[4], ora[5]);
      }
      prima = ora;
    }
  }

  if (quadrati.size === 0 && piani.size === 0) return;
  // fiumi e stagni: onde piu' piccole e piu' veloci del lago
  const materiale = creaMaterialeAcqua(ambiente, { colore: 0x2f7396, opacita: 0.92, scala: 7, velocita: 0.05 });
  const aggiungi = function (posizioni) {
    const geometria = new THREE.BufferGeometry();
    geometria.setAttribute("position", new THREE.Float32BufferAttribute(posizioni, 3));
    geometria.computeVertexNormals();
    const mesh = new THREE.Mesh(geometria, materiale);
    mesh.receiveShadow = true;
    mesh.matrixAutoUpdate = false;
    scena.add(mesh);
    return mesh;
  };
  for (const posizioni of quadrati.values()) aggiungi(posizioni);
  for (const [quota, v] of piani) registraSpecchio(aggiungi(v.posizioni), quota, v.poligoni);
}
