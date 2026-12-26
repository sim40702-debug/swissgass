// La stazione di Locarno: dati, superfici e urti (il disegno e' in stazione_disegno.js).
//
// Il file locarno/stazione.json (creato da tools/geo/passo11_stazione.py) contiene piante e quote vere: piazza,
// marciapiedi, massicciata, binari, tettoie. Lo legge locarno.js solo quando la regione contiene Locarno.
// Qui le superfici diventano "aree" di locarno.js (si disegnano e ci si guida sopra come Piazza Grande) e quello che
// e' pieno (edificio, colonne, treni, respingenti) diventa un contorno contro cui la moto si ferma.

// Il corpo dell'edificio e' girato di 2,7 gradi: u = metri lungo la facciata (verso est) dal suo centro,
// v = metri verso i binari. Il piano terra e' a 204,82 m.
export const EDIFICIO = { x: 1235.94, z: -330.8, ux: 0.99886, uz: 0.0478, y: 204.82 };
export function telaio(st, u, v) {
  return [st.dx + EDIFICIO.x + EDIFICIO.ux * u + EDIFICIO.uz * v, st.dz + EDIFICIO.z + EDIFICIO.uz * u - EDIFICIO.ux * v];
}
// Volumi: [u0, u1, v0, v1, altezza sopra il piano terra] (altezze da swissSURFACE3D)
export const VOLUMI = {
  torreOvest: [-16.6, -7.9, 0, 16.8, 14.6], centro: [-7.9, 7.9, 0.6, 15.2, 11.8], torreEst: [7.9, 16.6, 0, 16.8, 14.6],
  alaOvest: [-26.3, -16.6, 1.9, 13.9, 6.6], alaEst: [16.6, 26.3, 1.9, 13.9, 6.6]
};

export async function caricaStazione() {
  const risposta = await fetch("locarno/stazione.json");
  return risposta.ok ? risposta.json() : null;
}

// Punto e direzione a "s" metri dall'inizio di un binario: [x, y, z, dx, dz]
export function sulBinario(binario, s) {
  const p = binario.p, d = binario.d;
  let i = 1;
  while (i < d.length - 1 && d[i] < s) i++;
  const lungo = d[i] - d[i - 1] || 1, t = (s - d[i - 1]) / lungo, a = (i - 1) * 3, b = i * 3;
  return [p[a] + (p[b] - p[a]) * t, p[a + 1] + (p[b + 1] - p[a + 1]) * t, p[a + 2] + (p[b + 2] - p[a + 2]) * t, (p[b] - p[a]) / lungo, (p[b + 2] - p[a + 2]) / lungo];
}
// Distanza lungo il binario del punto con la x data (i binari vanno tutti da ovest a est)
export function metriDaX(binario, x) {
  const p = binario.p, d = binario.d;
  for (let i = 1; i < d.length; i++) if (p[i * 3] >= x) return d[i - 1] + (d[i] - d[i - 1]) * (x - p[i * 3 - 3]) / (p[i * 3] - p[i * 3 - 3]);
  return d[d.length - 1];
}

// Aggiunge la stazione al dettaglio di Locarno ("loc"), nelle coordinate della regione
function nellArea(area, x, z) {
  const v = area.v, t = area.i;
  for (let k = 0; k < t.length; k += 3) {
    let piu = 0, meno = 0;
    for (let j = 0; j < 3; j++) {
      const a = t[k + j] * 3, b = t[k + (j + 1) % 3] * 3, c = (v[b] - v[a]) * (z - v[a + 2]) - (v[b + 2] - v[a + 2]) * (x - v[a]);
      if (c > 0) piu++; else if (c < 0) meno++;
    }
    if (piu === 0 || meno === 0) return true;
  }
  return false;
}
function contiene(p, x, z) {
  let dentro = false;
  for (let a = 0, b = p.length - 2; a < p.length; b = a, a += 2) if ((p[a + 1] > z) !== (p[b + 1] > z) && x < (p[b] - p[a]) * (z - p[a + 1]) / (p[b + 1] - p[a + 1]) + p[a]) dentro = !dentro;
  return dentro;
}

