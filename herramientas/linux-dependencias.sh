#!/bin/bash
# Lo que hace falta para compilar y probar Burbuja en Debian y Ubuntu.
set -euo pipefail
apt-get update -qq
apt-get install -y --no-install-recommends build-essential pkg-config libasound2-dev libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dri libegl1 libgles2 xvfb iproute2 iptables nftables util-linux
# Bibliotecas que la ventana carga al abrirse, no al compilar.
apt-get install -y --no-install-recommends libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxkbcommon-x11-0
# Pide el permiso para la tarjeta de red. En las distribuciones viejas viene dentro de policykit-1.
apt-get install -y --no-install-recommends pkexec || apt-get install -y --no-install-recommends policykit-1
