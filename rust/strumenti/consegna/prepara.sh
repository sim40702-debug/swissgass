#!/bin/bash
# Mette insieme programma, dati e risorse. Uso: prepara.sh Windows|Mac-arm64|Mac-x64|Linux CARTELLA_DEL_PROGRAMMA
set -euo pipefail
cd "$(dirname "$0")/../.."
nome=$1; prog=$2
fuori=uscite/consegna
rm -rf "$fuori"; mkdir -p "$fuori"
versione=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

copia_risorse() {   # $1 = cartella che contiene dati/ e risorse/
  mkdir -p "$1/dati" "$1/risorse"
  cp dati/R_2696_1106.sgr dati/orizzonte.sgo "$1/dati/"
  cp -R risorse/. "$1/risorse/"
  cp ASSET_LICENZE.md "$1/LICENZE.md"
}

case $nome in
  Windows | Linux)
    c="$fuori/Swissgass-$versione-$nome"
    mkdir -p "$c"
    est=""; [ "$nome" = Windows ] && est=".exe"
    cp "$prog/swissgass$est" "$c/Swissgass$est"
    copia_risorse "$c"
    cp strumenti/consegna/LEGGIMI.txt "$c/"
    # versione portatile: impostazioni e risultati restano nella cartella del gioco
    : > "$c/portatile.txt"
    ;;
  Mac-*)
    app="$fuori/Swissgass.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$prog/swissgass" "$app/Contents/MacOS/Swissgass"
    copia_risorse "$app/Contents/Resources"
    [ -f ../anteprima/build/icon.icns ] && cp ../anteprima/build/icon.icns "$app/Contents/Resources/"
    sed "s/VERSIONE/$versione/" strumenti/consegna/Info.plist > "$app/Contents/Info.plist"
    codesign --force --deep --sign - "$app"
    hdiutil create -volname Swissgass -srcfolder "$app" -ov -format UDZO "$fuori/Swissgass-$versione-$nome.dmg"
    rm -rf "$app"
    ;;
esac
du -sh "$fuori"/*
