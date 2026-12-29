#!/bin/bash
# Baja uno de los Dolphin oficiales y comprueba que es el que se esperaba: bajar.sh dolphin-2612-x64.7z
# Los que hay son los de dolphin.sha256, del más viejo al más nuevo. Cuando sale otro se agrega ahí, y con ese se hacen todas las pruebas. Solo con
# CUAL=nuevo se acepta uno que no esté: su renglón queda en el resumen, para agregarlo.
set -euo pipefail
suma=$(dirname "$0")/dolphin.sha256
version=${1#dolphin-}
# Si se queda callado a media descarga, empieza otra vez.
curl -fsSL --connect-timeout 20 --speed-limit 10000 --speed-time 30 --retry 5 --retry-all-errors -O "https://dl.dolphin-emu.org/releases/${version%%-*}/$1"
if [ "${CUAL:-}" = nuevo ] && ! grep -q " $1\$" "$suma"; then
  sha256sum "$1" | tee -a "$GITHUB_STEP_SUMMARY"
else
  grep " $1\$" "$suma" | sha256sum --check --quiet
fi
