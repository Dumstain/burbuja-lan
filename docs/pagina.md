# La página de Burbuja

Quien entra piensa: «eso que me costaba ya está resuelto, y entiendo cómo». La página cruza el mar. Arriba del agua, de día, está lo que haces tú: tres pasos.
Bajo la superficie está lo que hace la tecnología por ti. Al salir es de noche y ahí están tus amigos, dentro de la burbuja.
La escena viva de la aplicación queda fija detrás de todo y se ve al principio y al final; en medio se está **bajo el agua**.
Quien la recorre ya usó Burbuja sin instalarla.

Lo vivo es siempre la burbuja: te junta, te baja al agua y revienta lo que era difícil. Lo memorable es una sola cosa, bajar al agua y salir de noche del otro lado; todo lo demás la sirve.

Reglas de aspecto: las de `docs/interfaz.md` (colores, letra Commissioner con flama, un acento). Nada de tarjetas con icono en fila, cajas
detrás de los textos, letreros en mayúsculas sobre los títulos, textos con degradado ni bordes brillantes. El movimiento está en la escena y
en el agua; el texto nunca se esconde detrás de una animación.

Idiomas: español en `/`, inglés en `/en/`; los textos de los dos están en `pagina/src/textos/`. El inglés se escribe con `'` y `"`, y `textos/index.js` los vuelve
’ y “ ”. Dirección: `https://burbujalan.com`, en Cloudflare Pages; `burbuja-lan.pages.dev` enseña lo mismo.

Nombre: **Burbuja LAN** en la pestaña, la marca, las tarjetas, el manifiesto y los datos para buscadores; en las frases, «Burbuja». Sale de `NOMBRE`, en
`pagina/src/datos/sitio.js`. La marca se escribe «burbuja» y enseguida «lan», más ligera y en azul de agua (de noche, azul claro).

**La gente.** Los avatares son fotos de 320 px (`pagina/src/figuras/`, hechas en `herramientas/avatares`) con su propio fondo, que llenan el círculo; el vidrio pone solo el
filo y el reflejo. El reparto es el de los videos: Camila tortuga (soy yo), Marisol margarita, Diego pez, Valentina mariposa, Bruno rana, Inés catarina; en el cierre salen los
seis. En las páginas de enlace puede salir cualquiera de los doce. `escena/figuras.js` pide cada una cuando alguien se va a ver, sin prisa, y la burbuja es de puro vidrio hasta que llega.
Si la red falla, `escena/pedir.js` insiste dos veces (a los 0.8 y a los 2.4 s) y un fallo no se queda guardado: mientras esa persona siga a la vista, se vuelve a pedir
cada 15 s, y cada 5 s donde va sobre la imagen fija. Si cambia una foto hay que volver a hacer las imágenes fijas y las tarjetas (`npm run imagenes -- fijas` y `-- compartir`).

## La barra

Fija en toda la página, de 64 de alto (52 en ventanas bajas). Orden: marca, hueco, sonido, GitHub, English, Descargar. En el cielo es transparente; en el mar es
vidrio esmerilado con tinta oscura y aparece a la derecha un gel de 44 de alto: **Descargar** (Windows o Linux, según el equipo) o, en teléfono y Mac, **Mandar a mi PC**, que
hace lo mismo que el botón de la portada. De noche vuelve a ser transparente, con una penumbra detrás de las letras. En teléfono no lleva GitHub (está en el pie) y en el mar se
va la palabra «burbuja» para que quepa el gel. El lugar del gel está reservado siempre y lo demás solo se recorre: nada brinca. Sin JavaScript, o al 400 % de zoom, no es fija.

`cliente/recorrido.js` decide su aspecto (`data-barra` en `<html>`: `cielo`, `vidrio`, `noche`) y el lugar de quien mira (`data-lugar`: `cielo`, `mar`, `noche`).

## Recorrido

### 1. Portada (alto de la ventana, de día)

La burbuja gigante está abierta en el centro y **el texto va adentro**. Tres amigos flotan en el arco de arriba, unidos por hilos de
luz. El anillo enorme cruza detrás. Al cargar: la burbuja se infla (1.2 s), los amigos entran flotando uno tras otro y los hilos
se encienden; el texto está visible desde el primer instante, sin esperar a la animación. Cada quien entra por su lado y nadie pasa por detrás de la barra.

