<p align="center"><img src="docs/imagenes/sala-noche.png" width="820" alt="Una burbuja con cuatro amigos adentro, flotando en el mar de noche"></p>

# Burbuja LAN

**Tus juegos LAN, ahora por internet.** Burbuja es un programa gratis y de código abierto que junta las computadoras de tus
amigos en una red LAN virtual. Abres tu burbuja, mandas un enlace y juegan. Sin cuentas y sin configurar el módem. Para Windows y Linux.

[Descargar](https://burbujalan.com) · [English](README.en.md)

Guías: [jugar en LAN por internet](https://burbujalan.com/jugar-lan-por-internet) · [alternativa a Hamachi y Radmin VPN](https://burbujalan.com/alternativa-a-hamachi) · [Minecraft](https://burbujalan.com/minecraft-lan) ·
[Left 4 Dead 2](https://burbujalan.com/left-4-dead-2-lan) · [Warcraft III](https://burbujalan.com/warcraft-3-lan) · [Blur](https://burbujalan.com/blur-lan)

## Cómo se usa

1. **Abre tu burbuja.** Es un botón. Tu computadora se vuelve el punto de encuentro.
2. **Manda el enlace.** Quien ya tiene Burbuja lo abre y entra; a los demás, el mismo enlace les dice cómo bajarla. Quien tenga el enlace entra
   sin tocar mientras tu burbuja esté abierta: mándalo por privado. A quien ya tengas agregado, arrástralo.
3. **Abran el juego.** Elige uno en tu burbuja: quien toque **Alojar** primero crea la partida, haya abierto la burbuja o no. Si el juego tiene modo LAN o
   red local, la partida les aparece sola a los demás.

<p align="center"><img src="docs/imagenes/casa-es.webp" width="820" alt="Se toca «Abrir mi burbuja», la burbuja crece y tres amigos entran: a uno lo arrastran adentro, otra llega sola y a la última le abren cuando toca"></p>

Al abrir o entrar a una burbuja el sistema te pide permiso: es para crear una tarjeta de red y dejarla pasar por el firewall. Lo hace un
ayudante pequeño que dura lo que dura la burbuja; al salir se van la tarjeta y sus reglas. En Windows queda instalado el controlador de la
tarjeta (Wintun); se va al [quitar Burbuja](#quitarla). En Linux lo que pide es tu contraseña, y puede recordarla unos minutos.

## En qué computadoras funciona

Windows 10 y 11 de 64 bits (x64). Linux x86_64 con glibc 2.35 o más nueva: Ubuntu 22.04, Debian 12, Mint 21 o posteriores. No hay
versión para Mac ni para ARM.

En Linux se instala con una de estas dos órdenes, en la carpeta donde quedó lo que descargaste:

```
sudo apt install ./burbuja-lan.deb                                        # Ubuntu, Debian, Mint
tar xzf burbuja-lan.tar.gz && cd burbuja-lan && sudo ./instalar.sh        # otras distribuciones
```

El `.tar.gz` no instala dependencias: hacen falta OpenGL/EGL, libxkbcommon, ALSA, pkexec (polkit) y X11 o Wayland.

## Es para gente de confianza

Las computadoras se conectan directo entre ellas. Por eso es rápido, y por eso hay que saber esto:

- **Tu dirección IP no es pública.** Burbuja no la enseña ni la publica, y no va en tu número ni en tus enlaces. Solo quienes entran contigo a una burbuja
  podrían averiguarla; tus demás amigos no.
- **Tu conexión puede ser Rápida u Oculta.** De fábrica es Rápida: directa siempre que se puede, o por el faro de Burbuja si por ahí llegan antes. En
  «Oculta, a veces más lenta» nadie en la burbuja puede averiguar tu IP: todo pasa por un faro, una computadora pública de internet. Burbuja usa el que les
  quede mejor, y a veces tarda casi lo mismo que Rápida y a veces más. Se elige en **Tú**, antes de entrar.
- **El faro también presenta a las computadoras.** Ve sus direcciones, nunca lo que se mandan: cada conexión va cifrada y él no tiene la llave. Si dos
  computadoras no logran conectarse directo, lo que se mandan pasa por ahí, con más retraso, o por la computadora de quien abrió la burbuja, que sí
  podría leerlo.
- **El Escudo decide qué se alcanza de tu PC.** Pasan tus juegos y lo que abras ya estando dentro. Lo demás queda cerrado: lo que ya tenías abierto, las
  carpetas compartidas, el escritorio remoto, las bases de datos, los servicios. Puedes ver la lista completa y abrir lo que falte.
- **Los puertos que pide una cápsula se abren para el programa que escuche ahí,** aunque ya estuviera abierto. Siguen cerrados los servicios del sistema y las
  herramientas de trabajo que Burbuja conoce, como las bases de datos más comunes; Java, Python, Node, .NET y Mono sí se abren, porque con ellos corren
  juegos. Instala solo cápsulas de gente en la que confías.

No hay cuentas ni estadísticas. Nuestros en internet, aparte de la página, solo hay un servicio que reparte pases temporales para el faro de Cloudflare (Burbuja lo usa solo
cuando dos computadoras no logran ir directo, y nunca con la conexión en Oculta) y, cuando está encendido, un faro con su directorio, que se usa además de los públicos. Ninguno guarda tu IP. Para que te encuentren por tu número, un directorio público guarda tu llave y el faro que usas; nunca
tu nombre ni tu IP. Como cualquier servicio de internet, el faro y el directorio ven la IP desde la que te conectas, también con la conexión en Oculta. Quién
recibe tu nombre, tu avatar y tu foto, y qué más se puede saber de ti: [privacidad](docs/privacidad.md).

## Juegos

Sirve para los que tienen modo LAN, red local o conexión por IP. Burbuja no trae juegos ni se salta los que solo funcionan con los
servidores de su compañía. Burbuja no tiene relación con las compañías de los juegos; sus nombres son de sus dueños.

¿El juego pide algo más? Para eso están las **cápsulas**, que hace la comunidad: un archivo que trae las instrucciones, un servidor pequeño que
corre encerrado en la PC de quien abrió la burbuja, o la forma de encender un servidor que esa persona ya tiene, si lo aprueba. Algunas te llevan de un toque
a la partida de tu amigo, y la de [GameCube y Wii](https://github.com/Dumstain/burbuja-lan/releases/download/v0.1.4/gamecube-wii-dolphin.burbuja)
abre el Dolphin de cada quien y pone la sala por ustedes. Quien abrió la burbuja puede compartir la que esté en uso con todos a la vez, y cada quien decide si la instala.
[Cómo hacer una](docs/capsulas.md).

Es un programa joven. Ya se jugaron entre dos casas Blur, Digimon Rumble Arena 2 (en Dolphin) y God of War: Ascension (en Ascension-R); muchos otros juegos
faltan por probarse así. Si la partida no aparece, cierren el juego y
ábranlo otra vez con la burbuja ya abierta. Si el juego deja entrar por IP, toca a tu amigo y copia «Su dirección aquí». En el **Escudo**, «Probar la red»
dice quién te oye. ¿Sigue sin salir? [Cuéntanos](https://github.com/Dumstain/burbuja-lan/issues).

## Windows avisa que no conoce el programa

Burbuja no está firmada: la firma cuesta dinero cada año. En el aviso azul, «Más información» y «Ejecutar de todas formas». Para comprobar que tu archivo es el que se
compiló aquí, cada versión trae su SHA-256 y un certificado de origen de GitHub:

```
gh attestation verify Burbuja-LAN.exe --repo Dumstain/burbuja-lan
```

Si tienes activado el Control inteligente de aplicaciones de Windows 11, no la va a dejar abrir.

## Versiones nuevas

Cuando sale una, Burbuja te avisa. Si tocas «Actualizar», la baja, comprueba que es la que publicamos y pasa a ella sola. En Linux, o si no la dejaste en el
menú Inicio, ese botón te lleva a la página. El aviso se apaga en **Tú**.

## Quitarla

En Windows: **Tú → Más ajustes → Quitar Burbuja de esta PC**, o desde Aplicaciones instaladas. Borrar a mano el archivo que descargaste no quita la entrada del
menú Inicio ni el controlador de la tarjeta.

En Linux: `sudo apt remove burbuja-lan`, o `sudo sh /usr/local/share/doc/burbuja-lan/instalar.sh --quitar` si la instalaste desde el `.tar.gz`.

Qué se va, qué se queda y qué hacer si no sale ese botón: [quitar Burbuja](docs/quitar.md).

## Por dentro

Rust, un solo ejecutable. La red es [iroh](https://iroh.computer) (QUIC cifrado, de computadora a computadora); la tarjeta virtual, Wintun en Windows y TUN en
Linux; la escena, OpenGL con sombreadores propios. La interfaz corre siempre sin permisos: solo los tiene un ayudante pequeño que dura lo que dura la burbuja y
no toca internet.

- [Los documentos, y por dónde empezar](docs/README.md)
- [Cómo ayudar](CONTRIBUTING.md): compilar, probar y mandar un cambio
- [Cómo avisar de una falla de seguridad](SECURITY.md)

```
cargo test --workspace
cargo run --release -p app
```

En Linux hacen falta antes las bibliotecas de `herramientas/linux-dependencias.sh`.

## Licencia

[MIT](LICENSE). La letra es Commissioner (OFL). En Windows incluye `wintun.dll` de WireGuard LLC sin cambios, con su propia licencia. Las demás licencias van con cada
versión en `LICENCIAS.txt`.
