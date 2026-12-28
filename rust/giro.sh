#!/bin/bash
# Sviluppo: compila, fotografa e compone un foglio. Uso: giro.sh id,id,… [colonne] [larghezza]
cd "$(dirname "$0")"
cargo build -p sg_gioco --profile prova 2>&1 | grep -E "^error" -A12 | head -50
[ ${PIPESTATUS[0]} = 0 ] || exit 1
rm -f uscite/a/*.png uscite/a.jpg
T=${T:-175} ./foto.sh uscite/a "$1" --misura ${M:-800x450} --attesa ${A:-10} | grep -vE "in corso|fatta a"
f=(); for i in ${1//,/ }; do [ -f uscite/a/$i.png ] && f+=(uscite/a/$i.png); done
python3 strumenti/sg_prove/foglio.py uscite/a.jpg ${2:-2} ${3:-900} "${f[@]}"
