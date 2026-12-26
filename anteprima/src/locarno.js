// Dettaglio reale di Locarno: dati, quote e superfici (il disegno e' in locarno_disegno.js).
//
// Il file locarno/locarno.json (creato da tools/geo/passo10_locarno.py) contiene quello che nei dati delle regioni
// manca: quote vere delle strade, piazze pavimentate, vie pedonali, altezze vere degli edifici, portici, arredo.
// Si legge SOLO quando la regione caricata contiene Locarno: per tutte le altre "strade.locarno" resta null e nessuna
// delle funzioni qui sotto viene usata (stesso gioco di prima, stesso peso).
// Verso il bordo del perimetro le correzioni sfumano a zero, quindi non ci sono gradini con il resto della regione.

import { caricaStazione, preparaStazione, sostituisciEdifici } from "./stazione.js";

// Aderenza delle gomme per superficie (1.05 = asfalto asciutto, 0.75 = prato: vedi moto.js)
export const ADERENZE = { asfalto: 1.05, marciapiede: 0.95, lastre: 0.92, porfido: 0.88, legno: 0.8, ciottoli: 0.78, ghiaia: 0.62, massicciata: 0.55 };
// Vibrazione sulle sospensioni (metri, a 50 km/h): il fondo irregolare si sente
const VIBRAZIONI = { ciottoli: 0.008, porfido: 0.003, ghiaia: 0.005, legno: 0.003, massicciata: 0.012 };

export function aderenzaDi(strada) {
  return (strada && ADERENZE[strada.superficie]) || ADERENZE.asfalto;
}
export function vibrazioneDi(strada) {
  return (strada && VIBRAZIONI[strada.superficie]) || 0;
}

const CELLA_SUOLO = 4;      // griglia dei triangoli (piazze, marciapiedi)
const CELLA_VIE = 40;       // griglia delle vie pedonali e dei pontili
const SOTTO = 0.17;         // il terreno sta 17 cm sotto la pavimentazione (come sotto l'asfalto, piu' un margine)

function chiave(x, z, cella) {
  return Math.floor(x / cella) * 100003 + Math.floor(z / cella);
}
function inGriglia(griglia, k, voce) {
  const l = griglia.get(k);
  if (l) l.push(voce); else griglia.set(k, [voce]);
}

// Legge il file se la regione contiene Locarno; altrimenti (o se il file non c'e') ritorna null
export async function caricaLocarno() {
  const terreno = await fetch("dati/terreno.json");
  if (!terreno.ok) return null;
  const info = await terreno.json();
  if (!info.centro_lv95) return null;
  // la prova di posizione viene PRIMA di scaricare il file: nelle altre regioni non si legge niente
  const PIAZZA_GRANDE = [2704830, 1114025];
  if (Math.abs(PIAZZA_GRANDE[0] - info.centro_lv95[0]) > info.lato_x_m / 2 || Math.abs(PIAZZA_GRANDE[1] - info.centro_lv95[1]) > info.lato_z_m / 2) return null;
  const risposta = await fetch("locarno/locarno.json");
  if (!risposta.ok) return null;
  return preparaLocarno(await risposta.json(), info.centro_lv95, await caricaStazione());
}