export function preparaStazione(loc, dati, centro) {
  const dx = dati.origine[0] - centro[0], dz = centro[1] - dati.origine[1];
  const st = { dx: dx, dz: dz, solidi: [] };
  const sposta = function (p) { return p.map(function (v, i) { return v + (i % 2 === 0 ? dx : dz); }); };
  st.binari = {};
  for (const b of dati.binari) {
    const p = b.p.map(function (v, i) { return i % 3 === 0 ? v + dx : (i % 3 === 1 ? v : v + dz); }), d = [0];
    for (let i = 3; i < p.length; i += 3) d.push(d[d.length - 1] + Math.hypot(p[i] - p[i - 3], p[i + 2] - p[i - 1]));
    st.binari[b.n] = { p: p, d: d, lungo: d[d.length - 1] };
  }
  st.tetti = {};
  for (const n of Object.keys(dati.tetti)) st.tetti[n] = sposta(dati.tetti[n]);
  st.sostituiti = dati.sostituiti.map(sposta);
  st.portali = dati.portali.map(function (q) { return [q[0] + dx, q[1] + dz, q[2] + dz]; });
  for (const a of dati.aree) {
    const v = new Float32Array(a.v.length);
    for (let i = 0; i < v.length; i += 3) { v[i] = a.v[i] + dx; v[i + 1] = a.v[i + 2]; v[i + 2] = a.v[i + 1] + dz; }
    loc.aree.push({ nome: a.n, superficie: a.s, v: v, i: a.i, stazione: true });
  }
  // vie pedonali tutte dentro la stazione (isole, anello attorno alle scale mobili): il pavimento c'e' gia'
  const volta = st.tetti.volta;
  loc.pedonali = loc.pedonali.filter(function (via) {
    let dentro = 0;
    for (let i = 0; i < via.p.length; i += 3) {
      const x = via.p[i], z = via.p[i + 2];
      if (loc.aree.some(function (q) { return q.stazione && nellArea(q, x, z); }) || contiene(volta, x, z)) dentro++;
    }
    // le isole corte a cavallo del bordo (salvagente tra le corsie dei bus) farebbero solo uno scalino
    const n = via.p.length / 3, corta = Math.hypot(via.p[n * 3 - 3] - via.p[0], via.p[n * 3 - 1] - via.p[2]) < 20;
    return dentro < n * (corta ? 0.3 : 0.75);
  });
  // gli alberi rilevati sul piazzale prendono il posto di quelli che cadrebbero dentro la stazione
  loc.alberi = loc.alberi.filter(function (q) { return !vicinoAllaStazione(st, q[0], q[1]); });
  for (const q of dati.alberi) loc.alberi.push([q[0] + dx, q[1] + dz, q[2]]);
  st.arredo = disponi(st);
  // le fontanelle del marciapiede 2-3 le disegna la stazione (colonnine d'acciaio, non vasche di pietra)
  const f = st.tetti.binario23, x0 = Math.min(f[0], f[4]), x1 = Math.max(f[0], f[4]), sulMarciapiede = function (q) { return q[0] > x0 && q[0] < x1 && Math.abs(q[1] + 358.4 - dz) < 6; };
  st.arredo.fontanelle = loc.fontane.filter(sulMarciapiede);
  loc.fontane = loc.fontane.filter(function (q) { return !sulMarciapiede(q); });
  loc.stazione = st;
  return st;
}
function vicinoAllaStazione(st, x, z) {
  x -= st.dx; z -= st.dz;
  return x > 1172 && x < 1470 && z > -392 && z < -326 || x > 1176 && x < 1276 && z > -392 && z < -309;
}

