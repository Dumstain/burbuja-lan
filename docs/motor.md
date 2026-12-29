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
las que ya nadie usa. Los iconos de mis juegos van en `iconos/`, las cápsulas instaladas en `capsulas/` y lo que se le deja a Dolphin, en `dolphin/`.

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

En esta guía, **anfitrión** es quien abrió la burbuja: reparte la lista y deja entrar. Quien **aloja la partida** puede ser cualquiera (abajo, en Juegos).

**Orden para abrirla.** Elegir red → pedir la tarjeta (`Permiso` mientras el sistema pregunta) → crear el cable → `Abierta`. La tarjeta va primero
porque su ayudante también le abre paso a Burbuja en el firewall, y así Windows no enseña su propia pregunta. Si dicen que no, la sala sigue en
`SinTarjeta`: se puede entrar, hablar y reintentar. También queda ahí si la tarjeta se muere: pedir otra enseña otra vez la pregunta de permiso, así que
solo se hace cuando la persona lo pide.
Para preguntar, Windows se lleva el frente, y al contestarle puede dejar a Burbuja guardada o detrás de otra ventana. Si lo tenía al preguntar, lo recupera sola
(`regresar_al_frente`, en `crates/adaptador/src/windows/quien.rs`): se mira dos segundos, y en cuanto regresa una vez ya no se le quita a nadie.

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
Justo antes de `Pasa` va `Distancias`: a cuántos ms le queda al anfitrión cada puente público, medidos al abrir. El invitado mide los suyos desde que llama a
la puerta, suma y abre su cable solo en el de la suma menor: ahí lo llamarán. Con puerto fijo, si nadie va oculto, los usa todos.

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
El enlace viejo sigue abierto 3 s más, porque la biblioteca busca por una sola de las dos conexiones, a menudo la vieja: si se corta antes, la nueva se queda
por el puente.
El faro cercano, para esto, vale como directo: se cae y se busca igual.
Si la PC de quien contesta está muy ocupada, el camino directo puede abrirse antes de que la biblioteca empiece a oír sus avisos: de ese lado se seguiría por el
puente para siempre, y el que marcó no lo nota (medido: 1 de cada 200 llamadas con la PC llena). El que contestó lo ve y, a los 12 s, marca él. Mientras,
cuenta como ir por el puente y nunca como quedarse sin camino, que para la sala es haber perdido a esa persona.

**Por el faro aunque haya otro camino** (`cerebro/atajo.rs`). iroh solo usa el puente si no hay nada mejor. Cuando por el de Burbuja, o por el propio, se llega
un 15 % y 10 ms antes durante 10 s, los paquetes del juego van por un segundo cable que solo usa ese puente. Lo abre quien había marcado, o a los 20 s quien
contestó, si es el único que ve lento el camino: le dice su llave a la otra persona (`Atajo`), le llama, y antes de usarlo se mide otros 10 s. Se vuelve cuando
el camino de siempre lo iguala 10 s, con un minuto por lo menos entre dos cambios; o en el acto si por el faro no llega nada en 2 s, y entonces no se intenta
otra vez en 10 minutos. Van y vuelven juntos: decide quien lo abrió y se lo dice a la otra persona (`PorElFaro`), porque con uno por cada lado se puede tardar
más que por cualquiera de los dos (medido: 205 ms, con 151 directo y 110 por el faro). Los dos enlaces se tocan cada segundo mientras haya segundo cable: iroh
solo mide con lo que sale de esta PC, y donde nada más se recibe se queda con la medida vieja. El primer enlace sigue abierto, midiéndose y con el control. Va
aparte porque con un solo cable no se puede (medido con iroh 1.7): si el puente lo escoge un solo lado, a los 7 s se pierde el camino directo; y si se apaga
cuando lo escogieron los dos, pasan 30 s sin que llegue nada. Con quien tiene una versión que no conoce `Atajo`, todo es como siempre.

**Alguien se cae.** Un enlace sano se oye cada segundo aunque nadie hable. A los 3.5 s de silencio esa persona se ve `Perdido` (en total, menos de 6 s) y,
si es el anfitrión, la fase es `Reconectando` y se empieza a llamar a su puerta. El enlace no se corta: si vuelve, todo sigue donde estaba, sin que nadie salga ni
entre. La red lo da por muerto a los 20 s.

