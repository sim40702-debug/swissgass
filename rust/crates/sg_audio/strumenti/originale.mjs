// Fa suonare l'`audio.js` VERO della 0.18.0 dentro Chromium, senza scheda audio (OfflineAudioContext), con gli stessi
// stati usati da `examples/genera.rs`. Scrive i campioni a 32 bit in uscite/audio/sm450_originale.f32 (mono).
//
//   NODE_PATH=/opt/node-tools/node_modules node originale.mjs
import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = createRequire(import.meta.url)("playwright");
const qui = dirname(fileURLToPath(import.meta.url));
const uscite = join(qui, "../../../uscite/audio");
const stati = JSON.parse(readFileSync(join(uscite, "sm450_stati.json"), "utf8"));
// l'unica modifica: togliere le parole di modulo, per poterlo eseguire dentro una funzione
const codice = readFileSync(join(qui, "../../../../anteprima/src/audio.js"), "utf8").replace(/^export /gm, "");

const browser = await chromium.launch();
const pagina = await browser.newPage();
pagina.on("pageerror", (e) => console.error("pagina:", e.message));
const base64 = await pagina.evaluate(async ({ codice, stati }) => {
  const FC = 48000, PASSO = 768;
  // numeri a caso con seme, uguali a quelli di base.rs
  let seme = 1;
  Math.random = function () {
    seme = (seme + 0x6D2B79F5) | 0;
    let t = seme;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const fuori = new OfflineAudioContext(1, 22 * FC, FC);
  // audio.js chiama `new AudioContext()` e `resume()`: gli si dà quello fuori linea, già in moto
  const finta = { AudioContext: function () { return fuori; }, addEventListener(nome, f) { this.tasto = f; } };
  const suono = new Function("window", "localStorage",
    codice + "\nreturn { avvia, aggiornaSuono };")(finta, { getItem: () => null, setItem() {} });
  const moto = { scheda: { cilindri: 1, minimo: 1800, limitatore: 11000 }, suStrada: true, derapata: 0, caduta: 0 };
  suono.avvia();
  const passo = (n) => suono.aggiornaSuono(Object.assign(moto, stati[n]), false);
  passo(0);
  for (let n = 1; n * PASSO < 22 * FC; n++) {
    fuori.suspend((n * PASSO) / FC).then(() => { passo(n); fuori.resume(); });
  }
  const dati = new Uint8Array((await fuori.startRendering()).getChannelData(0).buffer);
  let testo = "";
  for (let i = 0; i < dati.length; i += 32768) testo += String.fromCharCode(...dati.subarray(i, i + 32768));
  return btoa(testo);
}, { codice, stati });
await browser.close();
writeFileSync(join(uscite, "sm450_originale.f32"), Buffer.from(base64, "base64"));
console.log("scritto sm450_originale.f32");
