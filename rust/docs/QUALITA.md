# Lista di controllo

Una voce è chiusa (**sì**) solo con una prova accanto. **aperta** = manca la prova o manca la cosa: è scritto quale delle due.
**non misurato** = serve un computer vero con la sua scheda video: qui disegna il processore e i tempi non dicono niente.

## Tappa 1 (capitolo 11)

| Voce | Stato | Prova, o che cosa serve |
|---|---|---|
| La fisica della SM 450 coincide con le tracce, a qualsiasi FPS | **sì** | 73 tracce registrate dalla 0.18.0: differenza massima 8 centomilionesimi; stesso risultato a 30, 60, 144 e 240 FPS (`cargo test -p sg_fisica`, `docs/FISICA.md`) |
| Dal tasto allo schermo meno di 60 ms a 60 FPS | non misurato | Serve una prova sul portatile |
| La moto non si incastra, non sprofonda, non salta | **sì** (Locarno) | `guida_lunga` su Locarno: tutti gli 8 veicoli, 285 km in tutto, 0 cadute, 0 incastri; 0-7 salti di circa mezzo metro ogni 35 km, su gradini che ci sono nei dati (Via Contra, Via Patocchi, Via Monte Bré); il Drift GT 2 volte appena sotto l'asfalto. Difetto noto: su una strada di montagna in fondo alla regione (attorno a -11170, 11730) il Drift GT resta fino a 1,5 m sotto la carreggiata; la fisica è quella della 0.18.0, da rivedere con la decisione sull'appoggio. Fuori Locarno vedi `DECISIONI.md` |
| In tutte le inquadrature la versione nuova è chiaramente migliore | aperta | Confronto in corso |
| Ogni riga della tabella dei difetti è risolta | aperta | Vedi sotto |
| Guidando niente oggetti che appaiono, sfarfallii, fessure | aperta | `film_lungolago` a 60 km/h e `film_salita` a 50 km/h, 12 fotogrammi ciascuna guardati uno per uno: niente che appare di colpo. Una guida lunga guardata a occhio serve sul portatile |
| Ogni profilo è coerente, Bassa mai rotta, il lago in Bassa non è nero | **sì** | Fotografati i cinque profili di giorno sul lago e di notte alle vetrine (ottavo giro): stesso mondo; in Bassa mancano gli interni dei negozi e il lago è blu, non nero |
| Nessun crash, blocco o memoria che cresce | aperta | Il gioco intero ha fatto il benchmark da solo in finestra su GitHub senza errori (disegna il processore). `mondo_intero`: memoria massima 935 MB, ma il filo principale ha picchi di 50-120 ms: da capire |
| Obiettivi di velocità e memoria | non misurato | `Swissgass --benchmark` e `Swissgass --misura` sul portatile |
| Eseguibile con benchmark, coppie di immagini, riassunto | aperta | |

### Tabella dei difetti (capitolo 8)

| Difetto della 0.18.0 | Stato | Come è risolto |
|---|---|---|
| Alberi come broccoli | in corso | Piante con rami veri, foglie della misura giusta, colori diversi da pianta a pianta (`docs/NATURA.md`) |
| Boschi lontani a tappeto | in corso | Immagini di piante vere illuminate, altezze e toni diversi |
| Terreno = foto ingrandita | in corso | Entro 200 m comandano i materiali; la foto dà solo il colore d'insieme |
| Prati lisci | in corso | Erba vera attorno, sotto materiale di prato |
| Case come scatole | in corso | Dodici famiglie, facciate con ritmo, tetti veri (`docs/EDIFICI.md`) |
| Vetri opachi | in corso | Stanze dietro i vetri, riflessi |
| Finestre e vetrine di notte | in corso | Luci diverse, tende, vetrine arredate, insegne |
| Case che toccano terra con un taglio | in corso | Zoccolo, sporco, marciapiede |
| Marciapiedi, crepe e bordi dell'asfalto | in corso | Rete dei marciapiedi unita, crepe mai ripetute, bordo che si sbriciola |
| I monti non fanno ombra | in corso | Mappa d'ombra fino a 24 km |
| Cielo vuoto, stelle come palline | in corso | Atmosfera, nuvole volumetriche, stelle con luminosità vera, Via Lattea |
| Pioggia a righe, strada asciutta | in corso | Gocce a strati che si vedono contro luce, tutta la strada bagnata e riflettente, pozze |
| Faro come un cono tagliato | in corso | Profilo di un anabbagliante, fascio nell'aria |
| Pilota rigido, moto giocattolo | in corso | Modello nuovo, pilota con cinematica inversa |
| Mondo vuoto | Tappa 4 | |

## Gioco finito (capitolo 13)

| Voce | Stato | Prova, o che cosa serve |
|---|---|---|
| Fisica uguale alle tracce, a qualsiasi FPS | **sì** (SM 450) / aperta | Gli altri veicoli hanno 61 tracce uguali; mancano prove nel mondo disegnato |
| Tasto → schermo sotto 60 ms | non misurato | |
| 8 veicoli con tastiera e gamepad, riconoscibili dal suono | aperta | Voci fatte e diverse nei numeri; nessuno le ha ascoltate |
| 100 km di strade senza incastri | **sì** (Locarno) / aperta | 285 km su Locarno con 8 veicoli senza incastri né cadute. Fuori Locarno la regola di appoggio della 0.18.0 fa saltellare la moto (193 salti in 44 km): serve la decisione dell'utente |
| 25 inquadrature migliori | aperta | |
| Tabella dei difetti | aperta | |
| Niente oggetti che appaiono, sfarfallii, fessure | aperta | |
| Profili coerenti | **sì** | Vedi Tappa 1 |
| 19 regioni, nessun caricamento visibile | aperta | 2 regioni convertite |
| Ponti, gallerie, rotonde, svincoli nei due sensi | aperta | |
| Menu con mouse, tastiera, gamepad, da 720p a 4K | aperta | |
| Audio senza clic, volumi separati | aperta | Provato nei numeri (`docs/AUDIO.md`); da ascoltare |
| Senza internet, disco pieno, file rovinato: lo dice e continua | aperta | File rovinato: provato in `sg_dati` |
| Un'ora senza crash o memoria che cresce | aperta | |
| Obiettivi di velocità misurati | non misurato | |
| `PARITA.md` senza voci in sospeso | aperta | |
