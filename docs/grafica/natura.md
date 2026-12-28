# Natura: alberi, cespugli, erba, massi (subagent 8)

## File

| File | Cosa fa |
|---|---|
| `src/grafica/natura_texture.js` | carica gli strati (rametti, erba, felci, cortecce) in due texture ad array; ripiego disegnato se mancano |
| `src/grafica/natura_forme.js` | generatore a seme fisso: scheletro, carte di foglie, livelli (`SPECIE_NATURA`, `LIVELLI_NATURA`) |
| `src/grafica/natura_materiale.js` | un solo materiale per foglie e corteccia: vento, luce controluce, bordi morbidi; materiale delle ombre |
| `src/grafica/natura_impostor.js` | cartelloni degli alberi lontani: 8 lati per specie, colore e normale |
| `src/grafica/natura_bosco.js` | aggancio per `alberi.js`: specie secondo quota, campi, ombre leggere |
| `src/grafica/natura_erba.js`, `natura_rocce.js` | ciuffi, erbe alte con fiori, felci; massi, ghiaioni, tronchi caduti |
| `grafica/natura/` | le due immagini (2 MB in tutto) e `LICENZE.md` |
| `tools/grafica/scarica_natura.py` | rifa' le immagini dalle foto CC0 (`python3 -I tools/grafica/scarica_natura.py`) |
| `tools/grafica/prova_natura.mjs` | pagina di prova senza il gioco: `node tools/grafica/prova_natura.mjs <cartella> [viste]` |

## Come funziona

**Un albero** = tronco con radici accennate, rami principali e secondari curvi, e "carte": quadrati con un rametto fotografato. Le
normali delle carte seguono le masse della chioma, non il quadrato: la luce e' morbida. Dentro la chioma e' piu' scuro (occlusione per
vertice). Le carte viste di taglio svaniscono. Il sole dietro la chioma la accende di giallo-verde.

**Tutti i livelli nascono dallo stesso scheletro**: meno rami e meno carte, piu' grandi. Le carte esterne si disegnano per prime: quelle
nascoste si scartano con la profondita'.

**Ombre leggere** (`ombreLeggere`): la geometria ha in coda una forma leggera usata solo nel passaggio delle ombre; gli alberi fuori
dall'inquadratura si disegnano solo li'. Senza, un bosco fitto costava 1,4 milioni di triangoli in piu'.

**Lontano**: un cartellone da 2 triangoli con la foto dell'albero vero, fatta al caricamento (`cuociImpostor`, circa mezzo secondo anche
senza scheda video). La normale e' nella texture: la luce cambia con l'ora come da vicino. Una chiamata per cella, come prima.

**Bordi**: alpha-to-coverage, niente trasparenza da ordinare. Il canale alfa del quadro non si scrive (`bordiMorbidi`): in Bassa si
disegna sullo schermo e altrimenti si vedrebbe la pagina dietro.

## Specie

| Specie | Dove | ricco | vicino | medio | lontano |
|---|---|---|---|---|---|
| castagno, castagno largo | bosco sotto 850 m | 3930, 4026 | 974, 994 | 226, 234 | 2 |
| faggio | bosco, domina sopra 850 m | 4338 | 1078 | 252 | 2 |
| betulla | bosco e citta', sparsa | 3904 | 1024 | 198 | 2 |
| tiglio | viali e giardini | 4426 | 1118 | 268 | 2 |
| platano | viali | 3798 | 960 | 236 | 2 |
| abete rosso | sopra 800 m, giardini | 5008 | 770 | 270 | 2 |
| larice | meta' delle conifere sopra 1450 m | 2668 | 488 | 158 | 2 |
| cipresso | cimiteri, giardini | 1824 | 532 | 192 | 2 |
| palma | lungolago | 488 | 230 | 72 | 2 |
| nocciolo | sottobosco | 1100 | - | 340 | - |
| alloro | siepi e giardini | 1180 | - | 354 | - |

(triangoli; l'ombra di "ricco" usa la forma "medio", quella di "vicino" un guscio pieno di circa 100 triangoli, `formaOmbra`)

La specie si ricava dalla lista scelta da `alberi.js`, dalla quota e dalla tinta: posizioni, scala e numeri casuali sono quelli di prima.

## Distanze (`alberi` in `PRESET` di `istanze.js`, metri)

| | Bassa | Media | Alta | Ultra |
|---|---|---|---|---|
| `ricco` | 0 | 10 | 25 | 45 |
| `vicino` | 16 | 35 | 65 | 110 |
| `medio` (poi cartellone) | 60 | 100 | 170 | 260 |
| `cespugli` | 60 | 110 | 170 | 260 |

## Cosa cambia in Bassa

Texture a meta' misura (256 punti, nessuna normale) e foto degli alberi a 56 punti: 13 MB in tutto invece di circa 50. Luce solo
diffusa (`lucePiante`), niente controluce. Cambiando qualita' dal menu si rileggono i file e si rifanno le foto (`naturaLeggera`).
In tutte le qualita' le foglie non calcolano il riflesso del cielo ne' quello dei fari: costavano a ogni strato della chioma.

## Regolazioni utili

- Chioma piu' fitta o piu' rada: `carte` e `carta` (lato in metri) in `SPECIE_NATURA`; piu' "a nuvole": `masse`.
- Troppi triangoli: `ricco` e `vicino` nei preset, oppure `carte` in `LIVELLI_NATURA`.
- Verde piu' chiaro o scuro: riga "le foto sono di fine estate" in `natura_materiale.js` (e la stessa in `natura_impostor.js`).
- Colore al piede dell'erba: `verdeTerra` in `natura_erba.js`.
- Specie nuova: una riga in `SPECIE_NATURA`, il nome in `CODICI` (`natura_bosco.js`; al massimo 12-15) e la regola in `smista`.

## Regole per chi modifica

- Le geometrie hanno l'attributo `aNatura` = (strato, vento, occlusione, fase) in byte: `materialeNatura` non va su altre forme.
- L'ordine degli strati e' lo stesso in `scarica_natura.py` e `natura_texture.js`.
- `cartelloni()` va chiamato per ultimo sul materiale (sostituisce `project_vertex`).