- Título (72 a 84 en escritorio, 44 en teléfono, peso 300): **Tus juegos LAN, ahora por internet.**
- Texto (20): Burbuja junta las computadoras de tus amigos en una red privada. Abres tu burbuja, mandas un enlace y juegan. Gratis, sin cuentas y sin
  configurar el módem.
- Gel: **Descargar para Windows**. Debajo, en un renglón centrado: una gema de vidrio de 36 con el triángulo de reproducir y **Ver el video**, y a
  28 de distancia el enlace *También para Linux*. En teléfono, uno sobre otro.
- Si la persona llega desde Linux, los dos botones se intercambian. Desde un teléfono o una Mac: el gel dice «Mandármelo a la PC» y
  copia o comparte la dirección.

Juego escondido: las burbujas responden al ratón, se pueden empujar y, si se toca la membrana, ondula.

En teléfono (vertical) la burbuja va arriba, completa, y el texto debajo sobre la orilla. Su base queda encima de la cresta de la ola, y su gente, debajo de la barra.
Al subir de los pasos, primero entran los que esperaban afuera y después crece la burbuja: si creciera antes, los taparía.

**El video.** «Ver el video» abre un `<dialog>` a toda la ventana: fondo `#041424` al 82 %, el video al centro (hasta 1280 de ancho, 16:9, radio 28) y
un círculo blanco de 44 para cerrar, arriba a la derecha del video. Empieza a reproducirse con sonido, porque la persona lo pidió, con los controles del
navegador. `Esc`, el círculo o tocar fuera lo cierran, lo pausan y regresan el foco al botón. Mientras está abierto, la escena de atrás se
detiene. Nada del video se descarga antes de tocar el botón. Sin JavaScript, el botón es un enlace al archivo. Hay uno por idioma: `docs/video.md`.

### 2. Tres pasos (la escena se queda fija; la orilla de abajo cambia de texto)

Al empezar a bajar, la burbuja de la portada **revienta** en gotas y quedo yo solo flotando, con mis amigos alrededor. La orilla
blanca de la aplicación asoma abajo (240 de alto) con el título del paso (40), una frase (20) y tres burbujitas que marcan el
avance. Cada paso ocupa 100 % del alto de desplazamiento y cambia el estado de la escena; los resortes hacen el resto. Subir deshace.
La frase tiene que caber en tres renglones desde 320 px de ancho, en los dos idiomas: en teléfono el agua tapa el cuarto.

1. **Abre tu burbuja.** La burbuja crece desde mí y salpica. *Es un botón. Tu computadora se vuelve el punto de encuentro,
   sin rentar un servidor.*
2. **Manda el enlace.** Los amigos se acercan por el lado donde esperaban, tocan la membrana, ondula, entran y se encienden los hilos. *Si ya tienen Burbuja, lo abren y entran.
   Si no, el mismo enlace les dice cómo bajarla.* Los tres están adentro antes de 1.8 s. Antes de que entren sale de mí el **recado** (0.8 s): una tarjeta de chat (de 74 de alto y del ancho de su frase, 250 o más; 210 en
   teléfono) con la tarjeta de la invitación recortada al cuadrado, como la enseña WhatsApp, «Faltas tú.» y la marca. Se deja leer un momento, vuela en arco hasta quien está afuera a la derecha
   y se encoge al llegar. Con menos movimiento no sale.
3. **Abran el juego.** Con todos adentro (quien falte entra de inmediato), aparece la cápsula del juego y la luz corre por los hilos. *Cualquiera puede alojar la partida. En modo LAN
   o red local, aparece sola en la lista de todos.*

Quien todavía está afuera se ve afuera: espera y se acerca entero dentro de la pantalla, debajo de la barra y sin que lo tape la burbuja (`asomar` en `escena/estados.js`). En horizontal, la margarita
espera a la izquierda y el pez y la mariposa a la derecha; en vertical, uno a cada lado y la mariposa arriba, al centro, y la burbuja deja ese lugar libre debajo de la barra. Si no caben, se ven más chicos. Quien no alcanzó a verse en la portada aparece ya en su lugar de espera.

### 3. El mar

La porcelana del paso 3 termina en una ola (`Loma` con `retira`) y debajo empieza el agua. Cada parte pinta su tramo a todo lo ancho y el final de una es el
principio de la siguiente, así que no hay cortes. Contenido a 1080 de ancho.