// Da decimetri rispetto all'origine del file a metri nelle coordinate della regione
export function preparaLocarno(dati, centro, stazione) {
  const dx = dati.origine[0] - centro[0], dz = centro[1] - dati.origine[1];
  const X = function (v) { return v / 10 + dx; };
  const Z = function (v) { return v / 10 + dz; };
  const coppie = function (p) { return p.map(function (v, i) { return i % 2 === 0 ? X(v) : Z(v); }); };
  const loc = { sfuma: dati.sfuma, fonte: dati.fonte };
  loc.perimetro = dati.perimetro.map(function (v, i) { return i % 2 === 0 ? v + dx : v + dz; });
  let minX = Infinity, maxX = -Infinity, minZ = Infinity, maxZ = -Infinity;
  for (let i = 0; i < loc.perimetro.length; i += 2) {
    minX = Math.min(minX, loc.perimetro[i]); maxX = Math.max(maxX, loc.perimetro[i]);
    minZ = Math.min(minZ, loc.perimetro[i + 1]); maxZ = Math.max(maxZ, loc.perimetro[i + 1]);
  }
  loc.rettangolo = [minX, maxX, minZ, maxZ];
  loc.tracciati = dati.tracciati.map(function (q) {
    return { i: q.i, x: X(q.x), z: Z(q.z), n: q.n, w: q.w, p: q.p.map(function (v, k) { return k % 3 === 0 ? X(v) : (k % 3 === 1 ? v / 10 : Z(v)); }) };
  });
  loc.quote = new Map();
  let a = 0, b = 0, c = 0;
  for (let i = 0; i < dati.quote.length; i += 3) {
    a += dati.quote[i]; b += dati.quote[i + 1]; c += dati.quote[i + 2];
    loc.quote.set(Math.round(X(a) * 10) + "," + Math.round(Z(b) * 10), c / 100);
  }
  loc.aree = dati.aree.map(function (q) {
    const v = new Float32Array(q.v.length);
    for (let i = 0; i < v.length; i += 3) { v[i] = X(q.v[i]); v[i + 1] = q.v[i + 2] / 100; v[i + 2] = Z(q.v[i + 1]); }
    return { nome: q.n, superficie: q.s, v: v, i: q.i };
  });
  const via = function (p, w, nome, superficie, pontile) {
    return { n: nome, superficie: superficie, p: p, w: Math.max.apply(null, w), ww: w, pontile: pontile === true };
  };
  loc.pedonali = dati.pedonali.map(function (q) {
    const p = [];
    for (let i = 0; i < q.p.length; i += 3) p.push(X(q.p[i]), q.p[i + 2] / 100, Z(q.p[i + 1]));
    return via(p, q.w, q.n, q.s);
  });
  loc.moli = dati.moli.map(function (q) {
    const p = [], w = [];
    for (let i = 0; i < q.p.length; i += 3) { p.push(X(q.p[i]), q.p[i + 2] / 100, Z(q.p[i + 1])); w.push(q.w / 10); }
    return via(p, w, "Pontile", "legno", true);
  });
  loc.edifici = dati.edifici.map(function (q) { return { x: X(q[0]), z: Z(q[1]), h: q[2] / 10, alzata: q[3] / 10, colore: q[4] }; });
  loc.nuovi = dati.nuovi.map(function (q) { return { p: coppie(q.p), b: q.b / 10, h: q.h / 10, alzata: q.a / 10, k: q.k, colore: q.c }; });
  loc.torri = dati.torri.map(function (q) { return { x: X(q[0]), z: Z(q[1]), lato: q[2] / 10, h: q[3] / 10, cima: q[4] / 10 }; });
  loc.portici = dati.portici.map(coppie);
  loc.alberi = dati.alberi.map(function (q) { return [X(q[0]), Z(q[1]), q[2]]; });
  const punti = function (l) { return l.map(function (q) { return [X(q[0]), Z(q[1]), q[2]]; }); };
  loc.panchine = punti(dati.panchine);
  loc.cestini = punti(dati.cestini);
  loc.fontane = punti(dati.fontane);
  loc.dissuasori = punti(dati.dissuasori);
  loc.barriere = dati.barriere.map(function (q) { return { tipo: q.t, alto: q.h / 10, p: coppie(q.p) }; });
  if (stazione) preparaStazione(loc, stazione, centro);      // la stazione: superfici, alberi, urti (stazione.js)
  // griglie per la fisica
  loc.triangoli = new Map();
  loc.marciapiedi = new Map();
  loc.vie = new Map();
  for (const area of loc.aree) registraTriangoli(loc.triangoli, area.v, area.i, area);
  for (const strada of loc.pedonali.concat(loc.moli)) {
    const p = strada.p;
    for (let i = 0; i + 5 < p.length; i += 3) {
      const m = strada.w / 2 + 1;
      for (let cx = Math.floor((Math.min(p[i], p[i + 3]) - m) / CELLA_VIE); cx <= Math.floor((Math.max(p[i], p[i + 3]) + m) / CELLA_VIE); cx++) {
        for (let cz = Math.floor((Math.min(p[i + 2], p[i + 5]) - m) / CELLA_VIE); cz <= Math.floor((Math.max(p[i + 2], p[i + 5]) + m) / CELLA_VIE); cz++) inGriglia(loc.vie, cx * 100003 + cz, [strada, i]);
      }
    }
  }
  return loc;
}

