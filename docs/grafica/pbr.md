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

Tutti i materiali leggono **una sola biblioteca** di 13 strati in due texture ad array, piu' un rumore di servizio 256 x 256.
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

**Densita' dei texel**: 256 punti per metro in Alta e Ultra (512 punti ogni 2 m), 128 in Media. Eccezioni: roccia 102 punti/m
(5 m per ripetizione, su cui si somma lo stesso strato a 31 m), ciottoli e porfido di Locarno 170, tetti 128, sasso 107,
facciate 80 (piu' l'intonaco a 256 sopra). `scala` nella ricetta cambia la densita' (2 = meta' densita').

**Ripetizione**: due letture della stessa mappa spostate a caso e alternate a chiazze (Alta, Ultra), macchie grandi (32 m e 213 m),
colature verticali sui muri, asfalto rovinato a chiazze, bordi impolverati.

**Bagnato** (`meteo_shader.js`): le pozzanghere riempiono prima i punti bassi del rilievo e l'acqua ferma spiana la normale.

## Compressione: cosa c'e' e cosa no

- Foto aeree del terreno (2 m e 0,5 m per punto) e albedo degli strati: **compresse BC1 (DXT1) sulla scheda video**, codificate dal
  nostro operaio al caricamento (0,7 MB invece di 5,3 per una foto da 1000 x 1000). Se la scheda non ha
  `WEBGL_compressed_texture_s3tc` (+ `_srgb`) o l'operaio non parte, si carica come prima, senza compressione.
- Mappe normale/ruvidita'/altezza: **non compresse** (RGBA8). BC1/BC3 rovinano le normali; si risparmia impacchettando 4 mappe in una.
- **Niente KTX2/Basis**: le texture nascono nel gioco, non ci sono file da convertire.
- Atlanti delle facciate, tetti e disegni su canvas (albedo): non compressi.

## Preset (`PRESET` in `materiali_pbr.js`)

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| `livello` | 0 | 1 | 2 | 2 |
| `latoTexture` (lato di uno strato) | - | 256 | 512 | 512 |
| `anisotropia` (mappe PBR; i disegni di colore restano a 8) | - | 2 | 4 | 8 |

- **0**: materiali semplici di prima, nessuna mappa in piu', la biblioteca non si calcola nemmeno.
- **1**: mappe PBR, una lettura per mappa.
- **2**: in piu' antiripetizione, parallasse (ciottoli, porfido, coppi, piode, sasso, vani delle finestre) e ombra dei vani verso il sole.

L'interruttore "Materiali: rilievo, usura e sporco" (`dettaglioMateriali`) porta al livello 0 in ogni qualita'.
Cambiare livello ricompila i programmi: succede solo dal menu.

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

Nomi: corteccia, fogliame, terriccio, prato, ghiaia, roccia, pietra, cemento, intonaco, asfalto, legno, legnoMobile, metalloVerniciato,
acciaio, zincato, ghisa, carrozzeria, plastica, gomma, tessuto, cartello, vetro, verniceStrada.
Solo `MeshStandardMaterial` e `MeshPhysicalMaterial` (i Lambert vanno prima convertiti). `aggiungiMeteo` si puo' chiamare prima o dopo.
Muro di sasso: `rendiPBR(m, { strato: "granito", proiezione: "pareti", disegno: texturaSasso().userData.pbr })`.

## Fonti e licenze

Tutte le texture sono **generate dal codice del progetto** (rumore, celle di Voronoi, tratti con seme fisso): nessun file esterno,
nessuna licenza di terzi. Le foto aeree sono quelle gia' presenti (SWISSIMAGE, swisstopo): qui cambia solo come sono compresse.
Erba a piani incrociati (`erba.js`): `normaleUnica(m)` di `pbr_shader.js` da' la stessa luce alle due facce (senza, le facce
posteriori guardano verso terra e con la nuova mappa d'ambiente, che sotto ha il suolo e non il cielo, risultano quasi nere).

## Misure (960 x 540, SwiftShader, strumento con costruzione forzata del mondo)

Memoria GPU in MB; la memoria dipende anche dalle inquadrature visitate prima nella stessa corsa, quindi valgono solo le coppie
con lo stesso percorso. La misura conta BC1 mezzo byte per punto (lo strumento di `tools/grafica` ancora no: lo conta 4 byte).

| Qualita', inquadratura | Prima | Dopo | Disegni |
|---|---|---|---|
| Alta, piazza_giorno | 713,9 | 706,1 | 1676 = 1676 |
| Alta, lungolago_tramonto | 733,3 | 733,8 | 2165 = 2165 |
| Bassa, piazza_giorno | 374,7 | 346,5 | 723 = 723 |
| Bassa, diga_verzasca | 404,8 | 370,5 | 421 = 421 |

Tempo per fotogramma: in Bassa come prima (dentro il rumore), in Alta **piu' lento** con SwiftShader (da +17% a +86% secondo l'inquadratura,
con altri processi in corso): le letture di texture sul processore costano molto piu' che su una scheda video. Da misurare su un PC vero.
Se serve alleggerire l'Alta: `anisotropia: 2`, oppure `livello: 1`.
