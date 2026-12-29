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
| miel, el ámbar de los dibujos: nunca para letra | `#d2930f` | `#ffcf70` |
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
  `#285069`. Lo que no cabe en 26 va en 20 y, si ni así, sin el nombre. Versión chica: 50 de alto, letra 20.
- **Gema**: círculo de 56 con icono de trazo 1.9; blanco→`#d9eff8`→`#b9e2f2`, luz `#c9f6ff` desde abajo y reflejo arriba. Con
  texto al lado (20) forma los botones laterales.
- **Blanco**: botón secundario de 48, bruma, letra 17 media en agua honda. En peligro, letra «mal». Versión chica, para lo de vez en cuando o para ir en
  el renglón de una nota: 28 de alto, letra 15. Dos chicos pegados se reparten el hueco a la mitad, y a cada uno le quedan 44 que tocar. Si lo que
  se lee no dice a qué se refiere, el lector de pantalla dice el nombre completo.
- **Botón de esquina** (`piezas/esquina.rs`): disco blanco de 30 encima de una portada o de una cápsula de la repisa, el «…» o el basurero. Sale con el
  ratón encima de su pieza, y ahí sigue con el ratón en él aunque se salga de ella, o con el foco del teclado en cualquiera de los dos; el tabulador pasa
  de una al otro, y el clic derecho en la pieza hace lo mismo. Mientras no se ve no se toca, pero un lector de pantalla siempre lo encuentra, con su
  nombre entero.
- **Campo**: 56 de alto, radio 20, bruma con línea; con foco, línea de 2.5 en agua.
- **Interruptor**: 56×32, vidrio agua cuando está encendido, bruma cuando no; la bolita es una gota.
- **Opciones**: pastilla de 44 con 2 a 4 partes; la elegida se desliza como una burbuja.
- **Cápsula** (`piezas/capsula.rs`): la única que no usa el sombreador, porque gira y se desvanece entera. Son imágenes de vidrio en capas
  (`recursos/capsula`; sus guiones, en `herramientas/arte/capsula`): atrás el vaso y la tapa, en medio lo de adentro, y delante, recortado a su
  forma, el vidrio y el agua. Sin esa última capa la portada parece una estampa pegada. 70 de ancho en su repisa, 98 o 112 en su hoja; de alto,
  1.65 veces eso. La que está en uso va sin tapa, en su propia burbuja. A diferencia de la repisa de juegos, aquí la portada no se recorta, y el
  pedazo de mundo conserva de noche su color de día. Para verla en todos sus estados: `pantallas fotos CARPETA lamina`.
- **Hoja**: porcelana **opaca**, 620 de ancho, radio 34, margen 34; nace desde el botón que la abrió, 146 sobre el borde de
  abajo. Título 26 normal; círculo de cerrar de 44 arriba a la derecha. Si no cabe, se desplaza por dentro. Solo una a la
  vez. `Esc` o tocar fuera la cierra. Puede dejar fijos su renglón de arriba y una franja de 86 con los botones: entonces solo se
  desplaza lo de en medio, con su barra siempre a la vista; «Cómo jugar» no los lleva, y enseña la misma. Si salió de otra, regresa a ella
  donde estaba: con flecha a la izquierda del título, `Esc` y la flecha regresan una, y cerrar o tocar fuera, todas; en una pregunta, las
  cuatro regresan. Si hay que ver lo de abajo antes de aceptar, un botón baja una pantalla con cada toque, en .38 s: el renglón que quedó en la
  orilla se vuelve a ver entero y ninguno se salta. Sigue ahí, con su foco, hasta el final, y el que acepta no contesta hasta entonces. Hay una
  que solo enseña, la de lo que se trae arrastrando: va encima de la que haya, sin botones y sin quitarle el foco, y se va sola.
- **Renglón**: 68 de alto, cara redonda de 52, nombre 20, detalle 15 y una acción a la derecha. Lo que no cabe se lee completo al pasar encima. Si
  habla de un juego que está en esta PC lleva su portada en redondo; el icono de línea es para lo que no tiene imagen.
- **Tarjeta de visita**: 300 de ancho, radio 28, cuelga de la burbuja de quien toca, invita o comparte su cápsula, con dos botones. Lo que
  dice va en 20 y, si no cabe en tres renglones, en 17. La de una cápsula la enseña: de 44 de ancho, asoma 44 por arriba, con su portada; esos 44
  cuentan en lo que mide la tarjeta, para que no quede encima de nadie. Donde no cabe va sin ella, y si ni así, angosta: 206, con los botones uno
  sobre otro. La pastilla del juego se va mientras una tarjeta la tape o le quede a menos de 8.
- **Rótulo**: nombre bajo cada burbuja (17 media) y detalle (15), sobre una niebla suave que lo hace legible en cualquier fondo. Si no cabe
  debajo, suelta el detalle o se pasa a un lado; el detalle que pide hacer algo no se suelta mientras quepa a un lado. La insignia (la palomita
  verde de quien está listo, o la casa de vidrio de agua de quien aloja) cuenta como parte de su burbuja, y detrás de cada rótulo el hilo de luz queda al 22 %: deja leer y se
  ve que sigue. A 4 puntos ya va entero.
- **Dicho**: globo de porcelana con lo que alguien dijo, de hasta 320 de ancho y 7 renglones. Si no cabe, la letra baja
  de 17 a 15 y luego a 13, y al último el globo llega a 440: las 200 letras caben aunque sean todas mayúsculas. Sale de su burbuja, dura 6 s
  más 1 s por cada 25 letras después de 60, y revienta. En la sala lo mío sale por abajo, y si no cabe se mete en mi burbuja: no toca ni la
  pastilla del juego ni lo de la orilla; lo de los demás no toca el techo. Mientras escribo, y mientras se lee, mi nombre se esconde.
- **Aviso**: pastilla arriba al centro, 4 s; los de error se quedan 7 s. Cuentan desde que se ven: el que llega con la ventana guardada espera.
  Con una hoja abierta van abajo, entre la hoja y la orilla de la ventana, y no tapan su título. El que ya estaba al
  abrirse o cerrarse la hoja se va de su lado y entra en el otro: nunca cruza la ventana.
- **Aviso que espera respuesta**: la misma pastilla con un botón de texto y una equis a la derecha, centrada sobre el agua justo arriba del
  botón principal, a 8 de la ola. Uno a la vez, en este orden: Escudo, me piden la cápsula, falta la cápsula, restos, conexión oculta, actualizar. Solo sale sin hoja abierta, sin
  tarjeta de alguien que llama y sin estar yo diciendo algo; si aparece una de esas cosas se guarda, y vuelve cuando se va. La pastilla del juego
  sube un poco para dejarle lugar y, en una ventana chica, se va mientras tanto. En la casa, quienes duermen también suben lo justo para que no
  los tape.
- **Orilla**: loma blanca abajo, de 128 de alto, más alta en el centro, con un filo de luz. Tiene siempre **tres sitios
  fijos**: izquierda, centro y derecha. Bajo el gel va un solo renglón, en 15: su nota y, si hace falta, un botón chico; entonces el gel sube 14 para
  dejarle lugar o, si la ventana mide menos de 500 de alto, se achica. La loma va detrás de todo lo que se lee.
- **Techo**: a la izquierda la marca (la burbuja del ícono, de 20, con un dibujo para cada escala de la pantalla; «burbuja» en 20 y enseguida «lan», más
  ligera y en agua honda, sobre su niebla; las dos palabras salen de `comun::NOMBRE`), al centro la frase de estado (17; si no cabe, en dos renglones), a la derecha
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

**La pastilla** del juego va dentro de la burbuja, abajo de mí, en (0, −.165): de vidrio, de 56, con la portada en un disco y el nombre. El juego
sin portada lleva en el disco el mismo pedazo de mundo, con su inicial, que en su cápsula.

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

