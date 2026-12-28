#!/bin/bash
# Sviluppo: solo il cielo, senza mondo (pochi secondi). Uso: cielo.sh [id,id…]
cd "$(dirname "$0")"
mkdir -p uscite/cielo; rm -f uscite/cielo/*.png
q=${1:-cielo_giorno,cielo_variabile,cielo_sera,cielo_notte}
SG_DATI=uscite/vuoto SG_SHADER=crates/sg_grafica/src/shaders NO_COLOR=1 RUST_LOG=warn timeout 280 ./target/prova/swissgass --foto uscite/cielo "$q" --misura 640x360 --attesa 12 > uscite/cielo/registro.txt 2>&1
grep -A3 ERROR uscite/cielo/registro.txt | head; grep "ms a" uscite/cielo/registro.txt
f=(); for i in ${q//,/ }; do f+=(uscite/cielo/$i.png); done
python3 strumenti/sg_prove/foglio.py uscite/cielo.jpg 2 900 "${f[@]}"
