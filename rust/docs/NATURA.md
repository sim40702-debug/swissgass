# Natura: alberi, sottobosco, erba

## Chi fa che cosa

| Dove | Che cosa |
|---|---|
| `sg_forme/src/piante` | le forme: scheletro dei rami, foglie, palme, conifere, erba, felci, sassi (senza Bevy, con prove) |
| `strumenti/sg_natura` | disegna foglie e rametti, fotografa le piante da 32 punti di vista, scrive `risorse/natura.sgn` (BC7) |
| `sg_mondo/src/verde_posti.rs` | dove cresce ogni pianta |
| `sg_mondo/src/verde.rs` | quali pezzi servono attorno a chi gioca, in secondo piano |
| `sg_grafica/src/verde.rs` | tamponi, scarto, disegni |
| `shaders/verde.wesl`, `fogliame_prima.wesl`, `fogliame.wesl`, `scarta.wesl` | posizione e vento, profondità e ombre, colore, scelta pianta per pianta |

## Le piante

- **Latifoglie**: masse di foglie sparse in una sagoma tipica della specie, rami che crescono verso quelle masse (colonizzazione dello
  spazio), spessori con la regola dei tubi, foglie solo sui rami sottili. Castagno, faggio, betulla, tiglio, platano potato e alto,
  robinia, nocciolo, alberello, alloro, oleandro, siepe, rovo.
- **Conifere**: tronco dritto e palchi di rami; nell'abete metà dei rametti pende. Abete rosso, larice, cipresso.
- **Palme**: cinese (ventagli) e delle Canarie (penne).
- **Foglie**: carte con un rametto disegnato foglia per foglia, a misura vera (castagno 17 cm, faggio 8, betulla 5, platano 17).
  I livelli lontani usano la "fronda": un ramo intero di 1,5-1,8 m, con le foglie della stessa misura.
- **Luce**: le normali seguono il volume della chioma; il buio interno è calcolato sulla massa di foglie quando la pianta si costruisce.

Cambiare una specie: `ritratto` in `latifoglie.rs`. Se cambia la forma di un albero: alzare `VERSIONE_PIANTE` e rifare il file:

```
cargo run --release -p sg_natura -- prova uscite/piante castagno     # fogli di prova con i tre livelli
cargo run --release -p sg_natura -- carte uscite/carte               # le carte con le foglie
cargo run --release -p sg_natura -- crea risorse/natura.sgn          # circa un minuto
```

## Il disegno

Una pianta sono 16 byte sulla scheda video. Il processore tocca solo blocchi da 64 piante: li scrive quando un pezzo di mondo arriva e
a ogni fotogramma scarta quelli fuori dall'inquadratura. Tutto il resto lo fa `scarta.wesl`: livello, dissolvenza, liste dei disegni.
La passata di profondità prova la trasparenza; quella del colore lavora con "profondità uguale", quindi ogni punto dello schermo si
illumina **una volta sola**, senza ridisegni.

| Livello | Fin dove (albero di 14 m) | Triangoli per albero |
|---|---|---|
| ricco | 29 m | 3 000 - 11 700 |
| medio | 64 m | 600 - 2 300 |
| semplice | 122 m | 180 - 640 |
| immagine | 1900 m, sempre più rade da 250 m | 2 |
| macchia (20 alberi insieme) | da 1180 a 10 500 m | 2 |
| ombra vicina / lontana | 110 m, forme proprie | 60 - 200 |

Le distanze crescono con la misura della pianta e si spostano un poco da pianta a pianta. `QualitaVerde` le regola e segue
`Regole` (`erba`, `alberi`, `ombre_lontane`). Dalla terza cascata le ombre sono rombi pieni: niente immagini da leggere.
Le carte sono tagliate sul disegno (`Rametto::sagoma`): se cambiano i rametti, ricopiare i numeri stampati da `sg_natura carte`.

Per le prove: `SG_VERDE=dettaglio=0.7,erba=40,ombre=60 ./foto.sh …` cambia i valori; `SG_CONTI=1` rilegge dalla scheda i triangoli e i
**punti** davvero elaborati (con `SG_CONTI` la diagnosi dei tempi è spenta: usano gli stessi contatori).

