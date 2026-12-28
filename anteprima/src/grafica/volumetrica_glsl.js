// LUCE VOLUMETRICA - i programmi (GLSL). Proprietario: subagent 5. Spiegazione: docs/grafica/volumetrica.md
//
//  RACCOLTA   a risoluzione ridotta: per ogni punto percorre il raggio di vista e trova
//               R = quota di foschia illuminata dal sole (0 tutta in ombra, 1 tutta al sole)
//               G = distanza del punto (m), serve a mescolare solo punti alla stessa distanza
//               B = spessore ottico della foschia (la trasparenza e' exp(-B))
//               A = luce dei lampioni diffusa dalla foschia
//             Lo spessore e' esatto tratto per tratto (densita' che cala con l'altezza): niente fasce e niente rumore.
//             Solo la luce/ombra si campiona a caso (rumore a gradiente interlacciato).
//  STORIA     media 3 x 3 dei punti alla stessa distanza + fotogrammi precedenti riproiettati, con i limiti del vicinato
//  COMPOSIZIONE  (dentro postprocesso.js) ingrandimento che rispetta i bordi, colore della foschia

const RAGGI = `
  uniform mat3 uVolBase;       // da (x, y, 1) dello schermo alla direzione nel mondo (lunga 1 lungo l'asse di vista)
  uniform vec2 uVolNearFar;
  const float VOL_LONTANO = 12000.0;     // il cielo sta qui
  vec3 volRaggio(vec2 uv) { return uVolBase * vec3(uv * 2.0 - 1.0, 1.0); }
  // metri lungo il raggio (d = lunghezza di volRaggio)
  float volMetri(float prof, float lungo) {
    if (prof > 0.999999) return VOL_LONTANO;
    return min(VOL_LONTANO, lungo * uVolNearFar.x * uVolNearFar.y / (uVolNearFar.y - (uVolNearFar.y - uVolNearFar.x) * prof));
  }`;

