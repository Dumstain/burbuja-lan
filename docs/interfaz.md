# Interfaz de Burbuja LAN

Frutiger Aero más que Wii: agua, vidrio, cielo y luz de verdad, con la calma y los botones grandes de un menú de consola. La
imagen vive en **un solo elemento**, la escena. Todo lo demás es porcelana blanca y un acento, el agua. Nada de paneles
translúcidos encima de otros, nada saturado, nada que se mueva sin decir algo.

**La metáfora.** Mi sala es una burbuja de jabón gigante medio flotando en el mar. Mis amigos son burbujas de vidrio con su foto.
Lo que está dentro está en la misma red. El anillo del horizonte se enciende cuando estoy conectado. Es de día o de noche
según el reloj.

Una escena continua, sin páginas: la cámara no salta, las cosas crecen, flotan y se acomodan.

## Colores

| | Día | Noche |
|---|---|---|
| tinta / suave | `#12384f` / `#3f6277` | `#eaf7fd` / `#a9cbdb` |
| porcelana / bruma / línea | `#fbfeff` / `#edf7fb` / `#cbe0ea` | `#0d2a3e` / `#133850` / `#285069` |
| agua / honda / clara | `#1784b4` / `#0c5f86` / `#d5f1fc` | `#67d3f7` / `#a7e7fd` / `#174a66` |
| bien / ojo / mal | `#3a7d22` / `#8a5a05` / `#ad3a24` | `#9be07c` / `#ffd27a` / `#ffa793` |
| rótulo y su niebla | `#12384f` sobre blanco al 55 % | `#f2fbff` sobre `#041424` al 50 % |
| orilla (cuerpo / filo / luz del filo) | `#f8fdff` 95 % / blanco 98 % / `#4ac4f2` 55 % | `#071a2a` 94 % / `#96e6ff` 85 % / `#50dcff` 45 % |

Texto siempre con contraste de 4.5 o más. El color nunca es la única señal.

## Letra

**Commissioner** (OFL), un solo archivo variable, incluida en el ejecutable, con la flama al máximo (`FLAR` 100, `VOLM` 0).
Pesos: normal 400, media 560, fuerte 680. Tamaños: 15, 17, 20, 26 y 40; ninguno más, y nada menor a 15, salvo
un dicho que no cabe (13). Las cifras del número van a 40 con peso 300 y separadas de cuatro en cuatro.

## Piezas

Todas se dibujan con un mismo sombreador de vidrio (rectángulo redondeado por distancia, con cuatro paradas de color, filo
interior, brillo inferior, línea exterior, sombra y resplandor), para que sean nítidas en cualquier densidad.

- **Gel** (la acción principal, una por pantalla): 66 de alto, mínimo 312 de ancho, radio 33, letra 26 `#062f45`. Paradas: 0
  `#f0fcff`, 47 % `#bdecfd`, 51 % `#79d3f6`, 100 % `#a9ebfd`. Filo interior blanco 95 % de 1.5; brillo blanco 55 % desde
  abajo; línea exterior `#1478aa` 32 %; sombra 0/8/20 `#0f6496` 30 %. Encima: +5 % de luz y resplandor `#46c8fa` 75 % de 26.
  Presionado: escala .975. Apagado: `#f4f9fb`→`#dde9ee`, letra `#4f6b79`; de noche `#12384f`→`#0e2c40`, letra `#8fb4c6`, filo
  `#285069`. Versión chica: 50 de alto, letra 20.
- **Gema**: círculo de 56 con icono de trazo 1.9; blanco→`#d9eff8`→`#b9e2f2`, luz `#c9f6ff` desde abajo y reflejo arriba. Con
  texto al lado (20) forma los botones laterales.
- **Blanco**: botón secundario de 48, bruma, letra 17 media en agua honda. En peligro, letra «mal».
- **Campo**: 56 de alto, radio 20, bruma con línea; con foco, línea de 2.5 en agua.
- **Interruptor**: 56×32, vidrio agua cuando está encendido, bruma cuando no; la bolita es una gota.
- **Opciones**: pastilla de 44 con 2 a 4 partes; la elegida se desliza como una burbuja.
- **Hoja**: porcelana **opaca**, 620 de ancho, radio 34, margen 34; nace desde el botón que la abrió, 146 sobre el borde de
  abajo. Título 26 normal; círculo de cerrar de 44 arriba a la derecha. Si no cabe, se desplaza por dentro. Solo una a la
  vez. `Esc` o tocar fuera la cierra.
- **Renglón**: 68 de alto, cara redonda de 52, nombre 20, detalle 15 y una acción a la derecha. Entre las cápsulas el detalle ocupa hasta dos
  renglones; lo que ni así cabe se lee completo al pasar encima. Si habla de un juego que está en esta PC lleva su portada en redondo, y entre las
  cápsulas metida en una cápsula de vidrio; el icono de línea es para lo que no tiene imagen.
- **Tarjeta de visita**: 300 de ancho, radio 28, cuelga de la burbuja de quien toca o invita, con dos botones.
- **Rótulo**: nombre bajo cada burbuja (17 media) y detalle (15), sobre una niebla suave que lo hace legible en cualquier fondo. Si no cabe
  debajo, suelta el detalle o se pasa a un lado; el detalle que pide hacer algo no se suelta mientras quepa a un lado. La palomita de quien está
  listo cuenta como parte de su burbuja, y detrás de cada rótulo el hilo de luz queda al 22 %: deja leer y se
  ve que sigue. A 4 puntos ya va entero.
- **Dicho**: globo de porcelana con lo que alguien dijo, de hasta 320 de ancho y 7 renglones. Si no cabe, la letra baja
  de 17 a 15 y luego a 13, y al último el globo llega a 440: las 200 letras caben aunque sean todas mayúsculas. Sale de su burbuja, dura 6 s
  más 1 s por cada 25 letras después de 60, y revienta. En la sala lo mío sale por abajo, y si no cabe se mete en mi burbuja: no toca ni la
  pastilla del juego ni lo de la orilla; lo de los demás no toca el techo. Mientras escribo, y mientras se lee, mi nombre se esconde.
- **Aviso**: pastilla arriba al centro, 4 s; los de error se quedan 7 s. Cuentan desde que se ven: el que llega con la ventana guardada espera.
  Con una hoja abierta van abajo, entre la hoja y la orilla de la ventana, y no tapan su título. El que ya estaba al
  abrirse o cerrarse la hoja se va de su lado y entra en el otro: nunca cruza la ventana.
