// Da un pacchetto di regione della 0.18.0 a file intermedi semplici da leggere in Rust.
//
//   node rust/strumenti/estrai/estrai.mjs <cartella dati della regione> <cartella di uscita>
//
// Qui non si ricalcola niente a modo nostro: si esegue il codice VERO di anteprima/src (con un "fetch" finto che legge
// dal disco), nello stesso ordine di gioco.js. Cosi' quote, larghezze, incroci ed edifici sono quelli della 0.18.0 per
// costruzione. Due differenze volute. La prima: il terreno viene prima ricampionato da 3,937 m a 4 m esatti e POI appoggiato alle
// strade da adattaTerreno, che cosi' lavora proprio sui punti che il gioco nuovo disegna.
//
// La seconda e' in correzioni.mjs: ponti e rampe che nella 0.18.0 facevano scalini di metri.
//
// Scrive (tutte le coordinate sono gia' quelle del gioco nuovo, origine a Locarno):
//   regione.json   strade, incroci, barriere, piazze, vie pedonali, acque, ferrovie, aree, zone, arredo, stazione
//   edifici.json   edifici dopo la pulizia, con le correzioni di Locarno
//   alberi.json    alberi singoli con la specie
//   quote.bin      Float32, 6001 x 6001 punti a 4 m, righe da nord a sud, appoggiate alle strade
//   quote_vere.bin come sopra ma prima di appoggiarle (serve per laghi e roccia)

import fs from "node:fs";
import path from "node:path";
import { correggiAlCaricamento } from "./correzioni.mjs";

const [cartellaDati, uscita] = process.argv.slice(2);
if (!cartellaDati || !uscita) {
  console.error("Uso: node estrai.mjs <cartella dati della regione> <cartella di uscita>");
  process.exit(2);
}
const dati = path.resolve(cartellaDati);
const app = path.resolve(import.meta.dirname, "../../../anteprima");
const sorgenti = path.join(app, "src");
const PASSO = 4;
const ORIGINE_EST = 2704000, ORIGINE_NORD = 1114000;

// Il fetch finto: "dati/..." viene dalla regione, tutto il resto (locarno/, cantone/) dall'app
globalThis.fetch = async function (url) {
  const f = url.startsWith("dati/") ? path.join(dati, url.slice(5)) : path.join(app, url);
  const c = fs.existsSync(f);
  return {
    ok: c,
    json: async function () { return JSON.parse(fs.readFileSync(f, "utf8")); },
    text: async function () { return "manca " + url; },
    arrayBuffer: async function () { const b = fs.readFileSync(f); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); }
  };
};
correggiAlCaricamento();
const modulo = function (nome) { return import(path.join(sorgenti, nome)); };
const { caricaTerreno, quotaTerreno } = await modulo("terreno.js");
const { caricaStrade, adattaTerreno, larghezzaIn, sullAsfalto, stradaVicina } = await modulo("strade.js");
const { caricaLocarno, piazzaSotto, viaPedonaleSotto, alberiConLocarno } = await modulo("locarno.js");
const { caricaEdifici, pulisciEdifici, ZONA } = await modulo("edifici.js");
const { calcolaIncroci } = await modulo("incroci.js");
const { caricaDettagli } = await modulo("dettagli.js");
const { caricaAcqua } = await modulo("acqua.js");
const { caricaDighe } = await modulo("opere.js");
const { caricaTrasporti } = await modulo("trasporti.js");
const { caricaUsoSuolo } = await modulo("uso_suolo.js");
const { creaZone } = await modulo("zone.js");
const { binarioDellaStazione } = await modulo("stazione.js");

const inizio = performance.now();
const dico = function (testo) { console.log(((performance.now() - inizio) / 1000).toFixed(1).padStart(6) + " s  " + testo); };
fs.mkdirSync(uscita, { recursive: true });

