#!/bin/bash
# Un faro de Burbuja LAN en una máquina nueva: el puente (iroh-relay) y el directorio (iroh-dns-server).
#
# Se corre una vez, como root, al crear la máquina: pegado entero en «Cloud-Init User-Data», o bajado por los renglones que
# arma para-pegar.sh. Vale para un Ubuntu o un Debian recién instalado que no se use para nada más: cierra todos los demás
# puertos, también el de SSH. Qué hace falta, cuánto cuesta y qué arriesgas: docs/puente-propio.md. Al usarlo aceptas las
# condiciones de Let's Encrypt, que da el certificado.

# ---- Lo que puedes cambiar, aquí o al correrlo: bash arranque.sh NOMBRE=faro.tu-dominio.org FICHA=si -------------------
NOMBRE=mx1.faros.burbujalan.com # el nombre que va a apuntar a esta máquina; se lo puedes poner después de crearla
FICHA=no                        # si: solo entra quien traiga la ficha. La inventa la máquina y la dice la orden «faro»
DIRECTORIO=si                   # no: solo el puente. Para tu grupo sobra: Burbuja no le pregunta a otro directorio
SSH=no                          # si: deja abierto el puerto 22. De fábrica solo se entra por la consola del proveedor
ZONA=America/Mexico_City        # para que los reinicios caigan de madrugada
# Vultr regala 2 TB al mes a cada cuenta, además de lo que trae el plan. Con otro proveedor, pon un poco menos de lo que te dé.
TOPE_GB=1900                    # lo que puede mandar en un mes antes de bajarles la velocidad a todos
CORTE_GB=2000                   # y antes de apagarse hasta el día 1

# ---- Lo que ya está medido ---------------------------------------------------------------------------------------------
NORMAL=1000000                  # bytes por segundo que puede mandar cada persona: de sobra para cualquier juego
APRETADO=40000                  # y al pasar el tope del mes: presentarse y jugar algo ligero
CABEN=3000                      # conexiones a la vez en el puente; a la que sigue se le dice que no, y nadie se cae
NUEVAS=200                      # conexiones nuevas por segundo en cada puerto: si todos vuelven a la vez, entran por turnos
POR_IP=300                      # conexiones a la vez desde una misma dirección, para que nadie lo llene solo
NUEVAS_POR_IP=10                # y nuevas por segundo
ACME=                           # otro servidor de certificados, para las pruebas. Vacío es Let's Encrypt

# ---- Los programas, tal como los publica n0: https://github.com/n0-computer/iroh/releases --------------------------------
VERSION=1.7.0
case $(uname -m) in
  x86_64)
    SUMA_PUENTE=5bae9cb4a5cc08a727d2dc8cb1572908daf1311db60daff863b60cb021f53704
    SUMA_DIRECTORIO=5369fa28caed0d697db7b12b60637c89c0444d49d3e1a610b913783e0d7a1396 ;;
  aarch64)
    SUMA_PUENTE=20ce9b66f2f288e6c7ae7debd3db798c9ae0d3a6d2ed3d16d7ef825377062171
    SUMA_DIRECTORIO=561f77a1795c4ca73fbb99542c2088cc633d51bf4b25c0ff67ae04b749d157c0 ;;
  *) echo "Faro: no hay programas para $(uname -m)"; exit 1 ;;
esac

set -euo pipefail
for cambio in "$@"; do declare "$cambio"; done

insiste() {
  until "$@"; do echo "Faro: no salió ($1); otra vez en 30 segundos"; sleep 30; done
}

echo "Faro: programas del sistema"
export DEBIAN_FRONTEND=noninteractive
paquetes() {
  apt-get update -q && apt-get install -qy --no-install-recommends -o DPkg::Lock::Timeout=600 \
    ca-certificates certbot curl ufw unattended-upgrades
}
insiste paquetes

