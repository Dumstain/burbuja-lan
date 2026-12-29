#!/bin/bash
# Arma lo que se pega en «Cloud-Init User-Data» al crear la máquina: cuatro renglones que bajan arranque.sh de un commit publicado,
# comprueban que sea este mismo y lo corren. Van sin comillas ni guiones dobles, que algunos teléfonos cambian por otros.
#
#   bash herramientas/faro/para-pegar.sh <commit> [NOMBRE=faro.tu-dominio.org FICHA=si …]
set -euo pipefail
commit=$1
shift
de=https://raw.githubusercontent.com/${GITHUB_REPOSITORY:-Dumstain/burbuja-lan}/$commit/herramientas/faro/arranque.sh
suma=$(sha256sum < "$(dirname "$0")/arranque.sh" | cut -d' ' -f1)
if [ "$(curl -fsSL --retry 5 "$de" | sha256sum | cut -d' ' -f1)" != "$suma" ]; then
  echo "El arranque.sh publicado en $commit no es el de esta carpeta" >&2
  exit 1
fi
cat <<FIN
#!/bin/bash
cd /root
until curl -fsSLO $de; do sleep 20; done
sha256sum arranque.sh | grep ^$suma && bash arranque.sh${*:+ $*}
FIN