// --- Terreno: ricampionato a 4 m -------------------------------------------------------------------------------------
const terreno = await caricaTerreno();
const centro = terreno.info.centro_lv95;
const DX = centro[0] - ORIGINE_EST, DZ = ORIGINE_NORD - centro[1];      // da coordinate della regione a quelle del gioco
if (DX % 500 !== 0 || DZ % 500 !== 0) throw new Error("Il centro della regione non cade sulla griglia dei tasselli: " + centro);

// Catmull-Rom: tra due punti della griglia vecchia non arrotonda creste e scarpate come farebbe la media lineare.
// Il risultato resta tra il minimo e il massimo dei 4 punti piu' vicini, allargati di un quarto (niente onde ai bordi).
function ricampiona(t, passo) {
  const colonne = Math.round(t.metaX * 2 / passo) + 1, righe = Math.round(t.metaZ * 2 / passo) + 1;
  const pesi = function (quanti, n) {
    const dove = new Int32Array(quanti * 4), peso = new Float64Array(quanti * 4);
    for (let i = 0; i < quanti; i++) {
      let u = i * passo / t.passo;
      let c = Math.min(Math.floor(u + 1e-7), n - 2);
      const f = Math.min(Math.max(u - c, 0), 1), f2 = f * f, f3 = f2 * f;
      const w = [-0.5 * f + f2 - 0.5 * f3, 1 - 2.5 * f2 + 1.5 * f3, 0.5 * f + 2 * f2 - 1.5 * f3, -0.5 * f2 + 0.5 * f3];
      for (let k = 0; k < 4; k++) { dove[i * 4 + k] = Math.min(Math.max(c - 1 + k, 0), n - 1); peso[i * 4 + k] = w[k]; }
    }
    return { dove: dove, peso: peso };
  };
  const X = pesi(colonne, t.colonne), Z = pesi(righe, t.righe);
  const q = t.quote, ris = new Float32Array(colonne * righe);
  for (let r = 0; r < righe; r++) {
    const R = [0, 1, 2, 3].map(function (k) { return Z.dove[r * 4 + k] * t.colonne; });
    for (let c = 0; c < colonne; c++) {
      let somma = 0;
      for (let k = 0; k < 4; k++) {
        let riga = 0;
        for (let m = 0; m < 4; m++) riga += q[R[k] + X.dove[c * 4 + m]] * X.peso[c * 4 + m];
        somma += riga * Z.peso[r * 4 + k];
      }
      const a = q[R[1] + X.dove[c * 4 + 1]], b = q[R[1] + X.dove[c * 4 + 2]], d = q[R[2] + X.dove[c * 4 + 1]], e = q[R[2] + X.dove[c * 4 + 2]];
      const basso = Math.min(a, b, d, e), alto = Math.max(a, b, d, e), m = (alto - basso) / 4;
      ris[r * colonne + c] = Math.min(Math.max(somma, basso - m), alto + m);
    }
  }
  return Object.assign({}, t, { colonne: colonne, righe: righe, passo: passo, quote: ris, bosco: null });
}
const fine = ricampiona(terreno, PASSO);
const scriviGriglia = function (nome, griglia) { fs.writeFileSync(path.join(uscita, nome), Buffer.from(griglia.buffer, griglia.byteOffset, griglia.byteLength)); };
scriviGriglia("quote_vere.bin", fine.quote);
dico("terreno ricampionato: " + fine.colonne + " x " + fine.righe + " punti");

// --- Strade, terreno appoggiato, edifici: lo stesso ordine di gioco.js -------------------------------------------------
const locarno = await caricaLocarno();
const strade = await caricaStrade(locarno);
dico("strade: " + strade.lista.length + (locarno ? " (con il dettaglio di Locarno)" : ""));
adattaTerreno(fine, strade);
scriviGriglia("quote.bin", fine.quote);
dico("terreno appoggiato alle strade");
const edifici = await caricaEdifici();
const edificiPrima = edifici.lista.length;
const tolti = pulisciEdifici(edifici, strade);
dico("edifici: " + edificiPrima + " nei dati, " + tolti + " tolti perche' sull'asfalto, " + edifici.lista.length + " rimasti");