// Quanto conta il dettaglio nel punto (x, z): 0 fuori dal perimetro, 1 dentro, in mezzo una sfumatura dolce
export function pesoLocarno(loc, x, z) {
  if (!loc) return 0;
  const r = loc.rettangolo;
  if (x < r[0] || x > r[1] || z < r[2] || z > r[3]) return 0;
  const p = loc.perimetro, n = p.length / 2;
  let dentro = false, vicino = Infinity;
  for (let i = 0, j = n - 1; i < n; j = i++) {
    const ax = p[i * 2], az = p[i * 2 + 1], bx = p[j * 2], bz = p[j * 2 + 1];
    if ((az > z) !== (bz > z) && x < ((bx - ax) * (z - az)) / (bz - az) + ax) dentro = !dentro;
    const t = Math.min(Math.max(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2), 0), 1);
    vicino = Math.min(vicino, Math.hypot(x - ax - (bx - ax) * t, z - az - (bz - az) * t));
  }
  if (!dentro) return 0;
  const f = Math.min(vicino / loc.sfuma, 1);
  return f * f * (3 - 2 * f);
}

// --- Triangoli del suolo --------------------------------------------------------------------------------------
function registraTriangoli(griglia, v, indici, dato) {
  for (let k = 0; k + 2 < indici.length; k += 3) {
    const a = indici[k] * 3, b = indici[k + 1] * 3, c = indici[k + 2] * 3;
    const t = [v[a], v[a + 1], v[a + 2], v[b], v[b + 1], v[b + 2], v[c], v[c + 1], v[c + 2], dato];
    const den = (t[5] - t[8]) * (t[0] - t[6]) + (t[6] - t[3]) * (t[2] - t[8]);
    if (Math.abs(den) < 1e-5) continue;      // facce verticali (cordoli) e triangoli piatti
    for (let cx = Math.floor(Math.min(t[0], t[3], t[6]) / CELLA_SUOLO); cx <= Math.floor(Math.max(t[0], t[3], t[6]) / CELLA_SUOLO); cx++) {
      for (let cz = Math.floor(Math.min(t[2], t[5], t[8]) / CELLA_SUOLO); cz <= Math.floor(Math.max(t[2], t[5], t[8]) / CELLA_SUOLO); cz++) inGriglia(griglia, cx * 100003 + cz, t);
    }
  }
}
// Il triangolo sopra o sotto il punto con la quota piu' vicina a yVicino: [quota, dato, triangolo] oppure null
function triangoloQui(griglia, x, z, yVicino) {
  const lista = griglia.get(chiave(x, z, CELLA_SUOLO));
  if (!lista) return null;
  let migliore = null, scarto = Infinity;
  for (const t of lista) {
    const den = (t[5] - t[8]) * (t[0] - t[6]) + (t[6] - t[3]) * (t[2] - t[8]);
    const a = ((t[5] - t[8]) * (x - t[6]) + (t[6] - t[3]) * (z - t[8])) / den;
    const b = ((t[8] - t[2]) * (x - t[6]) + (t[0] - t[6]) * (z - t[8])) / den;
    const c = 1 - a - b;
    if (a < -1e-4 || b < -1e-4 || c < -1e-4) continue;
    const y = a * t[1] + b * t[4] + c * t[7];
    const d = yVicino === undefined ? 0 : Math.abs(y - yVicino);
    if (d < scarto) { scarto = d; migliore = [y, t[9], t]; }
  }
  return migliore;
}

// I marciapiedi disegnati (strade.js li costruisce a pezzi) diventano anche un appoggio vero per le ruote
export function registraMarciapiedi(loc, nastro) {
  const q = nastro.posizioni, buoni = [];
  for (let k = 0; k + 2 < nastro.indici.length; k += 3) {
    const a = nastro.indici[k] * 3;
    if (pesoLocarno(loc, q[a], q[a + 2]) > 0) buoni.push(nastro.indici[k], nastro.indici[k + 1], nastro.indici[k + 2]);
  }
  registraTriangoli(loc.marciapiedi, q, buoni, null);
}

