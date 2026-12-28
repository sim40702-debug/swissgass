// Carica il codice vero del gioco (moto, auto, danni, strade, terreno, edifici) con il mondo di Locarno,
// nello stesso ordine di anteprima/src/gioco.js.
import path from "node:path";
import { pathToFileURL } from "node:url";
import { daGioco, RADICE } from "./ambiente_finto.mjs";

const daThree = (f) => import(pathToFileURL(path.join(RADICE, "node_modules/three", f)));
export const THREE = await daThree("build/three.module.js");
const { GLTFLoader } = await daThree("examples/jsm/loaders/GLTFLoader.js");
GLTFLoader.prototype.loadAsync = async function () { return { scene: new THREE.Group() }; };   // servono solo le misure

const modelli = await daGioco("modelli3d.js");
await modelli.caricaModelli3D();
export const { creaMoto, posizionaMoto, aggiornaMoto, haMappaImpennate, quotaSuolo } = await daGioco("moto.js");
export const { MOTO, ORDINE, accelerazioneMax } = await daGioco("moto_modelli.js");
export const { creaDanni, aggiornaDanni } = await daGioco("danni.js");
export const strade_ = await daGioco("strade.js");
export const locarno_ = await daGioco("locarno.js");
export const terreno_ = await daGioco("terreno.js");
export const edifici_ = await daGioco("edifici.js");
for (const id of ORDINE) if (!modelli.modelloPronto(MOTO[id].modello3d)) throw new Error("Mancano le misure di " + id);

// Il mondo di Locarno come lo prepara gioco.js, marciapiedi compresi
export async function caricaMondoLocarno() {
  const terreno = await terreno_.caricaTerreno();
  const strade = await strade_.caricaStrade(await locarno_.caricaLocarno());
  strade_.adattaTerreno(terreno, strade);
  const edifici = await edifici_.caricaEdifici();
  edifici_.pulisciEdifici(edifici, strade);
  const scena = new THREE.Group();
  edifici_.aggiungiEdifici(edifici, scena, { ambiente: null, luoghi: null, strade, terreno, notte: { value: 0 }, anisotropia: 8 });
  strade_.aggiungiStrade(strade, scena, terreno, { edifici, luoghi: null, ambiente: null });
  return { terreno, strade, edifici, preparaVicinanze: (x, z) => strade_.preparaStradeVicine(strade, x, z, 1500) };
}
