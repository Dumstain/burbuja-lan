# Los videos de Burbuja LAN

El guion del `trailer` es el del primero: se va a rehacer como una presentación de lo que hace el programa, y por ahora la página no lo enseña.

Cinco videos, y todos son la aplicación de verdad: la misma interfaz y la misma escena, dibujadas cuadro por cuadro por el estudio
(`crates/app/src/estudio.rs`), con el motor de ejemplo (`mentira`) y un cursor que toca los botones reales. Nada se finge en un editor: si un
botón no sirve, el video no sale.

| Video | Dura | Tamaño | Dónde va |
|---|---|---|---|
| `trailer` | 46.06 s | 1920×1080, 60 cuadros, con sonido | la página («Ver el video») y el repositorio |
| `casa` | 11 s, en bucle | 1770×1140, 30 cuadros, mudo | página, «Tus amigos están ahí»; un pedazo, en el README |
| `casa-telefono` | 11 s, en bucle | 1080×1080, 30 cuadros, mudo | lo mismo, en pantallas de 860 px o menos |
| `escudo` | 8 s, en bucle | como `casa`; la página enseña solo el centro, 646 puntos de ancho | página, «Se ve tu juego» |
| `capsula` | 12 s, en bucle | como `escudo` | página, «Cápsulas» |

Los cinco salen en español y en inglés. Los cortos pesan 1.5 MB o menos cada uno; el trailer, menos de 20 MB.

## Reglas de cámara

- **Una sola toma.** Nunca hay corte. La cámara se desliza, se acerca y se aleja con curvas de aceleración suave (mínimo tirón), sin rebotes.
- La interfaz se dibuja en un lienzo más ancho de lo que se ve (de 1600×900 a 2400×900 puntos en el trailer) y la cámara es un recorte de ese lienzo,
  hecho en la tarjeta gráfica, siempre con detalle de sobra: nunca se amplía por encima de un píxel por píxel.
- Dos clases de toma. **Mar**: solo la escena y los rótulos de cada persona; la orilla y el techo se retiran, la burbuja queda a la derecha y el
  título a la izquierda. **Mano**: la interfaz completa y el cursor, sin título. El Escudo va en medio: en cuanto se abre su hoja se retiran la orilla y
  los letreros, y quedan la hoja a la derecha y el título a la izquierda.
- **Títulos**: Commissioner peso 300, 104 px sobre 1080 de alto, interlineado 1.08, dos o tres renglones, alineados a la izquierda a 132 px del borde,
  con el centro al 45 % de la altura: más abajo descansan sobre la isla. Tinta de día, `#f2fbff` de noche, con la niebla de los rótulos detrás para que se lean. Entran en .55 s (aparecen y suben 14
  px) y salen en .35 s. Todo el renglón a la vez: nada de letra por letra.
- **Cursor**: una flecha blanca de 34 px con sombra y filo de agua. Se mueve en arco leve, frena antes de tocar, se encoge a .88 al presionar y deja una
  onda, que se va con él. Ningún clic dura menos de .12 s. Desaparece si pasa 1.5 s sin uso. En los cortos nunca tapa lo que hay que leer: toca cada botón
  por abajo de su texto, y entra, espera y sale por donde no hay letras.
- El tiempo de lectura manda: un título se queda por lo menos 2.4 s completo.

## Trailer

La música (`herramientas/video/musica.py`) va a 84 pulsos por minuto; un compás dura 2.857 s. Los golpes de imagen caen en el pulso. Los sonidos son los que
la aplicación pide: el estudio los apunta con su segundo exacto y `mezclar.py` los pone en la música, que está en el mismo tono.