| Parte | Fondo, de arriba a abajo | Tinta / suave / enlaces |
|---|---|---|
| `resto` | `#d9f6fd` a `#bdeefb` | clara: `#0a2c40` / `#1b4b64` / `#083f5c` |
| `casa` | a `#a5e6f8` | clara |
| `escudo` | a `#7fd6f0` | clara |
| `sirve` | a `#5cc4e6` | clara |
| `caida` | a `#2b93c1` (45 %) y `#0b5680` | sin texto |
| `capsula` | a `#0a4a70` | honda: `#eaf7fd` / `#c5e6f3` / `#a7e7fd` |
| `conexion` | a `#083a5c` | honda |
| `preguntas` | a `#062a45` | honda |

Las tintas se cambian con `data-agua="clara"` y `data-agua="honda"`; en `sirve`, donde el agua ya es más oscura, el texto suave baja a `#143f56`. La ola se monta sobre la
porcelana hasta donde terminan los textos de los pasos, para que la orilla sea una franja y no un bloque blanco.

**El agua por dentro.** Encima de los colores y debajo de todo lo demás va `#fondo`, un lienzo aparte (`cliente/fondo.js` y `escena/fondo*.js`). **La página se ve completa sin él.**

- Arriba, la superficie vista desde abajo, pegada a la curva de `Loma`, rayos de sol y la red de luz de una alberca. Todo se apaga hacia la caída.
- Burbujas del mismo vidrio que la portada. Se revientan al tocarlas y al llegar a la superficie; salen doce cuando una ventana se asoma. En `resto`, unas burbujitas dibujan la corriente en S que va de un
  objeto al siguiente sin tocar los textos, y cuando revienta un trámite sale de ahí su aro y sus gotas (aviso `gotas`, con lugar y radio en px de la ventana).
- Alrededor del marco del Escudo (`[data-obstaculo]`) suben perlas: carpeta, monitor, impresora y base de datos chocan con el marco, se aplastan y lo rodean; la del control de juego entra.
- En la caída cruza el banco de peces plateados y, detrás y mucho más grande, el pez payaso que llegó tarde: es el protagonista y pasa delante de todo. Casi se detienen hasta que la caída se ve
  bien, avanzan solos y también al bajar, y se abren con el ratón. Son hojas de cuadros hechas en Blender (`src/arte/pez-nado.webp`, de 16, y `pececito-nado.webp`, de 12); cada quien lleva su
  fase y colea más rápido entre más corre o se asusta. El que llegó tarde da de tres a cinco coletazos, ninguno igual a otro, y se deja llevar de medio segundo a uno con la cola en medio; mientras colea, el cuerpo entero gira un grado y cuarto al revés de la cola. `DERECHO`, en
  `escena/fondo-peces.js`, dice en qué cuadro de su hoja queda así. Se piden cuando falta ventana y media para la caída; si no llegan, el agua sigue sin ellos y al rato se vuelven a pedir.
- En lo hondo, luces que van aumentando hasta parecer las estrellas del cierre.

Con texto encima manda el texto: detrás de cada bloque de lectura, del manifiesto y del dibujo del faro, la luz se topa y las burbujas y las perlas se apagan (a un tercio en agua clara, al 10 % en
la honda). El motor se prepara mientras se lee la portada, se detiene fuera de vista, y la escena se detiene mientras la tapa el agua. Anochece mientras se está bajo el agua, dos ventanas antes del cierre: al salir ya es de noche. Mesa de pruebas: `herramientas/fondo.html`.

**El marco de vidrio.** Las ventanas de la aplicación van en un marco como el Aero de Windows 7: 10 de vidrio alrededor, radio 40 afuera y 30 adentro (34 y 24 en teléfono),
filo blanco y sombra honda. En agua honda el vidrio toma el azul del agua, porque el blanco se vería gris. Flota 5 px en 7 s, se inclina hasta 2.5 grados hacia el puntero y,
si el navegador tiene `animation-timeline: view()`, sube y se endereza al asomarse. Los videos son de la aplicación real, sin sonido, en bucle, y solo corren mientras se ven.

