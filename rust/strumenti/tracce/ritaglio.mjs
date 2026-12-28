// Scrive un mondo (o solo il pezzo attorno ai punti visitati) in una forma che le prove in Rust sanno leggere.
// Le quote del terreno sono quelle della griglia originale (3,937 m a Locarno), bit per bit.

const LATO = 16;          // blocchi di terreno da 16 x 16 punti
const f32 = (v) => Math.fround(v);

function blocchiTerreno(t, chiavi) {
  const base64 = (r0, c0) => {
    const q = new Float32Array(LATO * LATO).fill(NaN);
    for (let r = 0; r < LATO; r++) for (let c = 0; c < LATO; c++) if (r0 + r < t.righe && c0 + c < t.colonne) q[r * LATO + c] = t.quote[(r0 + r) * t.colonne + c0 + c];
    if (q.every((v) => v === q[0])) return q[0];      // tutto piatto: basta un numero
    return Buffer.from(q.buffer).toString("base64");
  };
  return { colonne: t.colonne, righe: t.righe, passo: t.passo, metaX: t.metaX, metaZ: t.metaZ, livelloLago: t.info.livello_lago,
    lato: LATO, blocchi: chiavi.map(([r, c]) => [r, c, base64(r * LATO, c * LATO)]) };
}
const unaStrada = (s, grado) => ({ n: s.n || "", p: s.p, w: s.w, ww: s.ww || [], g: s.g ? 1 : 0, b: s.b ? 1 : 0, riemp: s.riemp ? 1 : 0, superficie: s.superficie || "asfalto", grado, pontile: s.pontile ? 1 : 0 });
const unEdificio = (e) => ({ p: e.p, b: e.b, h: e.h, portici: (e.portici || []).map((q) => [q.lato, q.y]) });

export function tuttoIntero(m) {
  const t = m.terreno, chiavi = [];
  for (let r = 0; r * LATO < t.righe; r++) for (let c = 0; c * LATO < t.colonne; c++) chiavi.push([r, c]);
  return { dettaglio: m.strade.locarno ? 1 : 0, terreno: blocchiTerreno(t, chiavi), strade: m.strade.lista.map((s, i) => unaStrada(s, m.strade.grado[i])),
    pedonali: [], piazze: [], marciapiedi: [], edifici: m.edifici.lista.map(unEdificio) };
}

export function ritaglia(m, punti) {
  const t = m.terreno, loc = m.strade.locarno;
  const terra = new Map(), stradeOk = new Set(), suolo = new Set(), vie = new Set(), case_ = new Set();
  for (let i = 0; i < punti.length; i += 2) {
    const x = punti[i], z = punti[i + 1];
    for (const dx of [-4, 4]) for (const dz of [-4, 4]) {
      const c = Math.floor((x + dx + t.metaX) / t.passo), r = Math.floor((z + dz + t.metaZ) / t.passo);
      for (const a of [0, 1]) for (const b of [0, 1]) { const k = [Math.floor((r + a) / LATO), Math.floor((c + b) / LATO)]; terra.set(k.join(), k); }
      suolo.add(Math.floor((x + dx) / 4) * 100003 + Math.floor((z + dz) / 4));
    }
    suolo.add(Math.floor(x / 4) * 100003 + Math.floor(z / 4));
    const cx = Math.floor(x / 40), cz = Math.floor(z / 40);
    for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) {
      for (const [s] of m.strade.griglia.get((cx + a) + "," + (cz + b)) || []) stradeOk.add(s);
      for (const [v] of loc.vie.get((cx + a) * 100003 + cz + b) || []) vie.add(v);
      for (const e of m.edifici.griglia.get((cx + a) + "," + (cz + b)) || []) case_.add(e);
    }
  }
  // triangoli delle celle visitate, nell'ordine in cui il gioco li ha registrati
  const triangoli = (griglia) => {
    const visti = new Set(), ris = [];
    for (const [k, lista] of griglia) if (suolo.has(k)) for (const q of lista) if (!visti.has(q)) { visti.add(q); ris.push(q); }
    return ris;
  };
  const ordine = new Map(loc.aree.map((a, i) => [a, i]));
  const perArea = new Map();
  for (const q of triangoli(loc.triangoli)) { const i = ordine.get(q[9]); if (!perArea.has(i)) perArea.set(i, []); perArea.get(i).push(...q.slice(0, 9)); }
  const numeri = [...stradeOk].sort((a, b) => a - b);
  return {
    dettaglio: 1, terreno: blocchiTerreno(t, [...terra.values()].sort((a, b) => a[0] - b[0] || a[1] - b[1])),
    strade: numeri.map((i) => unaStrada(m.strade.lista[i], m.strade.grado[i])),
    pedonali: loc.pedonali.concat(loc.moli).filter((v) => vie.has(v)).map((v) => unaStrada(v, 0)),
    piazze: [...perArea.keys()].sort((a, b) => a - b).map((i) => ({ nome: loc.aree[i].nome || "", superficie: loc.aree[i].superficie, v: perArea.get(i).map(f32) })),
    marciapiedi: triangoli(loc.marciapiedi).flatMap((q) => q.slice(0, 9)),
    edifici: [...case_].sort((a, b) => a - b).map((i) => unEdificio(m.edifici.lista[i]))
  };
}