| Segundo | Compás | Toma | Qué pasa | Título |
|---|---|---|---|---|
| 0.00 | 1–2 | mar | Fundido desde blanco. Amanece un mar vacío, el anillo apagado. Mi burbuja flota sola. La cámara se acerca muy despacio. | **¿Te acuerdas / de jugar todos / en la misma casa?** (0.9 a 5.3) |
| 5.71 | 3–4 | mar | La cámara se abre y aparecen las boyas: mis amigos, dormidos sobre el agua. Despiertan uno por uno en 7.14, 8.57, 9.29 y 10.71: su foto se enciende y suben goteando. | **Tus amigos / ya no viven / a la vuelta.** (6.1 a 10.5) |
| 11.43 | 5–6 | mano | La cámara llega de frente y a los 12.1 suben la orilla y el techo: se ve la ventana entera, de botón a botón. El cursor entra, la cámara lo sigue hacia el botón. Encima del gel a los 15.0; lo aprieta en 16.43. | |
| 17.14 | 7–8 | mar | **Justo en el golpe** la burbuja crece desde mí, salpica y se enciende el anillo; la cámara retrocede empujada por ella. Entran tres amigos en 18.57, 20.00 y 21.43: la membrana ondula y se prende su hilo. | **Una burbuja. / La misma red.** (17.9 a 22.4) |
| 22.86 | 9 | mano | «Elegir juego», se abre la hoja, elige Left 4 Dead 2 (24.29). La cápsula aparece dentro de la burbuja. Tres campanitas: listos. | |
| 25.71 | 10–11 | mano→mar | Clic en «Alojar» en el golpe. La luz corre por los hilos. Dos dichos: «Ya los veo» y «Yo también». | **Abren el juego / y ahí están.** (26.38 a 29.7) |
| 30.00 | 11–12 | mano | La música se queda en el aire. «Escudo»: la cámara se acerca a la hoja, que queda a la derecha. El cursor recorre la lista; pasa de «1 intento detenido» a «2 intentos detenidos». Abajo: «Siguen cerrados: Impresora de la casa, Música en la red». | **Se ve / tu juego, / no tu PC.** (30.85 a 34.25) |
| 34.29 | 13–14 | mar | La hoja se cierra y **cae la noche** en dos segundos: aurora, estrellas y el anillo reflejado en el agua. La burbuja brilla llena de gente. Entra el último, el que faltaba. | **Con los / de siempre.** (35.4 a 39.4) |
| 40.00 | 15 | mar | La cámara se aleja y sube. La burbuja queda chica y al centro; debajo, la marca «burbuja lan» como va en el techo (150 px; «lan» más ligera y del color del agua), y a los 41.0: «Gratis. Sin cuentas. Windows y Linux.» y la dirección, burbujalan.com. | |
| 45.10 | cola | | La burbuja revienta con su pop, las gotas caen, y todo se funde a la noche. | |

Dos cuidados: la primera imagen tiene que servir como portada quieta, y con el sonido apagado se tiene que entender todo.

## Los cortos

Empiezan y terminan en el mismo estado, con un fundido de .5 s entre el final y el principio para que el bucle no brinque. Ese fundido es
lo último de la grabación, y comprimido llega borroso al último cuadro. Por eso el archivo de la página empieza un instante después del cero, lo de
antes va al final (`gira`, en `pagina/herramientas/video.mjs`) y la cola lleva más calidad: da la vuelta con la imagen quieta y nítida.

En la burbuja cada quien flota a su aire, y el fundido enseñaría dobles las caras y los nombres. Por eso `escudo` se junta a media vuelta, con la hoja abierta
encima y sin la mano: se graba del segundo 6.4 al 14.4 de su guion, que da la vuelta cada 8, y su archivo empieza en el 8.1. Una prueba compara los dos lados del
fundido.

**casa.** Tres amigos despiertos (una con su burbuja abierta) y dos dormidos. A los 1.2 despierta Inés. A los 2.6 el cursor va al gel; clic en 3.4; la burbuja
crece. A los 5.2 toma a Diego, que espera afuera, y lo arrastra adentro; lo suelta en 6.8 y su hilo se enciende. A los 7.8 toca Marisol: «Dejar
pasar». Última imagen: los cuatro adentro.