- **Lo demás lo hace Burbuja.** La primera bajo el agua y la que decide: lo que ya no hay que hacer. Cuatro renglones en zigzag (en teléfono, una columna), cada uno con su objeto de vidrio
  (150 px, 96 en teléfono; `pagina/src/arte/{camino,enlace,llave,puerta}.webp`) y al lado el trámite tachado, lo que hace ahora y una frase. El que no tenga su imagen lleva una burbuja limpia.
  Al asomarse, en el lugar del objeto hay una burbuja empañada (190 px, 120 en teléfono; el vaho sale de `herramientas/arte/vaho.py`) con el trámite escrito. Al pasar su centro del 64 % de la ventana, o a los
  1.2 s de estar a la vista, se hincha y revienta; van de una en una, con 0.35 s entre ellas, y quien la toca antes la revienta antes. Ya no vuelve. Lo hace `cliente/resto.js` encima del final, que es lo que
  está en la página: sin JavaScript, con menos movimiento, en contraste alto o al imprimir se ve ese final. Nada empuja a nada, y un lector de pantalla oye «Antes: … Ahora: …».
- **Ve quién está en línea.** Texto centrado y abajo la ventana, hasta 1180 de ancho y siempre entera debajo de la barra: la casa, alguien despierta, Marisol abre
  su burbuja, arrastro a Diego hacia la mía. En teléfono va otra grabación, hecha en una ventana angosta y cuadrada (`casa-telefono`): se ven enteros los amigos que esperan afuera.
- **Se ve tu juego, no tu PC.** Dos columnas: texto y el video del Escudo recortado a 17:20.
- **¿Funciona con tu juego?** Primero, cuatro juegos conocidos, con su nombre y cómo se entra: Minecraft Java, Left 4 Dead 2, Warcraft III clásico y Blur. Cada carátula (210×315, 150×225 en teléfono) flota a su altura y con su
  giro detrás de un vidrio delgado; al pasar encima se endereza y se acerca. Las portadas oficiales son de sus dueños: no van en el repositorio, y la página publicada las toma de `pagina/src/caratulas/oficiales/`.
  Si ahí no están las cuatro salen las nuestras (`pagina/src/caratulas/`, WebP de 420×630, hechas con `herramientas/portadas`), y el renglón de abajo dice de quién son. Mientras falte una nuestra, en su
  lugar va el nombre del juego sobre el mar. Los datos, con el respaldo de
  su modo LAN, están en `pagina/src/datos/juegos.json`. No se escriben entre comillas los botones de un juego: cambian con cada versión. Debajo, un renglón que
  se arma solo con la lista `otros` de ese archivo, y otro que dice que las recetas son nuevas y dónde avisar si una falla.
  Después, tres renglones a todo lo ancho: el objeto (112 px, 86 en teléfono; `pagina/src/arte/`: un control encendido, la cápsula y un candado cerrado, del mismo vidrio), la respuesta en grande (*Sí*, *Con una cápsula*, *No*) y la razón al lado. Cada objeto flota a su propio paso y contesta al pasar por su renglón: el control se inclina, la cápsula gira un poco y el candado se sacude dos veces. Un renglón sin su imagen se ve completo.
- **La caída.** 70 % del alto de la ventana, sin texto: el agua pasa de clara a honda y cruza el banco de peces. Sin lienzo (menos movimiento, sin JavaScript) mide 42 %.
- **Cápsulas para los juegos que piden más.** Título y texto arriba; abajo, un pedazo de la cápsula de Minecraft Java en una placa de vidrio oscuro y la ventana a 17:20. Solo
  nombre, juego, puertos y un paso, el de los invitados, en inglés y en español: se entiende de un vistazo y no hay que recorrerlo. Es igual en los dos idiomas de la página. Debajo de la placa: *Minecraft funciona sin ella: su cápsula te va diciendo los pasos.* Enlace: *Cómo hacer una cápsula*, a la guía en el idioma de la página.
- **Tu conexión, sin letra chica.** El dibujo que se toca, abajo.
- **Preguntas.** `details`, con la primera abierta: en qué computadoras funciona; luego en qué se diferencia de Hamachi, Radmin VPN, ZeroTier o Tailscale, si todos la tienen que instalar, el aviso de Windows, el módem, cuánta gente cabe, quién aloja la partida, si sirve con emuladores, el permiso de administrador, quien no puede
  conectarse directo y qué se guarda. Las respuestas están en `pagina/src/textos/es.js` y `en.js`, y aquí no se copian: tienen que decir lo que la aplicación hace hoy.

