// Facciate e tetti disegnati dal codice (nessuna immagine presa da internet).
//
// Ogni tipo di facciata e' un "atlante" di 4 varianti di una campata (3 x 3 m): persiane aperte o chiuse,
// tende, fioriere, vetri riflettenti... Un piccolo programma della scheda video sceglie la variante di OGNI
// finestra a caso: cosi' due finestre vicine non sono mai uguali e il muro non sembra una piastrella ripetuta.
// Ogni atlante ha quattro immagini: colore, luce (finestre accese di notte), ruvidita' (vetro lucido, muro opaco) e altezza
// (vetri incassati, davanzali e cornici sporgenti). Dalla qualita' Media ruvidita' e altezza diventano una mappa sola
// (normale XY + ruvidita' + altezza, vedi grafica/pbr_texture.js): normali, occlusione, incasso e ombra delle finestre.

import * as THREE from "three";
import { uniformeScala } from "./grafica/emissive_scala.js";
import { aggiungiMeteo } from "./meteo_shader.js";
import { concatena, rendiPBR, livelloPBR } from "./grafica/pbr_shader.js";
import { rilievoDi } from "./grafica/pbr_texture.js";
import { INDICE_STRATO } from "./grafica/pbr_generatori.js";

const T = 256;       // lato di una campata
const VARIANTI = 4;
const SPORGE = 0.36;                  // metri tra il nero e il bianco della tela dell'altezza
const LATO_TELA = 3 / 0.94;           // metri coperti da una variante (una campata di 3 m piu' il margine del 3%)
const MURO = 128;                     // altezza del piano del muro (1 = 1.4 mm)
const alt = function (v) { return "rgb(" + v + "," + v + "," + v + ")"; };

// --- Numeri casuali fissi (le texture sono sempre uguali ad ogni avvio) ----------------------
let seme = 777;
function rnd() {
  seme = (seme * 1664525 + 1013904223) >>> 0;
  return seme / 4294967296;
}

function tela(larghezza, altezza) {
  const c = document.createElement("canvas");
  c.width = larghezza;
  c.height = altezza;
  return c;
}

// Tre immagini affiancate (4 varianti): colore, luce, ruvidita'
function nuovoAtlante() {
  const dif = tela(T * VARIANTI, T);
  const emi = tela(T * VARIANTI, T);
  const rug = tela(T * VARIANTI, T);
  const ril = tela(T * VARIANTI, T);
  const a = { dif: dif, emi: emi, rug: rug, ril: ril, h: ril.getContext("2d"), d: dif.getContext("2d"), e: emi.getContext("2d"), r: rug.getContext("2d") };
  a.e.fillStyle = "#000";
  a.e.fillRect(0, 0, T * VARIANTI, T);
  a.r.fillStyle = "rgb(0,235,0)";   // il canale verde e' la ruvidita': 235/255 = muro opaco
  a.r.fillRect(0, 0, T * VARIANTI, T);
  a.h.fillStyle = alt(MURO);
  a.h.fillRect(0, 0, T * VARIANTI, T);
  return a;
}

function perVariante(a, disegna) {
  for (let v = 0; v < VARIANTI; v++) {
    for (const c of [a.d, a.e, a.r, a.h]) {
      c.save();
      c.translate(v * T, 0);
      c.beginPath();
      c.rect(0, 0, T, T);
      c.clip();
    }
    disegna(a, v);
    for (const c of [a.d, a.e, a.r, a.h]) c.restore();
  }
}

// Rettangolo di altezza (e, se data, di ruvidita' 0-255)
function rialzo(a, x, y, w, h, quota, ruvido) {
  a.h.fillStyle = alt(quota);
  a.h.fillRect(x, y, w, h);
  if (ruvido !== undefined) { a.r.fillStyle = "rgb(0," + ruvido + ",0)"; a.r.fillRect(x, y, w, h); }
}
// Telaio, montanti e traverse della finestra: stanno poco davanti al vetro
function telaio(a, x, y, w, h) {
  a.d.fillRect(x, y, w, h);
  rialzo(a, x, y, w, h, 74, 140);
}

// Colori della luce interna (lampadina calda, neon freddo, televisore azzurro, lampada arancio)
const LUCI = ["#ffd9a0", "#ffeabf", "#c8dcff", "#ffc080"];

// --- Parti comuni ---------------------------------------------------------------------------
function intonaco(a, forza, macchie) {
  const c = a.d;
  c.fillStyle = "#f6f4ee";
  c.fillRect(0, 0, T, T);
  // macchie grandi e morbide (umidita', ritocchi)
  for (let i = 0; i < macchie; i++) {
    const x = rnd() * T, y = rnd() * T, r = 30 + rnd() * 90;
    const g = c.createRadialGradient(x, y, 0, x, y, r);
    const scuro = rnd() < 0.7;
    g.addColorStop(0, scuro ? "rgba(120,110,95," + (0.04 + rnd() * 0.06) + ")" : "rgba(255,255,255," + (0.08 + rnd() * 0.1) + ")");
    g.addColorStop(1, "rgba(255,255,255,0)");
    c.fillStyle = g;
    c.fillRect(0, 0, T, T);
  }
  // grana fine
  for (let i = 0; i < 2600; i++) {
    const v = 232 + Math.floor(rnd() * (255 - 232) * (1 - forza * 0.2));
    c.fillStyle = "rgb(" + (v - Math.floor(forza * rnd() * 20)) + "," + (v - Math.floor(forza * rnd() * 20)) + "," + (v - Math.floor(forza * rnd() * 22)) + ")";
    c.fillRect(rnd() * T, rnd() * T, 1 + rnd() * 2, 1 + rnd() * 2);
  }
  // colature scure verso il basso
  for (let i = 0; i < 3; i++) {
    const x = rnd() * T;
    const g = c.createLinearGradient(0, T * 0.6, 0, T);
    g.addColorStop(0, "rgba(90,80,70,0)");
    g.addColorStop(1, "rgba(90,80,70," + (0.05 + rnd() * 0.07) + ")");
    c.fillStyle = g;
    c.fillRect(x, T * 0.6, 3 + rnd() * 6, T * 0.4);
  }
}

// Vetro: riflette il cielo in alto, scuro in basso; di notte puo' essere illuminato
function vetro(a, x, y, w, h, v, opzioni) {
  const o = opzioni || {};
  const c = a.d;
  const g = c.createLinearGradient(0, y, 0, y + h);
  g.addColorStop(0, o.chiaro || "#9fb4c8");
  g.addColorStop(0.5, "#46586a");
  g.addColorStop(1, "#27333e");
  c.fillStyle = g;
  c.fillRect(x, y, w, h);
  // tenda interna (variante 1 e 3: tenda chiara o scura)
  if (!o.senzaTende) {
    if (v === 1) {
      c.fillStyle = "rgba(235,228,210,0.9)";
      c.fillRect(x, y, w, h * (0.55 + 0.4 * rnd()));
    } else if (v === 3) {
      c.fillStyle = "rgba(150,120,110,0.75)";
      c.fillRect(x, y, w * 0.38, h);
      c.fillRect(x + w * 0.62, y, w * 0.38, h);
    }
  }
  a.r.fillStyle = "rgb(0," + (v === 1 ? 150 : 38) + ",0)";   // lucido (le tende sono piu' opache)
  a.r.fillRect(x, y, w, h);
  rialzo(a, x, y, w, h, o.piano || 46);
  // luce interna
  if (o.spenta !== true) {
    const e = a.e;
    const grad = e.createRadialGradient(x + w / 2, y + h * 0.45, 2, x + w / 2, y + h * 0.5, Math.max(w, h) * 0.75);
    grad.addColorStop(0, LUCI[v % LUCI.length]);
    grad.addColorStop(1, "rgba(120,80,40,0.55)");
    e.fillStyle = grad;
    e.fillRect(x, y, w, h);
    if (v === 1) {
      // dietro la tenda la luce e' piu' diffusa
      e.fillStyle = "rgba(255,225,170,0.55)";
      e.fillRect(x, y, w, h * 0.5);
    }
  }
}

