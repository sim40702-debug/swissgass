// RIFLESSI - la parte che disegna: telecamera specchiata, taglio obliquo sul piano, pochi oggetti, bersaglio HDR ridotto.
// Proprietario: subagent 3.
//
//  1. La telecamera si specchia nel piano (posizione, direzione, alto); l'inquadratura e' un po' piu' larga di quella vera,
//     cosi' onde e pozzanghere trovano qualcosa anche ai bordi dello schermo.
//  2. Il piano di taglio vicino si inclina fino a coincidere con la superficie (Lengyel, "Oblique View Frustum"): quello che
//     sta sotto non entra nella riflessione. Nessun clippingPlane dei materiali: quello farebbe ricompilare gli shader.
//  3. Si nascondono la superficie stessa e tutto cio' che e' minuto o lontano, si disegna, si rimette tutto com'era.
//     Le ombre sono quelle gia' calcolate (nessun passaggio delle ombre in piu'); i materiali leggono texture segnaposto.
//  4. Un passaggio a schermo scrive colore (senza picchi) e 1/distanza e prepara i livelli sfocati (mipmap).

import * as THREE from "three";
import { materialeSchermo } from "./schermo.js";
import { canali, TEXTURE_VUOTA } from "./riflessi_glsl.js";

const LARGO = 1.12;        // quanto e' piu' larga l'inquadratura specchiata

const FILTRO = `
  uniform sampler2D tColore;
  uniform sampler2D tFondo;
  uniform mat4 uInversa;     // dallo schermo a "punto - telecamera specchiata"
  varying vec2 vUv;
  void main() {
    float z = texture2D(tFondo, vUv).x;
    vec3 c = texture2D(tColore, vUv).rgb;
    // il disco del sole lo mette gia' la luce diretta; i picchi (lampade) si fermano prima di fare puntini nella sfocatura
    c = min(max(c, vec3(0.0)), vec3(z >= 0.9999999 ? 3.0 : 14.0));
    vec4 p = uInversa * vec4(vUv * 2.0 - 1.0, z * 2.0 - 1.0, 1.0);
    float a = z >= 0.9999999 ? 2.5e-4 : clamp(1.0 / length(p.xyz / p.w), 2.5e-4, 100.0);
    gl_FragColor = vec4(c, a);
  }`;

