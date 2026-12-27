// ZONE VIETATE della distribuzione procedurale: binari, torrenti, fiumi e stagni.
// (Strade, edifici, piazze e lago hanno gia' le loro funzioni: stradaVicina, dentroEdificio, pavimentatoLocarno, livello_lago.)
// Si prepara una volta a mondo caricato (istanze.js); finche' non c'e', niente e' vietato.

const CELLA = 60;
let binari = null, torrenti = null, stagni = null;

function griglia() { return { celle: new Map(), seg: [] }; }
function chiave(ix, iz) { return ix * 20011 + iz; }

function aggiungiSegmento(g, ax, az, bx, bz, mezza) {
  const n = g.seg.length;
  g.seg.push(ax, az, bx, bz, mezza);
  const x0 = Math.floor((Math.min(ax, bx) - mezza) / CELLA), x1 = Math.floor((Math.max(ax, bx) + mezza) / CELLA);
  const z0 = Math.floor((Math.min(az, bz) - mezza) / CELLA), z1 = Math.floor((Math.max(az, bz) + mezza) / CELLA);
  for (let ix = x0; ix <= x1; ix++) for (let iz = z0; iz <= z1; iz++) {
    const k = chiave(ix, iz);
    let l = g.celle.get(k);
    if (!l) { l = []; g.celle.set(k, l); }
    l.push(n);
  }
}

// Distanza dal bordo (0 o negativa = sopra) del segmento piu' vicino, al massimo "raggio" (< 60 m)
function distanza(g, x, z, raggio) {
  let d = raggio;
  if (!g) return d;
  const x0 = Math.floor((x - raggio) / CELLA), x1 = Math.floor((x + raggio) / CELLA);
  const z0 = Math.floor((z - raggio) / CELLA), z1 = Math.floor((z + raggio) / CELLA);
  const s = g.seg;
  for (let ix = x0; ix <= x1; ix++) for (let iz = z0; iz <= z1; iz++) {
    const l = g.celle.get(chiave(ix, iz));
    if (!l) continue;
    for (const n of l) {
      const ax = s[n], az = s[n + 1], bx = s[n + 2] - ax, bz = s[n + 3] - az;
      const q = bx * bx + bz * bz;
      const t = q > 0 ? Math.min(1, Math.max(0, ((x - ax) * bx + (z - az) * bz) / q)) : 0;
      const v = Math.hypot(x - ax - bx * t, z - az - bz * t) - s[n + 4];
      if (v < d) d = v;
    }
  }
  return d;
}

export function preparaZone(mondo) {
  binari = griglia();
  torrenti = griglia();
  stagni = [];
  for (const f of (mondo.trasporti && mondo.trasporti.ferrovie) || []) {
    if (f.g) continue;
    for (let i = 0; i + 5 < f.p.length; i += 3) aggiungiSegmento(binari, f.p[i], f.p[i + 2], f.p[i + 3], f.p[i + 5], 1.7);
  }
  const st = mondo.strade && mondo.strade.locarno && mondo.strade.locarno.stazione;
  if (st && st.binari) for (const b of Object.values(st.binari)) {
    for (let i = 0; i + 5 < b.p.length; i += 3) aggiungiSegmento(binari, b.p[i], b.p[i + 2], b.p[i + 3], b.p[i + 5], 1.8);
  }
  const acqua = mondo.acqua || { fiumi: [], poligoni: [] };
  for (const f of acqua.fiumi) for (let i = 0; i + 3 < f.p.length; i += 2) aggiungiSegmento(torrenti, f.p[i], f.p[i + 1], f.p[i + 2], f.p[i + 3], f.w / 2);
  for (const p of acqua.poligoni) {
    let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity;
    for (let i = 0; i < p.o.length; i += 2) {
      x0 = Math.min(x0, p.o[i]); x1 = Math.max(x1, p.o[i]);
      z0 = Math.min(z0, p.o[i + 1]); z1 = Math.max(z1, p.o[i + 1]);
    }
    stagni.push({ x0: x0, x1: x1, z0: z0, z1: z1, o: p.o, f: p.f || [] });
    // anche la riva conta come "vicino a un torrente"
    for (let i = 0; i < p.o.length; i += 2) {
      const j = (i + 2) % p.o.length;
      aggiungiSegmento(torrenti, p.o[i], p.o[i + 1], p.o[j], p.o[j + 1], 0);
    }
  }
}

function dentro(p, x, z) {
  let si = false;
  for (let a = 0, b = p.length - 2; a < p.length; b = a, a += 2) {
    if ((p[a + 1] > z) !== (p[b + 1] > z) && x < (p[b] - p[a]) * (z - p[a + 1]) / (p[b + 1] - p[a + 1]) + p[a]) si = !si;
  }
  return si;
}

// Metri dal binario piu' vicino (bordo del pietrisco)
export function distanzaBinari(x, z, raggio) { return distanza(binari, x, z, raggio); }
// Metri dalla riva del torrente, fiume o stagno piu' vicino (dentro un nastro: negativo)
export function distanzaTorrente(x, z, raggio) { return distanza(torrenti, x, z, raggio); }
// Dentro un fiume largo o uno stagno?
export function dentroAcqua(x, z) {
  if (!stagni) return false;
  for (const s of stagni) {
    if (x < s.x0 || x > s.x1 || z < s.z0 || z > s.z1 || !dentro(s.o, x, z)) continue;
    let buco = false;
    for (const f of s.f) if (dentro(f, x, z)) { buco = true; break; }
    if (!buco) return true;
  }
  return false;
}
// Punto vietato a ogni oggetto naturale: binari (con margine) e acqua
export function vietato(x, z, margine) {
  return distanza(binari, x, z, margine + 2) < margine || distanza(torrenti, x, z, 1) < 0.4 || dentroAcqua(x, z);
}