| Quién | Situación | Gel | Debajo |
|---|---|---|---|
| Quien abrió la burbuja | sin juego | Elegir juego | |
| Los demás | sin juego | Esperando el juego (apagado) | |
| Todos | con juego, y no sé cuál es el mío o ya no lo encuentro | ¿Dónde está Cometa? | |
| Todos | nadie aloja | Alojar | «Quien aloja crea la partida y los demás entran.» y, chico, «Estoy listo» |
| Todos | aloja Marisol, y su juego todavía no contesta | Marisol está creando la partida… (apagado) | |
| Todos | aloja Marisol, y mi cápsula entra directo | Entrar a la partida de Marisol (late despacio) | |
| Todos | aloja Marisol, sin entrada directa | Abrir Cometa (late despacio) | «La partida es de Marisol.» |
| Todos | aloja Marisol, y se perdió | el mismo, apagado y sin latir hasta que vuelva | lo mismo |
| Todos | mi juego se está abriendo | Abriendo… (apagado) | |
| Todos | tengo mi juego abierto y nadie aloja | Alojar | «Quien aloja crea la partida y los demás entran.» |
| Todos | lo mismo, y la cápsula hace anfitrión a quien abre el juego | Jugando Cometa (apagado) | «Para alojar, cierra primero tu juego.» |
| Todos | tengo mi juego abierto y aloja Marisol | Jugando Cometa (apagado) | «La partida es de Marisol.» |
| Todos | alojo yo | Jugando Cometa (apagado) | |
| Todos | sin tarjeta de red | Activar la red | |

**Con un emulador que maneja Burbuja** (GameCube y Wii en Dolphin) es la misma sala, con el mismo gel, y las palabras salen de `interfaz/partida.rs`:

| Quién | Situación | Gel | Debajo |
|---|---|---|---|
| Quien va a alojar | la primera vez | Alojar: abre «¿Cuál es tu juego?» y, al elegirlo, aloja | «Quien aloja crea la partida y los demás entran.» |
| Quien va a alojar | ya eligió su juego | Alojar | «Tu juego: Faroles.rvz» y, chico, «Elegir otro» |
| Quien aloja | Burbuja abre la sala | Abriendo la sala en Dolphin… (apagado) | chico, «Detener» |
| Quien aloja | falta alguien, o algo | Empezar (apagado) | «1 de 3 listos. A Marisol le falta el juego.» Quien trae otra versión también cuenta |
| Quien aloja | todos están bien | Empezar; ya jugaron: Empezar otra vez | «3 de 3 listos. Tus botones van a tardar unas 8 centésimas de segundo.» |
| Quien aloja | Dolphin no dice qué trae Diego | Empezar | el retraso y «No se sabe si Diego trae el mismo juego.» |
| Quien aloja | llegó Diego, que está lejos, y Dolphin no deja subir el retraso | Empezar (apagado) | «Diego está más lejos: cierra Dolphin y vuelve a alojar.» |
| Quien aloja | Windows bloquea Dolphin | Empezar (apagado) | que lo bloquea y dónde se le permite |
| Los demás | Windows bloquea el Dolphin de quien aloja | Valentina está creando la partida… (apagado) | «El Firewall de Windows no deja entrar a la partida de Valentina.» |
| Quien aloja | Burbuja toca Comenzar | Empezando… (apagado) | chico, «Detener» |
| Los demás | la sala contesta | Entrar a la partida de Valentina | «Van a jugar BOSQUE DE FAROLES.» |
| Los demás | Burbuja los mete | Entrando a la partida de Valentina… (apagado) | chico, «Detener» |
| Todos | tienen abierto el Dolphin de antes | Entrando a la partida de Valentina…, o Abriendo la sala en Dolphin… (apagado) | «Cierra el Dolphin que tienes abierto y Burbuja sigue sola.» y, chico, «Detener» |
| Los demás | adentro | Esperando a que Valentina empiece… (apagado) | el retraso |
| Los demás | su juego no sirve aquí | Elegir mi juego: al elegirlo, entra | «Te falta el juego de esta partida.» |
| Los demás | traen otra versión | Entrar a la partida de Valentina (apagado) | «Traes Dolphin 2609b y Valentina trae 2612.» |
| Los demás | ya empezaron | Entrar a la partida de Valentina (apagado) | «Ya empezaron. Puedes entrar cuando terminen.» |
| Todos | se juega | Jugando BOSQUE DE FAROLES (apagado) | |
| Todos | algo se atravesó | Volver a intentar | qué pasó y, chico, «Pasos a mano» |

Lo que le falta a cada quien va además bajo su nombre, y solo lo ve quien aloja: a los demás no se les dice qué le falta a nadie. La palomita es de quien ya entró
con el mismo juego, no de quien tiene abierto Dolphin. Si la nota no cabe entera pierde sus últimas frases, no media frase; un lector de pantalla la dice cada vez que
cambia. Aquí «Entrar» no se enciende solo tras un rato: si la sala no contesta, Dolphin no deja pasar a nadie.

Cuando toca hacer algo en Burbuja (ya se puede empezar, mi juego no sirve, algo se atravesó, cerraron la partida) suena y se llama en la barra de tareas, porque la
persona está viendo la ventana de Dolphin. Lo que Dolphin pregunta se enseña tal cual en un aviso y Burbuja no lo contesta. Una sola vez en la vida se avisa que en
ese Dolphin solo se ve el juego de la partida; queda escrito en «La partida en Dolphin», la hoja de la pastilla, con quién está y los pasos a mano. Los pasos van
plegados, y si algo se atravesó salen abiertos y primero, pero solo los que dicen cómo hacerlo a mano. A quien entró
con su lista de siempre no se le dice lo de un solo juego: ve todos los suyos.

**Quién aloja.** El primero que lo toca, haya abierto la burbuja o no. Si dos tocan a la vez, a quien llegó después se le dice «Marisol llegó primero.», sin
sonido de error y sin abrirle nada: su botón ya es el de entrar. Quien aloja lleva la casa en la orilla de su burbuja, en el lugar de la palomita, y en su hoja
dice «Aloja la partida»; el lector de pantalla lo lee junto a su nombre. Si a los 60 s su juego no contesta, el botón se enciende igual, con «Cuando Marisol ya la
haya creado» debajo; si ni se ve abierto, a los 90, porque al minuto su Burbuja suelta el turno. Quien entra a la burbuja con la partida empezada y otros ya jugando
no espera ese rato otra vez. «Estoy listo» lleva un aro que se vuelve palomita, y se puede quitar; sin nadie más adentro no sale, porque no hay a quién decírselo.
Si se corta la conexión con quien abrió la burbuja, «Alojar» se queda apagado hasta que vuelve.

A quien alojaba y se le va el turno porque su juego no abre se le dice («Cometa tarda en abrir. Mientras tanto, puede alojar otra persona.») y se le llama en la
barra de tareas: puede estar viendo cómo se actualiza. Si quien aloja se llama igual que otra persona, de quién es la partida se dice bajo el gel con su número,
aunque el nombre quepa.

En una burbuja de una versión anterior a la 0.1.3, y con una cápsula de servidor o de programa, solo aloja quien la abrió: hasta que empieza, los demás ven en
el gel «Estoy listo» ⇄ «Listo». Quien enciende el servidor lee «2 de 3 listos» bajo «Alojar», porque nadie más puede hacerlo.

El juego se nota abierto venga de donde venga: Burbuja, Steam o un acceso directo. Si lo abre quien abrió la burbuja y nadie aloja, la partida es suya, igual que
con «Alojar»; al cerrarlo, todo vuelve. Quien se adelanta cuenta como listo para los demás. Con el juego ya abierto también se aloja, y no se abre otro: así puede
quien se adelantó, y quien sigue en el suyo cuando termina la partida de otra persona. Menos con una cápsula que hace anfitrión a quien abre el juego: al que ya
está abierto no hay cómo decírselo, y el gel dice que antes lo cierre.

