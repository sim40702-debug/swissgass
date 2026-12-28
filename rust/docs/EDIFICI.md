# Edifici

Codice: `crates/sg_forme/src/edifici/` (senza Bevy, con prove), `crates/sg_grafica/src/case.rs` e shader `case`, `casa`, `vetro`,
`crates/sg_mondo/src/case.rs` (caricamento, livelli, luci dei negozi).

## Come nasce una casa

1. `pianta.rs` pulisce il contorno vero, trova i lati verso la strada, le case attaccate e la quota del terreno lungo i muri.
2. `stile.rs` sceglie famiglia, colori, finestre e tetto. Dipende solo da `Edificio.id`, dati, zona e paese (`luoghi.rs`): la stessa casa è
   sempre uguale. Dove i dati sono misurati (Locarno: altezza del colmo, colore del tetto) vincono loro.
3. `facciata.rs` compone i lati: piani, assi con un ritmo, porta, negozi, balconi, insegne.
4. `tetto.rs` e `scheletro.rs`: tetto con uno scheletro pesato del contorno (un lato fermo è un timpano). Se la somma delle falde non copre
   la pianta si usa un tetto a due falde semplice.
5. `muri.rs`, `sopra.rs`, `attacco.rs`, `casa.rs` disegnano al livello richiesto.

I muri stanno esattamente sul contorno della fisica. Sotto i portici si passa: pilastri e altezza sono quelli di `sg_fisica`. Recinzioni,
siepi e gradini **non** fermano la moto.

## Famiglie

Palazzo (anche con portici), popolare, casa di paese, villa, condominio, uffici, capannone, rustico, rudere, chiesa, campanile, garage.
Per aggiungerne una: `Famiglia` e un ramo in `Stile::di`; se le finestre seguono regole diverse, un ramo in `Regole::lato`.

## Livelli

| Livello | Fino a | Gruppi | Che cosa c'è |
|---|---|---|---|
| Vicino | 60 m × qualità | 62,5 m | fori veri, spallette, ante, cornici, ringhiere, gronde |
| Medio | 185 m × qualità | 125 m | muri piani, vetri e ante negli stessi posti, balconi semplici |
| Lontano | 2400 m | 1 km | volume e tetto, finestre nello shader |
| Sagoma | 8200 m | 4 km | scatola e tetto, solo case oltre 110 m² |

Il livello si decide nel vertice, casa per casa, con una dissolvenza a puntini. Il `MeshTag` di ogni gruppo dice quali gruppi più fini sono
pronti: un dettaglio in ritardo non lascia buchi. Le distanze stanno in due posti che devono restare uguali: `sg_mondo/src/case.rs` e `case.wesl`.

`Regole::case` moltiplica le prime due distanze e viaggia nel `MeshTag`. Con `amb.regole.w` = 0 dietro i vetri non c'è la stanza finta.

La luce delle vetrine a terra sta nel canale `a` della mappa della luce (`sg_mondo::luci::mappa`). Le `PointLight` vere sono al massimo 12, entro 70 m.

La neve sulle sporgenze (`Uscita::neve`) va alla scheda video solo quando nevica o molto in alto.

Le stanze accese vengono da un numero per finestra (`seme_finestra`, uguale in Rust e in WESL).

## Costi misurati

Profilo Ultra portatile, 640x360, `SG_CONTI=1 ./foto.sh …`. Triangoli e disegni sono quelli mandati per la telecamera principale (ombre
escluse); comprendono le case nascoste perché di un altro livello, che la scheda video scarta nel vertice.

| Inquadratura | Vicino | Medio | Lontano | Sagome | Triangoli | Disegni |
|---|---|---|---|---|---|---|
| Piazza Grande (`piazza_giorno`) | 279 000 | 231 000 | 90 000 | 130 000 | 731 000 | 64 |
| Portici interi (`portici_notte`) | 348 000 | 171 000 | 166 000 | 112 000 | 796 000 | 75 |
| Panorama | 247 000 | 160 000 | 172 000 | 155 000 | 733 000 | 76 |
| Quartiere di Minusio | 195 000 | 232 000 | 45 000 | 125 000 | 597 000 | 64 |
| Rustici in valle | 8 000 | 17 000 | 5 000 | 14 000 | 45 000 | 41 |

L'obiettivo era meno di 700 000 triangoli e meno di 60 disegni in Piazza Grande: tutti e due sono un po' sopra. Le altre righe sono del primo giro, prima dei dettagli di vita (panni, tende, travetti): oggi sono più alte. Viste peggiori misurate: `torre_comune` 1 334 000 e 95. Con i profili
Alta e Ultra le distanze crescono e con loro i costi (Alta: 955 000 triangoli e 88 disegni in Piazza Grande).

Costruzione su un processore, 800 m attorno a Piazza Grande (`cargo run --release -p sg_forme --example case_conta`): 1,4-1,6 ms per casa
vicina, 0,5 ms media, meno di 0,1 ms lontana. Il gruppo peggiore: 24 ms vicino, 67 ms lontano, sempre in secondo piano.

## Limiti

- Gli FPS non sono misurati: su questa macchina non c'è una scheda video.
- Dal medio al lontano le finestre passano da posizioni vere a campate regolari: il numero è lo stesso, la posizione può spostarsi di circa un metro.
- I monumenti (`monumenti.rs`) hanno forme generali, non rilevate. Quale edificio sia il teatro è una supposizione dalla posizione. Sant'Antonio non era nei dati del gioco: la pianta viene da quelli di partenza, accorciata verso Via Borghese.
- I nomi dei negozi sono inventati; un nome uguale a quello di un negozio vero sarebbe un caso.