// --- Disposizione -------------------------------------------------------------------------------------------------
// Tutto cio' che ha una posizione e ferma la moto si decide qui, una volta sola: disegno e urti usano gli stessi numeri.
function disponi(st) {
  const a = { colonne: [], treni: [], respingenti: [], bus: [], auto: [], ringhiere: [], cabine: [] };
  const P = function (x, z) { return [x + st.dx, z + st.dz]; };
  const pieno = function (p, b, h) { st.solidi.push({ p: p, b: b, h: h }); };
  const riquadro = function (x, z, ux, uz, lungo, largo, b, h) {      // rettangolo girato, centro (x, z)
    const l = lungo / 2, m = largo / 2;
    pieno([[-l, -m], [l, -m], [l, m], [-l, m]].flatMap(function (q) { return [x + ux * q[0] - uz * q[1], z + uz * q[0] + ux * q[1]]; }), b, h);
  };
  a.riquadro = riquadro;
  for (const k of Object.keys(VOLUMI)) {
    const v = VOLUMI[k];
    pieno([[v[0], v[2]], [v[1], v[2]], [v[1], v[3]], [v[0], v[3]]].flatMap(function (q) { return telaio(st, q[0], q[1]); }), EDIFICIO.y - 0.5, EDIFICIO.y + v[4]);
  }
  pieno(st.tetti.chiosco, 203.5, 207.6);
  pieno(st.tetti.magazzino, 204.5, 206.2);
  pieno(st.tetti.scalo, 203, 214);
  // colonna: [x, z, base, cima, lato, tipo]
  const colonna = function (x, z, y0, y1, lato, tipo) {
    a.colonne.push({ x: x, z: z, y0: y0, y1: y1, lato: lato, tipo: tipo });
    riquadro(x, z, 1, 0, lato + 0.1, lato + 0.1, y0 - 0.5, y1);
  };
  // marciapiede 1: una fila di colonne in ghisa a 2,9 m dall'asse del binario
  const b1 = st.binari["1"], b2 = st.binari["2"], b3 = st.binari["3"];
  for (let x = 1212; x < 1358; x += 6.1) {
    const q = sulBinario(b1, metriDaX(b1, x + st.dx));
    colonna(q[0] - q[4] * 2.9, q[2] + q[3] * 2.9, q[1] + 0.55, 209.55, 0.2, "ghisa");
  }
  // marciapiede 2-3: una fila centrale di colonne d'acciaio con lo zoccolo di cemento
  for (let x = 1213.5; x < 1373; x += 8.35) {
    const p = st.tetti.binario23, t = (x - 1209.2) / (1375 - 1209.2);
    const z = -362.9 + (-354 + 362.9) * t;
    colonna(x + st.dx, z + st.dz, 204.8 + t * 0.6, 209.4, 0.36, "acciaio");
  }
  // galleria sulla piazza: due file
  for (let k = 0; k < 8; k++) for (const f of [0.14, 0.86]) {
    const t = 0.03 + k * 0.94 / 7;
    colonna(...P(1177.04 + (1179.26 - 1177.04) * t + 7.1 * f, -314.3 + (-356 + 314.3) * t), 203.3 + t * 1.2, 209.85, 0.22, "galleria");
  }
  // tettoia diagonale verso i bus e l'ingresso FART
  const via = [[1191.5, -355.6], [1229, -374.2], [1234.5, -375.7], [1252, -375]];
  let resto = 3;
  for (let i = 1; i < via.length; i++) {
    const l = Math.hypot(via[i][0] - via[i - 1][0], via[i][1] - via[i - 1][1]), ux = (via[i][0] - via[i - 1][0]) / l, uz = (via[i][1] - via[i - 1][1]) / l;
    for (; resto < l; resto += 6) for (const m of [-1.4, 1.4]) colonna(...P(via[i - 1][0] + ux * resto - uz * m, via[i - 1][1] + uz * resto + ux * m), 204.7, 209.35, 0.2, "galleria");
    resto -= l;
  }
  // ingresso della ferrovia FART: quattro colonne alte, il portale blu e la volta di vetro sopra le scale mobili
  for (const q of [[1254.8, -374.4], [1255.1, -381.3], [1263, -373.9], [1263.4, -380.9]]) colonna(...P(...q), 204.7, 210.7, 0.24, "galleria");
  pieno(st.tetti.volta, 204, 208);
  // respingenti in testa ai binari
  for (const n of ["1", "2", "3", "4", "5"]) {
    const b = st.binari[n], q = sulBinario(b, n === "1" ? 3.2 : 2.6);
    a.respingenti.push(q);
    riquadro(q[0], q[2], q[3], q[4], 3.2, 2.4, q[1] - 1, q[1] + 1.5);
  }
  // treni in sosta: TILO al binario 3, Treno Gottardo (rame) al binario 2, come nella foto aerea
  const treno = function (b, x, carrozze, lungo, tipo) {
    let s = metriDaX(b, x + st.dx);
    for (let k = 0; k < carrozze; k++, s += lungo) {
      const q = sulBinario(b, s + 0.15), r = sulBinario(b, s + lungo - 0.15);
      const l = Math.hypot(r[0] - q[0], r[2] - q[2]), c = { x: (q[0] + r[0]) / 2, y: (q[1] + r[1]) / 2 + 0.18, z: (q[2] + r[2]) / 2, ux: (r[0] - q[0]) / l, uz: (r[2] - q[2]) / l, lungo: l, tipo: tipo, capo: k === 0 ? -1 : (k === carrozze - 1 ? 1 : 0) };
      a.treni.push(c);
      riquadro(c.x, c.z, c.ux, c.uz, l + 0.3, 2.85, c.y - 1, c.y + 4);
    }
  };
  treno(b3, 1241.5, 4, 18.5, "tilo");
  treno(b2, 1219, 8, 18.8, "rame");
  // bus alle fermate del piazzale
  for (const [x, z, gradi, tipo] of [[1207.6, -369.3, 27, "fart"], [1231.5, -385.2, 27, "fart"], [1300, -379.6, 3, "posta"]]) {
    const r = gradi * Math.PI / 180, lungo = tipo === "fart" ? 17.8 : 12, q = P(x, z);
    a.bus.push({ x: q[0], z: q[1], ux: Math.cos(r), uz: -Math.sin(r), lungo: lungo, tipo: tipo });
    riquadro(q[0], q[1], Math.cos(r), -Math.sin(r), lungo, 2.55, 203, 209);
  }
  // cabine d'attesa di vetro sul marciapiede 2-3 e ascensori in fondo ai marciapiedi
  for (const [x, z, lungo, largo, alto] of [[1246, -361.1, 7.5, 2.3, 2.6], [1296, -358.4, 7.5, 2.3, 2.6], [1348, -355.6, 7.5, 2.3, 2.6]]) {
    const q = P(x, z);
    a.cabine.push({ x: q[0], z: q[1], lungo: lungo, largo: largo, alto: alto });
    riquadro(q[0], q[1], 0.9985, 0.0545, lungo, largo, 204, 208);
  }
  a.ascensori = [P(1444.8, -332), P(1448.3, -349.6)];
  for (const q of a.ascensori) riquadro(q[0], q[1], 1, 0, 3.1, 2.5, 203, 209);
  // ringhiere: testa dei binari e muretto verso il binario 4
  a.ringhiere.push([1205.6, -352.6, 1205.6, -355.2, 1209, -356.2, 1209, -359.2].map(function (v, i) { return v + (i % 2 === 0 ? st.dx : st.dz); }));
  a.ringhiere.push([1230.4, -365, 1231, -368.4, 1237.5, -372.6, 1252.5, -372.2, 1296, -370.2].map(function (v, i) { return v + (i % 2 === 0 ? st.dx : st.dz); }));
  for (const r of a.ringhiere) for (let i = 0; i + 3 < r.length; i += 2) {
    const l = Math.hypot(r[i + 2] - r[i], r[i + 3] - r[i + 1]);
    riquadro((r[i] + r[i + 2]) / 2, (r[i + 1] + r[i + 3]) / 2, (r[i + 2] - r[i]) / l, (r[i + 3] - r[i + 1]) / l, l, 0.2, 203.5, 206);
  }
  // posteggio: file di stalli [x0, z0, x1, z1, profondita' (verso nord se negativa)]
  a.stalli = [[1284, -400.4, 1350, -397.4, -5], [1304, -390.8, 1356, -388, -5], [1300, -390.6, 1356, -387.6, 5], [1366, -391.6, 1434, -387.4, -5],
    [1372, -382.2, 1428, -378.6, -5], [1372, -381.8, 1428, -378.2, 5]].map(function (q) { return [q[0] + st.dx, q[1] + st.dz, q[2] + st.dx, q[3] + st.dz, q[4]]; });
  a.stalliPiazza = [1185, -311.6, 1212.6, -324.3, 4.8].map(function (v, i) { return i === 4 ? v : v + (i % 2 === 0 ? st.dx : st.dz); });
  let seme = 11;
  const caso = function () { seme = (seme * 16807) % 2147483647; return seme / 2147483647; };
  for (const q of a.stalli.concat([a.stalliPiazza])) {
    const l = Math.hypot(q[2] - q[0], q[3] - q[1]), ux = (q[2] - q[0]) / l, uz = (q[3] - q[1]) / l;
    for (let s = 1.25; s < l - 1; s += 2.5) {
      if (caso() < 0.32) continue;
      const m = q[4] / 2, x = q[0] + ux * s - uz * m, z = q[1] + uz * s + ux * m, verso = caso() < 0.8 ? 1 : -1;
      a.auto.push({ x: x, z: z, ux: -uz * verso, uz: ux * verso, colore: Math.floor(caso() * 7), s: 0.94 + caso() * 0.1 });
      riquadro(x, z, -uz, ux, 4.2, 1.75, 203, 207);
    }
  }
  // aiuola rotonda in mezzo alla piazza
  a.aiuola = P(1242.2, -314.2);
  riquadro(a.aiuola[0], a.aiuola[1], 0.7071, 0.7071, 3.4, 3.4, 203, 204.6);
  a.palma = P(1171.6, -304.6);
  riquadro(a.palma[0], a.palma[1], 1, 0, 0.9, 0.9, 200, 210);
  a.bandiere = [[1174.2, -309], [1173.4, -312.8], [1173.6, -317], [1173.8, -321.2], [1174, -325.4]].map(function (q) { return P(q[0], q[1]); });
  return a;
}