Si el anfitrión no ha elegido juego y abre uno de los suyos, ese es el de la sala. No pasa con lo que ya corría cuando abrió la burbuja, ni cambia el que ya
esté puesto. Si lo quita sin cerrarlo, se queda quitado hasta que lo cierre y lo abra otra vez. De lo que abra un invitado, mientras no sea el juego de la sala,
nadie se entera.

Si el nombre de un juego o de alguien no cabe en el gel ni con la letra más chica, se queda sin él («Abrir», «Jugando», «¿Dónde está?», «Creando la partida…»,
«Entrar a la partida») y de quién es la partida se dice debajo. El lector de pantalla lo dice entero.

`Enter`, o tocarme a mí, abre un campo sobre la orilla para decir algo. A su izquierda va mi foto, que abre «Tú»: en la sala no hay otra cosa
fija para llegar ahí. Mientras se está entrando el campo no se abre, porque nadie oiría. Si algo no se pudo decir, vuelve al campo.

**A quién le falta la red.** Quien no tiene tarjeta lo lleva dicho junto a su nombre. Si es uno solo, la frase de arriba lo nombra, y su hoja dice qué
pedirle. Mientras alguien más siga jugando, la frase dice quién falta: primero quien se perdió («Se perdió Diego. Volviendo…»), luego a quien le falta
la red y luego quien apenas llega. «Los juegos todavía no se ven entre sí» es solo para cuando nadie se ve. Sin internet, la frase de arriba dice eso antes que nada.

**El respiro.** Lo que acaba de salir o de moverse tarda .6 s en aceptar un toque, contados desde que se ve; mientras, se nota apagado. Vale para el
botón que dice que sí en toda pregunta, para el aviso que espera respuesta (el siguiente sale donde estaba el que se contestó) y para las listas donde
lo que se toca se va y lo de abajo sube a su lugar: cápsulas, solicitudes enviadas y puertos del Escudo. Así un doble clic quita una cosa y no dos.
También para los dos botones de la tarjeta de quien llama, que se cuenta otra vez si se muda o si la tapó una hoja: puede salir justo donde estaba lo que
se acaba de tocar. Ir con su burbuja, que se acerca y se aleja con los milisegundos de cada quien, no es mudarse. Y para una hoja que releva a otra: su contenido, su «Cerrar» y el toque afuera esperan lo mismo, sin verse apagados porque nadie alcanza a
leer antes. Con el teclado el foco se queda en su lugar, y `Enter` sostenido tampoco pasa a la que sigue.
La pastilla del juego espera lo mismo si apenas salió, si cambió de juego o si la tapaba una hoja: el botón que la cerró pudo estar ahí. Solo la que trae
una cápsula contesta desde que se ve.
El gel de la sala también espera cuando cambia de oficio, que puede ser justo al tocarlo («Alojar» se vuelve «Marisol está creando la partida…»), y tampoco se
ve apagado. Al usar una cápsula no: ese cambio lo pidió la persona, y el gel contesta en cuanto lo dice, salvo que el ratón esté justo encima.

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

**Traer una cápsula arrastrando.** Con cualquier archivo encima, la ventana lleva un aro de agua. Si todos son `.burbuja`, además sale una hoja que solo
enseña: la cápsula abierta, el archivo entre la tapa y el vaso, cómo se llama y qué va a pasar. No tiene botones, no cierra la que esté abierta ni le quita
el foco, y se va en .16 s si la persona se arrepiente. Al soltarlo, la releva la de instalar. Con una pregunta abierta solo va el aro, porque ahí soltar
significa otra cosa; y también si el sistema no dice qué archivo es.

**Instalar una cápsula.** Aquí se decide si confiar, así que todo está a la vista, entero y sin otro toque de por medio. Arriba, de dónde viene: quien la
comparte, con su cara (y su número, si alguien más se llama igual), o el nombre del archivo; uno larguísimo se corta en medio, para que siempre se lea en qué
termina. Debajo, quién dice haberla hecha: si firma como nosotros y no viene con Burbuja, eso se lee, en color de atención, así lleve letras que solo se
parecen (Вurbuја, 𝐁𝐮𝐫𝐛𝐮𝐣𝐚, 8urbuja). En ese color va también la firma que mezcla alfabetos en una palabra o usa letras dibujadas. A la izquierda, el vidrio
enseña qué queda encerrado y qué no. La de un servidor lleva candado, y lo único que cruza la pared es un hilo de agua hasta los puertos. La que abre un
programa está abierta, con el programa afuera y un hilo ámbar a cada cosa mía que podrá tocar. A la derecha se lee lo mismo: qué hace, un renglón por cada
«Puede» y «No puede», y las órdenes completas, por largas que sean. Lo que Burbuja llena sola se dice con palabras («IP de quien aloja»), y lo que no se vería
(un salto, una letra que voltea lo que sigue) sale como �. Ningún renglón tapa a otro, por más signos que se le encimen a una letra. De la que solo trae
instrucciones no se dice «No puede»: no hay nada encerrado de qué hablar. Las palabras están desde el primer cuadro; solo la luz del vidrio llega por partes,
en .7 s. «Solo acéptala de alguien de confianza» va siempre junto a los botones, también con las de un archivo. Si no cabe todo, los botones se quedan fijos,
«Ver todo lo que podrá hacer» baja de pantalla en pantalla, e «Instalar» no contesta hasta haber llegado al final. Lo que solo ayuda («Solo corre mientras la
uses») sale si cabe. Instalada la de un archivo, se abre su hoja con la pestaña Cápsulas debajo: usarla queda a un toque. Si es la única, la pestaña ya es su
hoja. La que comparte alguien solo cierra la hoja, porque el botón grande ya dice lo que sigue.

**Instalar una cápsula que ya tengo.** Si tiene el mismo identificador que una instalada y no es la misma, la hoja dice a cuál le quita el lugar, con su
versión y su autor. Si es igual archivo por archivo no hay nada que preguntar: se abre la mía, que dice «Ya la tienes».

**Con qué juegos se usa la que se instala.** Se pone sola en los que declara. La hoja dice en cuáles de los míos, y si en alguno le quita el lugar a otra.
Solo se calla si es uno, se llama igual que ella y no le quita nada a nadie. «No corre nada» es para la que tampoco le pasa nada al juego; de la otra se dice
«Cambia cómo se abre tu juego». Lo que el juego va a recibir se lee entero y, si la comparte otra persona, con su rótulo y su icono en color de atención.

**Cómo jugar** termina con un botón a la hoja de Juegos: «Cambiar de juego» para el anfitrión y «No es este programa» para el invitado que ya dijo
cuál es el suyo. Mientras nadie aloje, los pasos son los de quien abrió la burbuja, y un renglón arriba lo dice: «Todavía nadie aloja. Si aloja Valentina, se hace así:».

**El programa de una cápsula.** El selector enseña los archivos que la cápsula busca por su nombre, no los juegos; con la pregunta abierta se puede soltar
cualquier archivo. Si con ella abro mi primera burbuja, sale después de «Antes de empezar», no encima. Antes de encenderlo se lee la orden exacta: el programa
en su renglón y, debajo, lo que recibe. Si es enorme, hay que llegar al final para poder tocar «Encender».

