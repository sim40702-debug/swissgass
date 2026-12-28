# Grafica v2 di Swissgass

Documento di coordinamento del lavoro "grafica-v2": analisi, base comune, chi tocca quali file, misure, parametri.
Il gioco è `anteprima/` (la versione che si gioca oggi). La cartella `unreal/` è un altro progetto e **non si tocca**.

Stato: vedi in fondo "Stato per scena" e "Misure".

---

## 1. Motore e comandi

| Voce | Valore |
|---|---|
| Motore | three.js **0.170.0** (non si cambia) |
| Renderer | `THREE.WebGLRenderer` (WebGL 2), forward, luci dinamiche di three.js |
| Piattaforma | App Electron **33** (Windows x64, Mac arm64/x64); la stessa pagina gira in Chromium per le prove |
| Linguaggio | JavaScript a moduli ES, senza bundler (`index.html` + `src/*.js`), shader GLSL dentro i file |
| Avvio | `cd anteprima && npm install && npm start` (servono i dati in `anteprima/dati`) |
| Build | `npm run build:win`, `npm run build:mac` (electron-builder; la release la fa GitHub Actions su `main`) |
| Prove senza browser | `node tools/anteprima_prova/prova_quote.mjs`, `prova_locarno.mjs`, `prova_stazione.mjs`, `prova_luoghi.mjs` |
| Prove nel browser | `node tools/anteprima_prova/prova_guida.mjs` (guida automatica), `prova.mjs` (screenshot) |
| Misure grafiche | `node tools/grafica/misura.mjs <cartella> <qualita> [inquadrature]` (vedi §5) |

Dati: `anteprima/dati` e `anteprima/cantone` non stanno in git (troppo grandi). Qui sono quelli veri della regione di
Locarno (R_2696_1106), presi dalla release 0.17.2. In un worktree si collegano con `bash tools/grafica/prepara_worktree.sh`.

**Limite di questa macchina**: non c'è una scheda video. Chromium disegna con SwiftShader (il processore fa da scheda
video), circa 1–3 FPS. Quindi **FPS e millisecondi servono solo per confrontare prima e dopo sulla stessa macchina**;
chiamate di disegno, triangoli e memoria GPU valgono ovunque. L'obiettivo "60 FPS in Alta" va verificato su un PC vero
con il benchmark del gioco (Impostazioni > Benchmark ripetibile).

## 2. Scene del progetto

Il gioco è un mondo unico (19 regioni da 24 × 24 km, stesso codice per tutte): non ci sono livelli separati.
Le "scene" da coprire sono quindi gli **ambienti** e le **condizioni**.

| # | Ambiente | Dove | File principali |
|---|---|---|---|
| S1 | Centro storico di Locarno (Piazza Grande, portici, vie pedonali) | 804, −18 | `edifici.js`, `facciate.js`, `locarno_disegno.js` |
| S2 | Lungolago e Lago Maggiore (moli, palme, panchine) | 1247, 70 | `terreno.js` (lago), `onde.js`, `locarno_disegno.js`, `alberi.js` |
| S3 | Stazione FFS di Locarno (edificio, tettoie, binari, treni) | 1188, −353 | `stazione_disegno.js`, `trasporti.js` |
| S4 | Quartieri e paesi (residenziale, commerciale, industriale) | ovunque | `edifici.js`, `facciate.js`, `luoghi.js`, `arredo.js` |
| S5 | Strade, A13/A2, incroci, ponti e viadotti | 5756, −381 | `strade.js`, `incroci.js`, `dettagli.js`, `segnali.js`, `opere.js` |
| S6 | Gallerie (interno), sottopassi, paravalanghe | 1646, −1749 | `opere.js`, `strade.js` |
| S7 | Valle Verzasca: diga di Contra, Lago di Vogorno, rustici | 4800, −3100 | `opere.js` (diga), `acqua.js`, `facciate.js` |
| S8 | Montagna, boschi, prati, fiumi e torrenti | 3938, −10048 | `terreno.js`, `terreno_hd.js`, `alberi.js`, `erba.js`, `acqua.js` |
| S9 | Panorama e lontano (città lontane, montagne delle altre regioni) | 551, −1102 | `lontano.js`, `sfondo.js` |
| S10 | Veicoli: 8 moto, auto da drift, piloti | — | `modelli3d.js`, `moto_modelli.js`, `auto.js` |
| S11 | Trasporti: ferrovie, funicolari, teleferiche | — | `trasporti.js` |
| S12 | Garage, menu, mappe, HUD | — | HTML/CSS: **non sono scene 3D**, restano fuori da grading e bloom |

Condizioni (valgono per tutti gli ambienti, `ambiente.js`): ora del giorno (alba, giorno, tramonto, notte) e meteo
(sereno, variabile, nuvoloso, nebbia, pioggia leggera/intensa, neve leggera/intensa). Altre 18 regioni: stesso codice,
dati scaricati entrando; qui si può provare solo quella di Locarno.

