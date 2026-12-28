// Tracce di riferimento della fisica: esegue aggiornaMoto/aggiornaAuto VERI della 0.18.0 (passo 1/60 s, come
// window.__mrw.simula) e salva comandi, stati e i mondi in cui sono stati guidati.
//   node rust/strumenti/tracce/registra.mjs             registra tutto in rust/crates/sg_fisica/tests/tracce/
//   node rust/strumenti/tracce/registra.mjs --stampa    in piu' scrive un riassunto di ogni scenario
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { semina, senzaConsumare } from "./ambiente_finto.mjs";
import * as G from "./gioco_vero.mjs";
import { MONDI } from "./mondi_sintetici.mjs";
import { SINTETICI, scenariLocarno } from "./scenari.mjs";
import { ritaglia, tuttoIntero } from "./ritaglio.mjs";

const VERSIONE = 1;
const USCITA = path.resolve(import.meta.dirname, "../../crates/sg_fisica/tests/tracce");
const STAMPA = process.argv.includes("--stampa");
const TASTI = ["su", "giu", "sinistra", "destra", "frenoDietro", "pesoDietro", "pesoAvanti"];   // bit 0..6
const RIPARTI = 128, MAPPA = 256;                                                                // tasti R e I
const SUPERFICI = ["asfalto", "marciapiede", "lastre", "porfido", "legno", "ciottoli", "ghiaia", "massicciata", "prato"];

// Colonne di ogni campione
const COLONNE = {
  x: (m) => m.x, y: (m) => m.y, z: (m) => m.z, angolo: (m) => m.angolo, velocita: (m) => m.velocita,
  piega: (m) => m.piega, beccheggio: (m) => m.beccheggio, impennata: (m) => m.impennata, velImpennata: (m) => m.velImpennata,
  derapata: (m) => m.derapata, slittamento: (m) => m.slittamento, molla: (m) => m.molla, affondamento: (m) => m.affondamento,
  vy: (m) => m.vy, gas: (m) => m.gas, sterzoDolce: (m) => m.sterzoDolce, sterzoVisto: (m) => m.sterzoVisto,
  giri: (m) => m.giri, marcia: (m) => m.marcia, direzione: (m) => m.direzione, giroAuto: (m) => m.giroAuto || 0,
  senzaAsfalto: (m) => m.senzaAsfalto || 0, caduta: (m) => m.caduta, velocitaUrto: (m) => m.velocitaUrto,
  superficie: (m) => (m.superficie ? SUPERFICI.indexOf(m.superficie) : 0),
  // bit: in aria, su strada, in galleria, pilota in volo, pilota fermo, morto, sgomma
  stato: (m, d) => (m.inAria ? 1 : 0) | (m.suStrada ? 2 : 0) | (m.inGalleria ? 4 : 0) | (m.volo ? 8 : 0) | (m.volo && m.volo.fermo ? 16 : 0) | (d.morto ? 32 : 0) | (sgomma(m) ? 64 : 0),
  annebbiamento: (m, d) => d.annebbiamento, tempoMorte: (m, d) => d.tempoMorte,
  telaioX: (m) => m.modello.position.x, telaioY: (m) => m.modello.position.y, telaioZ: (m) => m.modello.position.z,
  telaioRx: (m) => m.modello.rotation.x, telaioRy: (m) => m.modello.rotation.y, telaioRz: (m) => m.modello.rotation.z,
  ruota: (m) => ruotaDietro(m).rotation.x, sterzoModello: (m) => (m.modello.userData.sterzi ? m.modello.userData.sterzi[0] : m.modello.userData.sterzo).rotation.y,
  // il pilota conta solo quando e' in volo (nel mondo); se no zero
  pilotaX: (m) => (m.volo ? m.modello.userData.pilota.position.x : 0), pilotaY: (m) => (m.volo ? m.modello.userData.pilota.position.y : 0), pilotaZ: (m) => (m.volo ? m.modello.userData.pilota.position.z : 0),
  pilotaRx: (m) => (m.volo ? m.modello.userData.pilota.rotation.x : 0), pilotaRy: (m) => (m.volo ? m.modello.userData.pilota.rotation.y : 0), pilotaRz: (m) => (m.volo ? m.modello.userData.pilota.rotation.z : 0)
};
function ruotaDietro(m) { const u = m.modello.userData; return u.ruote ? u.ruote[0] : u.ruotaDietro; }
// stessa condizione di gioco.js per i segni neri
function sgomma(m) {
  return m.suStrada && !m.inAria && m.caduta <= 0 && Math.abs(m.velocita) > 3 && (Math.abs(m.derapata) > 0.1 || m.sgommata === true);
}
const corto = (v) => (Number.isInteger(v) ? v : Number(v.toPrecision(11)));

