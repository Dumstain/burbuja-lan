# Cápsulas: enséñale un juego a Burbuja

*[In English](capsules.md)*

[Burbuja LAN](https://burbujalan.com) es un programa libre que junta las computadoras de tus amigos en una misma red local por internet: una
*burbuja*. Una cápsula es un archivo pequeño que le dice cómo se juega un juego. **La mayoría de los juegos con modo LAN no la necesita**: basta con
estar en la misma burbuja. Sirve cuando hay que seguir pasos, abrir el juego con argumentos o encender un servidor.

Una cápsula **nunca** trae juegos, cracks, llaves, pases ni archivos del juego. Nunca contesta por una licencia, un pase o un antitrampas. Nunca
descarga nada.

Sus claves y comentarios van en inglés, para que las comunidades de cualquier idioma se entiendan. Los textos que lee la gente van en inglés, en
español o en los dos. Hay tres clases:

| `kind` | Qué es | Dónde corre |
|---|---|---|
| [`recipe`](#una-receta) | Solo datos: cómo reconocer el juego, qué pasos seguir y con qué argumentos abrirlo | En ningún lado: no tiene código |
| [`server`](#un-servidor) | Un servidor escrito en JavaScript, para juegos que buscaban uno en internet o para traducir un protocolo | En la PC de quien abrió la burbuja, encerrado: sin disco, sin internet, sin otros programas |
| [`program`](#un-programa) | Enciende un servidor que la persona **ya tiene** en su PC | En la PC de quien abrió la burbuja, como cualquier programa que esa persona abra. Por eso elige el archivo y aprueba la orden antes |

El **anfitrión** (`host`) es la PC donde corre la partida: la de quien toca **Alojar** primero, haya abierto la burbuja o no. Por eso en tus pasos
pon `{host}` y no «quien abrió la burbuja». Solo con una cápsula `server` o `program` aloja siempre quien abrió la burbuja, porque el servidor corre
en su PC. Los demás son **invitados** (`guest`).

La cápsula la pone quien abrió la burbuja, y basta con que esa persona la tenga: a los demás les llegan sus pasos solos. Cada quien la necesita
instalada solo para tres cosas: [entrar directo a la partida](#entrar-directo-a-la-partida), alojar con los argumentos de `launch.host` y que
[sus puertos](#puertos) se abran en su PC. Desde la burbuja se puede [compartir con todos](#compartirla).

Este formato funciona desde Burbuja 0.1.2. Que aloje cualquiera, y compartir la cápsula desde la burbuja, desde la 0.1.3.
`format = 2`, que trae [`launch.assist`](#un-emulador-de-un-toque), desde la 0.1.4.

## Haz la tuya

1. Crea una carpeta. Pon adentro un archivo que se llame `capsule.toml`.
2. Copia uno de los tres ejemplos de abajo y cámbialo. Están completos: funcionan tal cual. Si no hablas inglés, quita los textos `en`.
3. [Pruébala](#probarla). Te dice qué campo está mal y por qué.
4. Comprime la carpeta en zip y cambia `.zip` por `.burbuja`.
5. Suelta el archivo sobre la ventana de Burbuja, o ve a **Juegos → Cápsulas → Instalar**. En Linux con Wayland solo sirve el botón.

**Una IA te la puede escribir.** Dale esta página completa ([en texto simple](https://raw.githubusercontent.com/Dumstain/burbuja-lan/main/docs/capsulas.md)):
aquí está todo lo que necesita. Cuéntale lo que sepas del juego: cómo se llama su `.exe`, su número de Steam, qué dicen sus menús, qué puertos
usa y qué argumentos acepta. Después corre [`check-capsule`](#probarla) y pégale lo que diga, hasta que no quede nada que corregir. Prueba el
resultado con el juego de verdad antes de compartirla: una IA puede inventar un puerto, y `check-capsule` no puede saberlo.

## Una receta

Un solo archivo, `capsule.toml`:

```toml
format = 1
id = "my-game"                          # 2 to 40 lowercase letters, digits and hyphens
name = "My Game"                        # the game's name, as its store writes it
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "recipe"                         # recipe | server | program

[summary]                               # en or es; if you write only one, everybody reads that one
en = "Racing. Played over LAN from the game's own menu."
es = "Carreras. Se juega por LAN desde el menú del juego."

[game]                                  # how each PC recognizes it
executables = ["MyGame.exe"]
steam = []                              # Steam app numbers, like [550]

[network]
ports = ["udp/50001", "tcp/3074"]       # the ports the game uses, and no others
multicast = []                          # multicast groups it uses to find matches, like ["224.0.2.60"]

[launch]                                # extra arguments to open the game with
host = []
guest = []

[[steps]]                               # as many as you need, in order
who = "host"                            # host | guest | everyone
en = "Open the game, go to Multiplayer, LAN, and create the match."
es = "Abre el juego, entra a Multijugador, LAN, y crea la partida."

[[steps]]
who = "guest"
en = "Go to Multiplayer, LAN, and pick {host}'s match."
es = "Entra a Multijugador, LAN, y elige la partida de {host}."

[[steps]]
who = "guest"
en = "If it isn't on the list, choose Connect by IP and paste this address."
es = "Si no sale en la lista, elige Conectar por IP y pega esta dirección."
copy = "{host_ip}"                      # adds a button that copies it
```

- De `[game]` para abajo todo es opcional: quita lo que no necesites. Las otras dos clases llevan estas mismas secciones y una propia.
- Con `[game]`, Burbuja usa sola la cápsula cuando quien abrió la burbuja elige ese juego. Sin él, esa persona toca la cápsula en
  **Juegos → Cápsulas** y luego **Usar en mi burbuja**.
- Deja las primeras siete claves arriba de cualquier `[sección]`. En TOML, una clave es de la última `[sección]` que tenga antes.

## Un servidor

Dos archivos. El primero, `capsule.toml`:

```toml
format = 1
id = "my-server"
name = "My Game"
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "server"

[summary]
en = "Brings a small server that tells the game who is in the room."
es = "Trae un servidor pequeño que le dice al juego quién está en la sala."

[game]
executables = ["MyGame.exe"]

[server]
file = "server.js"
listen = ["udp/27900", "tcp/28900"]     # the only ports your server gets
memory_mb = 64                          # 16 to 256

[[steps]]
who = "everyone"
en = "In the game's settings, paste this address as the server."
es = "En los ajustes del juego, pega esta dirección como servidor."
copy = "{host_ip}"
```

El segundo, `server.js`:

```js
// UDP: every message arrives on its own. from = {ip, port}; data = Uint8Array
udp.onMessage(27900, (from, data) => {
  if (text.fromBytes(data).trim() !== "who") return;     // ignore what you don't understand
  const names = room.people().map(person => person.name);
  udp.send(27900, from, text.toBytes(names.join(", ")));
});

// TCP: one conn for each connection. conn.from = {ip, port}
tcp.onConnection(28900, conn => {
  conn.onData(data => conn.send(data));                  // sends back whatever arrives
  conn.onClose(() => log("someone left"));
});

// The room, and timers
room.onChange(people => log("in the room:", people.length));
const stop = every(60000, () => log("still running"));   // stop() ends it; after(ms, f) runs only once
```

Esto es todo lo que puede usar tu guion, además del JavaScript de siempre:

| Llamada | Qué hace |
|---|---|
| `udp.onMessage(port, (from, data) => {})` | Corre con cada mensaje que llega a ese puerto |
| `udp.send(port, to, data)` | Manda desde ese puerto a `to`, que es `{ip, port}` |
| `tcp.onConnection(port, conn => {})` | Corre cuando alguien se conecta a ese puerto |
| `conn.from` | Quién es: `{ip, port}` |
| `conn.onData(data => {})` | Corre cuando llegan bytes. TCP puede partir o pegar tus mensajes: júntalos tú |
| `conn.onClose(() => {})` | Corre cuando cuelga el otro lado, no cuando cuelgas tú |
| `conn.send(data)`, `conn.close()` | Manda; cuelga |
| `room.people()` | Toda la gente de la burbuja: `[{name, ip, host}]`. `host` es `true` en el anfitrión |
| `room.onChange(people => {})` | Corre cuando alguien entra o sale |
| `text.toBytes(string)`, `text.fromBytes(data)` | De texto a bytes y de regreso, en UTF-8 |
| `every(ms, f)`, `after(ms, f)` | Corre `f` una y otra vez, o una sola. Los dos devuelven una función que lo para |
| `log(...)` | Escribe un renglón que el anfitrión ve en **Cómo jugar**, en **Lo que dice el servidor** |

- **Corre mientras la burbuja use la cápsula.** Burbuja abre los puertos de `listen` en la PC del anfitrión: no los repitas en `network.ports`, que
  es para los puertos del propio juego.
- **Los datos siempre son un `Uint8Array`**, lo que llega y lo que mandas. Para leer números, usa `new DataView(data.buffer)`.
- **No hay** `fetch`, `require`, `import`, `process`, `console`, `setTimeout`, `Buffer` ni `TextEncoder`, y no puede leer archivos, ni los de la
  cápsula. El guion es un solo archivo normal, no un módulo. Las funciones `async` y las promesas sí funcionan.
- **`port` siempre es uno de los puertos de `listen`.** Cualquier otro es un error. Cada puerto se queda solo con la última función que le des.
- **Solo puede mandar dentro de la burbuja.** Por TCP le contesta a quien se conecte, pero no puede conectarse a nadie.
- **El juego del anfitrión también cuenta.** Sus mensajes llegan con la dirección del anfitrión en la burbuja, así que se la puedes pasar a los
  invitados. A la PC del anfitrión, tu guion solo puede contestarle a un programa que habló primero.
- **Para mandarle a todos**, usa `{ip: "255.255.255.255", port}`. Le llega a cada persona de la sala y, en la PC del anfitrión, solo a los puertos
  UDP escritos en `network.ports`.

Hay un ejemplo más largo y con comentarios, un chat de texto, en [`hello`](../crates/capsulas/ejemplos/hello/).

**Topes.** Están muy por encima de lo que usa un juego:

| Qué | Cuánto |
|---|---|
| Un mensaje UDP | 8 KB. Uno más grande es un error |
| Un `conn.send` | 256 KB. Uno más grande es un error |
| Lo que espera a salir por una conexión | 1 MB. Con más, se cierra |
| Todo lo que manda | 2 MB por segundo, con ráfagas de 4 MB. Un mensaje a todos cuenta una vez por persona |
| Mensajes a todos | 300 por segundo, con ráfagas de 600 |
| Llamadas a `udp`, `conn`, `log` y relojes | 5,000 por segundo |
| Conexiones abiertas | 64, y 8 por persona |
| Relojes | 256 a la vez, de 10 ms a un día |
| Una función | 2 segundos de procesador. Lo que espere detrás de un juego pesado no cuenta, pero tiene que terminar en 30 segundos, o en 15 si nunca le toca turno |
| Todas tus funciones juntas | 30 % de un núcleo a la larga. Las ráfagas cortas no importan |
| Memoria | `memory_mb`: de 16 a 256, o 64 si no lo escribes |

Si manda demasiado, los mensajes UDP se tiran y las conexiones TCP se cierran. Si falla una de tus funciones, el registro dice por qué y dónde, y
el servidor sigue. Si se le acaba el tiempo, el procesador o la memoria, vuelve a encender; a la tercera seguida se queda apagado y se le avisa al
anfitrión. Un guion que falla al cargar no se vuelve a encender.

## Un programa

Un solo archivo, `capsule.toml`:

```toml
format = 1
id = "my-game-server"
name = "My Game"
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "program"

[summary]
en = "Starts the community server that you already have on your PC."
es = "Enciende el servidor de la comunidad que ya tienes en tu PC."

[game]
executables = ["MyGame.exe"]

[program]
name = { en = "Community server", es = "Servidor de la comunidad" }
files = ["mp_server.py"]                # file names the person can pick
run_with = "python"                     # python | java | node | dotnet; leave it out if the file opens on its own
args = ["--host", "{my_ip}"]            # one item per argument
ready = "Listening"                     # optional: text it prints once it works

[network]
ports = ["tcp/28960"]                   # where that server listens

[launch]
guest = ["+connect", "{host_ip}:28960"]

[[steps]]
who = "host"
en = "Wait for the server to be ready. Then open the game and join it at this address."
es = "Espera a que el servidor esté listo. Luego abre el juego y entra en esta dirección."
copy = "{host_ip}:28960"

[[steps]]
who = "guest"
en = "Press Join {host}'s match. If the game was already open, join it at this address."
es = "Toca Entrar a la partida de {host}. Si el juego ya estaba abierto, entra en esta dirección."
copy = "{host_ip}:28960"
```

- **La persona decide.** Elige el archivo, ve la orden exacta y dice que sí. Burbuja solo vuelve a preguntar si cambia tu sección `[program]` o los
  archivos que trae la cápsula.
- **Se abre en la carpeta del archivo**, sin terminal: nadie le puede escribir, así que lo que pregunte va en `args` o en su propio archivo de
  ajustes. No se abre si pide permisos de administrador. Al cerrarse la burbuja se cierra también el programa, con todo lo que haya abierto.
- **`files` lleva programas de verdad**: un `.exe` o, en Linux, también `.x86_64`, `.x86`, `.bin`, `.appimage` o sin extensión. Nunca `.bat`,
  `.cmd` ni `.ps1`: pasan por una terminal que vuelve a leer los argumentos. Nunca una herramienta que venga con Windows.
- **Para un guion, usa `run_with`**, y no pongas `python.exe` ni `java.exe` en `files`. `python` abre `.py` y `.pyz`; `java`, `.jar`; `node`, `.js`,
  `.mjs` y `.cjs`; `dotnet`, `.dll`. Tiene que estar instalado y en el `PATH`.
- **Escribe los puertos del servidor en `network.ports`.** Si corre con Python, Java, Node o .NET, sin ellos nadie se puede conectar hasta que el
  anfitrión los abra a mano: para [el Escudo](#puertos) son herramientas de trabajo. Con un programa recién compilado, en `target/release` o `bin/Debug`,
  hace lo mismo, y ese se queda cerrado aunque escribas sus puertos: cópialo a otra carpeta para probarlo, o ábrelo a mano en el Escudo.
- **`ready` es cualquier pedazo de lo que imprime**, con las mismas mayúsculas. Hasta que salga, la gente lee «Servidor encendiendo…». Sin `ready`,
  se da por listo al segundo de encender.

## Todas las claves

Una clave que no existe es un error: así una falta de ortografía no pasa de largo. Los errores cuentan desde 0: `steps[1].en` es el segundo paso.

| Clave | Obligatoria | Qué lleva |
|---|---|---|
| `format` | sí | `1`, o `2` si llevas `launch.assist` o `by_hand`. Una Burbuja de antes de la 0.1.4 solo instala las de `1` |
| `id` | sí | De 2 a 40 letras minúsculas sin acento, números y guiones, sin guion en las orillas. Ver [El `id`](#el-id) |
| `name` | sí | El nombre del juego, hasta 60 caracteres. Si quien abrió la burbuja usa la cápsula antes de elegir un juego, cada PC busca el suyo por este nombre |
| `author` | sí | Quien hizo la cápsula, no el juego. Hasta 60 caracteres. Si firma como Burbuja, al instalarla se avisa que no viene con Burbuja |
| `version` | sí | La de la cápsula. Hasta 20 letras, números, puntos y guiones, como `1.0.0` |
| `license` | sí | La de la cápsula. Hasta 40 caracteres, como `MIT` |
| `kind` | sí | `recipe`, `server` o `program` |
| `summary` | sí | Para qué es, en `en`, en `es` o en los dos. Hasta 400 caracteres cada uno |
| `game.executables` | | Hasta 20 nombres de archivo, sin carpeta. Las mayúsculas no importan. Si en Linux se llama distinto, pon los dos: así cada quien encuentra el suyo |
| `game.steam` | | Hasta 20 números de aplicación de Steam, sin comillas. Es el número que lleva la dirección del juego en la tienda |
| `network.ports` | | Hasta 32, como `udp/50001` o `tcp/3074`. Un puerto por elemento: no hay rangos. Ver [Puertos](#puertos) |
| `network.multicast` | | Hasta 8 direcciones de multidifusión, como `224.0.2.60`. No `224.0.0.x` ni `239.255.255.250`: esas son del sistema |
| `launch.host`, `launch.guest` | | Hasta 30 argumentos cada una, uno por elemento. Hasta 300 caracteres cada uno |
| `launch.assist` | | `dolphin-netplay`. Solo en una receta con `format = 2`, y sin `launch.host` ni `launch.guest`. Ver [Un emulador de un toque](#un-emulador-de-un-toque) |
| `steps` | | Hasta 30. Cada uno lleva `who`, su texto en `en`, en `es` o en los dos (hasta 400 caracteres) y, si quieres, `copy` (hasta 200). Con `launch.assist`, `by_hand = true` en los que dicen cómo hacerlo a mano |
| `server.file` | en un servidor | El archivo `.js` que trae la cápsula |
| `server.listen` | en un servidor | De 1 a 16 puertos, con las mismas reglas que `network.ports` |
| `server.memory_mb` | | De 16 a 256. Si falta, 64 |
| `program.name` | en un programa | Lo que lee la persona, en `en`, en `es` o en los dos. Hasta 60 caracteres |
| `program.files` | en un programa | De 1 a 10 nombres de archivo |
| `program.run_with` | | `python`, `java`, `node` o `dotnet` |
| `program.args` | | Hasta 30, como los de `launch` |
| `program.ready` | | Hasta 100 caracteres |

Cada texto va en un solo renglón. Entre comillas dobles, TOML lee `\` como otra cosa: escribe las rutas de Windows entre comillas simples, como
`'maps\arena.map'`.

Si no escribes el idioma de alguien, lee el inglés o, si no hay, el español. Se aceptan otros idiomas de dos letras, pero por ahora Burbuja solo
habla esos dos.

### Comodines

| Escribe | Qué sale |
|---|---|
| `{host}` | El nombre del anfitrión |
| `{host_ip}` | La dirección del anfitrión en la burbuja |
| `{my_name}` | El nombre de quien lee el paso o abre el juego |
| `{my_ip}` | La dirección de esa persona en la burbuja |
| `{network}` | La red de la burbuja, como `192.168.213.0/24` |

Sirven en el texto y el `copy` de `steps`, en `launch` y en `program.args`, donde `{my_name}` y `{my_ip}` son los del anfitrión. Ahí, cualquier
otra `{` o `}` es un error al instalar, no una sorpresa al jugar. En los argumentos, los nombres se quedan solo con letras, números, espacios, `.`,
`_` y `-`, para que el nombre de nadie le dé órdenes a un juego. Si no queda nada, sale `player`.

Mientras nadie aloja, `{host}` y `{host_ip}` son los de quien abrió la burbuja.

### Entrar directo a la partida

Si `launch.guest` lleva `{host_ip}`, a los invitados el botón les dice **Entrar a la partida de…**, con el nombre de quien aloja, y su juego se abre
ya conectado:

```toml
[launch]
guest = ["+connect", "{host_ip}:28960"]
```

En una receta, ese botón se enciende cuando el juego del anfitrión ya escucha en uno de los puertos de `network.ports`, o en cuanto se ve abierto si no
escribiste ninguno. En las otras dos clases, cuando el servidor está listo. Si pasa un minuto, se enciende de todos modos: es lo que se espera si
el anfitrión no tiene la cápsula. Algunos juegos escuchan antes de que exista la partida: si el tuyo es así, dilo en el paso. Sin entrada
directa los puertos no se miran: basta con que el juego del anfitrión se vea abierto.

Si escribes `launch.host`, se es anfitrión desde que se abre el juego. Quien ya lo tenga abierto primero tiene que cerrarlo, y Burbuja se lo dice.

Solo vale para los invitados que también tienen la cápsula instalada: los argumentos nunca llegan de la PC de otra persona. A quien le falta,
Burbuja se lo avisa y le da un botón para pedírsela a quien abrió la burbuja. Escribe siempre también cómo entrar a mano: Epic no deja pasar
argumentos, Steam pregunta antes de usarlos y un juego que ya estaba abierto no los recibe.

### Un emulador de un toque

Un emulador no siempre tiene un argumento para abrir la sala o entrar a ella. Con `launch.assist`, lo hace Burbuja: abre el emulador que cada quien ya
tiene y toca por la persona los botones de su juego en red.

```toml
format = 2

[launch]
assist = "dolphin-netplay"
```

- **La cápsula solo lo nombra.** Lo que se toca, y en qué programa, vive dentro de Burbuja. Por eso no lleva `host` ni `guest`: los argumentos también los
  escribe ella.
- **`dolphin-netplay`** es el juego en red de Dolphin, para GameCube y Wii. Quien aloja toca **Alojar**, elige la primera vez el archivo de su juego y,
  cuando ya están todos, toca **Empezar**. Los demás tocan **Entrar a la partida de…** y quedan en la sala. Por ahora es el único.
- **La ruta y el nombre de ese archivo nunca salen de la PC de cada quien**, y la cápsula no los ve.
- **Pon en `[game]` el emulador**, no el juego: solo `executables`, y solo `Dolphin.exe`, `dolphin-emu` o `dolphin.AppImage`. Y en `network.ports` el puerto de su sala: `udp/2626` en Dolphin.
- **Escribe también cómo se hace a mano.** Si el emulador pregunta algo, o cambió sus ventanas, Burbuja se detiene y quedan tus pasos. A los que dicen
  cómo hacerlo ponles `by_hand = true`: entonces solo se enseñan esos.
- **Si ya tenías una con `format = 1`**, deja el mismo `id`. Quien siga con una Burbuja de antes se queda con la suya y entra a mano a la misma sala.

Hay una completa en [`gamecube-dolphin`](../crates/capsulas/ejemplos/gamecube-dolphin/capsule.toml).

### Puertos

El Escudo de Burbuja mantiene cerrada la PC. Los puertos de `network.ports` se abren, en la PC de quien tenga la cápsula, para **el programa que
escuche ahí, sea cual sea**, aunque ya estuviera abierto. Burbuja no sabe si es un juego. Siguen cerrados los servicios del sistema y las
herramientas de trabajo que conoce, como las bases de datos más comunes. Java, Python, Node, .NET y Mono sí se abren, porque con ellos corren
juegos como Minecraft. Por eso **pide solo los puertos que usa el juego**. Lo que quede cerrado se puede abrir a mano en el Escudo.

Algunos no se pueden pedir: los que el Escudo siempre tiene cerrados, como los de archivos compartidos (445) y escritorio remoto (3389), y
`udp/28790`, que es de Burbuja.

### El `id`

Instalar una cápsula reemplaza a la que ya tuvieras con el mismo `id`. Conserva el tuyo cuando publiques otra versión.

`blur`, `cod4`, `left-4-dead-2`, `minecraft-java` y `warcraft-iii` están ocupados: son los de las que vienen con Burbuja. Una cápsula con uno de
ellos no se instala. Para mejorar una de las cinco, propón un cambio a su archivo en
[`crates/capsulas/incluidas/`](../crates/capsulas/incluidas/). También son buenas recetas para empezar, con otro `id`:
[Blur](../crates/capsulas/incluidas/blur/capsule.toml), [Call of Duty 4](../crates/capsulas/incluidas/cod4/capsule.toml),
[Left 4 Dead 2](../crates/capsulas/incluidas/left-4-dead-2/capsule.toml), [Minecraft](../crates/capsulas/incluidas/minecraft-java/capsule.toml) y
[Warcraft III](../crates/capsulas/incluidas/warcraft-iii/capsule.toml).

Si dos cápsulas son del mismo juego, el número de Steam le gana al nombre del archivo, y la que instalaste le gana a la que venía con Burbuja.
La que ya está puesta en tu burbuja se queda, si también es de ese juego.

## Probarla

`check-capsule` lee una carpeta o un archivo `.burbuja` y habla en inglés. Si algo está mal, dice qué campo y qué esperaba, como
`network.ports[1]: must look like udp/50001 or tcp/3074`. Se detiene en el primer problema: corrígelo y córrelo otra vez.

Si todo está bien, enseña qué pide la cápsula, y los pasos y argumentos como los verían el anfitrión y un invitado. Los nombres y las direcciones son
inventados, y lo que copia un paso va entre corchetes. Si trae un servidor, además lo enciende encerrado, en 127.0.0.1, y enseña su registro: háblale
desde la misma PC, y termina con Ctrl+C. Nunca abre el programa de una cápsula `program`.

No viene con Burbuja. Hacen falta [Rust](https://rustup.rs) ([cómo se prepara](../CONTRIBUTING.md#compilar-y-probar)) y el repositorio:

```sh
git clone https://github.com/Dumstain/burbuja-lan
cd burbuja-lan
cargo run -p capsulas --bin check-capsule -- path/to/my-game
```

**Sin Rust**, instálala y ya: Burbuja revisa lo mismo. Si algo está mal, dice qué, y no instala nada.

Después pruébala de verdad. Abre tu burbuja, toca tu cápsula en **Juegos → Cápsulas** y luego **Usar en mi burbuja**. Mientras no aloje otra
persona, en **Cómo jugar** salen los pasos del anfitrión. Los de un invitado los ve quien entre a tu burbuja, o tú con `check-capsule`. Si instalas
una versión nueva mientras la burbuja usa la anterior, toca **Quitar de la burbuja** y úsala otra vez.

## Compartirla

**A quienes están en tu burbuja**, con un botón: usa la cápsula, abre **Cómo jugar** y toca **Compartir con todos**. A quien no la tenga, o tenga otra
versión, le llega como una invitación, y también a quien entre después. Hace falta Burbuja 0.1.3 o más nueva en las dos PC, y que la cápsula no pase
de 250 KB comprimida. Las que vienen con Burbuja no traen ese botón: ya las tienen todos.

**A los demás**, manda el archivo `.burbuja` como cualquier archivo. Lo instalan igual que tú.

De las dos formas, antes de instalar Burbuja enseña quién la hizo, qué hace y qué pide, y nada se instala solo. No existe un sello de «cápsula
segura»: instala solo las de gente en la que confías.

Para que venga incluida en Burbuja, proponla en el [repositorio](https://github.com/Dumstain/burbuja-lan) ([cómo ayudar](../CONTRIBUTING.md)).

Qué cabe en un archivo `.burbuja`:

- 2 MB comprimido, 8 MB abierto y 64 archivos, en carpetas de no más de 2 niveles. `capsule.toml`, de hasta 64 KB, va arriba de todo o dentro de la
  única carpeta del zip.
- Solo `toml`, `js`, `json`, `md`, `txt`, `png`, `jpg`, `jpeg`, `webp`, `svg`, `csv` y un archivo que se llame `LICENSE`. Guarda los textos como UTF-8.
  Burbuja solo usa `capsule.toml` y el guion del servidor: lo demás es para quien abra el zip.
- Nombres de archivo con letras sin acento, números, espacios, puntos, guiones, guiones bajos y paréntesis. Sin archivos ocultos, como `.git` o
  `.DS_Store`, sin enlaces y sin contraseña.
