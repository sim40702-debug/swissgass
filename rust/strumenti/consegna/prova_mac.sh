#!/bin/bash
# Prova l'app su un Mac vero: copia dal .dmg, avvio, immagine dello schermo, benchmark. Uso: prova_mac.sh VERSIONE
set -uo pipefail
v=$1; male=0
dati="$HOME/Library/Application Support/Swissgass"
sw_vers; sysctl -n machdep.cpu.brand_string; system_profiler SPDisplaysDataType | head -20
for tipo in arm64 x64; do
  echo "=== $tipo"
  hdiutil attach "Swissgass-rs-$v-Mac-$tipo.dmg" -nobrowse -mountpoint /tmp/sg > /dev/null || { male=1; continue; }
  ls /tmp/sg
  rm -rf /Applications/Swissgass.app
  ditto /tmp/sg/Swissgass.app /Applications/Swissgass.app
  hdiutil detach /tmp/sg -force > /dev/null
  file /Applications/Swissgass.app/Contents/MacOS/Swissgass
  codesign --verify --deep --strict /Applications/Swissgass.app && echo "firma locale a posto"
  spctl --assess /Applications/Swissgass.app 2>&1 | head -2
  RUST_LOG=info /Applications/Swissgass.app/Contents/MacOS/Swissgass > "esito/avvio-$tipo.txt" 2>&1 &
  p=$!
  for k in 1 2 3 4 5 6; do
    sleep 15
    kill -0 $p 2>/dev/null || break
    screencapture -x "esito/schermo-$tipo-$((k * 15))s.png" 2>/dev/null
  done
  if kill -0 $p 2>/dev/null; then
    echo "$tipo: vivo dopo 90 s, $(($(ps -o rss= -p $p) / 1024)) MB"
    kill $p; sleep 3
  else
    wait $p; echo "$tipo: CHIUSO DA SOLO, codice $?"; male=1
  fi
  grep -E "ERROR|panicked|AdapterInfo" "esito/avvio-$tipo.txt" | cut -c1-300 | head -10
done
# resta installata quella per i Mac Apple, che serve alla prova dell'aggiornamento
hdiutil attach "Swissgass-rs-$v-Mac-arm64.dmg" -nobrowse -mountpoint /tmp/sg > /dev/null
rm -rf /Applications/Swissgass.app; ditto /tmp/sg/Swissgass.app /Applications/Swissgass.app
hdiutil detach /tmp/sg -force > /dev/null
echo "=== benchmark"
/Applications/Swissgass.app/Contents/MacOS/Swissgass --benchmark > esito/benchmark-registro.txt 2>&1 &
p=$!
for k in $(seq 150); do
  sleep 10
  kill -0 $p 2>/dev/null || break
  ls "$dati"/benchmark_*.txt > /dev/null 2>&1 && break
done
[ -d "$dati" ] && ls -la "$dati"
cp "$dati"/benchmark_* esito/ 2>/dev/null || { echo "nessun risultato del benchmark"; tail -5 esito/benchmark-registro.txt; }
cat esito/benchmark_*.txt 2>/dev/null | head -60
kill $p 2>/dev/null
exit $male
