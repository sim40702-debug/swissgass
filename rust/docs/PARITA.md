# Parità con la 0.18.0

Tutto ciò che nella versione 0.18.0 si può vedere, sentire o fare, e a che punto è nella versione Rust.
Riletta sul codice il 28 dicembre 2026 (commit `0182b52`), senza compilare né avviare niente.

**Conto**: 282 voci. 275 fatte, 0 in corso, 0 da fare, 7 che non si fanno (con il perché).

**Come si legge**

- **Dove**: `file.js:riga` sta in `anteprima/src/`; `grafica/…` in `anteprima/src/grafica/`; `main.js`, `aggiornamenti.js`,
  `regioni_main.js`, `index.html` e `stile.css` in `anteprima/`. La riga è quella dove la regola comincia.
- **Tappa**: 1 = Locarno alla qualità finale con la SM 450; 2 = veicoli, cadute, telecamere, gamepad, audio, garage; 3 = tutto il
  Ticino, ponti, gallerie, ferrovie, funivie, dighe; 4 = mappe, ricerca, impostazioni, meteo, scaricamento, aggiornamenti;
  5 = rifinitura e installatori. HUD, schermata di caricamento e attribuzioni non sono nel piano: la loro tappa (1, 4 e 5) è una proposta.
- **Stato**: `fatto` = il codice c'è ed è collegato al gioco; **non** vuol dire che qualcuno l'abbia guardato o ascoltato.
  `in corso` = c'è una parte (è scritto quale manca). `da fare` = nel codice non c'è. I file Rust stanno in `rust/crates/`.

## Guida e fisica

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Accelerare | `moto.js:277`, `moto_modelli.js:94` | 3 + 14 × CV/kg, al massimo 11 m/s²; cala vicino alla velocità massima | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Freno davanti | `moto.js:288` | Da 7,5 a 11,5 m/s² secondo la moto; con la ruota davanti in aria non frena | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Freno dietro | `moto.js:289` | 40 % della forza del davanti | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Retromarcia a spinta | `moto.js:291` | Da fermi con S; al massimo 4 m/s (14 km/h) | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Freno motore | `moto.js:295` | 1,4 m/s² a gas chiuso | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Salite, discese e aria | `moto.js:302` | Gravità vera 9,81; resistenza 0,0012 × v² | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Sterzo che entra piano | `moto.js:250` | 3,5 al secondo: tutto lo sterzo in circa 0,3 s | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Piega in curva | `moto.js:492` | tan(piega) = forza laterale / g; massima da 37° (scooter) a 57° (Sport) | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Limite delle gomme | `moto.js:271` | Asfalto 1,05, prato 0,75; frenando resta meno presa (conta il 70 % della frenata) | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Perdita di aderenza in curva | `moto.js:403` | Si cade solo insistendo: sopra 90 km/h, o frenando sopra 50 km/h | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Presa diversa per fondo (Locarno) | `locarno.js:12` | Marciapiede 0,95, lastre 0,92, porfido 0,88, legno 0,80, ciottoli 0,78, ghiaia 0,62, massicciata 0,55 | 1 | fatto (`sg_fisica/src/suolo.rs`) |
| Vibrazione sui fondi irregolari | `locarno.js:14`, `moto.js:459` | Da 3 mm (porfido, legno) a 12 mm (massicciata) a 50 km/h | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Cordoli che si sentono (Locarno) | `moto.js:457` | Scalini da 4 a 40 cm assorbiti dalle sospensioni | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Derapata in moto | `moto.js:367` | Spazio + sterzo sopra 22 km/h; fino a 43° di traverso; gira fino al 60 % più stretto | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Impennata | `moto.js:335` | Shift sposta il peso 18 cm indietro; senza Shift la moto non impenna da sola (`moto.js:282`) | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Freno dietro in impennata | `moto.js:337` | A colpetti la tiene su, tenuto premuto la riporta giù | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Mappa impennate (tasto I) | `moto.js:323`, `gioco.js:516` | Col gas sale e resta a 41°, senza gas scende; tutte le moto, non la macchina; la scelta resta salvata | 1 | fatto (`sg_fisica/src/moto.rs`; tasto e salvataggio in `sg_gioco/src/tasti.rs`, si riprende in `app.rs`) |
| Stoppie | `moto.js:352` | E sposta il peso 25 cm avanti | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Salti su dossi e creste | `moto.js:447` | Si stacca se il suolo scende di oltre 25 cm, sopra 36 km/h | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Sospensioni | `moto.js:477` | In frenata il muso scende (fino a 0,06 rad), col gas si alza (0,035); all'atterraggio fino a 12 cm | 1 | fatto (`sg_fisica/src/moto.rs`, `sg_gioco/src/veicolo.rs`) |
| Guida fuori strada | `moto.js:263` | Velocità massima sul prato propria di ogni veicolo, da 30 a 95 km/h | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Nel lago si va piano | `moto.js:264` | Al massimo 3 m/s (11 km/h), sul pelo dell'acqua | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Rimbalzo piano contro le case | `moto.js:427` | Sotto 29 km/h si torna indietro al 20 % della velocità | 1 | fatto (`sg_fisica/src/moto.rs`) |
| Passare sotto i portici | `locarno.js:420` | Fermano solo i pilastri; portico profondo 3,2 m e alto 4 m | 1 | fatto (`sg_fisica/src/mondo/edifici.rs`) |
| Salire su piazze, marciapiedi, vie pedonali e pontili | `locarno.js:179`, `strade.js:2587` | Appoggi veri solo nella zona dettagliata di Locarno; circa 6 km di vie pedonali | 1 | fatto (`sg_fisica/src/mondo/mod.rs`) |
| Cambio automatico | `moto.js:101` | Si sale al 92 % della marcia, si scala sotto il 60 % | 1 | fatto (`sg_fisica/src/motore.rs`) |
| Tornare sulla strada (tasto R) | `gioco.js:528` | Strada più vicina, da fermi; funziona anche in galleria | 1 | fatto (`sg_fisica/src/simulatore.rs`) |
| Fermarsi al bordo della regione | `moto.js:412` | 5 m prima del bordo del terreno | 3 | fatto (`sg_fisica/src/moto.rs`; al bordo dei dati caricati) |
| Drift GT: guida | `auto.js:66` | Trazione dietro; gomme fino a 12,3 m/s² di lato su asfalto e 7,4 sul prato; più si va forte meno si sterza | 2 | fatto (`sg_fisica/src/auto.rs`; si sceglie nel garage, `sg_ui/src/regia.rs`) |
| Drift GT: freno a mano e gas in curva | `auto.js:87` | Presa dietro 0,35 col freno a mano, 0,78 con gas e sterzo pieni sopra 65 km/h | 2 | fatto (`sg_fisica/src/auto.rs`; si sceglie nel garage, `sg_ui/src/regia.rs`) |
| Drift GT: aiuto al controsterzo | `auto.js:77` | Senza freno a mano le ruote si raddrizzano da sole | 2 | fatto (`sg_fisica/src/auto.rs`; si sceglie nel garage, `sg_ui/src/regia.rs`) |
| Drift GT: testacoda | `auto.js:103` | Oltre 100° di traverso gira su se stessa e si ferma piano | 2 | fatto (`sg_fisica/src/auto.rs`; si sceglie nel garage, `sg_ui/src/regia.rs`) |