function cornice(a, x, y, w, h, spessore, colore) {
  const c = a.d;
  rialzo(a, x - spessore, y - spessore, w + spessore * 2, h + spessore * 2, 152, 200);
  c.fillStyle = colore;
  c.fillRect(x - spessore, y - spessore, w + spessore * 2, spessore);
  c.fillRect(x - spessore, y + h, w + spessore * 2, spessore);
  c.fillRect(x - spessore, y, spessore, h);
  c.fillRect(x + w, y, spessore, h);
}

function davanzale(a, x, w, y) {
  rialzo(a, x - 8, y, w + 16, 8, 206, 205);
  a.d.fillStyle = "#bdb9b0";
  a.d.fillRect(x - 8, y, w + 16, 8);
  a.d.fillStyle = "rgba(60,55,50,0.35)";
  a.d.fillRect(x - 8, y + 8, w + 16, 4);   // ombra sotto il davanzale
}

function persiana(a, x, y, w, h, colore, aperta) {
  const c = a.d;
  c.fillStyle = colore;
  c.fillRect(x, y, w, h);
  c.fillStyle = "rgba(0,0,0,0.28)";
  for (let yy = y + 4; yy < y + h - 3; yy += 7) c.fillRect(x + 3, yy, w - 6, 2.2);
  c.fillStyle = "rgba(255,255,255,0.08)";
  c.fillRect(x, y, 2, h);
  const quota = aperta ? 156 : 100;           // aperte stanno appoggiate al muro, chiuse dentro il vano
  rialzo(a, x, y, w, h, quota, 165);
  for (let yy = y + 4; yy < y + h - 3; yy += 7) {
    rialzo(a, x + 3, yy, w - 6, 2.2, quota - 14);
    rialzo(a, x + 3, yy + 2.2, w - 6, 1.6, quota + 7);      // lamelle inclinate
  }
}

// --- Tipi di facciata -----------------------------------------------------------------------

// 1) Casa ticinese: finestra con cornice, persiane verdi/marroni (aperte o chiuse), fioriere
function disegnaPersiane(a, v) {
  intonaco(a, 1, 8);
  const c = a.d;
  const colori = ["#4f7a55", "#6b4a32", "#6d8a62", "#5a6a52"];
  const col = colori[v];
  const x = 88, y = 56, w = 80, h = 140;
  cornice(a, x, y, w, h, 7, "#f1eee6");
  if (v === 2) {
    // persiane chiuse: tutta la finestra e' coperta (e la luce non passa)
    persiana(a, x - 4, y - 2, w / 2 + 3, h + 4, col, false);
    persiana(a, x + w / 2 - 1, y - 2, w / 2 + 5, h + 4, col, false);
  } else {
    vetro(a, x, y, w, h, v);
    c.fillStyle = "#f1eee6";
    telaio(a, x + w / 2 - 2, y, 4, h);
    telaio(a, x, y + h * 0.4, w, 4);
    // persiane aperte ai lati
    persiana(a, x - 40, y - 2, 36, h + 4, col, true);
    persiana(a, x + w + 4, y - 2, 36, h + 4, col, true);
  }
  davanzale(a, x, w, y + h + 6);
  if (v === 0 || v === 3) {
    // fioriera con gerani
    c.fillStyle = "#6b4a32";
    c.fillRect(x - 4, y + h + 14, w + 8, 14);
    rialzo(a, x - 4, y + h + 6, w + 8, 22, 214, 215);
    for (let i = 0; i < 26; i++) {
      c.fillStyle = rnd() < 0.5 ? "#c8283a" : (rnd() < 0.5 ? "#d9566c" : "#3f7a3a");
      c.beginPath();
      c.arc(x + rnd() * (w + 8), y + h + 14 - rnd() * 8, 4 + rnd() * 4, 0, Math.PI * 2);
      c.fill();
    }
  }
}

// 2) Palazzina semplice: finestra con avvolgibile
function disegnaFinestre(a, v) {
  intonaco(a, 0.8, 6);
  const c = a.d;
  const x = 84, y = 70, w = 88, h = 118;
  c.fillStyle = "#d8d4ca";
  c.fillRect(x - 10, y - 30, w + 20, 26);   // cassonetto dell'avvolgibile
  rialzo(a, x - 10, y - 30, w + 20, 26, 150, 190);
  cornice(a, x, y, w, h, 5, "#c9c5bb");
  vetro(a, x, y, w, h, v);
  c.fillStyle = "#c9c5bb";
  telaio(a, x + w / 2 - 2, y, 4, h);
  if (v === 2) {
    // avvolgibile abbassato per meta'
    c.fillStyle = "#9aa0a2";
    c.fillRect(x, y, w, h * 0.55);
    c.fillStyle = "rgba(0,0,0,0.2)";
    rialzo(a, x, y, w, h * 0.55, 92, 130);
    for (let yy = y + 3; yy < y + h * 0.55; yy += 6) { c.fillRect(x, yy, w, 1.6); rialzo(a, x, yy, w, 1.6, 82); }
    a.e.fillStyle = "#000";
    a.e.fillRect(x, y, w, h * 0.55);
  }
  davanzale(a, x, w, y + h + 4);
}

// 3) Edificio moderno: finestra larga, balcone con parapetto, tenda da sole
function disegnaModerno(a, v) {
  intonaco(a, 0.5, 4);
  const c = a.d;
  const x = 40, y = 52, w = 176, h = 118;
  cornice(a, x, y, w, h, 4, "#9a9d9e");
  vetro(a, x, y, w, h, v, { chiaro: "#a8bccd" });
  c.fillStyle = "#8f9395";
  telaio(a, x + w / 3 - 2, y, 4, h);
  telaio(a, x + (2 * w) / 3 - 2, y, 4, h);
  // soletta del balcone e parapetto
  c.fillStyle = "#c9c9c4";
  c.fillRect(0, y + h + 6, T, 22);
  rialzo(a, 0, y + h + 6, T, 22, 236, 215);
  c.fillStyle = "rgba(40,40,40,0.4)";
  c.fillRect(0, y + h + 28, T, 6);
  c.fillStyle = "rgba(70,78,84,0.8)";
  c.fillRect(0, y + h + 34, T, 0.1);
  if (v === 1) {
    // tenda da sole a righe
    for (let i = 0; i < 11; i++) {
      c.fillStyle = i % 2 ? "#f2efe6" : "#c4503a";
      c.fillRect(x - 6 + i * ((w + 12) / 11), y - 28, (w + 12) / 11 + 0.5, 34);
    }
    for (let k = 0; k < 34; k++) rialzo(a, x - 6, y - 28 + k, w + 12, 1, 140 + k * 3, 225);
    a.e.fillStyle = "#000";
    a.e.fillRect(x, y, w, 8);
  }
  if (v === 3) {
    // tapparelle a lamelle sollevate a meta'
    c.fillStyle = "#cfd2d3";
    c.fillRect(x, y, w, h * 0.4);
    c.fillStyle = "rgba(0,0,0,0.18)";
    rialzo(a, x, y, w, h * 0.4, 92, 120);
    for (let yy = y + 2; yy < y + h * 0.4; yy += 5) { c.fillRect(x, yy, w, 1.2); rialzo(a, x, yy, w, 1.2, 82); }
    a.e.fillStyle = "#000";
    a.e.fillRect(x, y, w, h * 0.4);
  }
}

