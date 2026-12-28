# El motor

Une las piezas: amigos, salas, paquetes, juegos y cápsulas. Cumple el contrato de `comun::api` y las reglas de `arquitectura.md`.

```
pantalla ──Orden──► cerebro ──► Estado publicado (Arc) + sucesos
                    ▲    │
 avisos de la red ──┘    └──► trabajos sueltos (tarjeta, juegos, imágenes, llamadas) que contestan por el mismo canal

tarjeta ⇄ reparto ⇄ enlaces      los paquetes nunca pasan por el cerebro; el reparto lee una tabla de rutas que el
                                 cerebro cambia entera y de golpe
```

- **El cerebro es una sola tarea dueña de todo el estado.** Nadie más lo toca y no hay candados. Nunca espera nada: lo que tarda se
  manda como trabajo y vuelve como aviso. Los avisos llevan a qué sala o llamada pertenecen; si ya no existe, se tiran.
- El motor crea su propio `tokio` (2 a 4 hilos). `apagar()` se despide de la red en menos de 3 s pase lo que pase, y
  después espera hasta 10 s a que lo último guardado esté en el disco; si no alcanza, el registro dice qué temas faltaron. Pasan por ahí cerrar la ventana,
  apagar la PC o cerrar la sesión en Windows (que puede cortarlo antes) y `kill` en Linux.
- Se publica al momento cuando cambia algo que se ve, y como mucho cada segundo cuando solo cambian retraso y tráfico.

## Lo que se guarda

Carpeta de datos, un archivo por tema, en JSON con número de versión: `perfil`, `amigos`, `pendientes` (solicitudes recibidas y
enviadas), `numeros` (el número de cada quien, con la llave de la que salió: calcularlo cuesta y no cambia), `juegos` y `ajustes`. La llave va aparte y cifrada (DPAPI; en Linux `0600`). Se escribe a un archivo temporal, se fuerza al
disco y se renombra. Un archivo ilegible se aparta como `.roto` y se empieza de nuevo **solo ese**; si el ilegible es la llave no se crea
otra en silencio: se avisa, porque cambiaría la identidad. Imágenes en `imagenes/<huella>`: las mías y las de mis amigos, con limpieza de
las que ya nadie usa. Los iconos de mis juegos van en `iconos/` y las cápsulas instaladas en `capsulas/`.

Si el disco no acepta algo se dice con `NoSeGuarda`, se sigue intentando solo y no se pierde nada mientras Burbuja siga abierta. `motor::lo_mio(datos)`
dice qué archivos de esa carpeta son del motor: lo usa «Borrar mi perfil», y una prueba exige que no quede ninguno sin nombrar.

Mi foto: se lee con límites (20 MB, 8000 px por lado), se respeta la orientación EXIF, se recorta cuadrada al centro, se achica a 512 y se
guarda sin metadatos en 90 KB o menos; si a 512 no cabe con ninguna calidad, a 384 o a 256. Las de otros: máximo 200 KB, 512 px, la huella tiene que coincidir, y solo se piden a amigos y a gente
de mi sala.

## Enlaces

