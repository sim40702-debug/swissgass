# Decisioni tecniche

Una riga di motivo per ogni scelta che un altro potrebbe voler cambiare. "Misurato" = c'è un numero preso davvero; "stimato" = no.

| Scelta | Perché |
|---|---|
| **Bevy 0.20.1, big_space 0.14, fisica nostra** | Come da richiesta. Finora nessun motivo per cambiare. |
| **Le quote delle strade si calcolano eseguendo il codice della 0.18.0** (`estrai.mjs`, Node) nella conversione, non riscrivendolo in Rust | La guida deve restare uguale e quel codice ha anni di correzioni. Così strade e incroci sono identici per costruzione. Il gioco non dipende da Node. |
| **Le geometrie si costruiscono al caricamento dai dati, non sono già pronte nei pacchetti** | Pronte peserebbero molto di più (una casa vicina ha migliaia di triangoli, i suoi dati poche decine di byte): con Locarno incluso l'installatore non starebbe nel limite. Costano tempo di processore in secondo piano: 0,84 ms per casa vicina, misurato qui. |
| **Un modello di luce nostro al posto di quello di Bevy** | Serve ombra dei monti, cielo visibile, rimbalzi e luce di foglie in un solo programma, con poche letture di immagini per pixel. |
| **Ombre lontane da mappe calcolate sul processore** (2 m fino a 2 km, 24 m fino a 24 km) | Le ombre a cascata a quelle distanze costerebbero molto alla scheda integrata. Le mappe si rifanno in secondo piano quando il sole si muove. |
| **Occlusione negli angoli e ombra di contatto dentro i materiali**, non in un passaggio a parte | Quella di Bevy non rispetta la risoluzione interna ridotta. Così non servono altre immagini e si applica solo alla luce giusta; il rumore lo toglie l'upscaling. |
| **Upscaling temporale nostro** | Quello di Bevy non ingrandisce e il DLSS non esiste sulle schede integrate. |
| **Foschia con raggi e aloni solo quando si vede** | Di giorno col sereno il passaggio è spento e costa zero. |
| **Riflessi sul bagnato dal fotogramma di prima** | Si può riflettere mentre si disegna, senza un secondo passaggio. A 60 FPS il ritardo non si vede. |
| **Texture nel nostro contenitore `.sgm` (BC7), non KTX2** | Un solo file da leggere in un colpo, strati di una sola texture ad array. La compressione è la stessa. |
| **Esposizione calcolata da ora e meteo**, non misurata sullo schermo | Non può "pompare". Gallerie e ombra delle case la spostano piano. |
| **Impostazioni in JSON leggibile** | Si possono guardare e correggere a mano; un campo rotto torna al valore normale senza perdere gli altri. |
| **Impostazioni e dati personali fuori dalla cartella del programma**, tranne nella versione portatile | Così un aggiornamento non le cancella. |

## Differenze trovate tra la richiesta e il codice

- La richiesta parla di circa 11 GB liberi e di "Ultra portatile" a 2,5 GB di grafica: qui si può controllare solo la memoria del
  processore, non quella della scheda (non c'è una scheda video). Resta da misurare sul portatile.
- Nei pacchetti pubblicati di Locarno e Bellinzona mancano numero di corsie, senso unico e frecce: il codice li prevede, i dati no.
  Le corsie disegnate vengono dalla larghezza.
- Nella 0.18.0 segni neri e fumo nascono solo in derapata: la frenata forte non li fa, anche se un commento lo dice.
- Fuori da Locarno, nella 0.18.0 le ruote in salita stanno "a scala" rispetto all'asfalto. Misurato il 29 dicembre 2026 su
  tutte le 19 regioni, SM 450, quattro percorsi a caso per circa 165 km (`guida_lunga`, con e senza `SG_PRECISO=1`):

  | Regola | Salti | Cadute | Blocchi |
  |---|---|---|---|
  | Quella di oggi | 502 | 10 | 1 |
  | Quella di Locarno ovunque | 15 | 1 | 0 |

  **L'utente ha detto sì il 29 dicembre 2026**: la regola di Locarno vale in tutto il Ticino (`APPOGGIO_PRECISO_OVUNQUE` in
  `sg_gioco/src/guida.rs`). A Locarno non cambia niente.

**31 dicembre 2026.** Terreno a blocchi e a cinque passi, invece di una maglia semplificata: il passaggio dolce tra i livelli resta esatto e le strade non affondano. L'"occlusion culling" di Bevy, provato, toglie solo il 4 % dei vertici sul lungolago: non usato.
