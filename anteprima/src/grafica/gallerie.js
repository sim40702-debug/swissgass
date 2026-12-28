// GALLERIE: quando la telecamera e' dentro una galleria e fuori non si puo' vedere niente, il mondo esterno non si
// disegna e non si costruisce. Restano solo tubo, portali, lampade, asfalto e righe della galleria, moto, luci, particelle.
// Parametri e spiegazioni: docs/grafica/gallerie.md.
//
// gioco.js divide la scena in tre gruppi (ctx.gruppi): "esterno" (terreno, cielo, edifici, alberi, ...), "strade" e "opere"
// (tubi, portali, piloni). In profondita' si spengono tutti e tre e si accende "interno": copie delle sole parti che stanno
// dentro le gallerie, con gli stessi materiali (stessa immagine, nessun programma nuovo da compilare).
//
// CONTRATTO: creaGallerie(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "gallerie" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato e PRIMA del primo disegno
//   cantiere(moto, x, z)     ogni fotogramma, prima delle chiamate aggiorna... del mondo: ritorna { sospeso, x, z } =
//                            se costruire e attorno a quale punto (vicino all'uscita: attorno all'uscita, in anticipo)
//   aggiorna(stato)          ogni fotogramma, con la telecamera a posto e prima del disegno: accende e spegne
//   profondo                 true = l'esterno e' spento

import * as THREE from "three";
import { effettoAttivo, livello } from "./effetti.js";
import { quotaTerreno } from "../terreno.js";

// vista         metri dall'apertura entro cui l'esterno si disegna (se l'apertura e' inquadrata e la curva non la copre)
// velo          [pieno, trasparente] metri: la "luce in fondo" copre l'apertura oltre il primo, sparisce sotto il secondo
// anticipo      secondi di strada prima dell'uscita in cui si ricomincia a costruire il mondo (alla velocita' della moto)
// anticipoMin/Max  gli stessi limiti in metri
// raggioStrade  metri di strade che si costruiscono comunque attorno alla moto quando il resto e' sospeso
// riscalda      carica un po' alla volta sulla scheda video il mondo costruito mentre era spento (vedi scalda, in fondo)
// E' un guadagno puro: uguale per tutti i livelli (livello() prende la riga piu' vicina verso il basso).
export const PRESET = {
  bassa: { vista: 240, velo: [215, 110], anticipo: 20, anticipoMin: 600, anticipoMax: 2000, raggioStrade: 1500, riscalda: true }
};

const LUNGA_MIN = 120;       // m: sotto questa lunghezza (somma dei tratti collegati) la galleria resta com'e' sempre stata
const RAGGIUNGE = 2600;      // m: fin dove ogni punto conosce le sue aperture (piu' di anticipoMax)
const ALTEZZA = 5;           // m: altezza della volta (ALTEZZA_GALLERIA di opere.js)
const CELLA = 32;            // m: griglia dei tratti di galleria
const PIASTRELLA = 300;      // m: le copie del tubo sono divise in pezzi cosi' (culling)
const DISSOLVE = 0.5;        // s: velo e ombre non cambiano mai di colpo

const chiave = function (ix, iz) { return (ix + 20000) * 40000 + iz + 20000; };

