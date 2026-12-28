// Gli scenari registrati. "guida" riceve il mondo e ritorna una funzione (moto, secondi, passo) -> tasti premuti.
import { percorso, segui } from "./pilota_automatico.mjs";

// Sequenza scritta a mano: [["su+sinistra", secondi], ...]
const seq = (...parti) => () => {
  let fine = 0;
  const tratti = parti.map(([tasti, s]) => { fine += s; return [fine, Object.fromEntries(tasti.split("+").filter(Boolean).map((n) => [n, true]))]; });
  return (m, t) => (tratti.find((q) => t < q[0] - 1e-9) || tratti[tratti.length - 1])[1];
};
// Un tasto premuto solo per il primo passo (I)
const conMappa = (guida) => (mondo) => { const g = guida(mondo); return (m, t, i) => Object.assign({}, g(m, t, i), i === 0 ? { mappa: true } : {}); };
const nord = { dx: 0, dz: -1 };
const da = (x, z, v, altro) => Object.assign({ x, y: 0, z, v: v / 3.6 }, nord, altro);      // v in km/h
let seme = 100;
const S = (nome, mondo, veicolo, avvio, secondi, guida, altro) => Object.assign({ nome, mondo, veicolo, seme: seme++, avvio, secondi, guida }, altro);

const TUTTE = ["sm450", "sm690", "strada700", "naked890", "sport1000", "enduro450", "scooter125"];
const corsia = (k, v, altro) => da(100 * k, 690, v, altro);

