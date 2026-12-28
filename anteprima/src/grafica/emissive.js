// SORGENTI LUMINOSE: collega la scala delle intensita', le chiazze di luce, la riserva di luci vere e le luci della moto.
// Proprietario: subagent 4. Lo crea bagliore.js (non serve toccare gioco.js ne' indice.js). Vedi docs/grafica/bagliore.md
//
// Si aggiorna dagli "osservatori" di ambiente.js, chiamati a ogni fotogramma prima del disegno: cosi' funziona anche in
// qualita' Bassa, dove la catena di post-elaborazione (e quindi bagliore.disegna) non gira.

import * as THREE from "three";
import { livello } from "./effetti.js";
import { aggiornaScala, coloreSorgente } from "./emissive_scala.js";
import { comuni, materialeChiazza, campoChiazze, meshChiazze, modoChiazze, numeroLampada, preparaVicine } from "./emissive_chiazze.js";
import { creaRiserva } from "./emissive_luci.js";
import { creaLuciMoto } from "./emissive_moto.js";
import { accendiSagome } from "./emissive_lontano.js";

// luciVere  quante SpotLight ha la riserva (costano su ogni punto di ogni materiale: vedi le misure in docs/grafica/bagliore.md)
export const PRESET = {
  bassa: { luciVere: 0 },
  media: { luciVere: 1 },
  alta: { luciVere: 2 },
  ultra: { luciVere: 4 }
};

// Illuminamento a terra sotto la lampada (unita' della scena) e altezza in metri
export const LAMPADE = {
  lampione: { illuminamento: 2.6, alta: 5.9, raggio: 13, sempre: false, bassa: 0.34 },
  lampadaGalleria: { illuminamento: 3.4, alta: 4.8, raggio: 13, sempre: true, bassa: 0.12 },
  neonPensilina: { illuminamento: 2.4, alta: 4.4, raggio: 9, sempre: false, bassa: 0.35 },
  vetrina: { illuminamento: 0.9, alta: 1.8, raggio: 3.2, sempre: false, bassa: 0.2 }
};

// Le sorgenti si registrano mentre si costruisce il mondo (arredo.js, opere.js...), prima che la riserva sappia quante sono
let riserva = null;
const inAttesa = [];
function registra(nome, punti) {
  if (!riserva) { inAttesa.push([nome, punti]); return; }
  riserva.registra(nome, Object.assign({}, LAMPADE[nome], { colore: coloreSorgente(nome) }), punti);
}

// Un materiale per ogni tipo di lampada (la forza cambia con l'ora)
const materiali = {};
function materialeDi(nome) {
  if (!materiali[nome]) materiali[nome] = materialeChiazza({ alta: LAMPADE[nome].alta, raggio: LAMPADE[nome].raggio, colore: coloreSorgente(nome), striscia: nome === "vetrina", galleria: nome === "lampadaGalleria" });
  return materiali[nome];
}

const gruppiNotte = [];

function chiazza(l, t, sopra) {
  const forza = l.forza === undefined ? 1 : l.forza, y = l.suolo + sopra;
  const numero = numeroLampada({ x: l.x, y: y, z: l.z, raggio: t.raggio, alta: t.alta, forza: forza, illuminamento: t.illuminamento });
  return { x: l.x, y: y, z: l.z, lungo: l.lungo, raggio: t.raggio, numero: numero, forza: forza };
}

// Lampade all'aperto con la loro chiazza. scena = gruppo ricevuto dal modulo che chiama (docs/GRAFICA.md, paragrafo 9).
// lampade = [{ x, y (della lampada), z, suolo (quota della strada), lungo: [dx, dy, dz] direzione della strada, forza (1) }]
export function aggiungiLampade(scena, nome, lampade) {
  const punti = [], chiazze = [], t = LAMPADE[nome];
  for (const l of lampade) {
    punti.push(l.x, l.y, l.z);
    chiazze.push(chiazza(l, t, 0.17));
  }
  registra(nome, punti);
  if (chiazze.length === 0) return null;
  const gruppo = new THREE.Group();      // di giorno si spegne tutto insieme
  gruppo.name = "chiazze " + nome;
  gruppo.visible = false;
  scena.add(gruppo);
  gruppiNotte.push(gruppo);
  return campoChiazze(chiazze, materialeDi(nome), { nome: "chiazze " + nome, genitore: gruppo });
}

