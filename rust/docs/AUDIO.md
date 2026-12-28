# Suono

`crates/sg_audio` calcola tutto il suono al momento: nessun file audio, niente Bevy. **Nessuno l'ha ancora ascoltato**: qui non
c'è una scheda audio, si è lavorato su numeri e spettrogrammi.

## Come si usa

`Audio::avvia_o_silenzio()` alla partenza (`avviso()` dice se manca la scheda), poi `imposta(&StatoSuono)` a ogni fotogramma,
anche in pausa con `pausa: true`. `StatoSuono::da_veicolo` e `evento_fisica` riempiono da soli ciò che viene dalla fisica; tempo,
luogo, traffico e vista li mette il gioco. Volumi con `imposta_volumi` (valgono al prossimo `imposta`), voce con `imposta_voce`.
`scoppio_in_corso()` accende la fiammata, con la regola di `audio.js`; va anche senza scheda, da muto e con il volume a zero
(nella 0.18.0 da muto non c'era fiammata).

## Com'è fatto

- **Regia** (`regia.rs`, filo del gioco): "mem-mem-mem" in impennata e scoppiettii.
- **Coda** `rtrb` verso il filo di `cpal`, che non prende memoria e non aspetta (una prova conta le richieste di memoria: zero).
- **Sintesi** (`sintesi.rs`) a blocchi di 64 campioni; i comandi si interpolano dentro il blocco.
  Motore + gomme, urti, traffico → eco (`riverbero.rs`) → casco → + natura e vento → + interfaccia → limitatore (`limite.rs`),
  che sotto 0,70 non tocca niente, non supera 0,97 e ritarda di 1,3 ms.
- **Scheda** (`uscita.rs`): 48 kHz se può, altrimenti la sua frequenza; se sparisce si riprova ogni 2 secondi.

I motori (`motore.rs`): a ogni scoppio parte un impulso di gas che rimbalza nei tubi, passa da risonanze e silenziatore; attorno
aspirazione, valvole, catena, ingranaggi, turbo. I numeri di ogni veicolo sono in `carte.rs`.

## La SM 450

La voce **predefinita è quella di oggi**: `audio.js` rifatto nodo per nodo (`oggi.rs`, `nodi.rs`). `audio.js` non usa `WaveShaper`,
quindi non c'è. Confronto con l'`audio.js` vero eseguito in Chromium, stessi stati e stessi numeri a caso, 22 secondi:

| | oggi (Rust) | ricca |
|---|---|---|
| correlazione con l'originale | 0,99994 | 0,971 |
| differenza rispetto al segnale | -39,4 dB | -10,3 dB |
| spettro medio per terzi d'ottava, 20 Hz - 16 kHz | entro 0,1 dB | +3 dB a 80 Hz, -1,6 dB sopra 1 kHz |
| volume in accelerazione | uguale | +1,3 dB |

La **ricca** (`VoceMotore::Ricca`) è lo stesso segnale con due risonanze larghe a 88 e 235 Hz e sotto, piano, il modello nuovo.
Senza soffio: la 0.15.6 fu tolta perché "grattava". `VoceMotore::Oggi` dà il suono vecchio a tutti i veicoli.
Il paragone vale per il motore: gomme, vento, eco e casco sono nuovi e si aggiungono anche alla voce di oggi.

## Come si regola

- Un motore: la sua carta. `bocca` e `silenziatore` = chiaro o scuro, `corpo` = timbro, `irregolare` = ruvido, `volume`.
- Un fondo: la tabella in `gomme.rs`. Vento, pioggia, acqua, animali, campane: `natura.rs`.
- WAV da ascoltare: `cargo run -p sg_audio --profile prova --example genera [nome]` → `rust/uscite/audio/`.
- Confronto con l'originale: prima `genera`, poi `strumenti/originale.mjs` (Playwright) e `strumenti/confronta.py` (numpy, scipy).
- Costo: `--release --example misura`. Con una scheda vera: `--example suona`.

## Misure

Xeon a 2,1 GHz condiviso con altri lavori, `--release`, percentuale di un core a 48 kHz (mediana di 5):

| | |
|---|---|
| SM 450 di oggi | 0,6 % |
| gli altri motori con gomme e vento | 0,8 - 1,5 % |
| tutto acceso insieme, 6 veicoli vicini | 2,5 % (peggiore delle 5: 3,4 %) |

Prove (`cargo test -p sg_audio`): 6 minuti di stati a caso con valori non validi (niente NaN, picco ≤ 1, nessuno scatto in più sul
bordo dei blocchi), nota = giri per ogni veicolo, volumi separati, stesso seme = stessi campioni, avviamento, pausa, galleria,
Doppler. Con il fruscio più forte lo scatto massimo tra due campioni arriva a 0,45: è rumore, non clic; col solo motore è sotto 0,16.
Tra due veicoli qualunque lo spettro differisce di almeno 4 dB in media (la prova ne pretende 3); i più vicini sono SM 690 e Strada 700.

## Non verificato

- Come suona all'orecchio: timbri, equilibrio tra motore e vento, realismo di ogni voce.
- Una scheda vera. `cpal` è stato provato solo con una scheda finta di ALSA su Linux; Windows e macOS mai, nemmeno compilati.
- Cuffie staccate mentre si gioca: è provato solo che la coda torna indietro, non la riapertura.
- Il traffico si sente anche attraverso le case.
- Lo scooter ha i giri della fisica, che salgono con la velocità: un vero automatico li terrebbe quasi fermi.