**Por dentro.** Amigos, Escudo y cápsulas llevan debajo de su texto una gota de vidrio y una sola línea (17 px) con lo que hace la tecnología: dónde vive tu lista de amigos, que el Escudo es como la membrana de
una célula y que el servidor de una cápsula corre encerrado (`PorDentro.astro`). Solo ahí. Debajo del dibujo de la conexión, el enlace a `docs/arquitectura.md`.

**El dibujo de la conexión.** Una maqueta de vidrio en el fondo del mar, hecha en Blender (`herramientas/arte/faro.py`): la burbuja, el plato de mar y el faro. Las caras, los hilos y sus pulsos van encima, con código, en un dibujo de 720 × 560. Un control de dos partes, como el de la aplicación y con sus palabras: **Rápida · Oculta, a veces más lenta**. En
*Rápida* las líneas van de burbuja a burbuja, azul agua. En *Oculta* pasan todas por el faro, ámbar, y el faro se enciende de verdad: la luz
sale de la lámpara, entra en la burbuja y pinta el agua. Son dos fotos iguales salvo por la luz, que se suman (`plus-lighter`) con máscaras contrarias: `--luz` dice hasta dónde llegó. Una gota aguda
lo acompaña al encenderse y una honda al apagarse. Cambian también las frases:

- *Rápida.* **Quien abre la burbuja** reparte los lugares y decide quién entra. **El juego** viaja directo entre todos siempre que se puede, cifrado.
  **El faro** es una computadora pública de internet que presenta a las de ustedes: ve sus direcciones, nunca lo que se mandan. **Tu dirección
  de internet (IP)** no es pública: Burbuja no la enseña ni la publica, y no va en tus enlaces. Solo quienes estén contigo en la burbuja podrían
  averiguarla: por eso es para gente de confianza.
- *Oculta, a veces más lenta.* **Nadie en la burbuja** puede averiguar tu dirección de internet (IP); se elige antes de entrar. **A veces tarda más:** todo pasa por un faro, una computadora pública de internet; Burbuja usa el que les quede mejor, pero en un juego rápido se puede notar. **El faro** sí la ve, pero nunca lo que se mandan.

### 4. Cierre (el agua se retira: el mismo mar, de noche)

La misma ola, pero lo que se retira es agua honda. La escena pasa a la noche. Aurora, la burbuja con todos adentro.

- Título: **Abre tu primera burbuja.** Debajo: *Gratis, sin cuentas, para Windows y Linux.*
- Dos geles: **Windows** (`Burbuja-LAN.exe`, tamaño) y **Linux** (`.deb`, tamaño; al lado, enlace a `.tar.gz`).
- En teléfono y Mac esos archivos no sirven: un solo gel, **Mandármelo a la PC**, y debajo, como enlaces, Windows · Linux · .tar.gz.
- Línea chica: versión, fecha y «Ver huellas» (abre los SHA-256 con botón de copiar).
- Pie: Código en GitHub · Hacer una cápsula · Reportar un problema · Privacidad (`docs/privacidad.md`) · Licencia MIT · Burbuja LAN no trae juegos ni tiene relación con sus compañías.

**El video grande y el de las cápsulas son opcionales.** Si `pagina/src/datos/videos.json` no trae `trailer`, no salen «Ver el video» ni su ventana; si no trae `capsula`, lo dicho de las cápsulas queda a un lado de
la placa. La página se puede publicar igual y al agregarlos vuelven solos: mejor sin video que con uno que enseña pantallas que ya cambiaron.

## Sonido

Apagado de fábrica. El botón de la barra (`#sonido`, con `aria-pressed`) trae `cliente/sonido.js` al tocarlo por primera vez; hasta entonces no se pide ni el código ni un audio.

- Quien provoca un sonido llama a `suena(nombre, lado)` de `cliente/suena.js`, con `lado` de -1 (izquierda) a 1. Es un aviso del documento: si nadie escucha, no cuesta nada.
- Nombres: `reventar` e `inflar` (de la portada al paso 1), `entrar` (cada amigo al cruzar), `jugar` (paso 3), `zambullida` (al entrar al mar), `superficie` (al salir),
  `gota` (tocar un enlace, un botón o una burbuja de la escena) y `hoja` (abrir las huellas). Los trámites de `resto` y las burbujas sueltas del agua también suenan a `reventar`, más agudas y quedas entre más chicas
  (`tono` y `fuerza`, el tercer dato de `suena`). Toques seguidos recorren `gota-1` a `gota-4` como una escala.
