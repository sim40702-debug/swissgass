// NATURA PROCEDURALE: massi lungo i torrenti e sui versanti ripidi, sassi e ghiaione (detriti), tronchi caduti nel bosco.
// Proprietario: subagent 1 (istanze). Solo disegno: come gli alberi, non cambiano gli urti della moto; per questo i massi
// grossi stanno ad almeno 4 metri dall'asfalto.
//
// Distribuzione con SEME FISSO: ogni cella da 80 m ha sempre gli stessi oggetti. Regole:
//  - densita' secondo pendenza, vicinanza a un torrente, bosco e quota;
//  - distanza minima tra due oggetti = somma dei raggi;
//  - vietati: strade (con margine), edifici, piazze, binari, acqua, parchi e campi sportivi, quartieri abitati;
//  - ogni sasso e' affondato: si appoggia al punto piu' BASSO del terreno sotto di se', mai sospeso.

import * as THREE from "three";
import { quotaTerreno, boscoQui, dentroArea } from "../terreno.js";
import { stradaVicina } from "../strade.js";
import { dentroEdificio, zonaQui } from "../edifici.js";
import { pesoLocarno } from "../locarno.js";
import { usoQui } from "../uso_suolo.js";
import { aggiungiDettaglio } from "../superfici.js";
import { aggiungiMeteo } from "../meteo_shader.js";
import { casuale, creaCampo, parametri } from "./istanze_campo.js";
import { formaMasso, formaGhiaione, formaTroncoCaduto, MUSCHIO_TRONCO } from "./natura_rocce.js";
import { materialeNatura, ombraNatura } from "./natura_materiale.js";
import { cuociImpostor } from "./natura_impostor.js";
import { naturaLeggera } from "./natura_texture.js";
import { distanzaTorrente, dentroAcqua, distanzaBinari } from "./istanze_zone.js";

const CELLA = 80;
const TENTATIVI = 260;           // per cella, con densita' 1

const GRIGI = [0x77746e, 0x827e76, 0x6a6a69, 0x7a7062, 0x706e66];   // gneiss e graniti del Ticino
const MUSCHIO = new THREE.Color(0x5f6f3e), LEGNO = new THREE.Color(0x6b5640);

