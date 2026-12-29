# Cómo ayudar

*English summary at the end.*

Sirve mucho probar Burbuja con juegos de verdad y contar qué pasó, hacer [cápsulas](docs/capsulas.md), mejorar los textos y
arreglar fallas. Antes de un cambio grande, abre una incidencia y lo platicamos. Las fallas de seguridad van por
[otro camino](SECURITY.md).

## Compilar y probar

Hace falta [Rust](https://rustup.rs); la versión la fija `rust-toolchain.toml`. En Windows, Rust pide además las herramientas de C++ de
Visual Studio («Desarrollo para el escritorio con C++»). En Debian y Ubuntu, primero `sudo bash herramientas/linux-dependencias.sh`. Los
guiones de `herramientas/` usan Python 3; en Linux la orden es `python3`.

```sh
cargo run -p app                                      # abrir Burbuja
cargo test -p red                                     # probar una pieza (o --workspace para todas)
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
python herramientas/probar_herramientas.py            # si tocas herramientas/, paquete/ o pruebas/
```

Para abrir la página en tu computadora hace falta [Node](https://nodejs.org) 22.12 o más nuevo:

```sh
cd pagina
npm ci
npm run dev
```

Cómo está hecho todo, y por dónde empezar a leer: [docs/README.md](docs/README.md).

No corras `crates/adaptador/examples/prueba_real` en tu computadora: en Windows instala y quita un controlador, en Linux
pone reglas en el firewall, y está hecha para una máquina desechable. El flujo «Tarjeta de red» de GitHub la corre.

## Reglas

- Código y comentarios en español sencillo. Lo que lee o escribe quien hace una cápsula va en inglés: claves, API, ejemplos y
  `check-capsule`. Comentarios solo donde el código no se explica solo. Sin código muerto. Procura que un archivo no pase de unas
  600 líneas.
- Lo que llega de otra persona o de otro proceso es basura hasta comprobarlo: largos acotados antes de reservar memoria, sin
  `unwrap` ni índices sin comprobar sobre datos ajenos.
- Nunca se escribe una IP real en pantalla, en registros ni en informes.
- Sin telemetría ni cuentas, y nada nuevo nuestro en internet: solo la página, el servicio que reparte pases del faro cercano, y un
  puente con su directorio que puede faltar sin que nada deje de funcionar.
- La ventana y el motor nunca piden permisos de administrador.
- Las pruebas comprueban comportamiento, incluidos los casos malos.
- Dependencias: pocas, de crates.io, mantenidas y con licencia permisiva (o MPL-2.0 sin modificar);
  `python herramientas/licencias.py` lo comprueba. No copies código GPL, LGPL ni MPL.
- No subas rutas de tu computadora, nombres reales, claves ni enlaces de sala.

Al mandar un cambio aceptas que se publique con la [licencia MIT](LICENSE) del proyecto.

## Publicar una versión

Para quien mantiene: corre el flujo «Actualizar en Windows» y espera a que salga en verde. Después sube `version` en `Cargo.toml`, empuja la etiqueta `vX.Y.Z` y revisa el release en borrador que arma el
flujo «Publicar». Baja su `release.json`, fírmalo y sube la firma al borrador:

```sh
cargo run -p app --example firmar -- firmar release.json ARCHIVO_DE_LA_LLAVE    # deja release.json.firma
gh release upload vX.Y.Z release.json.firma
```

Publícalo después y corre «Actualizar en Windows» solo con la sección `publicada`: el archivo que ya tiene la gente se pasa al que acabas de publicar. Luego
copia su `release.json` a `pagina/src/datos/`. Sin la firma, a nadie le llega el aviso de que hay una versión nueva; con el
`release.json` cambiado después de firmarlo, tampoco.

La llave se crea una sola vez, fuera de cualquier repositorio, con `cargo run -p app --example firmar -- nueva ARCHIVO`. La pública que enseña va en `LLAVES`, en
`crates/app/src/novedad/firma.rs`. La privada nunca se sube a ningún lado, tampoco a los secretos de GitHub: guarda una copia fuera de tu PC. Si se
pierde, las versiones que ya están en uso dejan de avisar y hay que bajar la siguiente a mano.

La primera vez, al hacer público el repositorio, enciende **Settings → Advanced Security → Private vulnerability reporting** y, antes
de anunciar, abre desde otra cuenta el enlace de [SECURITY.md](SECURITY.md): es el único camino para avisar de una falla.

## In English

Bug reports with real games, [capsules](docs/capsules.md), translations and fixes are welcome. Open an issue before a
large change; report security problems [privately](SECURITY.md). Code and comments are in plain Spanish, except what
capsule authors read or write, which is in English; issues and pull requests may be in English. You need Rust; on Windows,
also the Visual Studio C++ build tools; on Debian and Ubuntu, run `sudo bash herramientas/linux-dependencias.sh` first and
have `python3`. Run `cargo fmt`, `cargo clippy ... -D warnings` and the tests. Do not run
`crates/adaptador/examples/prueba_real` on your own PC: it installs and removes a driver on Windows, adds firewall rules
on Linux, and is meant for a disposable machine. The website is in `pagina/` (`npm ci`, `npm run dev`, Node 22.12 or
newer). Treat remote data as hostile, never log real IP addresses, add no telemetry, and use only permissively licensed
(or unmodified MPL-2.0) dependencies. Contributions are released under the MIT license.
