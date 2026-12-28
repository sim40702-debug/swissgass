# Per chi lavora sul motore

- Compilare: `cargo build -p sg_gioco --profile prova` (dopo la prima volta meno di un minuto).
- Fotografare: `./foto.sh uscite/x piazza_giorno,panorama --misura 800x450 --attesa 12`. Legge gli shader dal disco
  (`crates/sg_grafica/src/shaders`): per provare uno shader non serve ricompilare. Gli errori stanno in `uscite/x/registro.txt`.
- Inquadrature: `tools/grafica/inquadrature.json` (le 25 della 0.18.0) e `strumenti/sg_prove/inquadrature.json` (le nuove; si
  possono aggiungere). `SG_DATI=uscite/loc` usa solo Locarno (difetto di `foto.sh`).
- Geometrie: `crates/sg_forme`, senza Bevy, provate con `CARGO_TARGET_DIR=target/forme cargo test -p sg_forme`.
  Contenitore: `forma::Forma` (attributi e versi spiegati lì). Materiali: `strato::Strato`.
- Materiali di Bevy: macro `materiale_mondo!` (`comune.rs`), legami 0-9 comuni; luce unica in `shaders/luce.wesl`
  (`Punto` → `colore_finale`). Le luci sono in unità fisiche già esposte: una superficie luminosa vale cd/m² × `esposizione()`.
- Livelli di dettaglio e caricamento: `crates/sg_mondo/src/pezzi.rs` (genere + tassello + livello → lavoro in secondo piano).
- Coordinate in WESL: `in.world_position.xyz` è relativo all'origine mobile (multiplo di 1024 m): le ripetizioni che
  dividono 1024 m si possono calcolare direttamente; la posizione vera è `+ amb.origine.xyz`.
- Parole riservate di WGSL da non usare come nomi: `meta`, `target`, `final`, `from`, `with`, `mod`, `self`, `module`…
- Riferimento per le prestazioni: grafica integrata Intel a 4 core Xe, 960×540 interni, 33 ms in tutto. Contano i pixel ridisegnati
  e le letture di immagini per pixel. Il processore deve lavorare poco e in secondo piano.
