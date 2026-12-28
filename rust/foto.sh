#!/bin/bash
# Sviluppo: fotografie con gli shader letti dal disco. Uso: foto.sh cartella id,id [altre opzioni]
cd "$(dirname "$0")"
export SG_DATI=${SG_DATI:-uscite/loc}
c=$1; q=$2; shift 2
mkdir -p "$c"
# una sola alla volta su questa macchina: insieme vanno tutte molto più piano
export NO_COLOR=1 RUST_LOG=${LOG:-warn} SG_SHADER=crates/sg_grafica/src/shaders
flock /tmp/swissgass_foto.lock timeout ${T:-170} ./target/prova/swissgass --foto "$c" "$q" "$@" > "$c/registro.txt" 2>&1
echo "esito $?"
grep -A3 "ERROR" "$c/registro.txt" | cut -c1-300 | head -12
grep -vE "^$|software|un-applied" "$c/registro.txt" | cut -c1-${L:-260} | head -${N:-30}
