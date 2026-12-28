# Riflessi planari (subagent 3)

## Come funziona

| File | Cosa fa |
|---|---|
| `src/grafica/riflessi_planari.js` | gestore: quali riflessioni sono attive, cosa ci entra, preset, livello del lago |
| `src/grafica/riflessi_specchio.js` | telecamera specchiata, taglio obliquo, bersaglio HDR, livelli sfocati |
| `src/grafica/riflessi_glsl.js` | uniformi dei due canali e GLSL di lettura; `agganciaRiflesso(materiale, canale, opzioni)` |
| `src/grafica/riflessi_acqua.js` | elenco degli specchi d'acqua, quanta parte dello schermo occupano, se sono coperti |
| `src/grafica/riflessi_strada.js` | piano locale della strada, shader del bagnato e delle pozzanghere |
| `src/grafica/riflessi_terreno.js` | terreno con pochi triangoli per la riflessione |
| `src/grafica/riflessi_riva.js` | riva del lago: maschera morbida, ghiaia bagnata sul terreno |
| `src/onde.js`, `src/acqua.js` | materiale dell'acqua; fiumi a quadrati, bacini piani separati |
| `tools/grafica/prova_riflessi.mjs` | prova automatica (allineamento, ricorsione, massimo, programmi, costo) |

**Due canali fissi**, quindi mai piu' di due riflessioni: `acqua` (il lago o il bacino piu' importante) e `strada` (il piano
dell'asfalto bagnato sotto la moto). Un materiale ne legge uno solo: una texture in piu'.

**Disegno.** La telecamera si specchia nel piano; il piano di taglio vicino si inclina fino alla superficie (taglio obliquo di
Lengyel), cosi' cio' che sta sotto non entra. Il bersaglio e' HalfFloat, lineare, senza tone mapping. Le ombre sono quelle del
fotogramma prima (nessun passaggio delle ombre). Un passaggio a schermo toglie i picchi, scrive in alfa 1/distanza dell'oggetto e
prepara i livelli sfocati.

**Lettura (perche' non slitta).** Dal punto della superficie parte il raggio riflesso con la normale vera (onde comprese); con
la distanza in alfa si trova l'oggetto e lo si rilegge nella texture. Al contatto la distanza e' zero, quindi la distorsione si
annulla e oggetto e riflesso si toccano, anche se la superficie sta qualche decimetro fuori dal piano. Una riflessione vecchia di
un fotogramma resta agganciata al mondo: per questo con due attive se ne ridisegna una alla volta (`alterna`).

**Fresnel e sfocatura.** Il riflesso prende il posto della mappa d'ambiente dentro lo shader standard: Fresnel e ruvidita' li
applica three.js. La sfocatura cresce con ruvidita' e distanza dell'oggetto (netto al contatto); sulle superfici ruvide 3-5
letture lungo la direzione di vista allungano le luci in verticale.

**Nessuna ricorsione.** Durante il passaggio l'acqua, la strada (nel canale strada) e tutto cio' che e' minuto sono nascosti, e
i due canali puntano a una texture segnaposto.

**Gestore.** L'acqua conta se occupa almeno lo 0,6% dello schermo (108 raggi sul piano, 8 volte al secondo) e se si vede davvero
(occlusion query sul disegno vero: dietro le case si spegne dopo 12 fotogrammi). La strada conta se e' bagnata, all'aperto e a
meno di 45 m. In profondita' in galleria niente. Accensioni in 0,35 s: cambiano solo numeri, nessun programma nuovo.

## Superfici

| Superficie | Soluzione | Motivo |
|---|---|---|
| Lago Maggiore | planare | un solo piano |
| Lago di Vogorno e altri bacini con quota unica (oltre 2500 m2) | planare | un piano per quota |
| Fiumi (Ticino, Maggia, Verzasca), torrenti | mappa d'ambiente | nei dati seguono il terreno: non sono piani |
| Pozzanghere | planare, netto | specchio con cerchi delle gocce |
| Asfalto, righe, marciapiedi, porfido e ciottoli bagnati | planare sfocato vicino, mappa d'ambiente lontano | piano locale che segue la strada |
| Vetrine, facciate a vetri, stazione | mappa d'ambiente (gia' presente) | centinaia di vetri su piani diversi: con due riflessioni al massimo se ne coprirebbe uno |
| Pavimenti lucidi | non necessario | nel gioco non ci sono interni |

## Preset (`PRESET` in `riflessi_planari.js`)

| Voce | Bassa | Media | Alta | Ultra | Effetto |
|---|---|---|---|---|---|
| `massimo` | 0 | 1 | 2 | 2 | riflessioni insieme |
| `scala` | - | 0,33 | 0,42 | 0,6 | risoluzione rispetto allo schermo |
| `alterna` | - | si' | si' | no | con due attive se ne ridisegna una per fotogramma |
| `raggi` | - | 3 | 5 | 5 | letture dove il riflesso e' sfocato |
| `acqua.vista` / `strada.vista` | - | 900 / 110 | 1400 / 170 | 2600 / 260 m | fin dove un oggetto si riflette (montagne sempre) |
| `minimo` (acqua / strada) | - | 0,04 / 0,03 | 0,03 / 0,02 | 0,012 | grandezza apparente minima (raggio / distanza) |
| `alberi` | - | 200 / 70 | 350 / 110 | 600 / 170 m | sagome dei boschi |

Bassa, o interruttore "Riflessi su acqua e asfalto bagnato" spento: il codice non entra negli shader e il lago torna al livello di prima.
`ALTO` (25 m): da piu' in alto di cosi' sull'acqua gli alberi singoli attorno alla telecamera non si riflettono.
Per alleggerire: prima `scala`, poi `minimo`, poi `vista`.

Altri valori: acqua calma e vento in `RIFLESSO.prima` (`onde.js`: 0,13 = fermo, 0,4 = mosso), colore proprio dell'acqua sulla
riga dopo; quantita' di pozze = soglia 0,56-0,615 in `riflessi_strada.js` (piu' alta = meno pozze); `NASCOSTA`, `DISSOLVI`,
`PARTE_MINIMA` in testa a `riflessi_planari.js`.

