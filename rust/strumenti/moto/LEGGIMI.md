# SM 450 e pilota: come si creano

Tutto nasce da questi script: niente modelli o texture presi da fuori. Dalla cartella `rust/`:

```
blender -b -t 2 -P strumenti/moto/crea.py                       # moto + pilota
blender -b -t 2 -P strumenti/moto/crea.py -- --solo moto        # solo la moto
blender -b -t 2 -P strumenti/moto/crea.py -- --solo pilota      # solo il pilota
blender -b -t 2 -P strumenti/moto/anteprima.py -- risorse/moto /tmp davanti,casco 32 0 "" 600x400
```

Serve Blender 4.0 e, nel Python che usa Blender, numpy, scipy e Pillow
(su Ubuntu: `apt install blender python3-numpy python3-scipy python3-pil fonts-inter`).
Senza il carattere Inter le scritte usano DejaVu e cambiano un po' aspetto.
Ci vogliono circa 6 minuti a macchina libera. Rifacendolo, forme, nomi, perni e misure sono gli stessi; il file puo' cambiare di
pochi vertici (la riduzione dei triangoli di Blender non e' identica al bit), senza differenze visibili.

Escono in `risorse/moto/`: `sm450.glb`, `pilota.glb`, `sm450.json` (misure, perni, punti utili, ossa, triangoli).

## File

| File | Cosa fa |
|---|---|
| `misure.py` | passo, raggi, perni, contatti del pilota (presi dalla SM 450 di `tools/moto/crea_moto_450.py`) |
| `forme.py` | attrezzi: tornio, tubi, lastre forate, pannelli di plastica, superfici |
| `sdf.py` | forme "fuse" (carter, pinze, casco, corpo) e riduzione dei triangoli |
| `ciclistica.py` | gomme, cerchi, dischi, catena, forcellone, forcella, manubrio, faro |
| `motore.py` | telaio, motore, radiatori, scarichi, pedane |
| `carene.py` | plastiche, serbatoio, sella, coda, targa |
| `pilota.py`, `foglio.py` | corpo, tuta, guanti, stivali, casco, scheletro, atlante cotto |
| `grafica.py` | adesivi, targa, strumento, grane ripetibili |
| `finitura.py`, `glb.py` | normali, ombra nei vertici, scrittura del file |

## Assi e nodi

Metri, **+Y su, -Z avanti, +X destra**, origine a terra a meta' del passo, uguale per moto e pilota.

```
moto
├─ telaio
├─ forcellone            gira attorno al suo X
│  ├─ catena             ferma
│  └─ ruota_dietro       gira attorno al suo X
└─ sterzo                gira attorno al suo Y (gia' inclinato di 26 gradi)
   └─ forcella_bassa     scorre lungo il suo Y (corsa 0,20 m)
      └─ ruota_davanti   gira attorno al suo X
```

I nodi con il perno non hanno mesh. Le mesh sono i figli `<nodo>_lod0`, `_lod1`, `_lod2`: se ne mostra uno solo alla volta
(distanze consigliate in `sm450.json`). Lo stesso vale per `pilota_lod0/1/2`, che usano tutti lo stesso scheletro.

## Scheletro

`bacino` → `colonna_1` → `colonna_2` → `colonna_3` → `collo` → `testa`; da `colonna_3`: `clavicola` → `braccio` → `avambraccio` → `mano`;
da `bacino`: `coscia` → `stinco` → `piede` → `punta`. In fondo al nome `_s` = sinistra, `_d` = destra.

Assi di ogni osso: **Y** verso l'osso figlio, **X** = cerniera (rotazione positiva = piega di piu'; per busto e testa = in avanti), **Z** = X × Y.
Per la cinematica inversa: braccio 0,295 m, avambraccio 0,262, coscia 0,445, stinco 0,442. Le dita non hanno ossa: la mano e' chiusa sulla manopola.

## Materiali

- Il colore dei vertici va moltiplicato per il colore del materiale (Bevy lo fa da solo): contiene l'ombra nelle fessure e i colori del calore sullo scarico.
  L'alfa e' l'ombra pura: i materiali sono opachi, quindi non da' trasparenza. Solo `vetro_faro` e' trasparente.
- Da pilotare dal gioco: `luce_anteriore`, `luce_stop`, `freccia`, `display` (coordinate 0-1 su tutto lo schermo).
- `vernice_grafica` e `targa` usano l'atlante degli adesivi; `plastica_nera`, `alluminio_fuso`, `sella` una grana ripetibile;
  `pelle_tuta`, `guanti`, `stivali`, `casco` l'atlante cotto del pilota (colore, normale, ORM).
- Marchi e nomi (MRW, GASS, AuraPostale) sono inventati. La targa `TI 0450` ha lo zero davanti apposta, per non essere quella di qualcuno.
