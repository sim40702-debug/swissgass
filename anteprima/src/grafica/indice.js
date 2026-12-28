// Punto d'ingresso della grafica: crea i sei moduli (uno per area, vedi docs/GRAFICA.md) e li collega al gioco.
// gioco.js chiama: creaGrafica() all'avvio, grafica.prepara(mondo) a mondo caricato, grafica.aggiorna(stato) ad ogni
// fotogramma prima del disegno; impostazioni.js chiama grafica.imposta(qualita) quando cambia la qualita' o un interruttore.
// Proprietario: coordinatore.

import { creaSchermo } from "./schermo.js";
import { creaIstanze } from "./istanze.js";
import { creaMaterialiPBR } from "./materiali_pbr.js";
import { creaRiflessiPlanari } from "./riflessi_planari.js";
import { creaBagliore } from "./bagliore.js";
import { creaVolumetrica } from "./volumetrica.js";
import { creaColore } from "./colore.js";
import { creaGallerie } from "./gallerie.js";

// ctx = { disegnatore, scena, gruppi, telecamera, ambiente, sole, emisfero, faro }
// gruppi = { esterno, strade, opere }: figli della scena che gallerie.js spegne dentro le gallerie
export function creaGrafica(ctx) {
  ctx.schermo = creaSchermo(ctx.disegnatore);
  const g = { ctx: ctx, schermo: ctx.schermo, qualita: "media", mondo: null };
  g.pbr = creaMaterialiPBR(ctx);
  g.gallerie = creaGallerie(ctx);
  // le istanze sparse nel mondo (massi, tronchi) vanno nel gruppo "esterno": per questo modulo e' quella la scena
  g.istanze = creaIstanze(ctx.gruppi ? Object.create(ctx, { scena: { value: ctx.gruppi.esterno } }) : ctx);
  g.riflessi = creaRiflessiPlanari(ctx);
  g.bagliore = creaBagliore(ctx);
  g.volumetrica = creaVolumetrica(ctx);
  g.colore = creaColore(ctx);
  ctx.grafica = g;   // i moduli possono leggersi a vicenda (solo lettura) tramite ctx.grafica
  const mondo = [g.pbr, g.istanze, g.riflessi];
  const tutti = [g.gallerie, g.pbr, g.istanze, g.riflessi, g.bagliore, g.volumetrica, g.colore];

  g.imposta = function (chiave) {
    g.qualita = chiave;
    for (const m of tutti) m.imposta(chiave);
  };

  g.prepara = function (cose) {
    g.mondo = cose;
    for (const m of tutti) if (m.prepara) m.prepara(cose);
  };

  // stato = { dt, tempo, telecamera, moto, ambiente, scena, x, z }: i moduli del mondo si aggiornano prima del disegno
  g.aggiorna = function (stato) {
    stato.mondo = g.mondo;
    g.gallerie.aggiorna(stato);   // per prima: decide se l'esterno si disegna
    for (const m of mondo) if (m !== g.istanze || !g.gallerie.stato.sospeso || !g.gallerie.profondo) m.aggiorna(stato);
  };

  return g;
}
