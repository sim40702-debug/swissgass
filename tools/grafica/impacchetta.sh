#!/usr/bin/env bash
# Prepara un pacchetto Windows da provare, senza ricostruire Electron.
#
# Parte dal pacchetto portatile ufficiale gia' estratto (cartella con Swissgass.exe e
# resources/app) e ci mette dentro il codice e le risorse grafiche di questo ramo.
# Dati del mondo, modelli e node_modules restano quelli del pacchetto ufficiale.
#
# Uso:  bash tools/grafica/impacchetta.sh <cartella-estratta> <file-zip-in-uscita>
set -euo pipefail

estratto="${1:?manca la cartella del pacchetto estratto}"
uscita="${2:?manca il nome del file zip}"
radice="$(cd "$(dirname "$0")/../.." && pwd)"
app="$estratto/resources/app"

[ -f "$estratto/Swissgass.exe" ] || { echo "In $estratto non c'e' Swissgass.exe"; exit 1; }
[ -d "$app" ] || { echo "In $estratto non c'e' resources/app"; exit 1; }

# Codice: sostituito per intero, cosi' non restano file vecchi
for cartella in src grafica terzi; do
  rm -rf "$app/$cartella"
  cp -r "$radice/anteprima/$cartella" "$app/$cartella"
done
for file in index.html stile.css main.js preload.js aggiornamenti.js regioni_main.js package.json; do
  cp "$radice/anteprima/$file" "$app/$file"
done

# Controllo: ogni file importato dal codice deve esserci nel pacchetto
mancanti=0
while IFS= read -r f; do
  [ -e "$app/$f" ] || { echo "MANCA nel pacchetto: $f"; mancanti=1; }
done < <(cd "$radice/anteprima" && git ls-files src grafica terzi index.html stile.css)
[ "$mancanti" = 0 ] || exit 1

rm -f "$uscita"
(cd "$(dirname "$estratto")" && zip -qr -1 "$uscita" "$(basename "$estratto")")
ls -lh "$uscita"