const chiaveNodo = function (x, z) { return Math.round(x * 2) + "," + Math.round(z * 2); };      // come in strade.js
const incroci = calcolaIncroci(strade, chiaveNodo, larghezzaIn);
dico("incroci: " + incroci.incroci.length);

// --- Quartieri: densita' e tipo in celle da 80 m ---------------------------------------------------------------------
// "analizzaZone" non e' esportata da edifici.js e viene chiamata solo da chi disegna: si prende il suo testo vero e lo si
// esegue da solo. Se un giorno cambia forma, qui ci si ferma con un errore invece di dare numeri diversi.
const testoEdifici = fs.readFileSync(path.join(sorgenti, "edifici.js"), "utf8");
const prendi = function (regola) {
  const t = testoEdifici.match(regola);
  if (!t) throw new Error("In edifici.js non trovo piu' " + regola);
  return t[0];
};
new Function("ZONA", "edifici", prendi(/^const CELLA_ZONE = \d+;/m) + prendi(/^function superficie\([\s\S]*?^}/m) + prendi(/^function analizzaZone\([\s\S]*?^}/m) + "analizzaZone(edifici);")(ZONA, edifici);
const LATO_ZONE = 80;
const urbano = (function () {
  const colonne = Math.ceil(terreno.metaX * 2 / LATO_ZONE), righe = Math.ceil(terreno.metaZ * 2 / LATO_ZONE);
  const c0 = Math.floor(-terreno.metaX / LATO_ZONE), r0 = Math.floor(-terreno.metaZ / LATO_ZONE);
  const densita = new Array(colonne * righe).fill(0), genere = new Array(colonne * righe).fill(0);
  for (const [chiave, z] of edifici.zone) {
    const [c, r] = chiave.split(",").map(Number), i = (r - r0) * colonne + c - c0;
    if (c < c0 || r < r0 || c >= c0 + colonne || r >= r0 + righe) continue;
    densita[i] = Math.round(Math.min(z.densita, 1) * 255);
    genere[i] = z.zona;
  }
  return { x0: c0 * LATO_ZONE + DX, z0: r0 * LATO_ZONE + DZ, colonne: colonne, righe: righe, densita: densita, genere: genere };
})();

// --- Conversione di forma: niente calcoli, solo coordinate del gioco e nomi leggibili -----------------------------------
const gx = function (x) { return x + DX; }, gz = function (z) { return z + DZ; };
const punti3 = function (p) { const r = []; for (let i = 0; i + 2 < p.length; i += 3) r.push([gx(p[i]), p[i + 1], gz(p[i + 2])]); return r; };
const punti2 = function (p) { const r = []; for (let i = 0; i + 1 < p.length; i += 2) r.push([gx(p[i]), gz(p[i + 1])]); return r; };
const lista = function (v) { return v ? Array.from(v) : []; };
const usaStrada = function (s, i) {
  return {
    nome: s.n || "", tipo: s.t || "", punti: punti3(s.p), larghezza: s.w, larghezze: lista(s.ww),
    ponte: !!s.b, galleria: !!s.g, rotonda: s.j === "roundabout", volta: s.alta || 0,
    corsie: s.l || 0, corsie_avanti: s.lf || 0, corsie_indietro: s.lb || 0, senso_unico: s.o || 0,
    frecce_avanti: s.tf || "", frecce_indietro: s.tb || "",
    superficie: s.superficie || "asfalto", sterrata: s.sf === "t", acciottolata: s.sf === "c",
    marciapiede: s.mp === undefined ? 0 : (s.mp ? 2 : 1), senza_righe: s.m === 0, paravalanghe: !!s.pv, strada_di_valle: !!s.vl,
    riempimento: !!s.riemp, grado: i === null ? 1000000000 : strade.grado[i],
    lati_chiusi: lista(s.chiuso), cuciture: lista(s.cuc), sotto_piazza: !!s.sottoPiazza,
    coperti: s.coperto ? s.coperto.map(Number) : []
  };
};
const campi = new Set(["n", "t", "p", "w", "ww", "b", "g", "j", "alta", "l", "lf", "lb", "o", "tf", "tb", "superficie", "sf", "mp", "m", "pv", "vl", "riemp", "chiuso", "cuc", "sottoPiazza", "spinta"]);
for (const s of strade.lista) for (const k of Object.keys(s)) if (!campi.has(k)) throw new Error("Campo sconosciuto in una strada: " + k);

