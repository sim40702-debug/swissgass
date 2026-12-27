# Materiali PBR (subagent 2)

## Come funziona

| File | Cosa fa |
|---|---|
| `src/grafica/pbr_generatori.js` | matematica pura: gli strati, il rilievo da un disegno, le normali, la compressione BC1 |
| `src/grafica/pbr_operaio.js` | un `Worker`: calcola le texture e comprime le foto aeree in un filo a parte |
| `src/grafica/pbr_texture.js` | texture sulla scheda video, segnaposto, `rilievoDi()`, `caricaFotoCompressa()` |
| `src/grafica/pbr_shader.js` | `rendiPBR(materiale, opzioni)`: lo shader comune; livelli 0/1/2 |
| `src/grafica/pbr_libreria.js` | ricette pronte: `vestiPBR()`, `creaMaterialePBR()` |
| `src/grafica/pbr_ambiente.js` | mappa d'ambiente: cielo, nuvole, montagne, suolo |
| `src/grafica/materiali_pbr.js` | modulo del contratto, tabella `PRESET` |

Tutti i materiali leggono **una sola biblioteca** di 20 strati (17 fotografici, 3 calcolati) in due texture ad array, piu' un rumore di servizio 256 x 256.
Le mappe:

| Mappa | Dove sta | Spazio colore |
|---|---|---|
| albedo | `tPbrC` (e la `map` del materiale) | sRGB |
| normale X, Y | `tPbrN` R, G (la Z si ricostruisce) | lineare |
| ruvidita' | `tPbrN` B | lineare |
| altezza | `tPbrN` A | lineare |
| occlusione (AO) | **ricavata dall'altezza** nello shader, non e' una mappa a parte | - |
| metallo | **valore unico per materiale**, non una mappa: nessun materiale del gioco mescola metallo e non metallo nello stesso disegno (le macchie di ruggine agiscono su colore e ruvidita') | - |

L'albedo degli strati si usa come *variazione* (colore diviso per la media): la tinta resta quella del materiale, della foto
aerea o del colore dei vertici.

**Verso delle normali**: convenzione OpenGL/three.js (verde = su). Lo shader non usa tangenti: somma la pendenza delle mappe in
`pbrDH` e piega la normale con una formula sola, quindi e' giusto anche con UV specchiate, ruotate e facce viste da dietro.
Provato con una cupola illuminata da sinistra e dall'alto in 5 casi (dritta, ruotata, u e v specchiate, da dietro): 10 su 10.

**Densita' dei texel**: strati a 1024 punti in Alta e Ultra, 512 in Media. Con la misura vera di ogni foto (`metri` in `STRATI`)
fanno 250-570 punti per metro (asfalto 253, prato 512, ghiaia 474, sasso 410); roccia 205 (foto da 2,7 m allargata a 5). Facciate
disegnate 80, piu' l'intonaco a 512 sopra; ciottoli e lastre di Locarno 170.

**Ripetizione**: due letture della stessa mappa spostate a caso e alternate a chiazze (solo Ultra), macchie grandi (32 m e 213 m, sul terreno 6 m),
colature verticali sui muri, asfalto rovinato a chiazze, bordi impolverati.

**Bagnato** (`meteo_shader.js`): le pozzanghere riempiono prima i punti bassi del rilievo e l'acqua ferma spiana la normale.

## Compressione: cosa c'e' e cosa no

- Foto aeree del terreno (2 m e 0,5 m per punto) e albedo degli strati: **compresse BC1 (DXT1) sulla scheda video**, codificate dal
  nostro operaio al caricamento (0,7 MB invece di 5,3 per una foto da 1000 x 1000). Se la scheda non ha
  `WEBGL_compressed_texture_s3tc` (+ `_srgb`) o l'operaio non parte, si carica come prima, senza compressione.
- Mappe normale/ruvidita'/altezza: **non compresse** (RGBA8). BC1/BC3 rovinano le normali; si risparmia impacchettando 4 mappe in una.
- **Niente KTX2/Basis**: le foto nel pacchetto sono JPG; la compressione per la scheda video si fa al caricamento.
- Atlanti delle facciate, tetti e disegni su canvas (albedo): non compressi.

## Preset (`PRESET` in `materiali_pbr.js`)

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| `livello` | 0 | 1 | 2 | 3 |
| `latoTexture` (lato di uno strato) | - | 512 | 1024 | 1024 |
| `anisotropia` (mappe PBR; i disegni di colore restano a 8) | - | 2 | 2 | 8 |
| distanza del dettaglio rispetto alla ricetta (`DISTANZE`) | - | 0,45 | 0,6 | 1 |
| parallasse di ciottoli, coppi, sasso | no | no | fino a 8 m | fino a 22 m, due passi |
| parallasse / ombra dei vani delle finestre | no | no | 20 m / 32 m | 50 m / 75 m |
| antiripetizione (seconda lettura spostata) | no | no | no | si' |
| proiezione su muri, rocce, chiome | un piano | un piano | un piano | tre piani sfumati |
| colore di asfalto, cemento, intonaco, metallo, foglie | dalla `map` | chiaroscuro nel canale altezza | chiaroscuro nel canale altezza | mappa dell'albedo |

- **0**: materiali semplici di prima, nessuna mappa in piu', la biblioteca non si calcola nemmeno.
- Oltre la distanza un **ramo** salta le letture (prima sfumano): lontano restano una lettura per le macchie e la `map`.

L'interruttore "Materiali: rilievo, usura e sporco" (`dettaglioMateriali`) porta al livello 0 in ogni qualita'.
Cambiare livello ricompila i programmi: succede solo dal menu. Le uniform vanno aggiunte **sempre**, anche a livello 0
(`rendiPBR` lo fa): tornando a un programma gia' pronto three.js tiene quelle dell'ultima compilazione.

Regolazioni utili: `STRATI[].alto` in `pbr_generatori.js` = altezza vera del rilievo in metri; `normale`, `colore`, `ruvido`, `ao`,
`macchie`, `colature`, `distanza` nella ricetta di ogni superficie (`NOMI` in `superfici.js`, `PRONTI` in `pbr_libreria.js`);
`SPORGE` in `facciate.js` = profondita' di finestre e cornici.

## Materiali

N = normale, R = ruvidita', H = altezza, AO = dall'altezza, P = parallasse (solo livello 2).

| Materiale | File | Mappe |
|---|---|---|
| Asfalto, asfalto in galleria | `superfici.js` | albedo del disegno + strato asfalto / asfalto rovinato: N R H AO |
| Righe, linee d'arresto | `superfici.js` | strato asfalto leggero N R, vernice consumata |
| Marciapiede | `superfici.js` | lastre con fughe N R H AO + cemento |
| Banchina | `superfici.js` | ghiaia N R H AO |
| Muri, parapetti, portali, cornici, volta della galleria | `superfici.js` | cemento su tre piani N R H AO, colature |
| Ciottoli, porfido, lastre, legno, ghiaia, massicciata, asfalto di Locarno | `superfici.js` | rilievo ricavato dal disegno N R H AO (P ciottoli e porfido) + granito, ghiaia o asfalto |
| Terreno | `terreno.js` | foto aerea + erba / sottobosco / ghiaia N R H AO; versanti: roccia su tre piani a due scale N R H AO |
| 9 facciate | `facciate.js` | albedo, luce, N R H, AO, P, ombra dei vani + intonaco / granito / metallo |
| Coppi, piode, lamiera | `facciate.js` | altezza dipinta N R H AO (P coppi e piode) + granito, roccia, metallo |
| Tetto piatto | `facciate.js` | ghiaia N R H AO |
| Muratura di sasso | `facciate.js` | altezza dipinta N R H AO P + granito |
| Zoccoli e timpani ("liscio"), balconi e comignoli ("dettagli") | `facciate.js` | intonaco; metallo: N R H AO |
| Montagne delle altre regioni | `sfondo.js` | variazione di roccia e bosco (solo albedo: sono a oltre 11 km) |
| Chiome degli alberi (`aggiungiFogliame`) | `superfici.js` | strato fogliame su tre piani N R H AO |
| Moto, auto, piloti (`.glb`) | `modelli3d.js` | valori del file + grana N R (tessuto, plastica, gomma, metallo, vernice) |
| Moto di riserva (senza `.glb`) | `moto_modelli.js` | vernice o plastica: N R |
| Selciato, sterrato, muri di sasso, cordoli, muri, pile | `strade.js` | rilievo dal disegno + granito (P selciato e sasso); ghiaia; cemento: N R H AO |
| Guardrail, ringhiere, montanti, paletti, tombini, caditoie | `strade.js` | zincato, ghisa: N R H |
| Isole e cordoli delle rotonde | `strade.js` | prato, granito: N R H AO |
| Gallerie, portali, cornici, piloni, paravalanghe, diga | `opere.js` | cemento N R H AO, colature |
| Tronchi e rami degli alberi | `superfici.js` | corteccia N R H AO (nella stessa forma delle foglie: si riconosce dal colore) |
| Alberi lontani (sagome) | `alberi.js` | solo colore e meteo: stanno oltre 170-500 m |
| Erba a ciuffi | `erba.js` | albedo disegnata, macchie, ruvidita', meteo; nessuna normale (piani sottili) |
| Massi, ghiaioni, tronchi caduti | `istanze_natura.js` | roccia, granito, corteccia N R H AO |
| Panchine, cestini, pensiline, lampioni, semafori, pali | `arredo.js`, `dettagli.js`, `locarno_disegno.js` | legno, metallo verniciato, acciaio: N R H |
| Cartelli (fronte e retro) | `segnali.js`, `arredo.js` | albedo disegnata + graffi e sporco N R |
| Strisce gialle, segni sull'asfalto, sgommate | `dettagli.js`, `segnali.js`, `segni.js` | vernice stradale N R |
| Rotaie, pietrisco, piloni, vetture, cabine | `trasporti.js` | acciaio, ghiaia, cemento, carrozzeria: N R H (AO) |
| Stazione: muri, dettagli, vetri, luci, tabelloni, traverse, auto | `stazione_disegno.js` | intonaco, metallo, vetro, plastica, legno, carrozzeria |
| Citta' lontane | `lontano.js` | variazione dell'albedo (finestre, tetti) calcolata; nessuna normale: oltre 1 km |
| Fumo, polvere, spruzzi | `particelle.js` | non e' PBR: sbuffi con rumore e luce dall'alto |

`auto.js` ed `edifici.js` non creano materiali: `auto.js` e' fisica, `edifici.js` usa quelli di `facciate.js`.
Vetri, luci, visiere e fanali delle moto restano lisci di proposito.

**Mappa d'ambiente**: la stessa cupola del cielo del gioco senza il disco del sole (la sua luce la da' gia' la luce
direzionale, contarla due volte dava puntini bianchi), con nuvole, montagne e suolo illuminato. Si rifa' quando il sole si sposta di 3 gradi o
cambiano meteo e notte. `cielo` nella ricetta riduce il riflesso per cio' che sta al chiuso (gallerie).

