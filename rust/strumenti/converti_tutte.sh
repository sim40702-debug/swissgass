#!/usr/bin/env bash
# Tutte le regioni del Ticino, dalla pre-release della 0.18.0 ai pacchetti da installare e da scaricare.
#
#   rust/strumenti/converti_tutte.sh             mostra soltanto il piano: cosa c'e' gia', cosa manca, quanto posto serve
#   rust/strumenti/converti_tutte.sh --davvero   lo esegue
#
# Una regione alla volta, e i file di lavoro (circa 700 MB) si cancellano prima di passare alla prossima. Se si interrompe basta
# rilanciarlo: le regioni gia' pronte si saltano, e i pacchetti da installare e da scaricare si rifanno sempre alla fine.
# Legge soltanto dalla pre-release dei dati: NON pubblica e non cambia niente su GitHub.
#
#   USCITA=<cartella>   dove lavorare (se manca: rust/uscite/tutte). Dentro:
#       interi/          pacchetti completi, quelli da tenere: da qui si rifanno gli altri due
#       installatore/    la regione di partenza ridotta (cuore + 1 km) e l'orizzonte
#       scaricamento/    tutte le regioni ridotte e manifesto.json
#       rapporto.txt     tempi, dimensioni, controlli, regioni non riuscite
#   PARTENZA=<regione>   quella messa nell'installatore (se manca: R_2696_1106, Locarno)
#   REGIONI="R_.. R_.."  solo queste (se manca: tutte e 19)
#   CANTONE=<cartella>   dati generali del cantone (se manca: anteprima/cantone, o si scaricano)
#   SG_CONVERTI=<programma>  sg_converti gia' costruito (se manca lo costruisce)
#   JOBS                 come sempre per cargo
set -euo pipefail

qui="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
rust="$(dirname "$qui")"
app="$(dirname "$rust")/anteprima"
uscita="${USCITA:-$rust/uscite/tutte}"
partenza="${PARTENZA:-R_2696_1106}"
davvero=no
case "${1:-}" in
  --davvero) davvero=si ;;
  "") ;;
  *) echo "Uso: $0 [--davvero]" >&2; exit 2 ;;
esac

sopra="$uscita"; while [[ ! -d "$sopra" ]]; do sopra="$(dirname "$sopra")"; done

# l'elenco delle regioni e il rilievo del cantone non sono nella repository: 2,5 MB dalla stessa pre-release
cantone="${CANTONE:-$app/cantone}"
if [[ ! -s "$cantone/regioni.json" ]]; then
  cantone="$uscita/cantone"
  if [[ ! -s "$cantone/regioni.json" ]]; then
    echo "Scarico i dati generali del cantone (2,5 MB)"
    mkdir -p "$cantone"
asset="$(gh api repos/sim40702-debug/swissgass/releases/tags/ticino-completo-dati --jq '.assets[] | select(.name == "cantone.tar.gz") | .id')"
    gh api -H "Accept: application/octet-stream" "repos/sim40702-debug/swissgass/releases/assets/$asset" | tar -xzf - -C "$cantone" --no-same-owner
  fi
fi
if [[ -n "${REGIONI:-}" ]]; then
  read -ra regioni <<< "$REGIONI"