# ---- Los dos programas: primero se comprueban los dos y luego se ponen -------------------------------------------------
bajados=$(mktemp -d)
baja() { # programa, suma
  insiste curl -fsSL -o "$bajados/$1" \
    "https://github.com/n0-computer/iroh/releases/download/v$VERSION/$1-v$VERSION-$(uname -m)-unknown-linux-musl.tar.gz"
  if ! echo "$2  $bajados/$1" | sha256sum --check --status; then
    echo "Faro: la suma de $1 no coincide. No se instala nada"
    exit 1
  fi
}
echo "Faro: bajar y comprobar"
baja iroh-relay "$SUMA_PUENTE"
baja iroh-dns-server "$SUMA_DIRECTORIO"
tar -xzf "$bajados/iroh-relay" -C /usr/local/bin --no-same-owner ./iroh-relay
tar -xzf "$bajados/iroh-dns-server" -C /usr/local/bin --no-same-owner ./iroh-dns-server
rm -r "$bajados"

# ---- Puertas: 443 y 7842 el puente, 8443 el directorio, y el 80 solo se usa mientras se renueva el certificado ---------
echo "Faro: cerrar lo demás"
ufw --force reset
topes=
tope() { topes+="-A ufw-before-input -p tcp -m multiport --dports $1 -m $2 -j REJECT --reject-with tcp-reset\n"; }
# Abrir una conexión cuesta mucho más procesador que tenerla abierta: con estos topes, si vuelven todos a la vez no lo saturan.
tope 443,8443 "hashlimit --hashlimit-name persona --hashlimit-mode srcip --hashlimit-above $NUEVAS_POR_IP/second --hashlimit-burst 100"
tope 443,8443 "hashlimit --hashlimit-name todos --hashlimit-mode dstport --hashlimit-above $NUEVAS/second --hashlimit-burst $NUEVAS"
tope 443,8443 "connlimit --connlimit-above $POR_IP --connlimit-mask 32"
tope 443 "connlimit --connlimit-above $CABEN --connlimit-mask 0"
sed -i "s|^COMMIT|${topes}COMMIT|" /etc/ufw/before.rules
ufw allow 80,443,8443/tcp
ufw allow 7842/udp
if [ "$SSH" = si ]; then ufw allow 22/tcp; else systemctl mask --now ssh.socket ssh.service || true; fi
# De fábrica apunta la IP de cada quien al que no deja pasar.
ufw logging off
# Con 1 GB, Linux solo se acuerda de unas 7,600 conexiones, y de cada una hasta dos minutos después de cerrada. Cada persona abre muchas.
echo "options nf_conntrack hashsize=16384" > /etc/modprobe.d/faro.conf
cat >> /etc/ufw/sysctl.conf <<'FIN'
net/netfilter/nf_conntrack_max=131072
net/netfilter/nf_conntrack_tcp_timeout_time_wait=30
FIN
ufw --force enable
echo 16384 > /sys/module/nf_conntrack/parameters/hashsize || true

# ---- Que se cuide solo -------------------------------------------------------------------------------------------------
timedatectl set-timezone "$ZONA"
cat > /etc/apt/apt.conf.d/52faro <<'FIN'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
Unattended-Upgrade::Automatic-Reboot "true";
Unattended-Upgrade::Automatic-Reboot-Time "04:30";
FIN
if [ -z "$(swapon --show)" ]; then
  { fallocate -l 1G /swap && chmod 600 /swap && mkswap /swap && swapon /swap \
    && echo "/swap none swap sw 0 0" >> /etc/fstab; } || echo "Faro: sigue sin memoria de reserva"
fi

# ---- Configuración -----------------------------------------------------------------------------------------------------
mkdir -p /etc/faro /var/lib/faro
chmod 700 /etc/faro /var/lib/faro
touch /var/lib/faro/gasto
unidades=faro-puente
if [ "$DIRECTORIO" = si ]; then unidades="$unidades faro-directorio"; fi
cat > /etc/faro/faro.conf <<FIN
NOMBRE=$NOMBRE
ACME=$ACME
TOPE_GB=$TOPE_GB
CORTE_GB=$CORTE_GB
UNIDADES="$unidades"
FIN