## Libreria per gli altri file

```js
import { vestiPBR, creaMaterialePBR } from "./grafica/pbr_libreria.js";
vestiPBR(materiale, "corteccia");                              // aggiunge le mappe a un materiale esistente
const palo = creaMaterialePBR("zincato", { color: 0x8d9096 }); // crea il materiale con i valori fisici
vestiPBR(materiale, "legno", { scala: 0.5, base: true });      // correzioni; base = usa anche ruvidita' e metallo della ricetta
```

Nomi: corteccia, cortecciaPino, fogliame, pietrisco, muroDiSasso, terriccio, prato, ghiaia, roccia, pietra, cemento, intonaco, asfalto, legno, legnoMobile, metalloVerniciato,
acciaio, zincato, ghisa, carrozzeria, plastica, gomma, tessuto, cartello, vetro, verniceStrada.
Solo `MeshStandardMaterial` e `MeshPhysicalMaterial` (i Lambert vanno prima convertiti). `aggiungiMeteo` si puo' chiamare prima o dopo.
Muro di sasso: `murodiSasso(m)` (`facciate.js`, con le UV del disegno) oppure `vestiPBR(m, "muroDiSasso")`.

## Fonti e licenze

Tutte le texture sono **generate dal codice del progetto** (rumore, celle di Voronoi, tratti con seme fisso): nessun file esterno,
nessuna licenza di terzi. Le foto aeree sono quelle gia' presenti (SWISSIMAGE, swisstopo): qui cambia solo come sono compresse.
Erba a piani incrociati: `erba.js` usa `normaleUnica(m)` (`pbr_shader.js`), che da' la stessa luce alle due facce.

