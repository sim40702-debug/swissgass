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

- Modalità foto: `Collegati::modalita_foto = true` accende la voce del menu, che manda `Richiesta::ModalitaFoto`.
- Aggiornamenti: con `Collegati::aggiornamento = Some(versione)` compare il pulsante, che manda `Richiesta::Aggiorna`.
- Scaricare le regioni: `Cantone::regione(x, z)` dice quale serve e se c'è; la nota sta in `Cantone::punto`.
- Garage: `VistaGarage` è già seguita dalla telecamera (`telecamera_garage` nel ponte).

## Provare

```text
swissgass --schermate CARTELLA [hud,menu,mappa…] [--misura 1280x720] [--sfondo foto.png]   tutte le schermate, senza 3D
swissgass --interfaccia                                                                    in una finestra, senza 3D
swissgass --foto CARTELLA piazza_giorno --strumenti                                        strumenti sopra la scena vera
cargo test -p sg_ui -p sg_gioco --lib --profile prova     (insieme: così Bevy non si ricompila)
```

`risorse/cantone.json` si rifà con `strumenti/cantone/prepara.py` dai file della 0.18.0.