**Compartir la cápsula.** Quien puso una que no viene con Burbuja ve, en la hoja de esa cápsula y en «Cómo jugar», las caras de quienes están adentro, cada
una con su sello: verde con palomita si ya la tiene, azul con tres puntos si se le mandó y no ha dicho que sí, gris con una raya si le falta, y ámbar si su
Burbuja no la puede recibir. Debajo, una frase las cuenta y nombra a quien falta, y «Compartir con todos» está mientras haya a quién mandársela. También le
llega a quien entre después. En «Cómo jugar» todo eso va bajo el nombre de la cápsula: el título solo dice el del juego, y el juego no se comparte. A quien
trae una Burbuja que no la puede recibir se le nombra aparte («Bruno necesita actualizar Burbuja»). A los demás les sale la
tarjeta de visita, colgada de quien comparte. «Ver» la trae, y mientras tanto la tarjeta se apaga; abre la hoja de instalar de siempre, que dice de quién
viene. Nada se instala solo. «Ahora no» no vuelve a preguntar en esa burbuja: queda «Ver» en «Cómo jugar». Si
mientras la leo deja de compartirla, o cambia de versión, la hoja se cierra: aceptar sería instalar otra.

**Falta la cápsula.** Si quien abrió la burbuja tiene una cápsula que haría entrar directo, aquí no está instalada y nadie me la comparte, sale una vez por sala
y por cápsula un aviso con acción para pedírsela. Pedirla es decirlo en la burbuja («¿Me compartes la cápsula Rally de Arena?»), así que se entiende con cualquier
versión. En «Cómo jugar» va el mismo botón, arriba de los pasos. Quien aloja sin tenerla lee en los dos lados lo que le toca: crear la partida a mano.

Lo dicho se va en unos segundos, así que a quien la puso le queda un aviso, «Beto te pide la cápsula Rally de Arena.», con «Compartir con todos», y se le llama en la barra
de tareas. Se pregunta una vez por persona, y se quita solo cuando ya la tiene.

**Usar una cápsula.** Es lo único que se celebra, y no hace esperar. La hoja se va y su vidrio se queda: baja casi derecho hasta el agua, se acuesta y
sube a la pastilla del juego por detrás de las caras, nunca encima de una. Al tocar el agua salen dos anillos blancos (de noche `#c4eefa` al 60 %, como
un reflejo) y una luz, y ahí suena la gota; el vidrio se abre en dos, entre las mitades queda la pastilla y las mitades se deshacen. Son .95 s, pero a
los .16 el gel ya dice lo que sigue y contesta. La pastilla del juego que había se quita con la hoja.

| Segundos | Qué pasa |
|---|---|
| 0 – .16 | Se cierra la hoja. El vidrio crece 4 % y sale a los .04 |
| .16 | El gel cambia y contesta |
| .34 – .48 | La portada se vuelve el disco de la pastilla, ya con la inicial de su juego si no tiene imagen |
| .46 | Toca el agua |
| .50 | Se abre, con resorte. La pastilla ya se puede tocar |
| .60 – .74 | Se lee el nombre |
| .76 – .95 | Se va el vidrio |

La que acepto de un amigo hace lo mismo hasta tocar el agua, y se deshace en .16 s sobre la pastilla, que ya estaba. Si el motor no pudo, el vidrio se
desvanece donde va y sale el aviso de siempre; si a los .46 todavía no contesta, espera en el agua hasta 1.5 s. Con otra hoja encima el vuelo se
acaba ahí. Volver a encender la que ya está puesta no vuela. Con el teclado, el foco regresa a la pastilla aunque todavía no se vea.

**Cuando el anfitrión se cae.** Su burbuja queda gris y al filo, con «Sin conexión»; la membrana se tiñe de ámbar y la frase de arriba dice que está
volviendo. Nada cubre la sala. Si la partida es suya, el botón para entrar se apaga hasta que vuelve; si la aloja otra persona, se sigue jugando con ella, y la burbuja no
se da por cerrada hasta que termina.

**Enlace que llega de fuera** (alguien tocó un enlace en el navegador): nunca hace nada solo. Sale una hoja chica que pregunta y que dice de quién es: el nombre si es de
mis amigos; si no, su número, y si no se pudo calcular, solo que no es de mis amigos. Si ya estoy en una burbuja, dice que voy a salir de ella o que la mía se cierra. Otro enlace espera a que conteste el primero.

**Quién es quién.** Los nombres se repiten y se imitan; el número de 16 cifras no. La tarjeta de una solicitud lo enseña siempre bajo el
nombre, y la hoja de una persona también, con su botón de copiar. Si dos personas a la vista se llaman igual, el detalle de las dos es
su número completo, de cuatro en cuatro.

**Quien no ha dicho su nombre** se llama como su número, de cuatro en cuatro, en todas partes; si todavía no se sabe, «Alguien» (a media frase, con
minúscula). Nunca letras de su llave.

**Acceso directo con argumentos.** Si el juego que se agrega viene de un acceso directo que trae instrucciones propias, sale una hoja
chica con la línea exacta en un recuadro, y no se guarda nada hasta decir que sí. Igual si se elige al decir dónde quedó uno que se movió.

**Conexión: Rápida u Oculta.** Una elección, no un interruptor: «Ocultar mi IP» anunciaba el beneficio y callaba el costo, y cualquiera lo encendía. El costo va en
el nombre mismo, «Oculta, a veces más lenta», para leerlo antes de elegir (a veces: se usa el faro que les quede mejor a los dos); debajo, lo que significa la elegida, y si es Oculta, en color de aviso. De fábrica, Rápida. Con una burbuja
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
ventana de Burbuja, en cambio, es dejarle el lugar. Con esta pregunta puesta, tocar el techo no cierra la hoja. Si la vieja estaba al frente, la nueva también queda ahí.
Un enlace que llega mientras tanto trae la pregunta al frente, y espera: se pregunta por él en la que se quede. El que ya estaba sin contestar va antes que esta pregunta.

**Abrir una más vieja que la del menú Inicio.** Pasa con la que se quedó en Descargas. Sin preguntar nada se abre la del menú Inicio, con el enlace si traía uno. Si esa
no se puede abrir, sigue la vieja; si enseña un aviso de que falló, en cuanto lo cierren.

**La que está abierta no contesta.** El sistema, porque todavía no hay ventana, enseña un aviso en los dos idiomas: que la cierre y toque Aceptar. Entonces se abre la que
se acaba de pedir, con su enlace. Con Cancelar no se abre ninguna más. No se cierra a la fuerza: podría estar en plena partida.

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
derecha. Sacar a alguien de la sala, o quitar un juego de la lista, que no borra nada, se hace de un toque.

**Juegos.** Las dos pestañas llevan arriba el mismo renglón, a la altura del botón de cerrar: las opciones y, del otro lado, lo que se agrega a esa pestaña
(«Agregar», «Instalar»). El título no se ve, pero se lee. Con más de nueve juegos o cápsulas hay un segundo renglón para buscar, que tampoco se desplaza.
Entonces la hoja ocupa todo su alto aunque se encuentre uno solo: el campo no se mueve mientras se escribe. Si nada se llama así, se dice.
Si dos se llaman igual, cada uno lleva debajo, en 15, su tienda o su última carpeta; si también es la misma, la de afuera.

**El juego que se movió.** El que no está donde estaba sale con el mismo vaho que la cápsula sin su juego y, abajo, «No lo encuentro» con el triángulo ámbar.
También si está en un disco que hoy no está conectado: al volver, se quita solo. Tocarlo no lo elige, abre su hoja. No hay botón de limpiar: si se agrega de
nuevo toma el lugar del que faltaba, con su nombre y su sitio en la burbuja, y si ya habían quedado dos se hacen uno. Nada se quita porque falte un disco. Los
archivos se vuelven a mirar cada vez que se abre la repisa y, mientras falte alguno, cada 3 s, sin que se note. Si al tocar «Alojar» o «Abrir» el archivo ya
no está, tampoco es un error: el gel pasa a «¿Dónde está Cometa?», que abre su hoja, y al encontrarlo la partida sigue como iba.

