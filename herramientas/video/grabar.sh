#!/usr/bin/env bash
# Hace los diez videos (docs/video.md) de principio a fin: bash herramientas/video/grabar.sh CARPETA [NOMBRE...]
# El trailer lleva sonido; los cortos van mudos. Lo que solo sirve para armarlos queda en CARPETA/partes.
set -euo pipefail
salida=${1:?"falta la carpeta donde dejar los videos"}
shift
mkdir -p "$salida/partes"
salida=$(cd "$salida" && pwd -W 2>/dev/null || pwd)
cd "$(dirname "$0")/../.."
partes=$salida/partes
# En Linux suele llamarse python3; en Windows, «python3» puede ser solo un acceso a la tienda.
python=$(command -v python || command -v python3 || echo python)
nombres=${*:-trailer casa casa-telefono escudo capsula}

bash herramientas/c.sh build --release -p app --no-default-features --features estudio --example video
grabar() {
    bash herramientas/c.sh run -q --release -p app --no-default-features --features estudio --example video -- "$@"
}

if [[ " $nombres " == *" trailer "* ]]; then
    [[ -f $partes/musica.wav ]] || "$python" herramientas/video/musica.py "$partes/musica.wav"
    bash herramientas/c.sh run -q --release -p sonido --example guardar_wav -- "$partes/sonidos"
fi

for nombre in $nombres; do
    for idioma in es en; do
        n=$nombre-$idioma
        grabar "$nombre" "$idioma" "$partes"
        if [[ $nombre == trailer ]]; then
            "$python" herramientas/video/mezclar.py "$partes/musica.wav" "$partes/sonidos" "$partes/$n.sonidos.json" "$partes/$n.wav"
            ffmpeg -v error -y -i "$partes/$n.mp4" -i "$partes/$n.wav" -map 0:v -map 1:a -c:v copy \
                -c:a aac -b:a 256k -movflags +faststart "$salida/$n.mp4"
        else
            ffmpeg -v error -y -i "$partes/$n.mp4" -map 0:v -c copy -movflags +faststart "$salida/$n.mp4"
        fi
        echo "$salida/$n.mp4"
    done
done
