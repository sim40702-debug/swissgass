# Interfaccia (`crates/sg_ui`)

Strumenti di guida, menu, impostazioni, mappe, garage. Non conosce il gioco: legge dei dati e manda delle richieste.
Il ponte con il gioco è uno solo, `sg_gioco/src/interfaccia.rs`.

| Chi scrive | Cosa | Per chi |
|---|---|---|
| gioco | `Strumenti` (velocità, marcia, via, posizione, caduta…), `Avanzamento`, `Risultato` | interfaccia |
| interfaccia | `Scelte` (tutte le impostazioni), `Pausa`, `Digitando`, `Tastiera`, `VistaGarage` | gioco |
| interfaccia | `Richiesta` (parti da qui, cambia veicolo, benchmark, esci) | gioco |

Un'impostazione si cambia solo in `Scelte`: `qualita.rs` la applica e la salva.

## File

- `tema.rs` colori, caratteri, misure. Le misure sono punti di uno schermo da 1080 righe; `Tela` le adatta allo schermo
  **vero**. L'interfaccia non segue la risoluzione interna della scena: Bevy la disegna dopo l'upscaling.
- `voci.rs` le voci delle impostazioni: nome, spiegazione, tipo, lettura e scrittura. Per aggiungerne una: un caso in `Voce`
  e il suo posto in `gruppi`. Le prove controllano da sole che si scriva e si rilegga.
- `elementi.rs` pulsanti, interruttori, scelte, cursori. `tocco.rs` mouse, frecce, gamepad, rotella.
- `pagine.rs` le schermate; `regia.rs` l'ordine dei sistemi, Esc, scorciatoie, pausa, puntatore.
- `hud.rs` + `quadranti.rs` + `shaders/` contagiri e minimappa (due piccoli shader), scritte che compaiono e svaniscono.
- `tasti.rs` `Azione` → tasto. Chi legge la tastiera usa `tastiera.premuto(&tasti, Azione::Gas)`, mai un `KeyCode` fisso.
- `mappa/` un motore solo per minimappa, regione e cantone: `atlante.rs` prepara i dati, `disegno.rs` disegna con il
  processore (tiny-skia) su un'immagine più larga dello schermo, `grande.rs` la sposta e chiede quella nuova prima di
  arrivare al bordo. Ogni mappa nuova è un `impl Carta`.

## Punti pronti per dopo

- Modalità foto (tasto V o menu): pannello in `sg_ui/src/foto.rs`, telecamera, rifinitura e scatto in `sg_gioco/src/foto.rs`,
  sfocatura in `sg_grafica/src/fuoco.rs`. Da fermi si sommano 64 fotogrammi (`Temporale::fermo`) con `Regole::per_foto`. Le
  fotografie vanno in Immagini/Swissgass (`SG_FOTO` cambia cartella). Uscendo tornano ora, meteo e luminosità di prima.
- Colori: il json del modello elenca le parti in `garage.colori` (parte → materiali); le tinte sono in `sg_ui/src/colori.rs`, la
  scelta sta in `Impostazioni.garage[veicolo][parte]` e la applica `veicolo.rs::tingi`.
- Suoni: l'interfaccia manda `Suonino` (passa, conferma, indietro, errore); `suono.rs` li passa a `sg_audio`.
- Gamepad: croce o levetta per muoversi, A sceglie, B torna, LB/RB cambiano scheda, Start apre il menu. Le prove in
  `schermate.rs` usano tutte le pagine con un gamepad finto. In modalità foto le levette muovono la macchina fotografica.
- Aggiornamenti (`sg_gioco/src/aggiornamenti.rs`): SOLO pre-release `swissgass-rs-v…`, mai "latest". Impronta SHA-256 presa da
  GitHub e controllata da `sg_dati::scarico`; si scarica e si installa solo con due sì di chi gioca. Portatile e Linux: si apre la pagina.
- Regioni (`sg_gioco/src/regioni.rs`): dalla mappa del Ticino. Si legge `manifesto.json` dalla pre-release
  `swissgass-rs-dati-v<formato>`; finché non esiste il gioco lo dice e continua. I file vanno in `<cartella personale>/regioni`.
- Look di giorno, tramonto, notte, brutto tempo e galleria: `sg_grafica/src/look.rs`.
- Vista casco: `Strumenti::casco` stringe gli strumenti negli angoli; in una finestra stretta salgono sopra gli specchi.
- Aggiornamenti: con `Collegati::aggiornamento = Some(versione)` compare il pulsante, che manda `Richiesta::Aggiorna`.
- Scaricare le regioni: `Cantone::regione(x, z)` dice quale serve e se c'è; la nota sta in `Cantone::punto`.
- Garage: `VistaGarage` è già seguita dalla telecamera (`telecamera_garage` nel ponte).

## Provare

```text
swissgass --schermate CARTELLA [hud,menu,mappa…] [--misura 1280x720] [--sfondo foto.png]   tutte le schermate, senza 3D
swissgass --interfaccia                                                                    in una finestra, senza 3D
swissgass --foto CARTELLA piazza_giorno --strumenti                                        strumenti sopra la scena vera
swissgass --foto CARTELLA veicolo_davanti --strumenti --pagina garage --tinte telaio=blu       garage (o foto) sopra la scena
swissgass --foto CARTELLA foto_moto_sera --obiettivo 50,1.2,0 --attesa 78                   come in modalità foto
cargo test -p sg_ui -p sg_gioco --lib --profile prova     (insieme: così Bevy non si ricompila)
```

`risorse/cantone.json` si rifà con `strumenti/cantone/prepara.py` dai file della 0.18.0.
