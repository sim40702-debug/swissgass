#!/bin/bash
# Sviluppo: i modelli della vita in fila, senza mondo (pochi secondi). Uso: vita.sh [id,id…]
cd "$(dirname "$0")"
mkdir -p uscite/vita
q=${1:-mezzi_0,mezzi_1,mezzi_2,mezzi_notte}
SG_DATI=uscite/vuoto SG_SHADER=crates/sg_grafica/src/shaders NO_COLOR=1 RUST_LOG=warn flock /tmp/swissgass_foto.lock timeout 400 ./target/prova/swissgass --foto uscite/vita "$q" --misura ${M:-800x450} --scala 0.8 --attesa ${A:-16} > uscite/vita/registro.txt 2>&1
grep -A3 ERROR uscite/vita/registro.txt | cut -c1-300 | head -20; grep "ms a" uscite/vita/registro.txt
f=(); for i in ${q//,/ }; do f+=(uscite/vita/$i.png); done
python3 strumenti/sg_prove/foglio.py uscite/vita.jpg ${C:-2} ${L:-800} "${f[@]}"
