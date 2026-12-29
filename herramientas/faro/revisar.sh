#!/bin/bash
# Mira desde fuera si un faro está bien, sin entrar a la máquina:
#
#   bash herramientas/faro/revisar.sh [nombre]
#
# Sale con 0 si todo está bien o si el nombre no existe, que es la forma de apagarlo.
nombre=${1:-mx1.faros.burbujalan.com}
fallos=0
bien() { echo "BIEN   $*"; }
mal() { echo "FALLO  $*"; fallos=$((fallos + 1)); }
pide() { curl -s -m 15 "$@"; }

pide -o /dev/null "https://$nombre/healthz"
if [ $? = 6 ]; then
  echo "APAGADO  $nombre no existe: o no le han puesto el nombre, o lo quitaron para apagarlo"
  exit 0
fi

if pide -I "https://$nombre/" | grep -qi '^cf-ray'; then
  mal "el nombre pasa por Cloudflare: en su página, la nube de ese registro tiene que estar gris"
fi

sano() { # qué es, dirección
  local r
  r=$(pide -w ' %{time_connect}' "$2")
  if [[ $r == *'"status":"ok"'* ]]; then
    bien "$1 contesta a $(awk '{ printf "%d", $NF * 1000 }' <<< "$r") ms, versión $(grep -o '"version":"[^"]*' <<< "$r" | cut -d'"' -f4)"
  else
    mal "$1 no contesta, o está lleno"
  fi
}
sano "el puente" "https://$nombre/healthz"
sano "el directorio" "https://$nombre:8443/healthz"

# Una llave que nadie usa: si de verdad busca en lo que tiene guardado, contesta que no está.
codigo=$(pide -o /dev/null -w '%{http_code}' "https://$nombre:8443/pkarr/os1rerkctnnjimxht8my7k9hdwehntzincktgfc4xs6erky13wro")
if [ "$codigo" = 404 ]; then bien "el directorio busca"; else mal "el directorio no busca (contestó $codigo)"; fi

for puerto in 443 8443; do
  if ! hasta=$(openssl s_client -connect "$nombre:$puerto" -servername "$nombre" < /dev/null 2> /dev/null | openssl x509 -noout -enddate 2> /dev/null); then
    mal "el $puerto no enseña su certificado"
    continue
  fi
  dias=$((($(date -d "${hasta#*=}" +%s) - $(date +%s)) / 86400))
  if [ $dias -ge 14 ]; then bien "certificado del $puerto: quedan $dias días"; else mal "certificado del $puerto: quedan $dias días y no se renovó"; fi
done

for puerto in 22 5300 8080 9090 9117; do
  if timeout 4 bash -c "exec 3<> /dev/tcp/$nombre/$puerto" 2> /dev/null; then mal "el puerto $puerto está abierto"; fi
done

if [ $fallos = 0 ]; then echo "Todo bien"; else echo "Hay $fallos fallos"; exit 1; fi