## Veicoli e garage

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| MRW SM 450 | `moto_modelli.js:19` | 60 CV, 128 kg, 180 km/h; prato 70; due scarichi, rossa e nera | 1 | fatto (`sg_fisica/src/scheda.rs`, modello nuovo in `rust/risorse/moto/sm450.glb`) |
| MRW SM 690 | `moto_modelli.js:9` | 74 CV, 150 kg, 195 km/h; prato 60; è la moto di partenza della 0.18.0 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/sm690.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Strada 700 | `moto_modelli.js:29` | 75 CV, 195 kg, 205 km/h; prato 35 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/strada700.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Naked 890 | `moto_modelli.js:39` | 115 CV, 185 kg, 230 km/h; prato 40 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/naked890.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Sport 1000 RR | `moto_modelli.js:49` | 205 CV, 200 kg, 360 km/h; prato 30 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/sport1000.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Enduro 450 | `moto_modelli.js:59` | 55 CV, 115 kg, 150 km/h; prato 95 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/enduro450.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Scooter 125 | `moto_modelli.js:79` | 15 CV, 140 kg, 105 km/h; prato 30; marcia unica | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/moto/scooter125.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| MRW Drift GT | `moto_modelli.js:69` | 340 CV, 1280 kg, 250 km/h; prato 60 | 2 | fatto (`sg_fisica/src/scheda.rs`, modello `rust/risorse/auto/driftgt.glb` caricato da `sg_gioco/src/veicolo.rs`, voce in `sg_audio/src/carte.rs`) |
| Finestra del garage (tasto G, pulsante) | `garage.js:32` | 8 schede; un clic cambia veicolo sul posto, da fermi | 2 | fatto (`sg_ui/src/pagine.rs`, cambio in `sg_gioco/src/interfaccia.rs`; in più i colori delle parti) |
| Barre di confronto | `garage.js:27` | Accelerazione, velocità, agilità, frenata, fuoristrada, da 1 a 10 | 2 | fatto (`sg_ui/src/pagine.rs`) |
| Veicolo ricordato | `garage.js:18` | Si riparte con l'ultimo scelto | 2 | fatto (lo scrive `sg_ui/src/regia.rs`, lo legge `sg_gioco/src/app.rs`) |
| Pilota sul veicolo | `modelli3d.js:10` | Un pilota per ogni moto, posizione propria (casco da cross o integrale) | 2 | in corso (`sg_gioco/src/veicolo.rs`: su ogni veicolo con la posizione giusta, presa dal file del modello; il pilota è uno solo, `pilota.glb`: manca il casco diverso secondo la moto) | fatto (`sg_gioco/src/modello.rs`: casco da cross su SM ed enduro, `pilota_strada.glb` con casco integrale sulle altre moto, sullo scooter e in macchina) |
| Ruote che girano, manubrio che sterza | `moto.js:511` | Sterzo molto visibile da fermi, poco in velocità | 1 | fatto (`sg_gioco/src/veicolo.rs`) |
| Ruote della macchina | `auto.js:157` | Quattro ruote che girano, le due davanti sterzano | 2 | fatto (`sg_gioco/src/veicolo.rs`; gira anche il volante) |

## Comandi

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Guida da tastiera | `gioco.js:149` | Frecce o WASD, Spazio, Shift, E | 1 | fatto (`sg_gioco/src/guida.rs`) |
| C telecamera, R strada, I impennate, T ora | `gioco.js:172` | Non valgono mentre si scrive in una ricerca | 1 | fatto (`sg_gioco/src/tasti.rs`) |
| M suono sì/no | `audio.js:103` | La scelta resta salvata | 2 | fatto (`sg_gioco/src/tasti.rs`) |
| F11 schermo intero | `gioco.js:160` | | 1 | fatto (`sg_gioco/src/tasti.rs`, `qualita.rs`) |
| F mostra gli FPS | `prestazioni.js:16` | | 1 | fatto (`sg_gioco/src/diagnosi.rs`) |
| G, P/N, K, H, Esc aprono le finestre | `garage.js:75`, `partenza.js:457`, `cantone.js:586`, `impostazioni.js:282` | Garage, mappa, Ticino, comandi, impostazioni; Esc chiude anche mappe e lista dei comandi | 4 | fatto (`sg_ui/src/regia.rs`; Esc apre il menu, da lì le impostazioni; in più V per le foto) |
| Lista dei comandi (tasto H) | `index.html:158` | Tabella dei tasti, si apre anche dalle Impostazioni | 4 | fatto (`sg_ui/src/pagine.rs`; i tasti si possono cambiare, `tasti.rs`) |

## Telecamere

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Vista da dietro | `gioco.js:192` | 7 m dietro, 2,8 m in alto, campo 65° | 1 | fatto (`sg_gioco/src/occhio.rs`: 6,2 m e 2,35 m, il campo si allarga con la velocità) |
| Vista alta | `gioco.js:194` | 22 m dietro, 10 m in alto | 1 | fatto (`sg_gioco/src/occhio.rs`) |
| Vista dal casco | `gioco.js:222` | Campo 80°, il pilota non si disegna, la vista piega con la moto (70 %) | 1 | fatto (`sg_gioco/src/occhio.rs`; altezza degli occhi propria di ogni veicolo, campo 78°, la vista piega al 58 %, restano visibili braccia e mani) |
| Prima persona in macchina | `modelli3d.js:120` | Occhi 68 cm sopra il sedile, sguardo più dritto | 2 | fatto (`sg_gioco/src/occhio.rs`; altezza degli occhi dal file del modello) |
| Telecamera bassa in galleria | `gioco.js:198` | 6 m dietro, 2,2 m in alto, senza ritardo | 1 | fatto (`sg_gioco/src/occhio.rs`) |
| Non entra nel terreno né nelle case | `gioco.js:239` | 1,5 m sopra il terreno; si ferma prima del muro | 1 | fatto (`sg_gioco/src/occhio.rs`; 1 m sopra il suolo) |
| Inseguimento morbido | `gioco.js:257` | Salta subito al posto giusto se è lontana più di 60 m | 1 | fatto (`sg_gioco/src/occhio.rs`) |

## Cadute

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Ribaltarsi in impennata | `moto.js:360` | Oltre 74° | 2 | fatto (`sg_fisica/src/moto.rs`) |
| Volare avanti in stoppie | `moto.js:361` | Oltre 54° | 2 | fatto (`sg_fisica/src/moto.rs`) |
| Highside | `moto.js:393` | Sopra 119 km/h con più di 26° di traverso | 2 | fatto (`sg_fisica/src/moto.rs`) |
| Schianto contro una casa | `moto.js:428`, `auto.js:124` | Moto da 29 km/h, macchina da 40 km/h | 2 | fatto (`sg_fisica/src/moto.rs`, `auto.rs`) |
| Schianto contro la montagna | `moto.js:139` | Pendenza oltre 52° e 30 cm di gradino, sopra 22 km/h; vale 1,8 volte la velocità | 2 | fatto (`sg_fisica/src/moto.rs`, `auto.rs`) |
| Atterraggio troppo duro | `moto.js:469` | Oltre 11 m/s verso il basso | 2 | fatto (`sg_fisica/src/moto.rs`) |
| Il pilota vola via | `moto.js:148` | Capriola in avanti, rimbalza, striscia, resta sdraiato | 2 | fatto (`sg_fisica/src/volo.rs`, `sg_gioco/src/veicolo.rs`) |
| La moto scivola a terra e poi si riparte | `moto.js:227` | 3 s a terra, 2,5 la macchina, 4 da morti; si riparte dalla strada più vicina | 2 | fatto (`sg_fisica/src/moto.rs`, `simulatore.rs`) |
| Scritta con motivo e velocità | `danni.js:36` | Al centro, finché si è a terra | 2 | fatto (`sg_ui/src/hud.rs`; la velocità si legge solo da 30 km/h in su) |
| Vista annebbiata da feriti | `danni.js:37` | Da 30 a 75 km/h; bordi rossi e sfocatura, passa in circa 20 s | 2 | fatto (`sg_fisica/src/danni.rs` → `sg_gioco/src/contorno.rs` → `finale.wesl`) |
| Morte: schermo nero | `danni.js:32` | Da 75 km/h; 4 s, poi si riparte con la vista pulita | 2 | fatto (`sg_gioco/src/interfaccia.rs`, `sg_ui/src/hud.rs`) |