export const SINTETICI = [
  // ogni moto: da ferma a tutto gas, frenata, curva
  ...TUTTE.map((id) => S("gas-frena-curva " + id, "piano", id, da(0, 5900, 0), 26, seq(["su", 12], ["", 1.5], ["giu", 2], ["su", 2.5], ["su+sinistra", 2], ["destra", 2], ["", 1], ["giu+frenoDietro", 3]))),
  S("velocita massima sm450", "piano", "sm450", da(0, 5900, 60), 60, seq(["su", 60]), { ogni: 12 }),
  S("velocita massima sport1000", "piano", "sport1000", da(0, 5900, 150), 60, seq(["su", 60]), { ogni: 12 }),
  S("frenata davanti", "piano", "sm450", da(0, 0, 110), 5, seq(["giu", 5])),
  S("frenata dietro", "piano", "sm450", da(0, 0, 80), 6, seq(["frenoDietro", 6])),
  S("frenata insieme", "piano", "sport1000", da(0, 0, 160), 6, seq(["giu+frenoDietro", 6])),
  S("retromarcia", "piano", "sm450", da(0, 0, 0), 8, seq(["giu", 3], ["giu+sinistra", 2], ["", 1], ["su", 2])),
  ...[20, 50, 90, 130].map((v) => S("curva a " + v, "piano", "sm450", da(0, 1000, v), 8, seq(["su", 0.3], ["sinistra", 3], ["su+destra", 3], ["", 1.7]))),
  S("cerchio di aderenza", "piano", "sm450", da(0, 1000, 100), 7, seq(["sinistra", 1.2], ["sinistra+giu", 5.8])),
  S("scivolata frenando in piega", "piano", "sport1000", da(0, 1000, 150), 14, seq(["sinistra", 0.8], ["sinistra+giu", 0.5], ["su+sinistra", 0.6], ["sinistra+giu+frenoDietro", 12.1])),
  S("scivolata sui ciottoli", "fondi", "strada700", da(0, -190, 60), 12, seq(["su", 0.4], ["su+sinistra", 1.2], ["sinistra+giu", 10.4])),
  S("impennata libera e ribaltamento", "piano", "sm450", da(0, 3000, 15), 12, seq(["su+pesoDietro", 12])),
  S("impennata breve", "piano", "sm690", da(0, 3000, 20), 8, seq(["su+pesoDietro", 0.7], ["su", 1.5], ["", 1], ["su+pesoDietro", 0.6], ["pesoDietro", 4.2])),
  S("impennata dosata col freno dietro", "piano", "sm450", da(0, 5000, 20), 16, () => (m) => ({ su: true, pesoDietro: true, frenoDietro: m.impennata > 0.6 || (m.impennata > 0.35 && m.velImpennata > 0.5) })),
  S("impennata sport1000", "piano", "sport1000", da(0, 5000, 30), 12, () => (m, t) => ({ su: t < 9, pesoDietro: true, frenoDietro: m.impennata > 0.5, sinistra: t > 4 && t < 5 })),
  S("mappa impennate", "piano", "sm450", da(0, 5000, 5), 14, conMappa(seq(["su", 5], ["su+sinistra", 1], ["", 2.5], ["su", 2], ["su+frenoDietro", 1.5], ["", 2]))),
  S("mappa impennate scooter125", "piano", "scooter125", da(0, 5000, 0), 9, seq(["su", 6], ["giu", 3]), { mappa: true }),
  S("stoppie", "piano", "sm450", da(0, 3000, 90), 6, seq(["giu+pesoAvanti", 0.5], ["pesoAvanti", 0.8], ["giu+pesoAvanti", 0.45], ["", 4.25])),
  S("stoppie troppo forte", "piano", "sport1000", da(0, 3000, 140), 9, seq(["giu+pesoAvanti", 9])),
  S("derapata", "piano", "sm450", da(0, 3000, 70), 9, seq(["frenoDietro+sinistra", 1.3], ["su+sinistra", 1], ["frenoDietro+destra", 1.2], ["su", 2], ["frenoDietro+sinistra+giu", 0.8], ["su", 2.7])),
  S("highside", "piano", "sm690", da(0, 3000, 150), 10, seq(["sinistra", 0.5], ["sinistra+frenoDietro", 9.5])),
  S("fondi diversi", "fondi", "sm450", da(3, -5, 60), 60, () => (m, t) => ({ su: m.velocita < 17, sinistra: t % 6 > 1 && t % 6 < 1.4, destra: t % 6 > 3 && t % 6 < 3.4 })),
  S("salita", "rilievi", "sm450", corsia(0, 0), 24, seq(["su", 14], ["", 10])),
  S("salita scooter125", "rilievi", "scooter125", corsia(0, 0), 30, seq(["su", 25], ["", 5])),
  S("discesa", "rilievi", "sm450", corsia(1, 20, { y: 100 }), 22, seq(["", 14], ["giu", 1], ["su", 2], ["giu+frenoDietro", 5])),
  S("cresta forte", "rilievi", "sm450", corsia(2, 125), 10, seq(["su", 6], ["", 2], ["giu", 2])),
  S("cresta piano", "rilievi", "sm450", corsia(2, 60), 14, () => (m) => ({ su: m.velocita < 16.7 })),
  S("salto e atterraggio morbido", "rilievi", "enduro450", corsia(3, 80), 11, () => (m) => ({ su: m.velocita < 24 })),
  S("salto e atterraggio duro", "rilievi", "sm450", corsia(4, 90, { y: 60 }), 13, () => (m) => ({ su: m.velocita < 25 })),
  S("dossi", "rilievi", "strada700", corsia(5, 50), 16, () => (m, t) => ({ su: m.velocita < 14 + t })),
  S("gradini", "rilievi", "sm690", corsia(6, 40), 18, () => (m, t) => ({ su: m.velocita < 10 + t * 0.7 })),
  S("rilievi a scala", "scala", "sm450", corsia(5, 50), 14, () => (m, t) => ({ su: m.velocita < 10 + t })),
  S("salto a scala", "scala", "enduro450", corsia(3, 80), 11, () => (m) => ({ su: m.velocita < 24 })),
  S("urto forte con un edificio", "piano", "sm450", da(100, 0, 70), 8, seq(["su", 8])),
  S("urto piano con un edificio", "piano", "sm450", da(100, -165, 10), 6, seq(["", 2], ["su", 1], ["", 3])),
  S("fuoristrada", "monte", "enduro450", { x: 0, y: "suolo", z: 60, dx: 1, dz: -0.4, v: 8 }, 24, () => (m, t) => ({ su: t % 7 < 5, sinistra: t % 9 > 3 && t % 9 < 4.2, destra: t % 9 > 6 && t % 9 < 7.8, giu: t % 7 > 6.2 })),
  S("contro la montagna", "monte", "sm450", { x: 60, y: "suolo", z: -60, dx: 0, dz: -1, v: 22 }, 16, seq(["su", 16])),
  S("contro la montagna piano", "monte", "enduro450", { x: 60, y: "suolo", z: -180, dx: 0, dz: -1, v: 3 }, 20, seq(["su", 20])),
  S("lago", "monte", "sm450", { x: 0, y: "suolo", z: 170, dx: 0.1, dz: 1, v: 12 }, 20, seq(["su", 12], ["giu", 4], ["", 4])),
  S("galleria e bordo del mondo", "monte", "sm690", { x: 200, y: 21.2, z: -20, dx: 0, dz: -1, v: 20 }, 26, () => (m) => ({ su: m.velocita < 28 })),
  S("tasto R", "monte", "sm450", { x: 100, y: "suolo", z: 80, dx: -1, dz: -0.2, v: 10 }, 9, () => (m, t, i) => ({ su: t < 6, riparti: i === 240, destra: t > 5 })),
  // Drift GT
  S("auto gas-frena-curva", "piano", "driftgt", da(0, 5900, 0), 24, seq(["su", 8], ["su+sinistra", 2], ["", 1], ["destra", 2], ["giu", 3], ["giu+sinistra", 3], ["su", 5])),
  S("auto derapata di potenza", "piano", "driftgt", da(0, 3000, 80), 14, seq(["su+sinistra", 4], ["su+destra", 3], ["su", 2], ["destra", 3], ["", 2])),
  S("auto freno a mano", "piano", "driftgt", da(0, 3000, 70), 10, seq(["frenoDietro+sinistra", 1.2], ["su+destra", 1.5], ["frenoDietro+destra", 1], ["su+sinistra", 1.3], ["su", 5])),
  S("auto testacoda", "piano", "driftgt", da(0, 3000, 90), 12, seq(["sinistra", 0.4], ["frenoDietro+sinistra", 6], ["su+sinistra", 2], ["", 3.6])),
  // il testacoda vero non si raggiunge guidando sul piano: si parte gia' di traverso di 110 gradi
  S("auto oltre i 100 gradi", "piano", "driftgt", da(0, 3000, 60, { traverso: 1.95 }), 8, seq(["", 2], ["su+sinistra", 3], ["su", 3])),
  S("auto urto forte", "piano", "driftgt", da(100, 0, 60), 8, seq(["su", 8])),
  S("auto urto piano", "piano", "driftgt", da(100, -160, 25), 6, seq(["", 3], ["su", 1], ["", 2])),
  S("auto sui fondi", "fondi", "driftgt", da(0, -5, 60), 30, () => (m, t) => ({ su: m.velocita < 19, sinistra: t % 6 > 1 && t % 6 < 1.5, destra: t % 6 > 3 && t % 6 < 3.5 })),
  S("auto sul prato", "monte", "driftgt", { x: 0, y: "suolo", z: 60, dx: 1, dz: -0.3, v: 18 }, 24, () => (m, t) => ({ su: t % 7 < 5, sinistra: t % 9 > 3 && t % 9 < 4.5, destra: t % 9 > 6 && t % 9 < 7.5 })),
  S("auto contro la montagna", "monte", "driftgt", { x: 60, y: "suolo", z: -60, dx: 0, dz: -1, v: 24 }, 12, seq(["su", 12])),
  S("auto sui rilievi", "rilievi", "driftgt", corsia(5, 40), 16, () => (m) => ({ su: m.velocita < 18 }))
];

