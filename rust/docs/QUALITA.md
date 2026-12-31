# Lista di controllo

Una voce è chiusa (**sì**) solo con una prova accanto. **aperta** = manca la prova o manca la cosa: è scritto quale delle due.
**non misurato** = serve un computer vero con la sua scheda video: qui disegna il processore e i tempi non dicono niente.

## Tappa 1 (capitolo 11)

| Voce | Stato | Prova, o che cosa serve |
|---|---|---|
| La fisica della SM 450 coincide con le tracce, a qualsiasi FPS | **sì** | 73 tracce registrate dalla 0.18.0: differenza massima 8 centomilionesimi; stesso risultato a 30, 60, 144 e 240 FPS (`cargo test -p sg_fisica`, `docs/FISICA.md`) |
| Dal tasto allo schermo meno di 60 ms a 60 FPS | non misurato | Serve una prova sul portatile |
| La moto non si incastra, non sprofonda, non salta | **sì** (Locarno) | `guida_lunga` su Locarno: tutti gli 8 veicoli, 285 km in tutto, 0 cadute, 0 incastri; 0-7 salti di circa mezzo metro ogni 35 km, su gradini che ci sono nei dati (Via Contra, Via Patocchi, Via Monte Bré); il Drift GT 2 volte appena sotto l'asfalto. Difetto noto: su una strada di montagna in fondo alla regione (attorno a -11170, 11730) il Drift GT resta fino a 1,5 m sotto la carreggiata; la fisica è quella della 0.18.0, da rivedere con la decisione sull'appoggio. Fuori Locarno vedi `DECISIONI.md` |
| In tutte le inquadrature la versione nuova è chiaramente migliore | **sì** | Quinto giudizio esterno: migliore in tutte le 11 inquadrature che nella 0.18.0 si possono fotografare; le nuove si giudicano da sole |
| Ogni riga della tabella dei difetti è risolta | **sì** | Sesto giudizio esterno: 14 su 14 in Alta ("Mondo vuoto" appartiene alla Tappa 4) |
| Guidando niente oggetti che appaiono, sfarfallii, fessure | **sì**, con riserva | 60 fotogrammi di fila su strada (`film_continuo`) e `film_salita` guardati uno per uno: niente che appare di colpo, niente scie. Lo sfarfallio fine va guardato in gioco, a velocità vera, sul portatile |
| Ogni profilo è coerente, Bassa mai rotta, il lago in Bassa non è nero | **sì** | Fotografati i cinque profili di giorno sul lago e di notte alle vetrine (ottavo giro): stesso mondo; in Bassa mancano gli interni dei negozi e il lago è blu, non nero |
| Nessun crash, blocco o memoria che cresce | **sì** (senza scheda video) / aperta | `mondo_intero`, 9 km: memoria massima 1,30 GB, processore per fotogramma mediana 1,2 ms, massimo 14,7 ms; il benchmark in finestra su GitHub arriva in fondo. Un'ora di gioco vero serve sul portatile |
| Obiettivi di velocità e memoria | **no** sulla 0.19.0; 0.19.1 da misurare | HP dell'utente (Intel Graphics, 1920x1200), 0.19.0, 31 dicembre 2026: Ultra portatile 13-18 FPS, Bassa 21, memoria 4,4 GB, scheda 1,3 GB. Risoluzione ed effetti contavano poco: troppi triangoli. Vedi "Misure sull'HP" |
| Eseguibile con benchmark, coppie di immagini, riassunto | **sì** | Versione pubblicata 0.19.0 installata e avviata su un Windows e un Mac di GitHub (`rust-installa.yml`). Mac: si guida, benchmark finito. Windows senza scheda video: arriva alla schermata di caricamento in 90 s, oltre non si è atteso. Coppie consegnate |

**Grafica promossa il 29 dicembre 2026** dal giudizio esterno (sesto giro). Riserve: il braccio del lampione corretto non è stato rivisto in
foto; il giudizio non riguarda velocità e stabilità, che si misurano solo sul portatile.

### Tabella dei difetti (capitolo 8)