- Los archivos van en `pagina/src/sonidos/*.m4a`. Si falta alguno, calla.
- Ambientes: `ambiente-dia`, `ambiente-hondo` y `ambiente-noche`. Se cruzan en 1.2 s según `data-lugar`: día arriba, hondo en el mar, noche al salir. Duran 41 s y dan vueltas de 0.5 a 40.5 s
  (`AudioBufferSourceNode` con `loopStart` y `loopEnd`), porque AAC deforma las orillas; con `<audio loop>` se oiría el corte. Vienen muy quedos junto a los toques, así que suben 8 dB (`AMBIENTE`).
- Se calla con la pestaña escondida y mientras el video grande está abierto.

## Páginas de enlace

`/a#<llave>.<nombre>.<figura>` (amistad) y `/u#<llave>.<pase>.<nombre>.<figura>` (burbuja). La escena de noche o de día según la hora de quien mira, y adentro de la
burbuja, quien invita, con su avatar:

- `/u`: **{nombre} te invita a su burbuja.** Gel: **Entrar**. Debajo: *Burbuja es un programa gratis para jugar por internet los juegos de red local (LAN). ¿Todavía no la tienes? Descárgala, ábrela y vuelve a tocar Entrar.*
- `/a`: **{nombre} quiere jugar contigo.** Gel: **Agregar**. Debajo, lo mismo.
- En teléfono y Mac el gel es **Mandármelo a la PC**: comparte o copia el enlace completo, con lo que va después del `#`. Debajo: *Burbuja es un programa para PC, con Windows o Linux, para jugar juntos. Abre este enlace allá.*

Cuando el texto crece, como al avisar que el enlace ya se copió, la escena se acomoda otra vez para que la ola no tape la burbuja; lo mismo en la portada.

Los datos van después del `#`: nunca llegan al servidor. La página comprueba la forma del enlace, limpia el nombre (24 caracteres,
sin controles) y lo escribe como texto. La figura solo vale si es una de las doce; si no viene, porque esa persona usa una foto propia, o es otra cosa, sale la mariposa.
Solo se baja la imagen que se va a ver. Si la escena no se enciende, el avatar va encima de la imagen fija, que trae la burbuja sin nadie (`.quien` en `estilo.css`).
El botón abre `burbuja://…` con todo lo que venía después del `#`. Sin datos válidos: *A este enlace le falta un pedazo. Pide que te lo manden otra vez.*
Sin JavaScript explican que hace falta y llevan a la descarga, en los dos idiomas. Estas páginas llevan `noindex`.

**La tarjeta.** Es lo que se ve en WhatsApp antes de tocar. El idioma lo decide quien manda: la aplicación en español hace enlaces a `/a` y
`/u`, y en inglés a `/en/a` y `/en/u`; la página que se abre sale en el idioma de quien la lee.

| | Imagen | Título | Descripción |
|---|---|---|---|
| `/u` | De noche: cinco amigos en rueda, unidos por hilos de luz, y el lugar que la cierra está vacío. *Faltas **tú**.*, con el «tú» dentro del lugar. | Te invitan a una burbuja | Tócalo para entrar y jugar juegos LAN juntos, por internet. |
| `/` | De día: la burbuja de la portada con el título adentro, y la margarita, la mariposa y el pez en el arco de arriba. *Tus juegos LAN, ahora por internet.* | El de la pestaña | La de buscadores |
| `/a` | De día: la margarita y el pez, cada quien en su burbuja, se tocan con una chispa. *¿Jugamos?* | Te quieren agregar en Burbuja | Tócalo para quedar conectados y encontrarse cuando quieran jugar. |

El nombre de quien invita no puede salir ahí: el servidor nunca lo ve. WhatsApp a veces recorta la imagen al cuadrado de en medio, así que
todo lo que importa va entre los 285 y los 915 px; la marca, abajo a la izquierda, es lo único que se puede perder.

**`/a` y `/u` no llevan `og:url`, a propósito.** Quien ve la etiqueta puede abrir esa dirección en lugar de la del mensaje, y ahí no va lo que sigue del `#`: la invitación
llegaría vacía. Sin la etiqueta, WhatsApp abre el enlace completo. Si una revisión de metadatos dice que falta, no falta. `noindex` no le estorba a la tarjeta: solo habla con los buscadores.

## Ícono

