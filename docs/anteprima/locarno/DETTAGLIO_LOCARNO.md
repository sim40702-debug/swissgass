# Dettaglio reale di Locarno

Locarno (centro, Piazza Grande, Lungolago, prime salite verso Orselina) usa dati più precisi del resto del Ticino.
Le altre regioni non caricano nessun file in più e restano come prima.

## Come funziona

1. `tools/geo/passo10_locarno.py` prende i dati veri e scrive **`anteprima/locarno/locarno.json`** (circa 320 KB, su Git e dentro l'app).
2. `src/locarno.js` lo carica **solo se la regione scaricata contiene Piazza Grande** (in pratica `R_2696_1106`).
3. Ai bordi del perimetro le quote nuove si mescolano con quelle di prima (peso da 1 a 0): nessun taglio netto.
4. Il pacchetto dei dati della regione non cambia: chi ha già scaricato Locarno non deve riscaricarla.

| Cosa | Fonte |
|---|---|
| Quote di strade, piazze e vie pedonali | swissALTI3D 2 m |
| Altezze degli edifici, forma dei tetti, chiome degli alberi | swissSURFACE3D raster 0,5 m |
| Colore dei tetti | SWISSIMAGE |
| Forma di piazze, vie pedonali, moli, alberi, panchine, fontane, dissuasori | OpenStreetMap (ODbL: vale anche per `locarno.json`) |

**Non è misurato, ma scelto perché plausibile**: colori delle facciate, disegno di finestre, balconi e portoni, larghezza delle
campate dei portici, disegno delle guide di granito, valori di aderenza.

## Superfici e fisica

| Fondo | Aderenza | Frenata da 50 km/h (solo freno dietro) |
|---|---|---|
| Asfalto | 1,05 (come prima) | 17,0 m |
| Marciapiede | 0,95 | 18,3 m |
| Lastre | 0,92 | – |
| Porfido | 0,88 | 19,3 m |
| Legno | 0,80 | – |
| Ciottoli (Piazza Grande) | 0,78 | 20,9 m |
| Ghiaia | 0,62 | 24,3 m |

Con meno aderenza il dietro parte prima in derapata; ciottoli e porfido fanno vibrare le sospensioni. Vale per moto e macchina.
Sotto i portici si passa; pilastri e muri fermano.

Le vie pedonali che corrono accanto a una strada più bassa (per esempio sopra Via ai Monti) stanno fuori dalla carreggiata e hanno
il muro di sostegno fino al terreno. Il muro si vede soltanto: non ferma la moto.

**Vale per tutta la regione di Locarno, non solo per il centro**: l'appoggio delle ruote ora usa il pezzo di strada più vicino. Prima
poteva usare il pezzo accanto, e in salita le ruote stavano fino a mezzo metro sopra o sotto l'asfalto che si vedeva.

## Rifare e controllare

```
cd tools/geo
pip install -r requirements.txt
python3 passo10_locarno.py          # --di-nuovo per riscaricare tutto
cd ../..
node tools/anteprima_prova/prova_locarno.mjs
LOCARNO=0 node tools/anteprima_prova/prova_quote.mjs   # senza dettaglio: gli stessi numeri di main
node tools/anteprima_prova/prova_quote.mjs             # con il dettaglio
```

Servono i dati della regione `R_2696_1106` in `anteprima/dati`.

## Risultati

Prova `prova_locarno.mjs` (26 dicembre 2026), prima = stesso gioco senza dettaglio:

| Misura | Prima | Adesso |
|---|---|---|
| Quote delle strade a più di 0,5 m dal terreno vero | 12,4 % | 1,0 % |
| Il 95 % delle quote sta entro | 0,76 m | 0,24 m |
| Salti sotto le ruote oltre 14 cm nel perimetro | 2867 in 37,7 km | 25 in 44,2 km (comprese le vie pedonali) |
| Terreno che spunta da strade, piazze, marciapiedi | – | 0 punti su circa 38 000 |
| Strade a più di 300 m dal perimetro | – | invariate |

`prova_quote.mjs` su tutta la regione: scalini da 3 a 2, il peggiore da 2,31 m a 0,24 m. **La prova esce ancora con codice 1**, come su
`main`: i due scalini rimasti sono fuori Locarno (uno a circa 10 km a est, uno in Italia) e non sono stati toccati.

### Prestazioni

Misurate senza scheda video (SwiftShader, 4 core): gli FPS non rappresentano un PC vero, servono solo per il confronto con `main`.

| Misura | `main` | Adesso |
|---|---|---|
| Lavoro JavaScript per fotogramma (`tempi_cpu.mjs`, media) | 10,9 ms | 10,6 ms |
| Un disegno da Piazza Grande, 640 × 360 (mediana di 9) | 770 ms | 791 ms |
| Un disegno dal Lungolago | 608 ms | 620 ms |
| Un disegno verso Orselina | 667 ms | 581 ms |
| `benchmark.mjs`, centro storico: triangoli / chiamate | 4,11 M / 1402 | 4,03 M / 1242 |
| `benchmark.mjs`, lungolago: triangoli / chiamate | 4,44 M / 1440 | 4,30 M / 1502 |
| `benchmark.mjs`, centro storico: ms medi (12 fotogrammi) | 1094 | 1331 |
| `benchmark.mjs`, lungolago: ms medi (12 fotogrammi) | 910 | 1004 |
| Caricamento del gioco (`benchmark.mjs`) | 16,8 s | 17,8 s |

Una sola misura per versione, con molto rumore. Triangoli, chiamate e CPU sono alla pari; nel `benchmark.mjs` centro storico e lungolago
risultano più lenti (22 % e 10 %), mentre la misura mirata sugli stessi luoghi dà circa 2-3 %. **Da confermare su un PC vero.**

`prova_guida.mjs`: 0 urti su 6 percorsi, come su `main` (nel primo percorso la macchina resta ferma: succede anche su `main`).

![Piazza Grande dalla sella](screenshot/piazza_sella.jpg)
![Piazza Grande dal casco](screenshot/piazza_casco.jpg)
![Lungolago](screenshot/lungolago_sella.jpg)

## La stazione (0.17.1)

| Prima | Adesso |
|---|---|
| ![](screenshot/stazione_prima.jpg) | ![](screenshot/stazione_facciata.jpg) |

![](screenshot/stazione_binari.jpg)
![](screenshot/stazione_marciapiede.jpg)
![](screenshot/stazione_treno.jpg)

- `tools/geo/passo11_stazione.py` crea `anteprima/locarno/stazione.json`: superfici, sette binari lisciati, tettoie, portali e alberi.
  Le posizioni vengono da OpenStreetMap e dalla foto aerea SWISSIMAGE, le quote da swissALTI3D e swissSURFACE3D.
- `src/stazione.js`: superfici su cui si guida, urti e posizione dell'arredo. `src/stazione_disegno.js`: il modello (circa 140 mila triangoli).
- Facciate, cornici e colori sono ricavati a occhio da fotografie pubbliche, usate solo come riferimento e non distribuite.
- L'arredo minore, le auto e i treni in sosta sono plausibili, non rilevati. Al posto del marchio delle ferrovie c'è "GAS GAS GAS".
- Controllo: `node tools/anteprima_prova/prova_stazione.mjs` (pochi secondi).

## Limiti conosciuti

- **24 salti rimasti**, quasi tutti dove una via pedonale (nella realtà una scala o un muretto) tocca una strada più bassa. Il peggiore
  è di 0,82 m, vicino a Via Madonna delle Grazie.
- 21 edifici del perimetro sono ancora tolti perché il loro contorno finisce sull'asfalto.
- Barriere e siepi di OpenStreetMap si vedono ma non fermano la moto.
- La minimappa non disegna ancora le piazze pavimentate.
- FPS e memoria video **non misurati su una scheda video vera**.

## Rifiniture future

- Modelli fatti a mano: Castello Visconteo, Madonna del Sasso, Torre del Comune, imbarcadero.
- Colori veri delle facciate di Piazza Grande (da fotografie con licenza adatta).
- Scale vere al posto delle rampe nelle vie pedonali ripide.