| Difetto della 0.18.0 | Stato | Come è risolto |
|---|---|---|
| Alberi come broccoli | risolta | giudizio esterno, quinto giro |
| Boschi lontani a tappeto | risolta | giudizio esterno, quinto giro |
| Terreno = foto ingrandita | risolta | giudizio esterno, quinto giro |
| Prati lisci | risolta | giudizio esterno, quinto giro |
| Case come scatole | risolta | giudizio esterno, quinto giro |
| Vetri opachi | risolta | stanze, riflessi di cielo e case di fronte; giudizio esterno, quinto giro |
| Finestre e vetrine di notte | risolta | giudizio esterno, quinto giro |
| Case che toccano terra con un taglio | risolta | giudizio esterno, quinto giro |
| Marciapiedi, crepe e bordi dell'asfalto | risolta | giudizio esterno, sesto giro |
| I monti non fanno ombra | risolta | `ombra_fondovalle`; giudizio esterno, quinto giro |
| Cielo vuoto, stelle come palline | risolta | giudizio esterno, quinto giro |
| Pioggia a righe, strada asciutta | risolta | giudizio esterno, quinto giro |
| Faro come un cono tagliato | risolta | giudizio esterno, quinto giro |
| Pilota rigido, moto giocattolo | risolta | giudizio esterno, quinto giro |
| Mondo vuoto | fatta, da provare guidando | Traffico, treni, passanti, uccelli, battelli (`docs/VITA.md`) |

## Gioco finito (capitolo 13)

| Voce | Stato | Prova, o che cosa serve |
|---|---|---|
| Fisica uguale alle tracce, a qualsiasi FPS | **sì** (SM 450) / aperta | Gli altri veicoli hanno 61 tracce uguali; mancano prove nel mondo disegnato |
| Tasto → schermo sotto 60 ms | non misurato | |
| 8 veicoli con tastiera e gamepad, riconoscibili dal suono | aperta | Voci fatte e diverse nei numeri; nessuno le ha ascoltate |
| 100 km di strade senza incastri | **sì** | Tutto il Ticino, 8 veicoli, 329 km: 0 cadute, 0 blocchi, 0 salti, il Drift GT non affonda più. Giro di 180 km: 0 cadute, 1 salto di 0,5 m, 1 blocco del pilota automatico (inversione sul posto contro una casa a Mendrisio: chi gioca ne esce col freno, in retromarcia) |
| 25 inquadrature migliori | **sì** | Giudizio esterno del 29 dicembre 2026: 25 su 25 chiaramente migliori della 0.18.0 (tre di misura: lampioni di notte, lampioni con nebbia, raggi nel bosco). Immagini ferme, profilo Alta, 1280x720 |
| Tabella dei difetti | **sì** a Locarno / aperta altrove | 14 su 14 a Locarno; nelle altre regioni le 25 inquadrature sono promosse, ma la tabella non è stata rigiudicata voce per voce |
| Niente oggetti che appaiono, sfarfallii, fessure | aperta | Due sequenze a Locarno guardate fotogramma per fotogramma: niente che appare, niente scie. Altrove e a velocità vera va guardato sul portatile |
| Profili coerenti | **sì** | Vedi Tappa 1 |
| 19 regioni, nessun caricamento visibile | **sì** (senza scheda video) | Tutte le 19 convertite e verificate; `SG_GIRO=1 viaggio`: Locarno, Bellinzona, Lugano, Mendrisio, Biasca, Airolo, 180,7 km in 141 minuti di gioco, 9 confini, scalino 0,000 m, 0 attese del disco, caricamento nel fotogramma 99,9 % sotto 0,12 ms (massimo 10,7), memoria massima 598 MB senza grafica. Da rivedere a occhio sul portatile |
| Ponti, gallerie, rotonde, svincoli nei due sensi | **sì** | `opere_due_sensi`, tutti quelli delle 19 regioni, 3423 passaggi, 491 km: gradini agli imbocchi in pendenza tolti (salti da 115 a 32, quasi tutti in Italia ai margini della mappa; tre nella regione di Locarno, dove la guida resta quella della 0.18.0). Restano 1 caduta (una casa sopra il ponte a -37370 2466, in Italia) e 1 blocco (5801 43999: la strada corre sul bordo della mappa) |
| Menu con mouse, tastiera, gamepad, da 720p a 4K | **sì**, con riserva | 36 schermate guardate a 1280x720, 1920x1080, 2560x1440, 3840x2160; prova automatica su scritte tagliate o sovrapposte in 17 pagine; ogni voce raggiunta con un gamepad finto. Mai provato un gamepad vero |
| Audio senza clic, volumi separati | aperta | Provato nei numeri (`docs/AUDIO.md`); da ascoltare |
| Senza internet, disco pieno, file rovinato: lo dice e continua | **sì** (simulato) | Prove a livello di gioco: senza rete, disco pieno, regione arrivata rovinata, dati installati rovinati |
| Un'ora senza crash o memoria che cresce | **sì** (senza scheda video) / aperta | 141 minuti di gioco simulati di fila, memoria stabile; con la grafica vera serve il portatile |
| Obiettivi di velocità misurati | **no** | Misurati sull'HP con la 0.19.0: non raggiunti. Con la 0.19.1 si rimisura |
| `PARITA.md` senza voci in sospeso | **sì** | 275 fatte, 7 escluse con il motivo |