export const RACCOLTA = `
  #include <packing>
  ${RAGGI}
  uniform sampler2D tProfondita;
  uniform sampler2D tVolTerra;      // R = quota sotto la quale il sole e' coperto dai monti, G = quota del fondovalle
  uniform sampler2D tVolOmbre;      // mappa delle ombre del sole
  uniform mat4 uVolOmbreMat;
  uniform vec2 uVolOmbre;           // forza (0 = nessuna ombra), raggio coperto (m)
  uniform vec4 uVolTerra;           // x, z dell'angolo; 1 / lato; forza dell'ombra dei monti
  uniform vec3 uVolOcchio;
  uniform vec4 uVolAria;            // velo: densita', altezza; bruma di fondovalle: densita', altezza
  uniform vec2 uVolGalleria;        // quanto siamo in galleria (0-1), metri fino all'apertura
  uniform float uVolQuotaBase;      // quota di riferimento del velo (il lago)
  uniform float uVolRaggi;          // contrasto dei raggi vicini (1 = fisico)
  uniform float uVolFase;           // cambia a ogni fotogramma
  uniform int uVolNLampade;
  uniform vec4 uVolLampade[LAMPADE];      // posizione, forza
  varying vec2 vUv;

  // integrale di exp(-h) lungo un tratto in cui h passa da a a b (altezze gia' divise per la scala)
  float volTratto(float a, float b) {
    a = max(a, 0.0); b = max(b, 0.0);
    float k = b - a;
    return abs(k) < 0.01 ? exp(-0.5 * (a + b)) : (exp(-a) - exp(-b)) / k;
  }
  vec2 volTerra(vec3 p) { return texture2D(tVolTerra, (p.xz - uVolTerra.xy) * uVolTerra.z).rg; }

  float volLuce(vec3 p, float monti) {
    float luce = mix(1.0, smoothstep(-15.0, 45.0, p.y - monti), uVolTerra.w);
    if (uVolOmbre.x > 0.0) {
      vec3 q = (uVolOmbreMat * vec4(p, 1.0)).xyz;
      vec2 b = abs(q.xy - 0.5) * 2.0;
      float bordo = max(b.x, b.y);
      if (bordo < 1.0 && q.z < 1.0) {
        float o = step(q.z - 0.0008, unpackRGBAToDepth(texture2D(tVolOmbre, q.xy)));
        luce *= mix(1.0, o, uVolOmbre.x * (1.0 - smoothstep(0.75, 1.0, bordo)));
      }
    }
    return luce;
  }

  void main() {
    vec3 dir = volRaggio(vUv);
    float lungo = length(dir);
    dir /= lungo;
    float prof = texelFetch(tProfondita, ivec2(vUv * vec2(textureSize(tProfondita, 0))), 0).x;
    float fine = volMetri(prof, lungo);
    float caso = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy) + 5.588238 * uVolFase, vec2(0.06711056, 0.00583715))));

    float vicino = min(fine, uVolOmbre.y);
    float rapporto = max(1.0, fine / vicino);
    float t0 = 0.0, spessore = 0.0, somma = 0.0, pesi = 0.0;
    vec3 p0 = uVolOcchio;
    vec2 terra0 = volTerra(p0);
    vec2 h0 = vec2((p0.y - uVolQuotaBase) / uVolAria.y, (p0.y - terra0.g) / uVolAria.w);
    for (int i = 1; i <= PASSI_VICINI + PASSI_LONTANI; i++) {
      float t1;
      if (i <= PASSI_VICINI) { float u = float(i) / float(PASSI_VICINI); t1 = vicino * u * (0.4 + 0.6 * u); }
      else t1 = vicino * pow(rapporto, float(i - PASSI_VICINI) / float(PASSI_LONTANI));
      float dt = t1 - t0;
      if (dt < 0.01) break;                      // il raggio e' finito nella parte vicina
      vec3 p1 = uVolOcchio + dir * t1;
      vec2 terra1 = volTerra(p1);
      vec2 h1 = vec2((p1.y - uVolQuotaBase) / uVolAria.y, (p1.y - terra1.g) / uVolAria.w);
      float tratto = dt * (uVolAria.x * volTratto(h0.x, h1.x) + uVolAria.z * volTratto(h0.y, h1.y));
      float m = 0.5 * (t0 + t1);
      tratto *= 1.0 - uVolGalleria.x * (1.0 - smoothstep(0.85, 1.1, m / uVolGalleria.y));
      float peso = exp(-spessore) * (1.0 - exp(-tratto));
      float luce = volLuce(uVolOcchio + dir * (t0 + dt * caso), mix(terra0.r, terra1.r, caso));
      // i raggi si leggono contro la foschia lontana, che e' tutta al sole: vicino la luce e l'ombra contano di piu'
      if (i <= PASSI_VICINI) peso *= uVolRaggi;
      somma += peso * luce;
      pesi += peso;
      spessore += tratto;
      t0 = t1; h0 = h1; terra0 = terra1;
    }

    // lampioni: luce diffusa lungo il raggio da una lampada puntiforme che illumina verso il basso (formula esatta)
    float lampade = 0.0;
    for (int i = 0; i < LAMPADE; i++) {
      if (i >= uVolNLampade) break;
      vec3 l = uVolLampade[i].xyz - uVolOcchio;
      float b = dot(l, dir), c = max(0.35, sqrt(max(0.0, dot(l, l) - b * b)));
      float cono = smoothstep(-0.25, 0.75, (l.y - dir.y * clamp(b, 0.0, fine)) / c);
      lampade += uVolLampade[i].w * cono * (atan((fine - b) / c) + atan(b / c)) / c;
    }
    gl_FragColor = vec4(pesi > 1e-6 ? somma / pesi : 1.0, fine, min(spessore, 30.0), lampade);
  }`;

