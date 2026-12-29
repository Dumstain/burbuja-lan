# El piloto

`crates/piloto` toca por la persona los botones del juego en red de Dolphin, el emulador de GameCube y Wii. Burbuja abre el Dolphin que ella ya tiene, y con dos toques
de quien aloja y uno de quien entra ya se está jugando.

## Qué hace

Entra por la accesibilidad del sistema, la puerta de los lectores de pantalla: UI Automation en Windows y AT-SPI en Linux.

1. Antes de abrirlo, `apuntar` le deja una lista con un solo juego en una carpeta de Burbuja, y `para_alojar` o `para_entrar` dan los argumentos: el apodo, la
   dirección, el puerto y el retraso.
2. `tomar` espera su ventana y reconoce en qué idioma está. Las palabras salen de los archivos de traducción de ese mismo Dolphin.
3. `alojar` abre la sala con ese juego y regresa cuando de verdad escucha en su puerto. `entrar` regresa cuando ve ahí a quien aloja.
4. `sala` lee la tabla: quiénes están y cómo va el juego de cada uno.
5. `retraso` cambia el de la sala abierta, en «Búfer»: quien llega después puede estar más lejos.
6. `empezar` espera a que estén todos y tengan el juego, toca el botón y comprueba que empezó.

## Qué no hace nunca

- No mueve el ratón ni escribe teclas.
- No le quita el frente a otro programa. En Windows, la partida nace detrás de Burbuja, donde ni se ve ni les hace caso a los botones: Burbuja le deja el lugar, una sola vez
  por partida. Y lo recupera de Dolphin cuando la sala ya está puesta y cuando la partida se acaba. Si la persona está en otra cosa se espera, y al minuto Burbuja ya no
  regresa sola. En Linux eso lo decide el escritorio.
- No toca otro programa: solo el proceso que se le da, y comprueba que siga siendo ese.
- No contesta lo que Dolphin pregunta o avisa. Se detiene y dice qué dice, para que conteste la persona.
- No toca nada por el lugar donde está. Si un botón no se llama como debe en ese idioma, o hay una ventana que no conoce, se detiene.
- No espera para siempre, y «Detener» se nota en menos de medio segundo.
- No escribe en el registro nombres, rutas ni direcciones. Lo que trae `Tropiezo::Pregunta` sí puede llevarlos: es para la pantalla.

Con cualquier tropiezo quedan los pasos a mano.

## Lo que hay que saber para usarlo

- En ese Dolphin solo se ve el juego de la sala, y hay que decirlo. Lo que pone Burbuja vale por esa vez, pero si la persona agrega o quita ahí una carpeta de juegos,
  Dolphin guarda esa lista corta en lugar de la suya. Al cambiar algo en la sala, también si es el retraso y lo hace Burbuja, guarda entre sus ajustes el retraso y el modo
  de red.
- A quien entró no se le cierra la ventana cuando la sala se acaba. `sala` lo nota enseguida si quien aloja la cierra, y a los 45 segundos si se le cae, que es lo que tarda
  Dolphin en darse cuenta. Para entrar a otra hay que cerrar esa ventana, o abrir otro Dolphin; mientras, `entrar` contesta `SalaDeAntes`.
  `sin_sala` dice cuándo ya no hay ninguna, y `se_corto`, si se acabó por la conexión y no porque la cerraran.
- Hasta la 2603a, Dolphin dice que el juego de todos está bien aunque a alguien le falte (`compara_bien`). Para esos se compara lo que trae escrito cada disco, que `disco` lee sin
  abrirlo. En los comprimidos que Burbuja no sabe leer (GCZ, WAD, NFS) y en los programas sueltos no se sabe, y así se dice.
- En Linux se abre con `dolphin::AMBIENTE`. Un Flatpak, además, necesita permiso para ver la carpeta del juego y la de Burbuja: se le da al abrirlo, para leer y solo por esa vez.

## Si Dolphin cambia sus ventanas

El piloto contesta `NoSeParece` con lo que faltó, sin tocar nada más, y la persona sigue a mano. A una ventana que no conoce la toma por una pregunta, y da lo que dice.
Para ver lo que lee en un Dolphin abierto:

    cargo run -p piloto --example piloto --features pruebas -- mirar --pid 1234

| Qué cambió | Dónde se arregla |
|---|---|
| Cómo se llama un botón, un menú o un estado del juego | `dolphin/palabras.rs`, como está en el código de Dolphin; la traducción sale sola |
| Una ventana, o una nueva que no pregunta nada | `cual` y `no_pregunta`, en `dolphin/maniobra.rs` |
| Los pasos | `dolphin/maniobra.rs` |
| Un argumento | `dolphin/abrir.rs` |

## Cómo se prueba

- `cargo test -p piloto --all-features` lo corre contra un Dolphin de mentira, con las tardanzas, los errores y las preguntas del de verdad. No abre nada.
- El flujo «Piloto» (`pruebas/piloto`) usa Dolphin de verdad y un programa casero propio; ningún juego comercial. `[corta]` son unas rondas y todos los tropiezos en
  Windows y en Linux; `[larga]`, lo mismo con veinte rondas y los Dolphin de antes; `[dos]`, parejas de máquinas por internet. Con la Burbuja de esa rama ya empaquetada:
  `[motor]`, parejas en las que ella sola lo hace todo y solo se le piden las órdenes de la pantalla; `[ventana]`, tocando sus botones y leyendo lo que lee la persona; y
  `[cruces]`, cuando no todos traen lo mismo: otra versión de Dolphin, uno que no compara los juegos, o la Burbuja 0.1.3 con la cápsula 0.2.2. Antes de publicar una
  versión se corren la larga y esas tres.
- En Linux son el paquete de Arch, el Flatpak y el AppImage, en X11 y en Wayland, pero con un escritorio mínimo: KDE y GNOME completos no se prueban.
- «Piloto, cada semana» hace la corta con el Dolphin más nuevo que haya salido. Corre los lunes; si falla, GitHub le manda un correo
  a quien puso ese archivo. Si el proyecto pasa 60 días sin cambios, GitHub la pausa y avisa: se vuelve a encender en la pestaña Actions.
- Cuando sale un Dolphin nuevo se agrega al final de `pruebas/piloto/dolphin.sha256`, y desde ahí las pruebas son con ese.
