// PBR - le texture sulla scheda video. Tutti i materiali leggono la STESSA biblioteca: due texture ad array
// (una fetta per strato) piu' un rumore di servizio, quindi si caricano una volta sola qualunque sia il numero di materiali.
//   tPbrN  normale XY + ruvidita' + altezza (RGBA8 lineare)      tPbrC  albedo (sRGB, BC1 se la scheda lo permette)
// Le calcola l'operaio in secondo piano; finche' non sono pronte ci sono segnaposto neutri da un punto (piatto, grigio medio):
// quando arrivano si cambia solo il valore dell'uniform, quindi nessun programma si ricompila.

import * as THREE from "three";
import { STRATI, LATO_STRATO } from "./pbr_generatori.js";

const N = STRATI.length;

function segnapostoArray(rgba, colore) {
  const d = new Uint8Array(4 * N);
  for (let i = 0; i < N; i++) d.set(rgba, i * 4);
  const t = new THREE.DataArrayTexture(d, 1, 1, N);
  t.colorSpace = colore ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  t.needsUpdate = true;
  return t;
}
function segnaposto(rgba) {
  const t = new THREE.DataTexture(new Uint8Array(rgba), 1, 1);
  t.needsUpdate = true;
  return t;
}
const PIATTO = [128, 128, 217, 160];

const vuotoN = segnapostoArray(PIATTO, false), vuotoC = segnapostoArray([188, 188, 188, 255], true);
export const uniformiPBR = {
  tPbrN: { value: vuotoN },
  tPbrC: { value: vuotoC },
  tPbrRumore: { value: segnaposto([128, 128, 128, 128]) },
  // albedo media (rgb) e ruvidita' media (a) di ogni strato: con i segnaposto valgono il colore del segnaposto
  uPbrMedia: { value: STRATI.map(function () { return new THREE.Vector4(0.503, 0.503, 0.503, 0.85); }) }
};

const stato = { disegnatore: null, anisotropia: 8, bc1: false, lato: 0, tutte: new Set(), inAttesa: [], avviate: false };
export function statoTexture() { return stato; }

// --- L'operaio ---------------------------------------------------------------------------------------------------
let operaio = null, rotto = false, contatore = 0;
const attese = new Map();

function avviaOperaio() {
  if (operaio || rotto) return;
  if (typeof Worker === "undefined") { rotto = true; return; }
  try {
    operaio = new Worker(new URL("./pbr_operaio.js", import.meta.url), { type: "module" });
  } catch (errore) {
    rotto = true;
    return;
  }
  operaio.onmessage = function (e) {
    if (e.data.pronto) return;
    const a = attese.get(e.data.id);
    if (!a) return;
    attese.delete(e.data.id);
    if (e.data.errore) a.no(new Error(e.data.errore)); else a.si(e.data.ris);
  };
  operaio.onerror = function (e) {
    // l'operaio non parte (file mancante o bloccato): si rifa' tutto nel filo principale
    console.warn("PBR: operaio non disponibile (" + (e.message || "errore") + "), calcolo nel filo principale");
    rotto = true;
    operaio = null;
    for (const [id, a] of attese) { attese.delete(id); eseguiQui(a.tipo, a.dati).then(a.si, a.no); }
  };
}
async function eseguiQui(tipo, dati) {
  return (await import("./pbr_operaio.js")).lavora(tipo, dati);
}
export function chiediLavoro(tipo, dati) {
  avviaOperaio();
  if (rotto) return eseguiQui(tipo, dati);
  return new Promise(function (si, no) {
    const id = ++contatore;
    attese.set(id, { si: si, no: no, tipo: tipo, dati: dati });
    operaio.postMessage({ id: id, tipo: tipo, dati: dati });
  });
}

// --- Preparazione -------------------------------------------------------------------------------------------------
export function collegaDisegnatore(disegnatore) {
  stato.disegnatore = disegnatore;
  const gl = disegnatore.getContext();
  stato.bc1 = !!(gl.getExtension("WEBGL_compressed_texture_s3tc") && gl.getExtension("WEBGL_compressed_texture_s3tc_srgb"));
}

function rifinisci(t, colore) {
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.anisotropy = stato.anisotropia;
  t.colorSpace = colore ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  t.needsUpdate = true;
  stato.tutte.add(t);
  return t;
}
export function impostaAnisotropia(v) {
  if (stato.disegnatore) v = Math.min(v, stato.disegnatore.capabilities.getMaxAnisotropy());
  if (v === stato.anisotropia) return;
  stato.anisotropia = v;
  for (const t of stato.tutte) { t.anisotropy = v; t.needsUpdate = true; }
}