const via = function (v, tipo) {
  return Object.assign(usaStrada({ n: v.n, t: tipo, p: v.p, w: v.w, ww: v.ww, superficie: v.superficie, coperto: v.coperto }, null), {});
};
const pedonali = locarno ? locarno.pedonali.map(function (v) { return via(v, "pedonale"); }).concat(locarno.moli.map(function (v) { return via(v, "pontile"); })) : [];

// Quota su cui appoggiare un oggetto di Locarno (locarno_disegno.js, "appoggio"): null = in mezzo alla carreggiata
const appoggio = function (x, z) {
  const y = quotaTerreno(fine, x, z);
  const s = piazzaSotto(locarno, x, z, y) || viaPedonaleSotto(locarno, x, z, y);
  if (s !== null) return s.y;
  if (sullAsfalto(strade, x, z, 0.1)) return null;
  const v = stradaVicina(strade, x, z, 12);
  if (v !== null && !v.galleria && !v.ponte && v.distanza < v.larghezza / 2 + 1.9) return v.y + 0.12;
  return y;
};
// 0 New Jersey, 1 guardrail, 2 muro, 3 ringhiera, 4 siepe, 5 recinzione (formato.rs); a Locarno: 0 siepe, 1 ringhiera, 2 guardrail, 3 muro
const barriere = strade.barriere.map(function (p) { return { tipo: 0, altezza: 0.8, punti: punti3(p) }; });
if (locarno) for (const b of locarno.barriere) {
  const tipo = [4, 3, 1, 2][b.tipo];
  let corsa = [];
  const chiudi = function () { if (corsa.length > 1) barriere.push({ tipo: tipo, altezza: b.alto, punti: corsa }); corsa = []; };
  for (let i = 0; i + 3 < b.p.length; i += 2) {
    const [ax, az, bx, bz] = b.p.slice(i, i + 4), pezzi = Math.max(1, Math.ceil(Math.hypot(bx - ax, bz - az) / 2.5));
    for (let k = 0; k < pezzi; k++) {
      const P = function (t) { return [ax + (bx - ax) * t, az + (bz - az) * t]; };
      const a = P(k / pezzi), m = P((k + 0.5) / pezzi), c = P((k + 1) / pezzi), ya = appoggio(a[0], a[1]), yc = appoggio(c[0], c[1]);
      if (ya === null || yc === null || sullAsfalto(strade, m[0], m[1], 0.1)) { chiudi(); continue; }
      if (corsa.length === 0) corsa.push([gx(a[0]), ya, gz(a[1])]);
      corsa.push([gx(c[0]), yc, gz(c[1])]);
    }
  }
  chiudi();
}

const acqua = await caricaAcqua();
const dettagli = await caricaDettagli();
const trasporti = await caricaTrasporti();
const uso = await caricaUsoSuolo();
const zone = creaZone(terreno);
const stazione = locarno && locarno.stazione ? locarno.stazione : null;
const oggetti = function (l) { return (l || []).map(function (q) { return [gx(q[0]), gz(q[1]), q[2] === undefined ? 0 : q[2]]; }); };
const leggiJson = function (nome) { try { return JSON.parse(fs.readFileSync(path.join(dati, nome), "utf8")); } catch (errore) { return null; } };
const infoRegione = leggiJson("regione.json");
const area = [centro[0] - terreno.metaX, centro[0] + terreno.metaX, centro[1] - terreno.metaZ, centro[1] + terreno.metaZ];
const cuore = infoRegione && infoRegione.cuore ? infoRegione.cuore : [area[0] + 4000, area[1] - 4000, area[2] + 4000, area[3] - 4000];
const riquadro = function (a) { return [a[0] - ORIGINE_EST, a[1] - ORIGINE_EST, ORIGINE_NORD - a[3], ORIGINE_NORD - a[2]]; };

