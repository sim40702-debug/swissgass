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
| Obiettivi di velocità e memoria | non misurato | `Swissgass --benchmark` e `Swissgass --misura` sul portatile |
| Eseguibile con benchmark, coppie di immagini, riassunto | **sì** (Windows) / in corso | Installatore Windows 145 MB (limite 170), mai avviato su un Windows vero; Mac in coda su GitHub; coppie consegnate |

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
| 100 km di strade senza incastri | **sì** (Locarno) / aperta | Locarno: 8 veicoli, nessun incastro. Tutto il Ticino, 166 km con la regola di oggi: 502 salti, 10 cadute, 1 blocco; con la regola di Locarno 15, 1, 0. Decide l'utente (`DECISIONI.md`) |
| 25 inquadrature migliori | **sì** | Giudizio esterno del 29 dicembre 2026: 25 su 25 chiaramente migliori della 0.18.0 (tre di misura: lampioni di notte, lampioni con nebbia, raggi nel bosco). Immagini ferme, profilo Alta, 1280x720 |
| Tabella dei difetti | **sì** a Locarno / aperta altrove | 14 su 14 a Locarno; nelle altre regioni le 25 inquadrature sono promosse, ma la tabella non è stata rigiudicata voce per voce |
| Niente oggetti che appaiono, sfarfallii, fessure | aperta | Due sequenze a Locarno guardate fotogramma per fotogramma: niente che appare, niente scie. Altrove e a velocità vera va guardato sul portatile |
| Profili coerenti | **sì** | Vedi Tappa 1 |
| 19 regioni, nessun caricamento visibile | **sì** (senza scheda video) | Tutte le 19 convertite e verificate; `SG_GIRO=1 viaggio`: Locarno, Bellinzona, Lugano, Mendrisio, Biasca, Airolo, 180,7 km in 141 minuti di gioco, 9 confini, scalino 0,000 m, 0 attese del disco, caricamento nel fotogramma 99,9 % sotto 0,12 ms (massimo 10,7), memoria massima 598 MB senza grafica. Da rivedere a occhio sul portatile |
| Ponti, gallerie, rotonde, svincoli nei due sensi | **sì** con la regola di Locarno / aperta | `opere_due_sensi`, tutti quelli delle 19 regioni, 3423 passaggi, 491 km, nei due sensi dove è permesso. Regola di oggi: 11 cadute, 1 blocco, 1368 salti. Regola di Locarno: 1 caduta, 1 blocco, 115 salti. Decide l'utente |
| Menu con mouse, tastiera, gamepad, da 720p a 4K | **sì**, con riserva | 36 schermate guardate a 1280x720, 1920x1080, 2560x1440, 3840x2160; prova automatica su scritte tagliate o sovrapposte in 17 pagine; ogni voce raggiunta con un gamepad finto. Mai provato un gamepad vero |
| Audio senza clic, volumi separati | aperta | Provato nei numeri (`docs/AUDIO.md`); da ascoltare |
| Senza internet, disco pieno, file rovinato: lo dice e continua | **sì** (simulato) | Prove a livello di gioco: senza rete, disco pieno, regione arrivata rovinata, dati installati rovinati |
| Un'ora senza crash o memoria che cresce | **sì** (senza scheda video) / aperta | 141 minuti di gioco simulati di fila, memoria stabile; con la grafica vera serve il portatile |
| Obiettivi di velocità misurati | non misurato | |
| `PARITA.md` senza voci in sospeso | in corso | 265 fatte, 7 escluse con il motivo, 10 a metà: quasi tutte aspettano una prova su un Mac o un Windows vero, o la pubblicazione dei dati |

## Difetti noti (29 dicembre 2026)

| Dove | Che cosa | Gravità |
|---|---|---|
| Lavertezzo, dietro il tetto di un fienile lontano | Un buco nero di pochi punti, che la nebbia non copre | 2 |
| Cielo con pioggia intensa sull'A13 | Una macchia più chiara con un bordo dritto | 2 |
| Piazza Grande con la neve | Ringhiere lontane un po' spezzate | 2 |
| Strada bagnata di notte | Riflessi delle vetrine più deboli da quando i lampioni sono più forti | 2 |
| Ovunque | I ruscelli larghi meno di 4 m non si disegnano: uscivano dal prato a pezzi | 3 |
| Fondo della regione di Locarno (-11170, 11730) | Il Drift GT resta fino a 1,5 m sotto la strada con la regola di oggi | 3 |
