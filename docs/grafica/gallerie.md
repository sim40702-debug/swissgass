# Gallerie: niente mondo esterno quando non si vede

File: `anteprima/src/grafica/gallerie.js`. Interruttore: Impostazioni > Effetti grafici > "In galleria non si disegna il
mondo esterno" (`gallerie` in `effetti.js`, acceso di serie, vale per tutti i livelli di qualità).
Prova automatica: `node tools/grafica/prova_gallerie.mjs <cartella> [qualita]`.

## Come funziona

**Gruppi.** `gioco.js` divide la scena in tre gruppi e li passa ai moduli al posto di `scena`:

| Gruppo | Contenuto |
|---|---|
| `esterno` | terreno, lago, cielo, stelle, luna, nuvole, montagne, acqua, edifici, città lontane, Locarno e stazione, dighe, trasporti, segnaletica e arredo, erba, alberi, istanze sparse |
| `strade` | tutto quello che crea `strade.js` |
| `opere` | tubi, portali, cornici, lampade, piloni, paravalanghe (`opere.js`) |

Sulla scena vera restano luci, moto e pilota, segni delle gomme, particelle, pioggia e neve. In profondità i tre gruppi si
spengono e si accende `interno-gallerie`: copie delle sole parti dentro la galleria in cui ci si trova (tubo, portali,
lampade, asfalto e righe), con gli stessi materiali. L'immagine è la stessa e non si compila nessun programma.
Le copie dell'asfalto si fanno quando nasce il pezzo di strada (prima che `memoria.js` liberi i numeri), al massimo 2 ms per
fotogramma; finché non sono pronte restano accese le strade vere: non c'è mai un buco sotto la moto.

**Quando si spegne.** Conta la telecamera, non la moto. L'esterno resta acceso se vale una di queste:
- la telecamera non è dentro un tubo (sezione vera della galleria, dal primo punto coperto di roccia, come in `opere.js`);
- c'è un'apertura inquadrata, a meno di `vista` metri lungo la strada, e la curva non la copre (calcolato una volta sola
  per ogni punto: esiste un raggio dal punto all'apertura che non tocca le pareti?);
- velo o ombre stanno ancora sfumando.

Quindi entrando si spegne circa mezzo secondo dopo che la telecamera ha passato il portale (il portale è alle spalle), e se
ci si gira si riaccende nello stesso fotogramma.

**Luce in fondo (velo).** Su ogni apertura c'è un piano a forma di arco con il colore dell'aria del momento
(`ambiente.colore.nebbia`, quindi ora del giorno e meteo), più scuro in basso. È pieno quando l'esterno si accende o si
spegne e diventa trasparente avvicinandosi.

**Cantiere.** In profondità alberi, erba, edifici, terreno, foto aeree, sagome lontane, Locarno e trasporti non si aggiornano.
Le strade sì (quella della galleria è sotto le ruote), ma solo entro `raggioStrade`. Prima dell'uscita si ricomincia,
costruendo **attorno all'uscita** verso cui si va (da fermi: la più vicina), non attorno alla moto.
Lo stato si ricalcola da zero a ogni fotogramma: teletrasporto, ripartenza e cambio regione non hanno casi speciali.

**Riscaldamento.** Gli oggetti costruiti con l'esterno spento arriverebbero alla scheda video tutti insieme alla riaccensione.
Prima si disegnano una volta sola ciascuno, al massimo 40 (circa 1,5 MB) per fotogramma, i più vicini all'uscita per primi, su un quadratino da 8 punti.

**Ombre del sole.** In profondità `sole.shadow.intensity` scende a 0 in mezzo secondo (è un numero negli shader, nessuna
ricompilazione), poi `autoUpdate = false` ferma il passaggio delle ombre. Verso l'uscita tornano
un po' alla volta con la distanza: da 1,45 x `areaOmbre` (in Alta 80 m) a circa due terzi (52 m), dove sono piene.

## Parametri (`PRESET` in `gallerie.js`)

| Nome | Valore | Effetto |
|---|---|---|
| `vista` | 240 m | da quanto lontano si disegna l'esterno attraverso l'apertura. Più basso = più veloce, ma il velo deve restare più corto |
| `velo` | 215, 110 m | pieno oltre il primo, trasparente sotto il secondo. Il primo deve stare sotto `vista` |
| `anticipo` | 20 s | secondi di strada prima dell'uscita in cui riparte il cantiere |
| `anticipoMin`, `anticipoMax` | 600, 2000 m | limiti dello stesso anticipo |
| `raggioStrade` | 1500 m | strade costruite attorno alla moto a cantiere sospeso |
| `riscalda` | sì | riscaldamento acceso |

I valori sono uguali per tutti i livelli; per cambiarne uno basta aggiungere una riga alla tabella.
`LUNGA_MIN` (120 m) e gli altri numeri in testa al file di solito non si toccano.

## Cosa resta com'era

- Sottopassi bassi (quelli con una strada sopra, `strada.alta`) e gallerie sotto i 120 m: l'uscita è sempre in vista.
- Benchmark e test con la telecamera che vola: il cantiere lavora come prima.

## Per chi modifica gli altri file

- Un oggetto nuovo del mondo va aggiunto al gruppo che il modulo riceve, non alla scena vera.
- Un oggetto nuovo **dentro** le gallerie va messo in `aggiungiOpere`: mesh e `InstancedMesh` con le matrici già scritte si
  copiano da sole (conta la posizione). Se si riempie dopo, o si anima, va marcato con `oggetto.userData.galleria = true`:
  resta sempre in scena. Non liberare i numeri di quelle geometrie prima di `grafica.prepara`.
- `grafica.gallerie.profondo` dice se l'esterno è spento; `grafica.gallerie.stato` ha i dettagli per le prove.
- Se cambia la regola di inizio del tubo in `aggiungiOpere`, va cambiata anche in `preparaTratti`.
