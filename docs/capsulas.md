# Cápsulas: el formato para la comunidad

Una cápsula le enseña a Burbuja a jugar un juego. La mayoría de los juegos con modo LAN **no la necesita**: basta con estar
en la misma burbuja. Sirve cuando hace falta explicar pasos, abrir el juego con argumentos o encender un servidor.

Una cápsula **nunca** trae juegos, cracks, llaves, pases ni archivos del juego, nunca contesta por una licencia, un pase o un antitrampas, y nunca
descarga nada.

| Clase | Qué es | Dónde corre |
|---|---|---|
| `receta` | Solo datos: cómo reconocer el juego, qué pasos seguir y con qué argumentos abrirlo | En ningún lado: no tiene código |
| `servidor` | Un servidor escrito en JavaScript, para juegos que buscaban uno en internet o para traducir un protocolo | En la PC del anfitrión, encerrado: sin disco, sin internet, sin otros programas |
| `programa` | Enciende un servidor que la persona **ya tiene** en su PC | En la PC del anfitrión, como cualquier programa suyo; por eso se elige a mano y se avisa |

## Archivo

Una carpeta con `capsula.toml` o la misma carpeta comprimida en zip con extensión `.burbuja`. La carpeta sin comprimir sirve para
[`probar-capsula`](#probarla). Para instalarla, comprime la carpeta en zip, cámbiale la extensión a `.burbuja` y suéltala sobre la ventana, o usa
**Juegos → Cápsulas → Instalar una cápsula** (en Linux con Wayland, solo con el botón).

Límites: 2 MB comprimida, 8 MB abierta, 64 archivos, sin carpetas dentro de carpetas de más de 2 niveles. Solo puede traer
`toml`, `js`, `json`, `md`, `txt`, `png`, `jpg`, `jpeg`, `webp`, `svg`, `csv` y `LICENSE`, con nombres simples (sin acentos ni
espacios raros).

Un ejemplo completo, de una receta:

```toml
formato = 1
id = "mi-juego"                 # minúsculas, números y guiones; de 2 a 40
nombre = "Mi juego"
autor = "Tu nombre o tu apodo"
version = "1.0.0"
licencia = "MIT"
clase = "receta"                # receta | servidor | programa

[resumen]                       # es es obligatorio; los demás idiomas, opcionales
es = "Carreras. Se juega por LAN desde el menú del juego."
en = "Racing. Played over LAN from the game's own menu."

[juego]                         # para reconocerlo en la PC de cada quien
ejecutables = ["MiJuego.exe"]
steam = []                      # números de aplicación de Steam

[red]
puertos = ["udp/50001", "tcp/3074"]   # los que usa el juego; el Escudo los abre (ver abajo)
grupos = []                     # multidifusión que hay que llevar, por ejemplo "224.0.2.60"

[lanzar]                        # argumentos extra al abrir el juego; opcional
anfitrion = []
invitado = []

[[pasos]]
quien = "anfitrion"             # anfitrion | invitado | todos
es = "Abre el juego, entra a Multijugador, LAN, y crea la partida."
en = "Open the game, go to Multiplayer, LAN, and create the match."

[[pasos]]
quien = "invitado"
es = "Entra a Multijugador, LAN, y elige la partida de {anfitrion}."
en = "Go to Multiplayer, LAN, and pick {anfitrion}'s match."
copiar = "{ip_anfitrion}"       # opcional: enseña un botón para copiarlo
```

En los textos y argumentos se pueden usar `{anfitrion}`, `{ip_anfitrion}`, `{mi_ip}`, `{mi_nombre}` y `{red}`. Cualquier otra
llave es un error al instalar, no una sorpresa al jugar.

**`red.puertos`.** Los puertos que pide una cápsula se abren para el programa que escuche ahí, aunque ya estuviera abierto. Burbuja no sabe si es un juego: siguen
cerrados los servicios del sistema y las herramientas de trabajo que conoce, como las bases de datos más comunes, y se abre cualquier otro programa de la persona,
también uno que no esté en esa lista. Java, Python, Node, .NET y Mono se abren aunque estén en ella, porque con ellos corren juegos como Minecraft, y con eso queda a
la vista lo que corra con ellos en ese puerto, sea o no un juego. Por eso pide solo los puertos que el juego usa. Lo que quede cerrado, la persona lo puede abrir a mano en el Escudo.

**El `id`.** `blur`, `cod4`, `left-4-dead-2`, `minecraft-java` y `warcraft-iii` están reservados: son los de las cinco que vienen con Burbuja, y una cápsula
con uno de ellos no se instala. Para mejorar una de esas cinco, propón un cambio a su archivo en
[`crates/capsulas/incluidas/`](../crates/capsulas/incluidas/). Con cualquier otro `id`, instalar una cápsula reemplaza a la que ya tuvieras con el mismo.

Para copiar y empezar: las recetas incluidas ([Blur](../crates/capsulas/incluidas/blur/capsula.toml),
[Call of Duty 4](../crates/capsulas/incluidas/cod4/capsula.toml), [Left 4 Dead 2](../crates/capsulas/incluidas/left-4-dead-2/capsula.toml),
[Minecraft](../crates/capsulas/incluidas/minecraft-java/capsula.toml) y [Warcraft III](../crates/capsulas/incluidas/warcraft-iii/capsula.toml)) y un servidor de
ejemplo, [`saludo`](../crates/capsulas/ejemplos/saludo/). Cámbiales el `id`.

### Entrar directo a la partida

Si los argumentos de `invitado` llevan `{ip_anfitrion}`, a los invitados el botón les dice «Entrar a la partida» y el juego se abre ya conectado:

```toml
[lanzar]
invitado = ["+connect", "{ip_anfitrion}:28960"]
```

Solo vale para quien tiene la cápsula instalada: los argumentos nunca llegan de la PC de otra persona. A quien le falta, Burbuja se lo avisa y le enseña los
pasos. Escribe siempre también cómo entrar a mano: Epic no deja pasar argumentos, Steam pregunta antes de usarlos y un juego que ya estaba abierto no los recibe.

### Clase `servidor`

```toml
clase = "servidor"
[servidor]
archivo = "servidor.js"
escucha = ["udp/27900", "tcp/28900"]   # los únicos puertos que tendrá; nunca los que el escudo cierra ni udp/28790
memoria_mb = 64                        # tope 256
```

```js
// Todo lo que existe es esto. No hay fetch, ni archivos, ni procesos, ni módulos.
udp.alRecibir(27900, (de, datos) => {            // de = {ip, puerto}; datos = Uint8Array
  udp.mandar(27900, de, texto.aBytes("hola"));
});
tcp.alConectar(28900, conexion => {              // conexion.de = {ip, puerto}
  conexion.alRecibir(datos => conexion.mandar(datos));
  conexion.alCerrar(() => {});                   // conexion.cerrar() para colgar
});
const parar = cada(1000, () => {});              // reloj; tras(ms, f) para una sola vez. Los dos devuelven cómo pararlos
sala.gente();                                    // [{nombre, ip, anfitrion}]
sala.alCambiar(gente => {});
registro("se ve en Cómo jugar, en la PC del anfitrión");
```

`texto.aBytes(s)` y `texto.deBytes(datos)` convierten entre texto UTF-8 y bytes.

Lo que se manda solo puede ir a direcciones de la burbuja, y a la propia PC del anfitrión solo para contestarle a quien habló primero. Un aviso
«a todos» (`.255`) le llega a cada persona de la sala y, en la PC del anfitrión, solo a los puertos UDP escritos en `red.puertos`.

Topes: 8 KB por datagrama, 2 MB por segundo con ráfagas de 4 MB, y 300 avisos «a todos» por segundo con ráfagas de 600. Lo que pasa de ahí se tira.
Cada función puede usar hasta 2 s de procesador. Se cuenta lo que usó ella y no lo que tardó: con un juego pesado abierto al servidor le tocan ratitos, y
esperar su turno no se le cobra. Aun así tiene que contestar en 30 s, o en 15 si en ese rato no le tocó nada. Pasarse de eso, usar más del 30 % de un núcleo
sin descanso o pasarse de memoria (`memoria_mb`, de 16 a 256) cuenta como una caída: se vuelve a encender, y a la tercera seguida se apaga y se le avisa a la
persona.

### Clase `programa`

```toml
clase = "programa"
[programa]
nombre = { es = "Servidor de la comunidad", en = "Community server" }
busca = ["mp_server.py"]                 # nombres de archivo que la persona puede elegir
con = "python"                           # opcional: python | java | node | dotnet, si ya está instalado
argumentos = ["--host", "{mi_ip}"]       # uno por elemento; no pasa por una terminal
listo = "Listening"                      # texto que imprime cuando ya funciona; opcional

[red]
puertos = ["tcp/28960"]                  # donde escucha ese servidor
```

La persona elige el archivo, ve la orden exacta que se va a correr y dice que sí la primera vez que se usa en esa PC. Al
cerrar la sala se cierra también el programa y todo lo que haya abierto. No se aceptan `.bat`, `.cmd` ni `.ps1`: pasan por una terminal que
vuelve a leer los argumentos. Tampoco intérpretes (`powershell.exe`, `python.exe`…) ni programas de Windows en `busca`: para eso está `con`.

Escribe en `red.puertos` los puertos de ese servidor. Si corre con Python, Java, Node o .NET, el Escudo no los abre de otro modo: para él son herramientas de trabajo,
y nadie podría conectarse hasta que el anfitrión los abriera a mano. A un programa tuyo recién compilado (el que está en `target/release` o `bin/Debug`) también lo toma
por herramienta de trabajo, y ese sí se queda cerrado: cópialo a otra carpeta para probarlo, o ábrelo a mano en el Escudo.

## Probarla

`probar-capsula` dice si está bien escrita, enseña los pasos y los argumentos como los verían el anfitrión y un invitado y, si trae un servidor, lo enciende
encerrado en tu PC, sin abrir una burbuja. No viene con el programa: necesita el repositorio y Rust ([cómo se preparan](../CONTRIBUTING.md#compilar-y-probar)).

```
cargo run -p capsulas --bin probar-capsula -- <carpeta o archivo .burbuja>
```

Una receta también se prueba sin nada de eso: instálala, abre tu burbuja, entra a **Juegos → Cápsulas** y toca **Usar en mi burbuja**; en **Cómo jugar** salen
los pasos del anfitrión. Los del invitado los ve quien entre a tu burbuja, o tú con `probar-capsula`. Si algo está mal escrito, al instalarla dice qué.

## Compartirla

El archivo `.burbuja` se manda como cualquier archivo, y quien lo reciba lo instala igual que tú. Para que venga incluida en Burbuja, proponla en el
[repositorio](https://github.com/Dumstain/burbuja-lan) ([cómo ayudar](../CONTRIBUTING.md)).

## Qué revisa Burbuja al instalar

Formato y tamaños, que no falten campos ni sobren llaves, que los puertos no sean los que el escudo cierra ni el que usa Burbuja (UDP 28790), que el
zip no se salga de su carpeta y que los textos no traigan caracteres de control. Antes de instalar enseña quién la hizo, qué clase es y
qué permisos pide, con palabras. No existe una firma de «cápsula segura»: instala las de gente en la que confías.
