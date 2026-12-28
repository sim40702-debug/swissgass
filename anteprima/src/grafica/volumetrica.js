// LUCE VOLUMETRICA: raggi e foschia che rispettano le ombre.
// Anello della catena: scena HDR > [LUCE VOLUMETRICA] > bagliore > tone mapping.
// Proprietario: subagent 5 (VOLUMETRIC LIGHT).
// Come funziona e come si regola: docs/grafica/volumetrica.md (programmi in volumetrica_glsl.js, ombra dei monti in volumetrica_terra.js).
//
// CONTRATTO (non cambiare): creaVolumetrica(ctx) ritorna
//   glsl        testo GLSL incluso nel passaggio di COMPOSIZIONE HDR di postprocesso.js; deve definire
//                 vec3 volumetricaApplica(vec3 coloreHDR, vec2 uv, float profondita)
//               (profondita' = valore grezzo 0-1 del buffer; i nomi di uniformi e funzioni iniziano con "uVol"/"vol")
//   uniformi    oggetto di uniformi usate da quel GLSL (vengono unite a quelle del passaggio)
//   attiva      true se in questo fotogramma c'e' qualcosa da comporre (altrimenti il passaggio puo' saltare)
//   imposta(chiaveQualita)            preset + interruttore "volumetrica" (effetti.js)
//   ridimensiona(larghezza, altezza)
//   disegna(stato)                    chiamata prima della composizione: qui vanno i passaggi a risoluzione ridotta
// stato = { texScena, texProfondita, telecamera, ambiente, sole, notte, tempo, dt, larghezza, altezza, atmo }
//   atmo = { direzioneSole (Vector3), grigio (0-1) }

import * as THREE from "three";
import { effettoAttivo, livello } from "./effetti.js";
import { materialeSchermo } from "./schermo.js";
import { RACCOLTA, STORIA, SOLE_VISTO, COMPOSIZIONE } from "./volumetrica_glsl.js";
import { creaTerra } from "./volumetrica_terra.js";

// scala = parte della risoluzione; righe = massimo di righe della versione ridotta (il costo non cresce in 4K);
// vicini = passi dove arriva la mappa delle ombre, lontani = passi fino al cielo; storia = peso del fotogramma nuovo;
// lampade = lampioni con il cono di luce nella foschia
export const PRESET = {
  bassa: { attivo: false },
  media: { attivo: true, scala: 0.25, righe: 270, vicini: 5, lontani: 4, storia: 0.12, lampade: 0 },
  alta: { attivo: true, scala: 0.5, righe: 540, vicini: 10, lontani: 6, storia: 0.15, lampade: 4 },
  ultra: { attivo: true, scala: 0.5, righe: 1080, vicini: 16, lontani: 8, storia: 0.15, lampade: 6 }
};

const MAX_LAMPADE = 6;
const NEBBIA_VICINA = 0.42;      // con la foschia volumetrica la nebbia di scena comincia piu' lontano (senza: 0.18)
const DIFFUSIONE = 0.05;         // forza della luce del sole diffusa dalla foschia
const RAGGI = 5;                 // contrasto dei raggi tra le cose vicine (1 = fisico: quasi invisibili)
const BRILLIO = 6;               // quanto brillano i raggi tra chiome e case (0 = niente)
const PORTATA_LAMPADE = 60;      // m
const CELLA_LAMPADE = 60;        // la griglia di emissive_luci.js

const BERSAGLIO = { type: THREE.HalfFloatType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, depthBuffer: false };

