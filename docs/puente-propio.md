# Poner un faro propio (un puente)

En la aplicación, la página y el README un puente se llama **faro**: es lo mismo. Aquí se dice puente, como en el código y en
`iroh-relay`.

Todo lo pone un solo archivo, [arranque.sh](../herramientas/faro/arranque.sh), al crear la máquina: nadie tiene que entrar a
escribir órdenes. Cada vez que cambia, [GitHub lo instala de verdad](../.github/workflows/faro.yml) en máquinas nuevas de 1
procesador y 1 GB (Ubuntu 24.04 y Debian 13), hace que dos extremos se encuentren por él, le mata los procesos, lo reinicia, le
corta la luz, le agota los datos del mes y le renueva el certificado. El nuestro funciona así desde el 28 de diciembre de 2026.

## Para qué sirve

Casi siempre las computadoras se conectan directo y el puente solo las presenta. Cuando no se puede (algunos routers o
proveedores), o cuando alguien tiene su conexión en Oculta, todo el juego pasa por el puente. Burbuja usa los puentes públicos de
n0, que son gratis pero sin garantía, y además el suyo, `mx1.faros.burbujalan.com`, en la Ciudad de México: si uno de los dos
falta, sigue con el otro. No hace falta poner nada para jugar. Uno tuyo y cercano puede dar menos retraso.

## Cuánto cuesta y qué arriesgas

- **5 USD al mes** en Vultr (diciembre de 2026): 1 procesador, 1 GB de memoria y 25 GB de disco. Se cobra por hora y nunca más de
  eso al mes. Pide tarjeta. **Apagada también cobra**: solo deja de cobrar si la destruyes.
