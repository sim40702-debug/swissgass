#!/bin/bash
# Pubblica Swissgass in Rust come PRE-RELEASE (mai "latest"): prima i dati delle regioni, poi il programma.
# Lo avvia l'utente con `.github/workflows/rust-pubblica.yml` su main. Non tocca le altre release; se una esiste gia', la lascia.
set -euo pipefail
GIRO_DATI=52489930890
GIRO_PROGRAMMA=52650260070
COMMIT=17a22596018bb9a09ab8b290c43e90f58f5db7d7
qui=$(mktemp -d)

dati() {
cd "$qui"
t=swissgass-rs-dati-v4
if gh release view $t > /dev/null 2>&1; then echo "$t c'e' gia'"; return 0; fi
gh run download $GIRO_DATI -n scaricamento -D dati
cd dati
jq -r '.file[] | "\(.sha256)  \(.nome)"' manifesto.json > ../impronte
test "$(wc -l < ../impronte)" -eq 19
sha256sum -c ../impronte
gh release create $t --prerelease --latest=false --title "Swissgass Rust - dati delle regioni (formato 4)" --notes "Dati delle 19 regioni del Canton Ticino per Swissgass in Rust. Li scarica il gioco dalla mappa del Ticino: non serve prenderli a mano. Questa pre-release non contiene il programma.

Dati: (c) OpenStreetMap contributors, licenza ODbL 1.0 (openstreetmap.org/copyright); (c) Ufficio federale di topografia swisstopo. Sono una versione elaborata di quei dati; la parte che viene da OpenStreetMap resta sotto ODbL." *.sgr manifesto.json
}

programma() {
cd "$qui"
t=swissgass-rs-v0.19.0
if gh release view $t > /dev/null 2>&1; then echo "$t c'e' gia'"; return 0; fi
gh run download $GIRO_PROGRAMMA -n Swissgass-rs-Windows -D fatti
gh run download $GIRO_PROGRAMMA -n Swissgass-rs-Mac -D fatti
cd fatti
for d in *-Portatile; do (cd "$d" && zip -qr "../$d.zip" .); done
# le impronte accanto ai file: il gioco si aggiorna anche quando GitHub limita le domande
for f in *Installazione.exe *Portatile.zip *.dmg; do
  jq -n --arg n "$f" --argjson b "$(stat -c %s "$f")" --arg d "sha256:$(sha256sum "$f" | cut -d' ' -f1)" '{name: $n, size: $b, digest: $d}'
done | jq -s . > impronte.json
ls -l
gh release create $t --prerelease --latest=false --title "Swissgass Rust 0.19.0 (prova)" --notes "Prima versione di prova di Swissgass riscritto in Rust. Non sostituisce la 0.18.0, che resta la versione consigliata.

- Tutto il Canton Ticino: Locarno e' nel programma, le altre regioni si scaricano dalla mappa nel gioco.
- Luce, meteo, neve, alberi, case, acqua e 8 veicoli rifatti.
- Non ancora provata su computer veri: la velocita' e' da misurare con Esc, Benchmark.
- Windows e Mac possono avvisare che non conoscono l'autore: il programma non e' firmato.

Codice: commit $COMMIT" *Installazione.exe *Portatile.zip *.dmg impronte.json
}

dati
programma