- **Aviso que espera respuesta**: la misma pastilla con un botón de texto y una equis a la derecha, centrada sobre el agua justo arriba del
  botón principal, a 8 de la ola. Uno a la vez, en este orden: Escudo, falta la cápsula, restos, conexión oculta, actualizar. Solo sale sin hoja abierta, sin
  tarjeta de alguien que llama y sin estar yo diciendo algo; si aparece una de esas cosas se guarda, y vuelve cuando se va. La pastilla del juego
  sube un poco para dejarle lugar y, en una ventana chica, se va mientras tanto. En la casa, quienes duermen también suben lo justo para que no
  los tape.
- **Orilla**: loma blanca abajo, de 128 de alto, más alta en el centro, con un filo de luz. Tiene siempre **tres sitios
  fijos**: izquierda, centro y derecha.
- **Techo**: a la izquierda la marca (la burbuja del ícono, de 20, con un dibujo para cada escala de la pantalla; «burbuja» en 20 y enseguida «lan», más
  ligera y en agua honda, sobre su niebla; las dos palabras salen de `comun::NOMBRE`), al centro la frase de estado (17), a la derecha
  minimizar, agrandar y cerrar en círculos de 36. Todo el techo arrastra la ventana.

Ventana de 1180×760, mínima 900×600, sin bordes del sistema y con esquinas redondeadas.

## Escena

El dibujo de referencia es `web/escena.js` y `web/escena-luz.js`: se porta tal cual, con los mismos números, salvo tres cosas:
la foto de quien duerme no se transparenta, solo pierde color y luz (lo transparente es el vidrio); sobre una foto, el reflejo del vidrio va más
tenue para no tapar la cara; y el hilo se atenúa detrás de los nombres.
Unidades de tangente (alto visible ±.364), `prof` es la distancia.

**Casa.** Yo en (0, .03), radio .120, prof 8. Amigos despiertos, en este orden de sitios: (−.235, .085 r.062 p10), (.240, .055
r.062 p10), (−.150, .225 r.050 p11), (.165, .215 r.050 p11), (−.345, −.005 r.050 p11), (.345, −.010 r.050 p11), (−.345, .165 r.044
p12), (.360, .170 r.044 p12). Cada persona conserva su sitio mientras está despierta. Dormidos, como boyas en el agua, con la
foto apagada: (−.205, −.128 r.033 p13), (.195, −.124 r.030 p14), (−.300, −.135 r.028 p15), (.290, −.135 r.028 p15), (−.100, −.145
r.026 p16), (.095, −.145 r.026 p16). La burbuja «+» ocupa el siguiente sitio libre con radio .036. Si hay más gente que
sitios, el rótulo de «+» dice «y 6 más» y abre la lista.
Un amigo **anfitrión** lleva una membrana chica alrededor. Quien **invita** o **pide agregarme** se acerca (radio ×1.25), su aro se
enciende en agua y le cuelga su tarjeta.

**Sala.** La burbuja grande tiene centro (0, .020) y radio .292. Yo en (0, −.025) r.078 p7.6. Los demás en el arco de arriba, de 200°
a −20°, r.055 p8; la distancia al centro dice el ping: .135 a 10 ms o menos, .205 a 150 ms o más. Más de 7: dos arcos.
Los hilos de luz salen de mí a cada quien y brillan con el tráfico; por un faro, el hilo va en ámbar `#ffce7a`; por el
anfitrión, pasa por él. De día el hilo directo es de agua honda para que se lea sobre el cielo: núcleo `#0b76ab` al 92 %, velo
`#38bdf0` al 40 %, ancho de .0085 y cuentas blancas que viajan con el tráfico. De noche, luz clara como en la referencia. Quien se perdió queda gris y al filo. Fuera quedan los amigos despiertos que no han entrado, en
x ±.40. La «+» está dentro, pegada a la membrana, arriba a la derecha.
Quien **toca** la membrana la hace ondular desde su lado. Abrir la burbuja: crece desde mí con el resorte de `escena.js`,
salpica el agua y el anillo se enciende. Cerrar o reventar: la membrana se rompe en gotas que caen al mar.
**Arrastrar** a un amigo hasta adentro lo invita; si se suelta fuera, vuelve a su sitio.

**La cápsula** del juego va dentro de la burbuja, abajo de mí, en (0, −.165): pastilla de vidrio de 56 con el icono y el nombre.

## Pantallas

**Nacimiento** (primera vez). Solo el mar y mi burbuja vacía, que se llena con lo que elijo. «¿Cómo te llaman tus amigos?», campo y, en un solo renglón
centrado, los doce avatares y una burbuja más con la cámara, que es «Usar una foto» (lo dice al pasar encima). Miden 46 en la ventana más chica y crecen hasta
64. Al pasar encima de uno, mi burbuja lo enseña; si no se toca, regresa al elegido. Gel: «Empezar». Por debajo de 700 puntos de alto mi burbuja sube y se
encoge un poco para no tocar el campo. En las pantallas donde no cabe ni la ventana mínima, que mide 600, se encoge más, con el campo apoyado en su orilla.
Debajo de unos 558 la tarjeta del menú Inicio va sin su explicación, y si ni así deja libre la pregunta (debajo de unos 477), la pregunta va a su izquierda y
en 26, para no tapar nada.

**Avatares.** Doce, en este orden: gota, margarita, pez, mariposa, hoja, globo, planeta, catarina, tortuga, medusa, nube y rana. De fábrica, la gota. Son
fotos cuadradas de 512 con su propio fondo; en los renglones y para elegir se usa una copia de 128. En «Tú» van en dos renglones de seis, de 68 (56 en la
ventana más baja, para que debajo se asome el primer ajuste), y debajo «Usar una foto». El elegido lleva un aro de agua pegado. Con el teclado son un solo grupo de opciones: las flechas van de uno a otro y lo eligen, y el tabulador sale del grupo.

**Casa.** Izquierda: gema con mi foto, «Tú». Centro: gel «Abrir mi burbuja». Derecha: «Juegos» con gema de mando. Tocar a un amigo
despierto abre su hoja (Invitar o Pedir entrar, Quitar amigo).

**Sala.** Izquierda: gema de puerta, «Salir». Derecha: «Escudo» con gema de escudo y el punto encendido. Centro, según el caso:

| Quién | Situación | Gel |
|---|---|---|
| Anfitrión | sin juego | Elegir juego |
| Anfitrión | con juego | Jugar Cometa · debajo, en 15: «2 de 3 listos» |
| Invitado | sin juego | Esperando el juego (apagado) |
| Invitado | con juego, sé dónde está | Estoy listo ⇄ Listo |
| Invitado | con juego, no sé dónde está | ¿Dónde está Cometa? |
| Invitado | el anfitrión ya empezó | Abrir Cometa (late despacio) |
| Invitado | el anfitrión ya empezó y mi cápsula entra directo | Entrar a la partida (late despacio) · debajo, en 15: «Cuando Marisol ya la haya creado» |
| Todos | mi juego se está abriendo | Abriendo… (apagado) |
| Todos | tengo mi juego abierto | Jugando Cometa (apagado) |
| Todos | sin tarjeta de red | Activar la red |

