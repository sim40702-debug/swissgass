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
| ricco | 30 m | 3 000 - 11 000 |
| medio | 78 m | 400 - 1 800 |
| semplice | 165 m | 75 - 330 |
| immagine | 1900 m, sempre più rade da 420 m | 2 |
| macchia (20 alberi insieme) | da 1180 a 7000 m | 2 |
| ombra | 130 m, forma propria con metà delle foglie | 50 - 170 |

Le distanze crescono con la misura della pianta e si spostano un poco da pianta a pianta. `QualitaVerde` le regola; per le prove
`SG_VERDE=dettaglio=0.7,erba=40,ombre=60 ./foto.sh …`, e `SG_CONTI=1` stampa i triangoli davvero disegnati.

**Erba**: una zolla per metro quadrato, fino a 240 fili veri. I fili sono in ordine d'importanza: con la distanza gli ultimi si accorciano
fino a zero e gli altri si allargano, così non c'è mai un cambio di livello che si veda. Il colore alla base è quello del terreno
(`colore_prato` ripete i conti di `materia_suolo`), e l'erba manca dove il terreno mostra roccia, terra nuda o foglie: il processore legge
lo stesso rumore degli shader (`comune::rumore_qui`). **Se cambia `materia_suolo` vanno cambiati anche `colore_prato` e `verde_posti::erba`.**

**Stagioni**: dal giorno dell'anno (`verde::stagione`): tinte d'autunno per specie, foglie che cadono, verde chiaro di primavera.
