#!/bin/bash
# Mette insieme programma, dati e risorse. Uso: prepara.sh Windows|Mac-arm64|Mac-x64|Linux CARTELLA_DEL_PROGRAMMA
#   Windows: cartella portatile (zip) e, se c'è Inno Setup, l'installatore. Mac: .dmg firmato solo in locale.
set -euo pipefail
cd "$(dirname "$0")/../.."
nome=$1; prog=$2
fuori=uscite/consegna
rm -rf "$fuori" uscite/pronto; mkdir -p "$fuori" uscite/pronto
versione=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

copia_risorse() {   # $1 = cartella che contiene dati/ e risorse/
  mkdir -p "$1/dati" "$1/risorse"
  # Locarno ridotta (cuore + 1 km): con quella intera l'installatore supera i 170 MB
  local locarno=dati/snello/R_2696_1106.sgr
  if [ ! -f "$locarno" ]; then echo "Manca $locarno (sg_converti snello)" >&2; exit 1; fi
  cp "$locarno" dati/orizzonte.sgo "$1/dati/"
  cp -R risorse/moto risorse/auto risorse/vita risorse/natura.sgn risorse/cantone.json "$1/risorse/"
  # materiali a 512 punti: quelli da 1024 si scaricano a parte
  cp risorse/materiali_base.sgm "$1/risorse/"
  cp ASSET_LICENZE.md "$1/LICENZE.md"
}

case $nome in
  Windows | Linux)
    c=uscite/pronto
    est=""; [ "$nome" = Windows ] && est=".exe"
    cp "$prog/swissgass$est" "$c/Swissgass$est"
    copia_risorse "$c"
    cp strumenti/consegna/LEGGIMI.txt "$c/"
    iscc="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
    if [ "$nome" = Windows ] && [ -x "$iscc" ]; then
      SG_VERSIONE=$versione "$iscc" //Qp strumenti/consegna/Swissgass.iss
    fi
    # versione portatile: impostazioni e risultati restano nella cartella del gioco
    p="$fuori/Swissgass-rs-$versione-$nome-Portatile"
    mv "$c" "$p"; : > "$p/portatile.txt"
    ;;
  Mac-*)
    app="uscite/pronto/Swissgass.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$prog/swissgass" "$app/Contents/MacOS/Swissgass"
    copia_risorse "$app/Contents/Resources"
    ic=uscite/pronto/icon.iconset; mkdir -p "$ic"
    for l in 16 32 128 256 512; do
      sips -z $l $l strumenti/consegna/icona_mac.png --out "$ic/icon_${l}x$l.png" > /dev/null
      sips -z $((l * 2)) $((l * 2)) strumenti/consegna/icona_mac.png --out "$ic/icon_${l}x$l@2x.png" > /dev/null
    done
    iconutil -c icns "$ic" -o "$app/Contents/Resources/icon.icns"; rm -rf "$ic"
    sed "s/VERSIONE/$versione/" strumenti/consegna/Info.plist > "$app/Contents/Info.plist"
    codesign --force --deep --sign - "$app"
    ln -s /Applications uscite/pronto/Applicazioni
    hdiutil create -volname Swissgass -srcfolder uscite/pronto -ov -format UDZO "$fuori/Swissgass-rs-$versione-$nome.dmg"
    ;;
esac
du -sh "$fuori"/*
# limiti dell'installatore: 170 MB su Windows, 215 su Mac
for f in "$fuori"/*Installazione.exe "$fuori"/*.dmg; do
  [ -f "$f" ] || continue
  limite=170; [[ "$f" == *.dmg ]] && limite=215
  mega=$(($(wc -c < "$f") / 1000000))
  echo "$(basename "$f"): $mega MB (limite $limite)"
  if [ "$mega" -gt "$limite" ]; then echo "Troppo grande" >&2; exit 1; fi
done