El juego se nota abierto venga de donde venga: Burbuja, Steam o un acceso directo. Si lo abre el anfitrión, la partida se anuncia sola, igual que con «Jugar»;
al cerrarlo, todo vuelve. Un invitado que se adelanta ve «Jugando Cometa» aunque nadie haya dicho «a jugar», y para los demás cuenta como listo.

Si el anfitrión no ha elegido juego y abre uno de los suyos, ese es el de la sala. No pasa con lo que ya corría cuando abrió la burbuja, ni cambia el que ya
esté puesto. Si lo quita sin cerrarlo, se queda quitado hasta que lo cierre y lo abra otra vez. De lo que abra un invitado, mientras no sea el juego de la sala,
nadie se entera.

Si el nombre del juego no cabe en el gel se queda sin él («Jugar», «Abrir», «¿Dónde está?»); el lector de pantalla lo dice entero.

`Enter`, o tocarme a mí, abre un campo sobre la orilla para decir algo. A su izquierda va mi foto, que abre «Tú»: en la sala no hay otra cosa
fija para llegar ahí. Mientras se está entrando el campo no se abre, porque nadie oiría. Si algo no se pudo decir, vuelve al campo.

**A quién le falta la red.** Quien no tiene tarjeta lo lleva dicho junto a su nombre. Si es uno solo, la frase de arriba lo nombra, y su hoja dice qué
pedirle. Mientras alguien más siga jugando, la frase dice quién falta: primero quien se perdió («Se perdió Diego. Volviendo…»), luego a quien le falta
la red y luego quien apenas llega. «Los juegos todavía no se ven entre sí» es solo para cuando nadie se ve. Sin internet, la frase de arriba dice eso antes que nada.

**El respiro.** Lo que acaba de salir o de moverse tarda .6 s en aceptar un toque, contados desde que se ve; mientras, se nota apagado. Vale para el
botón que dice que sí en toda pregunta, para el aviso que espera respuesta (el siguiente sale donde estaba el que se contestó) y para las listas donde
lo que se toca se va y lo de abajo sube a su lugar: cápsulas, solicitudes enviadas y puertos del Escudo. Así un doble clic quita una cosa y no dos.
También para los dos botones de la tarjeta de quien llama, que se cuenta otra vez si se muda o si la tapó una hoja: puede salir justo donde estaba lo que
se acaba de tocar. Y para una hoja que releva a otra: su contenido, su «Cerrar» y el toque afuera esperan lo mismo, sin verse apagados porque nadie alcanza a
leer antes. Con el teclado el foco se queda en su lugar, y `Enter` sostenido tampoco pasa a la que sigue.

**Pasar a otra burbuja.** Aceptar una invitación, pedir entrar o pegar un enlace estando en una burbuja pregunta antes, y dice si voy a salir de ella o
si la mía se cierra. Volver a la misma no pregunta. Una petición de fuera (un enlace, quitar Burbuja, una versión nueva), o la hoja de algo que se pidió
antes y tardó (mirar una cápsula, un acceso directo), espera a que se conteste la que esté abierta. Si se pidió dos veces por el mismo
archivo, se pregunta una. Los archivos que se sueltan hacen fila igual: uno a la vez, en su orden, y ninguno se mira hasta que se pueda preguntar por él.

**Cerrar mi burbuja con gente adentro.** «Salir» pregunta antes, en la misma hoja chica y con el mismo respiro: dice quiénes se van a quedar sin
burbuja (hasta tres por su nombre; si son más, «Marisol, Diego y 2 más») y ofrece «Cerrar mi burbuja» y «Quedarme». Sin nadie adentro, o de
invitado, se sale de un toque. Si todos se van con la pregunta abierta, se quita sola.

**Lo que se copia para mandarlo** es un mensaje con el enlace, no el enlace solo: «Entra a mi burbuja para jugar: https://…» o «Agrégame en Burbuja:
https://…», en el idioma que se está viendo. Al pegarlo completo, con lo que agregue el mensajero, se encuentra el enlace: aunque
venga pegado a otra palabra, entre asteriscos o guiones bajos, con caracteres que no se ven, en mayúsculas, sin «https://» o después de otro roto.

**Instalar una cápsula que ya tengo.** Si tiene el mismo identificador que una instalada y no es la misma, la hoja dice a cuál le quita el lugar, con su
versión y su autor. Si es igual archivo por archivo, dice «Ya la tienes» y no la ofrece.

**Cómo jugar** termina con un botón a la hoja de Juegos: «Cambiar de juego» para el anfitrión y «No es este programa» para el invitado que ya dijo
cuál es el suyo.

**El programa de una cápsula.** El selector enseña los archivos que la cápsula busca por su nombre, no los juegos; con la pregunta abierta se puede
soltar cualquier archivo.

**Falta la cápsula.** Si el anfitrión tiene una cápsula que haría entrar directo y aquí no está instalada, sale una vez por sala y por cápsula un
aviso con acción que abre «Cómo jugar», donde el primer renglón dice a quién pedírsela.

**Cuando el anfitrión se cae.** Su burbuja queda gris y al filo, con «Sin conexión»; la membrana se tiñe de ámbar y la frase de arriba dice que está
volviendo. Nada cubre la sala, y mientras tanto el botón del centro no late.

**Enlace que llega de fuera** (alguien tocó un enlace en el navegador): nunca hace nada solo. Sale una hoja chica que pregunta y que dice de quién es: el nombre si es de
mis amigos; si no, su número, y si no se pudo calcular, solo que no es de mis amigos. Si ya estoy en una burbuja, dice que voy a salir de ella o que la mía se cierra. Otro enlace espera a que conteste el primero.

**Quién es quién.** Los nombres se repiten y se imitan; el número de 16 cifras no. La tarjeta de una solicitud lo enseña siempre bajo el
nombre, y la hoja de una persona también, con su botón de copiar. Si dos personas a la vista se llaman igual, el detalle de las dos es
su número completo, de cuatro en cuatro.

**Quien no ha dicho su nombre** se llama como su número, de cuatro en cuatro, en todas partes; si todavía no se sabe, «Alguien» (a media frase, con
minúscula). Nunca letras de su llave.