export function creaVolumetrica(ctx) {
  const amb = ctx.ambiente;
  const avanti = new THREE.Vector3(), vSole = new THREE.Vector3(), scarto = new THREE.Vector3(), xAsse = new THREE.Vector3(), yAsse = new THREE.Vector3(), zAsse = new THREE.Vector3();
  const vuota = new THREE.DataTexture(new Uint8Array([0, 0, 0, 0]), 1, 1);
  vuota.needsUpdate = true;
  const terra = creaTerra(ctx);

  const base = { value: new THREE.Matrix3() }, nearFar = { value: new THREE.Vector2(0.3, 9000) };
  const sole = { value: new THREE.Vector3(0.5, 0.5, 0) }, aspetto = { value: 1.78 }, prof = { value: null };
  const lampade = [];
  for (let i = 0; i < MAX_LAMPADE; i++) lampade.push(new THREE.Vector4());

  const uRaccolta = {
    uVolBase: base, uVolNearFar: nearFar, tProfondita: prof, tVolTerra: { value: vuota }, tVolOmbre: { value: vuota }, uVolOmbreMat: { value: new THREE.Matrix4() },
    uVolOmbre: { value: new THREE.Vector2(0, 80) }, uVolTerra: { value: new THREE.Vector4(0, 0, 1, 0) }, uVolOcchio: { value: new THREE.Vector3() },
    uVolAria: { value: new THREE.Vector4(0, 500, 0, 35) }, uVolGalleria: { value: new THREE.Vector2(0, 1) }, uVolQuotaBase: { value: 193 }, uVolFase: { value: 0 }, uVolRaggi: { value: RAGGI },
    uVolNLampade: { value: 0 }, uVolLampade: { value: lampade }
  };
  const uStoria = {
    uVolBase: base, uVolNearFar: nearFar, tVolGrezza: { value: null }, tVolStoria: { value: null }, uVolPrima: { value: new THREE.Matrix4() },
    uVolSpostato: { value: new THREE.Vector3() }, uVolPeso: { value: 1 }
  };
  const uSole = { tProfondita: prof, tVolPrima: { value: null }, uVolSole: sole, uVolAspetto: aspetto, uVolPesoSole: { value: 1 } };
  const matStoria = materialeSchermo(STORIA, uStoria), matSole = materialeSchermo(SOLE_VISTO, uSole);
  let matRaccolta = null;

  const grezza = new THREE.WebGLRenderTarget(4, 4, Object.assign({}, BERSAGLIO, { minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter }));
  let nuova = new THREE.WebGLRenderTarget(4, 4, BERSAGLIO), vecchia = new THREE.WebGLRenderTarget(4, 4, BERSAGLIO);
  let soleNuovo = new THREE.WebGLRenderTarget(1, 1, BERSAGLIO), soleVecchio = new THREE.WebGLRenderTarget(1, 1, BERSAGLIO);

  const v = {
    glsl: COMPOSIZIONE,
    uniformi: {
      uVolBase: base, uVolNearFar: nearFar, uVolSole: sole, uVolAspetto: aspetto, tVolNebbia: { value: vuota }, tVolSole: { value: vuota }, uVolForza: { value: 0 },
      uVolDensa: { value: 0 }, uVolCielo: { value: 0 }, uVolNebbia: { value: new THREE.Vector2(0, 1) }, uVolColore: { value: new THREE.Vector3() }, uVolAmbra: { value: 1 }, uVolLuce: { value: new THREE.Vector3() },
      uVolVerso: { value: new THREE.Vector3(0, 1, 0) }, uVolLampada: { value: new THREE.Vector3() },
      uVolBrillio: { value: new THREE.Vector2(0, 80) }
    },
    attiva: false,
    abilitata: false,
    preset: PRESET.bassa,
    terra: terra,
    galleria: 0,          // quanto siamo in galleria (0-1, con dissolvenza)
    passaggi: 0,          // passaggi fatti nell'ultimo fotogramma (prove)
    storiaValida: false,
    bersagli: function () { return { grezza: grezza, nebbia: vecchia, sole: soleVecchio }; }     // gli ultimi disegnati (prove)
  };
  let larghezza = 0, altezza = 0, fase = 0, soleValido = false;
  const occhioPrima = new THREE.Vector3(), vistaPrima = new THREE.Matrix4(), vista = new THREE.Matrix4();

  v.prepara = function (mondo) { terra.prepara(mondo.terreno); };

  v.imposta = function (chiave) {
    const p = livello(PRESET, chiave), prima = v.preset;
    v.preset = p;
    v.abilitata = p.attivo && effettoAttivo("volumetrica");
    amb.nebbiaVicina = v.abilitata ? NEBBIA_VICINA : null;
    v.storiaValida = false;
    if (v.abilitata) {
      // il numero di passi sta nel programma: si ricompila solo cambiando qualita' dal menu
      if (!matRaccolta || prima.vicini !== p.vicini || prima.lontani !== p.lontani) {
        if (matRaccolta) matRaccolta.dispose();
        matRaccolta = materialeSchermo(RACCOLTA, uRaccolta, { defines: { PASSI_VICINI: p.vicini, PASSI_LONTANI: p.lontani, LAMPADE: MAX_LAMPADE } });
      }
      misura();
    } else {
      v.attiva = false;
      v.uniformi.uVolForza.value = 0;
      sole.value.z = 0;
      for (const b of [grezza, nuova, vecchia, soleNuovo, soleVecchio]) b.dispose();
      terra.libera();
    }
  };

  function misura() {
    if (!v.abilitata || larghezza === 0) return;
    const s = Math.min(v.preset.scala, v.preset.righe / altezza), w = Math.max(4, Math.round(larghezza * s)), h = Math.max(4, Math.round(altezza * s));
    if (w === grezza.width && h === grezza.height) return;
    for (const b of [grezza, nuova, vecchia]) b.setSize(w, h);
    v.storiaValida = false;
  }
  v.ridimensiona = function (w, h) { larghezza = w; altezza = h; misura(); };

  // Lampioni vicini (sola lettura della riserva di emissive_luci.js). La forza sfuma con la distanza: nessuno compare di colpo
  const vicini = [];
  function trovaLampade(cam, notte, densa) {
    const quante = v.preset.lampade, b = ctx.grafica && ctx.grafica.bagliore, riserva = b && b.emissive && b.emissive.riserva;
    uRaccolta.uVolNLampade.value = 0;
    if (!quante || !riserva || notte < 0.02 || densa <= 0) return;
    vicini.length = 0;
    const c = CELLA_LAMPADE, cx = Math.floor(cam.x / c), cz = Math.floor(cam.z / c);
    for (let i = cx - 1; i <= cx + 1; i++) for (let j = cz - 1; j <= cz + 1; j++) {
      const l = riserva.griglia.get(i + "," + j);
      if (!l) continue;
      for (const s of l) {
        if (s.tipo.nome !== "lampione") continue;
        const dx = s.x - cam.x, dy = s.y - cam.y, dz = s.z - cam.z;
        // dietro le spalle non serve
        if (dx * avanti.x + dy * avanti.y + dz * avanti.z < -6) continue;
        const d = Math.hypot(dx, dy * 2, dz);
        if (d < PORTATA_LAMPADE) vicini.push({ s: s, d: d });
      }
    }
    vicini.sort(function (a, b) { return a.d - b.d; });
    const n = Math.min(quante, vicini.length), limite = vicini.length > n ? vicini[n].d : PORTATA_LAMPADE;
    for (let i = 0; i < n; i++) {
      const s = vicini[i].s, t = s.tipo, q = Math.min(1, Math.max(0, (limite - vicini[i].d) / (limite * 0.35)));
      // candele (E x h2) x densita' / 4 pi
      lampade[i].set(s.x, s.y, s.z, t.illuminamento * t.alta * t.alta * q * notte * densa / 12.566);
      v.uniformi.uVolLampada.value.set(t.colore.r, t.colore.g, t.colore.b);
    }
    uRaccolta.uVolNLampade.value = n;
  }

  // In galleria niente aria di fuori fino all'apertura che si ha davanti
  function guardaGalleria(stato, salto) {
    const g = ctx.grafica && ctx.grafica.gallerie, dentro = !!(g && g.stato && g.stato.dentro);
    const passo = salto ? 1 : Math.min(stato.dt, 0.1) / 0.6;
    v.galleria = dentro ? Math.min(1, v.galleria + passo) : Math.max(0, v.galleria - passo);
    let metri = 1e5;
    if (g && v.galleria > 0) {
      const c = stato.telecamera.position;
      for (const a of g.aperture) {
        const dx = a.x - c.x, dy = a.y - c.y, dz = a.z - c.z;
        if (Math.abs(dy) > 80 || dx * avanti.x + dz * avanti.z < 1) continue;
        metri = Math.min(metri, Math.hypot(dx, dy, dz));
      }
    }
    uRaccolta.uVolGalleria.value.set(v.galleria, Math.max(1, metri));
    return !!(g && g.profondo);
  }

  v.disegna = function (stato) {
    const u = v.uniformi, telecamera = stato.telecamera, atmo = stato.atmo;
    sole.value.z = 0;
    u.uVolForza.value = 0;
    v.attiva = false;
    v.passaggi = 0;
    if (!v.abilitata || !amb.aria) return;
    aspetto.value = telecamera.aspect;
    prof.value = stato.texProfondita;
    nearFar.value.set(telecamera.near, telecamera.far);
    telecamera.getWorldDirection(avanti);
    const cam = telecamera.position, salto = scarto.copy(cam).sub(occhioPrima).lengthSq() > 900;
    const profondo = guardaGalleria(stato, salto);
    if (profondo && v.galleria >= 1) {       // sotto la montagna: nessun passaggio, nessun costo
      occhioPrima.copy(cam);
      v.storiaValida = soleValido = false;
      return;
    }
    const aria = amb.aria, fuori = 1 - v.galleria;

    // --- sole sullo schermo: riverbero solo se e' davanti, sopra l'orizzonte e non coperto dalle nuvole
    if (atmo && atmo.direzioneSole && atmo.direzioneSole.y > 0.02 && fuori > 0) {
      const davanti = avanti.dot(atmo.direzioneSole);
      if (davanti > 0.15) {
        vSole.copy(atmo.direzioneSole).multiplyScalar(1000).add(cam).project(telecamera);
        sole.value.set(vSole.x * 0.5 + 0.5, vSole.y * 0.5 + 0.5,
          Math.pow((davanti - 0.15) / 0.85, 2.0) * (1 - atmo.grigio * 0.85) * Math.min(1, atmo.direzioneSole.y * 6) * 0.9 * fuori);
        uSole.tVolPrima.value = soleVecchio.texture;
        uSole.uVolPesoSole.value = soleValido && !salto ? Math.min(1, stato.dt * 8) : 1;
        ctx.schermo.passaggio(matSole, soleNuovo);
        u.tVolSole.value = soleNuovo.texture;
        const s = soleNuovo; soleNuovo = soleVecchio; soleVecchio = s;
        soleValido = true;
        v.passaggi++;
      }
    }
    if (sole.value.z <= 0) soleValido = false;

    // --- raggio di vista: colonne = destra, alto, avanti (con l'apertura dell'obiettivo)
    const tg = Math.tan(telecamera.fov * Math.PI / 360);
    telecamera.matrixWorld.extractBasis(xAsse, yAsse, zAsse);
    xAsse.multiplyScalar(tg * telecamera.aspect); yAsse.multiplyScalar(tg);
    base.value.set(xAsse.x, yAsse.x, -zAsse.x, xAsse.y, yAsse.y, -zAsse.y, xAsse.z, yAsse.z, -zAsse.z);

    // --- ombra dei monti e mappa delle ombre
    const r = uRaccolta, luce = ctx.sole;
    terra.aggiorna(amb.direzioneLuce);
    r.tVolTerra.value = terra.pronta ? terra.texture : vuota;
    r.uVolTerra.value.set(terra.angoloX, terra.angoloZ, 1 / terra.lato, terra.pronta ? 1 : 0);
    const mappa = luce.castShadow && luce.shadow.map ? luce.shadow.map.texture : null;
    r.tVolOmbre.value = mappa || vuota;
    r.uVolOmbre.value.set(mappa ? luce.shadow.intensity : 0, luce.shadow.camera.right * 1.5);
    r.uVolOmbreMat.value.copy(luce.shadow.matrix);

    // --- aria
    r.uVolOcchio.value.copy(cam);
    r.uVolQuotaBase.value = aria.quotaBase;
    r.uVolAria.value.set(aria.velo, aria.altezzaVelo, aria.bruma, aria.altezzaBruma);
    const altaV = Math.max(0, cam.y - aria.quotaBase) / aria.altezzaVelo, altaB = Math.max(0, cam.y - terra.fondovalle(cam.x, cam.z)) / aria.altezzaBruma;
    const densa = (aria.velo * Math.exp(-altaV) + aria.bruma * Math.exp(-altaB)) * fuori;
    u.uVolDensa.value = densa;
    u.uVolCielo.value = aria.cielo * fuori;
    u.uVolNebbia.value.set(amb.scena.fog.near, amb.scena.fog.far);
    trovaLampade(cam, stato.notte, densa);
    const n = amb.colore.nebbia, l = luce.color, k = DIFFUSIONE * luce.intensity * aria.luce;
    u.uVolColore.value.set(n.r, n.g, n.b);
    u.uVolAmbra.value = aria.ombra;
    u.uVolLuce.value.set(l.r * k, l.g * k, l.b * k);
    u.uVolVerso.value.copy(aria.verso);
    u.uVolBrillio.value.set(mappa ? densa * BRILLIO : 0, r.uVolOmbre.value.y);

    // --- 1. raccolta
    fase = (fase + 1) % 64;
    r.uVolFase.value = fase;
    ctx.schermo.passaggio(matRaccolta, grezza);

    // --- 2. storia (la telecamera del fotogramma precedente la tiene questo modulo)
    vista.copy(telecamera.matrixWorldInverse).setPosition(0, 0, 0).premultiply(telecamera.projectionMatrix);
    scarto.copy(cam).sub(occhioPrima);
    uStoria.uVolSpostato.value.copy(scarto);
    uStoria.uVolPrima.value.makeTranslation(scarto.x, scarto.y, scarto.z).premultiply(vistaPrima);
    // piu' ci si sposta in un fotogramma, meno conta il passato: i raggi vicini scorrono diversamente da quello che hanno dietro
    uStoria.uVolPeso.value = v.storiaValida && !salto ? Math.min(0.6, v.preset.storia + scarto.length() * 0.7) : 1;
    uStoria.tVolGrezza.value = grezza.texture;
    uStoria.tVolStoria.value = vecchia.texture;
    ctx.schermo.passaggio(matStoria, nuova);
    u.tVolNebbia.value = nuova.texture;
    const s = nuova; nuova = vecchia; vecchia = s;
    vistaPrima.copy(vista);
    occhioPrima.copy(cam);
    v.storiaValida = true;
    v.passaggi += 2;
    u.uVolForza.value = 1;
    v.attiva = true;
  };

  return v;
}