**Cortes.** Si se pierde el enlace con el anfitrión: `Reconectando`, sin quitar la tarjeta ni los demás enlaces, y se vuelve a llamar a su puerta diciendo de
qué sala vengo; él guarda mi lugar 3 minutos. Si yo tengo internet y él no vuelve en 90 s, `SalaCerrada`. Si quien no tiene internet soy yo, se insiste esos
3 minutos y al rendirse es `SinInternet`; si vuelve antes, los 90 s empiezan de nuevo. Si el anfitrión se despide, la sala termina para todos.
Ninguna de esas cuentas corre mientras se juegue sin él: la partida la aloja otro invitado al que veo, o la alojo yo y veo a alguien. Y si es el anfitrión quien se queda
sin internet, tampoco corren los 3 minutos de los demás: no fueron ellos los que se perdieron.

**Otra IP u otro puente.** Si a alguien le cambia la IP sin que se corte nada (una VPN, el módem), el faro cercano no le abre hasta que los demás la sepan; y si se
muda de puente, porque el suyo se apagó, no se le puede volver a llamar. El anfitrión reparte la lista otra vez. Un invitado le dice al anfitrión que vuelve y le manda sus señas nuevas, con los mismos mensajes: conserva su lugar y nadie lo ve salir ni
entrar. No lo hace con la conexión en Oculta (si su puente se apaga se corta, y al volver ya manda las nuevas) ni con un puente propio, que es el único suyo.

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
busca en sus propios juegos (Steam, luego ejecutable, luego nombre parecido) y, si no aparece y tiene la cápsula de la sala, por lo que diga ella: un mismo
juego no se llama igual en Windows que en Linux. Antes que todo vale el que la persona ya dijo que era. Uno que no está en su sitio solo se toma si no hay
otro que sirva, y lo mismo al buscar el de una cápsula. Nada de lo que llega de otra persona se usa como ruta, orden o argumento.
Cada quien abre solo el suyo, con su botón. El programa del juego se marca «de la sala» en el Escudo mientras esté elegido.

Cada 2 s se mira si está abierto, lo haya abierto Burbuja o no. En cuanto se ve en la PC del anfitrión, y si nadie más la aloja, la partida se anuncia sola; al cerrarse, deja de anunciarse.

**Quién aloja la partida.** Cualquiera de la burbuja, de uno en uno: el primero que lo pide (`Alojar`). Lo decide la PC del anfitrión, para que nunca haya dos. El invitado dice
`Alojo(Quiero)`, el anfitrión les dice a todos `Aloja(Some(lugar))`, y hasta entonces no se abre nada. Si alguien llegó antes, `Alojar` contesta `YaAlojan` con su nombre. Que me toque solo
vale si yo lo había pedido: nadie abre mi juego desde otra PC. Si el anfitrión no contesta en 12.5 s es `NoHayCamino`, y si el turno llega después, se devuelve. `Jugar` abre el mío para entrar con quien
la aloja; si nadie la aloja, el `Jugar` del anfitrión es `Alojar`.

- **Queda libre** cuando el juego de quien aloja se cierra, no abre o ya no está en su lista; cuando esa persona sale, la sacan o se le acaban los 3 minutos que se le guarda el lugar; y cuando el anfitrión
  cambia de juego o pone una cápsula con servidor. Un corte que vuelve no la suelta: en cada enlace nuevo el anfitrión dice quién aloja y el invitado contesta cómo está de verdad (`No`, `Quiero` o `Lista`).
  Suelta el turno la PC de quien aloja; si no lo hace y en 145 s nadie le vio el juego abierto, lo libera el anfitrión. Es más de lo que tarda una Burbuja en soltarlo sola: los dos minutos que se
  esperan al permiso y al juego, y lo que tarda en saberse.
- **Ya se puede entrar** (`Aloja::lista`) cuando el juego de quien aloja escucha en algún puerto de la cápsula. Su PC lo sabe por lo que ya ve el Escudo; no se prueba conectándose, porque hay juegos que lo contarían como un
  jugador. Los puertos solo se miran si la cápsula mete directo: en las demás pueden ser donde se buscan las partidas y no donde se atienden, como el 4445 de Minecraft. Con esas, sin cápsula o si no dice
  puertos, basta con que el juego se vea abierto. Con una que trae servidor, cuando el servidor está listo, y deja de poderse si se cae. Si a quien aloja le falta la que mete directo a los demás, no se dice nunca:
  no se sabe cuándo creó la partida.
