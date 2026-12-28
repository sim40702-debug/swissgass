# Geometria di edifici e arredo (subagent 9)

## File

| File (`anteprima/src/grafica/`) | Cosa fa |
|---|---|
| `edifici_rilievo.js` | celle da 60 m attorno alla telecamera, campi di istanze, distanze (`PRESET`) |
| `edifici_facciate.js` | dove va ogni pezzo: finestre, fasce, porte, negozi, gronde, balconi, portici |
| `edifici_forme.js` | le forme unitarie (blocco, persiana, arco, ringhiera, gronda, comignolo, abbaino, tenda, gerani) |
| `arredo_forme.js` | forme ricche di lampioni, panchine, cestini, pensiline, semafori, pali, dissuasori, fontane, barriere |
| `arredo_lod.js` | da vicino la forma ricca, oltre quella di prima (`PRESET`) |
| `arredo_barriere.js` | guardrail a doppia onda con pali a C e terminali, New Jersey, ringhiere di ponti e lungolago |

## Edifici: come funziona

- **La casa si rigioca.** Per ogni casa vicina `edifici_rilievo.js` richiama `costruisciEdificio` con lo stesso seme: i triangoli si
  buttano e ogni muro, gronda, balcone e comignolo si racconta al "disegnatore" di `edifici_facciate.js`. Per le case lontane non si
  tiene niente in memoria. **Chi cambia `costruisciEdificio` non deve chiamare `rnd()` solo se `ctx.rilievo` c'e' (o manca)**: la casa cambierebbe.
- **Stesse finestre dello shader.** `quotaX` e `quotaY` portano i punti della tela di `facciate.js` (256 x 256 per campata) sul muro vero con la
  formula dello shader. Se si sposta una finestra in una tela va spostata anche nella voce con lo stesso nome di `FINESTRE`.
- **Stessa variante.** Quale delle 4 varianti ha una campata lo decide `varianteCampata()` in `facciate.js`, identica nello shader
  (`VARIANTE_GLSL`). E' un calcolo a numeri interi: quello di prima usava il seno, che non e' uguale su tutte le schede video. In Bassa resta quello di prima.
  Conseguenza: dalla Media in su le persiane aperte e chiuse sono distribuite diversamente da prima.
- **I vetri non si coprono**: la luce delle finestre resta quella di `facciate.js`. Solo il portone copre la finestra dipinta che sostituisce.
- **Niente dove non si vede**: muri in comune con la casa accanto (`coperto`), parti sotto il terreno (`suolo`).
- **Solo disegno**: urti, quote e ricerca della strada non conoscono questi pezzi.
- I pannelli di ferro dei balconi storici stanno nel campo `rilievo parapetti` (tutte le qualita', stessa forma di prima): da vicino al loro
  posto c'e' la ringhiera a bacchette.

### Distanze (`PRESET` in `edifici_rilievo.js`, metri)

| | Bassa | Media | Alta | Ultra | Cosa |
|---|---|---|---|---|---|
| `ricco` | - | 20 | 30 | 60 | persiane a stecche (oltre: anta liscia) |
| `ombra` | - | 30 | 36 | 65 | fin dove davanzali, solette e cornicioni fanno ombra |
| `ringhiere` | - | 30 | 48 | 90 | bacchette (oltre: pannello) |
| `vicino` | - | 42 | 65 | 130 | cornici, stipiti, travetti, modiglioni, gerani; archi x 0,85 |
| `medio` | - | 105 | 150 | 300 | davanzali, marcapiani, zoccoli, persiane; pluviali x 0,6, gronde x 0,75, porte x 0,7 |
| `costruisci` | - | 150 | 208 | 370 | case preparate in anticipo (deve superare `medio`) |
| `ms` | - | 1 | 1,2 | 1,6 | lavoro per fotogramma |

**Il rilievo si disegna prima delle facciate** (`ordine: -1`): i punti di muro coperti non si calcolano due volte. In Piazza Grande vale
quasi tutto il suo costo (misurato: 147 ms su 162 di processore del processo grafico): non togliere l'ordine.
Le ringhierine dipinte sulle finestre storiche non si leggono entro la distanza di quelle vere (`ringhiereVere`, `SENZA_BACCHETTE` in `facciate.js`).

Oltre `medio` resta la facciata dipinta di prima. Tra un livello e l'altro sfuma la dissolvenza a puntini dei campi di istanze.
Per risparmiare triangoli: prima `medio`, poi `ricco`. Chi fa ombra si disegna due volte e anche alle spalle della telecamera.

Il rilievo si spegne da solo quando i materiali PBR sono spenti (Bassa, o interruttore "Materiali"). L'interruttore proprio si chiama
`rilievo`: il codice lo legge gia', la riga e' in `effetti.js`.

## Arredo: come funziona

Ogni oggetto ha due livelli: forma ricca fino a `ricco` metri (Media 30, Alta 50, Ultra 55, poi per il fattore del tipo e per `distanza` di
`istanze.js`), oltre la forma di prima. In Bassa il primo livello non disegna niente. Posizioni e ingombri sono gli stessi, e le lampade
che si accendono (testa dei lampioni, lenti dei semafori) restano le forme di prima.

Le barriere ricche **vestono** i nastri semplici di `strade.js` e `locarno_disegno.js` senza toglierli: il profilo a doppia onda sta davanti
al nastro piatto, l'elemento New Jersey lo contiene. Se si cambiano le misure dei nastri vanno cambiate anche in `arredo_forme.js`.

Per un oggetto nuovo: `matrici(oggetti, formaSemplice, materiale, scena, ombra, { ricca: [formaRicca, materialeRicco, fattore] })`.

## Prova

```
node tools/grafica/prova_edifici.mjs [cartella]      SOLO=forma (senza browser, un minuto)   SOLO=browser
```