- **Los datos no pueden costar de más**: la máquina lleva la cuenta y se frena sola ([abajo](#el-gasto-de-datos)).
- **El nombre del puente queda a la vista.** Va en el directorio público y en lo que se le manda a la sala, así que lo puede
  leer quien tenga el número, la llave o el enlace de cualquiera del grupo, sin ser su amigo. Ese nombre lleva a la IP de la
  máquina: **no pongas el puente en tu casa si quieres que no se sepa tu IP**. La conexión en Oculta no lo tapa. La ficha no se
  publica.
- **Sin ficha lo puede usar cualquiera** que sepa el nombre, no solo Burbuja, y ante el proveedor respondes tú. Para tu grupo, con ficha.
- **El dueño del puente puede ver** las IP de quienes lo usan, las horas y cuánto mandan. No ve lo que mandan: va cifrado de una
  punta a la otra. Tal como se instala aquí, no apunta nada de eso.
- Por un puente los datos viajan sobre TCP: si la conexión pierde paquetes, el juego da tirones.
- El certificado lo da Let's Encrypt; al instalarlo aceptas [sus condiciones](https://letsencrypt.org/repository/).

## Ponerlo

Hace falta un nombre que puedas apuntar a la máquina: un subdominio tuyo o uno gratuito (por ejemplo de
[DuckDNS](https://www.duckdns.org)).

1. En [Vultr](https://console.vultr.com), **Compute → Create Instance**. Trae elegido lo caro: cambia **Plan** a **Shared CPU**, en
   **Plan Selection** elige **vc2-1c-1gb** y en **Location** la ciudad más cercana a tu grupo. Luego, **Configure**.
2. En **Operating System**, **Ubuntu 24.04 LTS x64**. Quita **Automatic Backups**: cuestan más y aquí no hay nada que guardar.
3. Enciende **Cloud-Init User Data** y pega ahí lo que diga
   `bash herramientas/faro/para-pegar.sh <commit> NOMBRE=faro.tu-dominio.org FICHA=si DIRECTORIO=no`: cuatro renglones que bajan
   arranque.sh de ese commit, comprueban que sea el mismo y lo corren. También sirve pegarlo entero, con esos valores ya cambiados
   arriba. Luego, **Deploy**.
4. Apunta tu nombre a la IP que le tocó, con un registro **A**. En Cloudflare, con la nube en gris: por su nube no pasa. Puede ser
   una hora después: la máquina espera.

A los dos o tres minutos de que el nombre apunte bien, se enciende. Para comprobarlo desde tu computadora:

```sh
bash herramientas/faro/revisar.sh faro.tu-dominio.org
```

En cualquier otro Ubuntu o Debian que no uses para nada más es lo mismo, como root:

```sh
bash arranque.sh NOMBRE=faro.tu-dominio.org FICHA=si DIRECTORIO=no
```

Cierra todos los demás puertos, **también el de SSH**: se entra por la consola que da el proveedor. Si la tuya no tiene, añade
`SSH=si`. Todo lo que se puede cambiar está al principio de arranque.sh.

## Lo que deja puesto

| Puerto | Qué hay |
|---|---|
| 443/tcp | el puente (`iroh-relay`) |
| 7842/udp | el puente le dice a cada quien cómo se ve desde fuera |
| 8443/tcp | el directorio (`iroh-dns-server`), solo por HTTPS: `https://nombre:8443/pkarr` |
| 80/tcp | nadie, salvo unos segundos cada dos meses, cuando se renueva el certificado |

- Los dos programas son los que publica n0; si su suma no coincide, no instala nada. Corren sin privilegios, encerrados por systemd,
  y se levantan solos. **No apuntan la IP, la llave ni el nombre de nadie.** El directorio guarda lo que cada quien anunció (su llave
  y su puente) hasta 7 días.
- Cada minuto, `faro.timer` cuenta los datos, pide el certificado si falta y comprueba que los dos contesten; al que se trabe, lo
  reinicia.
- Cada persona puede mandar 1 MB/s. En el puente caben 3,000 a la vez y entran 200 por segundo; desde una misma IP, 300 y 10. Al
  directorio, cada IP puede escribirle una vez cada 4 segundos.
- El certificado y las actualizaciones de seguridad se ponen solos. Si hay que reiniciar, es a las 4:30, hora de México.

## El gasto de datos

Vultr solo cobra **lo que sale de la máquina a internet**; [lo que entra es
gratis](https://docs.vultr.com/support/platform/billing/how-is-bandwidth-usage-calculated). Un puente manda lo mismo que recibe, así que
cada byte que pasa por él cuenta una vez.

- **Quien juega directo** no gasta: solo la presentación, unos KB.
- **Quien juega por el puente** gasta lo que manda. Un juego de 30 KB/s sale en unos 50 con lo que envuelve a cada paquete: casi 0.2 GB
  por persona y hora. El mes alcanza para unas 10,000 horas.
- **Quien solo tiene Burbuja abierta** gasta unos 200 MB al mes si no la cierra nunca, por el directorio; quien además está en una
  sala, o se queda en este puente porque falla el público, 500 más.

Cada cuenta de Vultr recibe **2 TB gratis cada mes**, y aparte el TB de la máquina, [que se va ganando hora por
hora](https://docs.vultr.com/support/platform/billing/how-are-bandwidth-caps-calculated). La máquina lleva la cuenta, aunque se
reinicie, y se queda dentro de lo gratis:

1. Al llegar a **1,900 GB** baja el tope de cada persona a 40 KB/s: alcanza para presentarse y para un juego ligero.
2. Si aun así llega a **2,000 GB**, se apaga. Burbuja sigue con los públicos.
3. **El día 1** vuelve a lo normal.

Si Vultr quitara lo gratis, lo peor serían unos 20 USD en un mes: [lo que se pase cuesta 0.01 USD por
GB](https://docs.vultr.com/support/platform/billing/what-is-the-bandwidth-overage-rate). Con otro proveedor, o si tienes más máquinas en
la misma cuenta, baja esos dos números (`TOPE_GB` y `CORTE_GB`, arriba en arranque.sh).

## Cuánta gente aguanta

Medido con extremos de iroh de verdad, a 50 ms de distancia y con el procesador igualado al de Vultr, que es compartido y no siempre
va igual: por eso hay intervalos. Los tres casos están en las corridas 52443535911, 52446863884 y 52449069722 de GitHub, que lo
repite cada vez que algo cambia.

| Al mismo tiempo | Procesador | Qué se nota |
|---|---|---|
| 500 conectados sin jugar | 4 % | nada |
| 2,000 conectados sin jugar | 17 % | nada |
| y además **50 jugando por el puente** | 65 a 95 % | 5 a 55 ms más de retraso |
| y además 100 | lleno | de 160 ms a 3 segundos más: ya se siente |
| y además 200 | lleno | tirones, y hay quien se desconecta; al aflojar, vuelven solos |
| 8,000 que quieren entrar | 30 % | entran 3,000 y se quedan; a los demás se les dice que no |

- **Quien juega directo** cuenta solo como conectado. Quien no está en una sala, ni eso: su puerta vive en los puentes de n0. Los
  conectados de la prueba son puertas, que cada poco abren otra conexión para medirse: es el peor caso, con n0 caído y todos en este.
- Lo que se acaba es el procesador. La memoria no: en el peor momento quedaron 298 MB libres. Los archivos abiertos tampoco: cada
  persona es uno, y caben 65,536.
- Si se muere el puente con todos adentro, a los 37 segundos ya volvieron.

## Usarlo en Burbuja

La ficha la inventa la máquina: entra por la consola de tu proveedor (en Vultr, **View Console**, usuario `root` y la contraseña que
sale en la página de la máquina) y escribe `faro`. Te da la dirección completa.

En **Tú → Más ajustes → Faro propio** escriban todos la misma, con la ficha delante de la arroba:

```
https://TU-FICHA@tu-nombre.duckdns.org
```

- **Todo el grupo** tiene que ponerlo: Burbuja no se conecta a un puente ajeno que no hayas escrito tú, para que nadie pueda
  usar uno para averiguar tu IP.
- La ficha es la llave del puente. Mándala por privado y no la subas a ningún sitio. Si se filtra, haz otra máquina.
- Comprueba que está cerrado: con una ficha mal escrita, Burbuja debe decir que el faro no contesta.
- Para volver a los públicos, deja la casilla vacía.

El directorio que convierte un número en una persona sigue siendo el público de n0. El nuestro no se usa con un puente propio.

## Apagarlo, cambiarlo y saber cómo está

- **Apagar el nuestro** es quitar su nombre en Cloudflare, y encenderlo, ponerlo: Burbuja no necesita otra versión. Quien ya estaba
  conectado sigue hasta que cierre. Para dejar de pagar hay que destruir la máquina.
- **Actualizarlo**, o cambiar algo: en Vultr, dentro de la página de la máquina, pon el texto nuevo en **User-Data** y toca
  **Update**; luego, el icono **Server Reinstall**, arriba a la derecha. Borra todo y [conserva la
  IP](https://docs.vultr.com/reference/vultr-cli/instance/reinstall); mientras vuelve, Burbuja usa los públicos. La cuenta del mes
  empieza de cero. No más de 5 veces en una semana: Let's Encrypt no da más certificados para el mismo nombre. Así cambiamos el nuestro el
  29 de diciembre de 2026, en unos minutos. **El commit que diga el texto tiene que seguir en GitHub**: al reinstalar se baja otra vez de
  ahí. El del nuestro cuelga de la rama `prueba/maquina-lista`; no la borres mientras la máquina tenga ese texto.
- **Desde fuera**, `revisar.sh`. GitHub lo corre una vez al día con el nuestro, y si algo está mal le avisa por correo a quien mantiene
  el repositorio. Para ver además que dos extremos se encuentren por él:
  `gh workflow run faro.yml -f nombre=mx1.faros.burbujalan.com`.
- **Desde la consola**, `faro` dice cómo está todo y cuánto va del mes.
