// RIFLESSI PLANARI: telecamera specchiata con taglio obliquo per le superfici davvero piane e importanti
// (lago, bacini, pozzanghere e asfalto bagnato vicino alla moto). Altrove: mappa d'ambiente (reflection probe).
// Proprietario: subagent 3 (PLANAR REFLECTIONS). Spiegazione e parametri: docs/grafica/riflessi.md
//
// CONTRATTO (non cambiare): creaRiflessiPlanari(ctx) ritorna
//   imposta(chiaveQualita)   preset + interruttore "riflessi" (effetti.js)
//   prepara(mondo)           una volta, a mondo caricato
//   aggiorna(stato)          ogni fotogramma, PRIMA del disegno della scena: qui si disegnano le riflessioni
//                            (in HDR lineare, su un bersaglio a risoluzione ridotta; mai sullo schermo)
// stato = { dt, tempo, telecamera, moto, ambiente, mondo, scena, x, z }
// Regole: al massimo 2 riflessioni attive insieme; nessuna ricorsione (la superficie riflettente non si disegna
// nella propria riflessione); si aggiorna solo se la superficie e' visibile.
//
// Questo file e' il GESTORE: decide quali canali ("acqua", "strada") sono attivi e cosa entra in ogni riflessione.

import * as THREE from "three";
import { creaRiva, agganciaRiva } from "./riflessi_riva.js";
import { dissolvi } from "./istanze_campo.js";
import { formaTerreno } from "./riflessi_terreno.js";
import { effettoAttivo, livello } from "./effetti.js";
import { canali, impostaRiflessiNegliShader } from "./riflessi_glsl.js";
import { creaSpecchio } from "./riflessi_specchio.js";
import { superfici, registraAcqua, guardaAcqua } from "./riflessi_acqua.js";
import { quotaTerreno } from "../terreno.js";
import { agganciaStrade, creaPianoStrada, uniformiStrada } from "./riflessi_strada.js";

// scala      risoluzione della riflessione rispetto allo schermo
// massimo    quante riflessioni possono essere attive insieme
// alterna    con due attive se ne ridisegna una per fotogramma (l'altra si rilegge agganciata al mondo): costo di una sola
// raggi      letture per punto dove il riflesso e' sfocato (1, 3, 5)
// acqua, strada: vista = metri entro cui un oggetto entra nella riflessione, minimo = grandezza apparente minima (raggio /
//            distanza), alberi = metri entro cui si riflettono gli alberi singoli
export const PRESET = {
  bassa: { attivo: false, scala: 0, massimo: 0 },
  media: { attivo: true, scala: 0.33, massimo: 1, alterna: true, raggi: 3, acqua: { vista: 900, minimo: 0.04, alberi: 200 }, strada: { vista: 110, minimo: 0.03, alberi: 70 } },
  alta: { attivo: true, scala: 0.42, massimo: 2, alterna: true, raggi: 5, acqua: { vista: 1400, minimo: 0.03, alberi: 350 }, strada: { vista: 170, minimo: 0.02, alberi: 110 } },
  ultra: { attivo: true, scala: 0.6, massimo: 2, alterna: false, raggi: 5, acqua: { vista: 2600, minimo: 0.012, alberi: 600 }, strada: { vista: 260, minimo: 0.012, alberi: 170 } }
};

const PARTE_MINIMA = 0.006;      // acqua: sotto lo 0,6% dello schermo non vale un disegno della scena
const DISSOLVI = 0.35;           // secondi per accendere o spegnere una riflessione
const NASCOSTA = 12;             // fotogrammi senza vedere l'acqua prima di spegnerla (evita accendi-spegni dietro i pali)
const PARTICOLARI = /^(liscio|dettagli)$/, PARTICOLARI_M = 350;   // zoccoli, timpani, balconi e comignoli (facciate.js): oltre, niente
const ALTO = 25;                 // metri sopra l'acqua oltre i quali non si riflettono gli alberi vicini alla telecamera
// Campi di istanze (istanze_campo.js) che si riflettono: solo cose alte o luminose. Erba, massi, tombini, cestini... no.
const CAMPI_SI = /^campo-(alberi|arredo|lampade|lampion|piloni|pensiline|semafor)/;