export const STORIA = `
  ${RAGGI}
  uniform sampler2D tVolGrezza;
  uniform sampler2D tVolStoria;
  uniform mat4 uVolPrima;           // da (punto - occhio di adesso) allo schermo del fotogramma precedente
  uniform vec3 uVolSpostato;        // occhio di adesso - occhio di prima
  uniform float uVolPeso;           // quanto conta il fotogramma nuovo (1 = niente storia)
  varying vec2 vUv;
  void main() {
    ivec2 q = ivec2(gl_FragCoord.xy), m = textureSize(tVolGrezza, 0) - 1;
    vec4 c = texelFetch(tVolGrezza, q, 0);
    float somma = c.r * 2.0, pesi = 2.0, lo = c.r, hi = c.r;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
      if (x == 0 && y == 0) continue;
      vec4 v = texelFetch(tVolGrezza, clamp(q + ivec2(x, y), ivec2(0), m), 0);
      float w = max(0.0, 1.0 - abs(v.g - c.g) / (c.g * 0.12 + 0.3));
      somma += v.r * w; pesi += w;
      if (w > 0.0) { lo = min(lo, v.r); hi = max(hi, v.r); }
    }
    float luce = somma / pesi;
    if (uVolPeso < 1.0) {
      vec3 dir = volRaggio(vUv);
      vec3 p = normalize(dir) * c.g;
      vec4 s = uVolPrima * vec4(p, 1.0);
      vec2 uv = s.xy / s.w * 0.5 + 0.5;
      if (s.w > 0.0 && all(greaterThan(uv, vec2(0.0))) && all(lessThan(uv, vec2(1.0)))) {
        vec4 v = texture2D(tVolStoria, uv);
        float atteso = min(VOL_LONTANO, length(p + uVolSpostato));
        // punto appena scoperto: la sua storia era di un'altra superficie
        float valida = 1.0 - smoothstep(0.06, 0.18, abs(v.g - atteso) / atteso);
        luce = mix(luce, clamp(v.r, lo, hi), valida * (1.0 - uVolPeso));
      }
    }
    gl_FragColor = vec4(luce, c.gba);
  }`;

// Quanto del disco del sole si vede (un punto solo): il riverbero sparisce dietro muri, alberi e montagne
export const SOLE_VISTO = `
  uniform sampler2D tProfondita;
  uniform sampler2D tVolPrima;
  uniform vec3 uVolSole;
  uniform float uVolAspetto;
  uniform float uVolPesoSole;
  void main() {
    float s = 0.0, n = 0.0;
    for (int i = 0; i < 24; i++) {
      float a = float(i) * 2.39996323, r = sqrt((float(i) + 0.5) / 24.0) * 0.022;
      vec2 uv = uVolSole.xy + vec2(cos(a) / uVolAspetto, sin(a)) * r;
      if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) continue;
      s += step(0.999999, texture2D(tProfondita, uv).x); n += 1.0;
    }
    // sole fuori dall'inquadratura: non si sa, vale la meta'
    float v = mix(0.5, n > 0.0 ? s / n : 0.0, n / 24.0);
    gl_FragColor = vec4(mix(texture2D(tVolPrima, vec2(0.5)).r, v, uVolPesoSole), 0.0, 0.0, 1.0);
  }`;