// --- Suolo ------------------------------------------------------------------------------------------------------
// Piazza sotto il punto: { y, nome, superficie, differenza, ... } come stradaSotto, oppure null
export function piazzaSotto(loc, x, z, quotaAttuale) {
  const t = triangoloQui(loc.triangoli, x, z, quotaAttuale);
  if (t === null) return null;
  return { grado: -1, y: t[0], nome: t[1].nome, galleria: 0, ponte: 0, differenza: Math.abs(t[0] - quotaAttuale), direzioneX: 1, direzioneZ: 0, superficie: t[1].superficie };
}
export function marciapiedeSotto(loc, x, z, quotaAttuale) {
  const t = triangoloQui(loc.marciapiedi, x, z, quotaAttuale);
  return t !== null && Math.abs(t[0] - quotaAttuale) < 1.5 ? t[0] : null;
}
// Via pedonale o pontile sotto il punto (stessa forma di stradaSotto)
export function viaPedonaleSotto(loc, x, z, quotaAttuale, margine) {
  const lista = loc.vie.get(chiave(x, z, CELLA_VIE));
  if (!lista) return null;
  let migliore = null;
  for (const [strada, i] of lista) {
    const p = strada.p, ax = p[i], az = p[i + 2], bx = p[i + 3], bz = p[i + 5];
    const lungo = (bx - ax) * (bx - ax) + (bz - az) * (bz - az);
    if (lungo === 0) continue;
    const t = Math.min(Math.max(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / lungo, 0), 1);
    const w = strada.ww[i / 3] + (strada.ww[i / 3 + 1] - strada.ww[i / 3]) * t;
    const d = Math.hypot(x - ax - (bx - ax) * t, z - az - (bz - az) * t);
    if (d > w / 2 + (margine === undefined ? 0.1 : margine)) continue;
    const y = p[i + 1] + (p[i + 4] - p[i + 1]) * t;
    const differenza = Math.abs(y - quotaAttuale);
    // dove due vie si toccano vale quella con il centro piu' vicino (cosi' la quota non salta avanti e indietro)
    // e la passeggiata vince sui pontili che ci si attaccano; una via a un'altra altezza non conta
    if (migliore !== null) {
      if (differenza > 1.5 && migliore.differenza < 1.5) continue;
      if (!(migliore.differenza > 1.5 && differenza < 1.5) && (migliore.pontile === strada.pontile ? d >= migliore.distanza : strada.pontile)) continue;
    }
    migliore = { grado: 1e9, y: y, nome: strada.n, galleria: 0, ponte: 0, differenza: differenza, direzioneX: bx - ax, direzioneZ: bz - az, superficie: strada.superficie, distanza: d, pontile: strada.pontile };
  }
  return migliore;
}
// Il punto e' su una piazza o una via pedonale? (niente erba, alberi o panchine a caso)
export function pavimentatoLocarno(loc, x, z, margine) {
  if (!loc) return false;
  if (triangoloQui(loc.triangoli, x, z) !== null) return true;
  return viaPedonaleSotto(loc, x, z, 0, margine === undefined ? 0.4 : margine) !== null;
}
export function inPiazza(loc, x, z) {
  return triangoloQui(loc.triangoli, x, z) !== null;
}

// --- Strade -------------------------------------------------------------------------------------------------------
// Prima di sistemare la rete: ogni punto dei dati prende la quota vera (sfumata verso il bordo del perimetro).
export function correggiQuoteStrade(loc, lista) {
  let corretti = 0;
  // tracciati ricentrati tra le facciate dei vicoli (solo se la strada dei dati e' ancora quella di quando si e' creato il file)
  for (const t of loc.tracciati) {
    const strada = lista[t.i];
    if (!strada || strada.p.length !== t.n * 3 || Math.abs(strada.p[0] - t.x) > 0.06 || Math.abs(strada.p[2] - t.z) > 0.06) continue;
    strada.p = t.p.slice();
    if (t.w) strada.ww = t.w.slice();
  }
  for (const strada of lista) {
    const p = strada.p;
    let dentro = 0;
    for (let i = 0; i < p.length; i += 3) {
      const f = pesoLocarno(loc, p[i], p[i + 2]);
      if (f === 0) continue;
      dentro++;
      const y = loc.quote.get(Math.round(p[i] * 10) + "," + Math.round(p[i + 2] * 10));
      // oltre 3 m di differenza non e' un errore di quota ma un'opera (soletta, trincea): si lascia com'e'
      if (y === undefined || Math.abs(y - p[i + 1]) > 3) continue;
      p[i + 1] += (y - p[i + 1]) * f;
      corretti++;
    }
    // l'acciottolato dei dati (sf = "c") nel centro di Locarno e' porfido o ciottoli: meno presa dell'asfalto
    if (dentro > p.length / 6 && strada.sf === "c") strada.superficie = "porfido";
  }
  return corretti;
}