`https://<página>/a#<llave en base32>.<nombre>.<figura>` y `https://<página>/u#<llave>.<pase>.<nombre>.<figura>`; lo mismo con `burbuja://a/…` y
`burbuja://u/…`. El nombre y la figura solo sirven para que la página salude: el motor no los cree. Con una foto propia, la figura no va. `AbrirEnlace` acepta también el número con
espacios o guiones, y texto alrededor («entra aquí: https://…»). La página está en una sola constante de `comun`. Si quien
manda usa Burbuja en inglés, la ruta es `/en/a#…` o `/en/u#…`: solo cambia la tarjeta que se ve en el mensaje.

Un enlace que llega **desde fuera** (el sistema abrió `burbuja://…`) no hace nada solo: la pantalla pregunta primero.

## Amigos

- Una conversación por amigo por la puerta, con un único dueño. Si los dos se llaman a la vez queda la que inició la llave menor, y no se
  pierde ningún mensaje al cambiar.
- Quien no ha dicho su nombre llega con el nombre vacío, también en `Problema.dato` (`None`): la pantalla enseña su número o «Alguien». En los
  pasos de una cápsula va «alguien». El principio de la llave solo se usa en el registro.
- `Dormido` significa «no pude llegar», no «cerró la aplicación». Al cortarse la conversación se espera 8 s antes de mostrarlo dormido, para
  que un parpadeo no haga ruido.
- Reintentos según `arquitectura.md`. Un salto del reloj (la PC durmió) o un cambio de red los reinicia.
- Un número que no aparece se vuelve a buscar solo a los 10, 30 y 60 s, y luego cada 5 minutos: quizá su dueño acaba de abrir Burbuja por primera vez.
- `QuitarAmigo` no le avisa: para esa persona quedo dormido. Si después lo agrego de nuevo y él todavía me tiene, acepta solo.
- Dos solicitudes cruzadas se aceptan solas. Una solicitud enviada vive 30 días o hasta cancelarla.

## Sala

**Orden para abrirla.** Elegir red → pedir la tarjeta (`Permiso` mientras el sistema pregunta) → crear el cable → `Abierta`. La tarjeta va primero
porque su ayudante también le abre paso a Burbuja en el firewall, y así Windows no enseña su propia pregunta. Si dicen que no, la sala sigue en
`SinTarjeta`: se puede entrar, hablar y reintentar.

**Orden para salir.** Las despedidas, el cable y al final la tarjeta, con 1.5 s como mucho para las primeras y 3.5 s para el cable: con alguien
caído se le está llamando, y cerrar una llamada que nadie contesta tarda unos 3 s. Con la tarjeta se va el permiso del firewall: un cable todavía abierto lo
toma por cambio de red, vuelve a abrir sus puertos y Windows pregunta. Vale también para un cable que se está abriendo y para una tarjeta que llega cuando la
sala ya terminó. Si al cerrar el programa se acaba el tiempo, el ayudante quita la tarjeta por su cuenta.
Si el ayudante murió antes, al salir se vuelve a mirar si dejó algo puesto (`restos`), y también si la sala termina mientras se reintenta la tarjeta.

**Elegir la red.** `192.168.X.0/24` con X al azar entre los poco comunes, evitando las redes de esta PC y los usados por marcas de routers. El invitado
comprueba lo mismo al entrar; si choca, sale con `RedChoca`.

**Entrar.** Invitado → `QuieroEntrar { pase? }`. El anfitrión decide: con pase vigente o invitado, `Pasa`; si es amigo, `Espera` y lo muestra tocando; si no,
`NoPasa`. `Pasa` lleva la sala, la red, mi lugar y la lista de gente **con sus señas**. El invitado crea su cable, permite a todos los de la lista y
contesta `Aqui { mis señas }`. El anfitrión lo agrega y manda la lista nueva a todos.

Quien comparte su enlace en cuanto abre tarda unos segundos en aparecer en el directorio: si todavía nadie sabe dónde está, el invitado lo sigue buscando 12 s
antes de decir `SalaCerrada`. Si está anunciado pero no contesta, bastan dos llamadas.

**Quién llama a quién.** El que lleva más tiempo en la sala llama al nuevo; el nuevo solo espera. Reintentos: 1, 2, 4, 8, 15 y 30 s.

**La lista.** La manda el anfitrión completa, con número que solo sube. Cada quien permite exactamente a los de la lista y corta a los demás. Se aceptan
listas solo por el enlace del anfitrión. Los cambios de «listo» y «jugando» de una misma persona se reparten como mucho dos por segundo, con ráfaga de 5:
los de en medio se saltan y el último siempre llega.

**Quién está de verdad.** La lista es palabra del anfitrión, y una ficha vieja sigue bien firmada. A cada persona nueva, o que cambió de cable, se le manda un
número al azar por el anfitrión y tiene que devolverlo firmado para mí; un enlace propio con su cable también vale. Hasta entonces no sale en el estado, no hay
`Entro`, no entra a las rutas, no cuenta en «Probar la red» y no se le manda nada; lo que el anfitrión dice que dijo se guarda (hasta 8 frases) y suena cuando
conste. Se le pregunta una vez al llegar y luego cada segundo hasta que conteste, sin importar cuántas listas lleguen, y cada quien contesta como mucho uno por
segundo a la misma persona (ráfaga de 5). El anfitrión no pregunta: a él cada uno le llegó por la puerta. `Entro` suena la primera vez que consta, aunque
haya cambiado de cable, y `Salio` solo por quien constó alguna vez.

**Caminos.** Directo si hay. Si con alguien solo hay puente y los dos tenemos camino directo con el anfitrión, y sumando los dos tramos se tarda menos, va
por el anfitrión: es más rápido y no carga puentes ajenos. Se cambia con holgura (20 %) y no más de una vez cada 5 s para que no baile. Si no hay enlace
en 12 s, por el anfitrión mientras se sigue intentando.

El camino directo se cae si la red o la PC se traban 3 s, y se sigue por el puente. La biblioteca de red solo lo busca otra vez cada minuto o con una conexión
nueva (medido: 50 s para un corte de 4), así que quien había marcado vuelve a marcar a los 5, 15 y 30 s; si nunca hubo camino directo, una sola vez.
El faro cercano, para esto, vale como directo: se cae y se busca igual.
Si la PC de quien contesta está muy ocupada, el camino directo puede abrirse antes de que la biblioteca empiece a oír sus avisos: de ese lado se seguiría por el
puente para siempre, y el que marcó no lo nota (medido: 1 de cada 200 llamadas con la PC llena). El que contestó lo ve y, a los 12 s, marca él.

**Alguien se cae.** Un enlace sano se oye cada segundo aunque nadie hable. A los 3.5 s de silencio esa persona se ve `Perdido` (en total, menos de 6 s) y,
si es el anfitrión, la fase es `Reconectando` y se empieza a llamar a su puerta. El enlace no se corta: si vuelve, todo sigue donde estaba, sin que nadie salga ni
entre. La red lo da por muerto a los 20 s.

**Cortes.** Si se pierde el enlace con el anfitrión: `Reconectando`, sin quitar la tarjeta ni los demás enlaces, y se vuelve a llamar a su puerta diciendo de
qué sala vengo; él guarda mi lugar 3 minutos. Si yo tengo internet y él no vuelve en 90 s, `SalaCerrada`. Si quien no tiene internet soy yo, se insiste esos
3 minutos y al rendirse es `SinInternet`; si vuelve antes, los 90 s empiezan de nuevo. Si el anfitrión se despide, la sala termina para todos.

**Otra IP.** Si a alguien le cambia sin que se corte nada (una VPN, el módem), el faro cercano no le abre hasta que los demás la sepan. El anfitrión reparte la
lista otra vez. Un invitado le dice al anfitrión que vuelve y le manda sus señas nuevas, con los mismos mensajes: conserva su lugar y nadie lo ve salir ni
entrar. No lo hace con la conexión en Oculta ni con un puente propio, que no usan ese faro.

**Sacar.** Se renueva el enlace, se bloquea esa llave en esta sala, y la lista nueva hace que todos corten con esa persona.

**Ajustes.** La conexión (Rápida u Oculta, que aquí es `ocultar_ip`), el puente propio y el puerto fijo se leen al crear el cable: cambiarlos con una sala abierta vale desde la siguiente. La foto dice cómo
nació el cable de esta sala, para que la pantalla no afirme lo que no es. Quién más va oculto se sabe por sus señas: traen su puente y ninguna dirección directa. El
registro lo dice con cada cambio de camino, sin direcciones: «Puente; mi conexión, rápida; la suya, oculta».

**Topes.** 16 personas, 32 toques pendientes, nombres de juego de 60 caracteres, dichos de 200, uno por segundo por persona con ráfaga de 5. Lo que se
escribe más rápido espera su turno (hasta 10); con la fila llena, `Decir` contesta `EsperaUnPoco`.

## Reparto de paquetes

De la tarjeta hacia fuera, en este orden: se entiende como IPv4 → el origen es mi IP → no es UDP desde un puerto de mi cable → el Escudo lo deja salir →
destino. Uno: su ruta. A todos (`255.255.255.255`, `.255`, multidifusión): una copia por persona, con tope. Lo demás se tira.

De un enlace hacia dentro: el origen es la IP de esa persona (por el enlace del anfitrión: la de alguien de la lista) → si es para otro y soy el anfitrión, se
reenvía por enlace directo, con el mismo tope → si es para mí o para todos, el Escudo decide → tarjeta. Nada recibido se vuelve a repartir a todos.

Cada paso cuenta lo que tira y por qué. Un paquete no reserva memoria más de una vez.

**A otra dirección de alguien.** Un juego puede mandar a la dirección que otra PC tiene en otra tarjeta (el porqué está en `arquitectura.md`). Al leerlo de la
mía se cambia el destino por la dirección de esa persona en la burbuja, y lo que ella conteste entra como si viniera de la que usó el programa. Se
recuerda por conversación (quién, protocolo y los dos puertos; hasta 1024, 5 minutos sin uso o 2 horas en TCP) y manda la última que usó el programa. El Escudo y el
camino ven siempre las direcciones de la burbuja: por aquí no se abre nada que estuviera cerrado. Solo TCP y UDP, sin los puertos de páginas web.

Cada quien lee las suyas cada 5 s y se las dice al anfitrión (`TambienSoy`), que reparte las de todos (`Tambien`) cuando cambian, como mucho una vez por
segundo. Un invitado solo puede decir las suyas: el anfitrión mira por qué enlace llegaron. En lo que cuenta el anfitrión se confía, como en la lista. Si dos dicen la misma, es del lugar menor. Las de alguien se empiezan a usar a los 5 s
de tener enlace con él, cuando ya se sabe por dónde va el cable: esas direcciones no se tocan. Una versión anterior tira estos dos mensajes y con ella todo sigue
como antes.

## Juegos

El anfitrión propone uno de los suyos. A los demás solo les llegan **datos para reconocerlo**: nombre, número de Steam y nombre del ejecutable. Cada quien lo
busca en sus propios juegos (Steam, luego ejecutable, luego nombre parecido). Nada de lo que llega de otra persona se usa como ruta, orden o argumento.
`Jugar` del anfitrión avisa a todos (`AJugar`) y abre solo el suyo; cada invitado abre el propio con su botón. El programa del juego se marca «de la sala» en el
Escudo mientras esté elegido.

Cada 2 s se mira si está abierto, lo haya abierto Burbuja o no. En cuanto se ve en la PC del anfitrión, la partida se anuncia sola; al cerrarse, deja de anunciarse.

Mientras el anfitrión no tiene juego puesto se miran así todos los suyos, y el que pasa de cerrado a abierto se elige solo. Ante la duda no cuenta ninguno: de uno
agregado a mano solo vale su ejecutable, no lo que haya en su carpeta; uno que corre en un intérprete («javaw.exe») no se distingue de otros programas; y lo que
Steam vende sin ser un juego (Wallpaper Engine, OBS Studio…) ni siquiera está en la lista. Si se abren varios a la vez gana el último que se jugó desde Burbuja.
A un invitado sin juego en la sala, y a quien no está en una, no se le mira nada.

`abriendo` es verdadero desde que se manda abrir hasta que se ve abierto, falla o pasan 60 s; mientras tanto, otro `Jugar` no lo lanza de nuevo. Si a la PC del
anfitrión se le acaba esa paciencia, la partida deja de anunciarse. Decir que no al permiso que pide el juego es `JuegoSinPermiso`.

Hay un Escudo por sala. Al abrirla, y cada vez que cambia mi lista, se le dice cuáles son mis juegos (`mis_juegos`): así pasan aunque ya estuvieran abiertos.
`PasarPrograma` deja pasar a uno que ya corría y no es de la lista; tocar dos veces no es un error. Se pide con el nombre de la puerta, que no se repite: si dos
programas distintos se llaman igual llevan su carpeta («server (Uno)»). Para eso cuentan también los que ya corrían al entrar sin escuchar: así el nombre de
uno nunca pasa a otro mientras la persona contesta. Lo que se recuerda es la ruta del programa, no ese nombre.

## Cápsulas en la sala

Al elegir un juego se usa sola la cápsula que le corresponda, si está instalada. Usar una sin juego en la sala pone el suyo, y se va con ella si la persona no lo
eligió después. A los invitados se les mandan los pasos ya escritos (texto plano con tope, en
español e inglés), nunca la cápsula: no tienen que instalar nada. `MirarCapsula` dice también si es, archivo por archivo, la que ya está instalada. `InstalarCapsula` exige haberla mirado antes con `MirarCapsula`, y guarda lo que se miró
aunque el archivo haya cambiado. Una instalada que ya no se puede leer, como las del formato viejo en español, se salta al abrir: deja un renglón en el registro,
no sale en la lista y no aparta su `id`. Si trae servidor, corre solo en la PC del anfitrión y sus puertos se abren en el
Escudo como «de la sala».

**El permiso para un programa** (`kind = "program"`) se recuerda con la ruta elegida y la huella (blake3) de la sección `[program]` y de los archivos que trae la
cápsula. Una versión nueva con el mismo programa no vuelve a preguntar; si algo de eso cambia, el permiso ya no vale: `Capsula::programa` sale vacío y
`UsarCapsula` pide elegirlo otra vez, viendo la orden.

**Entrar directo.** Si los argumentos del invitado llevan `{host_ip}`, al abrir el juego ya está en la partida. El anfitrión solo cuenta un sí o un no; los
argumentos salen de la cápsula instalada en la PC del invitado, y solo si reconoce el juego que puso. Para cada invitado `entrada` es `Directa`, `FaltaCapsula`
(la del anfitrión entra directo y aquí no está) o `PorPasos` (todo lo demás, como un juego de Epic, que no admite argumentos). El anfitrión siempre `PorPasos`.

## Probar la red

Con la tarjeta puesta, el motor escucha en UDP 28790 y solo atiende a la /24 de la sala. `ProbarRed` manda un aviso **por la red del sistema**, como lo haría un
juego; quien lo oye contesta por el control. Así se comprueba el camino completo: sistema, tarjeta, túnel, tarjeta y sistema.
Ese puerto solo se abre si quien escucha ahí es Burbuja, y entonces el Escudo no lo enseña: no es nada de la persona.

## Registro

`registro.txt` en la carpeta de datos, 1 MB y una copia anterior. Solo nuestras piezas; las bibliotecas de red no escriben nada, y todo pasa por un filtro que tapa
cualquier dirección. Personas por `Id::corta()`.

## Consola

`burbuja --consola --datos <carpeta>`: sin ventana, para probar en máquinas sin pantalla. Cada línea de la entrada es una `Orden` de `comun::api`
en JSON: `"AbrirSala"`, `{"AbrirEnlace":"https://…"}`, `{"PonerNombre":"Ana"}`. Cada línea de la salida es un objeto con una sola llave:

| Llave | Qué trae |
|---|---|
| `estado` | La foto completa, cada vez que cambia (como mucho una cada 200 ms) |
| `suceso` | Un `Suceso` |
| `respuesta` | `{"Ok":…}` o `{"Err":…}`, en el mismo orden que las órdenes |
| `error` | La línea que no se entendió |

Al cerrarse la entrada sale de la sala, limpia y termina.
