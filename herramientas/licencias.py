"""Arma LICENCIAS.txt con todo lo ajeno que acaba dentro del ejecutable de Burbuja LAN.

    python herramientas/licencias.py --target x86_64-pc-windows-msvc --salida salida/LICENCIAS.txt

Falla si aparece una licencia que no sea permisiva o MPL-2.0 sin modificar (tal cual viene de crates.io), o si de algo no hay
texto. Solo usa la biblioteca estándar.
"""
import argparse, json, os, re, shutil, struct, subprocess, sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
TEXTOS = RAIZ / "paquete" / "licencias"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
# En orden de preferencia cuando se puede elegir: primero las que ya tenemos escritas en paquete/licencias.
PERMISIVAS = ["Apache-2.0", "Unlicense", "BSL-1.0", "MIT", "MIT-0", "0BSD", "CC0-1.0", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause",
              "Unicode-3.0", "Unicode-DFS-2016", "CDLA-Permissive-2.0"]
NOMBRE_DE_LICENCIA = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)([-_.].*)?$", re.I)
NO_SON_TEXTO = {".rs", ".py", ".js", ".sh", ".toml", ".json", ".yml", ".yaml", ".c", ".h"}
SIN_REVISAR = {"tests", "benches", "examples", "target", "fuzz"}


class Problema(Exception):
    pass


def evaluar(expresion, sin_modificar=True):
    """De una expresión SPDX, las licencias que elegimos cumplir; None si ninguna combinación nos sirve."""
    piezas = re.findall(r"\(|\)|[^\s()]+", (expresion or "").replace("/", " OR "))
    validas = PERMISIVAS + (["MPL-2.0"] if sin_modificar else [])
    pos = 0

    def toma(palabra):
        nonlocal pos
        if pos < len(piezas) and piezas[pos] == palabra:
            pos += 1
            return True
        return False

    def atomo():
        nonlocal pos
        if toma("("):
            r = o()
            if not toma(")"):
                raise Problema("paréntesis sin cerrar")
            return r
        if pos >= len(piezas) or piezas[pos] in (")", "AND", "OR", "WITH"):
            raise Problema("expresión cortada")
        nombre = piezas[pos]
        pos += 1
        if toma("WITH"):
            if pos >= len(piezas):
                raise Problema("expresión cortada")
            excepcion = piezas[pos]
            pos += 1
            return [f"{nombre} WITH {excepcion}"] if (nombre, excepcion) == ("Apache-2.0", "LLVM-exception") else None
        return [nombre] if nombre in validas else None

    def y():
        partes = [atomo()]
        while toma("AND"):
            partes.append(atomo())
        if any(p is None for p in partes):
            return None
        return sorted({x for p in partes for x in p}, key=peso)

    def o():
        opciones = [y()]
        while toma("OR"):
            opciones.append(y())
        buenas = [c for c in opciones if c is not None]
        return min(buenas, key=lambda c: max(map(peso, c))) if buenas else None

    def peso(x):
        base = x.split(" WITH ")[0]
        orden = PERMISIVAS.index(base) if base in PERMISIVAS else len(PERMISIVAS)
        return orden + (0.5 if " WITH " in x else 0)

    try:
        r = o()
        return r if pos == len(piezas) else None
    except Problema:
        return None


def archivos_de_licencia(carpeta, declarado=None):
    hallados = set()
    for actual, carpetas, archivos in os.walk(carpeta):
        carpetas[:] = [c for c in carpetas if c not in SIN_REVISAR]
        for a in archivos:
            # El texto de la GPL solo estorba cuando había otra opción y es la que se cumple.
            if NOMBRE_DE_LICENCIA.match(a) and Path(a).suffix.lower() not in NO_SON_TEXTO and "gpl" not in a.lower():
                hallados.add(Path(actual) / a)
    if declarado and (Path(carpeta) / declarado).is_file():
        hallados.add(Path(carpeta) / declarado)
    return sorted(hallados, key=lambda p: p.as_posix().lower())


def leer(ruta):
    return Path(ruta).read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip("\ufeff\n ") + "\n"