// 4) Palazzo storico: finestra alta con arco in pietra, cornicione, bugnato agli angoli
function disegnaStorico(a, v) {
  intonaco(a, 1.2, 10);
  const c = a.d;
  const x = 98, y = 62, w = 60, h = 134;
  // bugnato (pietra agli angoli) sui bordi della campata
  c.fillStyle = "rgba(200,190,170,0.55)";
  for (let yy = 0; yy < T; yy += 34) {
    c.fillRect(0, yy, 14, 30);
    c.fillRect(T - 14, yy + 17, 14, 30);
    rialzo(a, 0, yy, 14, 30, 146);
    rialzo(a, T - 14, yy + 17, 14, 30, 146);
  }
  // fascia marcapiano
  c.fillStyle = "#e6dfcf";
  c.fillRect(0, 12, T, 12);
  rialzo(a, 0, 12, T, 12, 178);
  rialzo(a, 0, 9, T, 3, 160);
  c.fillStyle = "rgba(0,0,0,0.2)";
  c.fillRect(0, 24, T, 3);
  // arco e cornice in pietra
  c.fillStyle = "#dcd4c2";
  a.h.fillStyle = alt(156);
  for (const k of [c, a.h]) {
    k.beginPath();
    k.moveTo(x - 10, y + h + 4);
    k.lineTo(x - 10, y + 24);
    k.arc(x + w / 2, y + 24, w / 2 + 10, Math.PI, 0);
    k.lineTo(x + w + 10, y + h + 4);
    k.fill();
  }
  c.fillStyle = "#222a31";
  c.beginPath();
  c.moveTo(x, y + h);
  c.lineTo(x, y + 24);
  c.arc(x + w / 2, y + 24, w / 2, Math.PI, 0);
  c.lineTo(x + w, y + h);
  c.fill();
  // vetro nella forma ad arco (clip)
  c.save();
  c.beginPath();
  c.moveTo(x, y + h);
  c.lineTo(x, y + 24);
  c.arc(x + w / 2, y + 24, w / 2, Math.PI, 0);
  c.lineTo(x + w, y + h);
  c.clip();
  a.e.save();
  a.e.beginPath();
  a.e.moveTo(x, y + h);
  a.e.lineTo(x, y + 24);
  a.e.arc(x + w / 2, y + 24, w / 2, Math.PI, 0);
  a.e.lineTo(x + w, y + h);
  a.e.clip();
  a.r.save();
  a.r.beginPath();
  a.r.rect(x, y - 10, w, h + 10);
  a.r.clip();
  a.h.save();
  a.h.beginPath();
  a.h.moveTo(x, y + h);
  a.h.lineTo(x, y + 24);
  a.h.arc(x + w / 2, y + 24, w / 2, Math.PI, 0);
  a.h.lineTo(x + w, y + h);
  a.h.clip();
  if (v === 2) {
    persiana(a, x, y - 8, w / 2, h + 8, "#6b4a32", false);
    persiana(a, x + w / 2, y - 8, w / 2, h + 8, "#6b4a32", false);
  } else {
    vetro(a, x, y - 8, w, h + 8, v);
    c.fillStyle = "#e6dfcf";
    telaio(a, x + w / 2 - 2, y - 8, 4, h + 8);
    telaio(a, x, y + 50, w, 3);
  }
  a.h.restore();
  a.r.restore();
  a.e.restore();
  c.restore();
  // ringhiera in ferro battuto davanti
  if (v !== 3) {
    c.strokeStyle = "#1f2326";
    c.lineWidth = 2;
    for (let i = 0; i <= 8; i++) {
      c.beginPath();
      c.moveTo(x - 8 + i * ((w + 16) / 8), y + h - 40);
      c.lineTo(x - 8 + i * ((w + 16) / 8), y + h + 2);
      c.stroke();
      rialzo(a, x - 9 + i * ((w + 16) / 8), y + h - 40, 2, 42, 170, 120);
    }
    c.beginPath();
    c.moveTo(x - 8, y + h - 40);
    c.lineTo(x + w + 8, y + h - 40);
    c.stroke();
  }
  davanzale(a, x - 8, w + 16, y + h + 4);
}

// 5) Casa di pietra (rustico, nuclei in granito come a Ponte Brolla): sassi irregolari, finestra piccola
function disegnaPietra(a, v) {
  const c = a.d;
  c.fillStyle = "#c9c3b8";
  c.fillRect(0, 0, T, T);
  rialzo(a, 0, 0, T, T, 96);
  for (let riga = 0; riga < 8; riga++) {
    let x = -rnd() * 30;
    const y = riga * 32;
    while (x < T) {
      const w = 28 + rnd() * 40;
      const t = 0.82 + rnd() * 0.3;
      c.fillStyle = "rgb(" + Math.floor(168 * t) + "," + Math.floor(160 * t) + "," + Math.floor(150 * t) + ")";
      c.fillRect(x + 1.5, y + 1.5, w - 3, 29);
      c.fillStyle = "rgba(255,255,255,0.08)";
      c.fillRect(x + 1.5, y + 1.5, w - 3, 3);
      c.fillStyle = "rgba(0,0,0,0.12)";
      c.fillRect(x + 1.5, y + 27, w - 3, 3);
      sasso(a.h, x + 1.5, y + 1.5, w - 3, 29, 118 + (t - 0.82) * 85);
      x += w;
    }
  }
  a.r.fillStyle = "rgb(0,250,0)";
  a.r.fillRect(0, 0, T, T);
  const x = 100, y = 78, w = 56, h = 84;
  c.fillStyle = "#8d877b";
  rialzo(a, x - 12, y - 14, w + 24, h + 26, 150, 215);
  c.fillRect(x - 12, y - 14, w + 24, 14);        // architrave in granito
  c.fillRect(x - 12, y + h, w + 24, 12);
  c.fillRect(x - 12, y - 14, 12, h + 26);
  c.fillRect(x + w, y - 14, 12, h + 26);
  if (v === 2) {
    persiana(a, x, y, w, h, "#6b4a32", false);
  } else {
    vetro(a, x, y, w, h, v);
    c.fillStyle = "#4a3a2c";
    telaio(a, x + w / 2 - 2, y, 4, h);
    telaio(a, x, y + h * 0.45, w, 4);
    if (v !== 1) persiana(a, x - 30, y, 26, h, "#6b4a32", true);
    if (v !== 1) persiana(a, x + w + 4, y, 26, h, "#6b4a32", true);
  }
}

// Un sasso nella tela dell'altezza: bordo arrotondato e cima quasi piana
function sasso(h, x, y, w, k, quota) {
  const passi = Math.max(1, Math.min(4, Math.floor(Math.min(w, k) / 3)));
  for (let i = 0; i < passi; i++) {
    h.fillStyle = alt(Math.round(quota - 26 * Math.pow(1 - (i + 1) / passi, 2)));
    h.fillRect(x + i, y + i, w - 2 * i, k - 2 * i);
  }
}

