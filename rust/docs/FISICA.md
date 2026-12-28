# Fisica

`crates/sg_fisica` è il port della fisica della 0.18.0: `moto.js`, `auto.js`, la parte logica di `danni.js`, la condizione
dei segni neri (`gioco.js`, `segni.js`) e le ricerche del suolo di `strade.js`, `locarno.js`, `terreno.js`, `edifici.js`.
Non conosce Bevy e non usa numeri a caso senza seme. Le funzioni trigonometriche vengono da `libm`, uguali su ogni sistema.

## Come si controlla che sia uguale

`node rust/strumenti/tracce/registra.mjs` (serve `anteprima/node_modules` e `anteprima/dati`) esegue il codice **vero** della
0.18.0 a 1/60 s e salva comandi e stati in `crates/sg_fisica/tests/tracce/`: 61 tracce su mondi semplici (piano, fondi, rilievi,
montagna e lago) e 12 a Locarno (piazza, città, galleria, svincolo, Verzasca, tornanti, prato, pontile, Drift GT), più 4000
domande al suolo in punti a caso. Se la fisica di `anteprima/` cambia, si rilancia. `--stampa` mostra cosa succede in ognuna.

| Prova | Cosa controlla | Esito misurato |
|---|---|---|
| `parita_60` | passo 1/60 s, tutte le grandezze, contro le tracce. Ammesso: un milionesimo | mondi semplici: al più 5e-11 (la precisione con cui sono scritte). Locarno: 7,8e-8 |
| `parita_60`, suolo | strada, fondo, galleria, ponte, edificio, strada vicina in 4000 punti | tutte uguali, quote entro 4,2e-7 m |
| `passo_120` | passo 1/120 s, 1390 finestre da un secondo | vedi sotto |
| `passo_120`, cadute | stessi comandi dall'inizio alla fine | stesse cadute in tutte le 61 tracce, entro 2 fotogrammi e 1 km/h |
| `simulatore` | stesso stato, bit per bit, a 30, 60, 90, 120, 144 e 240 FPS | uguale |
| `simulatore`, a caso | 96 minuti di comandi a caso, 8 veicoli, 6 mondi | nessun NaN, moto sempre appoggiata o in volo |
| `mondo_vero` | il pacchetto `.sgr` di Locarno contro la 0.18.0 (solo se il file c'è in `rust/dati/`) | strade identiche, 11 percorsi su 12 completi |

La differenza di Locarno viene dalle larghezze, che nei pacchetti sono numeri a 32 bit.

## Passo fisso

Il gioco fa sempre passi da 1/120 s e disegna una posa interpolata tra gli ultimi due (ritardo: meno di 17 ms). La fisica di
oggi è tarata a 60 fotogrammi al secondo, quindi tutto ciò che dipendeva dal fotogramma è stato convertito. Con 1/60 s le
formule tornano quelle originali.

- **Smorzamenti fissi per fotogramma**, `k` diventa `1 - (1 - k)^(dt * 60)`: velocità verticale (0,3), giri del motore (0,25),
  capriole del pilota a terra (0,9).
- **Smorzamenti `min(1, dt * k)`**, stessa formula: gas, piega, beccheggio, molla, affondamento, sterzo visto, piega a terra; per la
  macchina gas, giro, direzione, quota, beccheggio, rollio, testacoda.
- **Impennata**: spinta e smorzamento insieme (freno dietro, mappa, aiuto del pilota) avanzano con la soluzione esatta, e l'angolo e
  il volo recuperano lo spostamento che i passi più corti perderebbero. Senza, un'impennata tenuta in equilibrio si ribaltava.
- **Decisioni prese confrontando due fotogrammi**: stacco da terra (il suolo sparisce di 25 cm), cordoli e vibrazione del fondo sulle
  sospensioni, muro di roccia (30 cm e 52 gradi). Le soglie valgono su 1/60 s: si decide ogni 1/60 s guardando da dove si era
  partiti. Per al più un passo la moto può essere già in caduta mentre si decide se è un salto o un gradino.

### Tolleranze a 120 passi al secondo

Si riparte dallo stato registrato, si guida un secondo e si confronta. Un passo di 1/60 s sbaglia di suo la posizione di circa
5 cm al secondo e fa entrare lo sterzo 4 ms prima: è imprecisione della traccia. Le soglie sono i valori della prima
misura arrotondati in su, per accorgersi se peggiora; non sono state scelte prima.

| | mediana | 99 % semplici / Locarno | massima semplici / Locarno | ammessa 99 % / sempre |
|---|---|---|---|---|
| posizione in piano (m) | 0,006 | 0,097 / 0,061 | 0,167 / 0,121 | 0,12 / 0,25 |
| quota (m) | 0,0000 | 0,004 / 0,002 | 0,165 / 0,012 | 0,02 / 0,25 |
| velocità (m/s) | 0,001 | 0,083 / 0,011 | 0,192 / 0,077 | 0,10 / 0,25 |
| direzione (rad) | 0,0002 | 0,007 / 0,010 | 0,025 / 0,040 | 0,015 / 0,05 |
| piega (rad) | 0,0004 | 0,005 / 0,004 | 0,075 / 0,007 | 0,01 / 0,10 |
| impennata (rad) | 0,0000 | 0,007 / 0,000 | 0,013 / 0,008 | 0,015 / 0,03 |
| derapata (rad) | 0,0000 | 0,000 / 0,000 | 0,010 / 0,005 | 0,005 / 0,02 |
| beccheggio (rad) | 0,0000 | 0,002 / 0,003 | 0,184 / 0,009 | 0,01 / 0,25 |

I massimi sono istanti in cui una soglia scatta un passo prima o dopo: la macchina che scende dal bordo di una strada rialzata, il
freno che stacca quando la ruota si alza, la moto che spinge contro un muro.

## Comandi analogici

Con 0 e 1 valgono come i tasti. In mezzo (nuovo, da provare con un gamepad): gas e freni in proporzione; il freno motore cala
aprendo il gas; la derapata comincia oltre un terzo del freno dietro; la retromarcia parte solo oltre metà del freno davanti.

## Differenze volute

- **Terreno**: sui tasselli si usano i due triangoli che si disegnano, non la media dei quattro punti; la griglia è di 4 m invece di 3,94.
  Contro la 0.18.0: mediana 4 cm, 95 % 41 cm, fino a 4,7 m sulle pareti di roccia. Le strade non cambiano.
- **Laghi**: i tasselli nuovi hanno il fondale; le ruote restano sul pelo dell'acqua, come oggi.
- **Cambio veicolo**: si azzerano piega, impennata e derapata (prima svanivano in un attimo).
- Al bordo di un tassello non ancora caricato ci si ferma, come oggi al bordo della regione.

## Comportamenti di oggi lasciati com'erano

Il port li riproduce. Correggerli cambia la guida, quindi è una scelta.

- **Appoggio a scala fuori da Locarno**: nelle altre 18 regioni vale il primo pezzo di strada trovato, non il più vicino: in salita le
  ruote stanno anche mezzo metro fuori dall'asfalto. `SuoloMondo::imposta_appoggio_preciso(true)` usa ovunque la regola di Locarno.
- **Tasto R in galleria**: il codice voleva evitarlo ma guarda un campo che non esiste: si riparte anche dentro le gallerie.
- **Drift GT sui prati**: la quota del telaio è in ritardo, quindi va "contro la montagna" già su un pendio di circa il 26 % a 60 km/h.
- **Dentro un edificio** (per esempio partendo da lì) non ci si muove: serve il tasto R.

## Non verificato

- Le altre regioni: le tracce sono solo a Locarno.
- I marciapiedi: si provano con quelli registrati dalla 0.18.0; nel pacchetto non ci sono, vanno dati con `aggiungi_marciapiedi`.
- La sensazione alla guida e il gamepad.
- L'uguaglianza bit per bit tra Windows, macOS e Linux: provato solo Linux.
