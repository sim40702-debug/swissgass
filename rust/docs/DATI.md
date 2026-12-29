# Dati del mondo: dalla 0.18.0 al formato nuovo

## Come si converte

```
rust/strumenti/converti_regione.sh R_2712_1106                    # scarica, estrae, converte, verifica
rust/strumenti/converti_regione.sh R_2696_1106 anteprima/dati     # Locarno: i dati ci sono già
```

Il risultato è `rust/dati/<regione>.sgr`. Serve Node 22, Rust e `gh`. Lo script legge soltanto dalla pre-release
`ticino-completo-dati`; i file di lavoro (circa 700 MB) si cancellano da soli.

I passi, uno per uno:

1. `strumenti/estrai/estrai.mjs` esegue il codice **vero** di `anteprima/src` (strade, incroci, terreno appoggiato, edifici,
   Locarno, stazione) e scrive JSON e griglie semplici.
2. `sg_converti converti <dati> <intermedi> <uscita.sgr>` prepara i tasselli. In fondo si può aggiungere `svelto`: foto
   compresse in fretta, solo per le prove.
3. `sg_converti verifica <file.sgr>` controlla tutto; esce con 1 se qualcosa non va.
4. `sg_converti unisci <cartella>` sfuma terreno e strade ai confini tra le regioni presenti (`cuciture` controlla soltanto).
5. `sg_converti orizzonte anteprima/cantone rust/dati/orizzonte.sgo rust/dati` crea il terreno lontano di tutto il cantone.
   L'ultima cartella è facoltativa: dove una regione è già convertita, i colori vengono dalle sue foto.

6. `sg_converti snello <intera> <uscita>` (installatore: cuore + 1 km) e `sg_converti scarico <intera> <uscita> <regioni.json>`
   (scaricamento: cuore + il margine che nessun'altra regione ha nel cuore). **Sempre dopo `unisci`**: un pacchetto ridotto non si
   può più unire, e il programma si rifiuta. Quelli interi vanno conservati.
7. `sg_converti manifesto <cartella> <manifesto.json>` scrive l'elenco per lo scaricamento.

Tutte le 19 regioni insieme: `rust/strumenti/converti_tutte.sh` mostra il piano, con `--davvero` lo esegue. Una regione alla volta, si
può interrompere e rilanciare, scrive un rapporto, non pubblica niente. Servono circa 5,1 GB liberi (stima). Provato finora solo dal
passo 4 in poi, con due regioni già convertite.

Per guardare dentro un pacchetto: `sg_converti immagine <file.sgr> <foto|quote|uso|bosco|lontano> <x> <z> <lato> <uscita.ppm>`.

## Cosa contiene un `.sgr`

I campi sono descritti in `crates/sg_dati/src/formato.rs`. In breve:

- **un blocco di regione**: strade con quote e larghezze definitive, incroci, piazze, acque, ferrovie, località, zone, stazione di
  Locarno, terreno lontano a 20 m (`lontano`), quartieri in celle da 80 m (`urbano`);
- **2304 tasselli da 500 m** (24 x 24 km, 1024 nel cuore): quote a 4 m, foto a 2 m in BC1, bosco e uso del suolo a 4 m, edifici,
  alberi singoli, imbocchi delle gallerie (`fori`).

Un tassello di margine vale solo se nessun'altra regione lo ha nel cuore. Per le strade, che stanno intere in tutte e due le
regioni, la regola consigliata è la stessa: un pezzo appartiene alla regione che ha nel cuore il suo punto di mezzo.

## Il mondo mentre si gioca

- `Magazzino::apri_da` legge soltanto gli indici, da due cartelle: quella installata e quella delle regioni scaricate
  (`sg_dati::impostazioni::cartella_scaricate`). Se una regione sta in tutte e due vale la scaricata; se questa è rovinata o di
  un'altra versione vale l'installata.
- Una regione si carica in secondo piano sotto i 9 km e si libera oltre i 16. `SG_REGIONI=vicina,lontana` (metri) accorcia le
  distanze per le prove.
- Ogni tassello ha **un solo padrone**: la regione che lo ha nel cuore, altrimenti una che lo ha nel margine. Così al confine non ci
  sono doppioni.
- `Magazzino::aggiungi` mette una regione appena scaricata senza riavviare. Chi tiene qualcosa per regione usa `RegioneViva::numero`,
  mai il posto nell'elenco di `regioni()`, che cambia.
- Con una sola regione ridotta, oltre il suo bordo si vede il terreno a maglia larga con il suo colore, senza alberi né case. Come nella
  0.18.0 non ci si può andare: la guida si ferma dove finiscono i tasselli.
- Lo scaricamento (`sg_dati::scarico`) chiede pezzi da 8 MB, riprende dopo un'interruzione, controlla l'impronta e solo alla fine dà
  al file il suo nome. L'indirizzo del sito è ancora da decidere.

## Scelte da conoscere

- **Ponti e rampe corretti.** È l'unico punto in cui le strade non sono quelle della 0.18.0 (`strumenti/estrai/correzioni.mjs`, con il
  perché di ogni riga). La rotonda di Bellinzona Sud finiva sotto l'A2 invece che sopra, e le rampe cadevano di 5 m in un passo. Il
  codice di `anteprima/` non è toccato: le righe si cambiano mentre Node le carica, e se non si trovano la conversione si ferma.