entrada='access = "everyone"'
if [ "$FICHA" = si ]; then
  [ -s /etc/faro/ficha ] || head -c 24 /dev/urandom | base64 | tr '+/' '-_' > /etc/faro/ficha
  entrada="access.shared_token = [\"$(cat /etc/faro/ficha)\"]"
fi
puente() { # archivo, bytes por segundo, ráfaga
  cat > "/etc/faro/$1.toml" <<FIN
$entrada
http_bind_addr = "127.0.0.1:8080"
enable_quic_addr_discovery = true
enable_metrics = false
key_cache_capacity = 65536

[tls]
https_bind_addr = "0.0.0.0:443"
quic_bind_addr = "0.0.0.0:7842"
hostname = "$NOMBRE"
cert_mode = "Manual"
manual_cert_path = "/run/credentials/faro-puente.service/cert"
manual_key_path = "/run/credentials/faro-puente.service/llave"

[limits.client.rx]
bytes_per_second = $2
max_burst_bytes = $3
FIN
}
puente normal $NORMAL $((NORMAL * 2))
puente apretado $APRETADO 131072
ln -sfn /etc/faro/normal.toml /var/lib/faro/puente.toml

# Solo por HTTPS: el DNS no sale de la máquina. Un registro dura 7 días si nadie lo renueva.
cat > /etc/faro/directorio.toml <<FIN
pkarr_put_rate_limit = "simple"
data_dir = "/var/lib/faro-directorio"

[https]
bind_addr = "0.0.0.0"
port = 8443
domains = ["$NOMBRE"]
cert_mode = "manual"

[dns]
bind_addr = "127.0.0.1"
port = 5300
origins = ["$NOMBRE", "."]
default_soa = "$NOMBRE hostmaster.$NOMBRE 0 10800 3600 604800 3600"
default_ttl = 30

[metrics]
disabled = true

[mainline]
enabled = false
FIN

# ---- Los servicios: sin privilegios, sin registros con datos de nadie, y se levantan solos -------------------------------
vivo=/etc/letsencrypt/live/$NOMBRE
servicio() { # nombre, qué es, su configuración, renglones suyos
  cat > "/etc/systemd/system/$1.service" <<FIN
[Unit]
Description=Faro de Burbuja LAN: $2
# No arranca sin certificado, ni cuando ya se acabó el gasto del mes (ver «gasto» en /usr/local/sbin/faro).
ConditionPathExists=$vivo/fullchain.pem
ConditionPathExists=/var/lib/faro/puente.toml
StartLimitIntervalSec=0

[Service]
$4
LoadCredential=conf:$3
LoadCredential=cert:$vivo/fullchain.pem
LoadCredential=llave:$vivo/privkey.pem
# De fábrica apuntan la IP o la llave de quien se conecta. Si no logran arrancar, el motivo sale igual.
Environment=RUST_LOG=off
# Cada persona es un archivo abierto, y de fábrica solo dejan 1024.
LimitNOFILE=65536
Restart=always
RestartSec=2
KillSignal=SIGINT
TimeoutStopSec=10

DynamicUser=yes
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
LockPersonality=yes
MemoryDenyWriteExecute=yes
PrivateDevices=yes
ProcSubset=pid
ProtectClock=yes
ProtectControlGroups=yes
ProtectHome=yes
ProtectHostname=yes
ProtectKernelLogs=yes
ProtectKernelModules=yes
ProtectKernelTunables=yes
ProtectProc=invisible
RestrictAddressFamilies=AF_INET AF_INET6
RestrictNamespaces=yes
RestrictRealtime=yes
SystemCallArchitectures=native
SystemCallFilter=@system-service
UMask=0077

[Install]
WantedBy=multi-user.target
FIN
}
servicio faro-puente "el puente" /var/lib/faro/puente.toml \
'ExecStart=/usr/local/bin/iroh-relay --config-path ${CREDENTIALS_DIRECTORY}/conf
AmbientCapabilities=CAP_NET_BIND_SERVICE'
servicio faro-directorio "el directorio" /etc/faro/directorio.toml \
"StateDirectory=faro-directorio faro-directorio/cert_cache
ExecStartPre=/bin/ln -sfn /run/credentials/faro-directorio.service/cert /var/lib/faro-directorio/cert_cache/$NOMBRE.crt
ExecStartPre=/bin/ln -sfn /run/credentials/faro-directorio.service/llave /var/lib/faro-directorio/cert_cache/$NOMBRE.key
ExecStart=/usr/local/bin/iroh-dns-server --config \${CREDENTIALS_DIRECTORY}/conf
# Que nunca le quite al puente la memoria ni el procesador.
MemoryMax=300M
CPUWeight=20"

