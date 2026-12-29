# La vita del mondo

Traffico, auto ferme, treni, battelli, passanti, uccelli. Tutto si accende con `Impostazioni.partita.traffico` (0-1): a 0 non si
prepara e non si calcola niente. È spento anche nel benchmark, quando guida il pilota automatico e nelle fotografie, salvo
`--vita 0-1` o il campo `"vita"` dell'inquadratura.

## Dove sta il codice

| File | Che cosa fa |
|---|---|
| `sg_vita/src/corsie.rs` | Dalle strade alle corsie: catene, svolte agli incroci, chi tocca chi, precedenze, tornanti |
| `sg_vita/src/traffico.rs` | Chi guida: distanza, prenotazione degli incroci, semafori, sorpasso di chi gioca, nascere e sparire |
| `sg_vita/src/ferme.rs` | Auto parcheggiate |
| `sg_vita/src/treni.rs`, `lago.rs` | Treni e barche: posizione calcolata dall'orologio, senza stato |
| `sg_vita/src/passanti.rs`, `uccelli.rs` | Chi cammina, chi vola |
| `sg_gioco/src/vita/` | Lega tutto al gioco: disegno (`mezzi`, `vivi`, `treni`), tasselli in secondo piano, urti, suono |
| `sg_grafica/src/vita.rs`, `shaders/vita*.wesl`, `scia.wesl` | Il materiale unico; ogni copia ha colori, luci e movimento nel suo `MeshTag` (`Segno`) |
| `strumenti/vita/` | I modelli, da Blender: `traffico.py`, `vivi.py`; `guarda.py` li fotografa da vicino |

`sg_vita` non conosce Bevy e a parità di ingressi dà sempre lo stesso risultato.

## Regole

- **Sensi unici**: nei dati non ci sono. Si deducono (autostrade, rampe, rotonde, carreggiate separate, strade grandi larghe una
  corsia) nel verso in cui la strada è disegnata; la prova `si_tiene_la_destra` controlla che chi viene di fronte stia a sinistra.
- **Incroci**: si prenota ogni pezzo fino alla prossima corsia dove ci si può fermare interi. Due pezzi che si toccano non si
  prenotano insieme. Precedenze, stop e semafori (lo stesso orologio di `arredo::accesa`) decidono solo chi prenota prima; chi
  aspetta da più di 10 secondi viene fatto passare.
- **Niente traffico** nei vicoli sotto 4,8 m a doppio senso, sulle sterrate e nei vicoli ciechi: da lì non si saprebbe uscire.
- **Urti**: `sg_fisica` non è cambiata. `vita::urti::ConOstacoli` risponde "qui c'è un muro" dove c'è un'auto. Senza auto entro 30 m la
  fisica riceve il mondo di sempre. Sotto 5 m/s di differenza con un'auto in moto ci si appoggia e basta. In galleria la fisica
  non chiede dei muri: lì vale solo l'appoggio.
- Cambiando i numeri dei perni o delle parti vanno cambiati insieme `strumenti/vita/base.py`, `vivi.py`, `vita_posa.wesl` e
  `sg_vita::mezzi` / `vita::vivi::perni`.

## Provare

```
cargo test --profile prova -p sg_vita                       # un'ora simulata in cinque posti, e tutto il resto
cargo run --profile prova -p sg_vita --example ora -- dati/R_2696_1106.sgr 60 1000 100    # tocchi, blocchi, tempi (PARLA=1, DENS=0.5, SEME=3)
./vita.sh                                                   # i veicoli in fila, senza mondo
./foto.sh uscite/v vita_orelli --misura 640x360             # nel mondo vero
blender -b -t 2 -P strumenti/vita/traffico.py               # rifà risorse/vita/traffico.glb (pochi secondi); vivi.py per vivi.glb
```

## Stazione di Locarno

Auto e bus fermi sul piazzale usano gli stessi modelli del traffico (`sg_vita::ferme::della_stazione`) e si vedono sempre,
anche con il traffico a zero. Gli urti sono quelli già scritti nei dati. Lo snodato da 17,8 m è l'autobus normale più una
seconda cassa con il soffietto (`Mezzo::Coda`), che esiste solo lì. La destinazione la sceglie `caso`: pari "1 ASCONA",
dispari "315 VALLEMAGGIA". L'interno è finto, disegnato nello shader (`abitacolo` in `vita.wesl`).

## Lamiere del livello vicino

`strumenti/vita/lamiera.py` stende la carrozzeria come superficie liscia e ci taglia dentro il disegno: fari (incasso con
riflettore, due proiettori, freccia, vetro trasparente), fanali, griglia, cofano e porte. Le linee sono spigoli veri della
maglia, le normali vengono dalla superficie. Triangoli da vicino: auto 13-15 mila, furgone 14 mila, camion 11 mila, autobus
8 mila, scooter 7 mila.
