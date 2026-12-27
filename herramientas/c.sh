#!/bin/bash
# cargo con prioridad baja, para que la computadora siga respondiendo. Uso: bash herramientas/c.sh test -p red
source "$(dirname "${BASH_SOURCE[0]}")/entorno.sh"
cd "$RAIZ_BURBUJA" && exec nice -n 10 cargo "$@"
