# Burbuja LAN: cómo está hecha

Centro de juego para un grupo de amigos: abren una sala («burbuja») y sus computadoras quedan juntas, como si
estuvieran en la misma red. Los juegos con modo LAN se ven solos. Todo es de computadora a computadora (P2P), cifrado y
sin cuentas; si dos no se alcanzan, lo suyo pasa cifrado por un puente. **Está pensado para jugar con personas de confianza.**

## Decisiones

| Tema | Decisión | Por qué |
|---|---|---|
| Lenguaje | Rust 1.101, un solo ejecutable para Windows y Linux | Rápido, sin recolector de basura y seguro con la memoria al leer datos de otros |
| Red | [iroh](https://iroh.computer) 1.7: QUIC cifrado, se llama por llave pública y atraviesa routers | Cifrado y paso de routers ya probados; no se inventa criptografía |
| Interfaz | `eframe`/`egui` sobre OpenGL (`glow`) con sombreadores propios | Sin navegador dentro: arranca rápido y gasta poco mientras se juega |
| Tarjeta de red | Wintun en Windows, TUN en Linux | Capa 3, sin emular Ethernet |
| Quién hace de servidor | Quien abre la burbuja; aquí se le dice «el anfitrión». Reparte direcciones y decide quién entra; el tráfico va directo entre todos | Alguien tiene que decidir. La partida es aparte: la aloja quien toca «Alojar» primero, haya abierto la burbuja o no |

## Piezas

```
app ──► motor ──► red (iroh)          comun: tipos compartidos (api.rs es el contrato motor–pantalla)
  │        ├────► adaptador ──tubería──► ayudante con permisos (misma app, `--adaptador`)
  │        ├────► escudo
  │        ├────► capsulas ──tubería──► proceso encerrado (misma app, `--capsula`)
  │        └────► juegos
  └── solo conoce comun::api::Motor: también funciona con un motor de mentira
```

Procesos: la ventana y el motor corren **siempre sin permisos de administrador**. Solo el ayudante los tiene, dura lo que
dura la sala y no toca internet.

## Dos puertas para no enseñar la IP

Lo que aquí y en el código es un **puente** (el *relay* de iroh), en la pantalla, la página y el README es un **faro**.

1. **La puerta** (`red::Puerta`). Usa la llave de identidad y es **solo por puente**: `clear_ip_transports()` y sin mapeo
   de puertos. Por aquí llegan solicitudes de amistad, presencia, invitaciones y «déjame entrar». Quien la toca, aunque
   sea un desconocido con mi número, **no puede conocer mi IP**: la puerta no la tiene.
2. **El cable** (`red::Cable`). Se crea al entrar a una sala con una **llave nueva cada vez** y con conexiones directas.
   Sus señas (llave y direcciones) solo se entregan por la puerta a quien ya fue admitido. Con la conexión en Oculta (`ocultar_ip`)
   el cable también es solo por puente.

Lo que hay que decir siempre con claridad: quienes comparten sala pueden llegar a ver la IP de los demás; el puente
público que presenta a las computadoras ve sus IP, pero no lo que se mandan; el directorio también ve la IP desde la que
se publica y se busca, con la conexión en Rápida o en Oculta; ocultar la IP no es anonimato.

Con un puente propio, su nombre va en el directorio y en las señas: quien tenga la llave o el número lo puede leer, y si
el puente está en casa de alguien, ese nombre lleva a su IP.

## Los puentes y los directorios

Burbuja usa a la vez los de n0 (los de siempre de iroh) y uno nuestro, una máquina en la Ciudad de México: puente en 443, qué dirección tiene cada quien por
UDP 7842 y directorio pkarr en 8443. Los de n0 son gratis, pero sin garantía y con límites que no publican. El nuestro **puede no existir, estar apagado o
fallar**, y entonces todo sigue con los de n0; y si fallan ellos, con el nuestro. Encenderlo es ponerle su nombre en internet: no hace falta otra versión. Las
dos direcciones están en `red::puentes`. Con un puente propio no se usa ninguno de los nuestros.

- **El cable** pregunta antes de abrirse si el nuestro contesta, 0.6 s como mucho. Si contesta, iroh los mide todos y se queda con el más cercano. Si no, ni
  se entera: con uno muerto entre los suyos, iroh tardaría dos segundos más en decidirse.
- **Quien entra** espera solo en el que les queda mejor a los dos, según lo que tarda en abrirse una conexión TCP con cada uno. Por ahí va todo si alguno de
  los dos va oculto, y si no, los primeros segundos y lo que no logre ir directo. Con el cable abierto iroh ya no lo cambia, así que se mide antes, desde que
  se llama a la puerta: en 1.5 s como mucho, y no cuenta el que no atiende: abrir la conexión no basta, tiene que contestar por HTTPS. Con uno solo
  iroh averigua igual la IP pública (si ese no se la dice, se agregan los demás), pero no si el módem cambia de puerto según a quién se llame, y entonces no
  ofrece el que se abrió a mano: con puerto fijo, si nadie va oculto, se usan todos.
- **El nuestro como un camino más.** Si por él se llega antes que directo o que por el faro cercano, los paquetes van por ahí: «Por el faro aunque haya otro
  camino», en [motor.md](motor.md). También vale con un puente propio. Los de n0 son prestados, y solo se usan si no hay otra manera.
- **La puerta** espera en uno de n0 mientras haya alguno, y el nuestro es su repuesto. La 0.1.1 y la 0.1.2 solo se fían de los de n0: si esperara en el
  nuestro, sus amigos con esas versiones no podrían llamarla. Los cables no tienen ese problema: si uno no se fía del puente del otro, el otro lo llama a él.
- **Se cae el puente donde alguien espera.** iroh insiste con el mismo y tarda hasta un minuto en buscar otro. A los 5 s sin él, `cuidar_la_casa` hace que
  los mida todos otra vez; y le pone además el nuestro si ninguno de los de n0 contesta, o si contestan y 10 s después siguen sin dejarlo entrar. A los de n0
  se les pregunta otra vez justo antes de irse con el nuestro: si lo que volvió fue el internet de esa casa, la puerta se queda donde estaba. Las señas nuevas
  se reparten a la sala como cuando a alguien le cambia la IP. Quien va directo no se entera. Quien iba por ese puente se corta unos 20 s, lo que un enlace
  aguanta callado, y vuelve a enlazarse por el nuevo; si lo que se cayó es n0 entero, cerca de 40.
- **El nuestro contesta y no deja entrar** (el tope de conexiones, un filtro que no quiere ese nombre). iroh elige por cercanía, no por si lo dejan entrar, y se
  quedaría ahí. A los 15 s se le quita y espera en uno de n0.
- **El directorio.** Cada quien se anuncia en los dos y pregunta a los dos a la vez. Vale lo último que firmó la persona. Si uno dice que no está y el otro no
  contesta, no está. A quien no contesta no se le espera: un cuarto de segundo si lo que ya se sabe es de hace menos de 6 minutos (quien está conectado se
  anuncia cada 5), y si no, 0.7 s al nuestro y lo de siempre al de n0, que es donde están todos. Solo si el de n0 falla se le da al nuestro más tiempo.

## El faro cercano

Los puentes de n0 quedan lejos de México y van por TCP. Cuando dos computadoras llevan unos segundos sin camino directo, la que contestó pide a Cloudflare una
dirección prestada (TURN, `red::prestada`) y se la da a iroh como una dirección externa más. iroh se la avisa a la otra por la conexión que ya tienen, abre
el camino y se queda con el que tarde menos; para cambiar después a uno directo hace falta que gane por 5 ms. Basta con que la que contesta tenga esta
versión.

- La computadora que pide la dirección recibe la IP de los demás: por eso no se usa con la IP oculta, ni con un puente propio. Tampoco se pide por alguien
  que va en Oculta o que trajo su propio puente.
- iroh la avisa a toda la sala, pero en Cloudflare solo se abre a las IP de quienes no van directo. Con un minuto sin hacerle falta a nadie, se devuelve. Si a
  alguien le cambia la IP (una VPN, el módem), sus señas se reparten otra vez.
- La llave de Cloudflare vive solo en los secretos del servicio de la carpeta [`faro/`](../faro/). Reparte pases de 20 minutos y deja de darlos antes de
  pasar de lo que Cloudflare regala; a una sola casa, desde que lleva 8 GB en el día. A media vida Burbuja pide otro y sigue con la misma dirección. Sin
  pase, todo sigue por los puentes de siempre.

## Identidad y número

- Una llave Ed25519 por computadora, creada al primer arranque. En Windows se guarda cifrada con DPAPI; en Linux, con
  permisos `0600`. Carpeta: `%APPDATA%\Burbuja LAN` o `$XDG_DATA_HOME/burbuja-lan`; `--datos <carpeta>` la cambia (pruebas).
- **Número**: 16 cifras. 15 salen de `Argon2id(llave pública)` (sal fija del programa, 64 MiB, 3 vueltas, 1 hilo) reducido
  a 10^15, y la última es verificadora (Luhn). Sirve para dictarlo; el enlace lleva la llave completa.
- **Del número a la llave**: cada PC publica, en los dos directorios, un registro bajo una llave derivada del número y de la
  semana (`blake3::derive_key` sobre Argon2id del número, más la semana UTC) cuyo dato de usuario es la llave pública real. Se publica
  en esta semana y la siguiente, al arrancar y cada 6 h; se busca en la anterior, esta y la siguiente. Quien busca lee el registro y
  **comprueba que esa llave pública produce ese número**. Alguien que sepa el número puede pisar los registros (estorbar), aun los de
  semanas por venir, pero no hacerse pasar por la persona; el enlace, que lleva la llave completa, no pasa por ahí.
- **Enlace**: `/a#<llave>.<nombre>.<figura>` para agregarme y `/u#<llave>.<pase>.<nombre>.<figura>` para entrar a mi burbuja. `<figura>` es el nombre de uno
  de los doce avatares («margarita») y no va si uso una foto propia: ni la foto ni su huella viajan ahí. El nombre y la figura solo son para que la página
  salude; el programa no los cree, y pasa por alto lo que sobre al final. Lo que va después de `#` nunca le llega a un servidor.
- **Dos personas con el mismo nombre** se distinguen por su número. `Id::corta()` es solo para los registros: es tan corta que se puede imitar.
- **Tarjeta**: nombre (1 a 24 caracteres visibles, sin controles ni marcas de dirección), foto y edición. Las imágenes
  viajan aparte, se piden por huella, máximo 200 KB, y se decodifican con límites. Una figura que esta versión no conoce se lee como
  la de fábrica: una versión nueva con más figuras no rompe a la vieja. Ninguna firma cubre la tarjeta, así que leerla no la invalida.

## Protocolo de la puerta (`burbuja/puerta/1`)

Un flujo bidireccional por conexión, mensajes `postcard` con largo de 4 bytes. Máximo 4 KB por mensaje mientras no sea
amigo; 256 KB después. Todo enumerado termina en una variante desconocida tolerada: una versión nueva no rompe a la vieja.

1. Los dos mandan `Hola { protocolo, tarjeta }`, también a quien no es amigo. **Límite conocido:** quien toque la puerta con
   mi número o mi enlace recibe mi nombre y mi figura (o la huella de mi foto, no la imagen) y sabe que tengo Burbuja
   abierta, sin que aparezca nada en mi pantalla. No recibe mi IP.
2. **Amistad**: `QuieroAgregarte` → el otro contesta `Recibida` y lo enseña → `Acepto`. Si los dos se agregaron, se acepta
   solo. Rechazar no se le avisa al otro. Las solicitudes quedan guardadas y se reintentan mientras la app está abierta.
3. **Presencia**: entre amigos la conexión se queda abierta; `Estoy { presencia }` en cada cambio. Si los dos se llaman a
   la vez, se queda la conexión que inició la llave menor. Reintentos: 5 s, 15 s, 30 s, 60 s, 2 min y 5 min con azar; se
   reinician si cambia la red o si el otro llama.
4. **Sala**: `TeInvito { juego, gente }` / `YaNoTeInvito`; `QuieroEntrar { ficha? }` → `Espera` | `Pasa { sala }` |
   `NoPasa { motivo }`; tras `Pasa`, el invitado manda `Aqui { señas }` y recién entonces el anfitrión permite ese cable.

Desconocidos: máximo 16 conexiones a la vez, una solicitud pendiente por llave; se cierran a los 60 s sin decir nada o a los 2 minutos en
total, y con la puerta llena sale el más antiguo. Máximo 50 solicitudes guardadas.

## Protocolo de la sala (`burbuja/cable/1/<secreto>`)

Cada pareja de la sala tiene un enlace QUIC. **Un cable solo acepta llaves que el anfitrión haya presentado**, y la del segundo cable que una de esas personas
anuncie por su propio enlace. El nombre del protocolo lleva 16 bytes al azar que viajan en las señas: sin ellos el saludo no termina, y así nadie de fuera
recibe las direcciones de esta PC. Los saludos a medio terminar tienen tope por persona y por IP, para que nadie tape la entrada.

- **Control** (un flujo confiable por enlace): lista de gente (la manda el anfitrión, completa, con número de versión),
  listo, juego, a jugar, quién aloja la partida, la cápsula que se comparte (a todos su ficha, y el archivo solo a quien lo pide), dichos,
  saludo de prueba, «¿de verdad estás?» y su respuesta, sacar, adiós.
- **Paquetes** (datagramas QUIC, nunca flujos). Cabecera de 2 bytes: `[tipo:4 bits | versión:4 bits][para]`, donde `para` es
  el último octeto del destinatario final (0 = tú). Tipos: entero, trozo (`+[id:u16][parte:u8][total:u8]`) y difusión.
- **Quién es quién**: al sentarse, cada persona firma con su llave de identidad la sala, a quien la abrió y la llave de su cable. La firma va en su
  ficha y todos la comprueban. Esa firma no caduca, así que sola no basta: el anfitrión podría guardar una ficha y enseñarla otro día. De quien
  solo se sabe por la lista no se cree nada hasta tener con su cable un enlace propio, o hasta que devuelva firmado un número al azar recién
  hecho (`Reto` → `SigoAqui`; si no se alcanzan, los lleva el anfitrión, que no puede contestar por nadie). Mientras tanto no se enseña, no se
  oye, no entra a las rutas y no se le manda nada más. Así el anfitrión decide quién entra, pero no puede sentar a alguien que no vino. Lo que se
  dice en la sala y los paquetes que él reenvía sí pasan por sus manos.
- **Otras direcciones**: muchos juegos mandan «mi dirección» dentro de sus datos y eligen la de otra tarjeta: Radmin VPN, WSL o la de la casa.
  Cada persona cuenta las suyas a la sala (hasta 8, solo de redes privadas, Hamachi y Radmin) y Burbuja lleva a esa persona lo que un juego
  mande a una de ellas. Quien mienta diciendo una dirección que no es suya solo recibe lo que un juego le mande a ella, y nunca si esta PC ya sabe
  llegar ahí por su cuenta: eso lo decide el ayudante. Tampoco le llegan páginas web, para que nadie se haga pasar por la de un módem.
- **Cifrado**: cada enlace va cifrado entre sus dos puntas y un puente nunca puede leerlo. Cuando dos invitados no se alcanzan y van por el anfitrión,
  él sí podría leer esos paquetes.
- **Camino**: directo si existe; un camino que calla 3 s se da por muerto y se sigue por el puente. Si no hay directo, a través del anfitrión, que
  reenvía según `para`. El anfitrión comprueba el origen
  antes de reenviar. Nadie más reenvía. Un paquete recibido de la red **nunca** se vuelve a repartir desde el invitado.
- **Difusión**: 255.255.255.255, el final de la red (.255) y multidifusión se copian a cada miembro. Tope por persona: 300
  paquetes por segundo con ráfaga de 600.
- **Tamaño**: la tarjeta usa MTU 1400. Se consulta `max_datagram_size()` en cada envío; lo que no cabe se parte en 2 o 3
  trozos (tope 4), que caducan a los 500 ms, con un máximo de 64 paquetes incompletos por enlace.
- **Colas cortas**: 64 KiB de envío. En un juego un paquete viejo ya no sirve: se tira, no se espera.

La red es `192.168.X.0/24` con X poco común, distinta de las redes de esta PC; el anfitrión es `.1`. La dirección de cada
persona se conserva si se cae y vuelve. Hasta 16 personas.

### Nada de túneles dentro del túnel

iroh ofrece como camino cualquier IP de la PC, incluida la de la tarjeta virtual. Por eso el motor descarta, al leer de la
tarjeta, los UDP cuyo puerto de origen sea del propio cable y todo lo que no lleve como origen la IP virtual propia. Y si el cable
llega a alguien por una de sus otras direcciones (la misma casa, la misma universidad o Radmin VPN), esa no se lleva a la burbuja.

### Puentes ajenos

Conectarse a un puente le enseña nuestra IP a su dueño. El registro o las señas de otra persona podrían nombrar un «puente» suyo que solo
sirva para eso, así que la puerta, y el cable con la IP oculta, solo se conectan a los puentes públicos (los de n0 y los que cuelguen de
`.faros.burbujalan.com`) o al propio configurado.

## Tarjeta y ayudante

El ayudante es el mismo ejecutable con `--adaptador`. Se lanza con UAC (Windows) o `pkexec` (Linux), y se trata como la
pieza más delicada: no abre red, no lee configuración, no acepta rutas de archivos ni comandos.

- Órdenes permitidas: configurar `{ ip, mtu }` (solo `192.168.0.0/16`, /24, MTU de 576 a 1500), grupos de multidifusión,
  otras direcciones de la gente de la sala, paquetes y cerrar. Todo largo se comprueba antes de reservar memoria.
- **Rutas para esas direcciones**: una por dirección (/32), por la tarjeta de Burbuja, y se van con ella. El ayudante no se fía de la app y las juzga una por
  una. Rechaza, y lo apunta en el registro sin decir cuál, la que no sea de una red privada, de Hamachi o de Radmin; la de la burbuja; la de esta PC; el principio y el
  final de sus redes; su puerta de enlace y su DNS; la que otra VPN ya tenga en sus rutas, y aquella en la que alguien conteste: por ARP si es de una red
  de esta PC, por un eco si no. En Linux las de una red de esta PC no se tocan nunca, salvo las de Hamachi y Radmin. Lo mira otra vez cada 10 s y
  vuelve a preguntar por ARP cada minuto, y si algo de eso cambió, la quita.
- **Windows**: tubería con nombre al azar creada por la app, con permisos solo para el usuario y Administradores, una sola
  instancia y sin clientes remotos. Los dos lados comprueban el PID y la ruta del otro. El ejecutable queda bloqueado contra cambios mientras
  Windows pregunta, y busca sus DLL solo en `System32` (`/DEPENDENTLOADFLAG:0x800`; sin eso el adaptador se niega a pedir permiso). `wintun.dll` se escribe en una
  carpeta nueva que solo Administradores pueden tocar, se comprueba su SHA-256 y se carga por ruta absoluta. Adaptador con
  GUID fijo, métrica 0, sin DNS ni IPv6.
- **Windows puede reinstalar la tarjeta recién creada**: pasa unos milisegundos marcada «por reinstalar», y si el servicio que instala aparatos
  (`DeviceInstall`, despierto casi 3 minutos después de instalar cualquier cosa) la mira justo entonces, la quita y la vuelve a poner cuando ya se está
  usando. Por eso, antes de usarla, el ayudante espera 5 s como mucho a que Windows no tenga nada pendiente (`CMP_WaitNoPendingInstallEvents`). Si aun
  así se la quitan, espera a que vuelva y la enciende otra vez, con su dirección, sus rutas y las mismas reglas del firewall: sin otro permiso y sin
  que la persona se entere. Después de cinco veces en la misma sala, ya lo dice.
- **Sus dos reglas del Firewall de Windows**, mientras dura la sala, puestas por COM (`INetFwRules`) y sin abrir `netsh`. La de la sala
  deja entrar lo que venga de la /24 de la burbuja **por la tarjeta de Burbuja**: atada a mi dirección, Windows tiraba lo enviado a
  255.255.255.255, al .255 y a los grupos, y ningún juego veía las partidas; y atada a la tarjeta, alguien de la red física que falsifique un origen
  `192.168.X.x` no puede usarla. La del cable deja entrar UDP al propio Burbuja, para que Windows no pregunte por su cuenta. Se quitan al
  salir, al apagar la PC o cerrar sesión y, si hubo un corte, en la siguiente sala (mientras tanto, la de la sala no abre nada: su tarjeta ya no
  está); al abrir, la app nota esos restos y ofrece limpiarlos. Una regla de Windows que bloquee a un juego por su nombre le gana a la nuestra.
- **El controlador de Wintun** se queda puesto entre salas (volver a ponerlo tarda) y es el mismo para otros programas, como varias VPN. Si no
  estaba, Burbuja lo apunta en `HKLM\SOFTWARE\Burbuja LAN-controlador` antes de ponerlo: solo entonces «Quitar de esta PC» lo ofrece y se lo lleva.
- **Avisos que salen por otra tarjeta** (Windows): sockets crudos por cada IP física, solo mientras hay sala; se toman los
  UDP a 255.255.255.255 o al final de la red física que nacen en esta PC, se les pone la IP virtual y se descartan
  repetidos. Nunca mDNS, SSDP, LLMNR, NetBIOS ni DHCP.
- **Linux**: `/dev/net/tun`, direcciones y rutas (`255.255.255.255/32` y los grupos pedidos) solo mientras dura la sala;
  permiso temporal en firewalld, iptables o nftables para esa interfaz, que se retira al cerrar. La app le habla al ayudante por un socket sin
  nombre que hereda. Los avisos de un juego atado a otra tarjeta no se capturan aquí, solo en Windows.
- Si la app muere, el ayudante lo nota porque se corta la tubería, limpia y sale.

## Escudo

Filtro dentro del túnel, en los dos sentidos, que vale aunque el firewall del sistema esté apagado.

1. **Siempre cerrado** hacia esta PC: TCP y UDP 22, 23, 67, 68, 135, 137–139, 445, 593, 1900, 2869, 3389, 3702, 5353, 5355,
   5357, 5358, 5900–5909, 5985, 5986, 7680 (`comun::paquete::siempre_cerrado`), y lo que no sea TCP, UDP o ICMP de eco.
2. Una conexión nueva hacia un puerto mira **quién escucha ahí**:
   - un servicio del sistema o de otro usuario, o una herramienta de trabajo conocida (docker, bases de datos, servidores de desarrollo,
     depuradores, control remoto): cerrado. Java, Python, Node, .NET o Mono dentro de la carpeta de un juego de mi lista cuentan como un programa mío;
   - el juego o el servidor de la sala, un juego de mi lista o **un programa que abrí estando en la burbuja**: abierto;
   - los puertos que pide una cápsula se abren para el programa que escuche ahí, aunque ya estuviera abierto y aunque no se sepa qué es: uno que no
     está en la lista de herramientas conocidas también se abre. Siguen cerrados los servicios del sistema y las herramientas de esa lista, como las
     bases de datos más comunes. De ellas solo se abren Java, Python, Node, .NET y Mono (no los que vienen dentro de otra herramienta), porque con
     ellos corren juegos como Minecraft; el Escudo no distingue si lo que corre con ellos es un juego;
   - cualquier otro programa mío, que ya corría cuando entré: cerrado. Ninguna lista de programas delicados puede estar completa, así que lo que no se
     reconoce no se enseña. Si la sala toca ahí, o ese programa intenta avisarle a la sala, la pantalla pregunta una vez si es el juego;
   - cuenta el programa y no el proceso: volver a abrir uno que ya corría no lo deja a la vista. Límite aceptado: si un ayudante con
     otro ejecutable abre un programa de fondo, ese sí cuenta como abierto después, porque Steam abre los juegos justo así;
   - Burbuja misma, en el puerto con el que se saluda dentro de la sala (UDP 28790): abierto, y no se enseña porque no es nada de la persona. Si ahí
     escucha otro proceso, aunque sea el servidor de una cápsula, se juzga y se enseña como cualquiera;
   - nadie: se descarta.
3. Las respuestas a lo que empezó esta PC pasan (tabla de flujos con caducidad y tope). Contestarle a quien habló primero no cuenta como empezar.
4. La persona puede abrir o cerrar un puerto a mano; vale para esa sala. La regla 1 no se puede abrir. El juego elegido se marca por proceso, y la
   marca muere con él.
5. De salida se calla el ruido del sistema (NetBIOS, SSDP, mDNS, LLMNR, WSD, DHCP) y los avisos a todos de los programas
   cerrados, para no contarle a la sala el nombre de la PC, sus aparatos ni qué tiene abierto.
6. **Origen**: solo se acepta de cada enlace lo que lleve la IP de esa persona; por el anfitrión, la de un miembro.

## Servidores de cápsulas

El JavaScript de una cápsula corre en otro proceso (la misma app con `--capsula`), sin red, sin disco, con prioridad baja y con memoria, tiempo, procesador y tráfico
limitados; los puertos los abre Burbuja y solo le pasa los datos. En Windows el encierro es una **caja de aplicación estrecha (LPAC) sin capacidades** dentro de un Job: un
token restringido, aun al mínimo, quitaba los archivos pero dejaba abrir conexiones TCP. La caja puede leer, nunca escribir, los archivos de Windows y de Archivos
de programa, porque de ahí salen sus bibliotecas: un guion que rompiera el motor de JavaScript sabría qué programas tiene el anfitrión, pero no vería nada suyo. En Linux,
`seccomp`, `no_new_privs` y límites. Si el encierro no se puede armar, el servidor no enciende.

## El piloto

`crates/piloto` toca por la persona los botones del juego en red de Dolphin. Entra por la accesibilidad del sistema, la puerta de los lectores de pantalla: UI Automation
en Windows y AT-SPI en Linux. Solo toca el proceso que Burbuja acaba de abrir, cada paso empieza con un toque de la persona y no contesta lo que Dolphin pregunte; con
cualquier tropiezo quedan los pasos a mano. Cómo se usa, qué no hace nunca y qué hacer cuando Dolphin cambie: [piloto.md](piloto.md).

## Versiones nuevas

`crates/app/src/novedad` se entera, baja, comprueba y abre; cuándo, lo decide `interfaz/novedad.rs`. A nadie de fuera se le cree: ni al servidor, ni a la cuenta
donde se publica, ni a lo que quedó en el disco.

- `release.json.firma` son 128 cifras hexadecimales: la firma Ed25519 de un prefijo propio y los bytes exactos de `release.json`. Las llaves públicas van en el
  programa, con lugar para una de repuesto. Sin ninguna no se pregunta nada.
- Solo sirve una versión mayor que la que corre, y la dirección del programa tiene que ser la de esa versión en este repositorio.
- Solo HTTPS, hasta 5 saltos y solo a `github.com` y `*.githubusercontent.com`. Topes: 64 KB, 1 KB y, para el programa, lo que dice `release.json`, nunca más de 100 MB.
- Se baja a `version-nueva/<versión>/` en la carpeta de datos. Tamaño y huella se comprueban al llegar y otra vez justo antes de abrirla; lo que no pasa se borra, y lo que sobra,
  la siguiente vez que Burbuja abre.
- Lo peor que puede hacer quien estorbe la red es que el aviso no llegue.
- La vieja y la nueva se ponen de acuerdo en `crates/app/src/unica`. Un archivo con cerrojo dice cuál está abierta, y por una tubería las demás le pasan sus enlaces o le
  piden el lugar. Al cerrarse se suelta primero la tubería y al final el cerrojo. Hasta la 0.1.2 la tubería seguía ocupada hasta que moría el proceso: por eso la nueva
  insiste en ponerla, y quien llega mientras tanto espera.
- «Recibido» quiere decir que ya abrió y se va a quedar. Mientras abre, o mientras pregunta si se pasa a la nueva, a la que trae algo o podría quedarse en su lugar le dice
  que espere. Las que esperan se forman en el cerrojo, que se da en orden: el lugar es de la nueva, y lo que traigan las otras, de la que se quede.
- Una copia más vieja que la del menú Inicio le pasa el turno a esa, y no se va hasta que una Burbuja conteste «recibido» o esa termine sin error. Si termina con uno, sigue la
  vieja. Al revés nunca, así que no se pueden llamar sin fin. Eso lo decide la vieja, que ya nadie puede corregir: lo que significa cada respuesta no puede cambiar.
- El flujo «Actualizar en Windows» toca «Actualizar» de verdad, de la última publicada a la que va a salir y con un GitHub de mentira, y comprueba también lo que no
  debe pasar. Se corre antes de publicar cada versión: lo que falle en ese clic ya no se puede corregir en la PC de nadie. Su sección `publicada` abre el archivo que ya
  tiene la gente contra el GitHub de verdad: corrida después de publicar, es el mismo clic que va a dar la gente. Es un Windows Server: no dice nada de otros antivirus.

## Reglas para todo el código

- Lo que llega de otra persona es basura hasta comprobarlo: largos acotados antes de reservar, sin `unwrap` sobre datos
  ajenos, nombres limpios antes de mostrarlos, y nada remoto abre programas ni archivos sin que la persona lo pida.
- Nunca se escribe una IP en pantalla ni en los registros (los registros usan `Id::corta()`).
- Nada de telemetría. Las únicas direcciones de internet a las que se llama son las de los puentes y los directorios; si con alguien no hay camino directo, el
  servicio de pases y el faro de Cloudflare; y GitHub, para saber si hay una versión nueva.
- Todo lo que se instala o cambia en el sistema se quita al cerrar o desde «Quitar de esta PC».
