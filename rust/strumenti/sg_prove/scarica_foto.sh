#!/bin/bash
# Scarica le fotografie fatte da GitHub (rust-foto.yml). Uso: scarica_foto.sh NUMERO_DEL_GIRO CARTELLA
set -euo pipefail
r=repos/sim40702-debug/swissgass
mkdir -p "$2"
gh api "$r/actions/runs/$1/artifacts?per_page=100" --jq '.artifacts[]|select(.name|startswith("foto"))|"\(.id) \(.name)"' | while read -r id nome; do
  [ -d "$2/.$nome" ] && continue
  gh api "$r/actions/artifacts/$id/zip" > "$2/x.zip"
  mkdir -p "$2/.$nome" && unzip -q -o "$2/x.zip" -d "$2/.$nome" && rm "$2/x.zip"
  # le righe con più inquadrature sono prove di altri profili: restano nella loro cartella, se no coprono le foto in Alta
  case "$nome" in *+*) continue ;; esac
  cp "$2/.$nome"/*.png "$2/" 2>/dev/null || true
done
grep -h "ms a fotogramma" "$2"/.*/registro.txt || true
grep -l ERROR "$2"/.*/registro.txt || true
ls "$2"