**Acceso directo con argumentos.** Si el juego que se agrega viene de un acceso directo que trae instrucciones propias, sale una hoja
chica con la línea exacta en un recuadro, y no se guarda nada hasta decir que sí.

**Conexión: Rápida u Oculta.** Una elección, no un interruptor: «Ocultar mi IP» anunciaba el beneficio y callaba el costo, y cualquiera lo encendía. El costo va en
el nombre mismo, «Oculta, más lenta», para leerlo antes de elegir; debajo, lo que significa la elegida, y si es Oculta, en color de aviso. De fábrica, Rápida. Con una burbuja
abierta vale desde la siguiente, y se dice en los dos sentidos. Mientras se va oculto, la frase de arriba lo recuerda, y la hoja de cada persona dice por qué se
va por un faro: por mi conexión, por la suya, por las dos o porque no hubo camino directo. Quien ya iba oculto desde la 0.1.0, que no lo decía, ve una sola vez en la casa
un aviso con acción para pasar a Rápida; cerrarlo es «ya lo sé».

**Faro, no puente.** Lo que se lee en la pantalla, la página y el README dice siempre **faro** (en inglés, *lighthouse*), y lo explica la primera vez. El código, el protocolo y las
guías técnicas dicen puente, que es lo mismo.

**Instalar y actualizar.** Mientras Burbuja no esté en el menú Inicio, la hoja «Tú» lo ofrece. Si la copia instalada es más vieja que la que se abrió, en la casa sale un
aviso con acción. «Licencias» abre la lista que viene dentro del programa.

**Una versión nueva publicada.** En la casa sale un aviso con acción: «Actualizar». Al tocarlo, el mismo aviso va diciendo cuánto falta, de cinco en cinco, y su equis lo
cancela. Al terminar se abre la nueva, y esta le deja el lugar sin volver a preguntar; antes espera a que no haya una hoja abierta, alguien llamando ni un juego en
marcha. Si mientras tanto se abrió una burbuja, se pregunta como abajo, con «La versión nueva ya está lista.», porque se perdería. Si algo falla, el aviso ofrece abrir la
página. Cerrar el aviso, cancelar o decir que no lo guarda un día, o hasta la siguiente versión. En Linux, y si Burbuja no está en el menú Inicio, «Actualizar» abre
la página en la descarga: ahí el archivo es de la persona o del administrador. En «Tú», «Avisarme de versiones nuevas» viene encendido; apagado no se pregunta nada a
nadie, y lo que ya se estaba bajando termina.

**Abrir una versión más nueva con otra abierta.** La nueva espera sin ventana. La que está abierta pregunta si se pasa a ella y, con una burbuja abierta, dice qué se
pierde. Si se acepta, se cierra; la nueva sigue sola y pone al día la copia instalada. Cerrar la pregunta de cualquier forma es que no, y la nueva termina; cerrar la
ventana de Burbuja, en cambio, es dejarle el lugar. Con esta pregunta puesta, tocar el techo no cierra la hoja.

**Un juego que ya estaba abierto.** Si un programa mío que ya corría cuando entré habla con la sala, o la sala con él, y el Escudo lo calla, sale una vez un aviso con acción para
dejarlo pasar. Solo mientras el juego de la sala no esté abierto, de uno en uno, y no se repite para ese programa si la persona lo cierra.

**Restos.** Si un corte dejó puesta la regla del firewall, en la casa sale un aviso con acción para quitarla.

**Quitar Burbuja.** La hoja dice qué se va y qué se queda, con un interruptor apagado para borrar también el perfil. Al encenderlo cambia la
explicación y aparece la advertencia. Si quedó algo que solo un administrador puede quitar, dice antes que Windows va a pedir permiso; diga lo que
diga la persona, lo demás se quita. «Quitar» va a la derecha y «Ahora no» a la
izquierda: así lo que no tiene vuelta atrás no sale debajo del puntero que abrió la pregunta. Igual al borrar el perfil. Con una burbuja abierta, primero se sale de ella. «Desinstalar», en Aplicaciones instaladas de Windows, solo
abre esta misma hoja: si Burbuja ya estaba abierta, en ella y al frente; si otra pregunta espera respuesta, después de esa.

**Borrar el perfil.** Si Burbuja no está instalada ni quedó nada que solo un administrador pueda quitar, en el lugar de «Quitar Burbuja» va «Borrar mi perfil y mis amigos», con su propia pregunta.

**Quitar a un amigo.** «Quitar amigo», en su hoja, pregunta en otra, con el mismo respiro y los mismos lados: «Ahora no» a la izquierda y «Quitar» a la
derecha. Sacar a alguien de la sala, y quitar un juego, se hace de un toque.

**Quitar una cápsula.** Sin su archivo no hay regreso: el basurero de la lista abre la misma pregunta. Al terminar, se diga lo que se diga y también con
`Esc` o tocando fuera, se regresa a la lista donde estaba; el foco vuelve al basurero o, si se quitó, al de la cápsula que queda en su lugar. El segundo
toque de un doble clic no contesta nada, ni siquiera que no.

**Portada sin imagen.** Un pedazo del mundo visto por dentro de la burbuja grande: cielo, agua con el camino del sol, tres burbujas y el canto del
vidrio; de noche, el mismo con aurora y estrellas. Encima, la primera letra del nombre en blanco, o el icono del programa si lo tiene. El color sale
del nombre: azul cielo, turquesa, agua honda o verde hoja y, solo de noche, violeta de aurora. Se reparten entre todos
los juegos puestos por nombre, sin repetir ninguno entre tres seguidos: cada uno conserva el suyo al buscar, después de jugarlo y en su hoja.

**Agregar.** Las solicitudes enviadas van de la más nueva a la más vieja, y al mandar una la hoja se desplaza hasta ella. Pedir otra
vez una que sigue pendiente la vuelve la más nueva.

**Lo que dice el servidor** va al final de «Cómo jugar», en su propio renglón y con su cuadro debajo; al abrirlo la hoja baja hasta él.

**Escudo.** Los juegos llevan su portada, o el mando si no tienen, y los demás programas una ventana; lo cerrado sin portada, un candado. La puerta es solo para «Salir». En lo cerrado van
primero los que ya corrían al entrar, con su explicación debajo.

**Hojas**: Agregar a un amigo · Invitar · Persona · Juegos (con pestaña Cápsulas) · Instalar cápsula · Cómo jugar · Escudo · Tú · Antes
de tu primera burbuja · Entrar a otra burbuja · Cerrar mi burbuja · Versión nueva · Quitar a un amigo · Quitar una cápsula · Quitar Burbuja · Borrar el perfil.

## Textos