// Luce che esce dalle vetrine: edifici.js la mette nei suoi pezzi (materiale "vetrine", acceso solo di notte)
export function materialeVetrine() { return materialeDi("vetrina"); }
export { luceLampade, SOPRA_VETRINA } from "./emissive_chiazze.js";

// Lampade delle gallerie: chiamata da aggiungiOpere, che mette la mesh nel suo gruppo (sempre accese, giorno e notte)
export function chiazzeGalleria(lampade) {
  const punti = [], chiazze = [], t = LAMPADE.lampadaGalleria;
  for (const l of lampade) {
    punti.push(l.x, l.y, l.z);
    chiazze.push(chiazza(l, t, 0.12));
  }
  registra("lampadaGalleria", punti);
  return chiazze.length ? meshChiazze(chiazze, materialeDi("lampadaGalleria")) : null;
}

export function creaEmissive(ctx) {
  const amb = ctx.ambiente;
  const e = { riserva: creaRiserva(ctx.scena), qualita: "media", bassa: false, moto: null, luciMoto: creaLuciMoto(), pronta: false };
  riserva = e.riserva;
  for (const [nome, punti] of inAttesa.splice(0)) registra(nome, punti);

  e.imposta = function (chiave) {
    e.qualita = chiave;
    e.bassa = chiave === "bassa";
    e.riserva.numero(livello(PRESET, chiave).luciVere);
    modoChiazze(e.bassa);
    if (amb) aggiorna(amb);
  };

  e.prepara = function (mondo) {
    e.moto = mondo.moto;
    preparaVicine();
    if (mondo.lontano && mondo.lontano.linee) e.stradeLontane = mondo.lontano.linee.material;
    if (mondo.lontano && mondo.lontano.mesh) accendiSagome(mondo.lontano.mesh.material);
  };

  const dir = new THREE.Vector3();
  function presente(a) {
    // luce su un piano orizzontale: cielo (emisfero), sole o luna, riflesso diffuso della mappa d'ambiente (stima)
    const v = comuni.uChLuce.value, h = a.hemi, s = a.sole, sy = Math.max(0, a.direzioneLuce.y), env = a.scena.environmentIntensity * 0.12;
    const n = a.colore.nebbia;
    v.set(h.color.r * h.intensity + s.color.r * s.intensity * sy + n.r * env,
      h.color.g * h.intensity + s.color.g * s.intensity * sy + n.g * env,
      h.color.b * h.intensity + s.color.b * s.intensity * sy + n.b * env);
    comuni.uChLuceG.value.set(h.color.r * h.intensity + n.r * env, h.color.g * h.intensity + n.g * env, h.color.b * h.intensity + n.b * env);
  }

  comuni.leggiFaro = function () {
    const f = ctx.faro, c = comuni;
    if (!f) return;
    c.uChFaroPos.value.copy(f.position);
    c.uChFaroDir.value.copy(dir.subVectors(f.target.position, f.position).normalize());
    c.uChFaro.value.set(f.color.r * f.intensity, f.color.g * f.intensity, f.color.b * f.intensity, f.distance || 1e4);
    c.uChFaroCono.value.set(Math.cos(f.angle), Math.cos(f.angle * (1 - f.penumbra)), f.decay);
  };

  let prima = 0;
  function aggiorna(a) {
    const notte = a.uniformi.notte.value, bagnato = a.uniformi.bagnato.value;
    const dt = Math.max(0, a.tempo - prima);
    prima = a.tempo;
    aggiornaScala(notte, e.bassa);
    presente(a);
    for (const nome of Object.keys(materiali)) {
      const l = LAMPADE[nome], u = materiali[nome].userData.chiazza, q = l.sempre ? 1 : notte;
      u.forza.value = l.illuminamento * q * (1 + 0.3 * bagnato * (l.sempre ? 0 : 1));
      u.prima.value = l.bassa * q;
      u.notte.value = notte;
    }
    // le strade lontane sono linee senza luce: di notte restavano bianche. Diventano una fila di lampioni appena visibile
    if (e.stradeLontane && !e.bassa) e.stradeLontane.color.setRGB(1 - 0.84 * notte, 1 - 0.89 * notte, 1 - 0.95 * notte);
    for (const g of gruppiNotte) g.visible = notte > 0.02;
    if (e.moto) {
      e.luciMoto.aggiorna(e.moto, dt);
      e.riserva.aggiorna(e.moto.x, e.moto.y, e.moto.z, notte);
    }
  }
  if (amb) amb.osservatori.push(aggiorna);
  return e;
}
