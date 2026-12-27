# Bagliore e sorgenti luminose (subagent 4)

## File

| File (`anteprima/src/grafica/`) | Cosa fa |
|---|---|
| `bagliore.js` | la piramide del bagliore (bloom); crea e aggiorna le sorgenti |
| `emissive_scala.js` | **la tabella unica delle intensità** (`SCALA`), `collegaEmissivo()`, `uniformeScala()` |
| `emissive.js` | collega tutto; `PRESET` delle luci vere, `LAMPADE` (illuminamento, altezza, raggio) |
| `emissive_chiazze.js` | chiazze di luce a terra |
| `emissive_luci.js` | riserva di luci vere |
| `emissive_gallerie.js` | luce delle lampade precalcolata sulle pareti delle gallerie |
| `emissive_moto.js` | faro, luce di posizione e stop della moto o dell'auto |
| `emissive_semafori.js` | lenti dei semafori, finestrini di treni e cabine |
| `emissive_lontano.js` | punti di luce nelle sagome delle città lontane |
| `emissive_cartelli.js` | pellicola retroriflettente dei cartelli |

Le sorgenti si aggiornano dagli `osservatori` di `ambiente.js` (ogni fotogramma, prima del disegno), quindi anche in Bassa.
Cambiano solo numeri: nessuna ricompilazione tra giorno e notte.

## Bagliore

Lavora sull'immagine HDR lineare, prima di esposizione e tone mapping.

1. **Primo passo** a 1/2: 4 letture filtrate (tutto il quadrato 4 x 4), pesate `1 / (1 + luminosità)` (Karis): un punto isolato
   fortissimo non lampeggia. Poi la soglia morbida.
2. **Discesa**: 13 letture. Ogni gradino è esattamente la metà del precedente (misure arrotondate a multipli di 2^(n-1)): con
   misure dispari i gradini piccoli "nuotano".
3. **Salita** fino a 1/4: tenda 3 x 3 sommata sul posto (nessun bersaglio in più).

Le soglie (`REGOLE`) sono in **unità a schermo** = scena x esposizione / 0,6, quindi valgono a ogni ora.

| Voce | Valore | Effetto |
|---|---|---|
| `sogliaGiorno` | 4,2 | misurato: facciate chiare e strada fino a 3, neve e cielo chiaro fino a 3,3 |
| `sogliaNotte` | 1,9 | finestre appena sotto, vetrine attorno, lampade molto sopra |
| `ginocchio` | 0,3 | larghezza della soglia morbida |
| `pesi` | 1 / 0,72 / 0,5 / 0,34 / 0,22 / 0,15 | dal gradino stretto al largo. Alone lattiginoso? abbassare gli ultimi |
| `intensita` | 0,2 | forza generale |
| `massimo` | 24 | oltre, una sorgente non fa più alone |

Di giorno il cielo ha 12 unità di soglia in più (si riconosce dalla profondità): nuvole e orizzonte non fanno mai alone. Il
riverbero del sole è di `volumetrica.js`.

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| gradini dell'alone (dal 1/4 in giù) | spento | 3 | 5 | 6 |
| forza | - | 0,85 | 1 | 1 |
| luci vere nella riserva | 0 | 1 | 2 | 4 |

## Scala delle intensità

Luminanza HDR del punto più chiaro, in unità della scena. A schermo: x 2,6 di notte, x 1,7 a mezzogiorno. In Bassa valgono i numeri di prima.

| Sorgente | Giorno | Notte | | Sorgente | Giorno | Notte |
|---|---|---|---|---|---|---|
| `spia` | 0,5 | 0,3 | | `neonPensilina` | 0,25 | 3 |
| `schermo` (tabelloni, orologi) | 0,45 | 0,4 | | `lampadaGalleria` | 4 | 4 |
| `vetroStazione` | 0 | 0,55 | | `lampione` | 0 | 5 |
| `sagomaLontana` | 0 | 0,55 | | `semaforo` | 2,6 | 1,5 |
| `finestra` | 0 | 0,75 | | `freccia` (pronta, nessun modello la ha) | 6 | 6 |
| `finestrinoTreno` | 0,1 | 0,8 | | `fanalino` / `stop` | 1,6 / 6,5 | 3,2 / 7,5 |
| `insegna` | 0,6 | 1 | | `fiamma` (scarico) | 3 | 4 |
| `vetrina` | 0,25 | 1,15 | | `faro` | 6 | 14 |

I semafori stanno sotto i lampioni di proposito: una luce colorata oltre 2,5 circa diventa bianca nel tone mapping e il verde non si
distingue più dal rosso.

**Regola per i testi**: ciò che si deve leggere sta sotto 0,75 di notte (sotto la soglia), così l'alone non copre le lettere.

Per una sorgente nuova: una riga in `SCALA`, poi `collegaEmissivo(materiale, "nome")`. Chi calcola l'emissione nello shader usa
`uniformeScala("nome")` (segue già ora e qualità).

## Chiazze di luce

Quadrati stesi sulla strada (con la sua pendenza), un campo di istanze per tipo. **Moltiplicano** l'immagine invece di sommare un
colore: `1 + lampada / luce già presente`. Righe, tombini e crepe restano leggibili, niente velo.
"Luce già presente" = cielo, luna, faro della moto, riserva di luci e lampade vicine (tabella con le 4 più vicine):
così le chiazze sovrapposte si sommano e non si moltiplicano tra loro.
In Bassa (schermo a 8 bit) restano additive. In galleria sono create da `aggiungiOpere`, quindi si vedono anche in profondità.
Le vetrine hanno una striscia davanti al muro, al massimo fino a metà strada. Sta 42 cm sopra il terreno (`SOPRA_VETRINA`, i
marciapiedi non seguono il terreno): lo shader cerca il punto di terra che si vede sotto, così non schiarisce il piede della vetrina.

`LAMPADE` in `emissive.js`: `illuminamento` sotto la lampada, `alta` (forma della chiazza), `raggio`.
Se si cambia `lampadaGalleria.illuminamento` va cambiato anche `SOTTO` in `emissive_gallerie.js`.

## Riserva di luci vere

SpotLight senza ombre, in numero fisso, sempre in scena. Prendono le lampade più vicine alla moto; la quota di ognuna dipende
solo dalle distanze e vale 0 nel momento in cui un'altra la supera: niente scatti. La chiazza della stessa lampada cala della
stessa quota. Servono a moto, pilota e muri.

## Costi misurati (grafica software)

Prima = `851e847` (senza questo lavoro nei file dei materiali), dopo = con. Millisecondi di un disegno completo a 640 x 360, il
migliore di 80 (due serie da 40, macchina condivisa: sotto il 10% non e' dimostrato niente).

| | Stazione, notte | Lampioni, notte | Piazza, giorno | Galleria |
|---|---|---|---|---|
| Alta, prima / dopo | 1146 / 1079 | 949 / 949 | 753 / 753 | 88 / 93 |
| Bassa, prima / dopo | 411 / 402 | 315 / 313 | 275 / 267 | 30,2 / 29,2 |

Il bagliore a 5 gradini da solo: 6,9 ms contro 3,0 di quello vecchio a 2 livelli (800 x 450). Una luce vera della riserva: 1-2% del fotogramma.

## Prova

```
node tools/grafica/prova_bagliore.mjs <cartella> alta lampioni_notte,stazione_notte,piazza_giorno
SENZA=1       anche lo screenshot senza bagliore       SFARFALLIO=1   differenza tra fotogrammi vicini
GIORNO_NOTTE=1  programmi compilati nelle 24 ore       TEMPI=1        bagliore acceso e spento a turno
```