# ---- El cuidador: cada minuto cuenta lo mandado, pide o cambia el certificado y mira que los dos contesten ----------------
cat > /usr/local/sbin/faro <<'FIN'
#!/bin/bash
# El cuidador del faro. systemd lo llama cada minuto («faro minuto»); a mano, «faro» dice cómo está todo.
. /etc/faro/faro.conf
cd /var/lib/faro || exit
vivo=/etc/letsencrypt/live/$NOMBRE

# Lo que sale de la máquina en el mes, que es lo que cobra el proveedor. Se acuerda aunque se reinicie: «gasto» guarda el mes,
# qué arranque era, por dónde iba el contador de la red y la suma.
gasto() {
  local red ahora mes arranque antes total modo=normal
  red=$(ip -4 route show default | awk '{ print $5; exit }')
  ahora=$(cat "/sys/class/net/$red/statistics/tx_bytes") || return
  read -r mes arranque antes total < gasto
  [ "$arranque" = "$(cat /proc/sys/kernel/random/boot_id)" ] || antes=0
  [ "$mes" = "$(date -u +%Y-%m)" ] || total=0
  total=$((total + ahora - antes))
  echo "$(date -u +%Y-%m) $(cat /proc/sys/kernel/random/boot_id) $ahora $total" > gasto.nuevo && mv gasto.nuevo gasto

  # «cerrado» no tiene archivo a propósito: si falta, systemd no arranca ninguno de los dos.
  [ "$total" -lt $((TOPE_GB * 1000000000)) ] || modo=apretado
  [ "$total" -lt $((CORTE_GB * 1000000000)) ] || modo=cerrado
  [ "$(readlink puente.toml)" != "/etc/faro/$modo.toml" ] || return
  ln -sfn "/etc/faro/$modo.toml" puente.toml
  echo "Van $((total / 1000000000)) GB este mes: modo $modo"
  systemctl restart $UNIDADES
}

# El primero se pide hasta que el nombre apunte aquí: antes de ensayo, porque de verdad solo dejan fallar 5 veces por hora.
# Renovarlo ya lo hace certbot.timer un mes antes; los dos programas lo leen al arrancar, así que se cambia de madrugada.
certificado() {
  # P-256: se firma en cada conexión nueva, y cuesta menos que el P-384 que certbot pone en Ubuntu.
  local u pide=(certbot certonly --standalone -n --agree-tos --register-unsafely-without-email
    --key-type ecdsa --elliptic-curve secp256r1 ${ACME:+--server "$ACME"} -d "$NOMBRE")
  if [ ! -e "$vivo/fullchain.pem" ]; then
    [ "$(cat espera 2> /dev/null || echo 0)" -lt "$(date +%s)" ] || return
    "${pide[@]}" --dry-run > certbot.txt 2>&1 || return
    "${pide[@]}" > certbot.txt 2>&1 || { date -d "20 minutes" +%s > espera; return; }
    echo "Ya hay certificado"
    systemctl start $UNIDADES
  elif [ "$(date +%H)" = 04 ]; then
    for u in $UNIDADES; do
      [ ! -e "/run/credentials/$u.service/cert" ] || [ "/run/credentials/$u.service/cert" -nt "$vivo/fullchain.pem" ] \
        || { echo "$u: certificado nuevo"; systemctl restart "$u"; }
    done
  fi
}

