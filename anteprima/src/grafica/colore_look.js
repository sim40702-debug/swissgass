// COLORE - il look di Swissgass e le sue varianti: solo numeri, niente shader. Proprietario: subagent 6.
// Come regolarli: docs/grafica/colore.md
//
// Ogni variante e' una riga della tabella LOOK; mescolaLook() le sfuma una nell'altra con pesi continui (altezza del sole,
// notte, meteo, distanza dall'uscita della galleria): cambiano solo uniformi, mai un programma.
//
//   espo       luce generale, moltiplica l'esposizione di ambiente.js (1 = la stessa di Bassa)
//   bianco     bilanciamento del bianco: guadagni di rosso, verde, blu (la luminanza resta quella)
//   ombre      quanto si alzano le ombre profonde (0 = niente, 0.5 = +50% nel nero, sfuma a zero nei mezzitoni)
//   contrasto  curva a S attorno al grigio medio (0 = niente)
//   satura     saturazione dei colori spenti e medi; quelli gia' pieni quasi non cambiano
//   scure, chiare   tinta delle zone scure e di quelle chiare
//   grana      ampiezza della grana, in livelli su 255 nel grigio scuro

export const LOOK = {
  giorno:   { espo: 1.0,  bianco: [1.03, 0.99, 0.985], ombre: 0.45, contrasto: 0.25, satura: 1.14, scure: [0.98, 0.995, 1.02],  chiare: [1.01, 1.0, 0.985],  grana: 1.2 },
  tramonto: { espo: 1.0,  bianco: [1.05, 0.995, 0.95], ombre: 0.45, contrasto: 0.2,  satura: 1.1,  scure: [0.98, 0.995, 1.02],  chiare: [1.02, 1.0, 0.97],   grana: 1.6 },
  notte:    { espo: 1.0,  bianco: [0.99, 1.0, 1.01],   ombre: 0.9,  contrasto: 0.12, satura: 1.05, scure: [0.95, 1.0, 1.06],    chiare: [1.01, 1.0, 0.98],   grana: 2.6 },
  brutto:   { espo: 0.92, bianco: [1.0, 1.0, 1.0],     ombre: 0.2,  contrasto: 0.24, satura: 0.92, scure: [0.98, 1.0, 1.02],    chiare: [1.0, 1.0, 1.0],     grana: 1.6 },
  galleria: { espo: 0.58, bianco: [1.02, 0.985, 1.02], ombre: 0.3,  contrasto: 0.35, satura: 1.0,  scure: [0.98, 1.0, 1.02],    chiare: [1.0, 1.0, 1.0],     grana: 2.0 }
};

// Con l'interruttore "Correzione colore" spento: resta solo il tone mapping
export const NEUTRO = { espo: 1, bianco: [1, 1, 1], ombre: 0, contrasto: 0, satura: 1, scure: [1, 1, 1], chiare: [1, 1, 1], grana: 1.5 };

// Metri dall'uscita tra cui la variante "galleria" va da zero a piena: l'occhio si riabitua alla luce mentre ci si avvicina,
// e proprio sotto il portale (dentro e fuori) il look e' lo stesso: nessuno scatto attraversandolo.
const GALLERIA = [6, 80];
const DISSOLVE = 0.7;      // s: rete di sicurezza per i salti (uscita che cambia, telecamera che attraversa la parete)

const morbido = function (a, b, x) {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

// Pesi delle varianti, tutti tra 0 e 1. amb = ambiente.js, gallerie = grafica/gallerie.js (puo' mancare)
export function pesiLook(amb, gallerie) {
  const el = amb ? amb.elevazione : 45, grigio = amb && amb.mix ? amb.mix.grigio : 0;
  const s = gallerie && gallerie.stato;
  return {
    tramonto: morbido(24, 7, el),
    notte: morbido(2, -7, el),
    brutto: morbido(0.05, 0.75, grigio),
    galleria: s && s.dentro ? morbido(GALLERIA[0], GALLERIA[1], Math.min(s.distanza, 1e4)) : 0
  };
}

function copia(da, a) {
  for (const k in da) if (Array.isArray(da[k])) { if (!a[k]) a[k] = [0, 0, 0]; for (let i = 0; i < 3; i++) a[k][i] = da[k][i]; } else a[k] = da[k];
}
function verso(a, b, t) {
  for (const k in b) if (Array.isArray(b[k])) for (let i = 0; i < 3; i++) a[k][i] += (b[k][i] - a[k][i]) * t; else a[k] += (b[k] - a[k]) * t;
}

// ris = giorno, poi sopra tramonto, notte, brutto tempo e galleria (l'ultimo vince: in galleria l'ora non conta)
export function mescolaLook(p, ris) {
  copia(LOOK.giorno, ris);
  verso(ris, LOOK.tramonto, p.tramonto);
  verso(ris, LOOK.notte, p.notte);
  verso(ris, LOOK.brutto, p.brutto * (1 - 0.75 * p.notte));      // di notte il meteo conta poco: comanda il buio
  verso(ris, LOOK.galleria, p.galleria);
  return ris;
}
export function lookNeutro(ris) { copia(NEUTRO, ris); return ris; }

// Avvicina il peso della galleria a quello voluto senza salti nel tempo (dt = 0 o primo fotogramma: subito)
export function sfumaPeso(ora, voluto, dt, subito) {
  if (subito) return voluto;
  const passo = Math.min(dt, 0.1) / DISSOLVE;
  return ora < voluto ? Math.min(voluto, ora + passo) : Math.max(voluto, ora - passo);
}