else
  mapfile -t regioni < <(node -e '
    const d = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
    for (const r of d.regioni || d) console.log(r.id);' "$cantone/regioni.json")
fi
if [[ ${#regioni[@]} -eq 0 ]]; then echo "Non trovo l'elenco delle regioni" >&2; exit 1; fi
for id in "${regioni[@]}"; do
  if [[ ! "$id" =~ ^R_[0-9]{4}_[0-9]{4}$ ]]; then echo "Nome di regione non valido: $id" >&2; exit 1; fi
done

interi="$uscita/interi"; installatore="$uscita/installatore"; scaricamento="$uscita/scaricamento"
[[ " ${regioni[*]} " == *" $partenza "* ]] || { echo "La regione di partenza $partenza non e' nell'elenco" >&2; exit 1; }
[[ -d "$app/node_modules/three" ]] || echo "ATTENZIONE: manca anteprima/node_modules (npm ci in anteprima/): l'estrazione non puo' partire"
mancano=()
for id in "${regioni[@]}"; do [[ -s "$interi/$id.sgr" ]] || mancano+=("$id"); done

# per regione: 120 MB intera + 70 da scaricare; in piu' 1,5 GB per il lavoro e le copie provvisorie
serve=$(( ${#mancano[@]} * 120 + ${#regioni[@]} * 70 + 1500 ))
liberi=$(( $(df -Pk "$sopra" | awk 'NR == 2 { print $4 }') / 1024 ))
echo "Regioni: ${#regioni[@]}, gia' convertite: $(( ${#regioni[@]} - ${#mancano[@]} ))"
echo "Da convertire: ${mancano[*]:-nessuna}"
echo "Posto sul disco: servono circa $serve MB (stima), liberi $liberi MB"
echo "Uscita: $uscita"
if [[ $davvero == no ]]; then echo "Questo e' solo il piano. Per farlo: $0 --davvero"; exit 0; fi
if (( liberi < serve )); then echo "Non c'e' abbastanza posto sul disco: mi fermo." >&2; exit 1; fi

mkdir -p "$interi" "$installatore" "$scaricamento"
rapporto="$uscita/rapporto.txt"
dico() { echo "$*" | tee -a "$rapporto"; }
mega() { echo "$(( $(wc -c < "$1") / 1000000 )) MB"; }
dico ""; dico "==== $(date '+%F %T')  $(git -C "$rust" rev-parse --short HEAD 2>/dev/null || echo '?')"

programma="${SG_CONVERTI:-}"
if [[ -z "$programma" ]]; then
  (cd "$rust" && cargo build --release -p sg_converti ${JOBS:+-j "$JOBS"})
  programma="${CARGO_TARGET_DIR:-$rust/target}/release/sg_converti"
fi

# 1. Una regione alla volta. Il pacchetto prende il suo nome solo quando ha superato la verifica.
prova="$uscita/in_prova"; mkdir -p "$prova"
non_riuscite=()
for id in ${mancano[@]+"${mancano[@]}"}; do
  inizio=$SECONDS
  rm -f "$prova/$id.sgr"
  if USCITA="$prova" LAVORO="$uscita" SG_CONVERTI="$programma" "$qui/converti_regione.sh" "$id" > "$uscita/$id.log" 2>&1; then
    mv "$prova/$id.sgr" "$interi/$id.sgr"
    dico "$id  convertita in $(( SECONDS - inizio )) s, $(mega "$interi/$id.sgr"), $(grep -m1 -o 'scalini nelle strade: [0-9]*' "$uscita/$id.log" || true)"
  else
    rm -f "$prova/$id.sgr"
    non_riuscite+=("$id")
    dico "$id  NON RIUSCITA: $(tail -n 1 "$uscita/$id.log")  (tutto in $uscita/$id.log)"
  fi
done
rmdir "$prova" 2>/dev/null || true
if [[ ${#non_riuscite[@]} -gt 0 ]]; then
  dico "Mi fermo prima di unire: mancano ${non_riuscite[*]}. Sistemate quelle, si rilancia e il resto non si rifa'."
  exit 1
fi

# 2. I confini, con tutte le regioni presenti e ancora intere: dopo averle ridotte non si puo' piu'.
"$programma" unisci "$interi" 2>&1 | tee -a "$rapporto"
"$programma" cuciture "$interi" 2>&1 | tee -a "$rapporto"
for id in "${regioni[@]}"; do      # una alla volta: aperte tutte insieme non starebbero in memoria
  "$programma" verifica "$interi/$id.sgr" > "$uscita/verifica.log" 2>&1 || { cat "$uscita/verifica.log" >> "$rapporto"; dico "$id non supera la verifica dopo l'unione"; exit 1; }
done

# 3. Orizzonte, pacchetti ridotti, elenco per lo scaricamento.
"$programma" orizzonte "$cantone" "$installatore/orizzonte.sgo" "$interi" 2>&1 | tee -a "$rapporto"
"$programma" snello "$interi/$partenza.sgr" "$installatore/$partenza.sgr"
"$programma" verifica "$installatore/$partenza.sgr" > "$uscita/verifica.log" 2>&1 || { dico "Il pacchetto dell'installatore non va"; exit 1; }
for id in "${regioni[@]}"; do
  "$programma" scarico "$interi/$id.sgr" "$scaricamento/$id.sgr" "$cantone/regioni.json"
  "$programma" verifica "$scaricamento/$id.sgr" > "$uscita/verifica.log" 2>&1 || { dico "$id ridotta non supera la verifica"; exit 1; }
  dico "$id  da scaricare: $(mega "$scaricamento/$id.sgr")"
done
"$programma" manifesto "$scaricamento" "$scaricamento/manifesto.json"
rm -f "$uscita/verifica.log"
dico "Installatore: $(mega "$installatore/$partenza.sgr") + orizzonte $(mega "$installatore/orizzonte.sgo")"
dico "Scaricamento, tutte: $(( $(cat "$scaricamento"/*.sgr | wc -c) / 1000000 )) MB"
dico "FINITO $(date '+%T'). Niente e' stato pubblicato."