// Dopo aver sistemato la rete: piazze e vie pedonali si appoggiano alle quote definitive delle strade
export function appoggiaPiazze(loc, lista, stradaQui) {
  const campioni = new Map();      // cella da 8 m -> [x, z, correzione]
  for (const strada of lista) {
    if (strada.g || strada.b || strada.riemp) continue;
    const p = strada.p;
    let sopra = 0;
    for (let i = 0; i < p.length; i += 3) {
      if (pesoLocarno(loc, p[i], p[i + 2]) === 0) continue;
      const base = triangoloQui(loc.triangoli, p[i], p[i + 2], p[i + 1]);
      if (base === null || Math.abs(base[0] - p[i + 1]) > 1.5) continue;
      inGriglia(campioni, chiave(p[i], p[i + 2], 8), [p[i], p[i + 2], p[i + 1] - base[0]]);
      sopra++;
    }
    strada.sottoPiazza = sopra === p.length / 3;
  }
  loc.triangoli = new Map();
  for (const area of loc.aree) {
    for (let k = 0; k < area.v.length; k += 3) {
      const x = area.v[k], z = area.v[k + 2];
      let somma = 0, peso = 1 / 9;      // senza strade vicine la correzione va a zero in pochi metri
      for (let cx = -1; cx <= 1; cx++) for (let cz = -1; cz <= 1; cz++) {
        for (const c of campioni.get(chiave(x + cx * 8, z + cz * 8, 8)) || []) {
          const d2 = (c[0] - x) ** 2 + (c[1] - z) ** 2;
          if (d2 > 64) continue;
          const w = (1 - Math.sqrt(d2) / 8) / (d2 + 0.2);
          somma += w * c[2]; peso += w;
        }
      }
      area.v[k + 1] += somma / peso;
    }
    registraTriangoli(loc.triangoli, area.v, area.i, area);
  }
  // un sentiero che corre ACCANTO a una strada ma piu' in alto (o piu' in basso) non deve invadere la carreggiata: si
  // sposta di lato quanto basta (al massimo 1.5 m). I capi e gli attraversamenti restano dove sono.
  for (const via of loc.pedonali) {
    const p = via.p;
    for (let i = 3; i + 5 < p.length; i += 3) {
      const s = stradaQui(p[i], p[i + 2], p[i + 1]);
      if (s === null || s.numero === undefined || s.ponte || s.galleria || s.larghezza === undefined || s.differenza < 0.3) continue;
      const l = Math.hypot(s.direzioneX, s.direzioneZ) || 1, dx = s.direzioneX / l, dz = s.direzioneZ / l;
      const vx = p[i + 3] - p[i - 3], vz = p[i + 5] - p[i - 1];
      if (Math.abs(vx * dx + vz * dz) < 0.9 * Math.hypot(vx, vz)) continue;      // non e' parallelo: attraversa
      const q = lista[s.numero].p;
      let lato = 0, vicino = 1e9;
      for (let k = 0; k + 5 < q.length; k += 3) {
        const bx = q[k + 3] - q[k], bz = q[k + 5] - q[k + 2], t = Math.min(1, Math.max(0, ((p[i] - q[k]) * bx + (p[i + 2] - q[k + 2]) * bz) / (bx * bx + bz * bz || 1)));
        const ex = p[i] - q[k] - bx * t, ez = p[i + 2] - q[k + 2] - bz * t, e = Math.hypot(ex, ez);
        if (e < vicino) { vicino = e; lato = Math.sign(-dz * ex + dx * ez); }
      }
      const sposta = s.larghezza / 2 + via.ww[i / 3] / 2 + 0.1 - vicino;
      if (sposta <= 0 || sposta > 1.5) continue;
      p[i] -= dz * lato * sposta; p[i + 2] += dx * lato * sposta;
    }
  }
  // due vie pedonali che si toccano hanno una quota sola nel punto in comune
  const nodi = new Map();
  for (const via of loc.pedonali) for (let i = 0; i < via.p.length; i += 3) inGriglia(nodi, Math.round(via.p[i] * 2) + "," + Math.round(via.p[i + 2] * 2), via.p[i + 1]);
  // vie pedonali: dove toccano una strada o una piazza prendono la sua quota, poi tornano alla loro in 10 m
  for (const via of loc.pedonali) {
    const p = via.p, n = p.length / 3;
    const fisso = new Array(n).fill(null), d = [0];
    via.coperto = [];      // sotto una strada o una piazza il nastro non si disegna
    for (let i = 0; i < n; i++) {
      if (i > 0) d.push(d[i - 1] + Math.hypot(p[i * 3] - p[i * 3 - 3], p[i * 3 + 2] - p[i * 3 - 1]));
      const s = piazzaSotto(loc, p[i * 3], p[i * 3 + 2], p[i * 3 + 1]) || stradaQui(p[i * 3], p[i * 3 + 2], p[i * 3 + 1]);
      if (s !== null && !s.ponte && !s.galleria && s.differenza < 1.5) fisso[i] = s.y - p[i * 3 + 1];
      via.coperto.push(fisso[i] !== null);
      const qui = nodi.get(Math.round(p[i * 3] * 2) + "," + Math.round(p[i * 3 + 2] * 2));
      if (fisso[i] === null && qui.length > 1) {
        const media = qui.reduce(function (a, b) { return a + b; }, 0) / qui.length;
        if (qui.every(function (v) { return Math.abs(v - media) < 1.5; })) fisso[i] = media - p[i * 3 + 1];
      }
    }
    for (let i = 0; i < n; i++) {
      if (fisso[i] !== null) { p[i * 3 + 1] += fisso[i]; continue; }
      let somma = 0, peso = 0, massimo = 0;
      for (const verso of [-1, 1]) {
        for (let j = i + verso; j >= 0 && j < n && Math.abs(d[j] - d[i]) < 10; j += verso) {
          if (fisso[j] === null) continue;
          const w = 1 - Math.abs(d[j] - d[i]) / 10;
          somma += fisso[j] * w; peso += w; massimo = Math.max(massimo, w);
          break;
        }
      }
      if (peso > 0) p[i * 3 + 1] += somma / peso * massimo;
    }
  }
}

