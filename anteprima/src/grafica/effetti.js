// Interruttori degli effetti grafici e livelli di qualita', condivisi da tutti i moduli di src/grafica/.
// Ogni effetto si puo' spegnere dal menu Impostazioni (la scelta resta salvata) e ogni modulo scala con la
// qualita' scelta (bassa, media, alta, ultra) tramite la sua tabella PRESET. Proprietario: coordinatore.

const CHIAVE = "mrw-effetti";

export const ORDINE_QUALITA = ["bassa", "media", "alta", "ultra"];

// id = nome dell'interruttore; nome = scritta nel menu; modulo = chi lo usa (docs/GRAFICA.md)
export const EFFETTI = [
  { id: "dissolvenza", nome: "Oggetti lontani: livelli di dettaglio e dissolvenza", modulo: "istanze" },
  { id: "gallerie", nome: "In galleria non si disegna il mondo esterno (piu' veloce)", modulo: "gallerie" },
  { id: "dettaglioMateriali", nome: "Materiali: rilievo, usura e sporco", modulo: "pbr" },
  { id: "rilievo", nome: "Edifici e arredo: rilievo vero da vicino", modulo: "edifici" },
  { id: "riflessi", nome: "Riflessi su acqua e asfalto bagnato", modulo: "riflessi" },
  { id: "bagliore", nome: "Bagliore delle luci", modulo: "bagliore" },
  { id: "volumetrica", nome: "Raggi di luce e foschia", modulo: "volumetrica" },
  { id: "ao", nome: "Ombre di contatto", modulo: "postprocesso" },
  { id: "colore", nome: "Correzione colore", modulo: "colore" },
  { id: "vignetta", nome: "Vignettatura", modulo: "colore" },
  { id: "grana", nome: "Grana", modulo: "colore" },
  { id: "antialias", nome: "Bordi lisci (passaggio finale)", modulo: "postprocesso" }
];

const stato = {};
for (const e of EFFETTI) stato[e.id] = true;
try {
  const salvati = JSON.parse(localStorage.getItem(CHIAVE) || "{}");
  for (const e of EFFETTI) if (typeof salvati[e.id] === "boolean") stato[e.id] = salvati[e.id];
} catch (errore) {
  // memoria del browser non disponibile: tutto acceso
}

const ascoltatori = [];

export function effettoAttivo(id) {
  return stato[id] !== false;
}

export function impostaEffetto(id, attivo) {
  stato[id] = !!attivo;
  try {
    localStorage.setItem(CHIAVE, JSON.stringify(stato));
  } catch (errore) {
    // non importa
  }
  for (const f of ascoltatori) f(id, stato[id]);
}

// f(id, attivo) viene chiamata quando un interruttore cambia
export function alCambioEffetti(f) {
  ascoltatori.push(f);
}

// Sceglie la riga di una tabella PRESET per la qualita' data (se manca, la piu' vicina verso il basso)
export function livello(tabella, chiave) {
  let i = ORDINE_QUALITA.indexOf(chiave);
  if (i < 0) i = 1;
  for (; i >= 0; i--) if (tabella[ORDINE_QUALITA[i]]) return tabella[ORDINE_QUALITA[i]];
  return tabella[Object.keys(tabella)[0]];
}