export function creaSpecchio(ctx) {
  const disegnatore = ctx.disegnatore;
  const occhio = new THREE.PerspectiveCamera();
  occhio.matrixAutoUpdate = true;
  const uFiltro = { tColore: { value: null }, tFondo: { value: null }, uInversa: { value: new THREE.Matrix4() } };
  const filtro = materialeSchermo(FILTRO, uFiltro, { blending: THREE.NoBlending });
  // un solo bersaglio di lavoro (con profondita') per tutti i canali; ogni canale ha la sua texture finita
  const lavoro = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, depthBuffer: true, generateMipmaps: false });
  lavoro.depthTexture = new THREE.DepthTexture(4, 4);
  lavoro.depthTexture.type = THREE.UnsignedIntType;
  const finiti = {};
  for (const nome of Object.keys(canali)) {
    finiti[nome] = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter });
  }
  const s = { chiamate: 0, triangoli: 0, nascosti: 0, ms: 0, larghezza: 0, altezza: 0, bersagli: finiti };
  const inversaVista = {}, dimensione = new THREE.Vector2();
  for (const nome of Object.keys(canali)) inversaVista[nome] = { matrice: new THREE.Matrix4(), occhio: new THREE.Vector3(), piano: new THREE.Plane(), fatta: false };

  const giro = new THREE.Matrix4(), guarda = new THREE.Vector3(), q = new THREE.Vector4(), taglio = new THREE.Vector4();
  const pianoVista = new THREE.Plane(), pTele = new THREE.Vector3(), rot = new THREE.Matrix4();
  const spenti = [], salvati = {};

  s.ridimensiona = function (scala) {
    disegnatore.getDrawingBufferSize(dimensione);
    const w = Math.max(16, Math.round(dimensione.x * scala)), h = Math.max(16, Math.round(dimensione.y * scala));
    if (w === s.larghezza && h === s.altezza) return;
    s.larghezza = w; s.altezza = h;
    lavoro.setSize(w, h);
    for (const nome of Object.keys(finiti)) { finiti[nome].setSize(w, h); s.scorda(nome); }     // vuote: da ridisegnare subito
  };
  s.libera = function () {      // riflessi spenti: la memoria torna alla scheda video
    lavoro.dispose();
    for (const nome of Object.keys(finiti)) { finiti[nome].dispose(); canali[nome].tRifl.value = TEXTURE_VUOTA; inversaVista[nome].fatta = false; }
    s.larghezza = s.altezza = 0;
  };

  // piano: THREE.Plane con la normale verso l'alto; abbassa = metri di margine sotto la superficie (niente fessure a riva)
  // scegli(oggetto) ritorna false per cio' che non si riflette. Ritorna false se la telecamera e' sotto il piano.
  s.disegna = function (nome, scena, telecamera, piano, abbassa, scegli) {
    pTele.setFromMatrixPosition(telecamera.matrixWorld);
    const alta = piano.distanceToPoint(pTele);
    if (alta < 0.03) return false;
    const n = piano.normal;
    // 1. telecamera specchiata
    giro.extractRotation(telecamera.matrixWorld);
    occhio.position.copy(pTele).addScaledVector(n, -2 * alta);
    guarda.set(0, 0, -1).applyMatrix4(giro).reflect(n).add(occhio.position);
    occhio.up.set(0, 1, 0).applyMatrix4(giro).reflect(n);
    occhio.lookAt(guarda);
    occhio.fov = 2 * Math.atan(Math.tan(telecamera.fov * Math.PI / 360) * LARGO) * 180 / Math.PI;
    occhio.aspect = telecamera.aspect;
    occhio.near = telecamera.near;
    occhio.far = telecamera.far;
    occhio.updateProjectionMatrix();
    occhio.updateMatrixWorld();

    // dove cade nella texture un punto dato rispetto alla telecamera specchiata (senza taglio: x, y e w non cambiano)
    const v = inversaVista[nome];
    rot.copy(occhio.matrixWorldInverse).setPosition(0, 0, 0);
    v.matrice.set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(occhio.projectionMatrix).multiply(rot);
    v.occhio.copy(occhio.position);
    v.piano.copy(piano);
    v.puntiPerRadiante = s.altezza / (2 * Math.tan(occhio.fov * Math.PI / 360));

    // 2. taglio obliquo: il piano vicino diventa la superficie
    pianoVista.copy(piano);
    pianoVista.constant += abbassa;
    pianoVista.applyMatrix4(occhio.matrixWorldInverse);
    taglio.set(pianoVista.normal.x, pianoVista.normal.y, pianoVista.normal.z, pianoVista.constant);
    const e = occhio.projectionMatrix.elements;
    q.set((Math.sign(taglio.x) + e[8]) / e[0], (Math.sign(taglio.y) + e[9]) / e[5], -1, (1 + e[10]) / e[14]);
    taglio.multiplyScalar(2 / taglio.dot(q));
    e[2] = taglio.x; e[6] = taglio.y; e[10] = taglio.z + 1; e[14] = taglio.w;
    occhio.projectionMatrixInverse.copy(occhio.projectionMatrix).invert();

    // 3. disegno
    const inizio = performance.now();
    spenti.length = 0;
    const visita = function (o) {
      if (!o.visible) return;
      if (!scegli(o)) { o.visible = false; spenti.push(o); return; }
      const f = o.children;
      for (let i = 0; i < f.length; i++) visita(f[i]);
    };
    for (const o of scena.children) visita(o);
    // nessun materiale puo' leggere una riflessione mentre se ne disegna una (niente ricorsione, niente feedback)
    for (const c of Object.keys(canali)) { salvati[c] = canali[c].uRiflDati.value.x; canali[c].uRiflDati.value.x = 0; canali[c].tRifl.value = TEXTURE_VUOTA; }
    const ombre = disegnatore.shadowMap, autoOmbre = ombre.autoUpdate, rifai = ombre.needsUpdate, matrici = scena.matrixWorldAutoUpdate;
    const bersaglio = disegnatore.getRenderTarget(), info = disegnatore.info.render, c0 = info.calls, t0 = info.triangles;
    ombre.autoUpdate = false;
    ombre.needsUpdate = false;
    scena.matrixWorldAutoUpdate = false;       // le posizioni le aggiorna il disegno vero, una volta sola per fotogramma
    try {
      disegnatore.setRenderTarget(lavoro);
      disegnatore.render(scena, occhio);
      s.chiamate = info.calls - c0;
      s.triangoli = info.triangles - t0;
    } finally {
      ombre.autoUpdate = autoOmbre;
      ombre.needsUpdate = rifai;
      scena.matrixWorldAutoUpdate = matrici;
      for (const o of spenti) o.visible = true;
      for (const c of Object.keys(canali)) canali[c].uRiflDati.value.x = salvati[c];
    }
    s.nascosti = spenti.length;

    // 4. colore, distanza e livelli sfocati
    uFiltro.tColore.value = lavoro.texture;
    uFiltro.tFondo.value = lavoro.depthTexture;
    uFiltro.uInversa.value.copy(occhio.projectionMatrix).multiply(rot).invert();
    ctx.schermo.passaggio(filtro, finiti[nome]);
    disegnatore.setRenderTarget(bersaglio);
    v.fatta = true;
    for (const c of Object.keys(canali)) if (inversaVista[c].fatta) canali[c].tRifl.value = finiti[c].texture;
    s.ms = performance.now() - inizio;
    return true;
  };

  // Ogni fotogramma: i numeri dei materiali rispetto alla telecamera di ADESSO. Una riflessione disegnata un fotogramma fa
  // resta agganciata al mondo, perche' si rilegge con la matrice di quando e' stata disegnata.
  s.collega = function (nome, telecamera, forza, raggi) {
    const v = inversaVista[nome], c = canali[nome];
    if (!v.fatta) { c.uRiflDati.value.x = 0; return; }
    pTele.setFromMatrixPosition(telecamera.matrixWorld);
    c.uRiflOcchio.value.copy(v.occhio).sub(pTele);
    c.uRiflMat.value.copy(v.matrice).multiply(rot.makeTranslation(pTele.x - v.occhio.x, pTele.y - v.occhio.y, pTele.z - v.occhio.z));
    c.uRiflPiano.value.set(v.piano.normal.x, v.piano.normal.y, v.piano.normal.z, v.piano.distanceToPoint(pTele));
    c.uRiflDati.value.set(forza, v.puntiPerRadiante, Math.max(0, Math.floor(Math.log2(Math.max(s.larghezza, s.altezza))) - 2), raggi);
  };
  // la texture di un canale che non serve piu' non va riletta: al prossimo uso si ridisegna
  s.scorda = function (nome) { inversaVista[nome].fatta = false; canali[nome].uRiflDati.value.x = 0; canali[nome].tRifl.value = TEXTURE_VUOTA; };
  s.pronta = function (nome) { return inversaVista[nome].fatta; };
  return s;
}
