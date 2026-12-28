# Architettura della versione Rust

Le dipendenze vanno in una sola direzione: `sg_dati` ← `sg_fisica` ← `sg_mondo` ← `sg_grafica` ← `sg_ui`/`sg_audio` ← `sg_gioco`.
I primi due non conoscono Bevy: si compilano in pochi secondi e si provano senza scheda video.

## Coordinate

Un solo sistema per tutto il cantone, in metri: `x` est, `y` quota vera, `z` **sud**; origine = centro della regione di Locarno
(LV95 2704000 / 1114000). Le coordinate di Locarno sono quindi le stesse della 0.18.0. I calcoli del mondo sono in `f64`;
al disegno arrivano posizioni `f32` relative a una cella di `big_space` (1 km).

La direzione dei veicoli è come oggi: `angolo` 0 = nord (−z), avanti = (−sin angolo, −cos angolo).

## Dati

`strumenti/sg_converti` legge un pacchetto attuale (`regione_R_*.tar.gz` scompattato) e scrive un `.sgr`
(formato in `crates/sg_dati/src/formato.rs`): un blocco di regione (strade, incroci, acque…) e un blocco per ogni tassello di 500 m.
Il lavoro pesante sulla rete stradale (quote, incroci, svincoli, terreno appoggiato alle strade) si fa **una volta sola nella
conversione**, eseguendo il codice della 0.18.0 stessa (`strumenti/estrai/estrai.mjs`, Node): così strade e quote sono identiche
per costruzione, e il gioco non deve rifare i conti a ogni avvio.

## Contatto con il suolo

`sg_fisica` chiede il suolo attraverso il tratto `Suolo`; l'implementazione vera legge le stesse quote da cui si disegna il mondo.

## Chi possiede cosa

Vedi `docs/STATO.md`.
