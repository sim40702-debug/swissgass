#!/bin/bash
# Sviluppo: rifà le immagini di prova leggendo gli shader dal disco. Uso: prova_luce.sh [cartella]
cd "$(dirname "$0")"
SG_SHADER=crates/sg_grafica/src/shaders timeout ${T:-110} ./target/prova/swissgass ${1:-uscite/luce} 2>&1 | grep -vE "INFO|^$|software|Deband" | cut -c1-260 | head -${N:-30}