Frases cortas, de tú, sin tecnicismos, sin signos de admiración. Español e inglés; el idioma sale del sistema. El inglés lleva su apóstrofo (’) y sus
comillas (“ ”), no los de la máquina de escribir.

| Dónde | Español | Inglés |
|---|---|---|
| nacer | ¿Cómo te llaman tus amigos? · Tu nombre · Usar una foto · Empezar | What do your friends call you? · Your name · Use a photo · Start |
| nacer, Windows | Dejar Burbuja en el menú Inicio · Se copia a tus programas y los enlaces de tus amigos la abren. Puedes borrar el archivo que descargaste. | Keep Burbuja in the Start menu · It’s copied to your programs, and your friends’ links will open it. You can delete the file you downloaded. |
| al apagar la PC | Guardando lo último | Saving your latest changes |
| orilla casa | Tú · Abrir mi burbuja · Juegos | You · Open my bubble · Games |
| frase | Conectando… | Connecting… |
| frase | No hay internet. Revisa tu conexión. | No internet. Check your connection. |
| frase, sin amigos | Agrega a un amigo o abre tu burbuja. | Add a friend or open your bubble. |
| frase, nadie | Nadie más tiene Burbuja abierta. | Nobody else has Burbuja open. |
| frase | {nombre} está aquí. · {n} amigos están aquí. | {nombre} is here. · {n} friends are here. |
| frase | {nombre} tiene su burbuja abierta. | {nombre}’s bubble is open. |
| detalle | En su burbuja · Jugando {juego} · Durmiendo · Le falta activar la red | In their bubble · Playing {juego} · Asleep · Network not on yet |
| sin nombre ni número | Alguien | Someone |
| visita | {nombre} quiere agregarte · Aceptar · Ahora no | {nombre} wants to add you · Accept · Not now |
| visita, nombre repetido | Ya tienes a otra persona con ese nombre. | You already have someone with that name. |
| visita | {nombre} te invita a su burbuja · Entrar · Ahora no | {nombre} invites you to their bubble · Join · Not now |
| visita | {nombre} quiere entrar · Dejar pasar · Ahora no | {nombre} wants to come in · Let in · Not now |
| agregar | Agregar a un amigo · Tu número · Copiar número · Copiar enlace · Su número o su enlace · Agregar | Add a friend · Your number · Copy number · Copy link · Their number or link · Add |
| agregar, pasos | Buscando de quién es… · Se lo diremos cuando abra Burbuja. · Ya lo tiene en su pantalla. · Nadie ha usado ese número hace poco. Pídele que abra Burbuja. · Alguien está estorbando ese número. Pídele su enlace. | Looking it up… · We’ll tell them when they open Burbuja. · It’s on their screen. · Nobody has used that number lately. Ask them to open Burbuja. · Someone is interfering with that number. Ask for their link. |
| primera vez | Antes de tu primera burbuja | Before your first bubble |
| primera vez, 1 | **Solo con gente de confianza.** Las computadoras se conectan directo: por eso es rápido. Tu dirección de internet (IP) no es pública y Burbuja no la enseña, pero quienes entran contigo podrían averiguarla. Lo delicado de tu PC queda cerrado. | **Only with people you trust.** Computers connect directly: that’s why it’s fast. Your internet address (IP) isn’t public and Burbuja never shows it, but the people in your bubble could find it out. The sensitive parts of your PC stay closed. |
| primera vez, 2 | **Windows te va a pedir permiso.** Es para crear la tarjeta de red de la sala y dejarla pasar por el firewall. Las dos cosas se van al salir. Di que Sí. | **Windows will ask for permission.** It’s to create the room’s network adapter and let it through the firewall. Both go away when you leave. Choose Yes. |
| primera vez, Linux | **Te va a pedir tu contraseña.** Es para crear la tarjeta de red de la sala y dejarla pasar por el firewall. Las dos cosas se van al salir. | **You’ll be asked for your password.** It’s to create the room’s network adapter and let it through the firewall. Both go away when you leave. |
| primera vez, botón | Entendido | Got it |
| enlace de fuera, burbuja | ¿Entrar a esta burbuja? · Quienes están adentro podrían averiguar tu dirección de internet. Entra solo si conoces a quien te mandó el enlace. · Entrar · Ahora no | Join this bubble? · The people inside could find out your internet address. Join only if you know who sent you the link. · Join · Not now |
| enlace de fuera, de quién | De {nombre}, de tus amigos. · No es de tus amigos. Su número: {numero} · No es de tus amigos. · Vas a salir de la burbuja en la que estás. · Se va a cerrar tu burbuja. | From {nombre}, one of your friends. · Not one of your friends. Their number: {numero} · Not one of your friends. · You’ll leave the bubble you’re in. · Your bubble will close. |
| enlace de fuera, amistad | ¿Agregar a esta persona? · Le va a llegar tu nombre y podrá invitarte a su burbuja. · Agregar · Ahora no | Add this person? · They’ll get your name and can invite you to their bubble. · Add · Not now |
| acerca | Versión {v} · Código en GitHub · Licencias | Version {v} · Code on GitHub · Licenses |
| fases | Inflando tu burbuja… · Windows te está pidiendo permiso. Di que Sí. · Escribe tu contraseña para crear la red. · Tocaste la burbuja de {nombre}. Esperando… · Entrando a la burbuja de {nombre}… | Inflating your bubble… · Windows is asking for permission. Choose Yes. · Type your password to create the network. · You knocked on {nombre}’s bubble. Waiting… · Entering {nombre}’s bubble… |
| fases | Tu burbuja está lista. Invita a alguien. · Están en la misma red. · Los juegos todavía no se ven entre sí. · Se perdió {nombre}. Volviendo… · Se perdieron {n}. Volviendo… · Se cortó la conexión. Volviendo… | Your bubble is ready. Invite someone. · You’re all on the same network. · Games can’t see each other yet. · Lost {nombre}. Reconnecting… · Lost {n} people. Reconnecting… · Connection lost. Getting back… |
| fases, con mi conexión oculta | Están en la misma red. Tu conexión está oculta y va más lenta. | You share a network. Your connection is hidden, so it’s slower. |
| fases, a uno le falta | A {nombre} le falta activar la red. | Waiting for {nombre} to turn on the network. |
| orilla sala | Salir · Escudo · Elegir juego · Jugar {juego} · Esperando a {nombre}… · Esperando el juego · Estoy listo · Listo · ¿Dónde está {juego}? · Abrir {juego} · Abriendo… · Jugar · Abrir · ¿Dónde está? · Activar la red · {a} de {b} listos | Leave · Shield · Choose a game · Play {juego} · Waiting for {nombre}… · Waiting for the game · I’m ready · Ready · Where is {juego}? · Open {juego} · Opening… · Play · Open · Where is it? · Turn on the network · {a} of {b} ready |
| orilla sala, entrar directo | Entrar a la partida · Cuando {anfitrion} ya la haya creado | Join the match · Once {anfitrion} has created it |
| falta la cápsula, aviso | Te falta la cápsula {nombre}: el juego se abre sin conectarte. · Ver los pasos | You don’t have the {nombre} capsule: the game opens without connecting you. · See the steps |
| falta la cápsula, cómo jugar | Con la cápsula {nombre} entrarías directo. Pídesela a {anfitrion}. | With the {nombre} capsule you’d go straight in. Ask {anfitrion} for it. |
| mensaje, invitación | Entra a mi burbuja para jugar: {enlace} | Join my bubble to play: {enlace} |
| mensaje, amistad | Agrégame en Burbuja: {enlace} | Add me on Burbuja: {enlace} |
| cerrar mi burbuja | ¿Cerrar tu burbuja? · {nombre} se va a quedar sin burbuja. · Se van a quedar sin burbuja: {nombres}. · Cerrar mi burbuja · Quedarme | Close your bubble? · {nombre} will be left without a bubble. · They will be left without a bubble: {nombres}. · Close my bubble · Stay |
| invitar | Invitar · Copiar invitación · Quien tenga este enlace entra sin tocar, mientras tu burbuja siga abierta. · Cambiar enlace · Invitado | Invite · Copy invite · Anyone with this link gets in without knocking while your bubble is open. · Change link · Invited |
| persona | Directo, {ms} ms · Por un faro, {ms} ms · A través de {nombre}, {ms} ms · Sin conexión · Su dirección aquí · Su número · Copiar · Agregar como amigo · Sacar de la burbuja · Invitar a mi burbuja · Pedir entrar · Quitar amigo | Direct, {ms} ms · Through a lighthouse, {ms} ms · Through {nombre}, {ms} ms · Not connected · Their address here · Their number · Copy · Add as friend · Remove from bubble · Invite to my bubble · Ask to join · Remove friend |
| persona, por qué va por un faro | Porque en esta burbuja tu conexión está en Oculta. · Porque su conexión está en Oculta. · Porque tu conexión y la suya están en Oculta. · No se pudo ir directo: suele ser por un módem. | Because your connection is on Hidden in this bubble. · Because their connection is on Hidden. · Because your connection and theirs are on Hidden. · No direct path: it’s usually a router. |
| quitar a un amigo | ¿Quitar a {nombre} de tus amigos? · No se le avisa. Para volver a ser amigos tendrás que agregar su número otra vez. | Remove {nombre} from your friends? · They won’t be told. To be friends again, you’ll have to add their number again. |
| persona, sin la red | Pídele que toque Activar la red. | Ask them to choose Turn on the network. |
| juegos | Tus juegos · Cápsulas · Agregar un juego · Buscar · No encontré juegos instalados. Agrega uno y elige su programa. | Your games · Capsules · Add a game · Search · No installed games found. Add one by choosing its program. |
| acceso directo | Este acceso directo trae instrucciones · Abre el juego con esto de más. Agrégalo solo si sabes quién lo hizo. | This shortcut brings its own options · It opens the game with these extras. Add it only if you know who made it. |
| archivo suelto | Ese archivo no es un juego, una cápsula ni una foto. | That file isn’t a game, a capsule or a picture. |
| cápsulas | Las hace la comunidad y le enseñan a Burbuja a jugar un juego. Casi ningún juego con LAN las necesita. · Instalar una cápsula · Suelta aquí un archivo .burbuja · Usar en mi burbuja · Quitar | Made by the community, they teach Burbuja how to play a game. Most LAN games don’t need one. · Install a capsule · Drop a .burbuja file here · Use in my bubble · Remove |
| quitar una cápsula | ¿Quitar {nombre}? · Para volver a usarla necesitarás su archivo. | Remove {nombre}? · You’ll need its file to use it again. |
| instalar | ¿Instalar {nombre}? · Hecha por {autor}, versión {v} · Solo trae instrucciones. No corre nada. · Enciende un servidor encerrado en tu PC: no puede leer tus archivos ni salir a internet. · Va a abrir {programa}, que tú eliges, con los mismos permisos que tú. · Lo abre así: · La sala podrá llegar a estos puertos de tu PC: {puertos}. · Abre el juego así: · Instalar | Install {nombre}? · Made by {autor}, version {v} · It only brings instructions. Nothing runs. · It starts a sealed server on your PC: it can’t read your files or reach the internet. · It will open {programa}, which you choose, with the same permissions as you. · It opens it like this: · The room will be able to reach these ports on your PC: {puertos}. · Opens the game like this: · Install |
| instalar, ya hay una | Reemplaza a la que ya tienes: {nombre} {v}, de {autor}. · Ya la tienes. | Replaces the one you have: {nombre} {v}, by {autor}. · You already have it. |
| programa de cápsula | ¿Encender {programa}? · Se va a correr exactamente esto: · Va a tener los mismos permisos que tú. Se cierra al salir de la burbuja. · Encender · Elegir otro archivo | Start {programa}? · This is exactly what will run: · It will have the same permissions as you. It closes when you leave the bubble. · Start · Choose another file |
| cómo jugar | Cómo jugar {juego} · Servidor encendiendo… · Servidor listo · El servidor se cayó · Volver a encender · Lo que dice el servidor · Quitar de la burbuja · Cambiar de juego · No es este programa | How to play {juego} · Server starting… · Server ready · The server crashed · Start again · What the server says · Take out of the bubble · Change the game · That’s not the right program |
| escudo | Desde esta burbuja solo se puede llegar a: · Nada de tu PC está a la vista. · Siempre cerrado: archivos compartidos, escritorio remoto y servicios del sistema. · Siguen cerrados: {programas} · Lo de arriba ya estaba abierto cuando entraste: sigue cerrado hasta que tú lo abras. · 1 intento detenido · {n} intentos detenidos · Probar la red · Te oyeron: {nombres} · Nadie te oyó. Revisa que los demás tengan la red activada. · El Firewall de Windows bloquea {programa}: los demás no van a ver tu partida. | From this bubble, people can only reach: · Nothing on your PC is in sight. · Always closed: shared files, remote desktop and system services. · Still closed: {programas} · What’s above was already open when you came in: it stays closed until you open it. · 1 attempt stopped · {n} attempts stopped · Test the network · They heard you: {nombres} · Nobody heard you. Check that the others turned on the network. · Windows Firewall is blocking {programa}: the others won’t see your match. |
| escudo, aviso | La sala no ve {programa}, que ya tenías abierto. ¿Es el juego? · Dejarlo pasar | The room can’t see {programa}, which you already had open. Is it the game? · Let it through |
| tú, qué es cada conexión | Directa entre ustedes siempre que se puede. Tu dirección de internet (IP) no es pública: solo quienes estén en tu burbuja podrían averiguarla. · Todo da la vuelta por un faro, una computadora de internet: en la burbuja nadie ve tu dirección (IP), pero los juegos rápidos se sienten mal. | Direct between you whenever possible. Your internet address (IP) isn’t public: only the people in your bubble could find it out. · Everything takes a detour through a lighthouse, a computer on the internet: nobody in the bubble sees your address (IP), but fast games won’t play well. |
| tú, cambiarla con una burbuja abierta: a Oculta · a Rápida | Vale desde tu próxima burbuja: quienes están aquí ya pueden ver tu conexión. · Vale desde tu próxima burbuja: en esta tu conexión sigue oculta. | It applies from your next bubble: the people here can already see your connection. · It applies from your next bubble: in this one your connection stays hidden. |
| conexión oculta, aviso | Tu conexión está oculta, y por eso va más lenta. · Pasar a rápida | Your connection is hidden, and that makes it slower. · Switch to fast |
| actualizar | Esta Burbuja es más nueva que la de tu menú Inicio. · Actualizarla | This Burbuja is newer than the one in your Start menu. · Update it |
| versión nueva | **Abriste una versión más nueva.** ¿Cerrar esta y pasar a ella? · Cerrar y pasar · Ahora no | **You opened a newer version.** Close this one and switch to it? · Close and switch · Not now |
| versión publicada | Hay una versión nueva de Burbuja. · Actualizar · Bajando… {n} % · Abriendo la versión nueva… · No se pudo actualizar. · Abrir la página · La versión nueva ya está lista. | There’s a new version of Burbuja. · Update · Downloading… {n}% · Opening the new version… · Couldn’t update. · Open the website · The new version is ready. |
| tú, versiones | Avisarme de versiones nuevas · Una vez al día, Burbuja le pregunta a GitHub si hay una. | Tell me about new versions · Once a day, Burbuja asks GitHub if there is one. |
| tú | Tu nombre · Sonidos · Mar de fondo · Luz · Auto · Día · Noche · Idioma · Conexión · Rápida · Oculta, más lenta · Avisarme de versiones nuevas · Más ajustes · Calidad de imagen · Alta · Media · Baja · Faro propio · Puerto fijo · Quitar Burbuja de esta PC | Your name · Sounds · Sea in the background · Light · Auto · Day · Night · Language · Connection · Fast · Hidden, slower · Tell me about new versions · More settings · Image quality · High · Medium · Low · Your own lighthouse · Fixed port · Remove Burbuja from this PC |
| quitar | Se va de tus programas y del menú Inicio. Tu perfil y tus amigos se quedan guardados por si vuelves. · Borrar también mi perfil y mis amigos · No se puede deshacer: si vuelves, tendrás otro número. | It leaves your programs and the Start menu. Your profile and friends stay saved in case you come back. · Also delete my profile and friends · This can’t be undone: if you come back, you’ll have a different number. |
| quitar, con el perfil | Se va de tus programas y del menú Inicio, junto con tu perfil y tus amigos. | It leaves your programs and the Start menu, along with your profile and friends. |
| quitar, sin copia instalada | Se quita lo que Burbuja dejó en esta PC. Tu perfil y tus amigos se quedan guardados por si vuelves. · Se quita lo que Burbuja dejó en esta PC, junto con tu perfil y tus amigos. | What Burbuja left on this PC goes away. Your profile and friends stay saved in case you come back. · What Burbuja left on this PC goes away, along with your profile and friends. |
| quitar, permiso | Windows te pedirá permiso para quitar también su tarjeta de red. Si dices que no, se queda sin usarse. | Windows will ask for permission to remove its network adapter too. If you say no, it stays there, unused. |
| borrar perfil | Borrar mi perfil y mis amigos · ¿Borrar tu perfil y tus amigos? · Se borran de esta PC y Burbuja se cierra. · Borrar | Delete my profile and my friends · Delete your profile and your friends? · They’re deleted from this PC and Burbuja closes. · Delete |
| restos | Burbuja se cerró de golpe y dejó su regla en el firewall. · Quitarla | Burbuja closed unexpectedly and left its firewall rule behind. · Remove it |
| decir | Di algo… | Say something… |
| campo | Cortar · Copiar · Pegar | Cut · Copy · Paste |
| ventana | Minimizar · Agrandar · Restaurar · Cerrar | Minimize · Maximize · Restore · Close |
| idiomas | Español · English | Español · English |
| lista larga | y {n} más | and {n} more |
| fin | La burbuja se reventó. | The bubble popped. |