- **Con mi juego ya abierto** `Alojar` toma el turno sin abrir otro. Si la cápsula le pasa argumentos a quien aloja (`launch.host`) no se puede, porque se es anfitrión desde que se abre: `puedo_alojar` es
  falso y `cierra_para_alojar` lo explica.
- **Un servidor o un programa** corre siempre en la PC del anfitrión, que fue quien lo aprobó. Ahí nadie más puede alojar.
- **Si un invitado abre su juego por fuera** no la aloja: puede estar practicando. Pero si la alojaba y su juego se reinicia en menos de 15 s, o tardó más de la cuenta en abrir (hasta 5 minutos), la vuelve a
  pedir solo, si nadie más empezó.
- **Versiones viejas** (0.1.0 a 0.1.2). Tiran `Aloja` sin contestarlo, y así se sabe quiénes son. Se les sigue diciendo `AJugar` y si el juego está en marcha. Mientras aloja un invitado, la cápsula que mete directo les
  llega sin `id` y sin entrada directa: con ellos, su Burbuja le daría a su juego la dirección del anfitrión, que no es la de la partida. Los pasos sí llevan la buena, y antes va uno que dice que se entra a mano,
  porque los demás hablan de un botón que no tienen. Las que no meten directo les llegan enteras: sin el `id`, su Escudo no abriría los puertos. En la burbuja de una versión vieja nadie manda
  `Aloja`, y todo es como antes: aloja quien la abrió.
- **Topes.** De cada quien se atiende un cambio por segundo, con ráfaga de 5: los de en medio se saltan y el último siempre llega.

**Con el piloto.** Si la cápsula lo pide (`launch.assist`), `Alojar` y `Jugar` no solo abren el emulador: Burbuja pone la sala o entra a ella ([piloto.md](piloto.md)). Lo decide
`cerebro/emulador.rs`; tocar y esperar es de un hilo aparte (`emulador.rs`), uno por motor, que cuenta cómo va con avisos numerados: lo de un encargo que ya no vale se tira. Los turnos son los de arriba, con esto distinto:

- **Se aloja** mientras haya sala o se esté abriendo. Que Dolphin se vea abierto no basta: puede estar viendo sus controles. Una sala puesta a mano también cuenta, por su puerto. Después de un
  tropiezo se sigue alojando mientras ese Dolphin siga abierto, para ponerla a mano, y si aparece se vuelve a leer sola.
- **Ya se puede entrar** cuando la sala escucha en su puerto. Si el Firewall de Windows bloquea ese programa, no: a nadie le contestaría. Esto vale para toda cápsula que mete directo.
- **Nunca hay dos Dolphin abiertos por Burbuja.** El que ya está sirve si se abrió para lo mismo (el juego, la dirección y el apodo) y no le quedó una ventana de sala. Si
  no, es `SalaDeAntes` y se espera: en cuanto la persona cierra esa ventana, o ese Dolphin, se sigue solo. El que ella abrió por su cuenta ni se toca. Con uno que
  no se dejó tomar tampoco se abre otro: al volver a intentar se prueba con ese (`SinPermiso`).
- **El retraso** sale de los ms de quienes están en la sala. Si entra alguien que está más lejos, o el camino empeora, Burbuja lo sube ahí mismo (`cuidar_el_retraso`), con la mediana de cinco pulsos;
  nunca lo baja, y mientras se juega no lo toca. Si Dolphin no se deja, `Piloto::lejos` dice por quién, no se empieza, y se prueba otra vez cada 30 s.
- **Qué archivo.** Quien aloja lo elige una vez (`ElegirArchivo`) y queda en `juegos.json`. A quien entra se le pregunta solo si su Dolphin no lo encontró, o si es de los que no saben decirlo. Si el
  que tiene elegido es otro juego, se entra sin él y Dolphin lo busca en la lista de siempre.
- **Lo que trae cada quien** va en `Traigo`, al anfitrión, que reparte `Traen` a todos: la versión de su Dolphin, qué disco es, con qué nombre entra y, de quien aloja, cómo va su sala. Nunca la ruta ni el nombre del
  archivo. Se mira cada 3 s, por si actualizó Dolphin ahí mismo. Lo que no se sabe va como `None`, que nunca quiere decir «distinto». Quien no cuenta nada, ni vacío, trae
  una Burbuja que no sabe leer estas cápsulas: no se le ofrecen.
