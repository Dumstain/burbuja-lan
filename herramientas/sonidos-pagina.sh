#!/usr/bin/env bash
# Deja en pagina/src/sonidos los sonidos de la página, hechos con el mismo código que la aplicación: bash herramientas/sonidos-pagina.sh
# Los ambientes dan vueltas cada 40 s y traen medio segundo más de su propio ciclo en cada orilla, porque AAC deforma los bordes:
# en la página, AudioBufferSourceNode con loop = true, loopStart = 0.5 y loopEnd = 40.5.
set -euo pipefail
cd "$(dirname "$0")/.."
trabajo=$(mktemp -d)
trap 'rm -rf "${trabajo:?}"' EXIT
wav=$(cygpath -m "$trabajo" 2>/dev/null || echo "$trabajo")
sale=pagina/src/sonidos
mkdir -p "$sale"
bash herramientas/c.sh run -q --release -p sonido --example guardar_wav -- "$wav" 40 >/dev/null

guardar() { # ORIGEN NOMBRE CALIDAD [OPCIONES]
    ffmpeg -v error -y -i "$wav/$1.wav" "${@:4}" -c:a aac -b:a "$3" -map_metadata -1 -fflags +bitexact -flags:a +bitexact \
        -movflags +faststart "$sale/$2.m4a"
}
for s in reventar inflar entrar jugar zambullida superficie hoja; do guardar "$s" "$s" 96k; done
# Los cuatro primeros pasos de la melodía: Mi, Fa sostenido, Sol sostenido y Si.
guardar gota gota-1 96k
for paso in 2 3 4; do guardar "variantes/gota-$paso" "gota-$paso" 96k; done
# De 39.5 a 80.5 s, dando vueltas. Sin pns y con el codificador simple, las dos orillas del ciclo salen casi iguales.
vueltas=(-af "aloop=2:size=$((40 * 48000)),atrim=start_sample=$((79 * 24000)):end_sample=$((161 * 24000))" -aac_pns 0 -aac_coder fast)
guardar ambiente-dia ambiente-dia 56k "${vueltas[@]}"
guardar ambiente-noche ambiente-noche 56k "${vueltas[@]}"
guardar ambiente-hondo ambiente-hondo 40k "${vueltas[@]}"

pesan=$(cat "$sale"/*.m4a | wc -c)
echo "$sale: $((pesan / 1024)) KB"
[ "$pesan" -lt 1100000 ] || { echo "pesan más de 1.1 MB"; exit 1; }
