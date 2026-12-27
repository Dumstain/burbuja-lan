#!/bin/bash
# Arma salida/burbuja-lan.deb y salida/burbuja-lan.tar.gz en Linux (x86_64, Debian o Ubuntu), con sus licencias.
#   sudo bash herramientas/linux-dependencias.sh   # una vez
#   bash herramientas/empaquetar.sh
# No necesita ser administrador. Usa dpkg-dev, dpkg-deb y python3.
set -euo pipefail
umask 022

raiz="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
paquete="$raiz/paquete/linux"
salida="$raiz/salida"
destino=x86_64-unknown-linux-gnu
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$raiz/target}"
cd "$raiz"
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)

# Las rutas de esta máquina se cambian por nombres neutros, en Rust y en lo que venga en C (gana la última que coincida).
banderas=()
CFLAGS=""
for par in "$HOME=/usuario" "$raiz=/burbuja" "$CARGO_HOME=/cargo" "$RUSTUP_HOME=/rustup" "$CARGO_TARGET_DIR=/compilado"; do
  banderas+=("--remap-path-prefix=$par")
  CFLAGS+=" -ffile-prefix-map=$par"
done
export CFLAGS
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; printf '%s' "${banderas[*]}")
export CARGO_ENCODED_RUSTFLAGS

mkdir -p "$salida"
echo '*' > "$salida/.gitignore"
# Primero las licencias: van dentro del ejecutable.
export BURBUJA_LICENCIAS="$salida/LICENCIAS-linux.txt"
python3 herramientas/licencias.py --target "$destino" --salida "$BURBUJA_LICENCIAS"

# Con --target las banderas solo tocan lo que se entrega, no los guiones de compilación.
cargo build --release --locked -p app --target "$destino"
programa="$CARGO_TARGET_DIR/$destino/release/burbuja"

python3 herramientas/revisar_binario.py "$programa"
dicho=$(timeout 30 "$programa" --version)
[[ "$dicho" == "Burbuja LAN $version" ]] || { echo "--version dijo '$dicho' y se esperaba 'Burbuja LAN $version'" >&2; exit 1; }

taller=$(mktemp -d)
trap 'rm -rf "$taller"' EXIT

# --- .deb ---
raiz_deb="$taller/debian/burbuja-lan"
doc="$raiz_deb/usr/share/doc/burbuja-lan"
install -Dm755 "$programa" "$raiz_deb/usr/bin/burbuja"
install -Dm644 "$paquete/io.github.dumstain.burbuja.policy" "$raiz_deb/usr/share/polkit-1/actions/io.github.dumstain.burbuja.policy"
install -Dm644 "$paquete/burbuja-lan.desktop" "$raiz_deb/usr/share/applications/burbuja-lan.desktop"
install -Dm644 crates/app/recursos/icono.png "$raiz_deb/usr/share/icons/hicolor/256x256/apps/burbuja-lan.png"
install -Dm644 "$paquete/copyright" "$doc/copyright"
install -Dm644 "$paquete/LEEME.txt" "$doc/LEEME.txt"
install -Dm644 "$salida/LICENCIAS-linux.txt" "$doc/LICENCIAS.txt"
install -d "$raiz_deb/usr/share/man/man1"
gzip -9n < "$paquete/burbuja.1" > "$raiz_deb/usr/share/man/man1/burbuja.1.gz"

# Dependencias de verdad: las enlazadas las dice dpkg-shlibdeps; las que se cargan al vuelo (ventana y gráficos) se leen
# del propio ejecutable, por su nombre.
printf 'Source: burbuja-lan\n\nPackage: burbuja-lan\nArchitecture: any\n' > "$taller/debian/control"
# Con DEBIAN ya puesta, dpkg-shlibdeps reconoce la carpeta como la del paquete y no se queja.
mkdir -p "$raiz_deb/DEBIAN"
enlazadas=$(cd "$taller" && dpkg-shlibdeps -O debian/burbuja-lan/usr/bin/burbuja | sed -n 's/^shlibs:Depends=//p')
[[ -n "$enlazadas" ]] || { echo "dpkg-shlibdeps no encontró ninguna dependencia" >&2; exit 1; }
al_vuelo=()
for par in libEGL.so.1=libegl1 libGL.so.1=libgl1 libX11.so.6=libx11-6 libX11-xcb.so.1=libx11-xcb1 libXcursor.so.1=libxcursor1 \
           libXi.so.6=libxi6 libXrandr.so.2=libxrandr2 libXrender.so.1=libxrender1 libxcb.so.1=libxcb1 libxkbcommon.so.0=libxkbcommon0 \
           libxkbcommon-x11.so.0=libxkbcommon-x11-0 libwayland-client.so.0=libwayland-client0 libwayland-cursor.so.0=libwayland-cursor0 \
           libwayland-egl.so.1=libwayland-egl1; do
  if grep -qaF "${par%=*}" "$programa"; then al_vuelo+=("${par#*=}"); fi
done
[[ ${#al_vuelo[@]} -gt 0 ]] || { echo "el ejecutable no nombra ninguna biblioteca gráfica: revisa la lista de empaquetar.sh" >&2; exit 1; }
# pkexec pide el permiso para la tarjeta de red; en distribuciones viejas viene dentro de policykit-1.
dependencias="$enlazadas, $(IFS=,; echo "${al_vuelo[*]}" | sed 's/,/, /g'), pkexec | policykit-1"

cat > "$raiz_deb/DEBIAN/control" <<CONTROL
Package: burbuja-lan
Version: $version
Section: games
Priority: optional
Architecture: amd64
Maintainer: Dumstain <Dumstain@users.noreply.github.com>
Homepage: https://github.com/Dumstain/burbuja-lan
Installed-Size: $(du -sk "$raiz_deb/usr" | cut -f1)
Depends: $dependencias
Recommends: xdg-utils, xdg-desktop-portal | zenity
Description: LAN games with your friends over the internet
 Burbuja LAN puts your friends' computers in one private, encrypted network so that
 games with a LAN mode find each other. No accounts, no server of its own.
 .
 Junta las computadoras de tus amigos en una red privada para jugar juegos LAN
 por internet, sin cuentas.
CONTROL
dpkg-deb --root-owner-group --build "$raiz_deb" "$salida/burbuja-lan.deb"

# --- .tar.gz, para las distribuciones sin apt ---
carpeta="$taller/tar/burbuja-lan"
install -Dm755 "$programa" "$carpeta/burbuja"
install -Dm755 "$paquete/instalar.sh" "$carpeta/instalar.sh"
install -Dm644 -t "$carpeta" "$paquete/io.github.dumstain.burbuja.policy" "$paquete/burbuja-lan.desktop" "$paquete/burbuja.1" \
  "$paquete/LEEME.txt" LICENSE
install -Dm644 crates/app/recursos/icono.png "$carpeta/burbuja-lan.png"
install -Dm644 "$salida/LICENCIAS-linux.txt" "$carpeta/LICENCIAS.txt"
tar -C "$taller/tar" --sort=name --owner=0 --group=0 --numeric-owner -cf - burbuja-lan | gzip -9n > "$salida/burbuja-lan.tar.gz"

echo "Burbuja LAN $version"
echo "Depends: $dependencias"
(cd "$salida" && for a in burbuja-lan.deb burbuja-lan.tar.gz; do echo "  $a: $(stat -c %s "$a") bytes, sha256 $(sha256sum "$a" | cut -d' ' -f1)"; done)