# Un proceso puede seguir vivo y no contestar nunca más: a la tercera se reinicia. Pero el que está usando el procesador no está
# trabado sino lleno, y reiniciarlo sería echar a todos.
contesta() { # servicio, puerto, camino, lo que debe decir
  local falla=/run/$1.falla usado veces=0 antes
  systemctl -q is-active "$1" || return
  if curl -sk -m 10 -o /dev/null -w '%{http_code}' --resolve "$NOMBRE:$2:127.0.0.1" "https://$NOMBRE:$2$3" | grep -qE "$4"; then
    rm -f "$falla"
    return
  fi
  usado=$(($(systemctl show -P CPUUsageNSec "$1") / 1000000000))
  antes=$usado
  [ ! -e "$falla" ] || read -r veces antes < "$falla"
  [ $((usado - antes)) -lt 5 ] || veces=0
  echo "$((veces + 1)) $usado" > "$falla"
  [ "$veces" -lt 2 ] || { echo "$1 no contesta: se reinicia"; rm "$falla"; systemctl restart "$1"; }
}

minuto() {
  gasto
  certificado
  # Certbot apunta quién toca el puerto 80 mientras renueva.
  rm -f /var/log/letsencrypt/*
  contesta faro-puente 443 /healthz 200
  # Una llave cualquiera: no estar (404) también es contestar.
  contesta faro-directorio 8443 /pkarr/os1rerkctnnjimxht8my7k9hdwehntzincktgfc4xs6erky13wro '200|404'
  # Si alguien lo llena de basura, se empieza de cero: cada quien se vuelve a anunciar solo.
  if [ "$(du -sm /var/lib/private/faro-directorio 2> /dev/null | cut -f1)" -gt 250 ] 2> /dev/null; then
    echo "El directorio se llenó: empieza de cero"
    systemctl stop faro-directorio
    rm -f /var/lib/private/faro-directorio/*.db
    systemctl start faro-directorio
  fi
}

estado() {
  local u total
  echo "Faro $NOMBRE"
  if [ -e "$vivo/fullchain.pem" ]; then
    echo "  certificado hasta: $(openssl x509 -noout -enddate -in "$vivo/fullchain.pem" | cut -d= -f2)"
  else
    echo "  sin certificado; el último intento dijo:"
    sed 's/^/    /' certbot.txt
  fi
  for u in $UNIDADES; do echo "  $u: $(systemctl is-active "$u")"; done
  read -r _ _ _ total < gasto
  echo "  este mes van $((total / 1000000000)) GB de $TOPE_GB; modo $(basename "$(readlink puente.toml)" .toml)"
  [ ! -s /etc/faro/ficha ] || echo "  en Burbuja: https://$(cat /etc/faro/ficha)@$NOMBRE"
}

case ${1:-} in
  minuto) minuto ;;
  *) estado ;;
esac
FIN
chmod 755 /usr/local/sbin/faro
cat > /etc/systemd/system/faro.service <<'FIN'
[Unit]
Description=Faro de Burbuja LAN: el cuidador

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/faro minuto
TimeoutStartSec=300
# Que no llene el registro con un «empieza» y un «termina» cada minuto.
SyslogLevel=notice
LogLevelMax=notice
FIN
cat > /etc/systemd/system/faro.timer <<'FIN'
[Unit]
Description=Faro de Burbuja LAN: el cuidador, cada minuto

[Timer]
OnBootSec=15
OnCalendar=minutely
AccuracySec=5

[Install]
WantedBy=timers.target
FIN
systemctl daemon-reload
systemctl enable $unidades faro.timer
systemctl restart $unidades faro.timer
echo "Faro: listo. Cuando $NOMBRE apunte a esta máquina, se enciende solo en un par de minutos"