// Il terreno scende sotto le piazze. Le vie pedonali le sistema adattaTerreno come se fossero strade.
export function terrenoSottoPiazze(loc, terreno) {
  const passo = terreno.passo, col = terreno.colonne, righe = terreno.righe, quote = terreno.quote;
  const voluta = new Map();
  for (const area of loc.aree) {
    for (let k = 0; k < area.i.length; k += 3) {
      const a = area.i[k] * 3, b = area.i[k + 1] * 3, c = area.i[k + 2] * 3, v = area.v;
      const y = Math.min(v[a + 1], v[b + 1], v[c + 1]) - SOTTO;
      const x0 = Math.min(v[a], v[b], v[c]), x1 = Math.max(v[a], v[b], v[c]), z0 = Math.min(v[a + 2], v[b + 2], v[c + 2]), z1 = Math.max(v[a + 2], v[b + 2], v[c + 2]);
      // tutti i punti di griglia che toccano il triangolo (un passo in piu' per lato)
      for (let r = Math.max(Math.floor((z0 + terreno.metaZ) / passo), 0); r <= Math.min(Math.ceil((z1 + terreno.metaZ) / passo), righe - 1); r++) {
        for (let q = Math.max(Math.floor((x0 + terreno.metaX) / passo), 0); q <= Math.min(Math.ceil((x1 + terreno.metaX) / passo), col - 1); q++) {
          const n = r * col + q;
          if (!voluta.has(n) || voluta.get(n) > y) voluta.set(n, y);
        }
      }
    }
  }
  for (const [n, y] of voluta) if (quote[n] > y) quote[n] = y;
}