// Il rumore di servizio (0.3 MB) serve in tutte le qualita': lo usa anche il fumo di particelle.js
let rumoreChiesto = false;
export function preparaRumore() {
  if (rumoreChiesto) return;
  rumoreChiesto = true;
  chiediLavoro("rumore", { lato: 256 }).then(function (r) {
    const t = new THREE.DataTexture(r.dati, 256, 256);
    t.generateMipmaps = true;
    uniformiPBR.tPbrRumore.value = rifinisci(t, false);
    stato.tutte.delete(t);        // macchie morbide: il filtro anisotropico costerebbe senza servire
    t.anisotropy = 1;
  }).catch(segnala);
}

// Avvia (una volta per lato) il calcolo della biblioteca
export function preparaBiblioteca(lato) {
  lato = lato || LATO_STRATO;
  if (stato.lato === lato) return;
  stato.lato = lato;
  if (!stato.avviate) {
    stato.avviate = true;
    for (const f of stato.inAttesa) f();
    stato.inAttesa.length = 0;
  }
  chiediLavoro("strati", { lato: lato, bc1: stato.bc1, cartella: new URL("grafica/texture/", document.baseURI).href }).then(function (r) {
    if (stato.lato !== lato) return;      // nel frattempo e' cambiata la qualita'
    for (const u of [uniformiPBR.tPbrN, uniformiPBR.tPbrC]) if (u.value !== vuotoN && u.value !== vuotoC) { stato.tutte.delete(u.value); u.value.dispose(); }
    const n = new THREE.DataArrayTexture(r.nrh, r.lato, r.lato, r.n);
    n.generateMipmaps = true;
    uniformiPBR.tPbrN.value = rifinisci(n, false);
    let c;
    if (r.mip) {
      c = new THREE.CompressedArrayTexture(r.mip, r.lato, r.lato, r.n, THREE.RGB_S3TC_DXT1_Format);
    } else {
      c = new THREE.DataArrayTexture(r.col, r.lato, r.lato, r.n);
      c.generateMipmaps = true;
    }
    uniformiPBR.tPbrC.value = rifinisci(c, true);
    r.medie.forEach(function (m, i) { uniformiPBR.uPbrMedia.value[i].set(m[0], m[1], m[2], m[3]); });
    uniformiPBR.pronta = true;
    stato.foto = r.foto;                       // quanti strati vengono dalle fotografie (gli altri sono calcolati)
    stato.msPronta = Math.round(performance.now());
  }).catch(segnala);
}
function segnala(errore) { console.warn("PBR: " + errore.message); }

// Texture del rilievo di un disegno: ritorna subito { value } (segnaposto piatto) e lo riempie quando l'operaio ha finito.
// In qualita' Bassa il lavoro aspetta: parte solo quando i materiali PBR si accendono.
//   tele: { colore: canvas } (rilievo dal disegno) oppure { altezza: canvas, ruvido: canvas } (dipinte a mano)
export function rilievoDi(tele, opzioni) {
  const u = { value: segnaposto(PIATTO) };
  const parti = function () {
    const leggi = function (c) { return c.getContext("2d").getImageData(0, 0, c.width, c.height).data; };
    const c = tele.colore || tele.altezza;
    const dati = { pixel: leggi(c), largo: c.width, alto: c.height, opzioni: opzioni };
    if (tele.ruvido) dati.ruvido = leggi(tele.ruvido);
    chiediLavoro(tele.colore ? "disegno" : "altezza", dati).then(function (r) {
      const t = new THREE.DataTexture(r.dati, c.width, c.height);
      t.generateMipmaps = true;
      rifinisci(t, false);
      if (opzioni.fermo) t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping;
      u.value.dispose();
      u.value = t;
    }).catch(segnala);
  };
  if (stato.avviate) parti(); else stato.inAttesa.push(parti);
  return u;
}

// --- Foto aeree compresse -----------------------------------------------------------------------------------------
// Una foto da 1000 x 1000 occupa 5.3 MB sulla scheda video; in BC1 0.7 MB. L'operaio la scarica, la decodifica e la comprime.
// pronta(texture) / manca(): come TextureLoader. Se la compressione non e' possibile si usa la strada di prima.
export function caricaFotoCompressa(indirizzo, caricatore, pronta, manca) {
  const comePrima = function () { caricatore.load(indirizzo, pronta, undefined, manca); };
  if (!stato.bc1 || typeof OffscreenCanvas === "undefined" || typeof createImageBitmap === "undefined") { comePrima(); return; }
  avviaOperaio();
  if (rotto) { comePrima(); return; }     // nel filo principale bloccherebbe la guida
  chiediLavoro("foto", { indirizzo: new URL(indirizzo, document.baseURI).href }).then(function (r) {
    if (r.manca) { comePrima(); return; }
    const t = new THREE.CompressedTexture(r.mip, r.largo, r.alto, THREE.RGB_S3TC_DXT1_Format);
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.colorSpace = THREE.SRGBColorSpace;
    t.needsUpdate = true;
    pronta(t);
  }).catch(comePrima);
}
