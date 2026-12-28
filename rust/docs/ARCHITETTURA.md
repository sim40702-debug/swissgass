# Architettura della versione Rust

Le dipendenze vanno in una sola direzione:

```
sg_dati ← sg_fisica ← sg_audio ─────────────┐
   ↑                                        ├─ sg_gioco (il programma)
sg_forme ← sg_grafica ← sg_mondo ← sg_ui ───┘
```

| Crate | Che cosa fa | Bevy |
|---|---|---|
| `sg_dati` | coordinate, formato dei pacchetti, impostazioni salvate | no |
| `sg_fisica` | moto, auto, contatto con il suolo, danni | no |
| `sg_forme` | geometrie dai dati: strade, terreno, case, piante, arredo | no |
| `sg_audio` | motori, gomme, vento, natura, calcolati al momento | no |
| `sg_grafica` | cielo, luce, materiali, nuvole, foschia, effetti, upscaling, colore finale, regole dei profili | sì |
| `sg_mondo` | caricamento a tasselli, livelli di dettaglio, mappe d'ombra, lampioni, percorsi | sì |
| `sg_ui` | strumenti, menu, mappe, garage | sì |
| `sg_gioco` | mette tutto insieme; fotografie, benchmark | sì |

Quelli senza Bevy si compilano in pochi secondi e si provano senza scheda video.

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

## Un fotogramma

1. `Update`: comandi, fisica a 120 Hz, telecamera, particelle, suono.
2. `PostUpdate`: posizione dell'occhio (`SeguiOcchio`), ambiente (`AggiornaAmbiente`: sole, meteo, esposizione), mappe d'ombra,
   pezzi di mondo da costruire o togliere.
3. Scheda video, a risoluzione interna: profondità e movimenti → ombre a cascata → oggetti opachi (luce, occlusione, contatto e
   riflessi nello stesso programma) → copia per chi legge ciò che ha dietro → acqua e trasparenze → foschia.
4. A risoluzione piena: upscaling temporale → sfocatura di movimento → bagliore → colore finale → interfaccia.

## Luce

Unità fisiche: lux, candele, cd/m². Tutto è già moltiplicato per l'esposizione prima di arrivare agli shader. Il modello è uno
solo (`shaders/luce.wesl`): chi scrive un materiale riempie un `Punto` e chiama `colore_finale`.