Problemas, por código:

| Código | Español | Inglés |
|---|---|---|
| SinInternet | No hay internet. | No internet. |
| NumeroMalEscrito | A ese número le falta o le sobra algo. | That number doesn’t look right. |
| EnlaceNoSirve | Ese enlace no es de Burbuja o ya no sirve. | That link isn’t from Burbuja, or it no longer works. |
| EresTu | Ese eres tú. | That’s you. |
| YaSonAmigos | Ya se tienen agregados. | You’ve already added each other. |
| AmigoDormido | {dato} tiene Burbuja cerrada. | {dato} doesn’t have Burbuja open. |
| SalaCerrada | Esa burbuja ya se cerró. | That bubble has closed. |
| SalaLlena | Esa burbuja está llena. | That bubble is full. |
| NoTeDejaronPasar | {dato} no te abrió. | {dato} didn’t let you in. |
| EsperaUnPoco | Espera un momento para decir otra cosa. | Wait a moment before saying something else. |
| TeSacaron | {dato} te sacó de la burbuja. | {dato} removed you from the bubble. |
| VersionDistinta | {dato} tiene otra versión de Burbuja. Actualicen los dos. | {dato} has a different version of Burbuja. You both need to update. |
| PermisoNegado | Sin ese permiso los juegos no se ven entre sí. | Without that permission, games can’t see each other. |
| RestosSeQuedan | Sin ese permiso la regla se queda donde está. | Without that permission, the rule stays where it is. |
| TarjetaFallo | No se pudo crear la red de la burbuja. | Couldn’t create the bubble’s network. |
| RedChoca | La red de tu casa usa los mismos números que esta burbuja. Hay que cerrarla y abrir otra. | Your home network uses the same numbers as this bubble. Close it and open another one. |
| NoHayCamino | No se pudo llegar a {dato}. | Couldn’t reach {dato}. |
| NombreVacio | Escribe un nombre. | Type a name. |
| FotoNoSirve | Esa imagen no se pudo leer. | That image couldn’t be read. |
| JuegoNoEsta | No encuentro ese juego. Dime dónde está. | Can’t find that game. Show me where it is. |
| JuegoNoAbrio | {dato} no abrió. | {dato} didn’t open. |
| JuegoSinPermiso | {dato} no abrió porque dijiste que no al permiso. | {dato} didn’t open because you said no to the permission. |
| CapsulaNoSirve | Esa cápsula tiene un error: {dato}. | That capsule has a problem: {dato}. |
| CapsulaFallo | El servidor de la cápsula se cayó. | The capsule’s server crashed. |
| PuenteNoSirve | Ese faro no contesta. | That lighthouse isn’t responding. |
| NoSeGuarda | No se pudo guardar en el disco. Lo sigo intentando. | Couldn’t save to disk. Still trying. |
| Interno | Algo salió mal. Vuelve a intentarlo. | Something went wrong. Try again. |