function registra(s, mondo, visitati) {
  const { terreno, strade, edifici } = mondo;
  const moto = G.creaMoto(new G.THREE.Scene(), s.veicolo);
  const danni = G.creaDanni();
  const a = s.avvio;
  mondo.preparaVicinanze(a.x, a.z);
  if (a.y === undefined) {
    const p = strade_puntoVicino(mondo, a.x, a.z);
    a.x = p.x; a.y = p.y; a.z = p.z;
    if (a.dx === undefined) { a.dx = p.dx; a.dz = p.dz; }
  }
  if (a.y === "suolo") a.y = G.terreno_.quotaTerreno(terreno, a.x, a.z);
  G.posizionaMoto(moto, a.x, a.y, a.z, a.dx, a.dz);
  moto.velocita = a.v || 0;
  if (a.traverso) moto.direzione = moto.angolo - a.traverso;
  moto.mappaImpennate = s.mappa === true;
  const passi = Math.round(s.secondi * 60), ogni = s.ogni || 6;
  const guida = s.guida(mondo);
  semina(s.seme);
  const comandi = [], colonne = Object.fromEntries(Object.keys(COLONNE).map((n) => [n, []])), cadute = [];
  for (let i = 0; i < passi; i++) {
    const t = guida(moto, i / 60, i) || {};
    let bit = (t.riparti ? RIPARTI : 0) | (t.mappa ? MAPPA : 0);
    TASTI.forEach((n, k) => { if (t[n]) bit |= 1 << k; });
    if (comandi.length > 0 && comandi[comandi.length - 2] === bit) comandi[comandi.length - 1]++; else comandi.push(bit, 1);
    // da qui in poi come il ciclo di gioco.js
    if (t.mappa && G.haMappaImpennate(moto)) moto.mappaImpennate = !moto.mappaImpennate;
    if (t.riparti || moto.riparti) {
      const p = strade_puntoVicino(mondo, moto.x, moto.z);
      if (p) G.posizionaMoto(moto, p.x, p.y, p.z, p.dx, p.dz);
    }
    const tasti = Object.fromEntries(TASTI.map((n) => [n, !!t[n]]));
    G.aggiornaMoto(moto, tasti, 1 / 60, terreno, strade, edifici);
    if (moto.nuovaCaduta) cadute.push([i + 1, moto.motivoCaduta, corto(moto.velocitaUrto)]);
    G.aggiornaDanni(danni, moto, 1 / 60, { style: {} });
    if (i % 30 === 0) senzaConsumare(() => mondo.preparaVicinanze(moto.x, moto.z));
    if (visitati) { visitati(moto.x, moto.z); if (moto.volo) { const p = moto.modello.userData.pilota.position; visitati(p.x, p.z); } }
    if ((i + 1) % ogni === 0) for (const n in COLONNE) colonne[n].push(corto(COLONNE[n](moto, danni)));
  }
  // una colonna sempre uguale si scrive una volta sola
  for (const n in colonne) if (colonne[n].every((v) => v === colonne[n][0])) colonne[n] = [colonne[n][0]];
  if (STAMPA) {
    const max = (n) => Math.max(...colonne[n].map(Math.abs)).toFixed(2);
    console.log(s.nome.padEnd(34), (s.secondi + " s").padEnd(6), "vmax km/h", (max("velocita") * 3.6).toFixed(0).padEnd(4), "impennata", max("impennata"), "derapata", max("derapata"), "slitta", max("slittamento"), "molla", max("molla"),
      "aria", colonne.stato.filter((v) => v & 1).length, "su strada", colonne.stato.filter((v) => v & 2).length + "/" + colonne.stato.length, "sup", [...new Set(colonne.superficie)].join(""), cadute.map((c) => c[0] + ":" + c[1] + "(" + Math.round(c[2]) + ")").join(" | "));
  }
  return { nome: s.nome, mondo: s.mondo, veicolo: s.veicolo, seme: s.seme, avvio: { x: a.x, y: a.y, z: a.z, dx: a.dx, dz: a.dz, v: a.v || 0, traverso: a.traverso || 0, mappa: s.mappa === true }, passi, ogni, comandi, cadute, colonne };
}
// Punti a caso attorno ai percorsi, anche a quote sbagliate: cosa rispondono le funzioni del suolo del gioco.
// Ogni sonda: x, z, y da cui si cerca | quota, superficie (-1 = terreno), galleria, ponte, dentro un edificio,
//             strada piu' vicina entro 30 m: distanza (-1 = nessuna), quota, larghezza
function sonde(mondo, punti, quante) {
  const { terreno, strade, edifici } = mondo, ris = [];
  semina(2026);
  for (let n = 0; n < quante; n++) {
    const k = Math.floor(Math.random() * punti.length / 2) * 2;
    const mm = (v) => Math.round(v * 1000) / 1000;
    const x = mm(punti[k] + (Math.random() - 0.5) * 6), z = mm(punti[k + 1] + (Math.random() - 0.5) * 6);
    const y = mm(G.terreno_.quotaTerreno(terreno, x, z) + (Math.random() - 0.5) * (n % 3 === 0 ? 16 : 1));
    const s = G.quotaSuolo({ y }, terreno, strade, x, z), v = G.strade_.stradaVicina(strade, x, z, 30);
    ris.push([x, z, y, s.y, s.strada === null ? -1 : SUPERFICI.indexOf(s.strada.superficie || "asfalto"), s.strada && s.strada.galleria ? 1 : 0, s.strada && s.strada.ponte ? 1 : 0,
      G.edifici_.dentroEdificio(edifici, x, z, y + 0.5) ? 1 : 0, v ? v.distanza : -1, v ? v.y : 0, v ? v.larghezza : 0].map(corto));
  }
  return ris;
}
const strade_puntoVicino = (mondo, x, z) => G.strade_.puntoStradaVicino(mondo.strade, x, z);