// Muratura di sasso a vista (gneiss della Verzasca): corsi irregolari di pietre grigie con fughe scure.
// Disegna nel rettangolo (0, 0, largo, alto) del contesto "c"; "grana" = quanto sono grandi i sassi.
function muraturaDiSasso(c, largo, alto, grana, rilievo) {
  if (rilievo) { rilievo.fillStyle = alt(92); rilievo.fillRect(0, 0, largo, alto); }
  c.fillStyle = "#6f6a61";      // malta e ombre tra i sassi
  c.fillRect(0, 0, largo, alto);
  let y = 0;
  while (y < alto) {
    const h = (9 + rnd() * 13) * grana;
    let x = -rnd() * 30 * grana;
    while (x < largo) {
      const w = (14 + rnd() * 36) * grana * (h > 16 * grana ? 1.25 : 1);
      const g = 138 + rnd() * 40;
      const sorte = rnd();
      let rr = g + 6, gg = g + 1, bb = g - 9;                      // grigio caldo (gneiss al sole)
      if (sorte < 0.24) { rr = g + 16; gg = g + 4; bb = g - 20; }  // ossidato, color ruggine chiaro
      else if (sorte < 0.36) { rr = g * 0.82; gg = g * 0.81; bb = g * 0.79; }   // scuro
      else if (sorte < 0.43) { rr = g + 24; gg = g + 22; bb = g + 14; }         // chiaro (quarzo)
      const sx = 0.8 + rnd() * 1.3, sy = 0.8 + rnd() * 1.2;
      c.fillStyle = "rgb(" + Math.floor(rr) + "," + Math.floor(gg) + "," + Math.floor(bb) + ")";
      c.fillRect(x + sx, y + sy, w - sx - 0.6, h - sy - 0.6);
      if (rilievo) sasso(rilievo, x + sx, y + sy, w - sx - 0.6, h - sy - 0.6, 116 + (g - 138) * 0.8);   // (il disegno del colore non cambia)
      c.fillStyle = "rgba(255,255,255,0.1)";
      c.fillRect(x + sx, y + sy, w - sx - 1, 1.6);
      c.fillStyle = "rgba(0,0,0,0.13)";
      c.fillRect(x + sx, y + h - 3, w - sx - 1, 2);
      // venature dello gneiss: righe sottili orizzontali
      if (rnd() < 0.5) {
        c.fillStyle = "rgba(60,55,50,0.12)";
        c.fillRect(x + sx + 2, y + sy + (h - sy) * (0.3 + rnd() * 0.4), w - sx - 5, 1);
      }
      x += w;
    }
    y += h;
  }
  // licheni e colature
  for (let i = 0; i < 26; i++) {
    c.fillStyle = rnd() < 0.5 ? "rgba(150,150,110," + (0.05 + rnd() * 0.08) + ")" : "rgba(30,30,30," + (0.04 + rnd() * 0.07) + ")";
    c.fillRect(rnd() * largo, rnd() * alto, 6 + rnd() * 26, 4 + rnd() * 18);
  }
}

// 5b) Rustico della Valle Verzasca: muro di sasso a vista con poche aperture piccole. Una campata = 3 m x 2.6 m.
//     Varianti: finestrella con architrave di granito, muro cieco, finestra con le ante di legno chiuse, feritoia del fienile.
function disegnaRustico(a, v) {
  const c = a.d;
  muraturaDiSasso(c, T, T, 1, a.h);
  a.r.fillStyle = "rgb(0,250,0)";
  a.r.fillRect(0, 0, T, T);
  if (v === 1) return;                       // muro cieco
  const legno = "#5b4330";
  if (v === 3) {
    // feritoia / apertura del fienile: buia, con architrave
    const x = 108, y = 96, w = 40, h = 58;
    c.fillStyle = "#9a958b";
    c.fillRect(x - 12, y - 13, w + 24, 13);
    rialzo(a, x - 12, y - 13, w + 24, 13, 150);
    rialzo(a, x, y, w, h, 8);
    c.fillStyle = "#1c1a18";
    c.fillRect(x, y, w, h);
    c.fillStyle = "rgba(0,0,0,0.3)";
    c.fillRect(x - 12, y, w + 24, 3);
    return;
  }
  const x = 98, y = 82, w = 60, h = 78;
  // architrave, stipiti e davanzale di granito
  c.fillStyle = "#a39e94";
  rialzo(a, x - 15, y - 15, w + 30, 15, 156);
  rialzo(a, x - 12, y + h, w + 24, 10, 176);
  rialzo(a, x - 9, y, w + 18, h, 146);
  c.fillRect(x - 15, y - 15, w + 30, 15);
  c.fillRect(x - 12, y + h, w + 24, 10);
  c.fillStyle = "#8f8a80";
  c.fillRect(x - 9, y, 9, h);
  c.fillRect(x + w, y, 9, h);
  c.fillStyle = "rgba(0,0,0,0.28)";
  c.fillRect(x - 15, y, w + 30, 3);
  c.fillRect(x - 12, y + h + 10, w + 24, 3);
  if (v === 2) {
    // ante di legno chiuse
    c.fillStyle = legno;
    c.fillRect(x, y, w, h);
    c.fillStyle = "rgba(0,0,0,0.3)";
    for (let xx = x + 9; xx < x + w; xx += 10) c.fillRect(xx, y, 1.5, h);
    c.fillRect(x + w / 2 - 1, y, 2.5, h);
    c.fillStyle = "rgba(0,0,0,0.35)";
    c.fillRect(x, y + 12, w, 4);
    c.fillRect(x, y + h - 16, w, 4);
    rialzo(a, x, y, w, h, 100, 205);
    for (let xx = x + 9; xx < x + w; xx += 10) rialzo(a, xx, y, 1.5, h, 90);
    rialzo(a, x, y + 12, w, 4, 110);
    rialzo(a, x, y + h - 16, w, 4, 110);
    return;
  }
  vetro(a, x, y, w, h, 0, { senzaTende: true });
  c.fillStyle = legno;                        // telaio e croce di legno
  telaio(a, x, y, w, 4);
  telaio(a, x, y + h - 4, w, 4);
  telaio(a, x, y, 4, h);
  telaio(a, x + w - 4, y, 4, h);
  telaio(a, x + w / 2 - 2, y, 4, h);
  telaio(a, x, y + h * 0.48, w, 3);
}


// 6) Uffici / hotel: facciata a vetri continua con fasce, montanti e parapetti
function disegnaUffici(a, v) {
  const c = a.d;
  c.fillStyle = "#cfd4d8";
  c.fillRect(0, 0, T, T);
  const colori = [["#7fa0b8", "#2f4558"], ["#86a89a", "#2f4a42"], ["#9aa6b4", "#38424f"], ["#8aa2b0", "#2a3c48"]];
  const [alto, basso] = colori[v];
  const g = c.createLinearGradient(0, 20, 0, 200);
  g.addColorStop(0, alto);
  g.addColorStop(0.55, basso);
  g.addColorStop(1, "#1d2a34");
  c.fillStyle = g;
  c.fillRect(0, 20, T, 190);
  rialzo(a, 0, 0, T, T, MURO, 120);
  rialzo(a, 0, 20, T, 190, 104, 30);
  // riflessi diagonali
  c.fillStyle = "rgba(255,255,255,0.1)";
  c.beginPath();
  c.moveTo(30, 20);
  c.lineTo(100, 20);
  c.lineTo(40, 210);
  c.lineTo(-20, 210);
  c.fill();
  // montanti
  c.fillStyle = "#b5bbc0";
  for (const x of [0, 85, 170, 252]) { c.fillRect(x, 0, 4, T); rialzo(a, x, 0, 4, T, 140, 90); }
  c.fillRect(0, 20, T, 4);
  c.fillRect(0, 206, T, 5);
  rialzo(a, 0, 20, T, 4, 140, 90);
  rialzo(a, 0, 206, T, 5, 140, 90);
  // fascia (parapetto pieno) in basso
  c.fillStyle = "#a9afb4";
  c.fillRect(0, 211, T, 45);
  const e = a.e;
  for (let i = 0; i < 3; i++) {
    if ((v + i) % 3 === 0) continue;   // alcune campate spente
    e.fillStyle = i === 1 ? "#cfe0ff" : "#fff0cc";
    e.fillRect(i * 85 + 6, 28, 78, 176);
  }
}