export const COMPOSIZIONE = `
  ${RAGGI}
  uniform sampler2D tVolNebbia;
  uniform sampler2D tVolSole;
  uniform vec3 uVolSole;            // posizione del sole sullo schermo (uv) e intensita' del riverbero
  uniform float uVolAspetto;
  uniform float uVolForza;          // 0 = foschia volumetrica spenta
  uniform float uVolCielo;          // nebbia, pioggia, neve: quanto si vela anche il cielo (verso l'alto)
  uniform vec2 uVolNebbia;          // inizio e fine della nebbia di scena (m)
  uniform float uVolDensa;          // densita' attorno alla telecamera (1/m)
  uniform vec3 uVolColore;          // colore della foschia (quello della nebbia di scena)
  uniform float uVolAmbra;          // quanto resta chiara la foschia in ombra
  uniform vec3 uVolLuce;            // sole o luna: colore x intensita'
  uniform vec3 uVolVerso;           // direzione del sole o della luna
  uniform vec2 uVolBrillio;         // densita' che fa brillare i raggi (1/m), fin dove arriva la mappa delle ombre (m)
  uniform vec3 uVolLampada;         // colore dei lampioni
  // diffusione in avanti (Henyey-Greenstein, g = 0.72) piu' una parte uguale in tutte le direzioni
  float volFase(float c) { float d = 1.5184 - 1.44 * c; return 0.4816 / (d * sqrt(d)) + 0.25; }

  vec3 volumetricaApplica(vec3 c, vec2 uv, float profondita) {
    if (uVolForza > 0.0) {
      vec3 dir = volRaggio(uv);
      float lungo = length(dir), metri = volMetri(profondita, lungo);
      // ingrandimento: i quattro punti piu' vicini della versione ridotta, contano quelli alla stessa distanza
      ivec2 misura = textureSize(tVolNebbia, 0);
      vec2 q = uv * vec2(misura) - 0.5, f = fract(q);
      ivec2 b = ivec2(floor(q)), m = misura - 1;
      vec3 r = vec3(0.0);
      float pesi = 0.0;
      for (int i = 0; i < 4; i++) {
        ivec2 o = ivec2(i & 1, i >> 1);
        vec4 v = texelFetch(tVolNebbia, clamp(b + o, ivec2(0), m), 0);
        float w = (o.x == 1 ? f.x : 1.0 - f.x) * (o.y == 1 ? f.y : 1.0 - f.y) + 0.002;
        w /= 0.02 + abs(v.g - metri) / min(v.g, metri);
        // cosa sottile davanti a uno sfondo lontano (palo, filo): la foschia e' solo quella che ha davanti
        float s = mix(min(v.b, uVolDensa * metri), v.b, smoothstep(0.7, 0.95, metri / v.g));
        r += vec3(v.r, s, v.a) * w;
        pesi += w;
      }
      r /= pesi;
      // col brutto tempo la nebbia di scena copre i monti vicini: il cielo dietro si vela allo stesso modo, senza stacco.
      // (anche dove la nebbia di scena e' gia' piena: li' il colore non cambia, ma sui profili dei monti c'e' un po' di cielo)
      r.y += uVolCielo * lungo / max(dir.y, 0.03 * lungo) * smoothstep(uVolNebbia.x, uVolNebbia.y, metri / lungo);
      float passa = exp(-r.y * uVolForza);
      vec3 luce = uVolColore * mix(uVolAmbra, 1.0, r.x) + uVolLuce * (volFase(dot(dir, uVolVerso) / lungo) * r.x);
      c = c * passa + luce * (1.0 - passa) + uVolLampada * r.z;
      // raggi: dove il cammino vicino e' un po' al sole e un po' in ombra (chiome, vicoli, spigoli) la parte illuminata brilla.
      // Tutto al sole o tutto in ombra: niente
      c += uVolLuce * (volFase(dot(dir, uVolVerso) / lungo) * uVolBrillio.x * min(metri, uVolBrillio.y) * r.x * (1.0 - r.x) * passa);
    }
    // riverbero del sole: alone morbido nel cielo e un velo leggero sulle cose davanti, solo per la parte di sole che si vede
    if (uVolSole.z > 0.0) {
      float visto = texture2D(tVolSole, vec2(0.5)).r;
      float dS = length((uv - uVolSole.xy) * vec2(uVolAspetto, 1.0));
      float cielo = step(0.999999, profondita);
      float alone = exp(-dS * 4.5) * 0.28 + (exp(-dS * 20.0) * 0.8 + exp(-dS * 90.0) * 2.5) * mix(visto, 1.0, cielo);
      c += vec3(1.0, 0.84, 0.6) * alone * uVolSole.z * mix(0.2 * visto, 0.35 + 0.65 * visto, cielo);
    }
    return c;
  }`;
