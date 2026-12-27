// MATERIALI PBR: texture (albedo sRGB; normal, roughness, metallic, AO, height lineari), variazioni che rompono la
// ripetizione e mappa d'ambiente per la luce indiretta.
// Proprietario: subagent 2 (PBR TEXTURE). Versione base del coordinatore: vuota (i materiali sono creati nei singoli file;
// superfici.js aggiunge macchie, grana e rilievo; meteo_shader.js bagnato e neve; gioco.js crea la mappa d'ambiente dal cielo).
//
// CONTRATTO (non cambiare): creaMaterialiPBR(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "dettaglioMateriali" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato
//   aggiorna(stato)          ogni fotogramma, prima del disegno
// Qui (o in altri file nuovi dentro src/grafica/ con il prefisso "pbr_") vanno i generatori di texture e la libreria
// dei materiali che gli altri file importano.

import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { dettaglio: false, anisotropia: 2, latoTexture: 256 },
  media: { dettaglio: true, anisotropia: 4, latoTexture: 512 },
  alta: { dettaglio: true, anisotropia: 8, latoTexture: 1024 },
  ultra: { dettaglio: true, anisotropia: 16, latoTexture: 1024 }
};

export function creaMaterialiPBR(ctx) {
  void ctx;
  const m = { dettaglio: true, preset: PRESET.media };
  m.imposta = function (chiave) {
    m.preset = livello(PRESET, chiave);
    m.dettaglio = m.preset.dettaglio && effettoAttivo("dettaglioMateriali");
  };
  m.prepara = function () {};
  m.aggiorna = function () {};
  return m;
}