// 7) Capannone: lamiera con nervature, fascia di finestre alte, porta
function disegnaCapannone(a, v) {
  const c = a.d;
  c.fillStyle = "#e4e6e6";
  c.fillRect(0, 0, T, T);
  for (let x = 0; x < T; x += 16) {
    c.fillStyle = "rgba(0,0,0,0.10)";
    c.fillRect(x, 0, 2, T);
    c.fillStyle = "rgba(255,255,255,0.35)";
    c.fillRect(x + 2, 0, 2, T);
  }
  // sporco in basso
  const g = c.createLinearGradient(0, T * 0.65, 0, T);
  g.addColorStop(0, "rgba(70,65,60,0)");
  g.addColorStop(1, "rgba(70,65,60,0.3)");
  c.fillStyle = g;
  c.fillRect(0, T * 0.65, T, T * 0.35);
  a.r.fillStyle = "rgb(0,125,0)";
  a.r.fillRect(0, 0, T, T);
  for (let x = 0; x < T; x += 16) {            // greca: pieno, fianco, vuoto, fianco
    rialzo(a, x, 0, 16, T, 128);
    rialzo(a, x + 1, 0, 6, T, 114);
    rialzo(a, x + 2, 0, 4, T, 104);
  }
  // fascia di finestre
  vetro(a, 0, 54, T, 40, v, { senzaTende: true, chiaro: "#a9bccb" });
  c.fillStyle = "#cdd0d2";
  for (let x = 0; x < T; x += 64) telaio(a, x, 54, 4, 40);
  if (v === 0) {
    // portone
    c.fillStyle = "#6b7378";
    c.fillRect(70, 130, 116, 126);
    c.fillStyle = "rgba(255,255,255,0.15)";
    for (let y = 134; y < 252; y += 10) c.fillRect(72, y, 112, 2);
    rialzo(a, 70, 130, 116, 126, 98, 130);
    for (let y = 134; y < 252; y += 10) rialzo(a, 72, y, 112, 2, 108);
  }
  if (v === 3) {
    c.fillStyle = "#d0d3d4";
    c.fillRect(0, 106, T, 8);   // fascia di rinforzo
    rialzo(a, 0, 106, T, 8, 142);
  }
}

// 8) Negozio (piano terra): insegna, grande vetrina illuminata, porta, tenda
function disegnaNegozio(a, v) {
  const c = a.d;
  intonaco(a, 1, 4);
  const insegne = ["#2d4a3a", "#7a2a34", "#233a5a", "#2a2a2e"];
  c.fillStyle = insegne[v];
  c.fillRect(0, 0, T, 52);
  c.fillStyle = "rgba(255,255,255,0.78)";
  c.fillRect(30, 18, 120 + (v * 18) % 60, 12);   // scritta
  c.fillRect(30, 34, 70, 5);
  rialzo(a, 0, 0, T, 52, 166, 105);
  rialzo(a, 30, 18, 120 + (v * 18) % 60, 12, 178);
  rialzo(a, 30, 34, 70, 5, 178);
  a.e.fillStyle = "rgba(255,230,180,0.55)";
  a.e.fillRect(30, 18, 120 + (v * 18) % 60, 12);
  // vetrina e porta
  const x = 14, y = 64, w = v === 3 ? 150 : 228, h = 168;
  c.fillStyle = "#44484b";
  c.fillRect(x - 5, y - 5, w + 10, h + 8);
  rialzo(a, x - 5, y - 5, w + 10, h + 8, 122, 95);
  vetro(a, x, y, w, h, 0, { chiaro: "#b4c4d0", senzaTende: true });
  // merce / interno
  const e = a.e;
  e.fillStyle = "rgba(255,240,205,0.35)";
  e.fillRect(x, y + h * 0.5, w, h * 0.5);
  c.fillStyle = "rgba(40,30,25,0.35)";
  for (let i = 0; i < 5; i++) c.fillRect(x + 10 + i * (w / 5), y + 70 + rnd() * 40, 22, 48);
  c.fillStyle = "#44484b";
  for (let i = 1; i < (v === 3 ? 3 : 4); i++) telaio(a, x + (w / (v === 3 ? 3 : 4)) * i - 2, y, 4, h);
  if (v === 3) {
    // porta a vetri a destra
    c.fillStyle = "#44484b";
    c.fillRect(176, 70, 64, 172);
    rialzo(a, 176, 70, 64, 172, 122, 95);
    vetro(a, 182, 76, 52, 160, 0, { senzaTende: true });
  }
  if (v === 1 || v === 2) {
    // tenda a righe sopra la vetrina
    for (let i = 0; i < 12; i++) {
      c.fillStyle = i % 2 ? "#f4efe2" : (v === 1 ? "#b8342d" : "#2b6a4a");
      c.fillRect(i * 22, 52, 22.4, 30);
    }
    c.fillStyle = "rgba(0,0,0,0.25)";
    c.fillRect(0, 82, T, 5);
    for (let k = 0; k < 30; k++) rialzo(a, 0, 52 + k, T, 1, 168 + k * 2.6, 225);
    a.e.fillStyle = "#000";
    a.e.fillRect(0, 52, T, 32);
  }
}

