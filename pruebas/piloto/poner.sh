#!/bin/bash
# Pone en esta máquina desechable un Dolphin y, en Linux, un escritorio donde abrirlo: poner.sh paquete|flatpak|appimage|windows
# Deja en DOLPHIN, para los pasos que siguen, cómo se abre; y en IDIOMAS, los que hay que probar.
set -euo pipefail
aqui=$(dirname "$0")
[ "$1" = paquete ] || version=$(bash "$aqui/cual.sh")
idiomas=es,
# A veces una descarga se queda detenida: a los tres minutos se empieza otra vez, y lo que ya bajó no se repite.
apt() { sudo timeout -k 9 180 apt-get -qq -o Acquire::Retries=3 "$@" > /dev/null; }
escritorio() {
  apt update || apt update
  local todo="xvfb icewm weston xwayland dbus dbus-tests at-spi2-core python3-xlib libgl1-mesa-dri \
    libglx-mesa0 libegl1 libopengl0 libxcb-cursor0 libsm6 libasound2t64 libpulse0 libbluetooth3 libevdev2 libxi6 libxrandr2 libxkbcommon-x11-0 \
    fuse3 flatpak"
  # shellcheck disable=SC2086
  apt install -y --no-install-recommends $todo || { sudo dpkg --configure -a; apt install -y --no-install-recommends $todo; }
}
case $1 in
  paquete)
    sed -i '/^NoExtract/d' /etc/pacman.conf  # la imagen de Docker se salta los idiomas
    pacman -Syu --noconfirm --needed dolphin-emu plasma-integration xorg-server-xvfb icewm weston xorg-xwayland dbus at-spi2-core python-xlib mesa \
      > pacman.log 2>&1 || { tail -30 pacman.log; exit 1; }
    pacman -Q dolphin-emu qt6-base plasma-integration
    dolphin=dolphin-emu
    ;;
  flatpak)
    escritorio
    bash "$aqui/bajar.sh" dolphin-$version-x86_64.flatpak
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    # A veces la descarga se queda detenida; la segunda vez sigue donde iba.
    timeout 200 flatpak install --user -y --noninteractive ./dolphin-$version-x86_64.flatpak > flatpak.log 2>&1 \
      || flatpak install --user -y --noninteractive ./dolphin-$version-x86_64.flatpak > flatpak.log 2>&1 || { tail -30 flatpak.log; exit 1; }
    # Se abre como el de Flathub, que no ve las carpetas de la persona: hay que dárselas.
    dolphin="flatpak run --user --filesystem=/tmp/prueba org.DolphinEmu.dolphin-emu"
    ;;
  appimage)
    escritorio
    bash "$aqui/bajar.sh" dolphin-$version-x64.AppImage
    chmod +x dolphin-$version-x64.AppImage
    dolphin=$PWD/dolphin-$version-x64.AppImage
    # Busca los suyos donde los pondría el paquete de la distribución: sin ese paquete, siempre sale en inglés.
    idiomas=
    ;;
  windows)
    bash "$aqui/bajar.sh" dolphin-$version-x64.7z
    7z x dolphin-$version-x64.7z -oC:/dolphin -y > /dev/null
    dolphin='C:\dolphin\Dolphin-x64\Dolphin.exe'
    idiomas=es,,ja,ar,de
    ;;
esac
[ "$1" = windows ] || chmod +x baja/piloto
printf '%s\n' "DOLPHIN=$dolphin" "IDIOMAS=$idiomas" >> "$GITHUB_ENV"