// --- Edifici ------------------------------------------------------------------------------------------------------
// Altezze di gronda e colmo, tetto e colore veri; edifici che nei dati mancano; portici di Piazza Grande
export function correggiEdifici(loc, edifici) {
  if (loc.stazione) sostituisciEdifici(loc.stazione, edifici);
  const veri = new Map();
  for (const v of loc.edifici) inGriglia(veri, chiave(v.x, v.z, 2), v);
  const portici = new Map();
  for (const q of loc.portici) portici.set(q.map(function (v) { return Math.round(v * 5); }).join(","), q);
  let corretti = 0;
  for (const e of edifici.lista) {
    const p = e.p, n = p.length / 2;
    if (e.invisibile || pesoLocarno(loc, p[0], p[1]) === 0) continue;
    let cx = 0, cz = 0;
    for (let k = 0; k < p.length; k += 2) { cx += p[k] / n; cz += p[k + 1] / n; }
    let migliore = null, distanza = 0.3;
    for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (const v of veri.get(chiave(cx + a * 2, cz + b * 2, 2)) || []) {
      const d = Math.hypot(v.x - cx, v.z - cz);
      if (d < distanza) { distanza = d; migliore = v; }
    }
    if (migliore !== null) { vesti(e, migliore); corretti++; }
    for (let k = 0; k < n; k++) {
      const j = (k + 1) % n;
      const lato = [p[k * 2], p[k * 2 + 1], p[j * 2], p[j * 2 + 1]].map(function (v) { return Math.round(v * 5); }).join(",");
      if (!portici.has(lato)) continue;
      const mx = (p[k * 2] + p[j * 2]) / 2, mz = (p[k * 2 + 1] + p[j * 2 + 1]) / 2;
      const suolo = triangoloQui(loc.triangoli, mx, mz, e.b + 3);
      if (suolo === null) continue;
      if (!e.portici) e.portici = [];
      e.portici.push({ lato: k, y: suolo[0] });
    }
  }
  for (const q of loc.nuovi) {
    const e = { p: q.p, b: q.b, h: q.h, c: 0, t: 0, k: q.k };
    vesti(e, q);
    edifici.lista.push(e);
  }
  for (const t of loc.torri) {
    const m = t.lato / 2;
    // la torre parte dal tetto della casa che la contiene (sotto non si vede)
    const e = { p: [t.x - m, t.z - m, t.x + m, t.z - m, t.x + m, t.z + m, t.x - m, t.z + m], b: t.h - 9, h: t.h, c: 0, t: 1, k: 2, torre: Math.max(t.cima - t.h, 1.5) };
    edifici.lista.push(e);
  }
  return corretti;
}
function vesti(e, vero) {
  e.h = vero.h;
  e.vero = { alzata: vero.alzata, colore: vero.colore };
  if (e.k === 0 || e.k === undefined) e.t = vero.alzata > 0 ? 1 : 0;
}

// Tinte dei fronti con il portico: gialli, rosa, celesti e bianchi alternati, come attorno alla piazza.
// Sono plausibili, NON rilevate casa per casa.
export const TINTE_PIAZZA = [0xf0d38e, 0xe9b7a0, 0xf4efe2, 0xc9d8dc, 0xe6c27a, 0xf2ddc0, 0xd9a688, 0xdfe2c8];

export const PORTICO = { profondo: 3.2, alto: 4, campata: 4.2, pilastro: 0.7 };
// Sotto il portico si passa: solo i pilastri fermano la moto. "true" = il punto e' libero
export function sottoPortico(e, x, z, y) {
  if (!e.portici) return false;
  const p = e.p, n = p.length / 2;
  for (const q of e.portici) {
    if (y > q.y + PORTICO.alto - 0.2) continue;
    const j = (q.lato + 1) % n;
    const ax = p[q.lato * 2], az = p[q.lato * 2 + 1], bx = p[j * 2], bz = p[j * 2 + 1];
    const l = Math.hypot(bx - ax, bz - az), ux = (bx - ax) / l, uz = (bz - az) / l;
    const s = (x - ax) * ux + (z - az) * uz, d = Math.abs((x - ax) * uz - (z - az) * ux);
    if (s < -0.4 || s > l + 0.4 || d > PORTICO.profondo) continue;
    if (d > PORTICO.pilastro) return true;
    const passo = l / Math.max(1, Math.round(l / PORTICO.campata));
    const dalPilastro = Math.abs(s - Math.round(s / passo) * passo);
    if (dalPilastro > PORTICO.pilastro / 2) return true;
  }
  return false;
}

