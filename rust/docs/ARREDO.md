# Arredo, stazione, gallerie

Tutto ciò che non è strada, casa, pianta o veicolo di chi gioca: semafori, segnali, panchine, bici, bar, la stazione di
Locarno, gallerie, ferrovie, funivie.

## Dove sta il codice

| File | Che cosa fa |
|---|---|
| `sg_forme/src/arredo/officina.rs` | Attrezzi: scatole smussate, torniti, tubi, lastre, gusci. `modo` = come lo shader tratta una superficie |
| `strada.rs`, `citta.rs`, `mezzi.rs` | I modelli (71), tre livelli di dettaglio ciascuno |
| `mod.rs` | Elenco dei modelli con distanze e ingombro, `Oggetto` (una copia), ciclo dei semafori |
| `tavola.rs` | Dove sta ogni figura nella tavola 2048 x 2048; il disegno è in `sg_grafica/src/tavola.rs` |
| `posti.rs`, `semafori.rs` | Dove si mettono gli oggetti |
| `stazione.rs` | La stazione, da `Regione::stazione` |
| `opere.rs` | Gallerie, portali, pile dei ponti, paravalanghe, muri, ferrovie, funivie, fili |
| `sg_mondo/src/arredo.rs` | Caricamento a tasselli, livelli, luci dei semafori, chiarore, abituarsi al buio delle gallerie |
| `sg_grafica/src/arredo.rs` | Materiali `Arredo`, `Lastra` (vetri), `Alone` (chiarore nella nebbia) |

## Regole

- Un oggetto locale sta in piedi su y = 0 e guarda verso -z, come un veicolo con angolo 0.
- Le copie condividono la geometria (`Mesh3d` uguale + stesso materiale): Bevy le raggruppa. Colore e fase di ogni copia
  stanno nel suo `MeshTag` (565 + 16 bit).
- `uv1.y` (parametro del `Pennello`): 0-9 = modo della superficie, +0.5 = colore della copia, >= 10 = si accende con i
  lampioni, negativo = luce già cotta in lux (gallerie).
- Mai in carreggiata, mai dentro un muro, sul marciapiede sempre dal lato della strada: la prova `locarno_in_ordine` lo
  controlla sui dati veri. Probabilità e passo degli oggetti lungo le strade: `posti::lungo`.
- I numeri del ciclo dei semafori stanno in `mod.rs` e in `shaders/arredo_ciclo.wesl`: vanno cambiati insieme. Così le
  lampade delle gallerie (`opere::PASSO_LAMPADE` e `strada.wesl`).
- Una figura nuova: una riga in `tavola.rs`, un ramo in `disegna` di `sg_grafica/src/tavola.rs`. Niente marchi veri.
- In galleria `Ambiente::al_coperto` va a 1: l'occhio si abitua, non piove, l'aria non è illuminata dal cielo.

## Guardare senza scheda video

- `cargo run --profile prova -p sg_forme --example arredo_mostra -- m.ppm Semaforo,Bici:1 35 14` disegna i modelli.
- `… --example arredo_opera -- uscite/loc/R_2696_1106.sgr o.ppm tavola.rgba 1190,205,-306 1238,208,-333` disegna un punto di
  vista con stazione, opere e oggetti (la tavola si salva con `SG_TAVOLA=file cargo test -p sg_grafica --lib tavola`).
- `… --example arredo_posti -- regione.sgr oggetti.json x z raggio` conta e scrive gli oggetti.
- `SG_CONTI=1 ./foto.sh …` scrive copie, geometrie diverse e triangoli dell'inquadratura.

## Che cosa è inventato

Nei dati ci sono semafori, segnali, strisce, panchine, cestini, fontane, 223 lampioni e la stazione. Il resto (bici,
bar, cassette, armadietti, cartelloni, i 6 lampioni del piazzale dei bus in `stazione::PIAZZALE`) è messo con regole
fisse, sempre uguale. Tavolini, chioschi e pensiline non hanno urti.

## Costo

Conti di `SG_CONTI` nella vista principale (le ombre non sono contate). Caso peggiore, il posteggio della stazione:
203 mila triangoli di oggetti e 144 mila di opere col profilo `ultra_portatile`, 292 e 156 mila con quello normale.
Di solito, in città, 8-36 mila di oggetti e 3-71 mila di opere. Il tempo sulla scheda video non è mai stato misurato.
