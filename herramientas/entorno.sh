# Uso: source herramientas/entorno.sh
# En una PC de trabajo, Rust y lo compilado pueden vivir en un «taller»: .herramientas por omisión, o la carpeta escrita en el archivo
# .taller (Git Bash). Si no hay ninguno de los dos no cambia nada: se usa el Rust de la máquina.
RAIZ_BURBUJA="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Una copia de trabajo de git usa las herramientas de la carpeta principal.
PRINCIPAL="$RAIZ_BURBUJA"
[ -d "$PRINCIPAL/.herramientas/cargo" ] || PRINCIPAL="$(cd "$RAIZ_BURBUJA" && dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null || echo "$RAIZ_BURBUJA/.git")")"
if [ -d "$PRINCIPAL/.herramientas/cargo" ] || [ -f "$PRINCIPAL/.taller" ]; then
    TALLER="$(cat "$PRINCIPAL/.taller" 2>/dev/null || cygpath -m "$PRINCIPAL/.herramientas")"
    export CARGO_HOME="$(cygpath -m "$PRINCIPAL/.herramientas/cargo")"
    export RUSTUP_HOME="$TALLER/rustup" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$TALLER/compilado}" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-10}"
    export PATH="$(cygpath -u "$CARGO_HOME")/bin:$PATH"
fi