// --- Edifici --------------------------------------------------------------------------------------------------------
// I volumi generici dei dati lasciano il posto al modello; quello che e' pieno resta nella lista solo per gli urti
// (e per la sagoma da lontano e la mappa): "invisibile" dice a edifici.js di non disegnarlo.
export function sostituisciEdifici(st, edifici) {
  const prima = edifici.lista.length;
  edifici.lista = edifici.lista.filter(function (e) {
    return !st.sostituiti.some(function (q) {
      for (let k = 0; k < e.p.length; k += 2) {
        let vicino = false;
        for (let j = 0; j < q.length && !vicino; j += 2) vicino = Math.hypot(e.p[k] - q[j], e.p[k + 1] - q[j + 1]) < 0.35;
        if (!vicino) return false;
      }
      return true;
    });
  });
  const tolti = prima - edifici.lista.length;
  for (const s of st.solidi) edifici.lista.push({ p: s.p, b: s.b, h: s.h, c: 0, t: 0, k: 0, invisibile: true });
  return tolti;
}

// Il tratto di ferrovia dei dati e' uno di quelli ridisegnati qui? (tutti i punti a meno di 2,5 m dai binari veri)
export function binarioDellaStazione(st, p) {
  for (let i = 0; i < p.length; i += 3) {
    let vicino = false;
    for (const n of Object.keys(st.binari)) {
      const q = st.binari[n].p;
      for (let k = 0; k + 5 < q.length && !vicino; k += 3) {      // distanza dal pezzo di binario, non dai suoi punti
        const bx = q[k + 3] - q[k], bz = q[k + 5] - q[k + 2], t = Math.min(1, Math.max(0, ((p[i] - q[k]) * bx + (p[i + 2] - q[k + 2]) * bz) / (bx * bx + bz * bz || 1)));
        vicino = Math.hypot(q[k] + bx * t - p[i], q[k + 2] + bz * t - p[i + 2]) < 2.5;
      }
      if (vicino) break;
    }
    if (!vicino) return false;
  }
  return true;
}
