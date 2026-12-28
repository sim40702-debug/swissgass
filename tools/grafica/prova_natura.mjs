// Pagina di prova della natura: ogni specie a tutti i livelli di dettaglio, con sole e cielo, e il conto dei triangoli.
//   node tools/grafica/prova_natura.mjs <cartella_uscita> [vista,vista|tutte] [larghezza=1200] [altezza=700]
// Viste: specie (tutte in fila, ricco), livelli (ogni specie: ricco, vicino, medio, cartellone), primo:<specie> (da vicino),
//        contro:<specie> (controluce), bosco, erba, rocce. Non serve il mondo del gioco.
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
const radice = path.resolve(import.meta.dirname, "../../anteprima");
const [uscita, viste = "tutte", larg = "1200", alt = "700"] = process.argv.slice(2);
if (!uscita) { console.error("uso: node tools/grafica/prova_natura.mjs <cartella_uscita> [viste] [larghezza] [altezza]"); process.exit(1); }
fs.mkdirSync(uscita, { recursive: true });
const TIPI = { ".html": "text/html", ".js": "text/javascript", ".webp": "image/webp" };
const PAGINA = `<!doctype html><body style="margin:0"><script type="importmap">{"imports":{"three":"./node_modules/three/build/three.module.js","three/addons/":"./node_modules/three/examples/jsm/"}}</script><script type="module" src="prova_natura_pagina.js"></script>`;
const server = http.createServer(function (q, s) {
  const u = decodeURIComponent(q.url.split("?")[0]);
  if (u === "/prova.html") { s.writeHead(200, { "Content-Type": "text/html" }); s.end(PAGINA); return; }
  const f = u === "/prova_natura_pagina.js" ? path.join(import.meta.dirname, "prova_natura_pagina.js") : path.join(radice, u);
  fs.readFile(f, function (e, d) { if (e) { s.writeHead(404); s.end(); return; } s.writeHead(200, { "Content-Type": TIPI[path.extname(f)] || "application/octet-stream" }); s.end(d); });
}).listen(0);
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const p = await browser.newPage({ viewport: { width: +larg, height: +alt } });
p.setDefaultTimeout(300000);
let errori = 0;
p.on("pageerror", function (e) { errori++; console.log("ERRORE", e.message); });
p.on("console", function (m) { if (m.type() === "error" || (m.type() === "warning" && !/GPU stall/.test(m.text()))) { if (m.type() === "error") errori++; console.log(m.type(), m.text().slice(0, 3000)); } });
await p.goto("http://localhost:" + server.address().port + "/prova.html");
await p.waitForFunction(function () { return window.__pronta; });
console.log(await p.evaluate(function () { return window.__tabella(); }));
const elenco = viste === "tutte" ? await p.evaluate(function () { return window.__viste; }) : viste.split(",");
for (const v of elenco) {
  const r = await p.evaluate(function (n) { return window.__disegna(n); }, v);
  await p.screenshot({ path: path.join(uscita, v.replace(":", "_") + ".jpg"), type: "jpeg", quality: 92 });
  console.log(v.padEnd(20), r);
}
await browser.close(); server.close();
process.exit(errori ? 1 : 0);
