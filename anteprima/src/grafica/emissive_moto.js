// Luci della moto, dell'auto e del pilota: faro, luce di posizione, stop. Proprietario: subagent 4.
// I modelli .glb hanno gia' le parti giuste (materiali "Fanale", "Luce_Rossa", "Faro_Auto", "Stop_Auto") ma senza emissione:
// qui si accendono secondo la scala comune. La luce che il faro butta sulla strada e' la SpotLight "faro" di gioco.js.

import { collegaEmissivo, cambiaSorgente, scollegaEmissivo } from "./emissive_scala.js";

const DAVANTI = /^(Fanale|Faro_Auto)/, DIETRO = /^(Luce_Rossa|Stop_Auto)/;

export function creaLuciMoto() {
  let modello = null, velocita = 0, frena = 0;
  const davanti = [], dietro = [];
  return {
    davanti: davanti, dietro: dietro,
    aggiorna: function (moto, dt) {
      if (moto.modello !== modello) {      // garage: moto cambiata
        for (const m of davanti.concat(dietro)) scollegaEmissivo(m);
        davanti.length = dietro.length = 0;
        modello = moto.modello;
        if (modello) modello.traverse(function (o) {
          for (const m of o.isMesh ? [].concat(o.material) : []) {
            if (davanti.includes(m) || dietro.includes(m)) continue;
            if (DAVANTI.test(m.name)) davanti.push(collegaEmissivo(m, "faro"));
            else if (DIETRO.test(m.name)) dietro.push(collegaEmissivo(m, "fanalino"));
          }
        });
      }
      // stop: si accende quando la moto rallenta piu' del solo freno motore, e resta acceso almeno 0.15 s
      const v = Math.abs(moto.velocita || 0);
      if (dt > 0) {
        if ((velocita - v) / dt > 3.5) frena = 0.15; else frena -= dt;
        velocita = v;
      }
      for (const m of dietro) cambiaSorgente(m, frena > 0 ? "stop" : "fanalino");
    }
  };
}
