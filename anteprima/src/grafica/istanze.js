// ISTANZE: oggetti ripetuti disegnati dalla scheda video in gruppi (istanze GPU), con livelli di dettaglio (LOD),
// esclusione per blocchi (culling) e dissolvenza in distanza.
// Proprietario: subagent 1 (PROCEDURAL INSTANCING).
//
// Dove sta il resto (sempre src/grafica/):
//   istanze_campo.js   il "campo di istanze": blocchi, culling, LOD e dissolvenza (lo usano tutti gli altri file)
//   natura_*.js        alberi, erba, massi e tronchi con geometria vera (vedi docs/grafica/natura.md)
//   istanze_natura.js  massi, ghiaioni e tronchi caduti, distribuiti con seme fisso
//   istanze_zone.js    zone vietate: binari, torrenti, stagni
//
// CONTRATTO (non cambiare): creaIstanze(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "dissolvenza" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato (mondo: vedi docs/GRAFICA.md)
//   aggiorna(stato)          ogni fotogramma, prima del disegno
// stato = { dt, tempo, telecamera, moto, ambiente, mondo, x, z } (x, z = punto attorno a cui si costruisce il mondo)
// Qui vanno anche le funzioni comuni che gli altri file del subagent importano (distribuzione con seme fisso, LOD, ...).

import { effettoAttivo, livello } from "./effetti.js";
import { parametri, aggiornaCampi, reimpostaCampi, elencoCampi } from "./istanze_campo.js";
import { preparaZone } from "./istanze_zone.js";
import { creaNatura } from "./istanze_natura.js";

// dissolvenza  sfumatura a puntini ai limiti di distanza e tra i livelli di dettaglio (spenta: taglio netto)
// distanza     moltiplica la distanza di cartelli, arredo, paletti, righe, marciapiedi (1 = i metri scritti nei file)
// alberi       ricco/vicino/medio = metri dove finiscono le forme ricche (solo bosco), quelle normali e quelle medie; cespugli = dove spariscono i cespugli;
//              ombreBosco = anche gli alberi del bosco fanno ombra (quelli di citta' sempre). Il raggio totale e la
//              densita' dei boschi restano in impostazioni.js (raggioAlberi, densitaAlberi)
// erba         moltiplicatori di raggio e densita' scritti in impostazioni.js (erba, densitaErba)
// natura       raggio in metri (0 = spenta) e densita' di massi, ghiaioni e tronchi
export const PRESET = {
  bassa: { dissolvenza: false, distanza: 0.7, alberi: { ricco: 0, vicino: 16, medio: 60, cespugli: 60, ombreBosco: false }, erba: { raggio: 1, densita: 1 }, natura: { raggio: 0, densita: 0 } },
  media: { dissolvenza: true, distanza: 0.85, alberi: { ricco: 10, vicino: 35, medio: 100, cespugli: 110, ombreBosco: false }, erba: { raggio: 1.4, densita: 1.3 }, natura: { raggio: 170, densita: 0.7 } },
  alta: { dissolvenza: true, distanza: 1, alberi: { ricco: 25, vicino: 65, medio: 170, cespugli: 170, ombreBosco: true }, erba: { raggio: 1.6, densita: 1.5 }, natura: { raggio: 260, densita: 1 } },
  ultra: { dissolvenza: true, distanza: 1.5, alberi: { ricco: 45, vicino: 110, medio: 260, cespugli: 260, ombreBosco: true }, erba: { raggio: 1.6, densita: 1.6 }, natura: { raggio: 380, densita: 1.3 } }
};

export function creaIstanze(ctx) {
  const i = { dissolvenza: true, natura: null, campi: elencoCampi };

  // impostazioni.js chiama questa PRIMA di impostaAlberi / impostaErba / impostaStrade, che leggono "parametri"
  i.imposta = function (chiave) {
    const p = livello(PRESET, chiave);
    i.dissolvenza = p.dissolvenza && effettoAttivo("dissolvenza");
    parametri.dissolvenza = i.dissolvenza;
    parametri.distanza = p.distanza;
    parametri.alberi = p.alberi;
    parametri.erba = p.erba;
    parametri.natura = p.natura;
    reimpostaCampi();
    if (i.natura) i.natura.imposta();
  };

  i.prepara = function (mondo) {
    preparaZone(mondo);
    i.natura = creaNatura(ctx, mondo);
    i.natura.imposta();
  };

  i.aggiorna = function (stato) {
    if (i.natura) i.natura.aggiorna(stato.x, stato.z, stato.dt);
    aggiornaCampi(stato.telecamera);
  };
  return i;
}