def texto_estandar(licencia, autores):
    archivo = TEXTOS / f"{licencia.split(' WITH ')[0]}.txt"
    if not archivo.is_file():
        raise Problema(f"no trae el texto de {licencia} y no hay uno estándar en paquete/licencias")
    return leer(archivo).replace("{autores}", ", ".join(autores) or "the authors of this package")


def componente(paquete, sin_modificar):
    """Lo que hay que decir de un paquete de cargo: nombre, versión, licencia y sus textos."""
    quien = f"{paquete['name']} {paquete['version']}"
    carpeta = Path(paquete["manifest_path"]).parent
    declarado = paquete.get("license_file")
    elegidas = evaluar(paquete.get("license"), sin_modificar)
    if elegidas is None:
        raise Problema(f"{quien}: licencia no aceptada ({paquete.get('license') or 'sin declarar'})")
    rutas = archivos_de_licencia(carpeta, declarado)
    textos = [leer(r) for r in rutas]
    if all(r.name.lower().startswith(("notice", "copyright")) for r in rutas):
        try:
            textos += [texto_estandar(x, paquete.get("authors", [])) for x in elegidas]
        except Problema as e:
            raise Problema(f"{quien}: {e}") from None
    nota = f"Código fuente sin cambios: https://crates.io/crates/{paquete['name']}/{paquete['version']}" if "MPL-2.0" in elegidas else ""
    return {"nombre": paquete["name"], "version": paquete["version"], "licencia": paquete["license"], "textos": textos, "nota": nota}


def seleccionar(metadatos, arbol):
    """Los paquetes ajenos que `cargo tree` dice que entran en el ejecutable."""
    por_nombre = {(p["name"], p["version"]): p for p in metadatos["packages"]}
    propios = set(metadatos["workspace_members"])
    hallados = {}
    for linea in arbol.splitlines():
        partes = linea.split()
        if not partes:
            continue
        clave = (partes[0], partes[1].lstrip("v"))
        if clave not in por_nombre:
            raise Problema(f"{clave[0]} {clave[1]} está en el árbol pero no en los metadatos")
        p = por_nombre[clave]
        if p["id"] not in propios:
            hallados[clave] = p
    return [hallados[k] for k in sorted(hallados)]


def recolectar(paquetes):
    componentes, males = [], []
    for p in paquetes:
        try:
            componentes.append(componente(p, p.get("source") == CRATES_IO))
        except Problema as e:
            males.append(str(e))
    if males:
        raise Problema("\n".join(males))
    return componentes


def version_de_dll(datos):
    """La versión que Windows guarda dentro de una DLL (VS_FIXEDFILEINFO)."""
    i = datos.find(b"\xbd\x04\xef\xfe")
    if i < 0 or len(datos) < i + 16:
        raise Problema("wintun.dll no dice su versión")
    alta, baja = struct.unpack_from("<II", datos, i + 8)
    return ".".join(str(x) for x in (alta >> 16, alta & 0xFFFF, baja >> 16, baja & 0xFFFF)).removesuffix(".0")


def version_de_letra(datos):
    """El nombre 5 de la tabla `name` de una fuente TrueType: "Version 1.001"."""
    tablas = struct.unpack_from(">H", datos, 4)[0]
    for i in range(tablas):
        etiqueta, _, inicio, _ = struct.unpack_from(">4sIII", datos, 12 + 16 * i)
        if etiqueta != b"name":
            continue
        _, cuantos, cadenas = struct.unpack_from(">HHH", datos, inicio)
        for j in range(cuantos):
            plataforma, _, _, nombre, largo, donde = struct.unpack_from(">6H", datos, inicio + 6 + 12 * j)
            if nombre == 5 and plataforma == 3:
                a = inicio + cadenas + donde
                return datos[a:a + largo].decode("utf-16-be", errors="replace").removeprefix("Version ").split(";")[0]
    raise Problema("la letra no dice su versión")