## Difetti noti (30 dicembre 2026)

| Dove | Che cosa | Gravità |
|---|---|---|
| Strada bagnata di notte | Riflessi delle vetrine deboli: corretto un errore che li scuriva, a occhio cambia poco | 1 |
| -37370 2466 (Italia) | Una casa dei dati copre un ponte: ci si sbatte | 1 |
| Regione di Locarno: -3151 -5767, -6151 -1071, 4516 2996 | Gradino di mezzo metro all'imbocco di un ponte, come nella 0.18.0 | 1 |

## Misure sull'HP

HP EliteBook 660 G11, benchmark dell'utente con la 0.19.0 (31 dicembre 2026), Ultra portatile a 1920x1200:

| Dove | FPS | Scheda | di cui colore / profondità / ombre |
|---|---|---|---|
| Lungolago, 60 % | 14,3 | 61,5 ms | 24,4 / 18,8 / 14,5 |
| Lungolago, 100 % | 13,0 | 68,3 ms | 29,8 / 19,2 / 15,1 |
| Piazza Grande, 55 % | 18,0 | 48,9 ms | 18,3 / 13,7 / 13,3 |
| Giro, giorno (Bassa) | 21,1 | 33,5 ms | 9,0 / 10,9 / 7,5 |

Triangoli mandati alla scheda negli stessi posti, senza il verde (`SG_CONTI=1`, foto `hp_lago` e `hp_piazza`):

| | 0.19.0 | 0.19.1 |
|---|---|---|
| Lungolago, vista | 3 830 000 | 940 000 |
| Piazza Grande, vista | 3 970 000 | 1 000 000 |
| Lungolago, tre ombre | 1 390 000 | 440 000 |
| Piazza Grande, tre ombre | 2 730 000 | 1 020 000 |

Che cosa è cambiato: terreno a cinque passi (4 m solo entro 180 m) e a blocchi da 100 m; monti fuori dalle regioni più radi con la
distanza; strade e marciapiedi a blocchi, con una versione leggera oltre 150 m; case pronte in anticipo non più disegnate prima del
tempo; moto con il modello medio (35 000 triangoli) quando si guida in Bassa, Media e Ultra portatile, e per le ombre in tutti i
profili; vertici uguali uniti. Nessun effetto tolto. **Gli FPS della 0.19.1 non sono misurati**: qui non c'è una scheda video.

Memoria: il gioco ne usa davvero 750 MB al massimo (contati uno a uno); il resto era memoria liberata e non restituita, più quella
della scheda. Ora `mimalloc` e blocchi piccoli per la grafica: su questa macchina il processo passa da 3,7 a 2,9 GB, disegnatore software compreso.
