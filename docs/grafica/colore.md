# Colore: esposizione, tone mapping, look (subagent 6)

Interruttori: Impostazioni > Effetti grafici > "Correzione colore", "Vignettatura", "Grana".
Prova automatica: `node tools/grafica/prova_colore.mjs <cartella> [alta|bassa|media|ultra]`.

| File | Cosa fa |
|---|---|
| `grafica/colore.js` | gli shader del passaggio finale (esposizione, tone mapping, grading, grana) e le uniformi |
| `grafica/colore_look.js` | **la tabella `LOOK`** e i pesi delle varianti: solo numeri |
| `ambiente.js`, tabella `PUNTI` | luci, cielo che si vede, nebbia ed esposizione per altezza del sole. Vale per **tutti** i preset |

Regola: ciò che deve cambiare anche in Bassa si regola in `PUNTI`; `LOOK` è la rifinitura di Media, Alta e Ultra.

## Come funziona

1. **Esposizione** = quella di `ambiente.js` x `LOOK.espo` x bilanciamento del bianco. Le ombre profonde si alzano con un guadagno
   sulla luminanza (`ombre`), che sparisce nei mezzitoni.
2. **Tone mapping**: la curva ACES di three.js, con due correzioni.
   - Tolta la costante che portava a zero tutto quello che sta sotto 0,0033: i neri della notte tengono il dettaglio.
   - Luci colorate forti (semafori, fanalini, insegne): la curva si applica al canale più forte e gli altri seguono in proporzione.
     Con ACES il rosso diventava arancione. Vale solo per colori pieni **e** luminosi: erba, muri e cielo restano ACES.
3. **Grading**: curva a S attorno al grigio medio, saturazione (i colori già pieni non si caricano), tinta di ombre e luci, vignettatura.
4. **Finitura** (dopo sRGB): mezzo livello di rumore contro le fasce (sempre) e grana.

**Perché ancora ACES.** Bassa usa quello di three.js e il gioco deve avere lo stesso aspetto in ogni preset; bagliore ed emissive sono tarati
su quella curva. AgX e la curva neutra di Khronos avrebbero chiesto di rifare tutte le tarature per risolvere solo le tinte sature.

**Perché niente LUT.** Il look è fatto di curve e tinte dolci: poche operazioni, nessuna memoria, nessuna fascia da quantizzazione, e le
varianti si mescolano numero per numero.

**Niente esposizione automatica.** L'esposizione dipende da ora e galleria, quindi non può pompare.

## Varianti

`giorno` è la base. Sopra si sfumano, in quest'ordine, `tramonto`, `notte`, `brutto` (meteo), `galleria`.

| Variante | Peso |
|---|---|
| tramonto | sole da 24 a 7 gradi |
| notte | sole da 2 a -7 gradi |
| brutto | `mix.grigio` da 0,05 a 0,75 (di notte conta un quarto); il meteo sfuma già nel tempo in `ambiente.js` |
| galleria | distanza dall'uscita, da 6 a 80 m (`GALLERIA`), più una dissolvenza di 0,7 s |

La galleria segue la **distanza**, non il fatto di essere dentro: sotto il portale il peso è zero da tutti e due i lati, quindi non c'è stacco.
In Bassa la catena è spenta: della variante galleria resta la sola esposizione, moltiplicata su `toneMappingExposure`.

| Voce di `LOOK` | Effetto |
|---|---|
| `espo` | luce generale (1 = come Bassa) |
| `bianco` | rosso, verde, blu. Verde sotto 1 toglie l'oliva alle facciate crema |
| `ombre` | 0,45 = +45% nel nero |
| `contrasto` | 0,25 di giorno; sopra 0,4 i neri si chiudono |
| `satura` | 1 = invariata |
| `scure`, `chiare` | tinte; restare entro il 5% (la notte arriva al 6%) |
| `grana` | livelli su 255. Massima nei grigi scuri, zero nel nero e nel bianco |

In `colore.js`: `VIGNETTA` 0,4 (angoli -20% di luce, circa -8% a schermo) e `PRESET` (in Media la grana vale 0,8).

## Cielo e luci (`PUNTI` in `ambiente.js`)

| Voce | Cosa regola |
|---|---|
| `espo` | esposizione di tutti i preset. Di giorno 0,86 (era 1,0): prati, muri e strada erano slavati |
| `nebbia` | foschia e monti lontani. Al tramonto dorata, non rosa |
| `volta` | moltiplica il cielo disegnato. `Sky` di giorno è così chiaro che a schermo era bianco |
| `buio` | blu della notte, sommato |
| `caldo` | doratura attorno al sole basso |
| `orlo` | chiarore del crepuscolo all'orizzonte. `Sky` si spegne a -2,3 gradi: senza, i monti erano più chiari del cielo |

Col brutto tempo il cielo si ingrigisce da solo (`uSpento`, 0,75 x `grigio`).

`volta`, `buio`, `caldo` e `orlo` toccano solo il cielo che **si vede** (e i riflessi planari): la luce indiretta ha il suo cielo in
`pbr_ambiente.js`, quindi le facciate non cambiano.

Attorno a -3 gradi la luce passa dal sole alla luna cambiando direzione: l'intensità scende a zero e risale, così il cambio non si vede.
La luna, come le stelle, sta sul fondo della profondità: i monti la coprono.

## Ricette

- Immagine troppo chiara o scura in **tutti** i preset: `espo` in `PUNTI`. Solo con la catena: `LOOK.*.espo`.
- Galleria: `LOOK.galleria.espo` (0,58) e `contrasto`.
- Cielo troppo carico: alzare i tre numeri di `volta` insieme.
- Notte più buia: abbassare `LOOK.notte.ombre` prima di toccare le luci.

## Misure

Prima (`49bf014`) e dopo alternati fotogramma per fotogramma nella stessa pagina, Alta, 640 x 360, grafica software, mediane:

| | `piazza_giorno` | `panorama` |
|---|---|---|
| fotogramma intero | 944 -> 947 ms (+0,3%) | 1387 -> 1399 ms (+0,8%) |
| solo il passaggio finale | 10,1 -> 11,4 ms | 10,1 -> 11,5 ms |

Nessun passaggio, bersaglio o texture in più: disegni e triangoli della piazza sono identici (Alta 802 / 3324k, Bassa 299 / 1556k).
Programmi stabili cambiando ora, meteo e interruttori: 251 in Alta, 123 in Bassa.