**casa-telefono.** El mismo guion en una ventana angosta, de 720×720 puntos. En un teléfono, la ventana de siempre completa se ve diminuta, y recortada
al centro deja afuera lo que cuenta: a Diego esperando, la mano que va por él y el «Dejar pasar» de Marisol.

**escudo.** Sala con juego en marcha: lo aloja Camila, con su casita. Clic en «Escudo» a los .8; la hoja nace desde su botón. El cursor baja por la orilla derecha, junto a cada renglón
y sin tapar ninguno; al final de la hoja, «Siguen cerrados: Impresora de la casa, Música en la red». A los 4.6, «Probar la red», y el cursor se va; a los 5.6, «Te oyeron: Marisol,
Diego, Bruno». Vuelve para cerrarla en 7.45.

**capsula.** Burbuja con tres amigos y sin juego. El cursor sube desde abajo de la ventana con el archivo `tanques.burbuja`. Se abre «Suéltala y la miramos por dentro», y lo deja justo donde la
hoja lo enseña: entre la tapa y el vaso. Lo suelta en 1.6. «¿Instalar Tanques?» se queda más de tres segundos, para leer qué hace y qué no puede hacer; clic en «Instalar» a los 4.8. De cerca, «Usar en mi
burbuja» a los 6.1, y el cursor se quita: la cápsula baja al agua, sube a la burbuja y se abre en dos para dejar el juego, sin nada que la tape. El botón grande ya dice «Alojar». A los 7.65 toca el
juego y se abre «Cómo jugar Tanques»; a los 8.15 dice «Servidor listo». A los 8.9, «Compartir con todos»: «Se la mandé a Marisol, Diego, Bruno. Falta que acepten.» La conclusión llega en 10.6: «Ya la
tienen todos.» La aceptan los tres a la vez porque, de uno en uno, la frase cambiaría tres veces y no se leería ninguna. «Compartida. También le llega a quien entre después.» solo sale si no hay nadie
más en la burbuja.

Las pruebas ensayan `escudo` y `capsula` completos en los dos idiomas, sin grabar: que cada clic encuentre su botón, y que cada frase se quede el tiempo que toma leerla.

## Los juegos

En los videos salen cuatro juegos reales, en este orden: **Left 4 Dead 2**, Minecraft, Warcraft III y Blur. El que se juega es siempre Left 4 Dead 2: su cápsula
es la única de las cuatro que abre el juego ya conectado. Tanques es inventado: es el ejemplo de cápsula de la comunidad en la página. El del video de
presentación es «Minecraft con mods», hecha por Camila: lo que enseña la hoja al instalarla es lo que saldría con un archivo de verdad. Las pruebas del programa
siguen con sus nombres inventados (`crates/mentira`); el cambio se hace en `director.rs`.

Las portadas oficiales son de sus dueños y no van en el repositorio. Entran al grabar, desde la carpeta que diga `BURBUJA_PORTADAS`, con estos nombres:
`left-4-dead-2`, `minecraft`, `warcraft-iii` y `blur` (jpg, png o webp). Sin la variable salen las nuestras, de `pagina/src/caratulas/`; así se graba lo que sí vive
en el repositorio. La hoja enseña las portadas a 3 por 4: la que es más ancha pierde solo del lado izquierdo, porque a la derecha lleva su nombre.

## Las pantallas de la presentación

El video de presentación pone la aplicación sobre placas de vidrio. Sus pantallas salen de aquí (`crates/app/examples/video/presentacion.rs`), con el segundo del
video como reloj y sin cursor:

```
BURBUJA_PORTADAS=<carpeta> cargo run --release -p app --no-default-features --features estudio --example video -- toma-juegos es <carpeta>
```

