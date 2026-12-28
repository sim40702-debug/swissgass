#!/usr/bin/env bash
# Prepara un worktree (o una copia) del progetto per avviare e provare il gioco:
# collega le cartelle che non stanno in git (dati della mappa, moduli di npm, Playwright) a quelle della copia principale.
#   bash tools/grafica/prepara_worktree.sh [cartella_principale]      (di solito /home/user/swissgass)
# Da lanciare dalla radice del worktree. Non scarica niente e si puo' rilanciare.
set -euo pipefail
PRINCIPALE="${1:-/home/user/swissgass}"
QUI="$(pwd)"
[ -f "$QUI/anteprima/package.json" ] || { echo "Lancia dalla radice del progetto (manca anteprima/package.json)"; exit 1; }
if [ "$QUI" != "$PRINCIPALE" ]; then
  for c in dati cantone node_modules; do
    [ -e "$PRINCIPALE/anteprima/$c" ] || { echo "Manca $PRINCIPALE/anteprima/$c"; exit 1; }
    [ -e "$QUI/anteprima/$c" ] || ln -s "$PRINCIPALE/anteprima/$c" "$QUI/anteprima/$c"
  done
fi
PW="$(node -e "console.log(require('path').dirname(require.resolve('playwright/package.json')))" 2>/dev/null || true)"
[ -n "$PW" ] || PW="/opt/node-tools/node_modules/playwright"
for d in tools/grafica tools/anteprima_prova; do
  mkdir -p "$QUI/$d/node_modules"
  [ -e "$QUI/$d/node_modules/playwright" ] || ln -s "$PW" "$QUI/$d/node_modules/playwright"
done
echo "Pronto: $QUI (dati, cantone, node_modules, playwright collegati)"