export function creaRiflessiPlanari(ctx) {
  const r = { attivo: false, preset: PRESET.media, stato: { attive: [], acqua: null, disegni: {}, piano: null } };
  let mondo = null, specchio = null, riva = null, forme = null, figliStrade = -1, tRaggi = 0, turno = 0;
  const pianoStrada = creaPianoStrada();
  const canale = {
    acqua: { forza: 0, voluta: false, superficie: null, punti: 0 },
    strada: { forza: 0, voluta: false, punti: 0 }
  };
  r.stato.canale = canale;
  r.stato.pianoStrada = pianoStrada;

  r.imposta = function (chiave) {
    r.preset = livello(PRESET, chiave);
    r.attivo = r.preset.attivo && r.preset.massimo > 0 && effettoAttivo("riflessi");
    impostaRiflessiNegliShader(r.attivo ? 1 : 0);
    alzaLago();
    if (r.attivo) {
      if (!specchio) specchio = r.specchio = creaSpecchio(ctx);
      if (!riva) riva = r.riva = creaRiva(ctx);
      return;
    }
    if (specchio) specchio.libera();
    if (riva) riva.libera();
    for (const c of Object.values(canale)) { c.forza = 0; c.voluta = false; }
    canale.acqua.superficie = null;
    r.stato.attive = [];
  };

  r.prepara = function (m) {
    mondo = m;
    agganciaStrade(ctx.gruppi.strade, true);
    agganciaStrade(ctx.gruppi.esterno, false);
    figliStrade = ctx.gruppi.strade.children.length;
    registraLago(m);
    trovaAlberi();
    if (lago !== null && lago.forma !== null) for (const p of m.terrenoMesh.pezzi) agganciaRiva(p.materiale);
  };

  // Il Lago Maggiore e' il foglio grande quanto la regione creato in terreno.js. Nei dati il pelo dell'acqua e' gia' nel terreno
  // (tutto il lago e' un piatto a 193,4 m) mentre il foglio sta a "livello_lago" = 193,3: dieci centimetri SOTTO. Quello che si
  // vedeva era la foto aerea stesa sul terreno, nera al tramonto. Con i riflessi accesi il foglio sale appena sopra il piatto;
  // spenti (o in Bassa) torna dov'era.
  let lago = null;
  function registraLago(m) {
    const mesh = ctx.gruppi.esterno.children.find(function (o) { return o.isMesh && o.material.userData && o.material.userData.acqua && o.geometry.type === "PlaneGeometry"; });
    if (!mesh) return;
    const livelloDati = m.terreno.info.livello_lago, q = m.terreno.quote, n = m.terreno.colonne;
    const conti = new Map();           // quota (al decimetro) -> punti: il piatto del lago e' di gran lunga la piu' frequente
    for (let r = 0; r < m.terreno.righe; r += 7) for (let c = 0; c < n; c += 7) {
      const y = q[r * n + c];
      if (Math.abs(y - livelloDati) < 0.6) { const k = Math.round(y * 10); conti.set(k, (conti.get(k) || 0) + 1); }
    }
    let piatto = livelloDati, punti = 400;       // 400 campioni = circa 0,3 km2
    for (const [k, v] of conti) if (v > punti) { punti = v; piatto = k / 10; }
    const quota = Math.max(livelloDati, piatto + 0.06);
    lago = { mesh: mesh, prima: mesh.position.y, quota: quota, formaPrima: mesh.geometry, forma: formaLago(m.terreno, quota) };
    registraAcqua({
      nome: "lago", quota: quota, mesh: mesh, minX: -m.terreno.metaX, maxX: m.terreno.metaX, minZ: -m.terreno.metaZ, maxZ: m.terreno.metaZ,
      dentro: function (x, z) { return quotaTerreno(m.terreno, x, z) < quota; }
    });
    alzaLago();
  }
  // Il foglio originale sono due triangoli da 24 km: la profondita' interpolata su lati cosi' lunghi sbaglia di decimetri e il
  // terreno, sei centimetri sotto, spuntava lo stesso. Qui: quadrati da 250 m, solo dove c'e' il lago.
  function formaLago(terreno, quota) {
    const L = 250, nx = Math.ceil(terreno.metaX * 2 / L), nz = Math.ceil(terreno.metaZ * 2 / L), pos = [], nor = [];
    const passo = Math.max(1, Math.floor(L / terreno.passo / 8)), n = terreno.colonne, q = terreno.quote;
    for (let i = 0; i < nx; i++) {
      for (let j = 0; j < nz; j++) {
        const c0 = Math.floor(i * L / terreno.passo), r0 = Math.floor(j * L / terreno.passo);
        const c1 = Math.min(n - 1, Math.ceil((i + 1) * L / terreno.passo)), r1 = Math.min(terreno.righe - 1, Math.ceil((j + 1) * L / terreno.passo));
        let acqua = false;
        for (let rr = r0; rr <= r1 && !acqua; rr += passo) for (let cc = c0; cc <= c1; cc += passo) if (q[rr * n + cc] < quota) { acqua = true; break; }
        if (!acqua) continue;
        // coordinate del foglio sdraiato (rotation.x = -90 gradi): x = est, y = nord
        const x0 = i * L - terreno.metaX, x1 = Math.min(x0 + L, terreno.metaX), y0 = terreno.metaZ - j * L, y1 = Math.max(y0 - L, -terreno.metaZ);
        pos.push(x0, y0, 0, x0, y1, 0, x1, y0, 0, x1, y0, 0, x0, y1, 0, x1, y1, 0);
        for (let k = 0; k < 6; k++) nor.push(0, 0, 1);
      }
    }
    if (pos.length === 0) return null;
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nor, 3));
    return g;
  }
  function alzaLago() {
    if (!lago) return;
    const su = r.attivo && lago.forma !== null;
    lago.mesh.position.y = su ? lago.quota : lago.prima;
    lago.mesh.geometry = su ? lago.forma : lago.formaPrima;
    // da lontano sei centimetri sono meno della precisione della profondita': il foglio si tira un poco avanti
    lago.mesh.material.polygonOffsetUnits = su ? -12 : -1;
  }

  // --- Cosa entra nella riflessione ----------------------------------------------------------------------------------
  // Per ogni oggetto si decide una volta sola di che tipo e' (0 mai, 1 sempre, 2 secondo distanza e grandezza, 3 sagome dei boschi, 4 alberi singoli)
  const tipi = new WeakMap(), centro = new THREE.Vector3(), occhio = new THREE.Vector3();
  function classifica(o) {
    const t = { tipo: 2, sfera: null };
    const mat = Array.isArray(o.material) ? o.material[0] : o.material;
    if (o.isLight || o.type === "Group" || o.type === "Object3D") t.tipo = 1;
    else if (o === ctx.ambiente.cielo || o === ctx.ambiente.stelle || o === ctx.ambiente.luna || o === ctx.ambiente.nuvole) t.tipo = 1;
    else if (!mat || o.isPoints || o.isSprite || (mat.userData && mat.userData.acqua)) t.tipo = 0;
    else if (o.userData.campo) {
      t.tipo = !CAMPI_SI.test(o.name) ? 0 : (o.name.startsWith("campo-alberi") ? 4 : 1);
      if (t.tipo === 4) t.lod = dissolvi(mat);      // distanze del livello di dettaglio (materiale gia' registrato: ritorna le sue)
    }
    else if (o.isInstancedMesh) {
      if (o.boundingSphere === null) o.computeBoundingSphere();
      t.sfera = o.boundingSphere;
      if (o.name === "alberi-lontani") t.tipo = 3;
    } else if (o.isMesh || o.isLine) {
      if (o.geometry.boundingSphere === null) o.geometry.computeBoundingSphere();
      t.sfera = o.geometry.boundingSphere;
    } else t.tipo = 1;
    // un oggetto appena nato non ha ancora la posizione nel mondo (la calcola il disegno vero, dopo di noi)
    o.updateWorldMatrix(true, false);
    if ((t.tipo === 2 || t.tipo === 3) && !(t.sfera && t.sfera.radius > 0)) t.tipo = 1;
    return t;
  }
  let regola = null, inScena = null, conMoto = false, dallAlto = false;
  function scegli(o) {
    if (o.parent === ctx.scena) {
      // sulla scena vera stanno anche particelle, pioggia, segni delle gomme, veli delle gallerie: non si riflettono
      // (e nemmeno "opere": tubi, portali e lampade delle gallerie; la diga sta con il mondo esterno)
      if (o.isLight || o === ctx.gruppi.esterno || o === ctx.gruppi.strade) return true;
      return conMoto && (o === inScena || o === inScena.userData.pilota);
    }
    let t = tipi.get(o);
    if (t === undefined) { t = classifica(o); tipi.set(o, t); }
    if (t.tipo < 2) return t.tipo === 1;
    // per la strada solo i livelli di dettaglio che cominciano entro "alberi" metri: quelli lontani sono sfocati e costavano meta' del passaggio
    if (t.tipo === 4) return conMoto ? t.lod.value.x < regola.alberi * 0.7 : !dallAlto;
    const raggio = t.sfera.radius * o.matrixWorld.getMaxScaleOnAxis();
    const d = centro.copy(t.sfera.center).applyMatrix4(o.matrixWorld).distanceTo(occhio) - raggio;
    if (t.tipo === 3) return d < regola.alberi;
    if (d > PARTICOLARI_M && PARTICOLARI.test(o.name)) return false;
    if (d > regola.vista) return raggio > 400;                 // le montagne si vedono da lontano
    return d < 1 || raggio / d > (dallAlto ? regola.minimo * 1.5 : regola.minimo);
  }
  // Specchiata nell'acqua la strada si vede solo da sotto (i ponti) o di striscio: righe, marciapiedi e banchine non servono
  function sceglieAcqua(o) {
    const p = o.parent;
    if (o.isMesh && p !== null && p.parent === ctx.gruppi.strade && o.material.polygonOffset) {
      if (o.material.polygonOffsetFactor <= -3 || (o.material.polygonOffsetFactor === -1 && o.material.vertexColors)) return false;
      return scegli(o) && centro.distanceTo(occhio) - o.geometry.boundingSphere.radius < 300;
    }
    return scegli(o);
  }
  // Nella riflessione della strada non c'e' niente di cio' che e' steso per terra (asfalto, righe, marciapiedi, banchine, piazze
  // di Locarno): sta un paio di centimetri sopra il piano e, visto dalla telecamera specchiata che sta sotto, coprirebbe tutto.
  // Si riconosce dal polygonOffset; i muri di cemento lungo le strade ce l'hanno anche loro ma senza colori ne' disegno.
  function sceglieStrada(o) {
    const m = o.material;
    if (o.isMesh && m && m.polygonOffset && m.polygonOffsetFactor < 0 && (m.map || m.vertexColors || m.polygonOffsetFactor < -1)) return false;
    return scegli(o);
  }

  // Il terreno vicino ha mezzo milione di triangoli per pezzo e anche la versione lontana ne ha 32 000 per ognuno dei 144 pezzi.
  // Nella riflessione: versione lontana per i pezzi accanto, e oltre gli stessi vertici presi uno ogni tre o ogni sei (riflessi_terreno.js).
  const scambiati = [];
  // Anche gli alberi: la chioma "media" (quella che si vede oltre i 100 m) al posto delle forme vicine, con le stesse copie
  const alberi = [];               // { mesh, sua, leggera }
  function trovaAlberi() {
    const campi = new Map();
    for (const o of ctx.gruppi.esterno.children) if (o.userData.campo && o.name.startsWith("campo-alberi")) { if (!campi.has(o.name)) campi.set(o.name, []); campi.get(o.name).push(o); }
    for (const livelli of campi.values()) {
      const lontano = livelli.reduce(function (a, b) { return dissolvi(b.material).value.x > dissolvi(a.material).value.x ? b : a; });
      for (const o of livelli) {
        // solo se la forma media ha tutti i dati che servono alla vicina
        if (o !== lontano && Object.keys(o.geometry.attributes).every(function (n) { return n in lontano.geometry.attributes; })) alberi.push({ mesh: o, sua: o.geometry, leggera: lontano.geometry });
      }
    }
  }
  function mondoLeggero(si) {
    if (!si) {
      for (const a of alberi) a.mesh.geometry = a.sua;
      for (const v of scambiati) { v.p.lontano.geometry = v.forma; v.p.lontano.visible = v.lontano; if (v.p.vicino) v.p.vicino.visible = v.vicino; }
      scambiati.length = 0;
      return;
    }
    for (const a of alberi) { a.mesh.geometry = a.leggera; }
    const mezzo = mondo.terrenoMesh.latoPezzo * 0.71, oltre = ctx.scena.fog.far;
    for (const p of mondo.terrenoMesh.pezzi) {
      const d = Math.hypot(p.centroX - occhio.x, p.centroZ - occhio.z) - mezzo;
      scambiati.push({ p: p, forma: p.lontano.geometry, lontano: p.lontano.visible, vicino: p.vicino ? p.vicino.visible : false });
      if (p.vicino) p.vicino.visible = false;
      p.lontano.visible = d < oltre;
      p.lontano.geometry = formaTerreno(p.lontano.geometry, d < 100 && !conMoto ? 1 : (d < 2500 ? 3 : 6));
    }
  }

  function disegna(nome, stato) {
    const telecamera = stato.telecamera, acqua = nome === "acqua";
    occhio.setFromMatrixPosition(telecamera.matrixWorld);
    regola = acqua ? r.preset.acqua : r.preset.strada;
    conMoto = !acqua;
    inScena = stato.moto.modello;
    const pilota = inScena.userData.pilota, nascosto = conMoto && pilota && !pilota.visible;
    if (nascosto) pilota.visible = true;            // vista dal casco: non ci si vede, ma nella pozza si'
    if (conMoto) { inScena.updateMatrixWorld(); if (pilota) pilota.updateMatrixWorld(); }
    const piano = acqua ? canale.acqua.superficie.piano : pianoStrada.piano;
    // dall'alto (strada della diga, colline) gli alberi attorno alla telecamera stanno sulla sua stessa sponda, molto sopra
    // l'acqua: non arrivano nel riflesso che si vede, ma erano due terzi dei triangoli
    dallAlto = acqua && piano.distanceToPoint(occhio) > ALTO;
    mondoLeggero(true);
    let ok = false;
    try {
      ok = specchio.disegna(nome, ctx.scena, telecamera, piano, acqua ? 0.04 : 0.03, acqua ? sceglieAcqua : sceglieStrada);
    } finally {
      mondoLeggero(false);
      if (nascosto) pilota.visible = false;
    }
    r.stato.disegni[nome] = { chiamate: specchio.chiamate, triangoli: specchio.triangoli, nascosti: specchio.nascosti, ms: +specchio.ms.toFixed(1), pixel: [specchio.larghezza, specchio.altezza] };
    return ok;
  }

  // --- Ogni fotogramma -----------------------------------------------------------------------------------------------
  r.aggiorna = function (stato) {
    if (!mondo) return;
    // pezzi di strada nuovi: i materiali sono sempre gli stessi, ma uno puo' comparire per la prima volta (sterrato)
    if (ctx.gruppi.strade.children.length !== figliStrade) { figliStrade = ctx.gruppi.strade.children.length; agganciaStrade(ctx.gruppi.strade, true); }
    r.stato.attive.length = 0;
    if (!r.attivo) return;
    const p = r.preset, telecamera = stato.telecamera, u = stato.ambiente.uniformi, dt = Math.min(stato.dt, 0.25);
    telecamera.updateMatrixWorld();
    // la mappa d'ambiente e' tenuta bassa per non lavare le superfici opache: su acqua e bagnato torna al valore vero del
    // cielo, cosi' dove il riflesso planare sfuma non si vede lo stacco
    const giusta = Math.min(4, 1 / Math.max(0.05, ctx.scena.environmentIntensity));
    canali.acqua.uRiflCielo.value = 1 + (giusta - 1) * 0.85;
    canali.strada.uRiflCielo.value = 1 + (giusta - 1) * 0.6 * u.bagnato.value;
    uniformiStrada.uPioggiaR.value = Math.min(1, stato.ambiente.pioggia || 0);
    uniformiStrada.uTempoR.value = u.tempo.value % 600;

    const profondo = ctx.grafica.gallerie && ctx.grafica.gallerie.profondo;
    // 1. acqua: quanta se ne vede?
    tRaggi -= dt;
    const conRaggi = tRaggi <= 0;
    if (conRaggi) tRaggi = 0.12;
    const vistaAcqua = Math.min(6000, ctx.scena.fog ? ctx.scena.fog.far * 0.85 : 6000);
    guardaAcqua(ctx.disegnatore, telecamera, vistaAcqua, conRaggi);
    if (lago !== null && lago.forma !== null && !profondo) {
      occhio.setFromMatrixPosition(telecamera.matrixWorld);
      riva.aggiorna(mondo.terreno, lago.quota, occhio.x, occhio.z);
    }
    const ca = canale.acqua, cs = canale.strada;
    let migliore = null;
    for (const s of superfici) {
      if (s.parte < PARTE_MINIMA * (s === ca.superficie ? 0.5 : 1) || (!s.mai && s.vista > NASCOSTA)) continue;
      if (migliore === null || s.parte * (s === ca.superficie ? 1.5 : 1) > migliore.parte * (migliore === ca.superficie ? 1.5 : 1)) migliore = s;
    }
    ca.punti = migliore && !profondo ? migliore.parte : 0;
    // 2. strada bagnata: solo se e' bagnata, all'aperto, e la si guarda da vicino
    occhio.setFromMatrixPosition(telecamera.matrixWorld);
    const dMoto = Math.hypot(occhio.x - stato.moto.x, occhio.y - stato.moto.y, occhio.z - stato.moto.z);
    cs.punti = 0;
    if (u.bagnato.value > 0.06 && !profondo && dMoto < 45 && pianoStrada.aggiorna(mondo.strade, stato.moto, telecamera, dt)) {
      cs.punti = 0.3 * Math.min(1, u.bagnato.value * 2) * (1 - 0.7 * Math.min(1, dMoto / 45));
    }
    // 3. al massimo "massimo" riflessioni: la piu' importante passa, con un vantaggio per chi e' gia' accesa
    ca.voluta = ca.punti > 0;
    cs.voluta = cs.punti > 0;
    if (ca.voluta && cs.voluta && p.massimo < 2) {
      const vinceAcqua = ca.punti * (ca.forza > cs.forza ? 1.4 : 1) > cs.punti * (cs.forza > ca.forza ? 1.4 : 1);
      ca.voluta = vinceAcqua;
      cs.voluta = !vinceAcqua;
    }
    // 4. passaggi morbidi. Cambiando lago prima si spegne il vecchio; con massimo 1 chi entra aspetta che l'altro sia spento
    const passo = dt / DISSOLVI;
    const cambia = ca.superficie !== null && migliore !== null && migliore !== ca.superficie;
    const accendi = function (c, altro, si) {
      if (si && p.massimo < 2 && altro.forza > 0) si = false;
      c.forza = Math.max(0, Math.min(1, c.forza + (si ? passo : -passo)));
    };
    accendi(ca, cs, ca.voluta && !cambia);
    accendi(cs, ca, cs.voluta && pianoStrada.pronto);
    if (!pianoStrada.pronto) cs.forza = 0;
    if (ca.forza === 0) { if (ca.superficie) specchio.scorda("acqua"); ca.superficie = null; }
    if (ca.superficie === null && ca.voluta) { ca.superficie = migliore; ca.forza = Math.max(ca.forza, Math.min(1, passo)); }
    if (cs.forza === 0) specchio.scorda("strada");

    // 5. disegno
    const attive = r.stato.attive;
    if (ca.forza > 0 && ca.superficie) attive.push("acqua");
    if (cs.forza > 0) attive.push("strada");
    if (attive.length > 0) {
      specchio.ridimensiona(p.scala);
      turno++;
      const alterna = p.alterna && attive.length === 2;
      for (let i = 0; i < attive.length; i++) {
        if (alterna && specchio.pronta(attive[i]) && turno % 2 !== i) continue;
        if (!disegna(attive[i], stato)) specchio.scorda(attive[i]);
      }
    }
    r.stato.acqua = ca.superficie ? ca.superficie.nome : null;
    specchio.collega("acqua", telecamera, ca.forza, p.raggi);
    specchio.collega("strada", telecamera, cs.forza * Math.min(1, Math.max(0, (u.bagnato.value - 0.05) * 5)), p.raggi);
    canali.acqua.uRiflLimiti.value.set(0.08, 0.3, 5e4, 6e4);
    canali.strada.uRiflLimiti.value.set(0.5, 1.4, regola ? r.preset.strada.vista * 0.35 : 40, r.preset.strada.vista * 0.75);
  };
  return r;
}