## Movimiento

Resortes, no curvas fijas, para lo que tiene cuerpo (burbujas, hojas, botones); fundidos cortos para el texto. Hoja: entra en
.38 s creciendo desde su botón (.86→1) y sale en .16 s. Tarjeta de visita .40 s. Avisos .34 s. Botón presionado .08 s. Los
renglones de una hoja entran escalonados cada 25 ms, sin pasar de 200 ms. Si el sistema pide menos movimiento: sin
flotación, sin paralaje y todo aparece en su sitio.

## Sonido

Hecho en el momento, sin archivos (`crates/sonido`): vidrio, agua y aire en Mi mayor con novena, bajito, dentro del mismo cuarto.
Cada uno tiene cuatro variantes y nunca repite la última. Los toques seguidos (menos de 1.6 s) suben por la escala y regresan.

| Suena | Cuándo | Cómo |
|---|---|---|
| gota | Tocar algo | Una gota que sube |
| cambio | Mover un interruptor | Dos tics de vidrio: encender sube, apagar baja |
| hoja | Abrir una hoja | Aire corto hacia arriba con un filo de vidrio |
| despertar | Un amigo se conecta | Gota y vidrio lejano |
| mensaje | Llega un dicho | Dos gotas juntas y un vidrio suave, que los toques no tienen |
| entrar, salir | Alguien entra o sale | Dos notas arriba, dos abajo |
| listo | Alguien está listo | Campanita |
| toque | Tocan a la puerta | Dos golpes de cristal |
| invitación | Invitación o solicitud | Tres notas que preguntan |
| inflar | Abrir la burbuja | Aire que crece, membrana que se tensa y un acorde |
| jugar | A jugar | Arpegio que se abre en acorde |
| reventar | La burbuja revienta | Pop blando y gotas que caen |
| error | Algo no se pudo | Bup que se hunde, con el peso en 330 Hz para que se oiga en una laptop |
| zambullida, superficie | Página y video | Entrar al agua y salir de ella |