`toma-…` deja `<carpeta>/<es|en>/<nombre>/%05d.jpg` (el número es el segundo × 60), un `LISTA` vacío al terminar y, en `<carpeta>/toques.json`, el centro de cada
botón que se tocó: `abrir` (deja también `sala`), `sala-marisol`, `sala-diego`, `sala-bruno`, `invitar`, `recibe`, `juegos`, `juegos-vacia`, `jugar`,
`jugar-marisol`, `jugar-diego`, `escudo`, `capsula` y `conexion`. `foto-…` deja una imagen: `noche`, `perfil`, `dieciseis`, `probar`, `conexion`, `juegos` y
`juegos-vacia`. Con `desde hasta cada` al final solo saca cuadros para revisar. Dos cosas mandan sobre el guion porque así es la aplicación: el botón «Juegos» está
en la casa, no en la sala, y ni una pregunta, ni una hoja que releva a otra, ni un botón que cambia de palabras contestan en sus primeros .6 s.

`capsula` es la PC de Diego recién instalada, sin ninguna cápsula: suelta `mods.burbuja` en 28.625, «Instalar» contesta en 29.5 y «Usar en mi burbuja» en 30.25.

## Palabras en inglés

| Español | Inglés |
|---|---|
| ¿Te acuerdas / de jugar todos / en la misma casa? | Remember when / you all played / in the same house? |
| Tus amigos / ya no viven / a la vuelta. | Your friends / no longer live / next door. |
| Una burbuja. / La misma red. | One bubble. / The same / network. |
| Abren el juego / y ahí están. | Open the game, / and there / they are. |
| Se ve / tu juego, / no tu PC. | They see / your game, / not your PC. |
| Con los / de siempre. | With the / same old crew. |
| Gratis. Sin cuentas. Windows y Linux. | Free. No accounts. Windows and Linux. |
| Ya los veo · Yo también | I can see you · Me too |
| Tanques (`tanques.burbuja`) | Tanks (`tanks.burbuja`) |
| Minecraft con mods (`mods.burbuja`) | Modded Minecraft (`mods.burbuja`) |
| Impresora de la casa, Música en la red | Home printer, Music sharing |

En el inglés no queda nada en español: también se traducen las cápsulas y lo que se lee en el Escudo. Solo los nombres de la gente y de los juegos reales son los mismos.

## Cómo se hacen

`bash herramientas/video/grabar.sh CARPETA [NOMBRE...]` hace los diez de principio a fin. Por pasos:

```
cargo run --release -p app --no-default-features --features estudio --example video -- <trailer|casa|casa-telefono|escudo|capsula> <es|en> <carpeta>
python herramientas/video/musica.py musica.wav
cargo run --release -p sonido --example guardar_wav -- <carpeta de sonidos>
python herramientas/video/mezclar.py musica.wav <carpeta de sonidos> trailer-es.sonidos.json audio.wav
node pagina/herramientas/video.mjs <trailer|casa|casa-telefono|escudo|capsula> <es|en> <video> <segundo de la imagen fija>
python herramientas/video/clip.py casa-es.mp4 docs/imagenes/casa-es.webp
```

Las imágenes fijas, en el segundo de cada grabación: el trailer en 22.5 (tres amigos adentro y la mano sobre «Elegir juego»), `casa` y `casa-telefono` en 10.4, `escudo` en 0 (la hoja con quién te oyó)
y `capsula` en 11.2. Son lo único que ve quien pidió menos movimiento, así que enseñan cómo termina cada uno.

El clip del README es `casa` de 2.7 a 10.5: 820×528, 15 cuadros por segundo, 7.8 s, WebP animado de menos de 3 MB, uno por idioma.

El primer comando deja el video sin sonido en calidad casi perfecta y, al lado, `<nombre>.sonidos.json` con `[{ "segundo": 17.14, "sonido": "inflar" }, …]`. La mezcla queda a −16 LUFS
con picos de −1.5 dBFS o menos; los sonidos de la aplicación se oyen claros sin tapar la música.
