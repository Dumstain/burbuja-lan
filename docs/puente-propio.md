# Poner un faro propio (un puente)

En la aplicación, la página y el README un puente se llama **faro**: es lo mismo. Aquí se dice puente, como en el código y en `iroh-relay`.

**Esta guía no la hemos probado en Oracle ni en ninguna máquina.** Sale de la documentación y del código de `iroh-relay`
1.7.0 (consultados en diciembre de 2026). Si algo no cuadra, avísanos.

## Para qué sirve

Casi siempre las computadoras se conectan directo y el puente solo las presenta. Cuando no se puede (algunos routers o
proveedores), o cuando alguien tiene su conexión en Oculta, todo el juego pasa por el puente. Por omisión Burbuja usa los puentes
públicos de n0: son gratis, pero sin garantía, con un límite de velocidad que no publican, y pensados para desarrollo y
uso personal. Uno propio y cercano puede dar menos retraso. No hace falta para jugar.

## Antes de empezar: lo que arriesgas

- **Oracle pide tarjeta y teléfono** (no acepta tarjetas virtuales, prepago ni de un solo uso).
- **Puede quitarte la máquina.** Oracle reclama las gratuitas que pasan 7 días casi sin usarse, y un puente para amigos casi
  seguro lo parece. También puede suspender cuentas sin actividad. Las condiciones de la capa gratuita
  cambian: [revísalas antes](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm).
- **Puede no haber sitio** en la región («out of host capacity»): solo queda esperar.
- **Sus condiciones** prohíben ofrecer el servicio a terceros. Un puente cerrado, solo para tus amigos, parece defendible; uno
  abierto al público, no. No es consejo legal.
- **El nombre del puente queda a la vista.** Va en el directorio público y en lo que se le manda a la sala, así que lo puede
  leer quien tenga el número, la llave o el enlace de cualquiera del grupo, sin ser su amigo. Ese nombre lleva a la IP de la
  máquina: **no pongas el puente en tu casa si quieres que no se sepa tu IP**. La conexión en Oculta no lo tapa. La ficha no se
  publica.
- **El dueño del puente ve** las IP de quienes lo usan, las horas y cuánto mandan. No ve lo que mandan: va cifrado de una punta
  a la otra.
- Por un puente los datos viajan sobre TCP: si la conexión pierde paquetes, el juego da tirones.

Con dudas, quédate con los puentes públicos.

## 1. La máquina

En [Oracle Cloud Always Free](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm):

- Al crear la cuenta elige como región de origen la más cercana a tu grupo: los recursos gratuitos solo existen en la región de
  origen y no se puede cambiar después.
- Crea una instancia **Ampere A1 (Arm)** con Ubuntu, 1 OCPU y 6 GB (el tope gratuito es 2 OCPU y 12 GB en total). La AMD
  gratuita, de 1 GB, seguramente se quede sin memoria al compilar.
- Incluye 10 TB de salida al mes, de sobra para un grupo.

## 2. Un nombre y los puertos

El puente necesita un nombre que apunte a la IP de la máquina, para su certificado. Sirve un dominio tuyo o uno gratuito (por
ejemplo de [DuckDNS](https://www.duckdns.org)).

Abre **TCP 80, TCP 443 y UDP 7842** en los dos sitios:

1. En la consola de Oracle, en la lista de seguridad de la red (reglas de entrada).
2. Dentro de la máquina, porque las imágenes de Oracle traen su propio cortafuegos:

```sh
sudo iptables -I INPUT -p tcp -m multiport --dports 80,443 -j ACCEPT
sudo iptables -I INPUT -p udp --dport 7842 -j ACCEPT
sudo netfilter-persistent save
```

## 3. Instalar

```sh
sudo apt update && sudo apt install -y build-essential pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust, desde su página oficial
. "$HOME/.cargo/env"
cargo install iroh-relay --version 1.7.0 --features server --locked
sudo install -m755 "$HOME/.cargo/bin/iroh-relay" /usr/local/bin/
openssl rand -hex 24   # tu ficha: guárdala
```

## 4. Configurar

`sudo nano /etc/iroh-relay.toml`, con tu ficha, tu nombre y tu correo (el correo es para Let's Encrypt):

```toml
enable_relay = true
enable_quic_addr_discovery = true
enable_metrics = false
# Solo entra quien presente la ficha.
access.shared_token = ["PON-AQUI-TU-FICHA"]

[tls]
hostname = "tu-nombre.duckdns.org"
cert_mode = "LetsEncrypt"
contact = "tu-correo@ejemplo.org"
cert_dir = "/var/lib/iroh-relay"

# Tope por persona: 1 MB/s, de sobra para jugar, y nadie acapara la máquina.
[limits.client.rx]
bytes_per_second = 1000000
max_burst_bytes = 2000000
```

```sh
sudo chmod 600 /etc/iroh-relay.toml
```

**Cuidado:** si `iroh-relay` no encuentra el archivo de configuración, arranca **abierto para cualquiera y sin avisar**.

`sudo nano /etc/systemd/system/iroh-relay.service`:

```ini
[Unit]
Description=Puente de Burbuja (iroh-relay)
After=network-online.target
Wants=network-online.target

[Service]
# El archivo con la ficha lo lee solo root; al servicio se le pasa una copia.
LoadCredential=config.toml:/etc/iroh-relay.toml
ExecStart=/usr/local/bin/iroh-relay --config-path ${CREDENTIALS_DIRECTORY}/config.toml
DynamicUser=yes
StateDirectory=iroh-relay
AmbientCapabilities=CAP_NET_BIND_SERVICE
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload && sudo systemctl enable --now iroh-relay
journalctl -u iroh-relay -f
```

## 5. Usarlo en Burbuja

En **Tú → Más ajustes → Faro propio** escriban todos la misma dirección, con la ficha delante de la arroba:

```
https://TU-FICHA@tu-nombre.duckdns.org
```

- **Todo el grupo** tiene que ponerlo: Burbuja no se conecta a un puente ajeno que no hayas escrito tú, para que nadie pueda
  usar uno para averiguar tu IP.
- La ficha es la llave del puente. Mándala por privado y no la subas a ningún sitio. Si se filtra, cambia la del archivo y
  reinicia el servicio.
- Comprueba que está cerrado: con una ficha mal escrita, Burbuja debe decir que el faro no contesta.
- Para volver a los públicos, deja la casilla vacía.

El directorio que convierte un número en una persona sigue siendo el público de n0.

## Actualizar

Cuando Burbuja suba de versión de iroh, vuelve a instalar `iroh-relay` con esa misma versión y reinicia el servicio.
