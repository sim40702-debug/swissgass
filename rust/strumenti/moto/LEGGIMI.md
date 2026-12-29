# Moto, auto e pilota: come si creano

Tutto nasce da questi script: niente modelli o texture presi da fuori. Dalla cartella `rust/`:

```
blender -b -t 2 -P strumenti/moto/crea.py                       # moto + pilota
blender -b -t 2 -P strumenti/moto/crea.py -- --solo moto        # solo la moto
blender -b -t 2 -P strumenti/moto/crea.py -- --solo pilota      # solo il pilota
blender -b -t 2 -P strumenti/moto/crea.py -- --solo pilota --integrale    # pilota con il casco da strada
blender -b -t 2 -P strumenti/moto/anteprima.py -- risorse/moto /tmp davanti,casco 32 0 "" 600x400
```

Serve Blender 4.0 e, nel Python che usa Blender, numpy, scipy e Pillow
(su Ubuntu: `apt install blender python3-numpy python3-scipy python3-pil fonts-inter`).
Senza il carattere Inter le scritte usano DejaVu e cambiano un po' aspetto.
Ci vogliono circa 6 minuti a macchina libera. Rifacendolo, forme, nomi, perni e misure sono gli stessi; il file puo' cambiare di
pochi vertici (la riduzione dei triangoli di Blender non e' identica al bit), senza differenze visibili.

Gli altri veicoli (stessi attrezzi, uno alla volta, 2-4 minuti ciascuno):

```
blender -b -t 2 -P strumenti/moto/crea_veicolo.py -- --veicolo naked890            # finito: 3 livelli, ombre cotte, json
blender -b -t 2 -P strumenti/moto/crea_veicolo.py -- --veicolo naked890 --veloce --fuori /tmp/prova    # prova: solo livello 0
blender -b -t 2 -P strumenti/moto/anteprima.py -- risorse/moto /tmp tre,lato_d 32 0 "" 900x600 --veicolo naked890 [--senza-pilota]
python3 strumenti/moto/controlla.py                                                # struttura, triangoli, misure contro scheda.rs
blender -b -t 2 -P strumenti/moto/verso.py -- risorse/moto/naked890.glb /tmp/verso.jpg   # facce rovesciate in rosso
```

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
| `crea_veicolo.py` | crea uno degli altri veicoli e il suo json; `misure.py` contiene le misure di tutti (tabella `ALTRI`) |
| `pelle.py` | carrozzerie: una forma continua (funzione) e i pannelli ritagliati sopra, con fughe, bordi, zone di colore, scritte |
| `corpi.py` | parafanghi, fari, selle, incavi delle luci, viti sulle carene |
| `avantreno.py` | ruote in lega, forcelle, piastre, manubri, specchi, strumenti |
| `meccanica.py` | motori in linea a 2 e 4 cilindri, scarichi, forcelloni, radiatori, pedane, portatarga |
| `naked.py`, `strada.py`, `sport.py`, `scooter.py` | le quattro stradali |
| `fuoristrada.py`, `sm690.py`, `enduro.py` | le due che usano telaio e motore della SM 450 |
| `drift_forma.py`, `drift.py`, `drift_interni.py` | la Drift GT: forma, pannelli e meccanica, interni |
| `posa.py` | mette il pilota esistente su ogni veicolo |
| `controlla.py`, `verso.py` | controlli |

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

## Gli otto veicoli

Sono quelli di `anteprima/src/moto_modelli.js` e di `scheda.rs`: SM 450, SM 690, Strada 700, Naked 890, Sport 1000 RR, Enduro 450,
Scooter 125 in `risorse/moto/`, Drift GT in `risorse/auto/`. Passo, raggi, carreggiata e posto del pilota sono quelli della scheda.

Nodi delle moto: gli stessi della SM 450, piu' i pezzi che si possono togliere o cambiare: `silenziatore`, `portatarga`, `specchi`, `paramani`,
`cupolino` (vedi `garage.pezzi_staccabili` nel json). Lo scooter non ha `catena`, e la sua marmitta e' figlia di `forcellone` perche' si muove col motore.

Nodi dell'auto:

```
auto
├─ corpo
│  ├─ cristalli, interni, alettone, silenziatore
│  ├─ cofano              perno sul bordo dietro (gira attorno al suo X)
│  ├─ porta_s, porta_d    perno sul bordo davanti (girano attorno al loro Y)
│  ├─ fari, stop, retromarcia, frecce, targa
│  └─ volante             gira attorno al suo Y (gia' inclinato)
├─ sterzo_as ─ ruota_as   lo sterzo gira attorno a Y, la ruota attorno a X (a = davanti, p = dietro, s = sinistra, d = destra)
├─ sterzo_ad ─ ruota_ad
├─ mozzo_ps ─ ruota_ps    mozzo: pinza del freno, segue la sospensione ma non gira
└─ mozzo_pd ─ ruota_pd
```

Immagini di controllo: `docs/immagini/moto/veicoli_moto.jpg` e `veicoli_auto.jpg`.

Le ruote di destra riusano la mesh di quelle di sinistra (la mesh e' girata di mezzo giro dentro il nodo: il nodo della ruota resta dritto).

## Pilota sugli altri veicoli

In ogni json `pilota.ossa` ha la posa gia' pronta (stesso formato e stesse lunghezze di `sm450.json`): mani sulle manopole o sul volante, piedi sulle pedane,
sulla pedana piatta (scooter) o sui pedali (auto). Il gioco la puo' usare al posto della posa di riposo di `pilota.glb`.

## Garage

Nella 0.18.0 il garage fa scegliere **solo il veicolo**: non ci sono varianti di colore, ruote o scarico. I file sono comunque pronti: nel json `garage.colori`
dice quali materiali corrispondono alle voci `telaio`, `carena`, `grafica`, `sella` di `moto_modelli.js` (sono tinte piene: basta cambiare il colore di base),
e `garage.pezzi_staccabili` quali nodi si possono nascondere o sostituire. Le scritte sono lettere vere, non immagini.

Materiali in piu' da pilotare: `luce_retromarcia`, `luce_giorno`, `luce_targa`. Trasparenti (`alphaMode: BLEND`): `vetro_faro`, `plexiglass`, `vetro`.

## Avvertenze

- **`sm450.glb` ha ancora facce rovesciate** (forcellone, coda, parafango, paramani, parasteli: circa il 14% di cio' che si vede, vedi `verso.py`). L'errore era negli
  attrezzi (`scatola`, `guscio`, `lofto` di `forme.py`) ed e' corretto: per averla giusta basta rifarla con `crea.py -- --solo moto` (provato in una cartella a parte: si scende allo 0,3%). Il file non e' stato toccato.
- In `verso.py` sulla Drift GT resta circa l'1% di rosso: sono i rivestimenti interni dell'abitacolo visti da fuori attraverso i vetri, che guardano dentro apposta.
- Livello 2: le aperture delle carrozzerie diventano macchie piatte; quelle dei fari usano `luce_anteriore`, cosi' i fari si vedono accesi da lontano.
- Le gomme della Drift GT non hanno scanalature lungo il giro, solo intagli a freccia. Il motore non c'e' sotto il cofano (si vede un fondo nero).