const posato = function (tipo, x, y, z, ux, uz, misure, variante) {
  return { tipo: tipo || "", centro: [gx(x), y || 0, gz(z)], avanti: [ux, uz], misure: misure, variante: variante || 0 };
};
const due = function (q) { return [gx(q[0]), gz(q[1])]; };
const cinque = function (q) { return [gx(q[0]), gz(q[1]), gx(q[2]), gz(q[3]), q[4]]; };
const datiStazione = stazione && (function (a) {
  return {
    binari: Object.keys(stazione.binari).map(function (n) { return { nome: n, punti: punti3(stazione.binari[n].p) }; }),
    tetti: Object.keys(stazione.tetti).map(function (n) { return { nome: n, contorno: punti2(stazione.tetti[n]) }; }),
    portali: stazione.portali.map(function (q) { return [gx(q[0]), gz(q[1]), gz(q[2])]; }),
    colonne: a.colonne.map(function (c) { return posato(c.tipo, c.x, c.y0, c.z, 1, 0, [c.lato, c.lato, c.y1 - c.y0]); }),
    treni: a.treni.map(function (c) { return posato(c.tipo, c.x, c.y, c.z, c.ux, c.uz, [c.lungo, 0, 0], c.capo); }),
    respingenti: a.respingenti.map(function (q) { return posato("", q[0], q[1], q[2], q[3], q[4], [0, 0, 0]); }),
    bus: a.bus.map(function (c) { return posato(c.tipo, c.x, 0, c.z, c.ux, c.uz, [c.lungo, 2.55, 0]); }),
    auto: a.auto.map(function (c) { return posato("", c.x, 0, c.z, c.ux, c.uz, [4.2 * c.s, 1.75 * c.s, 0], c.colore); }),
    cabine: a.cabine.map(function (c) { return posato("", c.x, 0, c.z, 0.9985, 0.0545, [c.lungo, c.largo, c.alto]); }),
    ascensori: a.ascensori.map(due), ringhiere: a.ringhiere.map(punti2), stalli: a.stalli.map(cinque), stalli_piazza: cinque(a.stalliPiazza),
    aiuola: due(a.aiuola), palma: due(a.palma), bandiere: a.bandiere.map(due), fontanelle: a.fontanelle.map(due)
  };
})(stazione.arredo);