export function creaGallerie(ctx) {
  const gruppi = ctx.gruppi || null;
  const g = {
    attivo: false, profondo: false, preset: PRESET.bassa, aperture: [], punti: 0, interno: new THREE.Group(),
    // per le prove: dove si trova la telecamera e quanto dista la prima apertura
    stato: { dentro: false, distanza: Infinity, sospeso: false, ombre: 1, uscita: -1, inCoda: 0, scaldati: 0 }
  };
  g.interno.name = "interno-gallerie";
  g.interno.visible = false;

  let rec = [];                  // una voce per tratto di galleria (strade.lista con g)
  const perStrada = new Map();   // indice della strada -> voce
  const griglia = new Map();     // cella -> [voce, segmento, voce, segmento, ...]
  let strade = null, pezzi = [];
  const reti = [];               // rete (tratti collegati) -> gruppo con le copie
  let mondo = null;

  g.imposta = function (chiaveQ) {
    g.preset = livello(PRESET, chiaveQ);
    g.attivo = !!gruppi && effettoAttivo("gallerie");
  };

  // --- Dati, una volta sola --------------------------------------------------------------------------------------
  g.prepara = function (cose) {
    if (!gruppi) return;
    mondo = cose;
    strade = cose.strade;
    preparaTratti(cose.terreno);
    preparaAperture();
    ctx.scena.add(g.interno, caldo);
    for (const r of reti) { r.gruppo.visible = false; g.interno.add(r.gruppo); }
    copiaOpere();
    pezzi = [];
    if (strade.disegno) {
      for (const p of strade.disegno.pezzi) {
        const di = new Set();
        for (const i of p.indici) if (perStrada.has(i) && perStrada.get(i).rete >= 0) di.add(perStrada.get(i).rete);
        if (di.size > 0) pezzi.push({ pezzo: p, reti: di, visto: null, copie: [], coda: null, monco: false });
      }
    }
    guardaPezzi(Infinity);
  };

  function preparaTratti(terreno) {
    let base = 0;
    strade.lista.forEach(function (s, indice) {
      const n = s.p.length / 3;
      if (!s.g || n < 2) return;
      const alta = s.alta || ALTEZZA;
      const r = { p: s.p, n: n, meta: s.w / 2 + 1, larga: s.w / 2, alta: alta, base: base, primo: 0, ultimo: n - 1, rete: -1, corta: !!s.alta, lunga: 0 };
      // dove comincia davvero il tubo: stessa regola di aggiungiOpere (opere.js)
      if (!s.alta) {
        const p = s.p;
        const coperto = function (i) { return quotaTerreno(terreno, p[i * 3], p[i * 3 + 2]) >= p[i * 3 + 1] + alta - 1; };
        const passo = function (i) { return Math.hypot(p[i * 3 + 3] - p[i * 3], p[i * 3 + 5] - p[i * 3 + 2]); };
        let fatta = 0;
        while (r.primo < n - 3 && fatta < 40 && !coperto(r.primo)) fatta += passo(r.primo++);
        fatta = 0;
        while (r.ultimo > r.primo + 2 && fatta < 40 && !coperto(r.ultimo)) fatta += passo(--r.ultimo);
        if (!coperto(r.primo) || !coperto(r.ultimo)) { r.primo = 0; r.ultimo = n - 1; }
      }
      base += n;
      rec.push(r);
      perStrada.set(indice, r);
      for (let i = 0; i < n - 1; i++) {
        const x0 = s.p[i * 3], z0 = s.p[i * 3 + 2], x1 = s.p[i * 3 + 3], z1 = s.p[i * 3 + 5];
        if (i >= r.primo && i < r.ultimo) r.lunga += Math.hypot(x1 - x0, z1 - z0);
        const m = r.meta + 5;
        for (let ix = Math.floor((Math.min(x0, x1) - m) / CELLA); ix <= Math.floor((Math.max(x0, x1) + m) / CELLA); ix++) {
          for (let iz = Math.floor((Math.min(z0, z1) - m) / CELLA); iz <= Math.floor((Math.max(z0, z1) + m) / CELLA); iz++) {
            const k = chiave(ix, iz);
            let l = griglia.get(k);
            if (!l) { l = []; griglia.set(k, l); }
            l.push(r, i);
          }
        }
      }
    });
    g.punti = base;
  }

  // Aperture (i capi del tubo che danno all'aperto), reti (tratti collegati sotto terra) e, per ogni punto, le aperture
  // raggiungibili con la distanza lungo la strada e se in linea retta l'apertura si vede o la copre la curva.
  function preparaAperture() {
    const vicini = new Map();    // punto -> [punto, metri, ...] collegamenti tra tratti diversi
    const collega = function (a, b, d) {
      for (const [k, v] of [[a, b], [b, a]]) { let l = vicini.get(k); if (!l) { l = []; vicini.set(k, l); } l.push(v, d); }
    };
    const capi = [];
    for (const r of rec) {
      if (r.corta) continue;
      for (const [i, vero, verso] of [[r.primo, 0, -1], [r.ultimo, r.n - 1, 1]]) {
        let unito = false;
        // il capo tocca un'altra galleria (in un punto qualsiasi)? Solo se il tubo arriva davvero fino al nodo
        if (i === vero) {
          const x = r.p[i * 3], y = r.p[i * 3 + 1], z = r.p[i * 3 + 2];
          for (const o of rec) {
            if (o === r || o.corta) continue;
            for (let k = o.primo; k <= o.ultimo; k++) {
              const d = Math.hypot(o.p[k * 3] - x, o.p[k * 3 + 1] - y, o.p[k * 3 + 2] - z);
              if (d < 2.5) { collega(r.base + i, o.base + k, d); unito = true; break; }
            }
          }
        }
        if (!unito) capi.push([r, i, verso]);
      }
    }
    // reti di tratti collegati
    const diPunto = new Array(g.punti);
    for (const r of rec) for (let i = 0; i < r.n; i++) diPunto[r.base + i] = r;
    const contigui = new Map(rec.map(function (r) { return [r, []]; }));
    for (const [k, l] of vicini) for (let q = 0; q < l.length; q += 2) contigui.get(diPunto[k]).push(diPunto[l[q]]);
    for (const r of rec) {
      if (r.corta || r.rete !== -1) continue;
      const rete = { lunga: 0, gruppo: new THREE.Group() }, insieme = [], coda = [r];
      r.rete = reti.length;
      while (coda.length) {
        const q = coda.pop();
        insieme.push(q);
        rete.lunga += q.lunga;
        for (const o of contigui.get(q)) if (o.rete === -1) { o.rete = r.rete; coda.push(o); }
      }
      if (rete.lunga < LUNGA_MIN) for (const q of insieme) q.rete = -2; else reti.push(rete);
    }
    // ogni punto: [{ a: apertura, d: metri, vista }]
    g.perPunto = new Array(g.punti).fill(null);
    for (const [r, i, verso] of capi) {
      if (r.rete < 0) continue;
      const a = creaApertura(r, i, verso);
      g.aperture.push(a);
      raggiungi(a, r.base + i, vicini, diPunto);
    }
  }

  function raggiungi(a, partenza, vicini, diPunto) {
    const dist = new Map([[partenza, 0]]), padre = new Map(), coda = [[0, partenza]];
    while (coda.length) {
      coda.sort(function (p, q) { return q[0] - p[0]; });
      const [d, k] = coda.pop();
      if (d > dist.get(k)) continue;
      const r = diPunto[k], i = k - r.base;
      let l = g.perPunto[k];
      if (!l) { l = []; g.perPunto[k] = l; }
      l.push({ a: a, d: d, vista: d < 420 && siVede(a, k, padre, diPunto) });
      const prova = function (o, passo) {
        const nd = d + passo;
        if (nd > RAGGIUNGE || (dist.has(o) && dist.get(o) <= nd)) return;
        dist.set(o, nd);
        padre.set(o, k);
        coda.push([nd, o]);
      };
      const lungo = function (j) { return Math.hypot(r.p[j * 3] - r.p[i * 3], r.p[j * 3 + 2] - r.p[i * 3 + 2]); };
      if (i > r.primo) prova(k - 1, lungo(i - 1));
      if (i < r.ultimo) prova(k + 1, lungo(i + 1));
      const altri = vicini.get(k);
      if (altri) for (let q = 0; q < altri.length; q += 2) prova(altri[q], altri[q + 1]);
    }
  }

  // C'e' almeno un raggio dal punto k (qualsiasi posizione nella sezione) all'apertura che non tocca le pareti?
  // Scarti laterali "s" all'apertura e "t" al punto: ogni sezione intermedia taglia il quadrato delle scelte possibili.
  function siVede(a, k, padre, diPunto) {
    const punti = [];
    for (let q = k; q !== undefined; q = padre.get(q)) { const r = diPunto[q], i = (q - r.base) * 3; punti.push(r.p[i], r.p[i + 2], r.meta + 1); }
    const n = punti.length / 3;
    if (n < 4) return true;
    const x0 = punti[0], z0 = punti[1];
    const cx = punti[(n - 1) * 3] - x0, cz = punti[(n - 1) * 3 + 1] - z0, l = Math.hypot(cx, cz) || 1;
    const m = a.meta + 1;
    let poli = [[-m, -m], [m, -m], [m, m], [-m, m]];
    for (let j = 1; j < n - 1; j++) {
      const px = punti[j * 3] - x0, pz = punti[j * 3 + 1] - z0;
      const f = (px * cx + pz * cz) / (l * l), scarto = (px * -cz + pz * cx) / l, larga = punti[j * 3 + 2];
      for (const segno of [1, -1]) {
        // segno * ((1 - f) s + f t - scarto) <= larga
        const valore = function (v) { return segno * ((1 - f) * v[0] + f * v[1] - scarto) - larga; };
        const nuovo = [];
        for (let q = 0; q < poli.length; q++) {
          const u = poli[q], w = poli[(q + 1) % poli.length], vu = valore(u), vw = valore(w);
          if (vu <= 0) nuovo.push(u);
          if ((vu < 0 && vw > 0) || (vu > 0 && vw < 0)) { const c = vu / (vu - vw); nuovo.push([u[0] + (w[0] - u[0]) * c, u[1] + (w[1] - u[1]) * c]); }
        }
        if (nuovo.length === 0) return false;
        poli = nuovo;
      }
    }
    return true;
  }

  // L'apertura con il suo velo: la luce che si vede in fondo alla galleria. In basso piu' scuro (terreno), in alto il cielo.
  function creaApertura(r, i, verso) {
    const p = r.p, a = Math.max(i - 1, 0) * 3, b = Math.min(i + 1, r.n - 1) * 3;
    let dx = p[b] - p[a], dz = p[b + 2] - p[a + 2];
    const l = Math.hypot(dx, dz) || 1;
    dx = dx / l * verso; dz = dz / l * verso;          // verso l'esterno
    const x = p[i * 3], y = p[i * 3 + 1], z = p[i * 3 + 2];
    const pos = [], col = [], m = r.meta + 0.4, fx = x + dx * 0.75, fz = z + dz * 0.75;
    const metti = function (lato, alto) {
      pos.push(fx - dz * lato, y + alto, fz + dx * lato);
      const h = Math.min(1, Math.max(0, (alto - 0.8) / (r.alta - 1.6))), c = 0.42 + 0.68 * h * h * (3 - 2 * h);
      col.push(c * (1 - 0.06 * (1 - h)), c, c * (1 - 0.18 * (1 - h)));
    };
    const FASCE = 8, bordo = function (h) {            // mezza larghezza dell'arco all'altezza h
      const spalla = r.alta - 2.4;
      return h <= spalla ? m : m * Math.sqrt(Math.max(0, 1 - Math.pow((h - spalla) / 2.6, 2)));
    };
    for (let k = 0; k < FASCE; k++) {
      const h0 = -0.1 + (r.alta + 0.3) * k / FASCE, h1 = -0.1 + (r.alta + 0.3) * (k + 1) / FASCE, b0 = bordo(h0), b1 = bordo(h1);
      metti(-b0, h0); metti(b0, h0); metti(b1, h1);
      metti(-b0, h0); metti(b1, h1); metti(-b1, h1);
    }
    const forma = new THREE.BufferGeometry();
    forma.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    forma.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
    forma.computeBoundingSphere();
    // nebbia attiva: con nebbia, pioggia e neve il velo prende il colore dell'aria come tutto il resto
    const velo = new THREE.Mesh(forma, new THREE.MeshBasicMaterial({ vertexColors: true, transparent: true, opacity: 0, depthWrite: false, side: THREE.DoubleSide }));
    velo.visible = false;
    velo.matrixAutoUpdate = false;
    velo.renderOrder = 4;            // sopra acqua e trasparenze esterne, sotto pioggia e neve
    velo.name = "velo-galleria";
    ctx.scena.add(velo);
    return { indice: g.aperture.length, x: x, y: y, z: z, dx: dx, dz: dz, meta: r.meta, alta: r.alta, rete: r.rete, velo: velo, opaco: 0, voluto: 0, sfera: new THREE.Sphere(new THREE.Vector3(x, y + r.alta / 2, z), r.meta + 3) };
  }

  // --- Dove si trova un punto rispetto alle gallerie -------------------------------------------------------------
  // Il tratto di galleria (lontano al massimo "largo" metri dalla parete e "alto" sopra la volta) che contiene il punto.
  // Il risultato e' un oggetto solo, riusato. suTubo = conta solo dove il tubo c'e' davvero.
  const qui = { r: null, i: 0, t: 0, lato: 0 };
  function trova(x, y, z, largo, sotto, alto, suTubo) {
    const l = griglia.get(chiave(Math.floor(x / CELLA), Math.floor(z / CELLA)));
    qui.r = null;
    if (!l) return null;
    let minimo = Infinity;
    for (let q = 0; q < l.length; q += 2) {
      const r = l[q], i = l[q + 1];
      if (r.rete < 0 || (suTubo && (i < r.primo || i >= r.ultimo))) continue;
      const p = r.p, k = i * 3, bx = p[k + 3] - p[k], bz = p[k + 5] - p[k + 2], ll = bx * bx + bz * bz;
      let t = ll > 0 ? ((x - p[k]) * bx + (z - p[k + 2]) * bz) / ll : 0;
      // oltre l'ultima sezione del tubo si e' fuori; tra un segmento e l'altro no
      const e = Math.sqrt(ll) || 1;
      if (suTubo && ((i === r.primo && t * e < -0.01) || (i === r.ultimo - 1 && (t - 1) * e > 0.01)) && !contigua(r, i === r.primo && t < 0 ? r.primo : r.ultimo)) continue;
      t = Math.min(1, Math.max(0, t));
      const d = Math.hypot(x - p[k] - bx * t, z - p[k + 2] - bz * t), h = y - p[k + 1] - (p[k + 4] - p[k + 1]) * t;
      if (d > r.meta + largo || h < -sotto || h > r.alta + alto || d >= minimo) continue;
      minimo = d;
      qui.r = r; qui.i = i; qui.t = t; qui.lato = d;
    }
    return qui.r;
  }
  // il capo del tubo continua in un'altra galleria (non e' un'apertura)?
  function contigua(r, i) {
    const l = g.perPunto[r.base + i];
    if (l) for (const v of l) if (v.d === 0) return false;
    return true;
  }

  // --- Copie delle parti interne -----------------------------------------------------------------------------------
  // Tiene solo i triangoli dentro le gallerie e li divide per rete e per piastrella. Ritorna le mesh create.
  // I numeri si prendono prima che la memoria venga liberata (memoria.js), cioe' prima del primo disegno.
  function leggi(mesh) {
    const f = mesh.geometry, a = f.attributes;
    if (!a.position || !a.position.array || (f.index && !f.index.array)) return null;
    const nomi = Object.keys(a).filter(function (n) { return a[n].array; });
    if (nomi.length !== Object.keys(a).length) return null;
    return {
      mesh: mesh, indice: f.index ? f.index.array : null, quanti: f.index ? f.index.count : a.position.count, fatti: 0, uscite: new Map(),
      attributi: nomi.map(function (n) { return { nome: n, numeri: a[n].array, passo: a[n].itemSize, normale: a[n].normalized }; })
    };
  }
  function taglia(lavoro, scadenza, dentro) {
    const pos = lavoro.attributi.find(function (a) { return a.nome === "position"; }).numeri, ind = lavoro.indice;
    while (lavoro.fatti < lavoro.quanti) {
      if (lavoro.fatti % 3072 === 0 && performance.now() > scadenza) return false;
      const q = lavoro.fatti;
      lavoro.fatti += 3;
      const a = ind ? ind[q] : q, b = ind ? ind[q + 1] : q + 1, c = ind ? ind[q + 2] : q + 2;
      const x = (pos[a * 3] + pos[b * 3] + pos[c * 3]) / 3, z = (pos[a * 3 + 2] + pos[b * 3 + 2] + pos[c * 3 + 2]) / 3;
      if (!griglia.has(chiave(Math.floor(x / CELLA), Math.floor(z / CELLA)))) continue;
      const r = dentro(x, (pos[a * 3 + 1] + pos[b * 3 + 1] + pos[c * 3 + 1]) / 3, z);
      if (!r) continue;
      const k = r.rete + "," + Math.floor(x / PIASTRELLA) + "," + Math.floor(z / PIASTRELLA);
      let u = lavoro.uscite.get(k);
      if (!u) { u = { rete: r.rete, vertici: [] }; lavoro.uscite.set(k, u); }
      u.vertici.push(a, b, c);
    }
    return true;
  }
  function chiudi(lavoro) {
    const fatte = [];
    for (const u of lavoro.uscite.values()) {
      const forma = new THREE.BufferGeometry(), nuovi = new Map(), ind = [];
      for (const v of u.vertici) { let n = nuovi.get(v); if (n === undefined) { n = nuovi.size; nuovi.set(v, n); } ind.push(n); }
      for (const a of lavoro.attributi) {
        const numeri = new a.numeri.constructor(nuovi.size * a.passo);
        for (const [v, n] of nuovi) for (let j = 0; j < a.passo; j++) numeri[n * a.passo + j] = a.numeri[v * a.passo + j];
        forma.setAttribute(a.nome, new THREE.BufferAttribute(numeri, a.passo, a.normale));
      }
      forma.setIndex(ind);
      forma.computeBoundingSphere();
      const m = new THREE.Mesh(forma, lavoro.mesh.material);
      m.receiveShadow = lavoro.mesh.receiveShadow;
      m.castShadow = lavoro.mesh.castShadow;
      m.renderOrder = lavoro.mesh.renderOrder;
      m.matrixAutoUpdate = false;
      reti[u.rete].gruppo.add(m);
      fatte.push(m);
    }
    return fatte;
  }

  const dentroOpere = function (x, y, z) { return trova(x, y, z, 4, 1, 4.5, false); };
  const dentroStrada = function (x, y, z) { return trova(x, y, z, 0.6, 0.6, -0.5, false); };

  function copiaOpere() {
    const matrice = new THREE.Matrix4();
    for (const m of gruppi.opere.children.slice()) {
      // un oggetto marcato a mano resta sempre in scena, dentro e fuori (docs/grafica/gallerie.md)
      if (m.userData.galleria === true) { ctx.scena.add(m); continue; }
      if (m.isInstancedMesh) {          // lampade: solo quelle dentro le gallerie (i piloni dei ponti non ci sono mai)
        const perRete = new Map();
        for (let i = 0; i < m.count; i++) {
          m.getMatrixAt(i, matrice);
          const e = matrice.elements, r = trova(e[12], e[13], e[14], 0, 0, 0.3, false);
          if (!r) continue;
          let l = perRete.get(r.rete);
          if (!l) { l = []; perRete.set(r.rete, l); }
          l.push(i);
        }
        for (const [rete, lista] of perRete) {
          const c = new THREE.InstancedMesh(m.geometry, m.material, lista.length);
          lista.forEach(function (i, n) {
            m.getMatrixAt(i, matrice);
            c.setMatrixAt(n, matrice);
            if (m.instanceColor) { const v = new THREE.Color(); m.getColorAt(i, v); c.setColorAt(n, v); }
          });
          c.receiveShadow = m.receiveShadow;
          c.castShadow = m.castShadow;
          c.computeBoundingSphere();
          c.matrixAutoUpdate = false;
          reti[rete].gruppo.add(c);
        }
      } else if (m.isMesh) {
        const lavoro = leggi(m);
        if (!lavoro) { console.warn("Gallerie: geometria delle opere non leggibile, resta sempre in scena"); ctx.scena.add(m); continue; }
        taglia(lavoro, Infinity, dentroOpere);
        chiudi(lavoro);
      }
    }
  }

  // Le strade si costruiscono a pezzi da un chilometro (strade.js): quando nasce un pezzo che contiene una galleria se ne
  // copia la parte interna (asfalto, righe), pochi millisecondi per fotogramma; quando il pezzo si butta si buttano le copie.
  function guardaPezzi(millisecondi) {
    let coda = 0;
    const scadenza = performance.now() + millisecondi;
    for (const v of pezzi) {
      if (v.pezzo.gruppo !== v.visto) {
        for (const m of v.copie) { m.removeFromParent(); m.geometry.dispose(); }
        v.copie = [];
        v.coda = null;
        v.monco = false;
        v.visto = v.pezzo.gruppo;
        if (v.visto) {
          v.coda = [];
          for (const m of v.visto.children) {
            if (!m.isMesh || m.isInstancedMesh) continue;
            const l = leggi(m);
            if (l) v.coda.push(l); else v.monco = true;
          }
        }
      }
      while (v.coda && v.coda.length > 0) {
        if (!taglia(v.coda[0], scadenza, dentroStrada)) break;
        v.copie.push(...chiudi(v.coda.shift()));
      }
      if (v.coda && v.coda.length > 0) coda++; else v.coda = null;
    }
    g.stato.inCoda = coda;
  }
  // Le copie delle strade di questa rete ci sono tutte? Se no le strade vere restano accese: mai un buco sotto la moto
  function stradePronte(rete) {
    for (const v of pezzi) if (v.reti.has(rete) && v.pezzo.gruppo && (v.monco || v.coda)) return false;
    return true;
  }

  // --- Il cantiere del mondo ----------------------------------------------------------------------------------------
  const cantiere = { sospeso: false, x: 0, z: 0, uscita: null };
  let motoX = 1e9, motoZ = 1e9, uscitaPrima = null;
  g.cantiere = function (moto, x, z) {
    cantiere.sospeso = false;
    cantiere.x = x;
    cantiere.z = z;
    cantiere.uscita = null;
    g.stato.sospeso = false;
    g.stato.uscita = -1;
    const salto = Math.hypot(moto.x - motoX, moto.z - motoZ) > 60, prima = uscitaPrima;
    motoX = moto.x;
    motoZ = moto.z;
    uscitaPrima = null;
    if (!g.attivo || !trova(moto.x, moto.y + 1, moto.z, 0.3, 1.5, 0.3, true)) return cantiere;
    // verso quale capo si va: segno dello spostamento lungo il tratto (fermi o quasi = nessun verso)
    const r = qui.r, i = qui.i, t = qui.t, p = r.p, v = Math.abs(moto.velocita || 0);
    let verso = 0;
    if (v > 2) {
      const s = (-Math.sin(moto.angolo) * (p[i * 3 + 3] - p[i * 3]) - Math.cos(moto.angolo) * (p[i * 3 + 5] - p[i * 3 + 2])) * Math.sign(moto.velocita);
      verso = s >= 0 ? 1 : -1;
    }
    let meglio = null, dm = Infinity;
    const a0 = g.perPunto[r.base + i], a1 = g.perPunto[r.base + i + 1];
    if (a0 && a1) for (const u of a0) {
      const w = trovaVoce(a1, u.a);
      if (!w) continue;
      const d = u.d + (w.d - u.d) * t;
      if (verso !== 0 && (w.d - u.d) * verso > 0) continue;      // apertura che ci si lascia alle spalle
      if (d < dm) { dm = d; meglio = u.a; }
    }
    const q = g.preset, anticipo = Math.min(q.anticipoMax, Math.max(q.anticipoMin, v * q.anticipo));
    if (meglio && dm < anticipo) {
      cantiere.x = meglio.x;
      cantiere.z = meglio.z;
      cantiere.uscita = uscitaPrima = meglio;
      // il centro passa di colpo all'uscita: per alberi.js sarebbe un teletrasporto (tutti gli alberi attorno subito, uno
      // scatto). Qui c'e' tempo: si finge di essere gia' li' e si costruisce a rate
      const alberi = mondo.alberi;
      if (meglio !== prima && !salto && alberi && alberi.ultimoX < 1e8) {
        alberi.ultimoX = meglio.x;
        alberi.ultimoZ = meglio.z;
      }
      g.stato.uscita = meglio.indice;
    } else {
      cantiere.sospeso = true;
      g.stato.sospeso = true;
    }
    return cantiere;
  };
  function trovaVoce(l, a) { for (const v of l) if (v.a === a) return v; return null; }

  // --- Accendere e spegnere -------------------------------------------------------------------------------------------
  const tronco = new THREE.Frustum(), proiezione = new THREE.Matrix4(), ultima = new THREE.Vector3(1e9, 0, 0);
  let ombre = 1;

  function mostra(esterno, strade2, rete) {
    gruppi.esterno.visible = esterno;
    gruppi.strade.visible = strade2;
    gruppi.opere.visible = esterno;
    g.interno.visible = !esterno;
    if (!esterno) for (let i = 0; i < reti.length; i++) reti[i].gruppo.visible = i === rete;
    // se le strade vere restano accese le loro copie non servono (stesso piano: sfarfallerebbero)
    if (!esterno) for (const v of pezzi) for (const m of v.copie) m.visible = !strade2;
  }

  g.aggiorna = function (stato) {
    if (!mondo) return;
    guardaPezzi(2);
    const cam = stato.telecamera, c = cam.position, s = g.stato;
    const salto = ultima.distanceToSquared(c) > 3600;      // teletrasporto, ripartenza: niente dissolvenze
    ultima.copy(c);
    const passo = salto ? 1 : Math.min(stato.dt, 0.1) / DISSOLVE;
    const r = g.attivo ? trova(c.x, c.y, c.z, 0.2, 0.3, 0.2, true) : null;
    s.dentro = !!r;
    s.distanza = Infinity;
    for (const a of g.aperture) a.voluto = 0;
    let serve = !r, ombreVolute = r ? 0 : 1;
    if (r) {
      const i = qui.i, t = qui.t, q = g.preset;
      const area = ctx.sole.shadow.camera.right * 1.45;    // fin dove arrivano le ombre (posizionaLuce le sposta avanti)
      cam.updateMatrixWorld();
      tronco.setFromProjectionMatrix(proiezione.multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse));
      const a0 = g.perPunto[r.base + i], a1 = g.perPunto[r.base + i + 1];
      if (a0 && a1) for (const u of a0) {
        const w = trovaVoce(a1, u.a);
        if (!w) continue;
        const d = u.d + (w.d - u.d) * t, a = u.a;
        if (d < s.distanza) s.distanza = d;
        a.voluto = Math.min(1, Math.max(0, (d - q.velo[1]) / (q.velo[0] - q.velo[1])));
        const inquadrata = tronco.intersectsSphere(a.sfera);
        if (salto || !inquadrata) a.opaco = a.voluto;      // fuori dall'inquadratura il cambio non si vede
        if (!inquadrata) continue;
        const vista = u.vista || w.vista;
        if (vista && d < q.vista) serve = true;
        if (vista && a.opaco < 0.995 && d >= q.velo[0]) serve = true;      // il velo non copre ancora
        // verso l'uscita le ombre di fuori tornano un po' alla volta con la distanza: piene ai due terzi di "area"
        if (vista && d < area) ombreVolute = Math.max(ombreVolute, Math.min(1, (area - d) / (area * 0.35) + 0.01));
      }
    }
    // veli
    for (const a of g.aperture) {
      if (a.opaco !== a.voluto) a.opaco = a.opaco < a.voluto ? Math.min(a.voluto, a.opaco + passo) : Math.max(a.voluto, a.opaco - passo);
      a.velo.visible = a.opaco > 0.004;
      if (a.velo.visible) {
        a.velo.material.opacity = a.opaco * a.opaco * (3 - 2 * a.opaco);
        a.velo.material.color.copy(stato.ambiente.colore.nebbia);
      }
    }
    // ombre del sole: sotto la montagna non ci sono. Prima sfumano (un numero negli shader: niente da ricompilare),
    // poi si smette di disegnarne la mappa
    ombre = ombre < ombreVolute ? Math.min(ombreVolute, ombre + passo) : Math.max(ombreVolute, ombre - passo);
    s.ombre = ombre;
    const luce = ctx.sole.shadow;
    luce.intensity = ombre;
    luce.autoUpdate = ombre > 0 || luce.map === null;
    if (ombre > 0) serve = true;
    const profondo = !!r && !serve;
    mostra(!profondo, !profondo || !stradePronte(r.rete), r ? r.rete : -1);
    g.profondo = profondo;
    if (profondo && cantiere.uscita && g.preset.riscalda) scalda(stato, cantiere.uscita);
  };

  // --- Riscaldamento ------------------------------------------------------------------------------------------------
  // Quello che si costruisce mentre l'esterno e' spento arriverebbe tutto insieme alla scheda video nel fotogramma in cui
  // si riaccende (uno scatto). Prima dell'uscita gli oggetti nuovi si disegnano UNA volta sola, pochi per fotogramma, su un
  // quadratino da 8 punti: forme, texture e programmi si caricano un po' alla volta. Finiti quelli nuovi non costa niente.
  // visti: oggetto -> versione del materiale (quando arriva la foto aerea il terreno cambia programma e texture: si ripassa)
  const visti = new WeakMap(), attesa = [], servizio = new THREE.PerspectiveCamera(60, 1, 0.5, 9000);
  const caldo = new THREE.Group();       // "children" riempito a mano: gli oggetti restano figli dei loro gruppi
  caldo.visible = false;
  caldo.name = "riscaldamento-gallerie";
  caldo.updateMatrixWorld = function () {};
  let quadratino = null, prossimaRicerca = 0;
  const porta = new THREE.Vector4(), forbici = new THREE.Vector4();

  const versione = function (o) { return Array.isArray(o.material) ? o.material.reduce(function (t, m) { return t + m.version; }, 0) : o.material.version; };
  const centro = new THREE.Vector3();
  function cerca(o, a) {
    if (!o.visible) return;
    if (o.geometry && o.material && visti.get(o) !== versione(o)) {
      const s = o.boundingSphere || o.geometry.boundingSphere;
      let d = 0;
      if (s) { centro.copy(s.center).applyMatrix4(o.matrixWorld); d = Math.hypot(centro.x - a.x, centro.z - a.z) - s.radius; }
      attesa.push({ o: o, d: d });
    }
    for (const f of o.children) cerca(f, a);
  }
  function peso(o) {
    let n = o.isInstancedMesh ? o.count * 16 : 0;
    const a = o.geometry.attributes;
    for (const k in a) n += a[k].count * a[k].itemSize;
    return n;
  }
  function scalda(stato, a) {
    if (attesa.length === 0) {
      if (stato.tempo < prossimaRicerca && prossimaRicerca - stato.tempo < 1) return;
      prossimaRicerca = stato.tempo + 0.5;
      for (const m of [gruppi.esterno, gruppi.strade]) for (const f of m.children) cerca(f, a);
      attesa.sort(function (p, q) { return q.d - p.d; });      // in fondo alla lista (si prende da li') i piu' vicini all'uscita
    }
    const lista = [], fermi = [];
    let numeri = 0;
    while (attesa.length > 0 && lista.length < 40 && numeri < 400000) {     // circa 1.5 MB per fotogramma
      const o = attesa.pop().o;
      visti.set(o, versione(o));
      if (!o.parent || !o.visible) continue;      // buttato o nascosto nel frattempo
      numeri += peso(o);
      o.updateWorldMatrix(true, false);
      fermi.push([o, o.frustumCulled, o.children]);
      o.frustumCulled = false;
      o.children = [];
      lista.push(o);
    }
    g.stato.scaldati += lista.length;
    if (lista.length === 0) return;
    const d = ctx.disegnatore, prima = d.getRenderTarget(), interno = g.interno.visible, strade2 = gruppi.strade.visible;
    servizio.far = stato.telecamera.far;
    servizio.updateProjectionMatrix();
    servizio.position.set(a.x, a.y + 2, a.z);
    servizio.lookAt(a.x + a.dx * 10, a.y + 2.5, a.z + a.dz * 10);
    caldo.children = lista;
    caldo.visible = true;
    g.interno.visible = false;
    gruppi.strade.visible = false;
    if (stato.catena) {
      // stesso tipo di bersaglio della scena HDR (postprocesso.js), se no three.js compilerebbe programmi diversi
      if (!quadratino) quadratino = new THREE.WebGLRenderTarget(8, 8, { type: THREE.HalfFloatType, depthBuffer: true });
      d.setRenderTarget(quadratino);
      d.render(ctx.scena, servizio);
    } else {
      // senza catena si disegna sullo schermo: il disegno vero, subito dopo, copre tutto
      d.getViewport(porta); d.getScissor(forbici);
      const conForbici = d.getScissorTest();
      d.setRenderTarget(null);
      d.setViewport(0, 0, 8, 8); d.setScissor(0, 0, 8, 8); d.setScissorTest(true);
      d.render(ctx.scena, servizio);
      d.setViewport(porta); d.setScissor(forbici); d.setScissorTest(conForbici);
    }
    d.setRenderTarget(prima);
    caldo.visible = false;
    caldo.children = [];
    g.interno.visible = interno;
    gruppi.strade.visible = strade2;
    for (const [o, f, figli] of fermi) { o.frustumCulled = f; o.children = figli; }
  }

  return g;
}