export function scenariLocarno(mondo) {
  const L = (nome, veicolo, avvio, secondi, guida, altro) => S(nome, "locarno", veicolo, avvio, secondi, guida, altro);
  // percorso sulla rete: si parte dal primo punto gia' girati nel verso giusto. "extra" aggiunge tasti a quelli del pilota
  const R = function (nome, veicolo, tappe, v, laterale, secondi, extra, filtro, altro) {
    const punti = percorso(mondo.strade, tappe, filtro);
    const avvio = { x: punti[0][0], z: punti[0][1], dx: punti[1][0] - punti[0][0], dz: punti[1][1] - punti[0][1] };
    return L(nome, veicolo, avvio, secondi, () => { const g = segui(punti, v, laterale); return (m, t, i) => Object.assign(g(m, t, i), extra ? extra(m, t, i) : {}); }, altro);
  };
  const veloci = (s) => s.t === "trunk" || s.t === "trunk_link";
  return [
    R("Piazza Grande e lungolago", "sm450", [[804, -18], [640, 60], [1000, 120], [1500, -150]], 13, 4, 60),
    R("citta vecchia piano", "scooter125", [[760, -60], [560, -160], [380, 40], [800, 200]], 9, 3, 60),
    R("gas a fondo in citta con derapate", "sm690", [[1000, 120], [300, 300], [-400, 260]], 24, 8, 45, (m, t) => ({ frenoDietro: t % 5 > 4.3, pesoDietro: t % 8 < 0.4 })),
    R("galleria Mappo Morettina", "sport1000", [[4243.2, -1208.5], [1200, -500]], 45, 7, 45, null, veloci, { ogni: 12 }),
    R("ponti e svincolo A13", "naked890", [[5679, -435], [4243, -1208]], 33, 7, 40),
    R("Valle Verzasca", "sm450", [[5263, -3698], [5600, -6500]], 22, 6, 60),
    R("tornanti di Mergoscia", "enduro450", [[4480, -3268], [3900, -3900]], 20, 6.5, 50),
    R("Drift GT in citta", "driftgt", [[1000, 120], [300, 300], [-400, 260]], 20, 8, 45, (m, t) => ({ frenoDietro: t % 6 > 5.3 })),
    L("sulla piazza e contro le case", "sm450", { x: 850, z: -20 }, 40, () => (m, t) => ({ su: m.velocita < 7 + 6 * (Math.floor(t / 6) % 2), sinistra: t % 7 > 2 && t % 7 < 3.3, destra: t % 11 > 6 && t % 11 < 7.6 })),
    L("giu dalla montagna", "enduro450", prato(mondo), 40, () => (m, t) => ({ su: t % 5 < 3.5, sinistra: t % 8 > 2 && t % 8 < 3.2, destra: t % 8 > 5 && t % 8 < 6 })),
    L("dritto contro la montagna", "sm450", { x: 3900, z: -3900 }, 14, () => () => ({ su: true })),
    L("pontile e lago", "sm450", pontile(mondo), 25, () => (m, t) => ({ su: m.velocita < 8 && t < 18, giu: t > 20 }))
  ];
}
// Un prato in discesa dolce lontano da strade e case (il primo che si trova): [x, z] e verso della discesa
function prato(mondo) {
  const t = mondo.terreno, q = (x, z) => t.quote[Math.round((z + t.metaZ) / t.passo) * t.colonne + Math.round((x + t.metaX) / t.passo)];
  const cella = (x, z) => Math.floor(x / 40) + "," + Math.floor(z / 40);
  for (let x = -6000; x < 6000; x += 90) for (let z = -7000; z < 0; z += 90) {
    const y = q(x, z), gx = (q(x + 40, z) - q(x - 40, z)) / 80, gz = (q(x, z + 40) - q(x, z - 40)) / 80, g = Math.hypot(gx, gz);
    if (g < 0.12 || g > 0.3) continue;
    let buono = true;
    for (let d = 0; d <= 160 && buono; d += 10) {
      const px = x - gx / g * d, pz = z - gz / g * d, scende = q(px, pz) - q(px - gx / g * 10, pz - gz / g * 10);
      buono = scende > 0 && scende < 4 && !mondo.strade.griglia.has(cella(px, pz)) && !mondo.edifici.griglia.has(cella(px, pz));
    }
    if (buono) return { x, y: "suolo", z, dx: -gx, dz: -gz, v: 6 };
  }
  throw new Error("Nessun prato adatto");
}
// Parte dall'inizio (verso terra) del pontile piu' lungo
function pontile(mondo) {
  let lungo = 0, avvio = null;
  for (const v of mondo.strade.locarno.moli) {
    const p = v.p, n = p.length, l = Math.hypot(p[n - 3] - p[0], p[n - 1] - p[2]);
    if (l > lungo) { lungo = l; avvio = { x: p[0], y: p[1], z: p[2], dx: p[3] - p[0], dz: p[5] - p[2], v: 3 }; }
  }
  return avvio;
}