- **Quién es quién** en la tabla se sabe por el apodo, que es el nombre en Burbuja. Si en la burbuja hay dos iguales, el segundo en entrar lleva su lugar: «Beto 3».
- **Empezar** es solo de quien aloja y lleva los nombres que veía. Si alguno ya no está, es `NoEmpezo` con su nombre, aunque se vaya cuando ya se estaba empezando.
- **Cuando se acaba**, a quien estaba adentro se le dice quién la cerró (`CerroLaPartida`), o que se cortó la conexión (`SeCortoLaPartida`). Si cerró su propia ventana, no se le dice nada.
- **`Detener`** se nota al momento. Dolphin se queda abierto: es de la persona, y sirve para la siguiente.

Mientras el anfitrión no tiene juego puesto se miran así todos los suyos, y el que pasa de cerrado a abierto se elige solo. Ante la duda no cuenta ninguno: de uno
agregado a mano solo vale su ejecutable, no lo que haya en su carpeta; uno que corre en un intérprete («javaw.exe») no se distingue de otros programas; y lo que
Steam vende sin ser un juego (Wallpaper Engine, OBS Studio…) ni siquiera está en la lista. Si se abren varios a la vez gana el último que se jugó desde Burbuja.
A un invitado sin juego en la sala, y a quien no está en una, no se le mira nada.

**Los que pone la persona** se identifican por la ruta de su programa, así que movido es otro. Es el mismo si el archivo se llama igual (en Windows, sin distinguir
mayúsculas) y el juego también. `AgregarJuego` busca uno así entre los de la lista y, si su archivo ya no está, el nuevo toma su lugar: hereda su nombre, cuándo se
usó, lo que la persona dijo de él (`elegidos`) y su sitio en la sala, donde nadie más se entera y el Escudo cambia de programa. `MoverJuego` hace lo mismo con el
que la persona diga, se llame como se llame el archivo, y conserva sus argumentos; si en ese archivo ya había otro juego de la lista, queda ese, con su nombre. Los dos
contestan el identificador nuevo o, si es un acceso directo que trae los suyos, `Argumentos`.

`RevisarJuegos` mira si cada archivo sigue ahí, siempre en el hilo de lo pesado: con un disco dormido o una carpeta de red tarda medio minuto. Lo pide la pantalla al
abrir la lista, y el motor al fallar abrir uno. `Sitio` tiene tres respuestas: está; ya no está, que es que su disco sí y el archivo no; y no se sabe, cuando falta el
disco, es una carpeta de red o el sistema no deja mirar. Los dos últimos salen con `falta`, pero solo el que ya no está se une a uno igual que sí. Nada se quita porque
falte un disco. En Windows, si en una unidad que no es fija no queda ni una carpeta de la ruta, tampoco se sabe: otra memoria pudo tomar la letra de la que falta. En
Linux, donde al quitar un disco queda su carpeta vacía, eso sale de los montajes (`/proc/self/mounts` y `/etc/fstab`). A la pantalla le llegan las dos últimas carpetas
(`carpetas`), sin la de la persona. La ruta entera se queda en `juegos.json`: no va al registro ni sale de la PC.

`abriendo` es verdadero desde que se manda abrir hasta que se ve abierto, falla o pasan 60 s; mientras tanto, otro `Jugar` no lo lanza de nuevo. Si a la PC de
quien aloja se le acaba esa paciencia, la partida queda libre y se le dice (`JuegoTarda`, que se quita en cuanto se ve abierto). Decir que no al permiso que pide el juego es `JuegoSinPermiso`.

Hay un Escudo por sala. Al abrirla, y cada vez que cambia mi lista, se le dice cuáles son mis juegos (`mis_juegos`): así pasan aunque ya estuvieran abiertos.
`PasarPrograma` deja pasar a uno que ya corría y no es de la lista; tocar dos veces no es un error. Se pide con el nombre de la puerta, que no se repite: si dos
programas distintos se llaman igual llevan su carpeta («server (Uno)»). Para eso cuentan también los que ya corrían al entrar sin escuchar: así el nombre de
uno nunca pasa a otro mientras la persona contesta. Lo que se recuerda es la ruta del programa, no ese nombre.

## Cápsulas en la sala

