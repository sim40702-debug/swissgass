// Correzioni al calcolo delle quote della 0.18.0, solo nella conversione: anteprima/ non si tocca.
//
// Il codice vero si legge da anteprima/src e, mentre Node lo carica, si cambiano poche righe di strade.js. Se un giorno quelle
// righe cambiano, qui ci si ferma con un errore invece di convertire dati diversi in silenzio.
//
//  1) Un ponte che scavalca una strada puo' avere per caso un punto nello stesso posto (al mezzo metro) di uno della strada
//     di sotto. Con meno di 3 m di dislivello diventavano un nodo solo, e la strada di sotto saltava fino al ponte e giu'.
//     Adesso due punti in mezzo alle loro strade, uno su un ponte e uno no, restano separati.
//  2) Un ponte normale che scavalca un'autostrada deve starci sopra anche quando nei dati parte piu' in basso: li' il terreno
//     e' il rilevato dell'autostrada, e il calcolo lo prendeva per un incrocio a raso. Allo svincolo di Bellinzona Sud la
//     rotonda restava sotto l'A2, mentre le rampe salivano giuste e poi cadevano di 5 m in un solo passo. Una rotonda sale
//     tutta insieme, e le strade che ci arrivano salgono con lei.
//  3) Una strada che ARRIVA su un ponte non lo scavalca: vicino al nodo in comune non si alza per passarci sopra.
//  4) Le carreggiate veloci affiancate vengono legate alla stessa quota. Una rampa su ponte che sale accanto a un'autostrada a
//     terra no: se la tirava dietro, e l'A2 faceva una gobba di 5 m.
import module from "node:module";

const SOSTITUZIONI = [
  [
    "            if (!stradaVeloce(altra) || altra.g) continue;\n            const q = altra.p;",
    "            if (!stradaVeloce(altra) || altra.g) continue;\n" +
    "            if (!strada.b !== !altra.b && (strada.b ? strada : altra).t.endsWith(\"_link\")) continue;\n            const q = altra.p;"
  ],
  [
    "for (const c of gruppi) if (Math.abs(c.somma / c.n - y) < 3) { trovato = c; break; }",
    "const inMezzo = i > 0 && i < n - 1, alto = inMezzo && !!lista[s].b, basso = inMezzo && !lista[s].b;\n" +
    "      for (const c of gruppi) if (Math.abs(c.somma / c.n - y) < 3 && !(alto && c.basso) && !(basso && c.alto)) { trovato = c; break; }"
  ],
  [
    "      trovato.somma += y;\n",
    "      trovato.somma += y;\n      if (alto) trovato.alto = true;\n      if (basso) trovato.basso = true;\n"
  ],
  [
    "          let mancaQui = 0;\n",
    "          let mancaQui = 0;\n" +
    "          const siUnisce = function (o) {\n" +
    "            for (let e = Math.max(0, i - 12); e <= Math.min(n - 1, i + 12); e++) if (g[e].membri.includes(o) && Math.hypot(p[e * 3] - x, p[e * 3 + 2] - z) < 40) return true;\n" +
    "            return false;\n" +
    "          };\n"
  ],
  [
    "            if (luce > 1.2 && luce < LUCE) mancaQui = Math.max(mancaQui, LUCE - luce);",
    "            if (luce < LUCE && (luce > 1.2 || (luce > -3 && rigida(ponte) && stradaVeloce(lista[o]) && !lista[o].b)) && !siUnisce(o)) mancaQui = Math.max(mancaQui, LUCE - luce);"
  ],
  [
    "          for (const c of [g[0], g[n - 1]]) { c.y0 = c.y + manca; c.y = c.y0; c.peso = 1; }",
    "          const nuova = g[0].y + manca;\n" +
    "          for (const c of [g[0], g[n - 1]]) if (g[0] !== g[n - 1] || c.y < nuova) { c.y0 = c.y + manca; c.y = c.y0; c.peso = 1; }\n" +
    "          if (g[0] === g[n - 1]) for (const c of g) { c.y0 = nuova; c.y = nuova; c.peso = 1; }"
  ]
];

export function correggiAlCaricamento() {
  module.registerHooks({
    load: function (indirizzo, contesto, prossimo) {
      const ris = prossimo(indirizzo, contesto);
      if (!indirizzo.endsWith("/anteprima/src/strade.js")) return ris;
      let testo = ris.source.toString();
      for (const [prima, dopo] of SOSTITUZIONI) {
        if (testo.split(prima).length !== 2) throw new Error("strade.js e' cambiato: non trovo (una volta sola) " + prima.trim().slice(0, 60));
        testo = testo.replace(prima, function () { return dopo; });
      }
      return Object.assign({}, ris, { source: testo });
    }
  });
}
