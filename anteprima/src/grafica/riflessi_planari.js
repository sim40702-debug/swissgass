// RIFLESSI PLANARI: telecamera specchiata con taglio obliquo per le superfici davvero piane e importanti
// (lago, bacini, pozzanghere e asfalto bagnato vicino alla moto). Altrove: mappa d'ambiente (reflection probe).
// Proprietario: subagent 3 (PLANAR REFLECTIONS). Versione base del coordinatore: vuota (l'acqua riflette solo il cielo).
//
// CONTRATTO (non cambiare): creaRiflessiPlanari(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "riflessi" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato
//   aggiorna(stato)          ogni fotogramma, PRIMA del disegno della scena: qui si disegnano le riflessioni
//                            (in HDR lineare, su un bersaglio a risoluzione ridotta; mai sullo schermo)
// stato = { dt, tempo, telecamera, moto, ambiente, mondo, scena, x, z }
// Regole: al massimo 2 riflessioni attive insieme; nessuna ricorsione (la superficie riflettente non si disegna
// nella propria riflessione); si aggiorna solo se la superficie e' visibile.

import { effettoAttivo, livello } from "./effetti.js";

export const PRESET = {
  bassa: { attivo: false, scala: 0, massimo: 0 },
  media: { attivo: true, scala: 0.33, massimo: 1 },
  alta: { attivo: true, scala: 0.5, massimo: 2 },
  ultra: { attivo: true, scala: 0.5, massimo: 2 }
};

export function creaRiflessiPlanari(ctx) {
  void ctx;
  const r = { attivo: false, preset: PRESET.media };
  r.imposta = function (chiave) {
    r.preset = livello(PRESET, chiave);
    r.attivo = r.preset.attivo && effettoAttivo("riflessi");
  };
  r.prepara = function () {};
  r.aggiorna = function () {};
  return r;
}