**La hoja de un juego.** Se abre con el «…» de su portada, arriba a la izquierda porque a la derecha va la marca de cápsula, con clic derecho y, sin una
burbuja donde usarlo, tocándolo. Dice de qué tienda es o en qué carpeta está: solo las dos últimas («…\Emuladores\Dolphin»), nunca la ruta entera, que puede
llevar el nombre de la persona. El gel es lo que sigue: abrir mi burbuja con él, usarlo en la mía o, en la de alguien más, «Es este»; si ya es el de la
burbuja, se dice y no hay botón. Los que puso la persona llevan además «Cambiar de lugar», que mueve ese juego al archivo que se elija aunque se llame
distinto, y «Quitar de la lista». Ninguno de los dos sale mientras ese juego está abierto en la burbuja: se acabaría la partida. Del que no se encuentra se
dice por qué, y el gel es «Buscarlo», que hace lo mismo que «Cambiar de lugar».

**La repisa de cápsulas.** Cada una de pie en su tabla, con su nombre y cómo está: en tu burbuja, le falta el juego, o se entra sin escribir nada. Hasta cinco
van en una sola tabla; si son más, de cuatro en cuatro. Cómo está va en un renglón con su signo; si dos vecinas se tocan, esa fila va sin signos. La que no
tiene su juego tampoco tiene portada: va empañada a la mitad, para que se distingan su color y su inicial. Primero va la que está puesta, en su propia
burbuja, y la primera tabla queda siempre a la misma altura: al usar una o soltarla nada brinca. Junto al buscador va además la que está puesta, así se ve
aunque la repisa vaya abajo. Las que instaló la persona llevan su basurero en la misma esquina que el «…» de un juego. Tocar una la enseña de cerca y nunca
cambia lo que se está jugando. Que falta el juego se dice solo cuando ya se buscaron los instalados: antes sería mentira. Con una sola, la pestaña es su hoja;
sin ninguna, dice para qué sirve una y cómo se instala.

**Una cápsula de cerca.** A la izquierda, el vidrio y, debajo, en botones chicos, lo que se hace de vez en cuando: quitarla de la burbuja o de esta PC. A la
derecha, qué te da, lo que cuenta quien la hizo, si falta su juego y quién la tiene ya. Abajo, un solo gel con lo que sigue: abrir mi burbuja con ella,
usarla, agregar el juego que falta, compartirla con todos o, si no hay a quién, lo mismo que dice el botón del centro. En la burbuja de otra persona la
cápsula la pone quien la abrió, y en lugar de botones se dice. Cuando lo que se toca cambia los botones, ninguno contesta por un respiro: el segundo toque de
un doble clic no hace lo que sigue. Si hay mucho que leer a la derecha se desplaza, y el vidrio con lo suyo queda arriba.

**Quitar una cápsula.** Sin su archivo no hay regreso: el basurero de la repisa y «Quitar de esta PC», en su hoja, abren la misma pregunta. Con «Ahora no»,
`Esc` o tocando fuera se regresa a donde se preguntó; si se quitó, a la pestaña donde estaba, con el foco en la que queda en su lugar. La que está puesta en
mi burbuja se suelta primero. El segundo toque de un doble clic no contesta nada, ni siquiera que no. La que viene con Burbuja no se quita: volvería a
aparecer.

**Portada sin imagen.** Un pedazo del mundo visto por dentro de la burbuja grande: cielo, agua con el camino del sol, tres burbujas y el canto del
vidrio; de noche, el mismo con aurora y estrellas. Encima, la primera letra del nombre en blanco, o el icono del programa si lo tiene. El color sale
del nombre: azul cielo, turquesa, agua honda o verde hoja y, solo de noche, violeta de aurora. Se reparten entre todos
los juegos puestos por nombre, sin repetir ninguno entre tres seguidos: cada uno conserva el suyo al buscar, después de jugarlo y en su hoja.

**Agregar.** Las solicitudes enviadas van de la más nueva a la más vieja, y al mandar una la hoja se desplaza hasta ella. Pedir otra
vez una que sigue pendiente la vuelve la más nueva.

**Lo que dice el servidor** va al final de «Cómo jugar», en su propio renglón y con su cuadro debajo; al abrirlo la hoja baja hasta él.

**Escudo.** Los juegos llevan su portada, o el mando si no tienen, y los demás programas una ventana; lo cerrado sin portada, un candado. La puerta es solo para «Salir». En lo cerrado van
primero los que ya corrían al entrar, con su explicación debajo.