Non sono PBR di proposito: aloni, macchie di luce e lampade (additive, senza luce), funi e linee aeree (linee), cielo, stelle, luna,
nuvole, pioggia e neve. Acqua (`onde.js`, `acqua.js`): ha gia' normal map sua ed e' del subagent 3.

## Texture fotografiche

17 strati vengono da fotografie **CC0 di Poly Haven** (autori, pagine, modifiche: `anteprima/grafica/texture/LICENZE.md`), 21 MB in tutto.
Per ogni strato: `colore.jpg` (sRGB), `rilievo.jpg` (R, G = normale OpenGL, B = ruvidita'), `altezza.jpg` (altezza x occlusione).
Si rifanno con `python3 tools/grafica/scarica_texture.py` (servono Pillow e numpy): gli ID e le tinte sono nella tabella in cima.
Se i file mancano il gioco usa gli strati calcolati; `granito`, `metallo` e `fogliame` sono sempre calcolati.
ambientCG non e' stato usato: il server dei suoi file non e' raggiungibile da qui.

| Strato | ID Poly Haven | Misura |
|---|---|---|
| asfalto | [asphalt_04](https://polyhaven.com/a/asphalt_04) | 4.04 m |
| asfaltoRovinato | [asphalt_02](https://polyhaven.com/a/asphalt_02) | 3.0 m |
| cemento | [concrete_wall_008](https://polyhaven.com/a/concrete_wall_008) | 2.71 m |
| intonaco | [painted_plaster_wall](https://polyhaven.com/a/painted_plaster_wall) | 2.0 m |
| erba | [forrest_ground_01](https://polyhaven.com/a/forrest_ground_01) | 2.0 m |
| terra | [forest_leaves_03](https://polyhaven.com/a/forest_leaves_03) | 2.3 m |
| roccia | [rock_face_03](https://polyhaven.com/a/rock_face_03) | 2.7 m |
| ghiaia | [ganges_river_pebbles](https://polyhaven.com/a/ganges_river_pebbles) | 2.16 m |
| legno | [weathered_planks](https://polyhaven.com/a/weathered_planks) | 2.0 m |
| corteccia | [bark_willow_02](https://polyhaven.com/a/bark_willow_02) | 2.15 m |
| cortecciaPino | [pine_bark](https://polyhaven.com/a/pine_bark) | 2.0 m |
| pietrisco | [gray_rocks](https://polyhaven.com/a/gray_rocks) | 1.8 m |
| sasso | [castle_wall_slates](https://polyhaven.com/a/castle_wall_slates) | 2.5 m |
| coppi | [clay_roof_tiles_02](https://polyhaven.com/a/clay_roof_tiles_02) | 2.5 m |
| piode | [roof_slates_03](https://polyhaven.com/a/roof_slates_03) | 3.0 m |
| cubetti | [patterned_cobblestone](https://polyhaven.com/a/patterned_cobblestone) | 2.5 m |
| selciato | [cobblestone_floor_001](https://polyhaven.com/a/cobblestone_floor_001) | 2.4 m |

Verso delle normali delle foto: ogni normale confrontata con la pendenza della sua altezza (correlazione positiva su X e Y in tutti
i 17 set; un set scartato perche' le due mappe non corrispondevano). Le foto aeree sono quelle gia' presenti (swisstopo).

## Misure (960 x 540, SwiftShader)

Tempo di processore del processo grafico per fotogramma (ms, mediana [minimo-massimo]); "prima" = commit `84899ca`.
Ripetendo la misura sullo stesso identico codice i valori cambiano fino al 15%: differenze piu' piccole non sono dimostrate.

| Alta | Prima | Dopo | GPU prima / dopo (MB) | Disegni prima / dopo |
|---|---|---|---|---|
| piazza_giorno | 1167 [1073-1210] | 1310 [1133-1420] | 713 / 776 | 1676 / 763 |
| galleria | 1423 [1340-1473] | 1297 [1067-2037] | 877 / 861 | 2787 / 1224 |
| a13_pioggia | 987 [947-1030] | 1100 [1050-1110] | 1008 / 935 | 1941 / 867 |
| diga_verzasca | 1667 [1430-1737] | 1697 [1407-1833] | 1041 / 956 | 893 / 579 |

(disegni e parte della memoria: lavoro del subagent 1)