const fonti = ["© OpenStreetMap contributors, ODbL", "© swisstopo (swissALTI3D, SWISSIMAGE)"];
const regione = {
  id: infoRegione && infoRegione.id ? infoRegione.id : "R_" + Math.round(cuore[0] / 1000) + "_" + Math.round(cuore[2] / 1000),
  cuore: riquadro(cuore), area: riquadro(area), livello_lago: terreno.info.livello_lago,
  strade: strade.lista.map(usaStrada), pedonali: pedonali,
  incroci: incroci.incroci.map(function (n) {
    return { centro: [gx(n.x), n.y, gz(n.z)], bracci: n.bracci.map(function (b) { return { strada: b.s, punto: b.i, verso: b.avanti ? 1 : -1 }; }) };
  }),
  nodi_incrocio: Array.from(strade.incroci).map(function (k) { const v = k.split(",").map(Number); return [v[0] + DX * 2, v[1] + DZ * 2]; }).sort(function (a, b) { return a[0] - b[0] || a[1] - b[1]; }),
  barriere: barriere,
  piazze: locarno ? locarno.aree.map(function (a) { return { nome: a.nome || "", superficie: a.superficie, vertici: punti3(a.v), indici: a.i, stazione: !!a.stazione }; }) : [],
  dettaglio_locarno: !!locarno,
  perimetro_locarno: locarno ? punti2(locarno.perimetro) : [], sfuma_locarno: locarno ? locarno.sfuma : 0,
  portici: locarno ? locarno.portici.map(function (q) { return [gx(q[0]), gz(q[1]), gx(q[2]), gz(q[3])]; }) : [],
  specchi: acqua.poligoni.map(function (p) { return { contorno: punti2(p.o), buchi: (p.f || []).map(punti2), quota: p.piatto === undefined ? null : p.piatto }; }),
  fiumi: acqua.fiumi.map(function (f) { return { larghezza: f.w, punti: punti2(f.p) }; }),
  dighe: (await caricaDighe()).map(function (d) { return { nome: d.n || "", contorno: punti2(d.p), cima: d.cima }; }),
  ferrovie: trasporti.ferrovie.map(function (f) {
    return { nome: f.n || "", tipo: f.t || "", ponte: !!f.b, galleria: !!f.g, punti: punti3(f.p), nella_stazione: !!(stazione && f.t === "rail" && binarioDellaStazione(stazione, f.p)) };
  }),
  funivie: trasporti.funivie.map(function (f) {
    const p = [];
    for (let i = 0; i + 3 < f.p.length; i += 4) p.push([[gx(f.p[i]), f.p[i + 1], gz(f.p[i + 2])], !!f.p[i + 3]]);
    return { nome: f.n || "", tipo: f.t || "", punti: p };
  }),
  localita: (dettagli.localita || []).map(function (l) { return { nome: l.n, tipo: l.t, x: gx(l.x), z: gz(l.z) }; }),
  aree: (uso.aree || []).map(function (a) { return { tipo: a.t, nome: a.n || "", contorno: punti2(a.o), buchi: (a.f || []).map(punti2) }; }),
  zone: zone.lista.map(function (z) { return { nome: z.nome, contorno: punti2(z.contorno), etichetta: [gx(z.x), gz(z.z)], verticale: z.verticale }; }),
  arredo: {
    semafori: punti2(dettagli.semafori || []), stop: punti2(dettagli.stop || []), precedenze: punti2(dettagli.precedenza || []),
    lampioni: punti2(dettagli.lampioni || []), strisce: punti2(dettagli.strisce || []),
    panchine: oggetti(locarno && locarno.panchine), cestini: oggetti(locarno && locarno.cestini),
    fontane: oggetti(locarno && locarno.fontane), dissuasori: oggetti(locarno && locarno.dissuasori)
  },
  stazione: datiStazione || null,
  urbano: urbano,
  fonti: fonti
};
fs.writeFileSync(path.join(uscita, "regione.json"), JSON.stringify(regione));

fs.writeFileSync(path.join(uscita, "edifici.json"), JSON.stringify(edifici.lista.map(function (e) {
  return {
    contorno: punti2(e.p), base: e.b, cima: e.h, tinta: e.c || 0, tegole: !!e.t, genere: e.k || 0, stile: e.s || 0, forma_tetto: e.r || 0,
    colmo_traverso: e.o === 1, punta: e.torre || 0, solo_urti: !!e.invisibile, misurato: !!e.vero,
    alzata: e.vero ? e.vero.alzata : 0, colore_tetto: e.vero && e.vero.colore > 0 ? e.vero.colore : 0,
    portici: (e.portici || []).map(function (q) { return [q.lato, q.y]; })
  };
})));

let singoli = { alberi: [] };
if (fs.existsSync(path.join(dati, "alberi.json"))) singoli = leggiJson("alberi.json");
const conSpecie = alberiConLocarno(locarno, singoli.alberi), alberi = [];
for (let i = 0; i + 1 < conSpecie.alberi.length; i += 2) {
  const x = conSpecie.alberi[i], z = conSpecie.alberi[i + 1], tipo = conSpecie.specie.get(x + "," + z);
  alberi.push([gx(x), gz(z), tipo === undefined ? 255 : tipo]);
}
fs.writeFileSync(path.join(uscita, "alberi.json"), JSON.stringify(alberi));
dico("scritto in " + uscita + ": " + pedonali.length + " vie pedonali e pontili, " + regione.piazze.length + " superfici, " + barriere.length + " barriere, " + alberi.length + " alberi singoli");