**Hojas**: Agregar a un amigo · Invitar · Persona · Juegos (con pestaña Cápsulas) · Un juego · Una cápsula · Instalar cápsula · Cómo jugar · Escudo · Tú · Antes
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
| visita, cápsula | {nombre} comparte la cápsula {capsula} · Solo acéptala de alguien de confianza. · Ver · Ahora no | {nombre} is sharing the {capsula} capsule · Only accept it from someone you trust. · View · Not now |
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
| fases, con mi conexión oculta | Están en la misma red. Tu conexión está oculta y a veces va más lenta. | You share a network. Your connection is hidden, so it’s sometimes slower. |
| fases, a uno le falta | A {nombre} le falta activar la red. | Waiting for {nombre} to turn on the network. |
| orilla sala | Salir · Escudo · Elegir juego · Esperando a {nombre}… · Esperando el juego · Estoy listo · Listo · ¿Dónde está {juego}? · Abrir {juego} · Abriendo… · Activar la red · {a} de {b} listos | Leave · Shield · Choose a game · Waiting for {nombre}… · Waiting for the game · I’m ready · Ready · Where is {juego}? · Open {juego} · Opening… · Turn on the network · {a} of {b} ready |
| orilla sala, quién aloja | Alojar · Quien aloja crea la partida y los demás entran. · {nombre} está creando la partida… · Entrar a la partida de {nombre} · Cuando {anfitrion} ya la haya creado · La partida es de {nombre}. · Para alojar, cierra primero tu juego. | Host · Whoever hosts creates the match; everyone else joins them. · {nombre} is setting up the match… · Join {nombre}’s match · Once {anfitrion} has created it · It’s {nombre}’s match. · To host, close your game first. |
| orilla sala, sin el nombre | Abrir · Jugando · ¿Dónde está? · Creando la partida… · Entrar a la partida | Open · Playing · Where is it? · Setting up the match… · Join the match |
| orilla sala, con un emulador | Abriendo la sala en {programa}… · Entrando a la partida de {nombre}… · Empezar · Empezando… · Empezar otra vez · Esperando a que {nombre} empiece… · Elegir mi juego · Volver a intentar · Detener · Elegir otro · Pasos a mano | Opening the room in {programa}… · Joining {nombre}’s match… · Start · Starting… · Start again · Waiting for {nombre} to start… · Choose my game · Try again · Stop · Choose another · Steps by hand |
| orilla sala, con un emulador, sin el nombre | Entrando a la partida… · Ya estás dentro | Joining the match… · You’re in |
| con un emulador, elegir mi juego | ¿Cuál es tu juego? · Primero te va a preguntar cuál es tu juego. · Tu juego: {archivo} · Tu juego · Todavía no lo eliges | Which one is your game? · First it will ask which one is your game. · Your game: {archivo} · Your game · Not chosen yet |
| con un emulador, bajo el botón | Van a jugar {juego}. · Falta que entre alguien más. · {a} de {b} listos. · Tus botones van a tardar unas {n} centésimas de segundo. · {nombre} está más lejos: cierra {programa} y vuelve a alojar. · El Firewall de Windows no deja entrar a la partida de {nombre}. · {programa} encontró tu juego en tu lista. · Ya empezaron. Puedes entrar cuando terminen. | You’ll play {juego}. · Someone else needs to join. · {a} of {b} ready. · Your buttons will lag about {n} hundredths of a second. · {nombre} is farther away: close {programa} and host again. · Windows Firewall isn’t letting anyone into {nombre}’s match. · {programa} found your game in your list. · They’ve already started. You can join when they finish. |
| con un emulador, lo que lee quien aloja | A {nombre} le falta el juego. · {nombre} trae {programa} {suya} y tú {tuya}. · El juego de {nombre} es de otra región. · El juego de {nombre} es de otra edición. · El juego de {nombre} es otro disco. · El archivo de {nombre} no es igual al tuyo. · No se sabe si {nombre} trae el mismo juego. · Comparando el juego de {nombre}… | {nombre} doesn’t have the game. · {nombre} has {programa} {suya} and you have {tuya}. · {nombre}’s game is from another region. · {nombre}’s game is a different edition. · {nombre}’s game is a different disc. · {nombre}’s file doesn’t match yours. · Can’t tell if {nombre} has the same game. · Comparing {nombre}’s game… |
| con un emulador, lo que lee cada quien de lo suyo | Te falta el juego de esta partida. · Traes {programa} {tuya} y {nombre} trae {suya}. · Tu juego es de otra región. · Tu juego es de otra edición. · Tu juego es otro disco. · Tu archivo no es igual al de los demás. · Para jugar tienen que traer la misma. · Comparando tu juego… | You don’t have the game for this match. · You have {programa} {tuya} and {nombre} has {suya}. · Your game is from another region. · Your game is a different edition. · Your game is a different disc. · Your file doesn’t match everyone else’s. · You both need the same one to play. · Comparing your game… |
| con un emulador, junto a cada persona | Falta que entre · Ya entró · Comparando… · Le falta el juego · Trae {programa} {v} · Juego de otra región · Juego de otra edición · Trae otro disco · Su archivo es distinto · Juego: no se sabe | Not in yet · Already in · Comparing… · Missing the game · Has {programa} {v} · Game from another region · Different edition · Different disc · Their file is different · Game: can’t tell |
| con un emulador, tropiezos | {programa} se cerró antes de terminar. · {programa} te pregunta algo. Contéstale en su ventana. · {programa} pregunta: “{pregunta}” · {programa} no reconoce ese archivo. · Cierra el {programa} que tienes abierto y Burbuja sigue sola. · Burbuja no pudo manejar {programa}. Ciérralo y vuelve a intentar. · Si lo abres como administrador, quítale esa opción. · Burbuja no pudo seguir en {programa}. | {programa} closed before it was done. · {programa} is asking you something. Answer in its window. · {programa} asks: “{pregunta}” · {programa} doesn’t recognize that file. · Close the {programa} you have open and Burbuja will take it from there. · Burbuja couldn’t control {programa}. Close it and try again. · If you run it as administrator, turn that off. · Burbuja couldn’t continue in {programa}. |
| con un emulador, una sola vez | En este {programa} solo se ve el juego de la partida. No agregues ni quites carpetas ahí: tu lista de siempre vuelve al abrirlo por tu cuenta. | This {programa} only shows the match’s game. Don’t add or remove folders in it: your usual list is back when you open it yourself. |
| con un emulador, su hoja | La partida en {programa} · Para jugar otro, cierra {programa} y vuelve a alojar. | Your match in {programa} · To play another one, close {programa} and host again. |
| la marca de quien aloja | Aloja la partida | Hosting the match |
| falta la cápsula, aviso | Te falta la cápsula {nombre}: el juego se abre sin conectarte. · Pedírsela a {nombre} | You don’t have the {nombre} capsule: the game opens without connecting you. · Ask {nombre} for it |
| falta la cápsula, cómo jugar | Con la cápsula {nombre} entrarías directo. · Pedírsela a {nombre} | With the {nombre} capsule you’d go straight in. · Ask {nombre} for it |
| falta la cápsula, si soy yo quien aloja | Te falta la cápsula {nombre}: tienes que crear la partida a mano. · Pedírsela a {nombre} | You don’t have the {nombre} capsule: you’ll have to create the match by hand. · Ask {nombre} for it |
| falta la cápsula, lo que dice al pedirla | ¿Me compartes la cápsula {capsula}? | Could you share the {capsula} capsule? |
| falta la cápsula, aviso a quien la puso | {nombre} te pide la cápsula {capsula}. · Compartir con todos | {nombre} is asking for the {capsula} capsule. · Share with everyone |
| compartir la cápsula | Cápsula {nombre} · Compartir con todos · {a} de {b} ya la tienen · Compartida. También le llega a quien entre después. · Ya la tienen todos. · {nombre} necesita actualizar Burbuja · Necesitan actualizar Burbuja: {nombres} | {nombre} capsule · Share with everyone · {a} of {b} already have it · Shared. Anyone who joins later gets it too. · Everyone already has it. · {nombre} needs to update Burbuja · They need to update Burbuja: {nombres} |
| compartir la cápsula, a quién le falta | Le falta a {nombre}. · Les falta a {nombres}. · Todavía no la tiene nadie. · Se la mandé a {nombre}. Falta que acepte. · Se la mandé a {nombres}. Falta que acepten. | {nombre} doesn’t. · {nombres} don’t. · Nobody has it yet. · Sent to {nombre}. Waiting for them to accept. · Sent to {nombres}. Waiting for them to accept. |
| compartir la cápsula, lo que un lector de pantalla dice de cada cara | ya la tiene · le falta · falta que acepte | already has it · doesn’t have it · waiting for them to accept |
| mensaje, invitación | Entra a mi burbuja para jugar: {enlace} | Join my bubble to play: {enlace} |
| mensaje, amistad | Agrégame en Burbuja: {enlace} | Add me on Burbuja: {enlace} |
| cerrar mi burbuja | ¿Cerrar tu burbuja? · {nombre} se va a quedar sin burbuja. · Se van a quedar sin burbuja: {nombres}. · Cerrar mi burbuja · Quedarme | Close your bubble? · {nombre} will be left without a bubble. · They will be left without a bubble: {nombres}. · Close my bubble · Stay |
| invitar | Invitar · Copiar invitación · Quien tenga este enlace entra sin tocar, mientras tu burbuja siga abierta. · Cambiar enlace · Invitado | Invite · Copy invite · Anyone with this link gets in without knocking while your bubble is open. · Change link · Invited |
| persona | Directo, {ms} ms · Por un faro, {ms} ms · A través de {nombre}, {ms} ms · Sin conexión · Su dirección aquí · Su número · Copiar · Agregar como amigo · Sacar de la burbuja · Invitar a mi burbuja · Pedir entrar · Quitar amigo | Direct, {ms} ms · Through a lighthouse, {ms} ms · Through {nombre}, {ms} ms · Not connected · Their address here · Their number · Copy · Add as friend · Remove from bubble · Invite to my bubble · Ask to join · Remove friend |
| persona, por qué va por un faro | Porque en esta burbuja tu conexión está en Oculta. · Porque su conexión está en Oculta. · Porque tu conexión y la suya están en Oculta. · No se pudo ir directo: suele ser por un módem. · Por el faro llegan más rápido. | Because your connection is on Hidden in this bubble. · Because their connection is on Hidden. · Because your connection and theirs are on Hidden. · No direct path: it’s usually a router. · The lighthouse is quicker for you two. |
| quitar a un amigo | ¿Quitar a {nombre} de tus amigos? · No se le avisa. Para volver a ser amigos tendrás que agregar su número otra vez. | Remove {nombre} from your friends? · They won’t be told. To be friends again, you’ll have to add their number again. |
| persona, sin la red | Pídele que toque Activar la red. | Ask them to choose Turn on the network. |
| juegos | Tus juegos · Cápsulas · Agregar un juego · Buscar · No hay nada con ese nombre. · No encontré juegos instalados. Agrega uno y elige su programa. | Your games · Capsules · Add a game · Search · Nothing with that name. · No installed games found. Add one by choosing its program. |
| juegos, uno solo | No lo encuentro · No está donde estaba. Si lo moviste, dime dónde quedó. · Buscarlo · Cambiar de lugar · Es este · Quitar de la lista · No se borra nada de tu PC. | Can’t find it · It’s not where it was. If you moved it, show me where it is. · Find it · Change location · It’s this one · Remove from the list · Nothing gets deleted. |
| los botones chicos de la repisa, para quien no los ve | Más de {juego} · Quitar {nombre} de esta PC | More about {juego} · Remove {nombre} from this PC |
| acceso directo | Este acceso directo trae instrucciones · Abre el juego con esto de más. Agrégalo solo si sabes quién lo hizo. | This shortcut brings its own options · It opens the game with these extras. Add it only if you know who made it. |
| archivo suelto | Ese archivo no es un juego, una cápsula ni una foto. | That file isn’t a game, a capsule or a picture. |
| cápsulas | Instalar una cápsula · Usar en mi burbuja · Quitar | Install a capsule · Use in my bubble · Remove |
| cápsulas, cómo está cada una | En tu burbuja · En esta burbuja · Falta el juego · Sin escribir nada | In your bubble · In this bubble · Needs the game · No typing |
| cápsulas, sin ninguna | Una cápsula le enseña un juego a Burbuja · Adentro van los pasos, o cómo abrirlo para que tus amigos entren contigo sin escribir nada. Las hace la comunidad. Casi ningún juego con LAN la necesita. · Instalar una cápsula · o suelta aquí un archivo .burbuja | A capsule teaches Burbuja a game · Inside go the steps, or how to open it so your friends join you without typing anything. The community makes them. Most LAN games don’t need one. · Install a capsule · or drop a .burbuja file here |
| una cápsula de cerca | Volver · Tus amigos entran sin escribir nada · Entras sin escribir nada · Te lleva paso a paso · Viene con Burbuja, versión {v} · La puso {nombre} · Quitar de la burbuja · Quitar de esta PC · Abrir mi burbuja con ella · Usar en mi burbuja · Ver los pasos · En esta burbuja, la cápsula la pone {nombre}. | Back · Friends join without typing · You join without typing · Walks you through it · Comes with Burbuja, version {v} · {nombre} put it here · Take out of the bubble · Remove from PC · Open my bubble with it · Use in my bubble · See the steps · In this bubble, {nombre} picks the capsule. |
| una cápsula de cerca, sin su juego | No encontré este juego en tu PC. Si lo tienes, agrégalo. · Agregar el juego · Usarla de todos modos | I couldn’t find this game on your PC. If you have it, add it. · Add the game · Use it anyway |
| cápsula que se trae arrastrando | Suéltala y la miramos por dentro · Suéltalas y las miramos una por una · {n} cápsulas · Todavía no se instala nada. · Primero ves quién la hizo y qué podrá hacer en tu PC, y tú decides. | Drop it and we’ll look inside · Drop them and we’ll look at them one by one · {n} capsules · Nothing gets installed yet. · First you see who made it and what it could do on your PC, and you decide. |
| quitar una cápsula | ¿Quitar {nombre} de esta PC? · Para volver a usarla necesitarás su archivo. | Remove {nombre} from this PC? · You’ll need its file to use it again. |
| instalar | ¿Instalar {nombre}? · Hecha por {autor}, versión {v} · No dice quién la hizo. Versión {v} · Dice que la hizo “{autor}”, pero no viene con Burbuja. Versión {v} · Solo trae instrucciones. No corre nada. · Cambia cómo se abre tu juego · Abre {programa} y toca sus botones por ti · Enciende un servidor encerrado en tu PC · Abre un programa con tus permisos · Va a abrir {programa}, que tú eliges, con los mismos permisos que tú. · Lo abre así: · Abre el juego así: · Solo corre mientras la uses. · La primera vez verás la orden exacta. · Ver todo lo que podrá hacer · Solo acéptala de alguien de confianza. · Instalar | Install {nombre}? · Made by {autor}, version {v} · It doesn’t say who made it. Version {v} · It says “{autor}” made it, but it doesn’t come with Burbuja. Version {v} · It only brings instructions. Nothing runs. · Changes how your game opens · Opens {programa} and presses its buttons for you · Runs a sealed server on your PC · Opens a program with your permissions · It will open {programa}, which you choose, with the same permissions as you. · It opens it like this: · Opens the game like this: · It only runs while you use it. · The first time, you’ll see the exact command. · See everything it could do · Only accept it from someone you trust. · Install |
| instalar, lo que podrá hacer: la primera palabra y lo que sigue | Puede · No puede · leer tus archivos. · leer y cambiar tus archivos. · salir a internet. · recibir a los de tu burbuja en estos puertos de tu PC: {puertos}. | Can · Can’t · read your files. · read and change your files. · reach the internet. · let your bubble in, on these ports of your PC: {puertos}. |
| instalar, lo que Burbuja llena sola en una orden | IP de quien aloja · tu IP · tu nombre · nombre de quien aloja · red de tu burbuja | the host’s IP · your IP · your name · the host’s name · your bubble’s network |
| instalar, la que comparte alguien | Te la comparte {nombre}. | {nombre} is sharing it with you. |
| instalar, ya hay una | Reemplaza a la que ya tienes: {nombre} {v}, de {autor}. · Ya la tienes. | Replaces the one you have: {nombre} {v}, by {autor}. · You already have it. |
| instalar, en qué juegos | Se va a usar con: {juegos}. · En {juego} va a ocupar el lugar de la cápsula {capsula}. | It will be used with: {juegos}. · In {juego} it will take the place of the {capsula} capsule. |
| programa de cápsula | ¿Encender {programa}? · Se va a correr exactamente esto: · Va a tener los mismos permisos que tú. Se cierra al salir de la burbuja. · Encender · Elegir otro archivo | Start {programa}? · This is exactly what will run: · It will have the same permissions as you. It closes when you leave the bubble. · Start · Choose another file |
| cómo jugar | Cómo jugar {juego} · Servidor encendiendo… · Servidor listo · El servidor se cayó · Volver a encender · Lo que dice el servidor · Quitar de la burbuja · Cambiar de juego · No es este programa | How to play {juego} · Server starting… · Server ready · The server crashed · Start again · What the server says · Take out of the bubble · Change the game · That’s not the right program |
| cómo jugar, si nadie aloja | Todavía nadie aloja. Si alojas tú, se hace así: · Todavía nadie aloja. Si aloja {nombre}, se hace así: | Nobody is hosting yet. If you host, do this: · Nobody is hosting yet. If {nombre} hosts, do this: |
| escudo | Desde esta burbuja solo se puede llegar a: · Nada de tu PC está a la vista. · Siempre cerrado: archivos compartidos, escritorio remoto y servicios del sistema. · Siguen cerrados: {programas} · Lo de arriba ya estaba abierto cuando entraste: sigue cerrado hasta que tú lo abras. · 1 intento detenido · {n} intentos detenidos · Probar la red · Te oyeron: {nombres} · Nadie te oyó. Revisa que los demás tengan la red activada. · El Firewall de Windows bloquea {programa}: los demás no van a ver tu partida. · En Windows busca “Permitir una aplicación a través del Firewall” y marca {programa}. | From this bubble, people can only reach: · Nothing on your PC is in sight. · Always closed: shared files, remote desktop and system services. · Still closed: {programas} · What’s above was already open when you came in: it stays closed until you open it. · 1 attempt stopped · {n} attempts stopped · Test the network · They heard you: {nombres} · Nobody heard you. Check that the others turned on the network. · Windows Firewall is blocking {programa}: the others won’t see your match. · In Windows, search for “Allow an app through Windows Firewall” and check {programa}. |
| escudo, aviso | La sala no ve {programa}, que ya tenías abierto. ¿Es el juego? · Dejarlo pasar | The room can’t see {programa}, which you already had open. Is it the game? · Let it through |
| tú, qué es cada conexión | Burbuja busca sola el camino que menos tarda: directo entre ustedes o por un faro. Tu dirección de internet (IP) no es pública: solo quienes estén en tu burbuja podrían averiguarla. · En tu burbuja nadie puede averiguar tu dirección (IP). Todo pasa por un faro, una computadora de internet, y Burbuja usa el que les quede mejor: a veces tarda casi lo mismo que Rápida y a veces más. | Burbuja finds the quickest path on its own: direct between you or through a lighthouse. Your internet address (IP) isn’t public: only the people in your bubble could find it out. · Nobody in your bubble can find out your address (IP). Everything goes through a lighthouse, a computer on the internet, and Burbuja uses the one that suits you both best: sometimes it’s almost as quick as Fast, and sometimes slower. |
| tú, cambiarla con una burbuja abierta: a Oculta · a Rápida | Vale desde tu próxima burbuja: quienes están aquí ya pueden ver tu conexión. · Vale desde tu próxima burbuja: en esta tu conexión sigue oculta. | It applies from your next bubble: the people here can already see your connection. · It applies from your next bubble: in this one your connection stays hidden. |
| conexión oculta, aviso | Tu conexión está oculta. Si el juego se siente lento, prueba con Rápida. · Pasar a rápida | Your connection is hidden. If the game feels slow, try Fast. · Switch to fast |
| actualizar | Esta Burbuja es más nueva que la de tu menú Inicio. · Actualizarla | This Burbuja is newer than the one in your Start menu. · Update it |
| la abierta no contesta | Burbuja ya está abierta, pero no contesta. Ciérrala y toca Aceptar para abrirla otra vez. | Burbuja is already open, but it isn’t responding. Close it, then click OK to open it again. |
| versión nueva | **Abriste una versión más nueva.** ¿Cerrar esta y pasar a ella? · Cerrar y pasar · Ahora no | **You opened a newer version.** Close this one and switch to it? · Close and switch · Not now |
| versión publicada | Hay una versión nueva de Burbuja. · Actualizar · Bajando… {n} % · Abriendo la versión nueva… · No se pudo actualizar. · Abrir la página · La versión nueva ya está lista. | There’s a new version of Burbuja. · Update · Downloading… {n}% · Opening the new version… · Couldn’t update. · Open the website · The new version is ready. |
| tú, versiones | Avisarme de versiones nuevas · Una vez al día, Burbuja le pregunta a GitHub si hay una. | Tell me about new versions · Once a day, Burbuja asks GitHub if there is one. |
| tú | Tu nombre · Sonidos · Mar de fondo · Luz · Auto · Día · Noche · Idioma · Conexión · Rápida · Oculta, a veces más lenta · Avisarme de versiones nuevas · Más ajustes · Calidad de imagen · Alta · Media · Baja · Faro propio · Puerto fijo · Quitar Burbuja de esta PC | Your name · Sounds · Sea in the background · Light · Auto · Day · Night · Language · Connection · Fast · Hidden, sometimes slower · Tell me about new versions · More settings · Image quality · High · Medium · Low · Your own lighthouse · Fixed port · Remove Burbuja from this PC |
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
| YaAlojan | {dato} llegó primero. | {dato} got there first. |
| JuegoTarda | {dato} tarda en abrir. Mientras tanto, puede alojar otra persona. | {dato} is taking a while to open. Meanwhile, someone else can host. |
| ArchivoNoSirve | Ese archivo no es de un juego que se pueda abrir, o ya no está. | That file isn’t from a game that can be opened, or it’s gone. |
| NoEmpezo | No empezó: falta {dato}. | It didn’t start: {dato} is missing. |
| CerroLaPartida | {dato} cerró la partida. | {dato} closed the match. |
| SeCortoLaPartida | Se cortó la conexión con la partida de {dato}. | You lost the connection to {dato}’s match. |
| OtroJuego | Ese no es el juego de esta partida, o es de otra región. | That isn’t this match’s game, or it’s from another region. |
| CapsulaNoSirve | Esa cápsula tiene un error: {dato}. | That capsule has a problem: {dato}. |
| CapsulaPesada | Esa cápsula pesa más de 250 KB y así no se puede mandar. | That capsule is larger than 250 KB, too big to send. |
| CapsulaFallo | El servidor de la cápsula se cayó. | The capsule’s server crashed. |
| PuenteNoSirve | Ese faro no contesta. | That lighthouse isn’t responding. |
| NoSeGuarda | No se pudo guardar en el disco. Lo sigo intentando. | Couldn’t save to disk. Still trying. |
| Interno | Algo salió mal. Vuelve a intentarlo. | Something went wrong. Try again. |