## Misure

Profilo Ultra portatile, senza foschia, 28 dicembre 2026. Punti a 640x360 con scala 0,67 (430x240 interni); quelli delle ombre non
dipendono dallo schermo. Il tempo su una grafica Intel **non è misurato**: qui il disegno lo fa il processore.

Le altre righe sono di prima degli ultimi ritocchi (chiome porose, distanze 29/64/122 m, erba dei parchi). A metà dei ritocchi
`bosco_orselina` a 1280x720 dava 640 000 triangoli e 9,5 milioni di punti nelle ombre; poi le distanze sono state accorciate e non è
stata rimisurata.

| Scena | Triangoli in vista | Triangoli nelle ombre | Punti provati / colorati | Punti nelle ombre |
|---|---|---|---|---|
| bosco_orselina (la più pesante) | 587 000 | 217 000 | 109 000 / 47 000 | 11,6 milioni |
| diga_verzasca | 397 000 | 96 000 | 114 000 / 51 000 | 3,0 milioni |
| valle_neve | 372 000 | 42 000 | 96 000 / 39 000 | 0,5 milioni |
| lampioni_notte | 239 000 | 14 000 | 6 000 / 4 000 | 1,9 milioni |
| viale_vicino (rimisurata alla fine, 960x540) | 283 000 | 6 000 | 90 000 / 54 000 | 0,4 milioni |
| riva_giorno | 148 000 | 12 000 | 23 000 / 13 000 | 1,3 milioni |

Nella vista ogni punto coperto dal verde si prova in media due volte e si illumina una. **Il costo maggiore sono le prime due cascate
d'ombra nel bosco fitto**: se serve togliere, si comincia da lì (`ombre_lato`, o `CASCATA_PIENA` a 1).

Memoria della scheda: immagini 32 MB, forme 17 MB, piante 16 MB. Preparare le piante di un tassello di bosco costa 130-270 ms in secondo
piano, una cella d'erba circa 5 ms.

**Erba**: una zolla per metro quadrato, fino a 340 fili veri. I fili sono in ordine d'importanza: con la distanza gli ultimi si accorciano
fino a zero e gli altri si allargano, così non c'è mai un cambio di livello che si veda. Il colore alla base è quello del terreno
(`colore_prato` ripete i conti di `materia_suolo`), e l'erba manca dove il terreno mostra roccia, terra nuda o foglie: il processore legge
lo stesso rumore degli shader (`comune::rumore_qui`). **Se cambia `materia_suolo` vanno cambiati anche `colore_prato` e `verde_posti::erba`.**

**Riva**: `verde_posti::riva` cerca dove il terreno incontra davvero l'acqua (non il contorno dei dati, che dista anche qualche metro) e
mette massi sulle sponde ripide; canneti dove non ci sono case.

**Controllo dei posti**: `cargo run -p sg_mondo --profile prova --example verde -- uscite/loc X Z` conta le piante in strada o in casa.
Nei sei posti provati sono zero; le macchie lontane non si controllano (cominciano oltre 1,1 km). L'acqua si evita ma non è contata.

**Stagioni**: dal giorno dell'anno (`verde::stagione`): tinte d'autunno per specie, foglie che cadono, verde chiaro di primavera.

**Prato senza macchie e senza linee**: tra i fili la terra verde non diventa mai nera (`prato` in `luce.wesl` mette un minimo
all'occlusione e all'ombra di contatto prese dallo schermo; muri e asfalto non cambiano). Tra prato rasato e prato da sfalcio
si passa in una ventina di metri (`cura` in `verde_posti.rs`: media di nove punti attorno, altezze di mezzo).

## Limiti

- Autunno, inverno spoglio e primavera sono calcolati ma mai guardati in foto (le inquadrature sono tutte ad agosto). Da lontano un albero
  spoglio resta una chioma grigio bruna: le immagini sono fatte con le foglie.
- Gli alberi lontani e le macchie non fanno ombra propria: la fa la mappa a 2 m del terreno.
- Il passaggio tra i livelli è una dissolvenza a puntini sciolta dall'upscaling: provata solo da fermo, non guidando.
- I tronchi non fermano la moto: gli alberi non sono ancora nella fisica.