Al elegir un juego se usa sola la cápsula que le corresponda, si está instalada; la que ya está puesta se queda si también es de ese juego. Usar una pone el suyo,
que se va con ella si la persona no lo eligió después: el de mi lista con su número de Steam, con su programa, el que la persona ya dijo que era o el que se
llame parecido, en ese orden. Si no lo tengo, a los demás se les cuenta con las señas de la cápsula; cuando la persona dice cuál es, la cápsula se queda y para
la próxima se recuerda. El juego que ya había solo se queda si también es de esa cápsula, o si lo eligió la persona y la cápsula no dice cuál es el suyo. A los invitados se les mandan los pasos ya escritos (texto plano con tope, en
español e inglés), nunca la cápsula: no tienen que instalar nada. `MirarCapsula` dice también si es, archivo por archivo, la que ya está instalada, y en cuáles de mis juegos se usaría sola, con la que hoy usa cada uno. `InstalarCapsula` exige haberla mirado antes con `MirarCapsula`, y guarda lo que se miró
aunque el archivo haya cambiado. El nombre y la dirección que van en los pasos y en los argumentos son los de quien aloja la partida; si nadie la aloja, los del
anfitrión. A quien aloja le tocan los de anfitrión de la cápsula (`who = "host"`); si no la tiene instalada, su juego abre sin nada de más. Una instalada que ya no se puede leer, como las del formato viejo en español, se salta al abrir: deja un renglón en el registro,
no sale en la lista y no aparta su `id`. Si trae servidor, corre solo en la PC del anfitrión y sus puertos se abren en el
Escudo como «de la sala».

**El permiso para un programa** (`kind = "program"`) se recuerda con la ruta elegida y la huella (blake3) de la sección `[program]` y de los archivos que trae la
cápsula. Una versión nueva con el mismo programa no vuelve a preguntar; si algo de eso cambia, el permiso ya no vale: `Capsula::programa` sale vacío y
`UsarCapsula` pide elegirlo otra vez, viendo la orden.

**Entrar directo.** Si los argumentos de quien entra llevan `{host_ip}`, al abrir el juego ya está en la partida. El anfitrión solo cuenta un sí o un no; los
argumentos salen de la cápsula instalada en la PC de cada quien, y solo si reconoce el juego que puso. Si tiene varias para ese juego, vale la que puso el anfitrión. `entrada` es `Directa`, `FaltaCapsula`
(la del anfitrión entra directo y aquí no está) o `PorPasos` (todo lo demás). A un juego que no admite argumentos, como los de Epic, nunca le falta: con ella sería igual. Quien aloja crea la partida, no entra a
ninguna: `PorPasos`, o `FaltaCapsula` si no la tiene. El anfitrión entra directo como cualquiera cuando aloja otra persona.

**Compartirla.** El anfitrión ofrece la que puso (`CompartirCapsula`), si no es de las que vienen con Burbuja. A cada quien le llega su ficha (`Ofrece`: id, nombre, versión, huella y peso), también a quien entra después.
Quien ya tiene esa huella lo dice (`YaLaTengo`) y no ve nada. La huella es el blake3 de lo que trae, archivo por archivo, y no el del `.burbuja`: comprimida en otra PC sigue siendo la misma. Una versión vieja no la puede recibir;
se cuenta como tal a quien no contesta `Aloja` en 5 s.

- Los bytes van solo a quien los pide (`DameCapsula` → `Llevate`), hasta 3 veces seguidas y luego una cada 10 s. Van en un mensaje: si comprimida pasa de 250 KB no se comparte, y se dice por qué (`CapsulaPesada`).
- De lo que llega solo se mira lo que se pidió, una vez. Se revisa en la memoria igual que un archivo ajeno, y además su huella y su `id` tienen que ser los de la oferta. Hasta que la persona acepta no se escribe nada en el
  disco ni se abre ningún puerto, y se instala exactamente lo que vio. Desde ese momento su entrada y sus puertos son los de esa cápsula.
- Solo cuenta la oferta del anfitrión y de la cápsula que tiene puesta. Hay una a la vez: la nueva ocupa el lugar de la anterior. Preguntan las 3 primeras y luego una por minuto; las demás llegan ya apartadas, como las que la
  persona dejó con «Ahora no»: no vuelven a preguntar en esa burbuja y se pueden ver cuando quiera.
- Si el anfitrión cambia de cápsula, aunque sea por otra versión de la misma, la oferta se retira hasta que la comparta otra vez.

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