## Movimiento

Resortes, no curvas fijas, para lo que tiene cuerpo (burbujas, hojas, botones); fundidos cortos para el texto. Hoja: entra en
.38 s creciendo desde su botón (.86→1) y sale en .16 s. Tarjeta de visita .40 s. Avisos .34 s. Botón presionado .08 s. Los
renglones de una hoja entran escalonados cada 25 ms, sin pasar de 200 ms. Una cápsula se asoma en .16 s con el ratón encima, va a su burbuja y vuelve a
su tapa en .40 s, y el vaho de la que no tiene su juego se va en .45 s. Si el sistema pide menos movimiento: sin
flotación, sin paralaje y todo aparece en su sitio.

El vidrio de una cápsula es el mismo de un lugar a otro: al abrir su hoja viaja desde donde se tocó, en los mismos .38 s, por delante de lo que se lee y
sin desvanecerse, y al usarla vuela a la pastilla en .95 s (ver «Usar una cápsula»). De regreso no viaja. La que se asoma en una tarjeta de visita sube
.10 s después que ella.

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
| invitación | Invitación o solicitud, me comparten una cápsula o alguien más aloja | Tres notas que preguntan |
| inflar | Abrir la burbuja | Aire que crece, membrana que se tensa y un acorde |
| jugar | A jugar | Arpegio que se abre en acorde |
| reventar | La burbuja revienta | Pop blando y gotas que caen |
| error | Algo no se pudo | Bup que se hunde, con el peso en 330 Hz para que se oiga en una laptop |
| zambullida, superficie | Página y video | Entrar al agua y salir de ella |