def aparte(target, version_de_rust):
    """Lo que va dentro del ejecutable y no lo cuenta cargo."""
    crates = RAIZ / "crates"
    letra = crates / "app" / "recursos" / "letra"
    lista = [
        {"nombre": "Biblioteca estándar de Rust", "version": version_de_rust, "licencia": "MIT OR Apache-2.0",
         "textos": [texto_estandar("Apache-2.0", [])], "nota": "Copyright (c) The Rust Project Contributors"},
        {"nombre": "Commissioner (letra)", "version": version_de_letra((letra / "Commissioner.ttf").read_bytes()), "licencia": "OFL-1.1",
         "textos": [leer(letra / "OFL.txt")], "nota": ""},
    ]
    if "windows" in target:
        recursos = crates / "adaptador" / "recursos"
        lista.append({"nombre": "Wintun (wintun.dll)", "version": version_de_dll((recursos / "wintun.dll").read_bytes()),
                      "licencia": "Prebuilt Binaries License, de WireGuard LLC", "textos": [leer(recursos / "wintun-LICENSE.txt")],
                      "nota": "Va sin cambios y solo se usa por su interfaz pública."})
    return lista


def informe(componentes, target, propia):
    textos, indice = [], {}
    lineas = []
    for c in componentes:
        numeros = []
        for t in c["textos"]:
            clave = " ".join(t.split())
            if clave not in indice:
                indice[clave] = len(textos)
                textos.append((t, []))
            n = indice[clave]
            textos[n][1].append(f"{c['nombre']} {c['version']}")
            if n + 1 not in numeros:
                numeros.append(n + 1)
        lineas.append(f"{c['nombre']} {c['version']} — {c['licencia']} — texto {' '.join(f'[{n}]' for n in numeros)}")
        if c["nota"]:
            lineas.append(f"    {c['nota']}")
    r = ["LICENCIAS DE BURBUJA LAN", "", f"Lo ajeno que va dentro del programa compilado para {target}.", "", "Burbuja LAN", "-----------", "",
         propia, "Componentes", "-----------", "", *lineas, "", "Textos", "------"]
    for n, (texto, usan) in enumerate(textos, 1):
        r += ["", "=" * 100, f"[{n}] De: {', '.join(dict.fromkeys(usan))}", "=" * 100, "", texto.rstrip("\n")]
    return "\n".join(r) + "\n"


def entorno_de_cargo():
    """En una PC de trabajo Rust vive en el «taller» (ver herramientas/entorno.sh); en GitHub, donde siempre."""
    env = dict(os.environ)
    cargo = RAIZ / ".herramientas" / "cargo"
    if cargo.is_dir() and "CARGO_HOME" not in env:
        apunte = RAIZ / ".taller"
        taller = Path(apunte.read_text(encoding="utf-8").strip()) if apunte.is_file() else RAIZ / ".herramientas"
        env.update(CARGO_HOME=str(cargo), RUSTUP_HOME=str(taller / "rustup"), PATH=f"{cargo / 'bin'}{os.pathsep}{env['PATH']}")
    return env


def correr(env, *orden):
    programa = shutil.which(orden[0], path=env["PATH"]) or orden[0]
    r = subprocess.run([programa, *orden[1:]], cwd=RAIZ, env=env, capture_output=True, text=True, encoding="utf-8", timeout=600)
    if r.returncode:
        raise Problema(f"{' '.join(orden[:2])} falló:\n{r.stderr[-2000:]}")
    return r.stdout


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--target", help="por omisión, el de esta computadora")
    p.add_argument("--salida", default=str(RAIZ / "salida" / "LICENCIAS.txt"))
    a = p.parse_args()
    env = entorno_de_cargo()
    try:
        rustc = correr(env, "rustc", "-vV")
        target = a.target or re.search(r"^host: (\S+)", rustc, re.M).group(1)
        metadatos = json.loads(correr(env, "cargo", "metadata", "--format-version", "1", "--locked"))
        arbol = correr(env, "cargo", "tree", "--locked", "-p", "app", "-e", "normal,no-proc-macro", "--target", target,
                       "--prefix", "none", "-f", "{p}")
        componentes = recolectar(seleccionar(metadatos, arbol)) + aparte(target, rustc.split()[1])
        texto = informe(componentes, target, leer(RAIZ / "LICENSE"))
    except (Problema, OSError) as e:
        print(f"No se pudieron armar las licencias:\n{e}", file=sys.stderr)
        return 1
    salida = Path(a.salida)
    salida.parent.mkdir(parents=True, exist_ok=True)
    salida.write_text(texto, encoding="utf-8", newline="\n")
    print(f"{salida.name}: {len(componentes)} componentes, {salida.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
