// Ambiente finto per eseguire il codice VERO della 0.18.0 dentro Node: niente finestra, niente scheda video.
// - fetch legge i file da anteprima/;
// - document/window/canvas accettano qualsiasi chiamata e non fanno niente;
// - i modelli .glb diventano gruppi vuoti (alla fisica servono solo le misure dei .json).
import fs from "node:fs";
import path from "node:path";

export const RADICE = path.resolve(import.meta.dirname, "../../../anteprima");

globalThis.fetch = async function (url) {
  const file = path.join(RADICE, String(url));
  const ok = fs.existsSync(file);
  return {
    ok,
    json: async () => JSON.parse(fs.readFileSync(file, "utf8")),
    text: async () => (ok ? fs.readFileSync(file, "utf8") : "manca " + url),
    arrayBuffer: async () => { const b = fs.readFileSync(file); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); }
  };
};

// Pennello finto: ogni metodo esiste e non fa niente; le immagini lette sono nere.
function pennello() {
  const niente = function () {};
  const sfumatura = { addColorStop: niente };
  const base = {
    getImageData: (x, y, l, a) => ({ width: l, height: a, data: new Uint8ClampedArray(l * a * 4) }),
    createImageData: (l, a) => ({ width: l, height: a, data: new Uint8ClampedArray(l * a * 4) }),
    createLinearGradient: () => sfumatura, createRadialGradient: () => sfumatura, createPattern: () => null,
    measureText: () => ({ width: 10 })
  };
  return new Proxy(base, { get: (o, n) => (n in o ? o[n] : niente), set: () => true });
}
function elemento(nome) {
  const e = {
    nodeName: String(nome).toUpperCase(), style: {}, children: [], classList: { add() {}, remove() {}, toggle() {}, contains: () => false },
    width: 1, height: 1, innerHTML: "", textContent: "",
    appendChild(f) { this.children.push(f); return f; }, removeChild() {}, remove() {}, addEventListener() {}, removeEventListener() {},
    setAttribute() {}, getAttribute: () => null, getContext(tipo) { return tipo === "2d" ? pennello() : null; }, toDataURL: () => ""
  };
  return e;
}
const elementi = new Map();
globalThis.document = {
  createElement: elemento, createElementNS: (_, n) => elemento(n), body: elemento("body"), documentElement: elemento("html"),
  addEventListener() {}, removeEventListener() {}, querySelector: () => null, querySelectorAll: () => [],
  getElementById(id) { if (!elementi.has(id)) elementi.set(id, elemento("div")); return elementi.get(id); }
};
globalThis.window = globalThis;
globalThis.self = globalThis;
globalThis.addEventListener = function () {};
globalThis.innerWidth = 1280;
globalThis.innerHeight = 720;
const memoria = new Map();
globalThis.localStorage = { getItem: (k) => memoria.get(k) ?? null, setItem: (k, v) => memoria.set(k, String(v)), removeItem: (k) => memoria.delete(k) };
globalThis.ImageData = class { constructor(d, l, a) { this.data = d; this.width = l; this.height = a; } };
// l'operaio delle texture non risponde mai: le texture non servono
globalThis.Worker = class { postMessage() {} terminate() {} addEventListener() {} };

// Numeri a caso con seme (mulberry32): lo stesso generatore sta in sg_fisica
let stato = 1;
export function semina(seme) { stato = seme >>> 0; }
// Esegue "fai" senza consumare numeri: anche three.js ne chiede (un identificativo per ogni oggetto che si crea)
export function senzaConsumare(fai) { const prima = stato; const ris = fai(); stato = prima; return ris; }
Math.random = function () {
  stato = (stato + 0x6d2b79f5) | 0;
  let t = Math.imul(stato ^ (stato >>> 15), 1 | stato);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

// Il gioco importa "three" e "three/addons/...": si risolvono da anteprima/node_modules
const daGioco = (nome) => import(path.join(RADICE, "src", nome));
export { daGioco };
