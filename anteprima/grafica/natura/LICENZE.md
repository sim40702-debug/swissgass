# Natura: fonti e licenze delle texture

`colore.webp` e `forma.webp` sono composte da `tools/grafica/scarica_natura.py` con foto di **Poly Haven** (https://polyhaven.com),
tutte con licenza **CC0 1.0** (pubblico dominio, https://polyhaven.com/license). Scaricate il 27.12.2026 dall'API
`api.polyhaven.com/files/<ID>` (file da `dl.polyhaven.org`). Gli originali non sono nel gioco: solo il risultato, 20 strati da 512 punti.

| ID (pagina: polyhaven.com/a/ID) | Mappe | Usata per | Modifiche |
|---|---|---|---|
| shrub_01 | colore, trasparenza | foglie di castagno, faggio, betulla, platano, nocciolo, alloro | superficie e nervature della foglia; sagoma della specie e tinta ricalcolate; rametti composti |
| shrub_03 | colore, trasparenza | foglie di tiglio, parte del platano e del nocciolo | come sopra |
| fir_tree_01 | rametti: colore, trasparenza | abete rosso | quattro rametti ritagliati e montati su un ramo, piu' chiari |
| fern_02 | colore, trasparenza | felci | quattro fronde ritagliate e affiancate |
| celandine_01 | colore, trasparenza | ranuncoli del prato | due fiori ritagliati |
| bark_brown_02 | colore, normale | corteccia di castagno e tiglio | tolte le macchie grandi, meno colore, ripetibile |
| palm_bark | colore, normale | corteccia di faggio (liscia, grigia) | come sopra, tinta grigia |
| sakura_bark | colore, normale | fondo della corteccia di betulla | tinta chiara; lenticelle e cicatrici disegnate |
| japanese_zelkova_bark | colore, normale | corteccia di platano | come sopra |
| pine_bark | colore, normale | corteccia di abete e larice | come sopra |
| palm_tree_bark | colore, normale | tronco delle palme | come sopra |

Disegnati interamente dallo script (nessuna fonte): aghi di larice, fronde di cipresso, foglia di palma, fili d'erba, spighe,
margherite e fiordalisi. Se i file mancano, `natura_texture.js` disegna un ripiego e il gioco parte lo stesso.