Sonoridad de los 400 ms más fuertes (filtro K de ITU-R BS.1770) y pico real: avisos (invitación, toque, jugar, inflar) -23 LUFS y
-6 dBTP; presencia (entrar, salir, listo, mensaje, reventar, error) -26 y -8; toques (gota, hoja, cambio, despertar) -31 y -12;
ambiente -40 y -24. En un parlante que no baja de 300 Hz, ninguno de la aplicación pierde más de 2 dB.

**Nada suena doble.** Abrir una hoja con un toque suena a hoja y no a gota; un interruptor, a su cambio. Al usar una cápsula la gota no suena con el
dedo, sino cuando el vidrio toca el agua. Si alguien queda agregado y despierta en
el mismo segundo, suena una vez; que despierte no calla la invitación que llega justo después. Al entrar a una burbuja con gente suena inflar y nada
por quienes ya estaban o ya estaban listos; al reventar la mía, reventar y nada por cada quien. Lo que digo yo suena a gota; lo que me dicen, a
mensaje. Cuando alguien empieza a alojar llega también «a jugar»: suena una vez, a invitación si es otra persona y a jugar si soy yo. Lo que hace alguien suena
del lado en que se ve su burbuja.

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

Todo se puede hacer con teclado: `Tab`, `Enter`, `Esc`, flechas en opciones, juegos y cápsulas. Foco visible mientras lo último que lo
movió fue una tecla: anillo de 3 en agua honda a 3 de distancia, y a 4 del aro de lo elegido. Donde algo se desplaza, la vista sigue al foco.
Al cerrar una hoja sin el ratón, el foco vuelve a donde estaba, salvo al botón
del centro si ya hace otra cosa: recién elegido el juego, un `Enter` de más no lo abre. Si una hoja releva a otra, el foco pasa a su título. Cada pieza tiene nombre para lectores de pantalla, y lo que dice la gente se
anuncia solo: «Nombre: texto». Zonas de toque de 44 o más, y un toque lento cuenta igual.
