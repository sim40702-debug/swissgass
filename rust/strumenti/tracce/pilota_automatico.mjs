// Pilota automatico per registrare le tracce: segue un percorso con i soli tasti della tastiera.
// Serve solo a produrre comandi sensati; nella traccia restano i tasti, non il pilota.

const chiave = (x, z) => Math.round(x * 2) + "," + Math.round(z * 2);

// Percorso piu' corto sulla rete tra i punti di passaggio dati ([x, z], ...): elenco di punti [x, z]
export function percorso(strade, tappe, filtro) {
  const nodi = new Map();
  strade.lista.forEach(function (s, n) {
    if (s.riemp || (filtro && !filtro(s))) return;
    const p = s.p;
    for (let i = 0; i + 5 < p.length; i += 3) {
      const a = chiave(p[i], p[i + 2]), b = chiave(p[i + 3], p[i + 5]), l = Math.hypot(p[i + 3] - p[i], p[i + 5] - p[i + 2]);
      if (!nodi.has(a)) nodi.set(a, { x: p[i], z: p[i + 2], v: [] });
      if (!nodi.has(b)) nodi.set(b, { x: p[i + 3], z: p[i + 5], v: [] });
      nodi.get(a).v.push([b, l]); nodi.get(b).v.push([a, l]);
    }
  });
  const vicino = function (x, z) {
    let m = null, d = Infinity;
    for (const [k, n] of nodi) { const e = Math.hypot(n.x - x, n.z - z); if (e < d) { d = e; m = k; } }
    return m;
  };
  const punti = [];
  for (let t = 0; t + 1 < tappe.length; t++) {
    const da = vicino(...tappe[t]), a = vicino(...tappe[t + 1]);
    const dist = new Map([[da, 0]]), prima = new Map(), fatti = new Set(), coda = [[0, da]];
    while (coda.length > 0) {
      let k = 0;
      for (let i = 1; i < coda.length; i++) if (coda[i][0] < coda[k][0]) k = i;
      const [d, n] = coda.splice(k, 1)[0];
      if (fatti.has(n)) continue;
      fatti.add(n);
      if (n === a) break;
      for (const [v, l] of nodi.get(n).v) if (d + l < (dist.get(v) ?? Infinity)) { dist.set(v, d + l); prima.set(v, n); coda.push([d + l, v]); }
    }
    if (!dist.has(a)) throw new Error("Percorso non trovato: tappa " + t);
    const pezzo = [];
    for (let n = a; n !== undefined; n = prima.get(n)) pezzo.push([nodi.get(n).x, nodi.get(n).z]);
    pezzo.reverse();
    punti.push(...(punti.length > 0 ? pezzo.slice(1) : pezzo));
  }
  return punti;
}

// Ritorna una funzione (moto, t) -> tasti. "velocita" = massimo in m/s; in curva rallenta da solo.
export function segui(punti, velocita, laterale = 5) {
  let i = 0;
  return function (m) {
    while (i + 1 < punti.length && Math.hypot(punti[i + 1][0] - m.x, punti[i + 1][1] - m.z) < Math.hypot(punti[i][0] - m.x, punti[i][1] - m.z)) i++;
    const v = Math.max(m.velocita, 0);
    // punto da mirare: piu' lontano se si va forte
    const mira = function (metri) {
      let j = i, fatti = 0;
      while (j + 1 < punti.length && fatti < metri) { fatti += Math.hypot(punti[j + 1][0] - punti[j][0], punti[j + 1][1] - punti[j][1]); j++; }
      return punti[j];
    };
    const errore = function (p) {
      let e = Math.atan2(-(p[0] - m.x), -(p[1] - m.z)) - m.angolo;
      while (e > Math.PI) e -= 2 * Math.PI;
      while (e < -Math.PI) e += 2 * Math.PI;
      return e;
    };
    const guarda = 4 + v * 0.45, e = errore(mira(guarda));
    // velocita' voluta: dalla curva che si vede tra poco
    let voluta = velocita;
    for (const f of [1, 2, 3.5]) {
      const d = guarda * f, r = d / (2 * Math.abs(Math.sin(Math.min(1.5, Math.abs(errore(mira(d)))))) + 1e-6);
      voluta = Math.min(voluta, Math.max(4, Math.sqrt(laterale * r)));
    }
    const curva = 2 * Math.sin(e) / guarda;                    // quanto si deve curvare
    const pieno = Math.min(2.4 * Math.min(1, v / 3) / (1 + v * 0.05), 8.2 / Math.max(v, 1)) / Math.max(v, 0.5);
    const sterzo = Math.max(-1, Math.min(1, curva / pieno));
    const fine = i + 2 >= punti.length;
    return {
      sinistra: sterzo > m.sterzoDolce + 0.03 && sterzo > 0.02, destra: sterzo < m.sterzoDolce - 0.03 && sterzo < -0.02,
      su: !fine && v < voluta - 0.3, giu: (fine && v > 0.5) || v > voluta + 1.5
    };
  };
}