// --- Tetti ----------------------------------------------------------------------------------------
// Ogni tetto ha il colore e l'altezza: [tela del colore, tela dell'altezza]
function telaAlta(l, quota) {
  const c = tela(l, l), h = c.getContext("2d");
  h.fillStyle = alt(quota);
  h.fillRect(0, 0, l, l);
  return [c, h];
}
function texTegole() {
  const c = tela(256, 256);
  const g = c.getContext("2d");
  const [ch, h] = telaAlta(256, 20);
  g.fillStyle = "#9a5238";
  g.fillRect(0, 0, 256, 256);
  for (let y = 0; y < 256; y += 24) {
    for (let x = (y / 24) % 2 === 0 ? 0 : 14; x < 256 + 28; x += 28) {
      const t = 0.82 + rnd() * 0.32;
      const gr = g.createLinearGradient(x - 14, 0, x + 14, 0);
      gr.addColorStop(0, "rgb(" + Math.floor(112 * t) + "," + Math.floor(58 * t) + "," + Math.floor(40 * t) + ")");
      gr.addColorStop(0.5, "rgb(" + Math.floor(190 * t) + "," + Math.floor(108 * t) + "," + Math.floor(74 * t) + ")");
      gr.addColorStop(1, "rgb(" + Math.floor(112 * t) + "," + Math.floor(58 * t) + "," + Math.floor(40 * t) + ")");
      g.fillStyle = gr;
      g.fillRect(x - 13, y + 1, 26, 23);
      g.fillStyle = "rgba(0,0,0,0.28)";
      g.fillRect(x - 13, y + 19, 26, 4);
      // coppo: mezzo tubo, che si alza verso il bordo basso (dove copre la fila di sotto)
      for (let k = -13; k < 13; k++) {
        const tondo = Math.sqrt(Math.max(0, 1 - (k / 13.5) * (k / 13.5))), sopra = h.createLinearGradient(0, y, 0, y + 24);
        sopra.addColorStop(0, alt(Math.round(26 + tondo * 120)));
        sopra.addColorStop(0.86, alt(Math.round(66 + tondo * 165)));
        sopra.addColorStop(1, alt(18));
        h.fillStyle = sopra;
        h.fillRect(x + k, y, 1, 24);
      }
    }
  }
  // muschio e sporco
  for (let i = 0; i < 40; i++) {
    g.fillStyle = "rgba(60,80,40," + rnd() * 0.12 + ")";
    g.fillRect(rnd() * 256, rnd() * 256, 6 + rnd() * 20, 4 + rnd() * 10);
  }
  return [c, ch];
}
function texPiatto() {
  const c = tela(128, 128);
  const g = c.getContext("2d");
  g.fillStyle = "#a9a9a6";
  g.fillRect(0, 0, 128, 128);
  for (let i = 0; i < 1500; i++) {
    const v = 120 + Math.floor(rnd() * 90);
    g.fillStyle = "rgb(" + v + "," + v + "," + (v - 4) + ")";
    g.fillRect(rnd() * 128, rnd() * 128, 1 + rnd() * 2, 1 + rnd() * 2);
  }
  return [c, null];
}
function texLamiera() {
  const c = tela(128, 128);
  const g = c.getContext("2d");
  g.fillStyle = "#c7ccce";
  g.fillRect(0, 0, 128, 128);
  const [ch, h] = telaAlta(128, 60);
  for (let x = 0; x < 128; x += 16) {
    for (let k = 0; k < 6; k++) { h.fillStyle = alt([110, 200, 230, 230, 200, 110][k]); h.fillRect(x + k, 0, 1, 128); }   // nervatura
    g.fillStyle = "rgba(0,0,0,0.14)";
    g.fillRect(x, 0, 3, 128);
    g.fillStyle = "rgba(255,255,255,0.35)";
    g.fillRect(x + 3, 0, 3, 128);
  }
  for (let i = 0; i < 300; i++) {
    g.fillStyle = "rgba(90,90,80," + rnd() * 0.1 + ")";
    g.fillRect(rnd() * 128, rnd() * 128, 2 + rnd() * 6, 2);
  }
  return [c, ch];
}
function texArdesia() {
  // piode: lastre di gneiss dei tetti delle valli, posate a corsi irregolari (la texture copre 2 m di falda)
  const c = tela(256, 256);
  const g = c.getContext("2d");
  g.fillStyle = "#3f3e3d";
  g.fillRect(0, 0, 256, 256);
  const [ch, hh] = telaAlta(256, 10);
  let y = 0;
  while (y < 256) {
    const h = Math.min(24 + rnd() * 12, 256 - y);
    let x = -rnd() * 40;
    while (x < 256) {
      const w = 26 + rnd() * 44;
      const t = 0.78 + rnd() * 0.42;
      const caldo = rnd() < 0.2 ? 8 : 0;
      g.fillStyle = "rgb(" + Math.floor((98 + caldo) * t) + "," + Math.floor(96 * t) + "," + Math.floor((95 - caldo) * t) + ")";
      g.fillRect(x + 1, y + 1, w - 2, h - 1);
      g.fillStyle = "rgba(255,255,255,0.1)";
      g.fillRect(x + 1, y + 1, w - 2, 2);
      g.fillStyle = "rgba(0,0,0,0.34)";       // ombra della lastra di sopra
      g.fillRect(x + 1, y + h - 5, w - 2, 5);
      const su = hh.createLinearGradient(0, y, 0, y + h);      // la lastra sale verso il bordo basso, poi c'e' lo scalino
      su.addColorStop(0, alt(Math.round(46 * t)));
      su.addColorStop(0.9, alt(Math.min(255, Math.round(185 * t))));
      su.addColorStop(1, alt(Math.min(255, Math.round(175 * t))));
      hh.fillStyle = su;
      hh.fillRect(x + 1, y + 1, w - 2, h - 1);
      x += w;
    }
    y += h;
  }
  for (let i = 0; i < 46; i++) {              // licheni
    g.fillStyle = rnd() < 0.6 ? "rgba(150,150,105," + (0.05 + rnd() * 0.1) + ")" : "rgba(200,200,195," + (0.04 + rnd() * 0.06) + ")";
    g.fillRect(rnd() * 256, rnd() * 256, 5 + rnd() * 22, 3 + rnd() * 10);
  }
  return [c, ch];
}
function texSasso() {
  // muro di sasso senza aperture (timpani, ruderi, comignoli, muri di sostegno): la texture copre 2.4 m
  const c = tela(256, 256);
  const [ch, h] = telaAlta(256, 92);
  muraturaDiSasso(c.getContext("2d"), 256, 256, 1.15, h);
  return [c, ch];
}

function struttura(canvas, anisotropia, colore) {
  const t = new THREE.CanvasTexture(canvas);
  t.wrapS = THREE.RepeatWrapping;
  t.wrapT = THREE.RepeatWrapping;
  t.anisotropy = anisotropia;
  t.generateMipmaps = true;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.colorSpace = colore ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  return t;
}

// Variante (0-3) della campata: la stessa scelta nello shader (VARIANTE_GLSL) e qui, per il rilievo vero (grafica/edifici_facciate.js).
// E' un calcolo a numeri interi: il seno dei numeri a caso di prima non e' uguale su tutte le schede video e i davanzali
// non avrebbero combaciato. sInt = floor(seme * 10 + 0.5). In Bassa (senza rilievo) resta la scelta di prima.
export function varianteCampata(bx, by, sInt) {
  let h = Math.imul(bx, 73856093) ^ Math.imul(by, 19349663) ^ Math.imul(sInt, 83492791);
  h ^= h >>> 13;
  h = Math.imul(h, 1274126177);
  return (h ^ (h >>> 16)) & 3;
}
// Fin dove (metri) le ringhierine delle finestre storiche sono vere (grafica/edifici_rilievo.js; 0 = nessuna): li' le bacchette dipinte
// non si leggono, perche' con la parallasse si vedevano ondulate dietro quelle vere. Ogni bacchetta (2 punti ogni 9,5 della tela, vedi
// disegnaStorico) si copre con quello che ha accanto; colore, luce e rilievo leggono tutti lo stesso punto spostato.
export const ringhiereVere = { value: 0 };
const SENZA_BACCHETTE = `
        uniform float uRingF;
        vec2 senzaF(vec2 p) {
          vec2 q = vec2(0.03 + p.x * 0.94, 0.97 - p.y * 0.94) * 256.0;
          if (varF > 2.5 || q.y < 153.0 || q.y > 200.0 || q.x < 86.0 || q.x > 170.0 || length(vViewPosition) > uRingF * 0.9) return p;
          float d = (fract((q.x - 90.0) / 9.5 + 0.5) - 0.5) * 9.5;
          if (abs(d) < 2.4) q.x += (d < 0.0 ? -2.4 : 2.4) - d;
          if (abs(q.y - 156.0) < 2.6) q.y = 153.2;
          return vec2((q.x / 256.0 - 0.03) / 0.94, (0.97 - q.y / 256.0) / 0.94);
        }`;
const VARIANTE_GLSL = `
        float varianteF(vec2 b, float s) {
          uint h = (uint(int(b.x)) * 73856093u) ^ (uint(int(b.y)) * 19349663u) ^ (uint(int(s)) * 83492791u);
          h ^= h >> 13u;
          h *= 1274126177u;
          return float((h ^ (h >> 16u)) & 3u);
        }`;

