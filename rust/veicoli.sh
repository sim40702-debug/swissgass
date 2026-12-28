#!/bin/bash
# Sviluppo: i veicoli da vicino, senza mondo. Uso: veicoli.sh [sigla…]
cd "$(dirname "$0")"
f=()
for v in ${@:-sm450 sm690 strada700 naked890 sport1000 enduro450 scooter125 driftgt}; do
  c=uscite/veicoli/$v; mkdir -p $c; rm -f $c/*.png
  a=veicolo; [ $v = driftgt ] && a=auto
  SG_DATI=uscite/vuoto SG_SHADER=crates/sg_grafica/src/shaders NO_COLOR=1 RUST_LOG=warn timeout 200 ./target/prova/swissgass --foto $c ${a}_dietro,${a}_davanti --veicolo $v --misura 800x500 --scala 0.8 --attesa 20 > $c/registro.txt 2>&1
  grep -A3 "ERROR" $c/registro.txt | grep -v orizzonte | head -5
  f+=($c/${a}_dietro.png $c/${a}_davanti.png)
done
python3 strumenti/sg_prove/foglio.py uscite/veicoli.jpg 4 600 "${f[@]}"
