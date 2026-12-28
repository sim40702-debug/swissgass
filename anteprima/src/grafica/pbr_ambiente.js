// PBR - mappa d'ambiente per la luce indiretta e i riflessi di tutti i materiali.
// In Bassa (terra = 0) e' il cielo del gioco (Sky) com'era all'inizio: sotto l'orizzonte ripete il colore chiaro dell'orizzonte.
// Dalla Media la cupola ha anche il profilo delle montagne e il suolo, che si vedono nei riflessi di vetri e vernici.
// ATTENZIONE alla luminosita': esposizione e luci di ambiente.js sono tarate sul cielo intero, e le facciate prendono meta' della
// loro luce indiretta da sotto l'orizzonte. Il suolo quindi parte dal colore dell'orizzonte, solo piu' caldo e piu' scuro in
// basso: con un suolo "fisico" (scuro e verde) i muri chiari diventavano oliva.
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
    uTerraA: { value: 0 }
  });
  m.fragmentShader = m.fragmentShader
    .replace("uniform vec3 up;", "uniform vec3 up;\nuniform float uTerraA;")
    .replace("gl_FragColor = vec4( retColor, 1.0 );", `
      if (uTerraA > 0.0) {
        // montagne attorno (profilo irregolare fino a 9 gradi) e suolo: stessa luce media, tinta calda
        float profilo = 0.075 + 0.035 * sin(phi * 3.0 + 1.0) + 0.028 * sin(phi * 7.0) + 0.012 * sin(phi * 17.0 + 2.0);
        float monte = 1.0 - smoothstep(profilo - 0.012, profilo + 0.012, direction.y);
        vec3 terra = mix(vec3(0.93, 0.95, 0.96), vec3(0.98, 0.9, 0.8), 1.0 - smoothstep(-0.3, 0.03, direction.y));
        retColor *= mix(vec3(1.0), terra, monte * uTerraA);
      }
      gl_FragColor = vec4( retColor, 1.0 );`);
  scenetta.add(cupola);

  const s = { texture: null, bersaglio: null, el: -99, az: 0, grigio: -1, notte: -1, quando: -1e9, rifatte: 0, terra: 1, terraFatta: -1 };

  // La mappa in uso va rifatta? (sole spostato di oltre 3 gradi, meteo o notte cambiati)
  s.daRifare = function (amb, tempo) {
    if (!s.texture || s.terra !== s.terraFatta) return true;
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
    s.terraFatta = s.terra;
    u.uTerraA.value = s.terra;
    const vecchio = s.bersaglio;
    s.bersaglio = generatore.fromScene(scenetta, 0.02, 1, 5000);
    s.texture = s.bersaglio.texture;
    if (vecchio) vecchio.dispose();
    s.rifatte++;
    return s.texture;
  };
  return s;
}
