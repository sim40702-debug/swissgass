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
import { collegaDisegnatore, impostaAnisotropia, preparaBiblioteca, liberaBiblioteca, preparaRumore, statoTexture } from "./pbr_texture.js";
import { impostaLivello, livelloPBR } from "./pbr_shader.js";
import { creaMappaAmbiente } from "./pbr_ambiente.js";

// livello: 0 = materiali semplici di prima (nessuna mappa in piu'), 1 = mappe PBR entro poche decine di metri,
// 2 = piu' lontano, con parallasse e ombra dei vani da vicinissimo, 3 = tutto, con antiripetizione e distanze piene. latoTexture = lato di ogni strato della biblioteca:
// 1024 = circa 250-500 punti per metro secondo la misura vera della foto, 512 = la meta'.
export const PRESET = {
  bassa: { dettaglio: false, livello: 0, anisotropia: 2, latoTexture: 512 },
  media: { dettaglio: true, livello: 1, anisotropia: 2, latoTexture: 512 },
  alta: { dettaglio: true, livello: 2, anisotropia: 2, latoTexture: 1024 },
  ultra: { dettaglio: true, livello: 3, anisotropia: 8, latoTexture: 1024 }
};

export function creaMaterialiPBR(ctx) {
  const m = { dettaglio: true, preset: PRESET.media, livello: livelloPBR, texture: statoTexture() };
  collegaDisegnatore(ctx.disegnatore);
  // la biblioteca parte subito, mentre il gioco carica la mappa: con la qualita' dell'ultima volta (impostazioni.js)
  try {
    const p = livello(PRESET, localStorage.getItem("mrw-qualita") || "media");
    if (p.dettaglio && effettoAttivo("dettaglioMateriali")) { impostaAnisotropia(p.anisotropia); preparaBiblioteca(p.latoTexture); }
  } catch (errore) {
    // memoria del browser non disponibile: si comincia in m.imposta
  }
  m.imposta = function (chiave) {
    m.preset = livello(PRESET, chiave);
    m.dettaglio = m.preset.dettaglio && effettoAttivo("dettaglioMateriali");
    preparaRumore();
    if (m.dettaglio) {
      impostaAnisotropia(m.preset.anisotropia);
      preparaBiblioteca(m.preset.latoTexture);
    }
    impostaLivello(m.dettaglio ? m.preset.livello : 0);
    mappa.terra = m.dettaglio ? 1 : 0;      // in Bassa il cielo di sempre, senza montagne e suolo nei riflessi
    if (!m.dettaglio) liberaBiblioteca();
  };
  m.prepara = function () {};
  // Mappa d'ambiente. gioco.js ne crea ancora una sua (aggiornaRiflessi): quando la cambia, qui si rimette la nostra e la sua
  // si libera al fotogramma dopo. Se il coordinatore toglie aggiornaRiflessi, questo codice continua a funzionare da solo.
  const mappa = creaMappaAmbiente(ctx.disegnatore);
  m.mappaAmbiente = mappa;
  let tempo = 0, daLiberare = null;
  m.aggiorna = function (stato) {
    tempo += stato.dt;
    if (daLiberare) { daLiberare.dispose(); daLiberare = null; }
    const scena = stato.scena;
    if (scena.environment === mappa.texture && !mappa.daRifare(stato.ambiente, tempo)) return;
    const altrui = scena.environment !== mappa.texture ? scena.environment : null;
    if (mappa.daRifare(stato.ambiente, tempo) || altrui) scena.environment = mappa.rifai(stato.ambiente, tempo);
    daLiberare = altrui;
  };
  return m;
}