export function creaNatura(ctx, mondo) {
  if (ctx.disegnatore) cuociImpostor(ctx.disegnatore);          // le foto degli alberi lontani: una volta sola, al caricamento
  const roccia = function (nome) {
    const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.93, metalness: 0 });
    aggiungiDettaglio(m, { macchie: 0.3, grana: 0.45, rugosita: 0.15, rilievo: 0.03, scalaRilievo: 6, nome: nome });
    if (ctx.ambiente) aggiungiMeteo(m, ctx.ambiente, { neve: 0.95, bagnato: 0.9 });
    return m;
  };
  const vicino = roccia("sasso"), medio = roccia("sasso"), lontano = roccia("sasso"), minuti = roccia("ghiaione"), minutiLontani = roccia("ghiaione");
  const tempo = ctx.ambiente ? ctx.ambiente.uniformi.tempo : { value: 0 }, legno = materialeNatura(tempo, { nome: "-tronco", mescola: MUSCHIO_TRONCO });
  if (ctx.ambiente) aggiungiMeteo(legno, ctx.ambiente, { neve: 0.95, bagnato: 0.9 });
  const masso = function (nome, seme, sx, sy, sz) {
    return creaCampo({
      nome: nome, genitore: ctx.scena, scalaDistanza: false, posti: 64,
      livelli: [{ forma: formaMasso(seme, 6, sx, sy, sz), materiale: vicino, da: 0, a: 30, ombra: true }, { forma: formaMasso(seme, 2, sx, sy, sz), materiale: medio, da: 30, a: 80 }, { forma: formaMasso(seme, 1, sx * 1.02, sy * 1.02, sz * 1.02), materiale: lontano, da: 80, a: 240 }]
    });
  };
  const natura = { celle: new Map(), attesa: 0, lavoro: null, coda: [], attiva: false, statistiche: { ms: 0, celle: 0 } };
  natura.campi = [
    masso("massi tondi", 11, 1.0, 0.78, 0.86), masso("massi piatti", 23, 1.15, 0.55, 0.9), masso("massi alti", 37, 0.8, 1.0, 0.75),
    creaCampo({ nome: "ghiaione", genitore: ctx.scena, scalaDistanza: false, posti: 64, livelli: [{ forma: formaGhiaione(5, 9, 1), materiale: minuti, da: 0, a: 25 }, { forma: formaGhiaione(5, 9, 0), materiale: minutiLontani, da: 25, a: 90 }] }),
    creaCampo({ nome: "tronchi caduti", genitore: ctx.scena, scalaDistanza: false, posti: 32, livelli: [{ forma: formaTroncoCaduto(10, 8), materiale: legno, da: 0, a: 130, ombra: true }] })
  ];
  for (const l of natura.campi[4].livelli) l.mesh.customDepthMaterial = ombraNatura(tempo, l.uLod);
  const terreno = mondo.terreno, strade = mondo.strade, edifici = mondo.edifici;
  const lago = terreno.info.livello_lago;
  const colore = new THREE.Color(), m4 = new THREE.Matrix4(), q = new THREE.Quaternion(), qGiro = new THREE.Quaternion(), pos = new THREE.Vector3(), scala = new THREE.Vector3();
  const su = new THREE.Vector3(0, 1, 0), normale = new THREE.Vector3(), asseX = new THREE.Vector3(1, 0, 0), lungo = new THREE.Vector3();

  function* passiCella(cx, cz) {
    const rnd = casuale(Math.imul(cx, 73856093) ^ Math.imul(cz, 83492791) ^ 0x51f3);
    const liste = [[], [], [], [], []];
    const presi = [];
    const quanti = Math.round(TENTATIVI * parametri.natura.densita);
    for (let i = 0; i < quanti; i++) {
      if (i % 40 === 39) yield;
      // sempre gli stessi numeri estratti, qualunque cosa succeda dopo: la cella non cambia se cambia una regola
      const x = (cx + rnd()) * CELLA, z = (cz + rnd()) * CELLA, sorte = rnd(), grande = rnd(), forma = rnd(), giro = rnd() * 6.283, tinta = rnd(), pende = rnd();
      if (!dentroArea(terreno, x, z, 12)) continue;
      const y = quotaTerreno(terreno, x, z);
      if (y < lago + 0.5) continue;
      const gx = (quotaTerreno(terreno, x + 2, z) - quotaTerreno(terreno, x - 2, z)) / 4, gz = (quotaTerreno(terreno, x, z + 2) - quotaTerreno(terreno, x, z - 2)) / 4;
      const pendenza = Math.hypot(gx, gz);
      if (pendenza > 2.2) continue;                                   // parete: qui i sassi non si fermano
      const riva = distanzaTorrente(x, z, 9);
      if (riva < 0.2 || dentroAcqua(x, z)) continue;
      const bosco = boscoQui(terreno, x, z);
      // quanto e' probabile un sasso qui
      let p = 0;
      if (riva < 8) p = 0.55 * (1 - riva / 9);
      if (pendenza > 0.72) p = Math.max(p, 0.24); else if (pendenza > 0.45) p = Math.max(p, 0.09);
      if (bosco) p = Math.max(p, 0.05);
      if (y > 1700) p = Math.max(p, 0.08);
      const tronco = bosco && riva > 3 && pendenza < 0.7 && sorte > 0.988;
      if (sorte > p && !tronco) continue;
      if (usoQui(terreno, x, z) !== 0) continue;
      if (zonaQui(edifici, x, z).densita > (riva < 8 ? 0.12 : 0.05)) continue;
      if (strade.locarno && pesoLocarno(strade.locarno, x, z) > 0) continue;
      // misura: tanti piccoli, pochi grandi; i piu' grandi vicino all'acqua e sotto le pareti
      let r = 0.22 + Math.pow(grande, 3) * (riva < 8 || pendenza > 0.72 ? 1.7 : 0.85);
      const ghiaione = !tronco && forma > 0.72;
      if (ghiaione) r = 0.9 + grande * 0.8;
      const mezzo = tronco ? 1.5 + grande * 1.8 : r;                  // raggio di ingombro
      const strada = stradaVicina(strade, x, z, 16);
      if (strada !== null && strada.distanza - strada.larghezza / 2 < (tronco || (!ghiaione && r > 0.6) ? 4 : 2) + mezzo) continue;
      if (distanzaBinari(x, z, 8) < 2.5 + mezzo) continue;
      let libero = true;
      for (const o of presi) if (Math.hypot(o[0] - x, o[1] - z) < o[2] + mezzo) { libero = false; break; }
      if (!libero) continue;
      for (const [a, b] of [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]]) if (dentroEdificio(edifici, x + a * (mezzo + 0.8), z + b * (mezzo + 0.8), y + 0.8)) { libero = false; break; }
      if (!libero) continue;
      presi.push([x, z, mezzo]);

      if (tronco) {
        // sdraiato di traverso al pendio: i due capi toccano terra
        const a = Math.atan2(gz, gx) + Math.PI / 2 + (pende - 0.5) * 0.9, cx1 = Math.cos(a) * mezzo, cz1 = Math.sin(a) * mezzo;
        const ya = quotaTerreno(terreno, x - cx1, z - cz1), yb = quotaTerreno(terreno, x + cx1, z + cz1);
        lungo.set(cx1 * 2, yb - ya, cz1 * 2);
        const l = lungo.length();
        q.setFromUnitVectors(asseX, lungo.normalize());
        const grosso = 0.75 + tinta * 0.7;
        m4.compose(pos.set(x, Math.min((ya + yb) / 2, y) + 0.08 * grosso, z), q, scala.set(l, grosso, grosso));
        colore.copy(LEGNO).lerp(MUSCHIO, tinta * 0.6).multiplyScalar(0.8 + sorte * 0.2);
        liste[4].push([m4.toArray(), colore.toArray()]);
        continue;
      }
      // appoggio: il punto piu' basso sotto il sasso, poi giu' ancora un po'
      let basso = y;
      const giu = ghiaione ? 0.75 : 0.6;
      for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) basso = Math.min(basso, quotaTerreno(terreno, x + a * r * giu, z + b * r * giu));
      normale.set(-gx, 1, -gz).normalize();
      qGiro.setFromAxisAngle(su, giro);
      if (ghiaione) {
        q.setFromUnitVectors(su, normale).multiply(qGiro);            // disteso sul pendio
        m4.compose(pos.set(x, y - 0.03, z), q, scala.set(r, r * 0.9, r));
      } else {
        q.setFromUnitVectors(su, normale.lerp(su, 0.4).normalize()).multiply(qGiro);
        m4.compose(pos.set(x, Math.max(basso + r * 0.32, y - r * 0.35), z), q, scala.set(r * (0.9 + pende * 0.3), r * (0.85 + tinta * 0.35), r));
      }
      colore.set(GRIGI[Math.floor(tinta * 4.999)]).multiplyScalar(0.85 + pende * 0.35);
      if (riva < 5) colore.lerp(colore.clone().multiplyScalar(1.35), 1 - riva / 5);   // i sassi lavati dal torrente sono piu' chiari
      if (bosco) colore.lerp(MUSCHIO, 0.15 + tinta * 0.45);
      liste[ghiaione ? 3 : (forma < 0.32 ? 0 : (forma < 0.56 ? 1 : 2))].push([m4.toArray(), colore.toArray()]);
    }
    return liste;
  }

  const chiaveCampo = function (cx, cz) { return cx + "," + cz; };
  const distanzaCella = function (cx, cz, x, z) { return Math.hypot(Math.max(cx * CELLA - x, 0, x - (cx + 1) * CELLA), Math.max(cz * CELLA - z, 0, z - (cz + 1) * CELLA)); };

  function lavora(scadenza) {
    if (!natura.lavoro) { const c = natura.coda.shift(); natura.lavoro = { cx: c[0], cz: c[1], passi: passiCella(c[0], c[1]) }; }
    const l = natura.lavoro, t0 = performance.now();
    let r = l.passi.next();
    while (!r.done && performance.now() < scadenza) r = l.passi.next();
    if (r.done) {
      const k = chiaveCampo(l.cx, l.cz);
      r.value.forEach(function (lista, c) {
        if (lista.length === 0) return;
        const mat = new Float32Array(lista.length * 16), col = new Float32Array(lista.length * 3);
        lista.forEach(function (o, i) { mat.set(o[0], i * 16); col.set(o[1], i * 3); });
        natura.campi[c].aggiungi(k, mat, col, [{ inizio: 0, quanti: lista.length }], 2.5);
      });
      natura.celle.set(k, [l.cx, l.cz]);
      natura.lavoro = null;
      natura.statistiche.celle++;
    }
    natura.statistiche.ms += performance.now() - t0;
    return r.done;
  }

  natura.imposta = function () {
    // Bassa (nessuna forma ricca): texture a meta' misura; cambiando qualita' dal menu si rifanno anche le foto degli alberi
    naturaLeggera(parametri.alberi.ricco === 0).then(function (nuove) { if (nuove && ctx.disegnatore) cuociImpostor(ctx.disegnatore); });
    const p = parametri.natura;
    natura.attiva = p.raggio > 0;
    const r = Math.max(p.raggio, 1);
    for (let i = 0; i < 3; i++) natura.campi[i].distanze([[0, r * 0.07], [r * 0.07, r * 0.25], [r * 0.25, r]]);
    natura.campi[3].distanze([[0, r * 0.09], [r * 0.09, r * 0.4]]);
    natura.campi[4].distanze([[0, r * 0.55]]);
    if (natura.densita !== p.densita || !natura.attiva) {
      natura.densita = p.densita;
      for (const c of natura.campi) c.svuota();
      natura.celle.clear();
      natura.lavoro = null;
    }
    natura.coda.length = 0;
    natura.attesa = 0;
  };

  natura.aggiorna = function (x, z, dt) {
    if (!natura.attiva) return;
    natura.attesa -= dt;
    if (natura.attesa <= 0) {
      natura.attesa = 0.35;
      const r = parametri.natura.raggio, n = Math.ceil(r / CELLA), cx = Math.floor(x / CELLA), cz = Math.floor(z / CELLA);
      natura.coda.length = 0;
      for (let ix = cx - n; ix <= cx + n; ix++) for (let iz = cz - n; iz <= cz + n; iz++) {
        const d = distanzaCella(ix, iz, x, z);
        if (d > r || natura.celle.has(chiaveCampo(ix, iz)) || (natura.lavoro && natura.lavoro.cx === ix && natura.lavoro.cz === iz)) continue;
        natura.coda.push([ix, iz, d]);
      }
      natura.coda.sort(function (a, b) { return a[2] - b[2]; });
      for (const [k, c] of natura.celle) if (distanzaCella(c[0], c[1], x, z) > r + CELLA) {
        natura.celle.delete(k);
        for (const campo of natura.campi) campo.togli(k);
      }
    }
    if (!natura.lavoro && natura.coda.length === 0) return;
    // con dt >= 0.5 (strumenti di misura, o dopo una pausa lunga) si finisce tutto subito
    const scadenza = dt >= 0.5 ? Infinity : performance.now() + Math.min(Math.max(dt * 1000, 8), 50) * 0.06;   // (di solito 1 ms a 60 FPS)
    do { if (!lavora(scadenza)) break; } while (natura.coda.length > 0 && performance.now() < scadenza);
  };
  return natura;
}