## Livello del lago

Nei dati il pelo del Lago Maggiore e' gia' nel terreno (piatto a 193,4 m) e il foglio d'acqua di `terreno.js` sta a 193,3 m: era
sotto terra, e si vedeva la foto aerea (nera al tramonto). Con i riflessi accesi il modulo alza il foglio a 193,46 m e lo
sostituisce con quadrati da 250 m solo dove c'e' il lago. Fisica e mappa non cambiano (usano `livello_lago`).

## Riva

Il terreno ha un punto ogni 4 m: il contorno del lago era una scala. Una maschera di 2 km attorno alla telecamera (lago = 1) si
sfoca sulla scheda video e la leggono due materiali: l'acqua, che si ferma lungo il contorno morbido (acqua bassa trasparente,
filo di schiuma), e il terreno, che lungo la stessa maschera diventa ghiaia asciutta e poi bagnata e copre lo scalino. L'aggancio
al terreno si fa da `prepara()`, senza modifiche a `terreno.js`. L'acqua arretra di circa 4 m rispetto ai dati: solo nel disegno.
La maschera si rifa' ogni 250 m, 64 righe per fotogramma; oltre 740 m sfuma nel contorno dei dati. Parametri: `SFOCA` (contorno
piu' tondo), soglia 0,735-0,765 in `onde.js` (dove comincia l'acqua), `ghiaiaR` in `riflessi_riva.js` (larghezza della ghiaia).

## Per chi modifica gli altri file

- Un materiale d'acqua si crea con `creaMaterialeAcqua` (segna `userData.acqua`: non compare nelle riflessioni).
- Un nuovo specchio d'acqua piano: `registraAcqua({ nome, quota, mesh, dentro(x, z), minX, maxX, minZ, maxZ })`.
- Un materiale steso per terra che chiama `aggiungiMeteo` con `bagnato` >= 0,8, `DoubleSide` e `polygonOffset` si aggancia da solo.
- Un campo di istanze si riflette solo se il nome e' in `CAMPI_SI`.

## Misure (800 x 450, grafica software, prima e dopo lanciati insieme)

| Inquadratura | Disegni | Triangoli | GPU MB | ms per fotogramma |
|---|---|---|---|---|
| Alta, lungolago_tramonto | 863 -> 1053 | 4111k -> 3967k | 672 -> 680 | 942 -> 993 (+5%) |
| Alta, a13_pioggia | 867 -> 976 | 3700k -> 3656k | 738 -> 739 | 751 -> 771 (+3%) |
| Alta, diga_verzasca | 579 -> 736 | 4695k -> 4754k | 761 -> 764 | 1225 -> 1403 (+15%) |
| Alta, panorama | 1008 -> 1296 | 5102k -> 5118k | 848 -> 861 | 1336 -> 1298 (-3%) |
| Alta, strada_bagnata_notte | 1166 -> 1334 | 4769k -> 4656k | 868 -> 881 | 1138 -> 1223 (+7%) |
| Bassa, lungolago_tramonto | 323 -> 334 | 2853k -> 2201k | 349 -> 338 | 179 -> 167 |
| Bassa, a13_pioggia | 381 -> 389 | 2043k -> 1361k | 373 -> 360 | 144 -> 105 |
| Bassa, diga_verzasca | 322 -> 329 | 1981k -> 1313k | 398 -> 385 | 258 -> 276 |

I triangoli non salgono perche' l'acqua non si disegna piu' due volte per tutta la regione. La tabella e' della prima versione; poi il
passaggio e' stato alleggerito (dall'alto niente alberi vicini, chiome medie, terreno a passo 3). Durata del passaggio rispetto al
resto dello stesso fotogramma, in Alta (`prova_riflessi.mjs`, punto 5): lago +9%, strada +7%, lago e strada +8%, diga +5% (prima
+10%), A13 con la pioggia +8% (prima +12%).