- **Quote.** La griglia di partenza (3,937 m) è portata a 4 m *prima* di appoggiarla alle strade: così `adattaTerreno` lavora
  sui punti che si disegnano davvero. Le quote sono multipli esatti di 1/64 m, quindi i bordi tra tasselli sono uguali bit per bit.
- **Diagonale.** Ogni cella è divisa da nord-est a sud-ovest. Il controllo "terreno sotto l'asfalto" vale con questa diagonale.
- **Laghi.** Nei dati un lago è una tavola piatta. Il fondale è **stimato** dalla distanza dalla riva, non misurato, e anche il
  suo colore. In `lontano` i laghi stanno invece al pelo dell'acqua.
- **Binari.** Nella 0.18.0 la scarpata di una strada vicina poteva coprire i binari di terra. Qui il terreno viene abbassato, tranne
  dove i binari erano già sotto terra nei dati (gallerie non segnate).
- **Foto.** Le ombre dei monti e il velo azzurro sono tolti con una stima (`colore.rs`). Le ombre piccole di alberi e case restano.
- **Nome degli edifici.** Dipende solo dal contorno: la stessa casa ha lo stesso `id` in regioni e conversioni diverse.

## Dimensioni reali

| File | Dimensione | Contenuto |
|---|---|---|
| `R_2696_1106.sgr` (Locarno) | 107 MB | 2304 tasselli, 48 900 edifici, 826 km di strade |
| `R_2712_1106.sgr` (Bellinzona) | 119 MB | 2304 tasselli, 52 692 edifici, 1105 km di strade |
| `orizzonte.sgo` | 3,3 MB | tutto il cantone, un punto ogni 63 m |

| Locarno ridotta | 55,3 MB installatore, 56,0 scaricamento | 1296 e 1356 tasselli |
| Bellinzona ridotta | 63,7 MB installatore, 67,0 scaricamento | per lo scaricamento 1416 tasselli |

Un tassello intero pesa in media circa 50 kB, più della metà per la foto. Nei pacchetti ridotti la foto ha solo il livello pieno: i
livelli piccoli si rifanno aprendo il tassello (1,7 ms invece di 0,3, in secondo piano). Tutte le 19 regioni ridotte dovrebbero stare
tra 1,1 e 1,3 GB (stima da queste due).

## Controlli ed esiti (28 dicembre 2026)

| Controllo | Locarno | Bellinzona |
|---|---|---|
| Terreno sotto l'asfalto (un campione ogni metro in lungo e in largo) | 0 sopra su 5 887 670 | 0 sopra su 8 154 969 |
| Binari all'aperto coperti dal terreno | 99 su 489 612 (prima 51 429) | 0 su 884 692 (prima 54 271) |
| Bordi tra tasselli, buchi, numeri impossibili, larghezze, edifici, incroci | nessun errore | nessun errore |

- **Scalini nelle strade** (oltre 60 cm e 35 % in un passo, li conta `verifica`): Bellinzona da 26 a 18, Locarno da 22 a 20. Quelli
  rimasti sono ponticelli e strade di montagna.
- **Scavalchi**: tutti i 156 di Bellinzona e i 111 di Locarno hanno più di 4 m di luce (prima due di Bellinzona no).
- **Viaggio di 39 km** Locarno-Bellinzona-Locarno con la regola di appoggio della 0.18.0: salti da 28 a 5, cadute da 1 a 0, scalino al
  confine 0,000 m, memoria 181 MB senza la grafica. Con le regioni tenute a 2 e 3,5 km, così che si liberino davvero, 222 MB.
- **Gioco intero senza scheda grafica**, 9 km attraverso il confine: tempo di processore per fotogramma 1,2 ms in mediana, 4,5 nel 99 %,
  14,7 al massimo; memoria fino a 1,30 GB. Su un computer vero e con la scheda grafica non è ancora misurato.
- **Stessi ingressi, stesso file**: due conversioni di Locarno sono identiche byte per byte, e c'è una prova automatica.
- **Cucitura vera Locarno-Bellinzona**: su 507 129 punti di terreno nella fascia comune uno solo era diverso (0,72 m); dopo `unisci`
  nessuno. Le strade sul confine (276 punti) combaciano al millimetro, foto, bosco e uso del suolo sono identici.
- **Cuciture finte**: una prova automatica unisce quattro regioni con quote sfasate fino a un metro; alla fine il terreno è
  identico, le strade combaciano e una seconda passata non cambia niente.
- **Rispetto alla 0.18.0** (400 000 punti a caso di Locarno, prima di scavare i laghi e scoprire i binari): il terreno si sposta di 2 cm in mediana e meno di 17 cm nel 90 % dei
  casi. Vicino alle strade l'1 % dei punti cambia di oltre 2 m: sono scarpate ripide, che cadono in una cella diversa.

## Limiti

- Provate solo due regioni su 19.
- Al confine un palo o un lampione può cambiare lato quando la strada passa da una regione all'altra.
- Nei pacchetti di Locarno e Bellinzona **mancano** numero di corsie, senso unico e frecce di corsia: `corsie` e `senso_unico` valgono 0.
- `Uso::Vigna` e `Uso::Campo` non sono mai assegnati: i dati non li distinguono dai prati.
- Dove manca la foto (Italia) il tassello ha `foto_bc1` vuoto; `lontano` ha invece un colore calcolato.
- `unisci` riguarda terreno, quote e larghezze delle strade. Se due regioni avessero edifici o acque diversi sul confine non li cambia.
- Aggiungendo una regione a una cartella già unita, le quote nella fascia vicino all'angolo possono spostarsi ancora un poco.
