// Mondi semplici per provare la fisica pura: piano, fondi diversi, rilievi e salti, montagna e lago.
// Hanno la stessa forma dei dati veri, cosi' li legge lo stesso codice (stradaSotto, quotaTerreno, dentroEdificio).

const CELLA = 40;
// uguale a costruisciGriglia di strade.js e di edifici.js (li' non sono esportate)
function grigliaStrade(lista) {
  const griglia = new Map();
  for (let s = 0; s < lista.length; s++) {
    const p = lista[s].p;
    for (let i = 0; i + 5 < p.length; i += 3) {
      for (let cx = Math.floor(Math.min(p[i], p[i + 3]) / CELLA); cx <= Math.floor(Math.max(p[i], p[i + 3]) / CELLA); cx++) {
        for (let cz = Math.floor(Math.min(p[i + 2], p[i + 5]) / CELLA); cz <= Math.floor(Math.max(p[i + 2], p[i + 5]) / CELLA); cz++) {
          const k = cx + "," + cz;
          if (!griglia.has(k)) griglia.set(k, []);
          griglia.get(k).push([s, i]);
        }
      }
    }
  }
  return griglia;
}
function grigliaEdifici(lista) {
  const griglia = new Map();
  lista.forEach(function (e, i) {
    const xs = e.p.filter((_, k) => k % 2 === 0), zs = e.p.filter((_, k) => k % 2 === 1);
    for (let cx = Math.floor(Math.min(...xs) / CELLA); cx <= Math.floor(Math.max(...xs) / CELLA); cx++) {
      for (let cz = Math.floor(Math.min(...zs) / CELLA); cz <= Math.floor(Math.max(...zs) / CELLA); cz++) {
        const k = cx + "," + cz;
        if (!griglia.has(k)) griglia.set(k, []);
        griglia.get(k).push(i);
      }
    }
  });
  return griglia;
}
function mondo({ colonne, righe, passo, quota, livelloLago = -1000, strade, edifici = [], dettaglio = false }) {
  const metaX = (colonne - 1) * passo / 2, metaZ = (righe - 1) * passo / 2;
  const quote = new Float32Array(colonne * righe);
  for (let r = 0; r < righe; r++) for (let c = 0; c < colonne; c++) quote[r * colonne + c] = quota(c * passo - metaX, r * passo - metaZ);
  const grado = new Int32Array(strade.length).map((_, i) => i);
  return {
    terreno: { info: { livello_lago: livelloLago }, colonne, righe, passo, metaX, metaZ, quote, bosco: null },
    strade: { lista: strade, griglia: grigliaStrade(strade), grado, locarno: dettaglio ? { triangoli: new Map(), marciapiedi: new Map(), vie: new Map() } : null },
    edifici: { lista: edifici, griglia: grigliaEdifici(edifici) }, preparaVicinanze() {}
  };
}
const strada = (n, p, w, altro) => Object.assign({ n, t: "tertiary", p, w, g: 0, b: 0 }, altro);
const casa = (x, z, lato, b, h) => ({ p: [x - lato, z - lato, x + lato, z - lato, x + lato, z + lato, x - lato, z + lato], b, h });

// Asfalto ovunque (corsie larghe affiancate), con una casa e, a est, il prato
function piano() {
  const strade = [];
  for (let x = -600; x <= 600; x += 40) strade.push(strada("Corsia " + x, [x, 0, 6000, x, 0, -6000], 44));
  return mondo({ colonne: 33, righe: 129, passo: 100, quota: () => -0.15, strade, edifici: [casa(100, -200, 20, -1, 12), casa(-300, 60, 15, -1, 12)] });
}
// Fasce di fondo diverso, larghe 160 m: asfalto, ciottoli, porfido, ghiaia, lastre, legno, massicciata, marciapiede e poi prato
function fondi() {
  const strade = [];
  ["asfalto", "ciottoli", "porfido", "ghiaia", "lastre", "legno", "massicciata", "marciapiede"].forEach(function (superficie, k) {
    for (let x = -200; x <= 200; x += 40) strade.push(strada(superficie, [x, 0, -160 * k, x, 0, -160 * (k + 1)], 44, { superficie }));
  });
  return mondo({ colonne: 41, righe: 81, passo: 50, quota: () => -0.15, strade });
}
// Corsie lunghe con un profilo ciascuna. x = 100 * numero della corsia
const PROFILI = [
  (d) => 0.12 * Math.max(0, Math.min(d - 60, 500)),                                        // 0 salita 12 %
  (d) => 100 - 0.12 * Math.max(0, Math.min(d - 60, 500)),                                  // 1 discesa 12 %
  (d) => d < 150 ? 0 : d < 180 ? (d - 150) * 0.32 : d < 215 ? 9.6 - (d - 180) * 0.2743 : 0,     // 2 cresta secca
  (d) => d < 150 ? 0 : d < 165 ? (d - 150) * 0.2 : d < 166 ? 3 - (d - 165) * 3 : 0,          // 3 rampa: salto da 3 m
  (d) => d < 150 ? 60 : d < 170 ? 60 + (d - 150) * 0.3 : d < 171 ? 66 - (d - 170) * 40 : 26,   // 4 burrone: atterraggio duro
  (d) => d < 100 ? 0 : 1.2 * (1 - Math.cos((d - 100) / 9)),                                // 5 dossi dolci
  (d) => d < 100 ? 0 : 0.13 * (Math.floor((d - 100) / 7) % 2)                              // 6 gradini da 13 cm
];
// "dettaglio": con le regole di appoggio della regione di Locarno (tra i pezzi di una strada vale il piu' vicino);
// senza, come nelle altre 18 regioni, vale il primo trovato e in salita le ruote appoggiano a scala
function rilievi(dettaglio) {
  const strade = PROFILI.map(function (y, k) {
    const p = [];
    for (let d = 0; d <= 1500; d += 1) p.push(100 * k, y(d), 700 - d);
    // si toglie quello che sta in linea retta: meno punti, stessa forma
    const q = p.slice(0, 3);
    for (let i = 3; i + 3 < p.length; i += 3) if (Math.abs(p[i + 4] - 2 * p[i + 1] + p[i - 2]) > 1e-9) q.push(p[i], p[i + 1], p[i + 2]);
    q.push(...p.slice(-3));
    return strada("Profilo " + k, q, 8);
  });
  return mondo({ colonne: 41, righe: 41, passo: 50, quota: () => -3, strade, dettaglio });
}
// Solo terreno: prati ondulati, un pendio sempre piu' ripido a nord, il lago a sud; una strada in mezzo e una galleria
function monte() {
  const quota = (x, z) => z > 200 ? 20 - (z - 200) * 0.12 : z > -200 ? 20 + 0.8 * Math.sin(x / 23) * Math.cos(z / 31) : 20 + (z + 200) ** 2 * 0.006;
  return mondo({
    colonne: 201, righe: 251, passo: 4, livelloLago: 10, quota,
    strade: [strada("Via del Prato", [-380, 21.2, 0, 380, 21.2, 0], 8), strada("Galleria", [200, 21.2, 0, 200, 21.2, -450], 8, { g: 1 })],
    edifici: [casa(-200, 60, 8, 18, 30), casa(200, -240, 10, 20, 50)]
  });
}
export const MONDI = { piano, fondi, rilievi: () => rilievi(true), scala: () => rilievi(false), monte };
