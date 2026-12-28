#!/usr/bin/env bash
# Prepara il pacchetto nuovo (.sgr) di una regione, dallo scaricamento alla verifica.
#
#   rust/strumenti/converti_regione.sh R_2712_1106              scarica, estrae, converte, verifica
#   rust/strumenti/converti_regione.sh R_2712_1106 <cartella>   usa i dati gia' scompattati in <cartella>
#
# Legge soltanto dalla pre-release "ticino-completo-dati": non pubblica e non cambia niente su GitHub.
# I file di lavoro (circa 700 MB) stanno in una cartella provvisoria e vengono cancellati alla fine, anche se qualcosa va storto.
#   USCITA=<cartella>        dove mettere il .sgr (se manca: rust/dati)
#   LAVORO=<cartella>        dove creare la cartella provvisoria (se manca: rust/dati)
#   SG_CONVERTI=<programma>  sg_converti gia' costruito (se manca lo costruisce)
#   CARGO_TARGET_DIR, JOBS   come sempre per cargo
set -euo pipefail

REPO="sim40702-debug/swissgass"
RELEASE="ticino-completo-dati"
qui="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
rust="$(dirname "$qui")"

id="${1:-}"
if [[ ! "$id" =~ ^R_[0-9]{4}_[0-9]{4}$ ]]; then
  echo "Uso: $0 R_2712_1106 [cartella con i dati gia' scompattati]" >&2
  exit 2
fi
uscita="${USCITA:-$rust/dati}"
mkdir -p "$uscita" "${LAVORO:-$rust/dati}"
lavoro="$(mktemp -d "${LAVORO:-$rust/dati}/lavoro_${id}_XXXX")"
trap 'rm -rf "$lavoro"' EXIT

dati="${2:-}"
if [[ -z "$dati" ]]; then
  dati="$lavoro/dati"
  mkdir -p "$dati"
  nome="regione_$id.tar.gz"
  echo "== Scarico $nome"
  read -r asset lunghezza impronta < <(gh api "repos/$REPO/releases/tags/$RELEASE" \
    --jq ".assets[] | select(.name == \"$nome\") | \"\(.id) \(.size) \(.digest // \"-\")\"") || true
  if [[ -z "${asset:-}" ]]; then echo "Nella release $RELEASE non c'e' $nome" >&2; exit 1; fi
  gh api -H "Accept: application/octet-stream" "repos/$REPO/releases/assets/$asset" > "$lavoro/$nome"
  if [[ "$(stat -c %s "$lavoro/$nome" 2>/dev/null || stat -f %z "$lavoro/$nome")" != "$lunghezza" ]]; then
    echo "Scaricamento incompleto: $nome doveva essere di $lunghezza byte" >&2; exit 1
  fi
  if [[ "$impronta" == sha256:* ]]; then
    fatta="$( (sha256sum "$lavoro/$nome" 2>/dev/null || shasum -a 256 "$lavoro/$nome") | cut -d' ' -f1)"
    if [[ "$fatta" != "${impronta#sha256:}" ]]; then echo "$nome e' rovinato: l'impronta non torna" >&2; exit 1; fi
  fi
  tar -xzf "$lavoro/$nome" -C "$dati" --no-same-owner
  rm -f "$lavoro/$nome"
fi

echo "== Estraggo con il codice della 0.18.0"
node --no-warnings "$qui/estrai/estrai.mjs" "$dati" "$lavoro/intermedi"

echo "== Converto e verifico"
programma="${SG_CONVERTI:-}"
if [[ -z "$programma" ]]; then
  (cd "$rust" && cargo build --release -p sg_converti ${JOBS:+-j "$JOBS"})
  programma="${CARGO_TARGET_DIR:-$rust/target}/release/sg_converti"
fi
"$programma" converti "$dati" "$lavoro/intermedi" "$uscita/$id.sgr"
"$programma" verifica "$uscita/$id.sgr"
echo "== Fatto: $uscita/$id.sgr"
echo "   Se nella stessa cartella ci sono regioni vicine: $programma unisci $uscita"
