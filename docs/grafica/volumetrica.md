# Luce volumetrica: foschia, raggi, ombre nell'aria (subagent 5)

Interruttore: Impostazioni > Effetti grafici > "Raggi di luce e foschia" (`volumetrica`). In Bassa è spenta: resta la nebbia di scena di sempre.
Prova automatica: `node tools/grafica/prova_volumetrica.mjs <cartella> [media|alta|ultra]`.

| File | Cosa fa |
|---|---|
| `grafica/volumetrica.js` | preset, passaggi, uniformi, gallerie, lampioni vicini |
| `grafica/volumetrica_glsl.js` | i programmi: raccolta, storia, sole visto, composizione |
| `grafica/volumetrica_terra.js` | mappa dei monti: fin dove il sole è coperto e quota del fondovalle |
| `ambiente.js` | `ambiente.aria`: densità per ora e meteo (`aggiornaAria`), inizio della nebbia di scena |
| `precipitazioni.js` | pioggia e neve scrivono la profondità (così la foschia le tratta alla loro distanza) |

## Come funziona

Lavora in HDR lineare, dopo la scena e prima del bagliore.

1. **Raccolta** (a risoluzione ridotta). Per ogni punto percorre il raggio di vista: metà abbondante dei passi vicino, dove arriva la mappa
   delle ombre, gli altri fino al cielo con passo crescente. Lo **spessore** della foschia è l'integrale esatto di ogni tratto: niente rumore e
   niente fasce. Solo **sole o ombra** si campiona a caso (rumore a gradiente interlacciato, diverso a ogni fotogramma).
2. **Storia**. Media 3 x 3 dei punti alla stessa distanza, poi i fotogrammi precedenti riproiettati. La storia si butta dove la distanza non torna
   (punto appena scoperto) e si limita ai valori del vicinato; conta meno quanto più ci si sposta. Solo la luce ha una storia: lo spessore è sempre quello di adesso.
3. **Composizione** (nel passaggio di `postprocesso.js`). Ingrandimento con i 4 punti vicini pesati sulla distanza.
   Cose sottili (pali, fili): se nessuno dei 4 è alla loro distanza lo spessore si ricava dalla densità attorno alla telecamera.

**Dove il sole non arriva.** Vicino si legge la mappa delle ombre del sole (stessa matrice dell'ultimo disegno, sfumata al bordo, seguendo
`shadow.intensity`). Oltre conta la **mappa dei monti**: 256 x 256 punti su tutta la regione con la quota sotto la quale il sole è coperto.
Si rifà solo quando il sole si sposta di un terzo di grado. Edifici oltre la mappa delle ombre: l'aria è considerata illuminata.

**Una nebbia sola.** Con l'effetto acceso la nebbia di scena comincia al 42% della visibilità invece che al 18% (`NEBBIA_VICINA`) e finisce dove finiva;
la parte vicina la fa la foschia, con lo stesso colore (`ambiente.colore.nebbia`). Con nebbia, pioggia e neve anche il cielo si vela,
così i monti cancellati dalla nebbia di scena non si stagliano più contro un cielo chiaro.

**Raggi.** Fisicamente sarebbero quasi invisibili contro la foschia lontana, tutta al sole: vicino la luce pesa di più (`RAGGI`) e la parte illuminata
di un cammino mezzo in ombra brilla (`BRILLIO`). Tutto al sole o tutto in ombra: nessuna aggiunta.

**Riverbero del sole.** Come prima, ma moltiplicato per la parte del disco che si vede davvero (24 letture della profondità, un punto solo): dietro muri e monti sparisce.

**Gallerie.** Telecamera nel tubo: la foschia conta solo oltre l'apertura che si ha davanti, con una dissolvenza di 0,6 s. In profondità
(`gallerie.profondo`) non si fa nessun passaggio.

**Lampioni.** Di notte i più vicini hanno il cono di luce nella foschia, con la formula esatta della lampada puntiforme. Si vede solo se c'è foschia.

## Preset

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| risoluzione | spenta | 1/4 | 1/2 | 1/2 |
| righe al massimo | - | 270 | 540 | 1080 |
| passi vicini + lontani | - | 5 + 4 | 10 + 6 | 16 + 8 |
| lampioni con il cono | - | 0 | 4 | 6 |

Il numero di passi è nel programma: si ricompila solo cambiando qualità dal menu. Ora, meteo e interruttore cambiano solo numeri.
Memoria: 24 byte per punto della versione ridotta (12,5 MB in Alta con 540 righe, al massimo) più 0,8 MB della mappa dei monti.

## Come si regola

In `ambiente.js`:

| Voce | Valore | Effetto |
|---|---|---|
| `BRUMA[meteo].bruma` | 0,00025 - 0,0045 | densità in basso (1/m). 0,001 = a 1 km resta il 37% |
| `BRUMA[meteo].alta` | 35 - 80 m | in quanti metri si dirada sopra il fondovalle o il lago |
| `BRUMA_MATTINO` | 0,0022 | in più col sole basso e cielo aperto; la sera la metà. **È quella che fa vedere i raggi** |
| `VELO` | 0,45 | velo generale: a "visibilità" metri passa il 64%. Più alto = lontano più pallido |
| `ALTEZZA_VELO` | 500 m | in quanto si dirada il velo salendo dal lago |
| `aria.ombra` | 0,5 - 1 | quanto resta chiara la foschia senza sole |

In `volumetrica.js`:

| Voce | Valore | Effetto |
|---|---|---|
| `DIFFUSIONE` | 0,05 | luce del sole nella foschia, soprattutto guardando verso il sole |
| `RAGGI` | 5 | contrasto tra luce e ombra nelle vicinanze (1 = fisico) |
| `BRILLIO` | 6 | luminosità dei raggi tra chiome e case (0 = spenta) |
| `NEBBIA_VICINA` | 0,42 | inizio della nebbia di scena. Se si abbassa va abbassato anche `VELO`, se no la nebbia raddoppia |
| `PRESET.storia` | 0,12 - 0,15 | peso del fotogramma nuovo: più basso = più liscio e più pigro |

## Per chi modifica gli altri file

- Il colore della foschia è `ambiente.colore.nebbia` e quello della luce è `sole.color x sole.intensity`: cambiando quelli segue da sola.
- Una trasparenza che non scrive la profondità (fumo, vetri) prende la foschia di quello che ha dietro. Davanti al cielo con la nebbia si nota.
- Le superfici non sono in ombra dietro i monti (la mappa delle ombre copre 55 m): lo è solo l'aria.

## Misure

960 x 540, grafica software, effetto acceso e spento alternati fotogramma per fotogramma nella stessa pagina (mediana di 30 coppie):

| | Media | Alta |
|---|---|---|
| `lampioni_notte` | 1254 -> 1273 ms (+1,5%) | 1564 -> 1617 ms (+3,4%) |
| `panorama` | 1564 -> 1583 ms (+1,2%) | 1918 -> 1963 ms (+2,3%) |
| `valle_nebbia` | 759 -> 760 ms (+0,1%) | 1112 -> 1161 ms (+4,4%) |

Disegni: +2 (+3 col sole davanti). Triangoli: uguali. Bassa: stessi disegni, triangoli e memoria di prima.
