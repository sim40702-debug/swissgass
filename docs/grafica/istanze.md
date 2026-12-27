# Istanze: oggetti ripetuti, LOD, culling e dissolvenza

Area del subagent 1. File: `anteprima/src/grafica/istanze*.js` e i file del mondo che li usano.

## Come funziona

**Campo di istanze** (`istanze_campo.js`). Ogni tipo di oggetto è un "campo": tutte le copie della regione stanno in memoria
divise in celle e blocchi, e si disegnano con **una chiamata per forma**. Quando la telecamera si sposta di 6 m o gira di 7°,
si scelgono i blocchi vicini e dentro l'inquadratura e si copiano le loro matrici nell'`InstancedMesh`. Chi fa ombra entro
110 m resta sempre, anche fuori dall'inquadratura.

**LOD e dissolvenza.** Un campo ha uno o più livelli `{ forma, materiale, da, a, ombra }`. Ogni istanza calcola la sua distanza
nel vertex shader: fuori dal suo livello non arriva ai pixel. Ai limiti si dissolve a puntini (dithering), con schemi
complementari tra due livelli vicini. Con l'interruttore "Oggetti lontani" spento, o in Bassa, il taglio è netto e lo shader
non contiene il `discard`.

| Cosa | File | Disegno |
|---|---|---|
| Alberi | `alberi.js`, `istanze_alberi.js` | ricco (solo bosco) → normale → medio (una chiamata per specie) → sagoma da 25 triangoli (una chiamata per cella da 250 m, tutte le specie) |
| Erba | `erba.js` | un campo solo, celle da 20 m |
| Massi, ghiaioni, tronchi caduti | `istanze_natura.js` | 5 campi, celle da 80 m |
| Cartelli | `segnali.js`, `arredo.js` | un campo per tipo (pannello + retro), un campo solo per i pali |
| Lampioni, lampade, macchie di luce, semafori, panchine, cestini, pensiline | `dettagli.js`, `arredo.js`, `locarno_disegno.js` | un campo per tipo |
| Paletti, montanti dei ponti, tombini, caditoie | `strade.js` | un campo per tipo per tutta la regione (prima: uno per chilometro) |
| Righe, marciapiedi, banchine, ringhiere, guardrail | `strade.js` | restano pezzi da 1 km, ma con distanza massima e dissolvenza |
| Isole e cordoli delle rotonde | `strade.js` | uniti in 2 forme |
| Piloni e stazioni delle teleferiche | `trasporti.js` | un campo; funi unite per linea; cabine ferme oltre 3 km |
| Binari | `trasporti.js` | pezzi da 1–2 km con distanza massima |

## Distribuzione procedurale

Seme fisso per cella: stesso risultato a ogni avvio. Regole di `istanze_natura.js` e `alberi.js`:
- **densità** secondo pendenza, vicinanza a un torrente, bosco e quota;
- **distanza minima**: 2,3 m tra i tronchi; tra i massi la somma dei raggi;
- **zone vietate**: strade con margine, edifici, piazze, lago (funzioni già esistenti); binari, torrenti e stagni (`istanze_zone.js`);
  per i massi anche parchi, campi sportivi e quartieri abitati;
- **appoggio**: massi affondati rispetto al punto più basso sotto di loro, ghiaioni e tronchi inclinati come il pendio.

Alberi, massi e tronchi sono solo disegno: **non cambiano gli urti** (nemmeno prima gli alberi fermavano la moto). I massi
oltre 60 cm e i tronchi stanno ad almeno 4 m dal bordo dell'asfalto.

Alberi e natura si costruiscono a rate (al massimo circa 2 ms e 1 ms per fotogramma a 60 FPS). Dopo uno spostamento improvviso
gli alberi entro 300 m si fanno subito. Con `dt >= 0.5` (strumenti di misura) si costruisce tutto in una chiamata.

## Parametri (`PRESET` in `istanze.js`)

| Voce | Bassa | Media | Alta | Ultra | Effetto |
|---|---|---|---|---|---|
| `dissolvenza` | no | sì | sì | sì | sfumatura a puntini |
| `distanza` | 0,7 | 0,85 | 1 | 1,5 | moltiplica le distanze di cartelli, arredo, paletti, righe, marciapiedi |
| `alberi.ricco` | 0 | 30 | 50 | 80 | metri delle forme ricche del bosco |
| `alberi.vicino` | 45 | 75 | 110 | 160 | metri delle forme normali |
| `alberi.medio` | 170 | 260 | 350 | 500 | metri delle forme medie; oltre, sagome |
| `alberi.cespugli` | 110 | 170 | 230 | 320 | dove spariscono i cespugli |
| `alberi.ombreBosco` | no | no | sì | sì | ombre degli alberi del bosco |
| `erba.raggio`, `erba.densita` | 1 / 1 | 1,4 / 1,3 | 1,6 / 1,5 | 1,6 / 1,6 | moltiplicano i valori di `impostazioni.js` |
| `natura.raggio`, `natura.densita` | 0 / 0 | 170 / 0,7 | 260 / 1 | 380 / 1,3 | massi, ghiaioni, tronchi (0 = spenti) |

Raggio totale e densità dei boschi restano in `impostazioni.js` (`raggioAlberi`, `densitaAlberi`). Le distanze di base dei
singoli oggetti sono nelle costanti `VISTA` di `arredo.js` e `strade.js` e `VISTA_CARTELLI` di `segnali.js` (metri, preset Alta).

Per regolare: se servono meno triangoli, abbassare `alberi.vicino` e `alberi.medio`; se cartelli o righe spariscono troppo vicino,
alzare `distanza`.

## Avvertenze per chi modifica i materiali

- I materiali dei campi passano da `dissolvi()`, che si concatena a `onBeforeCompile`. **Non usare `material.clone()`**: three.js non
  copia `onBeforeCompile`. Modificare il materiale sul posto, prima della compilazione.
- `sagomeLontane()` (alberi lontani) va applicata per ultima: sostituisce `begin_vertex`.
- Negli alberi il blu della tinta contiene anche il codice della specie (`blu + 2 × codice`): lo decodifica `leggiTinta()`.
- Un materiale condiviso tra due campi ha una sola distanza: usarlo solo se la distanza è la stessa.
- Controllo: `window.__mrw.grafica.istanze.campi()` elenca ogni campo con copie totali e disegnate.
