// PBR - mappa d'ambiente per la luce indiretta e i riflessi di tutti i materiali.
// Prima era solo il cielo (Sky), che sotto l'orizzonte ripete il colore chiaro dell'orizzonte: tutto riceveva luce anche da
// sotto. Qui la cupola ha cielo, coltre di nuvole (meteo), profilo delle montagne nella foschia e suolo illuminato dal sole,
// con gli stessi colori di ambiente.js. Il disco del sole non c'e': la sua luce diretta la da' gia' la DirectionalLight.
// Si rifa' solo quando ora o meteo cambiano abbastanza (mai due volte in un secondo); una mappa pesa come quella di prima.

import * as THREE from "three";
import { Sky } from "three/addons/objects/Sky.js";

export function creaMappaAmbiente(disegnatore) {
  const generatore = new THREE.PMREMGenerator(disegnatore);
  const scenetta = new THREE.Scene();
  const cupola = new Sky();
  cupola.scale.setScalar(900);
  const m = cupola.material;
  Object.assign(m.uniforms, {
    uNebbiaA: { value: new THREE.Color() }, uSuoloA: { value: new THREE.Color() }, uNuvoleA: { value: 0 }, uNotteA: { value: 0 }
  });
  m.fragmentShader = m.fragmentShader
    .replace("uniform vec3 up;", "uniform vec3 up;\nuniform vec3 uNebbiaA;\nuniform vec3 uSuoloA;\nuniform float uNuvoleA;\nuniform float uNotteA;")
    .replace("L0 += ( vSunE * 19000.0 * Fex ) * sundisk;", "")
    .replace("gl_FragColor = vec4( retColor, 1.0 );", `
      retColor = min(retColor, vec3(4.0));
      // coltre di nuvole: piu' chiara verso l'alto, colore della foschia
      retColor = mix(retColor, uNebbiaA * (0.75 + 0.55 * max(0.0, direction.y)), uNuvoleA);
      retColor += uNebbiaA * 0.35 * uNotteA;
      // montagne attorno (profilo irregolare fino a 9 gradi) e suolo
      float profilo = 0.075 + 0.035 * sin(phi * 3.0 + 1.0) + 0.028 * sin(phi * 7.0) + 0.012 * sin(phi * 17.0 + 2.0);
      float monte = 1.0 - smoothstep(profilo - 0.012, profilo + 0.012, direction.y);
      vec3 terraA = mix(uNebbiaA * 0.55 + uSuoloA * 0.5, uSuoloA, 1.0 - smoothstep(-0.25, 0.03, direction.y));
      retColor = mix(retColor, terraA, monte);
      gl_FragColor = vec4( retColor, 1.0 );`);
  scenetta.add(cupola);

  const s = { texture: null, bersaglio: null, el: -99, az: 0, grigio: -1, notte: -1, quando: -1e9, rifatte: 0, attiva: true };

  // La mappa in uso va rifatta? (sole spostato di oltre 3 gradi, meteo o notte cambiati)
  s.daRifare = function (amb, tempo) {
    if (!s.texture) return true;
    if (tempo - s.quando < 1) return false;
    const g = amb.mix ? amb.mix.grigio : 0;
    return Math.abs(amb.elevazione - s.el) > 3 || Math.abs(g - s.grigio) > 0.12 || Math.abs(amb.uniformi.notte.value - s.notte) > 0.15;
  };

  s.rifai = function (amb, tempo) {
    const u = m.uniforms, o = amb.cielo.material.uniforms;
    u.sunPosition.value.copy(o.sunPosition.value);
    for (const k of ["turbidity", "rayleigh", "mieCoefficient", "mieDirectionalG"]) u[k].value = o[k].value;
    s.el = amb.elevazione;
    s.grigio = amb.mix ? amb.mix.grigio : 0;
    s.notte = amb.uniformi.notte.value;
    s.quando = tempo;
    u.uNebbiaA.value.copy(amb.colore.nebbia);
    u.uNuvoleA.value = Math.min(0.9, s.grigio * 0.9);
    u.uNotteA.value = s.notte;
    // suolo: albedo (prati, asfalto, muri vicini; alzata perche' la luce rimbalza piu' volte) per la luce che riceve, diviso pi greco
    const alto = Math.max(0, amb.direzioneLuce.y) * amb.sole.intensity, h = amb.hemi, c = amb.sole.color;
    u.uSuoloA.value.setRGB(
      0.29 * (c.r * alto + h.color.r * h.intensity) / Math.PI,
      0.31 * (c.g * alto + h.color.g * h.intensity) / Math.PI,
      0.22 * (c.b * alto + h.color.b * h.intensity) / Math.PI);
    const vecchio = s.bersaglio;
    s.bersaglio = generatore.fromScene(scenetta, 0.015, 1, 5000);
    s.texture = s.bersaglio.texture;
    if (vecchio) vecchio.dispose();
    s.rifatte++;
    return s.texture;
  };
  return s;
}
