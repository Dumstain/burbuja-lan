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
  onda. Ningún clic dura menos de .12 s. Desaparece si pasa 1.5 s sin uso.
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
| 22.86 | 9 | mano | «Elegir juego», se abre la hoja, elige Carrera Lunar (24.29). La cápsula aparece dentro de la burbuja. Tres campanitas: listos. | |
| 25.71 | 10–11 | mano→mar | Clic en «Jugar Carrera Lunar» en el golpe. La luz corre por los hilos. Dos dichos: «Ya los veo» y «Yo también». | **Abren el juego / y ahí están.** (26.38 a 29.7) |
| 30.00 | 11–12 | mano | La música se queda en el aire. «Escudo»: la cámara se acerca a la hoja, que queda a la derecha. El cursor recorre la lista; pasa de «1 intento detenido» a «2 intentos detenidos». Abajo: «Siguen cerrados: Impresora de la casa, Música en la red». | **Se ve / tu juego, / no tu PC.** (30.85 a 34.25) |
| 34.29 | 13–14 | mar | La hoja se cierra y **cae la noche** en dos segundos: aurora, estrellas y el anillo reflejado en el agua. La burbuja brilla llena de gente. Entra el último, el que faltaba. | **Con los / de siempre.** (35.4 a 39.4) |
| 40.00 | 15 | mar | La cámara se aleja y sube. La burbuja queda chica y al centro; debajo, la marca «burbuja lan» como va en el techo (150 px; «lan» más ligera y del color del agua), y a los 41.0: «Gratis. Sin cuentas. Windows y Linux.» y la dirección, burbuja-lan.pages.dev. | |
| 45.10 | cola | | La burbuja revienta con su pop, las gotas caen, y todo se funde a la noche. | |

Dos cuidados: la primera imagen tiene que servir como portada quieta, y con el sonido apagado se tiene que entender todo.

## Los cortos

Empiezan y terminan en el mismo estado, con un fundido de .5 s entre el final y el principio para que el bucle no brinque. Ese fundido es
lo último de la grabación, y comprimido llega borroso al último cuadro. Por eso el archivo de la página empieza un instante después del cero, lo de
antes va al final (`gira`, en `pagina/herramientas/video.mjs`) y la cola lleva más calidad: da la vuelta con la imagen quieta y nítida.

**casa.** Tres amigos despiertos (una con su burbuja abierta) y dos dormidos. A los 1.2 despierta Inés. A los 2.6 el cursor va al gel; clic en 3.4; la burbuja
crece. A los 5.2 toma a Diego, que espera afuera, y lo arrastra adentro; lo suelta en 6.8 y su hilo se enciende. A los 8.2 toca Marisol: «Dejar
pasar». Última imagen: los cuatro adentro.

**casa-telefono.** El mismo guion en una ventana angosta, de 720×720 puntos. En un teléfono, la ventana de siempre completa se ve diminuta, y recortada
al centro deja afuera lo que cuenta: a Diego esperando, la mano que va por él y el «Dejar pasar» de Marisol.

**escudo.** Sala con juego en marcha. Clic en «Escudo» a los .8; la hoja nace desde su botón. El cursor baja por los renglones sin tocar nada; al final de la hoja, «Siguen cerrados: Impresora de la casa, Música en la red». A los 4.6, «Probar la
red»; a los 5.6, «Te oyeron: Marisol, Diego, Bruno». Se cierra en 7.3.

**capsula.** Sala abierta sin juego. El cursor trae el archivo `tanques.burbuja` desde fuera de la ventana y lo suelta. Se abre «¿Instalar Tanques?» con lo que pide; se
queda dos segundos para que se lea; clic en «Instalar» a los 4.8. En la hoja de juegos, «Usar en mi burbuja» a los 6.7; la cápsula cae dentro de la burbuja, y al
tocarla se abre «Cómo jugar Tanques». A los 8 dice «Servidor listo», y la hoja se queda tres segundos y medio: es la conclusión, y son dos pasos por leer.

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
| Carrera Lunar · Isla de Cubos · Fortaleza Polar | Moon Race · Cube Island · Polar Fortress |
| Tanques (`tanques.burbuja`) | Tanks (`tanks.burbuja`) |
| Impresora de la casa, Música en la red | Home printer, Music sharing |

En el inglés no queda nada en español: también se traducen los juegos inventados y lo que se lee en el Escudo. Solo los nombres de la gente son los mismos.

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

Las imágenes fijas: el trailer en 22.5 (tres amigos adentro y la mano sobre «Elegir juego»), `casa` y `casa-telefono` en 10.3, `escudo` en 6.4 y `capsula` en 9. Son lo único que ve quien
pidió menos movimiento, así que enseñan cómo termina cada uno.

El clip del README es `casa` de 2.7 a 10.5: 820×528, 15 cuadros por segundo, 7.8 s, WebP animado de menos de 3 MB, uno por idioma.

El primer comando deja el video sin sonido en calidad casi perfecta y, al lado, `<nombre>.sonidos.json` con `[{ "segundo": 17.14, "sonido": "inflar" }, …]`. La mezcla queda a −16 LUFS
con picos de −1.5 dBFS o menos; los sonidos de la aplicación se oyen claros sin tapar la música.
