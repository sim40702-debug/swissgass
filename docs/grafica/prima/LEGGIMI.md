# Misure "prima"

Stato originale del gioco (commit cb00bc0), misurato con `tools/grafica/misura.mjs` a 960x540.

- `misure_alta.*`, `misure_bassa.*`: le 8 inquadrature iniziali.
- `misure_alta_nuove.*`, `misure_bassa_nuove.*`: le 7 inquadrature aggiunte dopo (gallerie, notte, riva, strada bagnata).
- `misure_media.*`: tutte le 15 inquadrature in Media.
- Ultra: da rifare, la misura e' stata interrotta dal carico della macchina.

Attenzione ai tempi: questa macchina non ha scheda video (SwiftShader) e le misure delle
inquadrature nuove sono state fatte mentre lavoravano altri processi. Valgono chiamate di
disegno, triangoli e memoria; i millisecondi di `misure_alta_nuove` non sono attendibili
(valori di 4-10 secondi dovuti al carico).