// Dove una casa vera sta piu' vicina alla linea della strada di quanto dice la larghezza stimata, a Locarno si
// stringe la strada (nel centro e' cosi' davvero) invece di togliere la casa. "libero" = mezza larghezza possibile.
export function stringiStrade(loc, edifici, strade, larghezzaIn) {
  const limiti = new Map();      // indice strada -> mezza larghezza massima per punto
  const dist = function (px, pz, ax, az, bx, bz) {
    const l = (bx - ax) ** 2 + (bz - az) ** 2;
    const t = l > 0 ? Math.min(Math.max(((px - ax) * (bx - ax) + (pz - az) * (bz - az)) / l, 0), 1) : 0;
    return Math.hypot(px - ax - (bx - ax) * t, pz - az - (bz - az) * t);
  };
  for (const e of edifici.lista) {
    const p = e.p, n = p.length / 2;
    if (e.invisibile || pesoLocarno(loc, p[0], p[1]) === 0) continue;
    const x0 = Math.min.apply(null, p.filter(function (_, i) { return i % 2 === 0; })) - 8, x1 = Math.max.apply(null, p.filter(function (_, i) { return i % 2 === 0; })) + 8;
    const z0 = Math.min.apply(null, p.filter(function (_, i) { return i % 2 === 1; })) - 8, z1 = Math.max.apply(null, p.filter(function (_, i) { return i % 2 === 1; })) + 8;
    for (let cx = Math.floor(x0 / 40); cx <= Math.floor(x1 / 40); cx++) for (let cz = Math.floor(z0 / 40); cz <= Math.floor(z1 / 40); cz++) {
      for (const [s, i] of strade.griglia.get(cx + "," + cz) || []) {
        const strada = strade.lista[s];
        if (strada.g || strada.b || strada.riemp) continue;
        const q = strada.p, ax = q[i], az = q[i + 2], bx = q[i + 3], bz = q[i + 5];
        let libero = Infinity;
        for (let k = 0; k < n; k++) {
          const j = (k + 1) % n;
          libero = Math.min(libero, dist(p[k * 2], p[k * 2 + 1], ax, az, bx, bz), dist(ax, az, p[k * 2], p[k * 2 + 1], p[j * 2], p[j * 2 + 1]), dist(bx, bz, p[k * 2], p[k * 2 + 1], p[j * 2], p[j * 2 + 1]));
        }
        libero -= 0.2;
        const w = Math.max(larghezzaIn(strada, i / 3), larghezzaIn(strada, i / 3 + 1)) / 2;
        if (libero >= w || libero < 1.1) continue;      // sotto 2.2 m di larghezza la strada passerebbe nella casa: la toglie pulisciEdifici
        let l = limiti.get(s);
        if (!l) { l = new Float32Array(q.length / 3).fill(1e6); limiti.set(s, l); }
        l[i / 3] = Math.min(l[i / 3], libero);
        l[i / 3 + 1] = Math.min(l[i / 3 + 1], libero);
      }
    }
  }
  for (const [s, l] of limiti) {
    const strada = strade.lista[s], q = strada.p, n = l.length;
    const ww = [];
    for (let i = 0; i < n; i++) ww.push(Math.min(larghezzaIn(strada, i), l[i] * 2));
    // la larghezza cambia piano (15 cm ogni metro): niente bordi a gradini
    for (let i = 1; i < n; i++) ww[i] = Math.min(ww[i], ww[i - 1] + 0.15 * Math.hypot(q[i * 3] - q[i * 3 - 3], q[i * 3 + 2] - q[i * 3 - 1]));
    for (let i = n - 2; i >= 0; i--) ww[i] = Math.min(ww[i], ww[i + 1] + 0.15 * Math.hypot(q[i * 3 + 3] - q[i * 3], q[i * 3 + 5] - q[i * 3 + 2]));
    strada.ww = ww;
  }
  return limiti.size;
}

// Alberi singoli: dentro il perimetro quelli veri (con la specie) al posto di quelli dei dati della regione
export function alberiConLocarno(loc, alberi) {
  if (!loc) return { alberi: alberi, specie: new Map() };
  const ris = [], specie = new Map();
  for (let i = 0; i + 1 < alberi.length; i += 2) if (pesoLocarno(loc, alberi[i], alberi[i + 1]) === 0) ris.push(alberi[i], alberi[i + 1]);
  for (const [x, z, tipo] of loc.alberi) {
    if (pesoLocarno(loc, x, z) === 0) continue;
    ris.push(x, z);
    specie.set(x + "," + z, tipo);
  }
  return { alberi: ris, specie: specie };
}
