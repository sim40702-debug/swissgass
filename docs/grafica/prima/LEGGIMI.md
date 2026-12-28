# Misure e screenshot "prima"

Gioco originale (commit `cb00bc0`), misurato **insieme** allo stato finale (i due giochi lanciati affiancati sulla stessa
macchina, così il carico è lo stesso). 960x540, Chromium con SwiftShader: non c'è scheda video, quindi i tempi valgono
solo come confronto tra prima e dopo, non come FPS reali.

- `alta/`, `bassa/`: 23 inquadrature. `media/`, `ultra/`: le 8 inquadrature di partenza.
- `misure_<preset>.json` e `.md`: FPS, ms per fotogramma, chiamate di disegno, triangoli, memoria GPU stimata.

Lo stato finale è in `../dopo/`, i confronti affiancati in `../confronto/`.