// --- Programma (shader) che sceglie variante e luce di ogni campata ------------------------------
// Dalla qualita' Media la mappa della ruvidita' diventa quella PBR (normale XY, ruvidita', altezza). Da vicino, in Alta:
// parallasse (il vetro sta 11 cm dentro il muro), ombra del vano calcolata verso il sole, intonaco con la sua grana.
function modificaFacciata(materiale, atlante, notte, probabilitaLuce, ambiente, strato, vetrina, storico) {
  const pulita = function (p) { return storico ? "senzaF(" + p + ")" : p; };
  rendiPBR(materiale, {
    nome: "facciata" + strato, proiezione: "pareti", macchie: 0.2, colature: 0.3, distanza: 75,
    testa: `
      uniform vec3 uSoleF;
      float vetroF = 0.0;
      float ombraF = 1.0;
      vec2 pianoF(vec2 bay) { vec2 p = ${pulita("fract(bay + 0.0005)")}; return vec2((varF + 0.03 + p.x * 0.94) * 0.25, 0.03 + p.y * 0.94); }`,
    codice: function (livello) {
      const s = INDICE_STRATO[strato];
      return `
      {
        vec4 nF4 = textureGrad(tRilievo, uvBay, gradX, gradY);
        ruvF = nF4.b;
        float lontanoF = length(vViewPosition), dettF = 1.0 - smoothstep(${livello >= 3 ? "60.0, 190.0" : "22.0, 55.0"}, lontanoF);
        vetroF = 1.0 - smoothstep(0.16, 0.42, nF4.b);
        pbrH = nF4.a;
        vec2 dxF = dFdx(vBay) * 3.0, dyF = dFdy(vBay) * 3.0;       // metri lungo il muro
        vec2 g = pbrPend(nF4) * dettF;
        // ogni vetro e' montato un po' storto: il riflesso cambia da una finestra all'altra
        g += (vec2(h21(bayId * 3.1 + vSeme), h21(bayId * 5.7 + vSeme)) - 0.5) * 0.035 * vetroF;
        pbrDH += vec2(dot(g, dxF), dot(g, dyF));
        // occlusione: quanto il punto sta sotto la media di quello che ha attorno
        float attornoF = dettF > 0.0 ? textureLod(tRilievo, uvBay, 4.0).a : nF4.a;
        pbrAO = 1.0 - clamp((attornoF - nF4.a) * 1.7, 0.0, 0.62) * dettF;
        diffuseColor.rgb *= 1.0 - vetroF * 0.45;                  // il cielo nel vetro adesso e' un riflesso vero
        if (pbrVicino > 0.004) {
          vec4 nP; vec3 cP;
          pbrLeggiUna(${s}, vBay * 1.5, nP, cP);
          float muroF = (1.0 - vetroF) * pbrVicino;
          vec2 q = pbrPend(nP) * muroF * 1.15;
          pbrDH += vec2(dot(q, dxF), dot(q, dyF));
          pbrRuv += (nP.b - uPbrMedia[${s}].a) * muroF;
          diffuseColor.rgb *= mix(vec3(1.0), pbrVar(cP, ${s}), 0.7 * muroF);
        }
        pbrRuv *= 1.0 - vetroF;
        ${livello >= 2 ? `
        float ombraVicino = 1.0 - smoothstep(${livello >= 3 ? "35.0, 75.0" : "14.0, 32.0"}, lontanoF);
        // il muro pieno (altezza 0.5) prende solo l'ombra di davanzali e persiane: la si cerca solo da molto vicino
        if (ombraVicino > 0.0 && (nF4.a < 0.48 || lontanoF < ${livello >= 3 ? "30.0" : "12.0"})) {
          // ombra del vano: si cammina verso il sole sopra la mappa dell'altezza
          vec3 nG = normalize(vPbrNor) * (gl_FrontFacing ? 1.0 : -1.0);
          float alzo = dot(uSoleF, nG);
          if (alzo > 0.02) {
            vec3 lato = pbrDx * dyF.y - pbrDy * dxF.y;               // direzione "destra" della facciata (u crescente)
            lato = normalize(lato) * sign(dxF.x * dyF.y - dyF.x * dxF.y);
            vec2 verso = vec2(dot(uSoleF, lato), uSoleF.y) / max(alzo, 0.12) * ${SPORGE.toFixed(3)} / 3.0;
            float buio = 0.0;
            for (int i = 1; i <= 3; i++) {
              float su = float(i) * 0.15;
              float hq = textureLod(tRilievo, pianoF(vBay + verso * su), 0.7).a;
              buio = max(buio, smoothstep(0.0, 0.07, hq - (nF4.a + su)));
            }
            ombraF = 1.0 - buio * 0.88 * ombraVicino;
          }
        }` : ""}
      }`;
    },
    uniformi: { uSoleF: { value: ambiente ? ambiente.direzioneLuce : new THREE.Vector3(0, 1, 0) } }
  });
  return concatena(materiale, function () { return "|facciata-v6" + (storico ? "s" : "") + (livelloPBR.valore > 0 ? strato + livelloPBR.valore : ""); }, function (shader) {
    const livello = livelloPBR.valore;
    shader.uniforms.tLuce = { value: atlante.luce };
    shader.uniforms.tRuvido = { value: atlante.ruvido };     // livello 0
    shader.uniforms.tRilievo = atlante.rilievo;              // dal livello 1 (tutte e due sempre: vedi rendiPBR)
    shader.uniforms.uLuceF = uniformeScala(vetrina ? "vetrina" : "finestra");
    if (storico) shader.uniforms.uRingF = ringhiereVere;
    shader.uniforms.uProb = { value: probabilitaLuce };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute float seme;\nvarying vec2 vBay;\nflat varying float vSeme;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvBay = uv;\nvSeme = seme;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
        uniform sampler2D tLuce;
        uniform sampler2D ${livello > 0 ? "tRilievo" : "tRuvido"};
        uniform float uLuceF;
        uniform float uProb;
        varying vec2 vBay;
        flat varying float vSeme;
        float h21(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }${livello > 0 ? VARIANTE_GLSL : ""}
        vec2 uvBay;
        vec2 gradX;
        vec2 gradY;
        vec2 bayId;
        float varF = 0.0;
        float ruvF = 0.9;${storico && livello > 0 ? SENZA_BACCHETTE : ""}`)
      .replace("#include <map_fragment>", `
        bayId = floor(vBay + 0.0005);
        vec2 fp = fract(vBay + 0.0005);
        float sInt = floor(vSeme * 10.0 + 0.5);
        float variante = ${livello > 0 ? "varianteF(bayId, sInt)" : "floor(h21(bayId + vec2(sInt * 0.37, sInt * 0.73)) * 3.999)"};
        uvBay = vec2((variante + 0.03 + fp.x * 0.94) * 0.25, 0.03 + fp.y * 0.94);
        gradX = dFdx(vBay) * vec2(0.235, 0.94);
        gradY = dFdy(vBay) * vec2(0.235, 0.94);
        varF = variante;
        ${storico && livello > 0 ? "fp = senzaF(fp);\n        uvBay = vec2((variante + 0.03 + fp.x * 0.94) * 0.25, 0.03 + fp.y * 0.94);" : ""}
        ${livello >= 2 ? `
        // parallasse: il punto visto dentro il vano scorre rispetto al bordo (due passi bastano)
        {
          float vicF = 1.0 - smoothstep(${livello >= 3 ? "22.0, 50.0" : "8.0, 20.0"}, length(vViewPosition));
          if (vicF > 0.0) {
            vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition), nG = normalize(cross(sx, sy)), r = normalize(-vViewPosition);
            vec3 rt = (r - nG * dot(r, nG)) / max(0.3, abs(dot(r, nG)));
            vec3 r1 = cross(sy, nG), r2 = cross(nG, sx); float dt = dot(sx, r1);
            vec2 passo = (dot(rt, r1) * dFdx(vBay) + dot(rt, r2) * dFdy(vBay)) / (abs(dt) > 1e-12 ? dt : 1e-12) * ${SPORGE.toFixed(3)} * vicF;
            vec2 base = fp;
            for (int i = 0; i < ${livello >= 3 ? 2 : 1}; i++) {
              float giu = 0.5 - textureGrad(tRilievo, uvBay, gradX, gradY).a;       // 0.5 = piano del muro
              fp = ${pulita("clamp(base + passo * giu, 0.0, 1.0)")};
              uvBay = vec2((variante + 0.03 + fp.x * 0.94) * 0.25, 0.03 + fp.y * 0.94);
            }
          }
        }` : ""}
        diffuseColor *= textureGrad(map, uvBay, gradX, gradY);
        // zoccolo: il piano terra e' piu' scuro in basso (polvere e schizzi di pioggia), e ogni campata ha una patina diversa
        float pianoTerra = 1.0 - step(0.5, bayId.y);
        diffuseColor.rgb *= 1.0 - pianoTerra * (1.0 - smoothstep(0.0, 0.34, fp.y)) * 0.3;
        diffuseColor.rgb *= 0.93 + 0.14 * h21(bayId * 2.3 + vec2(sInt * 0.11, 3.1));`)
      .replace("#include <roughnessmap_fragment>", `
        float roughnessFactor = roughness * ${livello > 0 ? "ruvF" : "textureGrad(tRuvido, uvBay, gradX, gradY).g"} * (255.0 / 235.0);
`)
      .replace("#include <emissivemap_fragment>", `
        if (uLuceF > 0.004) {
          float sI = floor(vSeme * 10.0 + 0.5);
          float soglia = 1.0 - uProb * (0.5 + 0.9 * fract(sI * 0.0371));
          float casoF = h21(bayId * 1.7 + vec2(sI * 0.31, 7.7));
          float acceso = step(soglia, casoF);
          vec3 luminosa = textureGrad(tLuce, uvBay, gradX, gradY).rgb;
          // ogni stanza ha la sua lampada: piu' o meno forte, piu' calda o piu' fredda
          float qualeF = fract(casoF * 57.31);
          totalEmissiveRadiance += luminosa * mix(vec3(1.0, 0.84, 0.62), vec3(0.92, 0.97, 1.0), qualeF * qualeF) * acceso * uLuceF * (0.55 + 0.45 * fract(casoF * 23.7));
        }`);
    if (livello > 0) {
      shader.fragmentShader = shader.fragmentShader
        // vetrocamera: due lastre riflettono circa il doppio di una (F0 0.08) e un velo di pulito
        .replace("#include <lights_physical_fragment>", "#include <lights_physical_fragment>\n material.specularColor = mix(material.specularColor, vec3(0.1), vetroF);")
        .replace("#include <aomap_fragment>", `#include <aomap_fragment>
          reflectedLight.directDiffuse *= ombraF;
          reflectedLight.directSpecular *= ombraF;
          reflectedLight.indirectSpecular *= 1.0 + vetroF * 1.6;`);
    }
  });
}

function creaAtlante(disegna, anisotropia) {
  const a = nuovoAtlante();
  perVariante(a, disegna);
  return {
    colore: struttura(a.dif, anisotropia, true),
    luce: struttura(a.emi, anisotropia, true),
    ruvido: struttura(a.rug, anisotropia, false),        // qualita' Bassa: solo questa
    rilievo: rilievoDi({ altezza: a.ril, ruvido: a.rug }, { metriX: LATO_TELA * VARIANTI, metriY: LATO_TELA, alto: SPORGE })
  };
}

// La muratura di sasso come texture (una sola, in comune): serve anche ai muri di sostegno e ai parapetti delle strade
let _sasso = null;
export function texturaSasso(anisotropia) {
  if (!_sasso) {
    const [colore] = texSasso();
    _sasso = struttura(colore, anisotropia || 8, true);
  }
  return _sasso;
}

// Muro di sasso con il rilievo del suo disegno (per i materiali che usano texturaSasso)
export function murodiSasso(materiale) {
  return rendiPBR(materiale, { proiezione: "pareti", macchie: 0.3, colature: 0.4, disegno: { strato: "sasso", media: [0.3, 0.275, 0.228], metriX: 2.4, metriY: 2.4, distanza: 90, parallasse: 0.04 } });
}

// Grana da vicino di ogni facciata (strati di grafica/pbr_generatori.js)
const STRATO_FACCIATA = { pietra: "granito", rustico: "granito", uffici: "metallo", capannone: "metallo", moderno: "intonaco" };

// Crea tutti i materiali di facciata e di tetto (una sola volta)
export function creaMateriali(notte, anisotropia, ambiente) {
  const tipi = {
    persiane: disegnaPersiane, finestre: disegnaFinestre, moderno: disegnaModerno, storico: disegnaStorico,
    pietra: disegnaPietra, rustico: disegnaRustico, uffici: disegnaUffici, capannone: disegnaCapannone, negozio: disegnaNegozio
  };
  const probabilita = { persiane: 0.55, finestre: 0.55, moderno: 0.62, storico: 0.5, pietra: 0.4, rustico: 0.22, uffici: 0.8, capannone: 0.35, negozio: 1.2 };
  const facciate = {};
  for (const nome of Object.keys(tipi)) {
    const atlante = creaAtlante(tipi[nome], anisotropia);
    const materiale = new THREE.MeshStandardMaterial({
      map: atlante.colore, vertexColors: true, roughness: 1, metalness: 0, side: THREE.DoubleSide, envMapIntensity: 1.0
    });
    modificaFacciata(materiale, atlante, notte, probabilita[nome], ambiente, STRATO_FACCIATA[nome] || "intonaco", nome === "negozio", nome === "storico");
    aggiungiMeteo(materiale, ambiente, { neve: 0, bagnato: 0.7 });
    facciate[nome] = materiale;
  }
  const liscio = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92, metalness: 0, side: THREE.DoubleSide });
  rendiPBR(liscio, { strato: "intonaco", proiezione: "pareti", colore: 0.7, normale: 1.1, macchie: 0.24, colature: 0.35, distanza: 60 });
  // tetti: dalla Media le foto della biblioteca (coppi, piode), che prendono il posto del disegno; una unita' di UV = 2 m di falda
  const tetto = function (disegno, base, ricetta, rilievo) {
    const [colore, altezza] = disegno();
    const m = new THREE.MeshStandardMaterial(Object.assign({ map: struttura(colore, anisotropia, true), vertexColors: true, side: THREE.DoubleSide }, base));
    if (altezza && rilievo) ricetta.disegno = Object.assign({ uniform: rilievoDi({ altezza: altezza }, rilievo), distanza: 130, ruvidaMedia: rilievo.ruvida }, rilievo);
    return rendiPBR(m, Object.assign({ proiezione: "pareti", distanza: 45 }, ricetta));
  };
  const tetti = {
    tegole: tetto(texTegole, { roughness: 0.85 }, { macchie: 0.4, disegno: { strato: "coppi", media: [0.305, 0.092, 0.048], metriX: 2, metriY: 2, distanza: 130, parallasse: 0.05 } }),
    piatto: tetto(texPiatto, { roughness: 0.95 }, { strato: "ghiaia", colore: 0.55, normale: 0.8, macchie: 0.4, ao: 0.6 }),
    lamiera: tetto(texLamiera, { roughness: 0.45, metalness: 0.5 }, { strato: "metallo", colore: 0.7, normale: 1, macchie: 0.25, ao: 0.2 }, { metriX: 2, metriY: 2, alto: 0.035, ruvida: 0.45 }),
    ardesia: tetto(texArdesia, { roughness: 0.9 }, { macchie: 0.36, disegno: { strato: "piode", media: [0.114, 0.109, 0.105], metriX: 2, metriY: 2, distanza: 130, parallasse: 0.03 } })
  };
  // muro di sasso senza finestre (stessa pietra della facciata "rustico")
  const sasso = new THREE.MeshStandardMaterial({ map: texturaSasso(anisotropia), vertexColors: true, roughness: 0.96, metalness: 0, side: THREE.DoubleSide });
  murodiSasso(sasso);
  aggiungiMeteo(sasso, ambiente, { neve: 0, bagnato: 0.7 });
  const dettagli = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.75, metalness: 0.15, side: THREE.DoubleSide });
  rendiPBR(dettagli, { strato: "metallo", proiezione: "pareti", colore: 0.6, normale: 1, ruvido: 0.7, macchie: 0.16, colature: 0.25, ao: 0.2, distanza: 45 });
  aggiungiMeteo(liscio, ambiente, { neve: 0.5, bagnato: 0.6 });
  aggiungiMeteo(dettagli, ambiente, { neve: 0.85, bagnato: 0.6 });
  for (const t of Object.values(tetti)) aggiungiMeteo(t, ambiente, { neve: 1, bagnato: 1 });
  return { facciate: facciate, liscio: liscio, sasso: sasso, tetti: tetti, dettagli: dettagli };
}
