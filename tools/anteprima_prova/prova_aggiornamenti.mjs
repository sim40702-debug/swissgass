// Controllo del pulsante "Aggiorna" senza Electron: si finge la rete e si guarda cosa risponde anteprima/aggiornamenti.js.
//   node tools/anteprima_prova/prova_aggiornamenti.mjs          casi finti
//   node tools/anteprima_prova/prova_aggiornamenti.mjs --vero   in piu', GitHub vero (serve la rete)
import Module, { createRequire } from "node:module";
const richiedi = createRequire(import.meta.url), carica = Module._load;
let versione = "0.17.0", rete = null;
const opzioni = [];
Module._load = function (nome, ...resto) {
  if (nome !== "electron") return carica.call(this, nome, ...resto);
  return { app: { getVersion: () => versione }, shell: {}, net: { fetch: (u, o) => { opzioni.push(o); return rete(u, o); } } };
};
const A = richiedi("../../anteprima/aggiornamenti.js");
const computer = (p, a, portatile) => { Object.defineProperty(process, "platform", { value: p }); Object.defineProperty(process, "arch", { value: a }); if (portatile) process.env.PORTABLE_EXECUTABLE_FILE = "x"; else delete process.env.PORTABLE_EXECUTABLE_FILE; };
const risposta = (stato, corpo) => ({ ok: stato < 400, status: stato, json: async () => JSON.parse(corpo), text: async () => corpo });
const TUTTI = ["Mac-arm64.dmg", "Mac-x64.dmg", "Windows-Installazione.exe", "Windows-Portatile.exe"];
const finta = (pubblicata, main, api = 200, file = TUTTI, pagina = 200) => async (url) => {
  if (url.includes("api.github.com")) return risposta(api, JSON.stringify({ tag_name: "anteprima-v" + pubblicata, body: "", assets: file.map((f) => ({ name: `Swissgass-${pubblicata}-${f}`, browser_download_url: `https://github.com/sim40702-debug/swissgass/releases/download/anteprima-v${pubblicata}/Swissgass-${pubblicata}-${f}` })) }));
  if (url.endsWith("swissgass/releases/latest")) return risposta(pagina, ["ticino-completo-dati", "anteprima-v0.9.9", "anteprima-v" + pubblicata, "anteprima-v0.16.2"].map((t) => `<a href="/sim40702-debug/swissgass/releases/tag/${t}">`).join("\n"));
  return main === null ? risposta(404, "") : risposta(200, JSON.stringify({ version: main }));
};
let falliti = 0;
const controlla = (nome, ok, testo) => { console.log((ok ? "OK       " : "FALLITO  ") + nome + ": " + testo); if (!ok) falliti++; };

for (const [p, a, portatile, fine] of [["darwin", "arm64", false, TUTTI[0]], ["darwin", "x64", false, TUTTI[1]], ["win32", "x64", false, TUTTI[2]], ["win32", "x64", true, TUTTI[3]]]) {
  computer(p, a, portatile);
  rete = finta("0.17.10", "0.17.10");
  const r = await A.controlla();
  rete = finta("0.17.10", "0.17.10", 403);
  const s = await A.controlla();
  controlla("versione nuova " + fine, r.disponibile && r.url.endsWith(fine) && s.disponibile && s.url === r.url, `${r.nome}; con l'API bloccata stesso file: ${s.url === r.url}`);
}
rete = finta("0.17.0", "0.17.1");
let r = await A.controlla();
controlla("in preparazione", !r.disponibile && r.prossima === "0.17.1", "0.17.1 in main, 0.17.0 pubblicata: " + r.prossima);
rete = finta("0.17.0", "0.17.0"); r = await A.controlla();
controlla("gia' aggiornato", !r.disponibile && r.prossima === null && !r.senzaFile, "niente da fare");
rete = finta("0.17.0", null); r = await A.controlla();
controlla("main non leggibile", !r.disponibile && r.prossima === null, "il controllo va avanti lo stesso");
rete = finta("0.17.2", "0.17.2", 200, [TUTTI[0]]); r = await A.controlla();
controlla("file mancante", !r.disponibile && r.senzaFile, "lo dice invece di 'hai l'ultima versione'");
rete = finta("0.17.2", "0.17.2", 403, TUTTI, 500);
const errore = await A.controlla().then(() => null, (e) => e.message);
controlla("GitHub irraggiungibile", errore !== null, String(errore));
controlla("niente memoria", opzioni.every((o) => o.cache === "no-store"), opzioni.length + " richieste, tutte senza cache");

if (process.argv.includes("--vero")) {
  computer("win32", "x64", false); versione = "0.16.0";
  rete = (u, o) => fetch(u, o); r = await A.controlla();
  controlla("GitHub vero", r.disponibile, `dalla 0.16.0: ${r.nuova} ${r.nome}, in preparazione ${r.prossima}`);
  rete = (u, o) => u.includes("api.github.com") ? Promise.resolve(risposta(403, "")) : fetch(u, o); const s = await A.controlla();
  controlla("GitHub vero senza API", s.url === r.url, s.url);
}
console.log(falliti === 0 ? "Tutto a posto." : falliti + " controlli falliti");
process.exit(falliti === 0 ? 0 : 1);