Sonoridad de los 400 ms más fuertes (filtro K de ITU-R BS.1770) y pico real: avisos (invitación, toque, jugar, inflar) -23 LUFS y
-6 dBTP; presencia (entrar, salir, listo, mensaje, reventar, error) -26 y -8; toques (gota, hoja, cambio, despertar) -31 y -12;
ambiente -40 y -24. En un parlante que no baja de 300 Hz, ninguno de la aplicación pierde más de 2 dB.

**Nada suena doble.** Abrir una hoja con un toque suena a hoja y no a gota; un interruptor, a su cambio. Si alguien queda agregado y despierta en
el mismo segundo, suena una vez; que despierte no calla la invitación que llega justo después. Al entrar a una burbuja con gente suena inflar y nada
por quienes ya estaban o ya estaban listos; al reventar la mía, reventar y nada por cada quien. Lo que digo yo suena a gota; lo que me dicen, a
mensaje. Lo que hace alguien suena del lado en que se ve su burbuja.

El mismo sonido no se repite antes de 90 ms (salvo la gota): si cuatro personas salen a la vez, suena una salida y no un golpe.

El mar de fondo no se repite y va con la hora: olas y brisa de día; más hondas y con un colchón cálido de noche; ahogado debajo del
agua. Entra en 3 s, sale en 1 y tiene su propio interruptor, «Mar de fondo», que sin «Sonidos» se apaga. Solo suena con la ventana al frente y sin el
juego abierto.

Abrir el dispositivo de audio tarda unas cuatro décimas, así que está abierto mientras la ventana está al frente: cada toque suena
con el dedo (unos 10 ms). Pero con audio abierto Windows no deja dormir a la PC: a los 3 minutos sin que nadie mueva el ratón sobre la ventana, toque o
escriba, el mar se apaga y el dispositivo se suelta, y con la primera señal regresan. Un aviso que llegue mientras tanto suena igual que con la ventana
atrás. Atrás se suelta tras 30 s de silencio. Al apagar «Sonidos» todo baja en 60 ms y se suelta; apagado no se
abre. El hilo de audio pasa delante de los demás para que un juego cargando no lo corte.

Nadie se fía del oído: `cargo run --release -p sonido --example guardar_wav -- CARPETA 40` los exporta y
`python herramientas/sonidos.py medir CARPETA` comprueba la tabla. `herramientas/sonidos-pagina.sh` hace los de la página; sus
ambientes dan vueltas entre 0.5 y 40.5 s (`loopStart` y `loopEnd`).

## Gasto

La escena se dibuja en una textura a .34, .5 o .75 de la resolución según la calidad; en Auto se mide y se ajusta sola. Con la
ventana al frente, al ritmo de la pantalla; detrás de otra, 15 cuadros por segundo; con el juego abierto y Burbuja detrás, 2;
minimizada, ninguno. Meta: menos de 150 MB de memoria y menos de 1 % de procesador mientras se juega.

## Para todos

Todo se puede hacer con teclado: `Tab`, `Enter`, `Esc`, flechas en opciones y juegos. Foco visible mientras lo último que lo
movió fue una tecla: anillo de 3 en agua honda a 3 de distancia, y a 4 del aro de lo elegido. Al cerrar una hoja sin el ratón, el foco vuelve a donde estaba, salvo al botón
del centro si ya hace otra cosa: recién elegido el juego, un `Enter` de más no lo abre. Si una hoja releva a otra, el foco pasa a su título. Cada pieza tiene nombre para lectores de pantalla, y lo que dice la gente se
anuncia solo: «Nombre: texto». Zonas de toque de 44 o más, y un toque lento cuenta igual.
