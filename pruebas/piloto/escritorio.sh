#!/bin/bash
# Un escritorio de mentira con su D-Bus, y ahí adentro lo que se le pida: escritorio.sh x11|wayland orden…
set -euo pipefail
pantalla=$1; shift
export XDG_RUNTIME_DIR=/tmp/correr LIBGL_ALWAYS_SOFTWARE=1
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
if [ "$pantalla" = wayland ]; then
  dice=/tmp/weston.log
  weston --backend=headless --xwayland --width=1600 --height=900 --idle-time=0 --socket=w1 --log=$dice &
  for _ in $(seq 100); do grep -qs 'xserver listening' $dice && break; sleep 0.1; done
  DISPLAY=$(grep -o 'xserver listening on display :[0-9]*' $dice | grep -o ':[0-9]*$')
  export DISPLAY WAYLAND_DISPLAY=w1
else
  export DISPLAY=:5
  Xvfb $DISPLAY -screen 0 1600x900x24 &
  for _ in $(seq 100); do [ -S /tmp/.X11-unix/X5 ] && break; sleep 0.1; done
  icewm > /dev/null 2>&1 &
  sleep 1
fi
exec dbus-run-session -- "$@"
