#!/bin/sh
# Instala Burbuja LAN desde esta carpeta, o la quita. Solo toca los archivos que aparecen aquí abajo.
#   sudo ./instalar.sh              instala en /usr/local
#   sudo ./instalar.sh --quitar     la quita (sirve también la copia que queda en /usr/local/share/doc/burbuja-lan)
# DESTDIR=<carpeta> instala dentro de otra carpeta, para empaquetar o probar; entonces no hace falta sudo.
set -eu
umask 022

aqui=$(cd "$(dirname "$0")" && pwd)
raiz=${DESTDIR:-}
programa="$raiz/usr/local/bin/burbuja"
# polkit anterior a la 126 solo lee las acciones de /usr/share.
politica="$raiz/usr/share/polkit-1/actions/io.github.dumstain.burbuja.policy"
menu="$raiz/usr/local/share/applications/burbuja-lan.desktop"
icono="$raiz/usr/local/share/icons/hicolor/256x256/apps/burbuja-lan.png"
manual="$raiz/usr/local/share/man/man1/burbuja.1"
doc="$raiz/usr/local/share/doc/burbuja-lan"

case "${1:-}" in
"" | --quitar) ;;
*)
  echo "Uso: sudo $0 [--quitar]" >&2
  exit 2
  ;;
esac
if [ -z "$raiz" ] && [ "$(id -u)" -ne 0 ]; then
  echo "Hace falta sudo: sudo $0 ${1:-}" >&2
  exit 1
fi

if [ "${1:-}" = "--quitar" ]; then
  rm -f "$programa" "$politica" "$menu" "$icono" "$manual" "$doc/LEEME.txt" "$doc/LICENSE" "$doc/LICENCIAS.txt" "$doc/instalar.sh"
  if [ -d "$doc" ]; then rmdir "$doc"; fi
  echo "Burbuja LAN quitada. Tus amigos y ajustes siguen en ~/.local/share/burbuja-lan."
  exit 0
fi

for hace_falta in burbuja burbuja-lan.png burbuja-lan.desktop burbuja.1 io.github.dumstain.burbuja.policy LEEME.txt LICENSE LICENCIAS.txt; do
  if [ ! -f "$aqui/$hace_falta" ]; then
    echo "Falta $hace_falta: corre instalar.sh desde la carpeta que salió del .tar.gz" >&2
    exit 1
  fi
done

install -d "${programa%/*}" "${politica%/*}" "${menu%/*}" "${icono%/*}" "${manual%/*}" "$doc"
install -m755 "$aqui/burbuja" "$programa"
# La política nombra la ruta exacta del programa.
sed 's|/usr/bin/burbuja|/usr/local/bin/burbuja|' "$aqui/io.github.dumstain.burbuja.policy" > "$politica"
install -m644 "$aqui/burbuja-lan.desktop" "$menu"
install -m644 "$aqui/burbuja-lan.png" "$icono"
install -m644 "$aqui/burbuja.1" "$manual"
install -m644 "$aqui/LEEME.txt" "$aqui/LICENSE" "$aqui/LICENCIAS.txt" "$doc"
install -m755 "$aqui/instalar.sh" "$doc/instalar.sh"
echo "Burbuja LAN instalada. Para quitarla: sudo sh /usr/local/share/doc/burbuja-lan/instalar.sh --quitar"