La burbuja con el mar adentro. Son dos dibujos: `public/icono.svg`, y `public/icono-chico.svg` (cielo, agua, reflejo y filo) para menos de
40 px: la pestaña, la marca junto a «burbuja» y los tamaños chicos del `.ico`. Con `npm run imagenes -- iconos` salen de ahí todos los demás,
también los de `crates/app/recursos`. Los que el teléfono recorta (`icono-180.png` y `icono-512-lleno.png`) llevan cielo hasta la orilla.
Para los buscadores van `icono-96.png`, porque Google pide uno de más de 48, y `favicon.ico`, que algunos piden sin leer la página.
Las tarjetas (`src/compartir/`) salen con `npm run imagenes -- compartir`. Al publicar, su nombre lleva una huella del contenido: WhatsApp guarda la que ya bajó, y
con otro nombre pide la nueva.

## Cómo está hecha

- Astro 7.3.8, sitio estático, sin marco de interfaz: módulos chicos de JavaScript y la escena (`pagina/src/escena/`). Código de la página menor a
  90 KB comprimido; la letra, recortada a latín, menor a 90 KB en `woff2`.
- La escena se pausa fuera de vista y en segundo plano; resolución interna con tope y calidad que baja sola si no llega a 50 cuadros.
  Sin WebGL2, con «menos movimiento» o si la gráfica se pierde, también mientras la escena se prepara: imagen fija del mismo cuadro, con su gente, de día arriba y de noche en el cierre. El agua, en
  esos casos, se queda en sus colores y su lienzo se esconde.
- La primera imagen que se ve es un `<img>` real de la portada (AVIF o WebP, menos de 120 KB) con el lienzo encima, que aparece fundido
  cuando ya pintó. Meta: contenido principal visible en menos de 2 s en una conexión normal, sin saltos de diseño.
- Videos cortos H.264 y AV1 de 1770×1140 (se enseñan a 1180×760), 30 cuadros, menos de 1.5 MB cada uno, con su imagen fija, uno por idioma. El trailer es de
  1920×1080 a 60 cuadros con sonido, menos de 20 MB. Una función de Pages (`functions/video/[[ruta]].js`) contesta `206` porque Safari lo exige; usa el
  caché de Cloudflare, que ya sabe cortar pedazos, para no cargar el archivo entero en cada petición. Cada dirección se guarda un día, así que lleva
  la huella de su archivo (`?v=`, `pagina/src/datos/video.js`): uno vuelto a grabar se ve en cuanto se publica.
- Publicación: `wrangler pages deploy dist --project-name burbuja-lan`. Sin complementos de Astro: el mapa del sitio es una ruta propia.
- Descargas desde GitHub Releases con versión fija, tamaño y SHA-256 escritos al compilar (`release.json`).
- CSP sin `unsafe-inline`, sin nada de terceros: ni letras, ni analíticas, ni CDN.
- `cliente/`: `inicio.js` (arranque y botones), `recorrido.js` (momentos, barra y recado), `viva.js` (cuida un lienzo), `fondo.js` (el agua), `resto.js` (los trámites que revientan), `video.js` (ventanas), `cine.js` (video grande),
  `sonido.js` y `suena.js`, `equipo.js` (qué computadora es y «Mandármelo a la PC»), `suelta.js` (páginas de enlace).
- Una pantalla que se toca con el dedo se toma por teléfono hasta que el guion sabe qué equipo es: así los botones no brincan al cargar.
- `escena/lienzo.js`: la escena y el agua compilan sus programas de uno en uno y no le preguntan su tamaño a la página en cada cuadro; así la primera bajada se detiene menos.
- Contraste alto de Windows (`forced-colors`): el mar es el fondo liso de la persona y su lienzo no se enciende, la escena se queda en la portada, los pasos y la noche, y los botones y lo elegido llevan borde o el color de resalte.
- Renglones: la palabrita que empieza una frase no se queda sola al final de un renglón («Si / no, el mismo enlace…») ni un número se separa de lo suyo; lo cuida `textos/index.js`. El último renglón de un párrafo no es de una sola palabra.
- Teclado, foco visible y nunca debajo de la barra, contraste AA medido sobre los píxeles (4.5; 3 en 34 px o más), toques de 44, nada se sale de 320 a 2560 de ancho, cero saltos de diseño, `lang` correcto, `hreflang`, mapa del sitio, imagen para compartir de 1200×630 por idioma.
