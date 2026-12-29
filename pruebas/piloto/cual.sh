#!/bin/bash
# Con qué Dolphin se prueba: el último de dolphin.sha256 o, con CUAL=nuevo, el último que haya salido.
set -euo pipefail
if [ "${CUAL:-}" = nuevo ]; then
  git ls-remote --tags https://github.com/dolphin-emu/dolphin | sed -n 's|.*refs/tags/\(2[0-9]\{3\}[a-z]\?\)$|\1|p' | LC_ALL=C sort | tail -1
else
  sed -n 's/.* dolphin-\(.*\)-x64.7z$/\1/p' "$(dirname "$0")/dolphin.sha256" | tail -1
fi
