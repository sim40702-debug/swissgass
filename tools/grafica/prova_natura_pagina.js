// La scena di tools/grafica/prova_natura.mjs (gira nel browser)
import * as THREE from "three";
import { caricaNatura, statoNatura } from "./src/grafica/natura_texture.js";
import { SPECIE_NATURA, LIVELLI_NATURA, formaNatura, triangoli } from "./src/grafica/natura_forme.js";
import { materialeNatura, ombraNatura } from "./src/grafica/natura_materiale.js";
import { cartelloni, cuociImpostor, formaCartellone, statoImpostor } from "./src/grafica/natura_impostor.js";
import { formaErba, formaPrato, formaFelce, materialeErba } from "./src/grafica/natura_erba.js";
import { formaMasso, formaGhiaione, formaTroncoCaduto, MUSCHIO_TRONCO } from "./src/grafica/natura_rocce.js";
import { vista } from "./src/grafica/istanze_campo.js";

const d = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
d.setSize(innerWidth, innerHeight);
d.toneMapping = THREE.ACESFilmicToneMapping;
d.shadowMap.enabled = true;
d.shadowMap.type = THREE.PCFSoftShadowMap;
document.body.appendChild(d.domElement);
await caricaNatura();
const NOMI = Object.keys(SPECIE_NATURA), LIV = Object.keys(LIVELLI_NATURA), tempo = { value: 3.1 };
const scena = new THREE.Scene();
scena.background = new THREE.Color(0x9dbbd8);
scena.fog = new THREE.Fog(0xa9c0d4, 80, 1500);
const sole = new THREE.DirectionalLight(0xfff0d8, 3.4), emi = new THREE.HemisphereLight(0xbcd4f0, 0x5a5a40, 1.7);
sole.castShadow = true; sole.shadow.mapSize.set(2048, 2048); sole.shadow.bias = -0.0006; sole.shadow.normalBias = 0.05;
Object.assign(sole.shadow.camera, { left: -40, right: 40, top: 40, bottom: -40, near: 1, far: 200 });
scena.add(sole, sole.target, emi);
const terra = new THREE.Mesh(new THREE.PlaneGeometry(4000, 4000), new THREE.MeshStandardMaterial({ color: 0x5a6b34, roughness: 1 }));
terra.rotation.x = -Math.PI / 2; terra.receiveShadow = true; scena.add(terra);
const cam = new THREE.PerspectiveCamera(50, innerWidth / innerHeight, 0.1, 5000);
const mat = materialeNatura(tempo), infinito = { value: new THREE.Vector4(-2, -1, 1e8, 1e9) }, ombra = ombraNatura(tempo, infinito);
const matImp = new THREE.MeshStandardMaterial({ roughness: 0.85 });
const uLod = cartelloni(matImp, NOMI);
cuociImpostor(d);
const forme = new Map();
const forma = function (n, l) { const k = n + l; if (!forme.has(k)) forme.set(k, formaNatura(n, l)); return forme.get(k); };
const matErba = materialeErba(tempo), matTronco = materialeNatura(tempo, { nome: "-tronco", mescola: MUSCHIO_TRONCO }), matSasso = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92, color: 0x8d8a83 });
let messi = [];
function mettiForma(g, m, posti, ombra) {
  const i = new THREE.InstancedMesh(g, m, posti.length), o = new THREE.Object3D(), c = new THREE.Color();
  posti.forEach(function (q, k) { o.position.set(q[0], q[3] || 0, q[1]); o.rotation.y = q[2] || 0; const e = q[4] || 1; if (e.length) o.scale.set(e[0], e[1], e[2]); else o.scale.setScalar(e); o.updateMatrix(); i.setMatrixAt(k, o.matrix); const l = 0.85 + (k * 0.618 % 1) * 0.3; i.setColorAt(k, c.setRGB(l, l, l)); });
  i.frustumCulled = false; i.castShadow = ombra; i.receiveShadow = true; scena.add(i); messi.push(i);
}
function metti(n, l, posti) {
  const m = new THREE.InstancedMesh(l === "lontano" ? formaCartellone() : forma(n, l), l === "lontano" ? matImp : mat, posti.length), o = new THREE.Object3D(), c = new THREE.Color();
  posti.forEach(function (q, i) {
    o.position.set(q[0], q[3] || 0, q[1]); o.rotation.y = q[2] || 0; o.scale.setScalar(q[4] || 1); o.updateMatrix(); m.setMatrixAt(i, o.matrix);
    c.setRGB(1, 1, 1 + (l === "lontano" ? 2 * NOMI.indexOf(n) : 0)); m.setColorAt(i, c);
  });
  m.frustumCulled = false; m.castShadow = l !== "lontano"; m.receiveShadow = l !== "lontano"; m.customDepthMaterial = ombra;
  scena.add(m); messi.push(m);
}
const guarda = function (x, y, z, a, b, c, fov) { cam.position.set(x, y, z); cam.fov = fov || 50; cam.updateProjectionMatrix(); cam.lookAt(a, b, c); vista.x = x; vista.y = y; vista.z = z; sole.target.position.set(a, 0, c); };
const luce = function (az, h) { sole.position.set(Math.sin(az) * Math.cos(h) * 90, Math.sin(h) * 90, Math.cos(az) * Math.cos(h) * 90).add(sole.target.position); };
const caso = function (s) { return function () { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; }; };
const VISTE = {
  erba: function () {
    const r = caso(3), a = [], b = [], f = [], l = [];
    for (let i = 0; i < 9000; i++) { const x = (r() - 0.5) * 70, z = 8 - r() * 60, q = [x, z, r() * 6, -0.03, 0.7 + r() * 0.7], di = Math.hypot(x, z - 8); if (r() < 0.1) b.push(q); else if (di < 20) a.push(q); else l.push(q); }
    for (let i = 0; i < 14; i++) f.push([3 + r() * 6, 3 - r() * 7, r() * 6, 0, 0.8 + r() * 0.5]);
    mettiForma(formaErba(false), matErba, a); mettiForma(formaErba(true), matErba, l); mettiForma(formaPrato(), matErba, b); mettiForma(formaFelce(false), matErba, f);
    metti("tiglio", "ricco", [[-7, -9]]); guarda(0, 1.6, 8, 0.6, 0.6, 0, 60); luce(0.9, 0.8);
  },
  rocce: function () {
    mettiForma(formaMasso(11, 9, 1, 0.78, 0.86), matSasso, [[-3.4, 0, 0, 0.35]], true); mettiForma(formaMasso(23, 9, 1.15, 0.55, 0.9), matSasso, [[-0.6, 0, 1, 0.2]], true); mettiForma(formaMasso(37, 9, 0.8, 1, 0.75), matSasso, [[2, 0, 0.5, 0.4]], true);
    mettiForma(formaMasso(11, 3, 1, 0.78, 0.86), matSasso, [[-3.4, -3, 0, 0.35]], true); mettiForma(formaMasso(23, 3, 1.15, 0.55, 0.9), matSasso, [[-0.6, -3, 1, 0.2]], true); mettiForma(formaMasso(37, 3, 0.8, 1, 0.75), matSasso, [[2, -3, 0.5, 0.4]], true);
    mettiForma(formaGhiaione(5, 14, 2), matSasso, [[4.4, 0.6]], true); mettiForma(formaTroncoCaduto(12, 9), matTronco, [[0, 2.6, 0.2, 0.22, [4, 1.1, 1.1]]], true);
    guarda(0.4, 1.9, 7.2, 0.2, 0.4, 0, 50); luce(0.9, 0.7);
  },
  specie: function () { NOMI.forEach(function (n, i) { metti(n, "ricco", [[(i % 6) * 9 - 22, i < 6 ? 0 : 13, 0.4]]); }); guarda(0, 6, 36, 0, 4.5, 0, 55); luce(0.8, 0.75); },
  livelli: function () { NOMI.slice(0, 10).forEach(function (n, i) { LIV.concat("lontano").forEach(function (l, k) { metti(n, l, [[(i % 5) * 26 - 62 + k * 6, i < 5 ? 0 : 16, 0.4]]); }); }); guarda(0, 26, 74, 0, 2, 4, 55); luce(0.8, 0.75); },
  passaggi: function () { ["castagno", "faggio", "abete"].forEach(function (n, i) { LIV.concat("lontano").forEach(function (l, k) { metti(n, l, [[k * 12 - 18, -i * 14, 0.4]]); }); }); guarda(0, 13, 26, 0, 4, -10, 62); luce(0.8, 0.75); },
  bosco: function () {
    let s = 5; const rnd = function () { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; };
    const q = {}; for (let i = 0; i < 2600; i++) { const x = (rnd() - 0.5) * 300, z = -rnd() * 420 + 12; if (Math.abs(x) < 4) continue; const y = 0, di = Math.hypot(x, z - 14), l = di < 30 ? "ricco" : di < 75 ? "vicino" : di < 170 ? "medio" : "lontano"; const n = ["castagno", "castagno2", "faggio", "betulla", "abete", "nocciolo"][Math.floor(rnd() * 6)]; (q[n + ":" + l] = q[n + ":" + l] || []).push([x, z, rnd() * 6, y, 0.8 + rnd() * 0.6]); }
    for (const k in q) { const [n, l] = k.split(":"); if (n === "nocciolo" && l === "lontano") continue; metti(n, l, q[k]); }
    guarda(0, 1.7, 14, 0, 3.4, -20, 65); luce(-1.2, 0.8); }
};
for (const n of NOMI) {
  const h = SPECIE_NATURA[n].alto;
  VISTE["primo:" + n] = function () { metti(n, "ricco", [[0, 0, 0.4]]); guarda(0, 1.7, h * 0.75 + 1.6, 0, h * 0.5, 0, 60); luce(0.9, 0.8); };
  VISTE["contro:" + n] = function () { metti(n, "ricco", [[0, 0, 0.4]]); guarda(0, 1.6, h * 0.6 + 1, 0, h * 0.55, 0, 65); luce(Math.PI - 0.35, 0.5); };
}
window.__viste = Object.keys(VISTE);
window.__disegna = function (n) {
  for (const m of messi) { scena.remove(m); m.dispose(); }
  messi = [];
  uLod.value.copy(infinito.value);
  const base = VISTE[n] || (window.__extra && window.__extra[n]);
  if (!base) return "vista sconosciuta";
  base();
  d.info.autoReset = true;
  d.render(scena, cam);
  return d.info.render.calls + " disegni, " + Math.round(d.info.render.triangles / 1000) + "k triangoli (senza ombre)";
};
window.__tabella = function () {
  return "texture: " + JSON.stringify(statoNatura) + "  impostor: " + JSON.stringify(statoImpostor) + "\n" + NOMI.map(function (n) { return n.padEnd(12) + LIV.map(function (l) { return l + " " + triangoli(forma(n, l)); }).join("  ") + "  lontano 2"; }).join("\n");
};
window.__prova = { THREE: THREE, d: d, mat: mat, sole: sole, scena: scena, metti: metti, guarda: guarda, luce: luce, tempo: tempo, messi: function () { return messi; } };
window.__pronta = true;
// Costo relativo di una vista (ms per disegno, media di "n"): per confrontare varianti nella stessa corsa
window.__tempo = function (nome, n, cambia) {
  window.__disegna(nome);
  if (cambia) cambia(window.__prova);
  const gl = d.getContext(), px = new Uint8Array(4), giro = function () { d.render(scena, cam); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); };
  giro(); giro();
  const t = performance.now(); for (let i = 0; i < n; i++) giro();
  return +((performance.now() - t) / n).toFixed(1);
};