## 3. Inventario (prima dei lavori)

**Materiali** (97 creazioni in 22 file): 61 `MeshStandardMaterial`, 3 `MeshPhysicalMaterial` (moto), 11 `MeshLambertMaterial`,
7 `MeshBasicMaterial`, 5 `ShaderMaterial` (nuvole, particelle, pioggia, neve, post), linee e punti.
Nessuna texture da file tranne le foto aeree del terreno (`dati/foto/*.jpg`, più il pacchetto HD facoltativo) e i `.glb` delle moto:
tutto il resto è disegnato dal codice su canvas (facciate, tetti, asfalto, selciato, cartelli, erba, onde).
`superfici.js` aggiunge macchie, grana, lucidità variabile e rilievo (bump) a strade, marciapiedi, terreno, cemento;
`meteo_shader.js` aggiunge bagnato, pozzanghere e neve. Non ci sono normal map vere (solo l'acqua), né AO, né metallic map.

**Luci**: 1 `HemisphereLight`, 1 `DirectionalLight` (sole/luna, ombre PCF soft 1024–4096 che seguono la moto),
1 `SpotLight` (faro, sempre in scena con intensità 0 di giorno). Lampioni, finestre, luci delle gallerie, semafori e
insegne sono solo emissive (nessuna luce vera); i lampioni hanno un alone e una macchia di luce finta sull'asfalto.
Mappa d'ambiente: PMREM del cielo (`Sky`), rifatta quando cambiano ora o meteo (`gioco.js`).

**Superfici riflettenti**: Lago Maggiore (un piano, `terreno.js` + `onde.js`), Lago di Vogorno, stagni e fiumi (`acqua.js`),
pozzanghere e asfalto bagnato (`meteo_shader.js`), vetri delle facciate (mappa di ruvidità), carene delle moto (clearcoat).
Oggi riflettono solo il cielo (mappa d'ambiente): nessun riflesso della scena.

**Oggetti ripetuti**: già `InstancedMesh` in `alberi.js` (boschi a celle da 250 m), `erba.js` (celle da 20 m), `arredo.js`
(lampioni, panchine, cestini, pensiline, cartelli), `dettagli.js` (semafori, cartelli, strisce), `segnali.js`,
`strade.js` (montanti dei guardrail, paletti, tombini, caditoie), `opere.js` (lampade e piloni), `trasporti.js` (cabine),
`lontano.js`, `segni.js`, `stazione_disegno.js`. Mancano: LOD veri, culling per blocchi uniforme, dissolvenza in distanza
(oggi le celle compaiono e spariscono di colpo), variazione di tinta su tutto.

**Effetti già presenti**: HDR HalfFloat + MSAA 4x, AO a schermo, bloom a 2 livelli, tone mapping ACES, correzione colore,
vignettatura, nitidezza, rumore anti-fasce, riverbero del sole, nebbia lineare, nuvole (piano con rumore), stelle e luna,
pioggia/neve, fumo/polvere/spruzzi, risoluzione adattiva.

## 4. Base comune (fatta dal coordinatore)

- **HDR e spazio colore lineare**: tutta la scena è disegnata in lineare su un bersaglio `HalfFloat`
  (`THREE.ColorManagement` attivo: le texture di colore sono `SRGBColorSpace`, le altre lineari).
- **Una sola catena** in `src/postprocesso.js`, con un modulo per anello in `src/grafica/`.
- **Preset** Bassa / Media / Alta / Ultra: ogni modulo ha la sua tabella `PRESET` e `imposta(qualita)`.
- **Interruttori**: ogni effetto si spegne da Impostazioni > Effetti grafici (`src/grafica/effetti.js`, salvati in `mrw-effetti`).

### Ordine della catena (vincolante)

```
1 scena HDR -> 2 luce volumetrica -> 3 bagliore -> 4 esposizione e tone mapping -> 5 color grading -> 6 sRGB -> 7 antialiasing
```

| Passo | Dove | Note |
|---|---|---|
| 1 scena HDR | `postprocesso.js` (`rtScena`, HalfFloat, MSAA, profondità) | prima, in `grafica.aggiorna()`, i riflessi planari |
| (AO) | `postprocesso.js` | a metà risoluzione; applicata nel passaggio di composizione HDR |
| 2 luce volumetrica | `grafica/volumetrica.js` → funzione GLSL `volumetricaApplica` nel passaggio di composizione | scrive `rtHDR` |
| 3 bagliore | `grafica/bagliore.js` → texture sommata nel passaggio finale | prima del tone mapping |
| 4 esposizione, tone mapping | `grafica/colore.js` → `coloreEsposizione`, `coloreToneMapping` | **una volta sola** |
| 5 color grading | `grafica/colore.js` → `coloreGrading` | |
| 6 sRGB | `postprocesso.js` → `lineareASRGB` | **una volta sola**; poi `coloreFinitura` (grana) |
| 7 antialiasing | `postprocesso.js` → FXAA sull'immagine sRGB | Alta e Ultra |

**Dove il motore impone un ordine diverso**
- L'**MSAA** non è un passaggio: three.js lo risolve quando si legge il bersaglio della scena, quindi sta al passo 1
  (liscia i bordi delle geometrie in HDR). Il passo 7 (FXAA) pulisce quello che resta dopo il tone mapping. In Media c'è solo l'MSAA.
- In **Bassa** la catena è spenta: three.js disegna direttamente sullo schermo e fa lui tone mapping ACES e sRGB dentro i
  materiali (una volta sola). È il comportamento di prima, per non perdere prestazioni sui computer deboli.
- Quando si disegna su un bersaglio, three.js **non** applica tone mapping né sRGB: per questo nella catena li fanno solo i passi 4 e 6.
- L'**interfaccia** è HTML sopra il canvas: non passa mai dalla catena.

### Preset

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| Catena | spenta | accesa | accesa | accesa |
| MSAA scena | (canvas) | 4x | 4x | 4x |
| AO | no | sì | sì | sì |
| FXAA finale | no | no | sì | sì |
| Risoluzione | 0,75 | 1,0 | fino a 1,5 | fino a 4K |
| Mondo | vedi `QUALITA` in `impostazioni.js` (alberi, visibilità, ombre, erba...) | | | |

Ogni modulo aggiunge le sue righe nella propria tabella `PRESET` (parametri in `docs/grafica/<area>.md`).

### Moduli e contratti

`src/grafica/indice.js` crea i moduli con `ctx = { disegnatore, scena, telecamera, ambiente, sole, emisfero, faro, schermo, grafica }`.
Ogni modulo esporta `PRESET` e `creaX(ctx)`; il contratto preciso è nel commento in testa a ogni file e **non si cambia**
(se serve altro, si chiede al coordinatore).

| Modulo | File | Chiamate |
|---|---|---|
| Istanze | `grafica/istanze.js` | `imposta(q)`, `prepara(mondo)`, `aggiorna(stato)` |
| Materiali PBR | `grafica/materiali_pbr.js` (+ `grafica/pbr_*.js`) | `imposta(q)`, `prepara(mondo)`, `aggiorna(stato)` |
| Riflessi planari | `grafica/riflessi_planari.js` | `imposta(q)`, `prepara(mondo)`, `aggiorna(stato)` (disegna le riflessioni) |
| Bagliore | `grafica/bagliore.js` | `imposta(q)`, `ridimensiona(w,h)`, `disegna(texHDR, stato)` → `{texture, intensita}` |
| Luce volumetrica | `grafica/volumetrica.js` | `glsl`, `uniformi`, `attiva`, `imposta(q)`, `ridimensiona(w,h)`, `disegna(stato)` |
| Colore | `grafica/colore.js` | `glsl`, `uniformi`, `imposta(q)`, `aggiorna(stato)` |

- `mondo` (dato a `prepara`): `{ terreno, terrenoMesh, strade, edifici, luoghi, dettagli, alberi, erba, lontano, trasporti, mobili, acqua, usoSuolo, moto, precipitazioni, particelle, regioni }`.
- `stato` di `aggiorna` (ogni fotogramma, prima del disegno): `{ dt, tempo, telecamera, moto, ambiente, scena, mondo, x, z }`.
- `stato` dei passaggi della catena: `{ texScena, texProfondita, telecamera, ambiente, sole, notte, tempo, dt, larghezza, altezza, atmo, esposizione }`.
- Passaggi a schermo intero: `ctx.schermo.passaggio(materiale, bersaglio)` e `materialeSchermo()` di `grafica/schermo.js`.
- Per le prove: `window.__mrw.grafica`, `window.__mrw.post`, `window.__mrw.mondo`.
- I contatori `disegnatore.info.render` si azzerano una volta per fotogramma (in `gioco.js`): contano anche riflessioni e passaggi.

## 5. Inquadrature fisse e misure

`tools/grafica/inquadrature.json`: 25 inquadrature. Le prime 8 sono quelle di partenza (coprono S1–S9; S10 è in tutte
perché la moto è sempre in vista); le altre sono state aggiunte dai subagent per le loro aree.

| id | Ambiente | Ora | Meteo |
|---|---|---|---|
| `piazza_giorno` | S1 Piazza Grande | 14:00 | sereno |
| `lungolago_tramonto` | S2 lungolago e lago | 18:24 | variabile |
| `stazione_notte` | S3 stazione (S4 attorno) | 22:30 | sereno |
| `galleria` | S6 Mappo-Morettina | 12:30 | sereno |
| `a13_pioggia` | S5 A13 a Tenero | 16:00 | pioggia intensa |
| `diga_verzasca` | S7 strada della diga, Lago di Vogorno | 10:00 | sereno |
| `valle_nebbia` | S8 Lavertezzo | 07:30 | nebbia |
| `panorama` | S9 Locarno dalla collina | 16:30 | sereno |
| `galleria_profonda`, `galleria_uscita` | S6 in profondità e verso l'uscita | giorno | sereno |
| `viale_vicino`, `bosco_vicino`, `prato_vicino` | S2/S8 alberi, bosco ed erba da vicino | giorno | sereno |
| `semaforo_crepuscolo`, `lampioni_notte`, `vetrine_notte` | S4/S5 luci di sera e di notte | sera, notte | sereno |
| `riva_giorno`, `strada_bagnata_notte` | S2 riva del lago; S3 piazzale bagnato | giorno, notte | sereno, pioggia |
| `facciata_vicina` | S4 facciata da vicino | giorno | sereno |
| `raggi_bosco_mattino`, `nebbia_valle`, `controluce_tramonto`, `lampioni_nebbia` | S8/S9/S2/S4 luce volumetrica | mattino, sera, notte | sereno, nebbia |
| `valle_neve`, `piazza_neve` | S8 e S1 con la neve | giorno | neve intensa, neve leggera |

```
node tools/grafica/misura.mjs <cartella_uscita> <bassa|media|alta|ultra> [id,id|tutte] [larghezza=960] [altezza=540]
RADICE_APP=<worktree>/anteprima node tools/grafica/misura.mjs ...     # misura un'altra copia
```

Scrive gli screenshot (senza interfaccia; con `UI=1` la lascia) e `misure_<qualita>.json/.md` con: FPS, ms per fotogramma
(media, mediana, p95), ms di CPU JavaScript, chiamate di disegno, triangoli, memoria GPU stimata (byte chiesti a WebGL per
texture, buffer e renderbuffer), errori di console. Una passata di 8 inquadrature dura 15–20 minuti in Alta: per provare
una modifica si misurano solo le 1–3 inquadrature che la riguardano.

`EFFETTI=1` aggiunge, per ogni inquadratura, il costo di ogni effetto (lo spegne dal menu e rimisura).

Misure "prima" (codice originale, commit `cb00bc0`): `docs/grafica/prima/`. Misure finali: `docs/grafica/dopo/`. Prima e dopo affiancati, per ogni inquadratura: `docs/grafica/confronto/`.

## 6. Chi tocca quali file

Regola: **un file ha un solo proprietario per ondata**. Nessuno modifica file di altri: se serve una modifica in un file
non tuo, scrivila tra i "problemi aperti" e la fa il proprietario (o il coordinatore). File nuovi: solo dentro
`anteprima/src/grafica/` con il prefisso della propria area, e `docs/grafica/<area>.md`.

**Sempre del coordinatore**: `src/gioco.js`, `src/impostazioni.js`, `src/postprocesso.js`, `src/prestazioni.js`,
`src/benchmark.js`, `src/grafica/indice.js`, `src/grafica/effetti.js`, `src/grafica/schermo.js`, `index.html`, `stile.css`,
`package.json`, `main.js`, `tools/grafica/*`, `docs/GRAFICA.md`, `README.md`, `NOTE_RELEASE.md`.

**Di nessuno (non si toccano)**: fisica e gioco (`moto.js`, `danni.js`, `audio.js`, `garage.js`, `partenza.js`, `mappa.js`,
`cantone.js`, `regioni.js`, `zone.js`, `interfaccia.js`, `aggiorna.js`, `memoria.js`, `locarno.js`, `stazione.js`, `incroci.js`,
`luoghi.js`, `uso_suolo.js`), dati, `unreal/`, `tools/geo`, `tools/anteprima_prova`. Di `strade.js` ed `edifici.js` non si
toccano le parti di dati, quote, urti e ricerca della strada: solo materiali e oggetti disegnati.

| Ondata | Subagent | File |
|---|---|---|
| 1 | **1 Istanze** | `grafica/istanze.js`, `grafica/istanze_*.js`, `alberi.js`, `erba.js`, `arredo.js`, `dettagli.js`, `segnali.js`, `trasporti.js`, `lontano.js`, `segni.js`, `strade.js`, `opere.js`, `locarno_disegno.js`, `stazione_disegno.js` |
| 1 | **2 PBR** | `grafica/materiali_pbr.js`, `grafica/pbr_*.js`, `superfici.js`, `meteo_shader.js`, `facciate.js`, `edifici.js`, `terreno.js`, `terreno_hd.js`, `sfondo.js`, `modelli3d.js`, `moto_modelli.js`, `auto.js`, `particelle.js` |
| 1b | **2 PBR** (dopo l'unione) | i materiali dei file del subagent 1: `alberi.js`, `erba.js`, `arredo.js`, `dettagli.js`, `segnali.js`, `trasporti.js`, `lontano.js`, `strade.js`, `opere.js`, `locarno_disegno.js`, `stazione_disegno.js` |
| 2 | **3 Riflessi** | `grafica/riflessi_planari.js`, `grafica/riflessi_*.js`, `onde.js`, `acqua.js`, `meteo_shader.js`, `terreno.js` (solo il lago) |
| 2 | **4 Emissive/Bloom** | `grafica/bagliore.js`, `grafica/emissive_*.js`, `arredo.js`, `facciate.js`, `opere.js`, `segnali.js`, `dettagli.js`, `stazione_disegno.js`, `trasporti.js`, `lontano.js`, `modelli3d.js`, `moto_modelli.js`, `auto.js`, `edifici.js` |
| 3a | **5 Volumetrica** | `grafica/volumetrica.js`, `grafica/volumetrica_*.js`, `ambiente.js` (nebbia e densità), `precipitazioni.js` |
| 3b | **6 Colore** | `grafica/colore.js`, `grafica/colore_*.js`, `ambiente.js` (esposizione e colori di luce, cielo e nebbia) |
| extra | **7 Gallerie** (chiesto dall'utente a lavori in corso) | `grafica/gallerie.js`, `docs/grafica/gallerie.md`, `tools/grafica/prova_gallerie.mjs`; modifiche minime, concordate, a `gioco.js`, `grafica/indice.js`, `grafica/effetti.js`, `tools/grafica/inquadrature.json` (solo aggiunte) e, se indispensabile, una riga di marcatura in `opere.js` |

| extra | **8 Geometria della natura** (chiesto dall'utente: "come un vero gioco tripla A, poligoni e texture fatti bene") | `grafica/natura_*.js`, `anteprima/grafica/natura/**`, `tools/grafica/scarica_natura.*`, `tools/grafica/prova_natura.mjs`, `docs/grafica/natura.md`; dopo la consegna 1b del subagent 2 anche `alberi.js`, `grafica/istanze_alberi.js`, `grafica/istanze_natura.js`, `erba.js` (forme) |
| extra | **2 PBR** (stessa richiesta) | texture fotografiche CC0 (ambientCG, Poly Haven) in `anteprima/grafica/texture/**` con `LICENZE.md`, script `tools/grafica/scarica_texture.*` |
| extra | **9 Edifici e arredo** (stessa richiesta, da lanciare dopo l'ondata 2) | geometria vera di facciate (davanzali, balconi, cornici, persiane, gronde, comignoli), arredo, barriere |

Risorse esterne: solo CC0, ridimensionate, dentro `anteprima/grafica/` (già inclusa nel pacchetto Electron), ognuna annotata in un `LICENZE.md` con fonte e licenza.

Il subagent 7 nasce da una richiesta dell'utente: in galleria non si deve disegnare né costruire nulla del mondo esterno. Lavora in parallelo all'ondata 1 e viene unito dopo di essa.

## 7. Budget di prestazioni

- Obiettivo: 60 FPS in **Alta** su un PC vero. Qui non si può misurare: vale il confronto con le misure "prima".
- **Bassa** non deve peggiorare rispetto a prima: in Bassa gli effetti nuovi sono spenti e i materiali non costano di più.
- Per ogni inquadratura in Alta, rispetto a "prima": chiamate di disegno e triangoli **non devono salire** (salvo i passaggi
  dichiarati: riflessioni, volumetrica), memoria GPU stimata al massimo **+15%** in totale a fine lavori.
- Budget dei passaggi a schermo in Alta a 1080p: riflessi planari ≤ 1 disegno di scena in più a metà risoluzione e con oggetti
  limitati; volumetrica a ≤ 1/2 risoluzione con ≤ 16 passi; bloom ≤ 6 livelli; niente passaggi a piena risoluzione oltre a
  composizione, finale e FXAA.
- Niente ricompilazioni di programmi durante la guida (numero di luci costante; materiali creati al caricamento).
- Ogni effetto: spegnibile, scalato per preset, senza costo quando è spento.

## 8. Come lavora un subagent

1. Nel proprio worktree: `bash tools/grafica/prepara_worktree.sh` (collega dati, node_modules, Playwright).
2. Controlla di essere sopra il commit indicato dal coordinatore (`git log --oneline -3`); se no `git merge grafica-v2`.
3. Legge questo file, il proprio modulo in `src/grafica/` e i propri file.
4. Lavora solo sui propri file. Commit piccoli, uno per modifica logica, messaggi in italiano.
5. Prova: avvia il gioco con `tools/grafica/misura.mjs` sulle inquadrature toccate (prima e dopo), **guarda gli screenshot**,
   esegue `prova_quote.mjs`, `prova_locarno.mjs`, `prova_stazione.mjs` e, se ha toccato cose vicine alla guida, `prova_guida.mjs`.
6. Scrive `docs/grafica/<area>.md`: cosa ha fatto, parametri e come regolarli, fonti e licenze di eventuali texture.
7. Risponde al coordinatore con: file modificati, cosa ha fatto, misure prima e dopo, problemi aperti, nome del branch e ultimo commit.

Non si fa push, non si aggiungono dipendenze, non si cambia versione di three.js o Electron, non si toccano gioco, fisica,
salvataggi e interfaccia.

## 9. Parametri per area

Scritti da ogni subagent in `docs/grafica/istanze.md`, `pbr.md`, `riflessi.md`, `bagliore.md`, `volumetrica.md`, `colore.md`, `gallerie.md`, `natura.md`, `edifici.md`.

Prove della grafica (oltre a `tools/anteprima_prova/prova_locarno|stazione|luoghi.mjs`, esito 0):
`tools/grafica/prova_gallerie.mjs`, `prova_riflessi.mjs`, `prova_bagliore.mjs`, `prova_volumetrica.mjs`, `prova_colore.mjs`, `prova_edifici.mjs`, `prova_natura.mjs` (uso: `node <prova> <cartella_uscita> [qualita]`; l'uso preciso è in testa a ogni file).
`tools/grafica/impacchetta.sh` prepara il pacchetto Windows da provare a partire da quello ufficiale estratto.
Su questa macchina carica una prova può cadere per tempo scaduto o memoria: si ripete prima di cercare un guasto.

Regole nate dalle unioni (valgono per tutti i moduli):

- **Gruppi del mondo** (`gioco.js`): `gruppi.esterno`, `gruppi.strade`, `gruppi.opere` sono figli della scena; in profondità in galleria `grafica/gallerie.js` li spegne. Un oggetto nuovo del mondo esterno va aggiunto alla "scena" ricevuta dal proprio modulo (che è già il gruppo giusto), mai a `ctx.scena` vera. Un oggetto che deve vedersi dentro le gallerie va creato in `aggiungiOpere` oppure marcato `userData.galleria = true`.
- **Chiave degli shader**: chi avvolge `customProgramCacheKey` richiama la funzione precedente a ogni uso, non ne salva il testo (con i materiali PBR la chiave cambia con la qualità).
- **Misure**: i tempi per fotogramma si confrontano solo affiancati (prima e dopo misurati nello stesso momento): su questa macchina senza scheda video e condivisa, due corse separate ballano anche del 30%. Draw call, triangoli e memoria sono esatti.
- **Punti luminosi piccoli** (stelle, lampade lontane): vanno disegnati come dischetti sfumati, non come quadrati a bordo netto; l'antialiasing finale (`postprocesso.js`) lascia stare i punti isolati e non cambia un punto più di metà del contrasto locale, la nitidezza non scurisce attorno a un punto più chiaro.
- **Mappa d'ambiente** (`grafica/pbr_ambiente.js`): la luce indiretta deve restare quella del cielo intero su cui sono tarate esposizione e luci di `ambiente.js`; suolo e montagne nella mappa partono dal colore dell'orizzonte (altrimenti le facciate diventano scure e verdastre).
- **`prova_quote` e `prova_guida`** escono con codice 1 già sul codice originale (2 scalini da 0,241 m; prima strada ferma): conta che i numeri restino identici.

## 10. Stato per scena e misure

Stato finale del ramo `grafica-v2`. Tutto ciò che segue è stato avviato e guardato su questa macchina **senza scheda video**
(Chromium con SwiftShader, 1–3 fotogrammi al secondo) e solo nella regione di Locarno, l'unica con i dati disponibili qui.

### 10.1 Stato per scena

✔ = applicato e guardato · — = non necessario (motivo nella cella) · ✎ = da finire.
Colonne: 1 istanze e livelli di dettaglio · 2 materiali PBR · 3 riflessi planari · 4 emissivi e bagliore · 5 luce volumetrica ·
6 colore · più le tre aree aggiunte a lavori in corso (gallerie, natura, rilievo di edifici e arredo).

| Scena | 1 Istanze | 2 PBR | 3 Riflessi | 4 Emissivi e bagliore | 5 Volumetrica | 6 Colore | Aree extra |
|---|---|---|---|---|---|---|---|
| S1 Centro storico | ✔ arredo, dettagli, segnali | ✔ pavé, intonaci, tetti | ✔ strada bagnata; acqua — non c'è acqua in vista | ✔ finestre, vetrine, lampioni | ✔ foschia, coni dei lampioni | ✔ | ✔ rilievo delle facciate e dei portici |
| S2 Lungolago e lago | ✔ alberi, panchine, ringhiere | ✔ | ✔ lago, riva, strada bagnata | ✔ lampioni, semafori | ✔ foschia sul lago, controluce | ✔ | ✔ alberi e palme veri, arredo ricco |
| S3 Stazione | ✔ arredo attorno; edificio — è un modello unico | ✔ | ✔ piazzale bagnato | ✔ tettoie, finestre, treni | ✔ | ✔ | rilievo — l'edificio ha già un modello dettagliato suo (`stazione_disegno.js`) |
| S4 Quartieri e paesi | ✔ | ✔ | ✔ strada bagnata | ✔ finestre, vetrine, lampioni | ✔ | ✔ | ✔ rilievo delle facciate, arredo |
| S5 Strade, A13, ponti | ✔ segnali, guardrail, lampioni | ✔ asfalto, cemento, segni | ✔ strada bagnata | ✔ semafori, lampioni, cartelli | ✔ | ✔ | ✔ guardrail, New Jersey e ringhiere ricche |
| S6 Gallerie | — dentro ci sono 84–95 chiamate di disegno in tutto | ✔ cemento, asfalto | — niente cielo né acqua: spenti in profondità | ✔ lampade, luce sulle pareti | — spenta in profondità di proposito (la luce del sole non attraversa i muri); ✔ all'imbocco | ✔ variante galleria | ✔ in galleria non si disegna il mondo esterno |
| S7 Valle Verzasca, diga | ✔ | ✔ roccia, calcestruzzo, rustici | ✔ Lago di Vogorno | ✔ finestre dei rustici | ✔ | ✔ | ✔ natura, rilievo dei rustici |
| S8 Montagna, boschi, fiumi | ✔ | ✔ terreno, roccia, pietrisco | — fiumi e torrenti seguono il terreno, non sono piani: riflettono il cielo dalla mappa d'ambiente | — non ci sono luci (le case isolate hanno le finestre) | ✔ bruma di valle; raggi tra gli alberi ✎ poco visibili | ✔ | ✔ alberi, erba, felci, massi, tronchi |
| S9 Panorama e lontano | ✔ sagome lontane | ✔ | ✔ lago | ✔ luci lontane | ✔ foschia con la distanza | ✔ | rilievo — oltre 150 m non si vede |
| S10 Veicoli | — uno o pochi veicoli in scena | ✔ grana e ruvidità; vetri e fanali lisci di proposito | ✔ compaiono nei riflessi | ✔ fari e stop | ✔ come il resto della scena | ✔ | — |
| S11 Trasporti | — pochi convogli | ✔ | ✔ compaiono nei riflessi | ✔ finestre e luci | ✔ | ✔ | — |
| S12 Garage, menu, HUD | — non sono scene 3D: HTML sopra il canvas, fuori dalla catena. Leggibilità controllata su giorno, notte, nebbia e galleria | | | | | | |

Condizioni guardate: giorno, tramonto, crepuscolo, notte; sereno, variabile, nebbia, pioggia intensa, neve leggera e intensa.

### 10.2 Da finire o non verificato

- **FPS su una scheda video vera**: non misurabili qui. L'obiettivo dei 60 FPS in Alta va provato sul PC di destinazione.
- **Alta all'aperto**: su questa macchina è più lenta dell'originale in 8 inquadrature su 23 (tabella sotto). Se su un PC vero non
  tiene i 60 FPS, si spengono nell'ordine: "Materiali: rilievo, usura e sporco", "Riflessi", "Raggi di luce e foschia" (10.4).
- **Ultra**: disegna in 4K; qui è molto più lenta dell'originale. Guardata in 8 inquadrature, senza prove automatiche.
- **In movimento**: passaggi di livello di dettaglio, dissolvenze, ingresso e uscita dalle gallerie guidando non sono stati
  guardati dal vivo (solo fotogrammi fermi e prove automatiche a passi).
- **Altre 18 regioni**: stesso codice, ma senza dati non si possono provare qui.
- **Insegne dei negozi**: sono fasce luminose senza scritta. I cartelli stradali sono leggibili.
- **Raggi di luce tra gli alberi**: si vedono poco, domina la foschia in controluce (`BRILLIO`, `RAGGI` in `volumetrica.js`).
- **Trasparenze senza profondità** (fumo, vetri): con la nebbia, davanti al cielo, sbiadiscono.
- **Ombra dei monti**: vale per la foschia, non per le superfici in valle (la mappa delle ombre copre 55 m).
- **Alberi alti nel riflesso del lago**: i conteggi tornano, ma nelle immagini non si distinguono con certezza.
- **Balconi**: qualche soletta attraversa il muro della casa confinante (per esempio a 1214, −240); c'era già prima.
- **Resti dell'area istanze**: `edifici.js` ha ancora molte chiamate di disegno; il terreno resta a 1,6–2,8 milioni di triangoli.
- **Neve**: guardata solo in Bassa (valle con neve intensa, piazza con neve leggera).
- **Lago scuro in Bassa**: senza riflessi il lago è molto scuro, di giorno e al crepuscolo; c'era già prima del colore.
- **Pacchetto Windows**: preparato con `tools/grafica/impacchetta.sh`; l'eseguibile Windows non si può avviare qui (vedi 10.5).

### 10.3 Misure per preset: gioco originale → stato finale

Misure **affiancate** (originale e finale lanciati insieme), 960x540, mediana delle inquadrature. I tempi sono presi prima
dell'unione del colore, che costa meno dell'1%. Tabelle complete: `docs/grafica/dopo/misure_finali.md`.

| Preset | FPS (mediana) | ms per fotogramma (mediana) | Variazione del tempo: mediana (minimo, massimo) | Disegni (mediana) | Triangoli (mediana) | Memoria GPU MB (mediana) |
|---|---|---|---|---|---|---|
| Bassa | 4.32 → 4.95 | 232 → 202 | -12% (da -87% a +3%) | 1060 → 456 | 2691k → 1556k | 574 → 415 |
| Media | 2.04 → 1.95 | 491 → 513 | +11% (da -81% a +22%) | 1676 → 842 | 4105k → 2793k | 725 → 646 |
| Alta | 1.32 → 1.37 | 760 → 732 | +0% (da -85% a +33%) | 2111 → 1054 | 6025k → 3763k | 1040 → 947 |
| Ultra | 0.71 → 0.48 | 1423 → 2080 | +48% (da -65% a +102%) | 2020 → 937 | 7712k → 4087k | 1216 → 1112 |

Su questa macchina i pixel li calcola il processore: il costo per pixel (materiali, riflessi, foschia) pesa molto più che
su una scheda video, e il risparmio di chiamate di disegno molto meno. I numeri sono quindi prudenti per Media, Alta e Ultra.
Il gioco ha già la risoluzione adattiva (`gioco.js`): sotto i 26 FPS abbassa la risoluzione fino al 50%.

- **Bassa**: più veloce dell'originale in 22 inquadrature su 23 (l'altra è +3%, dentro il rumore).
- **Alta**: gallerie −82/−85%; boschi, prati e notte da −19% a +4%; lungolago, A13 con pioggia, diga, viale, riva e controluce
  da +21% a +33%; piazza +17%, crepuscolo +15%.
- Chiamate di disegno dimezzate, triangoli −35/−45% e memoria GPU in calo in tutti i preset.

### 10.4 Costo di ogni effetto in Alta

Misurato spegnendo un effetto alla volta dal menu (`EFFETTI=1`), su piazza, lungolago e A13 con pioggia; rumore circa ±5%.
Dati: `docs/grafica/dopo/costo_effetti_alta.json`.

| Effetto (Impostazioni > Effetti grafici) | Costo sul fotogramma |
|---|---|
| Materiali: rilievo, usura e sporco | +10–12% |
| Riflessi su acqua e asfalto bagnato | +8–10% quando sono attivi |
| Raggi di luce e foschia | +3–5% |
| Edifici e arredo: rilievo vero da vicino | 0–6% |
| Bordi lisci, ombre di contatto, bagliore, colore, vignettatura, grana | dentro il rumore |

### 10.5 Prove sullo stato finale

Eseguite sullo stato finale, tutte in Alta salvo dove indicato:

| Prova | Esito |
|---|---|
| `tools/anteprima_prova/prova_locarno.mjs`, `prova_stazione.mjs`, `prova_luoghi.mjs` | passano |
| `tools/anteprima_prova/prova_quote.mjs` | come nell'originale: esce con 1 anche sul codice di partenza; scalini 2, peggiore 0,241 m, identici |
| `tools/grafica/prova_colore.mjs` (Alta e Bassa) | passa |
| `tools/grafica/prova_volumetrica.mjs`, `prova_gallerie.mjs`, `prova_riflessi.mjs`, `prova_bagliore.mjs` | passano |
| `tools/grafica/prova_edifici.mjs`, `prova_natura.mjs` | passano |
| Screenshot guardati | Alta 23, Bassa 25, Media 8, Ultra 8 (Ultra prima dell'ultimo ritocco di colore) |
| App Electron vera (protocollo `app://`, cartella del pacchetto) | parte, disegna Piazza Grande in Alta senza errori di pagina; avviata con Electron per Linux, non con l'eseguibile Windows |

`prova_guida.mjs` esce con 1 già sul codice originale e non è stata usata come criterio.