function salva(nome, dati) {
  const testo = JSON.stringify(Object.assign({ versione: VERSIONE, gioco: "0.18.0" }, dati));
  const compresso = zlib.zstdCompressSync(Buffer.from(testo), { params: { [zlib.constants.ZSTD_c_compressionLevel]: 19 } });
  fs.writeFileSync(path.join(USCITA, nome), compresso);
  console.log(nome, (testo.length / 1024).toFixed(0) + " kB ->", (compresso.length / 1024).toFixed(0) + " kB");
}

fs.mkdirSync(USCITA, { recursive: true });
const mondi = {};
for (const [nome, crea] of Object.entries(MONDI)) mondi[nome] = crea();
const tracce = SINTETICI.map((s) => registra(s, mondi[s.mondo]));
salva("sintetiche.json.zst", { tracce });
salva("mondi_sintetici.json.zst", { mondi: Object.fromEntries(Object.entries(mondi).map(([n, m]) => [n, tuttoIntero(m)])) });

const locarno = await G.caricaMondoLocarno();
const punti = [];
const tracceLocarno = scenariLocarno(locarno).map((s) => registra(s, locarno, (x, z) => punti.push(x, z)));
salva("locarno.json.zst", { tracce: tracceLocarno, sonde: sonde(locarno, punti, 4000) });
salva("mondo_locarno.json.zst", { mondi: { locarno: ritaglia(locarno, punti) } });
process.exit(0);