## Strade e opere

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Rete stradale vera, tutta percorribile | `strade.js:1109` | OpenStreetMap; quote uniche agli incroci, pendenza massima 22 %, 7 % sulle strade veloci | 1 | fatto (`sg_forme/src/rete.rs`; quote calcolate dal codice della 0.18.0 alla conversione) |
| Asfalto con usura | `strade.js:1509`, `strade.js:2521` | Carreggiate consumate, crepe, toppe, tombini di ghisa, caditoie accanto al cordolo | 1 | fatto (`sg_forme/src/strade.rs`, `strada.wesl`) |
| Acciottolato e sterrato | `strade.js:1595`, `strade.js:1636` | Dove OpenStreetMap li indica; guide di granito, erba in mezzo allo sterrato | 1 | fatto (`sg_forme/src/strade.rs`, `strada.wesl`) |
| Mezzeria, corsie e righe di bordo | `strade.js:2445` | 3 m sì e 3 no; strade veloci 6 sì e 12 no; si fermano agli incroci; vernice consumata | 1 | fatto (`strada.wesl`) |
| Strade senza righe e senza marciapiedi | `strade.js:2293` | Dove i dati lo dicono e nei nuclei di valle | 1 | fatto (`sg_forme/src/strade.rs`) |
| Incroci con angoli raccordati | `incroci.js:62` | Curva di 3,5–9 m tra i bordi; cordolo e marciapiede girano l'angolo | 1 | fatto (`sg_forme/src/rete.rs`, `strade.rs`) |
| Marciapiedi con cordolo | `strade.js:1764` | 12 cm; solo nelle zone abitate, più stretti dove c'è un muro | 1 | fatto (`sg_forme/src/strade.rs`) |
| Banchine di terra e ghiaia | `strade.js:1866` | 50 cm tra asfalto e prato, fuori dal centro | 1 | fatto (`strada.wesl`: bordo che si sbriciola) |
| Rotonde: isola centrale erbosa | `strade.js:1927` | Solo per un anello chiuso e rotondo; quelle enormi tengono il terreno vero | 1 | fatto (`sg_forme/src/strade.rs`) |
| Rotonde: isole spartitraffico all'entrata | `incroci.js:186` | Sui rami a due sensi | 1 | fatto (`sg_forme/src/strade.rs`) |
| Frecce di corsia | `incroci.js:335` | Solo dove OpenStreetMap ha `turn:lanes` | 3 | da fare (il campo c'è in `sg_dati/src/formato.rs`; nei pacchetti pubblicati è vuoto, vedi `DECISIONI.md`) | no: nei dati pubblicati il campo `turn:lanes` è vuoto, le frecce sarebbero inventate |
| Linee di STOP | `dettagli.js:182` | Dove i dati hanno lo stop o il semaforo | 1 | fatto (`sg_forme/src/strade.rs`: stop e semafori) |
| Linee di precedenza | `incroci.js:278` | Denti di squalo; anche all'entrata delle rotonde | 1 | fatto (`sg_forme/src/strade.rs`: triangoli, anche alle rotonde) |
| Strisce pedonali gialle | `dettagli.js:245` | Posizioni di OpenStreetMap; larghe 50 cm, lunghe 3 m | 1 | fatto (`sg_forme/src/strade.rs`; lunghe 4 m) |
| Cartello STOP | `segnali.js:43` | Ottagono; a destra di chi va verso l'incrocio, mai sull'asfalto o in un muro | 1 | fatto (`sg_forme/src/arredo/posti.rs`, messo nel mondo da `sg_mondo/src/arredo.rs`) |
| Cartello dare precedenza | `segnali.js:58` | Triangolo con la punta in basso; anche 14 m prima delle rotonde | 1 | fatto (`sg_forme/src/arredo/posti.rs`; 9 m prima delle rotonde) |
| Cartello strada con precedenza | `segnali.js:74` | Rombo giallo ai bordi dei paesi | 1 | fatto (`sg_forme/src/arredo/posti.rs`: 22 m dopo il cartello di ogni paese) |
| Limite 50 e Zona 30 | `segnali.js:88` | 50 agli ingressi dei paesi, Zona 30 nelle vie residenziali | 1 | fatto (`sg_forme/src/arredo/posti.rs`: il 50 è sotto il cartello di ogni paese) |
| Cartello rotonda | `segnali.js:115` | Cerchio blu con tre frecce | 1 | fatto (`sg_forme/src/arredo/posti.rs`; sullo stesso palo della precedenza) |
| Cartello attenzione pedoni | `arredo.js:270` | Davanti alle strisce | 1 | fatto (`sg_forme/src/arredo/posti.rs`; non dove c'è il semaforo) |
| Cartello con il nome del paese | `arredo.js:288` | A 650 m dal centro delle città, 500 m delle cittadine, 380 m dei paesi | 1 | fatto (`posti.rs` e `nomi` in `sg_forme/src/arredo/opere.rs`: città, cittadine e paesi; le frazioni no) |
| Semafori | `dettagli.js:231` | Solo luci: nessuna regola e nessun traffico | 1 | fatto (`sg_forme/src/arredo/semafori.rs`, `sg_mondo/src/arredo.rs`; il traffico li rispetta) |
| Lampioni | `dettagli.js:223` | Alti 6 m, posizioni di OpenStreetMap | 1 | fatto (`sg_forme/src/lampioni.rs`; posizioni a passo regolare, non quelle dei dati) |
| Panchine, cestini, pensiline | `arredo.js:226` | Lungo le strade abitate, ogni 45–120 m, fuori dalle zone industriali | 1 | fatto (`sg_forme/src/arredo/posti.rs`; le panchine sono solo quelle vere di OpenStreetMap) |
| Guardrail | `strade.js:1463` | Dove a lato si scende di oltre 1,5 m; montanti, da vicino doppia onda | 1 | fatto (`sg_forme/src/strade.rs`) |
| Muretti di sasso | `strade.js:1346` | Sulle stradine di valle, dal lato del vuoto | 3 | fatto (`sg_forme/src/strade.rs`) |
| Muri di sostegno | `strade.js:1423` | Dal bordo della strada fino al terreno; sasso, cemento sulle strade veloci | 1 | fatto (`sg_forme/src/strade.rs`) |
| A13: corsie affiancate, larghezze che cambiano in 45 m, spartitraffico asfaltato | `strade.js:845`, `strade.js:1014` | Le due carreggiate alla stessa quota | 3 | fatto (`sg_forme/src/strade.rs`, dai dati convertiti) |
| Barriera centrale New Jersey | `strade.js:1366` | Tra carreggiate in senso opposto | 3 | fatto (`sg_forme/src/strade.rs`) |
| Ponti: impalcato, cordolo e ringhiera | `strade.js:1309` | Ringhiera d'acciaio sulle strade a due corsie, parapetto di sasso sui ponti stretti | 3 | fatto (`sg_forme/src/strade.rs`) |
| Piloni dei ponti | `opere.js:206` | Uno ogni 28 m circa, se il ponte è alto più di 3 m | 3 | fatto (`sg_forme/src/arredo/opere.rs`) |
| Gallerie: tubo ad arco | `opere.js:168` | Alto 5 m; 4,2 m i sottopassi sotto gli 80 m | 3 | fatto (`sg_forme/src/arredo/opere.rs`, chiamato da `sg_mondo/src/arredo.rs`) |
| Portali delle gallerie | `opere.js:55` | Facciata di cemento, cornice, muri d'ala | 3 | fatto (`sg_forme/src/arredo/opere.rs`) |
| Luce in fondo alla galleria, fuori non si disegna niente | `grafica/gallerie.js:230` | Il mondo torna quando ci si avvicina all'uscita | 3 | fatto (`sg_mondo/src/arredo.rs`: oltre 1200 m dagli imbocchi non si disegna il mondo di fuori; Mappo-Morettina, Gottardo) |
| Paravalanghe | `opere.js:115` | Soletta a 4,8 m, muro a monte, pilastri verso valle ogni 5 m | 3 | fatto (`sg_forme/src/arredo/opere.rs`) |

## Terreno

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Rilievo vero swisstopo | `terreno.js:162` | Un punto ogni 4 m circa; più rado da lontano | 1 | fatto (`sg_forme/src/terreno.rs`, `sg_mondo/src/pezzi.rs`) |
| Terreno che segue le strade | `strade.js:548` | Sta 15 cm sotto l'asfalto; scarpate dolci ai lati | 1 | fatto (nei dati convertiti) |
| Colori dalle foto aeree a 2 m | `terreno.js:438` | Raggio 3, 4,5, 6 e 8 km secondo la qualità; senza foto colori calcolati | 1 | fatto (`sg_mondo/src/mappe.rs`, `suolo.wesl`) |
| Foto aeree di dettaglio a 0,5 m | `terreno_hd.js:97` | 4 riquadri da 500 m attorno; pacchetto a parte mai pubblicato | 3 | da fare | no: il pacchetto non è mai stato pubblicato e da vicino il terreno ha già i suoi materiali; peserebbe molti GB |
| Erba, sottobosco, terra, ghiaia e roccia da vicino | `terreno.js:27` | Roccia sui versanti ripidi, bancate visibili da lontano | 1 | fatto (`terreno.wesl`, `suolo.wesl`) |
| Parchi, prati e campi sportivi | `terreno.js:241`, `uso_suolo.js:20` | Prato curato nei parchi e nei campi | 1 | fatto (`suolo.wesl`) |
| Montagne oltre la regione | `sfondo.js:17` | Rilievo del cantone fino a 22 km attorno, un punto ogni 250 m | 1 | fatto (`sg_mondo/src/orizzonte.rs`; tutto il cantone) |
| Città e strade principali lontane | `lontano.js:99` | Sagome da 250 m oltre il limite delle case vere; non in Bassa | 3 | in corso (`sg_mondo/src/case.rs`: le case si vedono fino a circa 8 km; le strade si disegnano fino a 1,1 km, `pezzi.rs`, più lontano resta solo la foto aerea) | fatto (`sg_mondo/src/case.rs` fino a circa 8 km; autostrade, principali e secondarie fino a 6 km, `sg_mondo/src/pezzi.rs`) |

## Edifici

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Edifici con contorno e altezza veri | `edifici.js:138` | OpenStreetMap; costruiti a pezzi vicino alla moto | 1 | fatto (`sg_forme/src/edifici/casa.rs`, `sg_mondo/src/case.rs`) |
| Nessuna casa sull'asfalto | `edifici.js:77` | Si toglie se tocca la carreggiata; a Locarno si stringe la strada (`locarno.js:440`) | 1 | fatto (nei dati convertiti) |
| Carattere diverso per ogni paese | `luoghi.js:24` | Colori, facciate, balconi, palme; i paesi noti a mano, gli altri dal nome | 1 | fatto (`sg_forme/src/edifici/luoghi.rs`) |
| Quartieri riconosciuti | `edifici.js:169` | Storico, commerciale, industriale, residenziale, periferia, in celle da 80 m | 1 | fatto (`sg_forme/src/edifici/stile.rs`) |
| Facciate sempre diverse | `facciate.js:813` | 9 tipi, 4 varianti per finestra: persiane, tende, avvolgibili, fioriere | 1 | fatto (`sg_forme/src/edifici/facciata.rs`; 12 famiglie di case) |
| Rilievo vero da vicino | `grafica/edifici_rilievo.js:23` | Davanzali, cornici, persiane, porte, gronde, pluviali; in Alta fino a 150 m, non in Bassa | 1 | fatto (`sg_forme/src/edifici/muri.rs`, `tetto.rs`) |
| Balconi con ringhiera | `edifici.js:818` | Da 3 piani in su; pieni sui moderni, di ferro sugli storici | 1 | fatto (`sg_forme/src/edifici/muri.rs`) |
| Tende da sole | `grafica/edifici_facciate.js:204` | Sulle finestre moderne e sui negozi | 1 | fatto (`sg_forme/src/edifici/muri.rs`) |
| Negozi al piano terra | `facciate.js:631` | Vetrina, porta, tenda, insegna senza scritta | 1 | fatto (`sg_forme/src/edifici/insegne.rs`; insegne con nomi inventati) |
| Portici di Piazza Grande | `locarno_disegno.js:372` | Archi e pilastri ogni 4,2 m, vetrine in fondo, tinte alternate | 1 | fatto (`sg_forme/src/edifici/casa.rs`) |
| Altezze, tetti e colori misurati (Locarno) | `locarno.js:366` | Da swissSURFACE3D | 1 | fatto (nei dati, `sg_forme/src/edifici/casa.rs`) |
| Tetti a falde, a padiglione e piatti | `edifici.js:902` | Coppi, piode, lamiera, ghiaia; gronda 50 cm | 1 | fatto (`sg_forme/src/edifici/tetto.rs`) |
| Comignoli, abbaini, pannelli solari, impianti, antenne | `edifici.js:845`, `grafica/edifici_facciate.js:293` | Si vedono solo da vicino | 1 | fatto (`sg_forme/src/edifici/sopra.rs`) |
| Chiese e campanili | `edifici.js:544` | Falde sulla pianta vera, guglia sul campanile | 1 | fatto (`sg_forme/src/edifici/stile.rs`, `casa.rs`) |
| Rustici delle valli | `edifici.js:720` | Sasso o intonaco, piani da 2,6 m, tetto in piode; i muri partono dal terreno vero | 3 | fatto (`sg_forme/src/edifici/casa.rs`) |
| Ruderi | `edifici.js:749` | Muri sbrecciati senza tetto | 3 | fatto (`sg_forme/src/edifici/casa.rs`) |

## Vegetazione

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Boschi | `alberi.js:85` | Dove li indica OpenStreetMap; fino a 1 albero ogni 100 m² circa, raggio 450–1600 m secondo la qualità | 1 | fatto (`sg_mondo/src/verde_posti.rs`, disegno in `sg_grafica/src/verde.rs`; oltre 1,2 km macchie di alberi fino a 10 km) |
| Specie vere secondo quota e luogo | `grafica/natura_bosco.js:23` | Castagno, faggio, betulla, abete, larice, tiglio, platano, cipresso, palma, nocciolo, alloro; conifere sopra 1100 m | 1 | fatto (`sg_mondo/src/verde_posti.rs`; in più robinia e oleandro) |
| Alberi singoli mappati | `alberi.js:119` | Viali e piazze; a Locarno la specie vera | 1 | fatto (`sg_mondo/src/verde_posti.rs`; a Locarno la specie segue il tipo scritto nei dati) |
| Viali, giardini e palme nei paesi | `alberi.js:139` | Dipendono dal carattere del paese; palme vicino al lago | 1 | fatto (`sg_mondo/src/verde_posti.rs`) |
| Alberi di parchi e cimiteri | `alberi.js:155` | Radure nei parchi, cipressi nei cimiteri, niente sui campi sportivi | 1 | fatto (`sg_mondo/src/verde_posti.rs`) |
| Niente alberi sulla strada | `alberi.js:56` | Almeno 3,5 m dall'asfalto nei boschi | 1 | fatto (`sg_mondo/src/verde_posti.rs`) |
| Alberi che si muovono al vento | `grafica/natura_materiale.js:6` | Foglie che tremano, luce che le attraversa | 1 | fatto (`verde.wesl`, `fogliame.wesl`) |
| Alberi lontani | `grafica/natura_impostor.js:1` | Una foto dell'albero da 8 lati; passaggi a puntini, senza scatti | 1 | fatto (`sg_grafica/src/verde.rs`, immagini in `rust/risorse/natura.sgn`) |
| Erba attorno alla moto | `erba.js:63` | Raggio 30, 40 e 55 m (di più con i preset nuovi), niente in Bassa | 1 | fatto (`sg_mondo/src/verde_posti.rs`, `sg_grafica/src/verde.rs`; circa 62 m, di più o di meno secondo la qualità, poca anche in Bassa) |
| Erbe alte con fiori, felci nel bosco | `erba.js:88` | A chiazze nei prati; felci solo nel bosco | 1 | fatto (`sg_forme/src/piante/erba.rs`, `sg_mondo/src/verde_posti.rs`) |
| Massi, ghiaioni e tronchi caduti | `grafica/istanze_natura.js:32` | Vicino ai torrenti e sui versanti; almeno 4 m dalla strada, non fermano la moto; non in Bassa | 3 | fatto (`sg_mondo/src/verde_posti.rs`: massi, ceppi, tronchi, rive; non fermano la moto) |

## Acqua

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Lago Maggiore con onde | `terreno.js:418`, `onde.js:92` | Superficie piatta, un po' trasparente a riva | 1 | fatto (`sg_mondo/src/acque.rs`, `acqua.wesl`) |
| Riflesso di case, monti e luci sull'acqua | `grafica/riflessi_planari.js:33` | Da Media in su, solo sulle acque piane inquadrate | 1 | fatto (`acqua.wesl`: ciò che è sullo schermo più il profilo dei monti) |
| Riva con ghiaia bagnata e schiuma | `grafica/riflessi_riva.js:1` | Contorno morbido; entro 900 m | 1 | fatto (`acqua.wesl`, `suolo.wesl`) |
| Fiumi larghi, stagni e laghetti | `acqua.js:71` | Contorni di OpenStreetMap | 1 | fatto (`sg_forme/src/acque.rs`) |
| Torrenti | `acqua.js:94` | Nastri che seguono il terreno, 25 cm sopra | 1 | fatto (`sg_forme/src/acque.rs`; scorrono in discesa) |
| Lago di Vogorno pieno | `acqua.js:25` | 4 m sotto il coronamento della diga; riflette la scena | 3 | fatto (`sg_mondo/src/acque.rs`) |

## Cielo e meteo

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Sole e cielo per ogni ora | `ambiente.js:282` | Sole vero di Locarno, data fissa di fine estate; alba e tramonto colorati | 1 | fatto (`sg_grafica/src/ambiente.rs`, `cielo.rs`; il sole segue anche il mese) |
| Luna e stelle | `ambiente.js:164` | 1400 stelle, luna opposta al sole, dietro ai monti | 1 | fatto (`volta.wesl`) |
| Nuvole che si muovono | `ambiente.js:223` | Piano a 1500 m più cirri; si possono spegnere | 1 | fatto (`sg_grafica/src/nuvole.rs`: volumetriche) |
| Ora scelta (T, cursore, menu) | `gioco.js:175`, `impostazioni.js:222` | T salta tra 7:30, 12:30, 18:24 e 22:30; il menu ha alba, mattina, mezzogiorno, 14:00, tramonto, notte; resta salvata, all'inizio 14:00 | 4 | fatto (`sg_gioco/src/tasti.rs`; cursore in `sg_ui/src/voci.rs`, al posto dei nomi "alba", "mattina"…) |
| Il tempo scorre | `ambiente.js:322` | Un giorno in 8 minuti | 4 | fatto (`sg_grafica/src/ambiente.rs`, casella in `sg_ui/src/voci.rs`) |
| 8 tipi di meteo | `ambiente.js:33` | Sereno, parzialmente nuvoloso, nuvoloso, nebbia, pioggia leggera e intensa, neve leggera e intensa; passaggio dolce | 4 | fatto (`sg_grafica/src/ambiente.rs`, scelta in `sg_ui/src/voci.rs`) |
| Meteo automatico | `ambiente.js:501` | Cambia ogni 10 minuti veri secondo il mese | 4 | fatto (`sg_grafica/src/ambiente.rs`, scelta in `sg_ui/src/voci.rs`) |
| Pioggia | `precipitazioni.js:60` | Strisce attorno alla telecamera, da 2500 a 12000 gocce secondo la qualità; vento più forte col maltempo | 1 | fatto (`caduta.wesl`, `sg_grafica/src/effetti.rs`; fino a 9000, non cade sotto i tetti) |
| Neve che cade | `precipitazioni.js:75` | Fiocchi che ondeggiano | 1 | fatto (`caduta.wesl`) |
| In galleria non piove | `gioco.js:557` | Passaggio dolce | 3 | fatto (`sg_gioco/src/contorno.rs`, `sg_mondo/src/arredo.rs`) |
| Pioggia o neve secondo quota e mese | `ambiente.js:527` | Nevica da 450 m in gennaio a 2900 m in estate; sotto piove; mese del computer; si può togliere "Meteo realistico" | 4 | fatto (`sg_grafica/src/ambiente.rs`, quota da `sg_gioco/src/contorno.rs`; il mese si sceglie nel menu, all'inizio agosto, non è quello del computer) |
| Strade che si bagnano e si asciugano | `ambiente.js:543`, `meteo_shader.js:46` | Più scure e lucide; si asciugano in qualche minuto | 1 | fatto (`sg_grafica/src/ambiente.rs`, `strada.wesl`) |
| Pozzanghere | `grafica/riflessi_strada.js:34` | Specchi d'acqua con i cerchi delle gocce | 1 | fatto (`strada.wesl`) |
| Neve a terra | `ambiente.js:552`, `meteo_shader.js:55` | Si accumula e si scioglie; sulla strada resta visibile l'asfalto | 1 | fatto (`suolo.wesl`, `strada.wesl`, `casa.wesl`) |
| Neve permanente in quota | `ambiente.js:66` | Da 1300 m in gennaio a 3150 m in luglio | 1 | fatto (`sg_grafica/src/ambiente.rs`, `suolo.wesl`) |
| Foschia su lago e valli | `ambiente.js:419` | Più fitta col sole basso e al mattino | 1 | fatto (`sg_grafica/src/ambiente.rs`, `mondo.wesl`) |
| Raggi di luce tra alberi e case | `grafica/volumetrica.js:176` | Da Media in su; oggi si vedono poco | 1 | fatto (`sg_grafica/src/foschia.rs`, `foschia.wesl`) |

## Luci

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Finestre accese di notte | `facciate.js:1024` | Ogni stanza la sua luce; 55 % delle case, 80 % degli uffici, 22 % dei rustici | 1 | fatto (`vetro.wesl`: stanze vere dietro i vetri; `casa.wesl` da lontano) |
| Vetrine e insegne accese | `grafica/emissive_scala.js:18`, `edifici.js:256` | Luce sul marciapiede davanti | 1 | fatto (`vetro.wesl`, `sg_mondo/src/case.rs`) |
| Lampioni accesi con luce a terra | `arredo.js:189`, `grafica/emissive_chiazze.js:1` | Si vedono come puntini fino a lontano | 1 | fatto (`sg_mondo/src/luci.rs`) |
| Lampioni che illuminano moto e muri | `grafica/emissive_luci.js:15` | 0, 1, 2 o 4 luci vere secondo la qualità | 1 | fatto (`sg_mondo/src/luci.rs`; da 8 a 64) |
| Lampioni con l'alone nella nebbia | `grafica/volumetrica.js:129` | 4 in Alta, 6 in Ultra, entro 60 m | 1 | fatto (`foschia.wesl`; da lontano `sg_mondo/src/arredo.rs`) |
| Faro della moto | `gioco.js:296` | Illumina la strada solo al buio; la lampada è accesa anche di giorno | 1 | fatto (`sg_gioco/src/veicolo.rs`, `luce.wesl`) |
| Luce di posizione e stop | `grafica/emissive_moto.js:28` | Lo stop si accende quando si rallenta oltre 3,5 m/s² | 1 | fatto (`sg_gioco/src/veicolo.rs`; segue i freni) |
| Semafori con rosso, giallo e verde | `grafica/emissive_semafori.js:11` | Ciclo di 46 s: verde 19, giallo 3, rosso 24; strade che si incrociano in fase opposta | 1 | fatto (`arredo_ciclo.wesl`, `sg_mondo/src/arredo.rs`; luce vera degli 8 più vicini) |
| Cartelli che riflettono il faro | `grafica/emissive_cartelli.js:10` | Si leggono da lontano di notte | 1 | fatto (`arredo.wesl`) |
| Lampade e luce nelle gallerie | `opere.js:192` | Una ogni 24 m circa; accese sempre | 3 | fatto (`sg_forme/src/arredo/opere.rs`, `strada.wesl`; una ogni 12 m) |
| Luci delle città lontane | `grafica/emissive_lontano.js:10` | Non in Bassa | 1 | fatto (`casa.wesl`) |
| Finestrini accesi di treni e cabine | `grafica/emissive_semafori.js:66` |  | 3 | fatto (`arredo.wesl`, `sg_forme/src/arredo/mezzi.rs`) |

## Effetti

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Fumo delle gomme | `particelle.js:128` | In derapata | 1 | fatto (`sg_gioco/src/sbuffi.rs`) |
| Polvere fuori strada | `particelle.js:136` | Sopra 14 km/h | 1 | fatto (`sg_gioco/src/sbuffi.rs`) |
| Spruzzi sul bagnato | `particelle.js:145` | Sopra 43 km/h | 1 | fatto (`sg_gioco/src/sbuffi.rs`) |
| Segni neri delle gomme | `gioco.js:595`, `segni.js:35` | Derapata oltre 6°, sopra 11 km/h; 3000 segni, poi si riusano i vecchi; due strisce per la macchina | 1 | fatto (`sg_fisica/src/segni.rs`, `sg_grafica/src/effetti.rs`) |
| Fiammelle agli scarichi | `gioco.js:580`, `modelli3d.js:139` | Solo SM 450, a ogni scoppio in rilascio | 1 | fatto (`sg_gioco/src/sbuffi.rs`; per ora su ogni moto) |
| Ombre del sole | `ambiente.js:442` | Da 40 a 75 m attorno alla moto; spente in Bassa | 1 | fatto (`sg_gioco/src/occhio.rs`, `qualita.rs`; fino a 220 m, più quelle dei monti; accese anche in Bassa) |
| Riflessi del cielo su vernice e metalli | `gioco.js:126` | Più forti che sul resto del mondo | 1 | fatto (`carrozzeria.wesl`) |
| Riflessi sull'asfalto bagnato | `grafica/riflessi_strada.js:88` | Da Media in su | 1 | fatto (`luce.wesl`) |
| Bagliore delle luci | `grafica/bagliore.js:24` | Non in Bassa | 1 | fatto (`sg_gioco/src/occhio.rs`) |
| Ombre di contatto | `postprocesso.js:32` | Non in Bassa | 1 | fatto (`luce.wesl`) |
| Correzione colore | `grafica/colore_look.js:15` | Look diverso per giorno, tramonto, notte, brutto tempo e galleria | 1 | fatto (`sg_grafica/src/look.rs`) |
| L'occhio si abitua in galleria | `grafica/colore_look.js:28` | Tra 6 e 80 m dall'uscita | 3 | fatto (`sg_grafica/src/ambiente.rs`, `sg_mondo/src/arredo.rs`; dal portale, non dai metri che mancano all'uscita) |
| Vignettatura | `grafica/colore.js:30` | Circa −20 % di luce negli angoli | 1 | fatto (`finale.wesl`; non si può spegnere) |
| Grana | `grafica/colore.js:24` | Più forte di notte | 1 | fatto (`finale.wesl`; spenta se non la si accende; non è più forte di notte) |
| Bordi lisci | `postprocesso.js:23` | MSAA 4x da Media, FXAA da Alta | 1 | fatto (`sg_grafica/src/temporale.rs`) |

## Stazione e Locarno

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Piazza Grande e altre piazze pavimentate | `locarno_disegno.js:152` | Ciottoli con guide di granito, porfido, lastre | 1 | fatto (`sg_forme/src/piazze.rs`, `superficie.wesl`) |
| Vie pedonali e passeggiata | `locarno_disegno.js:175` | Con lo spessore del bordo | 1 | fatto (`sg_forme/src/piazze.rs`) |
| Pontili del lungolago | `locarno.js:85` | Assi di legno su pali, ci si guida sopra | 1 | fatto (`sg_forme/src/piazze.rs`) |
| Muri sotto le vie pedonali più alte della strada | `locarno_disegno.js:206` | Da 45 cm a 8 m di dislivello; non fermano la moto | 1 | fatto (`sg_forme/src/arredo/opere.rs`) |
| Siepi, ringhiere, guardrail e muri veri | `locarno_disegno.js:297` | Si vedono ma non fermano la moto | 1 | fatto (`sg_forme/src/strade.rs`) |
| Panchine, cestini, dissuasori e fontane veri | `locarno_disegno.js:275` | Posizioni di OpenStreetMap | 1 | fatto (`sg_forme/src/arredo/posti.rs`) |
| Edificio della stazione | `stazione_disegno.js:256` | Due torri, cinque arcate, ali con balaustra, scalinata | 1 | fatto (`sg_forme/src/arredo/stazione.rs`, chiamato da `sg_mondo/src/arredo.rs`) |
| Orologi che segnano l'ora del gioco | `stazione_disegno.js:999` | Sulla torre est e sui marciapiedi | 1 | fatto (`sg_forme/src/arredo/stazione.rs`, lancette in `arredo.wesl`) |
| Tettoie, galleria sulla piazza, colonne | `stazione_disegno.js:398` | Accese di notte; le colonne fermano la moto | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Marciapiedi e massicciata percorribili | `stazione.js:73` | Ci si sale in moto | 1 | fatto (`sg_forme/src/piazze.rs`, `sg_fisica/src/mondo/mod.rs`) |
| Binari, scambi, respingenti, linea aerea | `stazione_disegno.js:566` | Sette binari; quote vere | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Treni fermi | `stazione_disegno.js:750`, `stazione.js:163` | 4 carrozze al binario 3, 8 al binario 2; marchio inventato GAS GAS GAS | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Bus fermi | `stazione_disegno.js:794`, `stazione.js:175` | 3 bus, nomi inventati GASS e AuraPostale | 1 | fatto (`sg_vita/src/ferme.rs`, disegnati da `sg_gioco/src/vita/tasselli.rs`) |
| Auto parcheggiate e stalli | `stazione_disegno.js:820`, `stazione.js:196` | Sette colori, circa due posti su tre occupati | 1 | fatto (`sg_vita/src/ferme.rs`, `sg_gioco/src/vita/tasselli.rs`; righe in `sg_forme/src/arredo/stazione.rs`) |
| Ingresso FART, chiosco, deposito bici, ascensori, cabine d'attesa | `stazione_disegno.js:456` | Portale blu, volta di vetro sulle scale mobili | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Magazzino merci | `stazione_disegno.js:532` | Fine Ottocento, lesene di mattoni | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Cartelli "Locarno", tabelloni, panchine, taxi, insegna | `stazione_disegno.js:696` |  | 1 | fatto (`sg_forme/src/arredo/stazione.rs`) |
| Palma, cedro, aiuola e bandiere | `stazione_disegno.js:837` | Cedro alto 30 m; cinque bandiere | 1 | fatto (`sg_forme/src/arredo/stazione.rs`; il cedro è una pianta, `piante/conifere.rs` e `verde_posti.rs`) |

## Ferrovie, funivie e dighe

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Binari di tutto il Ticino | `trasporti.js:173` | Pietrisco e rotaie, scartamento normale o ridotto; in galleria non si vedono | 3 | fatto (`sg_forme/src/arredo/opere.rs`, `ferrovie`; dove ci sono le regioni) |
| Funicolare con due vetture | `trasporti.js:162` | 4 m/s, si incrociano, 15 s di sosta | 3 | fatto (`sg_forme/src/arredo/opere.rs`, `linee_mobili`; mossa da `sg_mondo/src/arredo.rs`) |
| Funivie "va e vieni" | `trasporti.js:259` | Due cabine rosse, 8 m/s | 3 | fatto (`sg_forme/src/arredo/opere.rs`, `sg_mondo/src/arredo.rs`) |
| Cabinovie e seggiovie | `trasporti.js:267` | 5 e 2,5 m/s; una cabina ogni 70 m, un seggiolino ogni 22 m | 3 | fatto (`sg_forme/src/arredo/opere.rs`, `sg_mondo/src/arredo.rs`; una cabina ogni 90 m) |
| Funi, piloni e stazioni | `trasporti.js:195` | Piloni da 9 a 22 m; funi con la pancia | 3 | fatto (`sg_forme/src/arredo/opere.rs`) |
| Diga di Contra | `opere.js:328` | Muro alto oltre 200 m, camminamento, parapetti da 1,1 m | 3 | fatto (`dighe` in `sg_forme/src/arredo/opere.rs`, con tutte le altre dighe dei dati; si vede da 8 km) |

## Suono

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Motore che segue i giri | `audio.js:115` | Creato al momento, niente file; la nota dipende da giri e cilindri | 2 | fatto (`sg_audio/src/oggi.rs` per la SM 450, `motore.rs` per gli altri, `sg_gioco/src/suono.rs`) |
| "Mem-mem-mem" in impennata | `audio.js:125` | Solo monocilindriche col gas aperto; 3,3 volte al secondo | 2 | fatto (`sg_audio/src/regia.rs`) |
| Scoppiettii in rilascio | `audio.js:148` | Da 3 a 7 colpi chiudendo il gas sopra il 45 % dei giri; tutti i veicoli | 2 | fatto (`sg_audio/src/regia.rs`) |
| Gomme che strisciano | `audio.js:143` | In derapata, sull'asfalto, sopra 11 km/h | 2 | fatto (`sg_audio/src/gomme.rs`) |
| Silenzio durante il test prestazioni | `audio.js:140` |  | 4 | fatto (`sg_gioco/src/suono.rs`) |

## HUD

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Velocità | `interfaccia.js:25` | In km/h, 10 aggiornamenti al secondo | 1 | fatto (`sg_ui/src/hud.rs`) |
| Marcia | `interfaccia.js:28` | R in retromarcia, A con una marcia sola | 1 | fatto (`sg_ui/src/hud.rs`, `sg_gioco/src/interfaccia.rs`) |
| Contagiri a barra | `interfaccia.js:29` | Rosso oltre l'85 % | 1 | fatto (`sg_ui/src/hud.rs`, `quadranti.rs`; tondo, rosso oltre l'86 %) |
| Nome del veicolo, giri e "MAPPA IMPENNATE" | `interfaccia.js:32` |  | 1 | in corso (`sg_ui/src/hud.rs`: solo "MAPPA IMPENNATE"; mancano nome del veicolo e giri in numeri) | no: chi gioca ha chiesto un HUD piccolo. Il nome è nel garage, i giri sono la lancetta; «MAPPA IMPENNATE» c'è |
| Località e zona | `dettagli.js:290`, `gioco.js:627` | "Lavertezzo · Valle Verzasca"; le città contano da più lontano | 1 | fatto (`sg_ui/src/hud.rs`; compare quando cambia, per meno di 4 s, non resta fissa) |
| Nome della strada | `interfaccia.js:35` | "Strada senza nome" o "Fuori strada" | 1 | in corso (`sg_ui/src/hud.rs`: compare quando cambia, per 4,5 s; manca "Strada senza nome") | fatto (`sg_ui/src/hud.rs`: via, «Strada senza nome» o «Fuori strada» quando cambia, per 4,5 s) |
| Quota e coordinate svizzere | `interfaccia.js:40` | LV95, come su map.geo.admin.ch | 1 | in corso (si leggono solo nelle mappe, `sg_ui/src/mappa/grande.rs`; mancano mentre si guida) | no: chi gioca ha chiesto un HUD piccolo; si leggono nelle mappe |
| Ora e momento del giorno | `interfaccia.js:49` | Notte, alba, mattino, giorno, sera, tramonto | 1 | in corso (`sg_ui/src/regia.rs`: l'ora compare solo quando la si cambia; mancano l'ora sempre in vista e il nome del momento) | no: chi gioca vuole ora e meteo nel menu, non sull'HUD; cambiandole compare un avviso |
| Nome della zona quando si entra | `zone.js:46` | In alto per 4 s | 3 | fatto (`sg_ui/src/hud.rs`; insieme alla località) |
| Menu meteo e ora sempre in vista | `impostazioni.js:213` | In alto a sinistra | 4 | fatto (nel menu di pausa, non sull'HUD, come chiesto; tasti T e B guidando) |
| Schermi piccoli, tasti visibili, meno movimento | `stile.css:762`, `stile.css:958` | Si adatta all'altezza e alla larghezza; rispetta la scelta del sistema | 5 | in corso (`sg_ui/src/tema.rs` si adatta allo schermo e ingrandisce le scritte, `tocco.rs` segna la voce scelta; manca la scelta "meno movimento" del sistema) | fatto (`sg_ui/src/tema.rs`, `tocco.rs`; «Meno movimento» in Impostazioni → Telecamera; non legge da sola la scelta del sistema) |

## Mappe

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Minimappa rotonda | `mappa.js:857` | 240 punti; freccia della moto, cono di vista, nord | 4 | fatto (`sg_ui/src/mappa/mini.rs`, `ui_mini.wesl`) |
| Minimappa: gira con la moto o nord in alto | `mappa.js:852` | Clic; la scelta resta salvata | 4 | fatto (`sg_ui/src/hud.rs`; si cambia dalle impostazioni, non con un clic) |
| Minimappa: ingrandimento | `mappa.js:847` | 5 livelli, da 1 a 10 m per punto; rotellina o + e − | 4 | fatto (`sg_ui/src/mappa/mini.rs`, 5 livelli; si cambia dalle impostazioni, non con rotellina o tasti) |
| Mappa grande (P, N, pulsante) | `partenza.js:424` | Disegnata dai dati veri; si trascina, rotellina verso il mouse | 4 | fatto (`sg_ui/src/mappa/grande.rs`, `atlante.rs`; mostra le regioni caricate attorno a chi gioca) |
| Colori scuri di notte | `mappa.js:39` | Minimappa e mappa grande | 4 | fatto (`sg_ui/src/mappa/tavolozza.rs`) |
| Livelli da accendere e spegnere | `mappa.js:49` | 11: rilievo, quartieri, edifici, boschi, acque, strade, nomi, ferrovie, paesi, zone, punti d'interesse; restano salvati | 4 | fatto (`sg_ui/src/mappa/mod.rs`, `sg_ui/src/mappa/grande.rs`) |
| Punti d'interesse | `mappa.js:354` | Chiese, stazioni delle funivie, gallerie oltre 120 m, ponti oltre 40 m | 4 | fatto (`sg_ui/src/mappa/atlante.rs`, `disegno.rs`; gallerie oltre 150 m, ponti oltre 60 m) |
| Zone con contorno e nome grande | `mappa.js:648` | Solo da lontano | 4 | fatto (`sg_ui/src/mappa/disegno.rs`) |
| Ricerca sulla mappa | `partenza.js:284` | Paesi, strade, zone, stazioni, parchi; senza badare agli accenti; 40 risultati | 4 | fatto (`sg_ui/src/mappa/ricerca.rs`; cerca nelle regioni caricate) |
| Segnaposto con le informazioni | `partenza.js:244` | Strada, luogo vicino, zona, quota, LV95 | 4 | fatto (`sg_ui/src/mappa/grande.rs`) |
| Lettura sotto il cursore e scala | `partenza.js:352`, `partenza.js:206` | Coordinate, quota, strada; barra da 10 m a 5 km | 4 | fatto (`sg_ui/src/mappa/grande.rs`) |
| "Parti da qui" e doppio clic | `partenza.js:272` | Si parte dalla strada più vicina | 4 | fatto (`sg_ui/src/mappa/grande.rs` → `sg_gioco/src/interfaccia.rs`) |
| Partenza ricordata | `partenza.js:21` | In coordinate svizzere; se non c'è, Piazza Grande | 4 | fatto (la scrive `sg_ui/src/mappa/grande.rs`, la legge `sg_gioco/src/app.rs`) |
| "Dove sono" | `partenza.js:416` | Anche sulla mappa del cantone | 4 | fatto (`sg_ui/src/mappa/grande.rs`; anche sulla mappa del cantone) |
| Mappa di tutto il Ticino (K, pulsante) | `cantone.js:478` | Rilievo, confine, distretti, laghi, fiumi, strade principali, 1007 località | 4 | fatto (`sg_ui/src/mappa/cantone.rs`, dati in `rust/risorse/cantone.json`) |
| Ricerca nel cantone | `cantone.js:408` | Da 2 lettere; comuni, paesi, frazioni, zone | 4 | fatto (`sg_ui/src/mappa/cantone.rs`, `ricerca.rs`) |
| Regioni scaricate, da scaricare, non pronte | `cantone.js:285` | Riquadri sulla mappa | 4 | fatto (`sg_gioco/src/regioni.rs`; la pre-release dei dati non esiste ancora) |
| Partire in qualsiasi regione | `cantone.js:441` | La scarica se serve; non si parte fuori dal Ticino | 4 | fatto (idem) |

## Impostazioni

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Finestra Impostazioni (Esc, pulsante) | `impostazioni.js:118` |  | 4 | fatto (`sg_ui/src/pagine.rs`, `voci.rs`; sei schede) |
| Qualità Bassa, Media, Alta, Ultra 4K | `impostazioni.js:20` | All'inizio Media; Ultra disegna a 3840 × 2160, al massimo il doppio dello schermo | 4 | fatto (`sg_grafica/src/regole.rs`, menu in `sg_ui/src/voci.rs`; 5 profili; Ultra disegna a 1440 righe, non a 2160) |
| Effetti da spegnere uno a uno | `grafica/effetti.js:10` | 12 interruttori, restano salvati | 4 | fatto (15 interruttori, tutti collegati) |
| Nuvole e ombre degli edifici sì/no | `impostazioni.js:179` | Anche in qualità alta | 4 | fatto (`sg_ui/src/voci.rs`: «Nuvole» e «Ombre delle case») |
| Impostazioni ricordate | `impostazioni.js:45` | | 4 | fatto (`sg_dati/src/impostazioni.rs`, `sg_gioco/src/qualita.rs`) |

## Prestazioni e benchmark

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Contatore FPS | `prestazioni.js:22` | Con triangoli e disegni, due volte al secondo | 1 | fatto (`sg_gioco/src/diagnosi.rs`: anche tempi e memoria, senza triangoli) |
| Risoluzione che si adatta da sola | `gioco.js:275` | Sotto 26 FPS scende fino al 50 %, sopra 53 FPS risale | 1 | fatto (`sg_gioco/src/qualita.rs`) |
| Con una mappa aperta il mondo non si disegna | `gioco.js:632` | Mappa grande e mappa del Ticino | 4 | fatto (la scena resta accesa ma a un decimo della risoluzione e senza effetti: `Regole::coperta`) |
| Benchmark ripetibile | `benchmark.js:13` | 8 scenari fissi; FPS medi, minimi, 1 % peggiore, tempi, memoria, scheda video | 4 | fatto (`sg_gioco/src/benchmark.rs`, dal menu o con `--benchmark`; prove diverse: un giro guidato e, a parte, il costo di ogni effetto) |
| Test prestazioni di 45 s | `prestazioni.js:62` | Volo sopra il Locarnese in 7 punti | 4 | da fare (al suo posto c'è il giro guidato del benchmark) | no: c'è il benchmark, che misura la guida vera, di giorno e di notte con la pioggia |
| Risultato da copiare | `prestazioni.js:119` |  | 4 | fatto (`sg_gioco/src/interfaccia.rs`) |

## Regioni e scaricamento

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Tutto il Ticino in 19 regioni | `regioni.js:1` | 24 × 24 km l'una, 2812 km², 262 549 edifici | 3 | fatto (`sg_mondo/src/magazzino.rs`; 19 su 19 convertite e pubblicate in `swissgass-rs-dati-v4`) |
| Passare da una regione all'altra guidando | `regioni.js:207` | Si prepara a 2,5 km dal bordo, si passa 2 km oltre; stesso punto, direzione e velocità, breve caricamento | 3 | fatto (`sg_mondo/src/regioni.rs`, `magazzino.rs`; si carica a 9 km, si libera a 16, senza schermata di caricamento) |
| Regione scaricata quando serve | `regioni_main.js:300` | 68–118 MB l'una; dentro l'app c'è Locarno | 4 | fatto (dalla mappa, quando lo si chiede; provato dal sito vero su Windows, Mac e Linux di GitHub) |
| Avanzamento e avvisi | `regioni.js:99` | Percento e MB; "non ancora pronta"; se fallisce riprova dopo un minuto | 4 | fatto (`sg_gioco/src/regioni.rs`) |
| Scaricamento che riprende | `regioni_main.js:203` | Riparte da dove era; i pezzi a metà si tengono 14 giorni | 4 | fatto (`sg_dati/src/scarico.rs`) |
| Mai una regione a metà | `regioni_main.js:307` | Si controlla tutto prima di usarla | 4 | fatto (`sg_dati/src/scarico.rs`) |
| Foto di dettaglio in secondo piano | `regioni.js:179` | Da Media in su; oggi il pacchetto non esiste e non succede niente | 4 | da fare | no: vale quanto detto per le foto a 0,5 m |
| Schermata di caricamento | `interfaccia.js:63`, `index.html:13` | Logo, passo in corso, barra, secondi, tasti, versione; rossa se c'è un errore | 4 | fatto (`sg_ui/src/pagine.rs`) |

## Aggiornamenti

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| Pulsante Aggiorna | `aggiorna.js:19` | Dice se c'è una versione nuova, in preparazione, o senza il file per questo computer | 4 | fatto (`sg_gioco/src/aggiornamenti.rs`; mai provato con una versione vera: non ce ne sono) |
| Controllo automatico | `aggiorna.js:85` | All'avvio e ogni 30 minuti; il pulsante diventa rosso | 4 | fatto (all'avvio e ogni 30 minuti) |
| Se GitHub limita le richieste | `aggiornamenti.js:68` | Legge la pagina web al posto dell'API | 4 | fatto (`sg_gioco/src/aggiornamenti.rs`: legge la pagina delle novità e le impronte pubblicate accanto al programma, dalla prossima versione) |
| Scarica, installa e riapre | `aggiornamenti.js:284` | Con la percentuale; non lascia file in giro | 4 | fatto (non verificato su Mac e Windows) |
| Aggiornamento sicuro su Mac | `aggiornamenti.js:140` | La nuova si copia accanto e si controlla; se qualcosa non va resta la vecchia e si apre il .dmg | 4 | fatto (`aggiornamenti.rs`; provato il 30 dicembre 2026 su una macchina vera di GitHub, `.github/workflows/rust-installa.yml`: cerca, scarica, scambia, riapre) |
| Aggiornamento su Windows | `aggiornamenti.js:255` | Installazione in silenzio, oppure scambio del .exe portatile | 4 | fatto (`aggiornamenti.rs`, `Swissgass.iss`; provato il 30 dicembre 2026 su una macchina vera di GitHub, `.github/workflows/rust-installa.yml`; la portatile apre la pagina) |

## Installazione

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| App per Mac (.dmg) | `package.json:43` | Apple Silicon e Intel | 5 | fatto (`prepara.sh`; provato il 30 dicembre 2026 su una macchina vera di GitHub, `.github/workflows/rust-installa.yml`: Apple e Intel, fino alla guida e al benchmark) |
| Windows con installazione | `package.json:62` | Si sceglie la cartella | 5 | fatto (`Swissgass.iss`; provato il 30 dicembre 2026 su una macchina vera di GitHub, `.github/workflows/rust-installa.yml`: installa, si apre, si toglie) |
| Windows portatile | `package.json:80` | Un solo .exe | 5 | fatto (`prepara.sh`: una cartella da aprire, non un solo .exe; provato il 30 dicembre 2026 su una macchina vera di GitHub, `.github/workflows/rust-installa.yml`) |
| Finestra 1280 × 800, scura all'apertura, con icona | `main.js:35` | Niente lampo chiaro | 5 | fatto (`sg_gioco/src/app.rs`) |
| Dati del vecchio nome tenuti | `main.js:15` | Rinomina la cartella di "MOTO RACING WORLD" | 5 | da fare | fatto (`sg_dati/src/vecchio.rs`: al primo avvio importa qualità, effetti spenti, veicolo, partenza, ora, meteo, suono e minimappa; non tocca i file di prima. Provato con una memoria vera di Chromium, non con quella di Electron) |
| Messaggio se mancano i dati | `terreno.js:159` | Dice di riscaricare l'app | 5 | fatto (`sg_gioco/src/interfaccia.rs`) |

## Attribuzioni

| Funzione | Dove (file:riga) | Regola o numeri importanti | Tappa | Stato |
|---|---|---|---|---|
| © OpenStreetMap e swisstopo nel gioco | `index.html:227` | Solo nel pannello della mappa del Ticino (K) | 5 | fatto (`sg_ui/src/pagine.rs`, menu → Attribuzioni) |
| Licenze delle immagini | `anteprima/grafica/texture/LICENZE.md`, `anteprima/grafica/natura/LICENZE.md` | Tutte CC0; nell'app, non a schermo | 5 | fatto (`rust/ASSET_LICENZE.md`, copiato da `prepara.sh`) |

## Dove documenti e codice non sono d'accordo

**0.18.0**

- **Eliminare le regioni**: `NOTE_RELEASE.md` (0.15.3) dice che dal pannello si vede lo spazio usato e si possono eliminare le regioni.
  Le funzioni ci sono in `regioni_main.js:412` e `:418`, ma nessun pulsante le usa: perciò non è una riga della tabella.
- **Segni e fumo in frenata**: i commenti di `segni.js` e `particelle.js` e `docs/GRAFICA_2026.md` parlano di frenate forti. Il codice
  aspetta `moto.sgommata` (`gioco.js:596`), che nessuno accende: segni e fumo nascono solo in derapata.
- **Tasto K**: manca nella lista dei comandi del gioco (`index.html:160`). L'elenco "Comandi" di `NOTE_RELEASE.md` dimentica anche P, N, I, T,
  Spazio, Shift, E e F11.
- **Esc sulla mappa del Ticino**: la chiude ma apre anche le Impostazioni (`impostazioni.js:290` guarda solo la mappa grande).
- **Commenti con numeri vecchi**: atterraggio duro "oltre 8 m/s" (il codice usa 11, `moto.js:468`); highside "oltre i 100 km/h" (119,
  `moto.js:390`); sterzo pieno "in mezzo secondo" (circa 0,3, `moto.js:249`).
- **Barra di caricamento**: conta 15 passi (`interfaccia.js:55`), ma sono almeno 17: arriva al 100 % prima della fine.
- **`LEGGIMI.md`** descrive ancora 16 × 32 km e 5 moto (sono 19 regioni e 8 veicoli) e non nomina `src/grafica/`, `regioni.js`,
  `cantone.js`, `auto.js`, `danni.js`.
- **`NOTE_RELEASE.md`**, in fondo, elenca "il resto del Ticino" tra le cose che non ci sono. C'è dalla 0.15.3.
- **`docs/GRAFICA.md`** conta "8 moto, auto da drift": sono 7 moto e una macchina.
- **`docs/GRAFICA_2026.md`** mette tra le cose non fatte frecce di corsia, texture ad alta risoluzione e riflessi: ora ci sono.
- **`docs/BUG_TRACKER.md`** è fermo: BUG-004…009 "da confermare" su versioni dalla 0.6.0 alla 0.16.0.
- **`docs/FONTI_E_LICENZE.md`** dà per "da scaricare" dati già in uso; `NOTE_TICINO_COMPLETO.md` parla di un'app separata che non c'è più.

**Versione Rust**

- **Pacchetti da consegnare**: `strumenti/consegna/prepara.sh` non copia `risorse/vita`. Nel gioco consegnato auto, passanti e uccelli non
  avrebbero il modello; dal codice il traffico gira lo stesso (`sg_gioco/src/vita/mod.rs`), quindi si urterebbero auto che non si vedono.
- **Traffico**: `docs/VITA.md` dice che si regola con `partita.traffico`, ma nessuna voce del menu lo cambia (`sg_ui/src/voci.rs`): resta a metà.
- **Ombre dei monti e delle case lontane**: l'interruttore c'è nel menu, ma nessuno lo legge.
- **Regioni sul computer**: `sg_ui/src/mappa/cantone.rs` guarda se la regione è in memoria, non se è sul disco. Una regione lontana ha il
  bordo blu ("c'è"), ma cliccandola si legge "non è ancora su questo computer" e non si parte.
- **`strumenti/consegna/LEGGIMI.txt`**: nell'elenco dei comandi mancano P, K, G, V e H.
- **`docs/STATO.md`** si ferma alla vegetazione: mancano traffico, modalità foto, garage, mappe, menu e stazione.

## Nel piano ma non nella 0.18.0

Queste cose nella 0.18.0 non esistono, quindi non hanno una riga. In Rust, collegate al gioco:

- **Gamepad**: guida (`sg_gioco/src/guida.rs`), menu (`sg_ui/src/tocco.rs`), modalità foto.
- **Traffico e vita**: auto, auto ferme, treni, battelli, passanti, uccelli (`sg_vita`, `sg_gioco/src/vita/`).
- **Modalità foto** (V): `sg_gioco/src/foto.rs`, `sg_ui/src/foto.rs`.
- **Colori nel garage**, **tasti da cambiare**, **quarta telecamera** accanto alla ruota, **gocce sulla visiera**, **sfocatura di movimento**.

- **Suoni della natura**: lago, fiumi, bosco, uccelli o grilli, campane, con le distanze vere (`sg_gioco/src/dintorni.rs`).
