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
| Vicino | 64 m | 62,5 m | fori veri, spallette, ante, cornici, ringhiere, gronde |
| Medio | 200 m | 125 m | muri piani, vetri e ante negli stessi posti, balconi semplici |
| Lontano | 2400 m | 1 km | volume e tetto, finestre nello shader |
| Sagoma | 8200 m | 4 km | scatola e tetto, solo case oltre 110 m² |

Il livello si decide nel vertice, casa per casa, con una dissolvenza a puntini. Il `MeshTag` di ogni gruppo dice quali gruppi più fini sono
pronti: un dettaglio in ritardo non lascia buchi. Le distanze stanno in due posti che devono restare uguali: `sg_mondo/src/case.rs` e `case.wesl`.

Le stanze accese vengono da un numero per finestra (`seme_finestra`, uguale in Rust e in WESL).

@@COSTI@@

## Limiti

- Gli FPS non sono misurati: su questa macchina non c'è una scheda video.
- Dal medio al lontano le finestre passano da posizioni vere a campate regolari: il numero è lo stesso, la posizione può spostarsi di circa un metro.
- Gli edifici speciali di Locarno (Castello Visconteo, santuario della Madonna del Sasso) non hanno un modello proprio.
- I nomi dei negozi sono inventati; un nome uguale a quello di un negozio vero sarebbe un caso.
