"""Comprueba que un ejecutable no lleve dentro rutas de la computadora donde se compiló ni el nombre de quien lo compiló.

    python herramientas/revisar_binario.py salida/Burbuja-LAN.exe [--windows] [más carpetas prohibidas…]

Mira el texto en UTF-8 y en UTF-16, sin distinguir mayúsculas ni el sentido de las barras. Con --windows exige además, leyendo
la estructura del .exe, que solo cargue bibliotecas de la carpeta del sistema, que lleve su manifiesto y que no dependa del
redistribuible de Visual C++, que un amigo puede no tener. Solo usa la biblioteca estándar.
"""
import argparse, os, re, struct, sys
from pathlib import Path

# Nombres de cuenta que no dicen quién es nadie y que aparecen como palabras corrientes dentro de cualquier programa.
CUENTAS_GENERICAS = {"root", "runner", "user", "usuario", "admin", "build", "ubuntu"}
CRT = ("vcruntime", "msvcp", "ucrtbase", "api-ms-win-crt-")
SOLO_DEL_SISTEMA = 0x800  # LOAD_LIBRARY_SEARCH_SYSTEM32
MANIFIESTO = 24  # RT_MANIFEST


class Raro(ValueError):
    """No es un .exe de Windows de 64 bits, o está mal hecho."""


class Ejecutable:
    """Lo justo de un PE de 64 bits: sus directorios y lo que guardan. Nada se lee sin saber que cabe."""

    def __init__(self, datos):
        self.datos = datos
        (inicio,) = self.leer("<I", 0x3C)
        opcional = inicio + 24
        if self.trozo(0, 2) != b"MZ" or self.trozo(inicio, 4) != b"PE\0\0" or self.leer("<H", opcional) != (0x20B,):
            raise Raro("no es un .exe de 64 bits")
        (secciones,), (mide,) = self.leer("<H", inicio + 6), self.leer("<H", inicio + 20)
        (cuantos,) = self.leer("<I", opcional + 108)
        self.directorios = [self.leer("<II", opcional + 112 + 8 * i) for i in range(min(cuantos, 16))]
        # (dirección, bytes con contenido, dónde están en el archivo)
        self.secciones = [self.leer("<III", opcional + mide + 40 * i + 12) for i in range(secciones)]
        for _, largo, archivo in self.secciones:
            self.trozo(archivo, largo)

    def trozo(self, desde, largo):
        if desde < 0 or largo < 0 or desde + largo > len(self.datos):
            raise Raro("una dirección apunta fuera del archivo")
        return self.datos[desde:desde + largo]

    def leer(self, forma, desde):
        return struct.unpack(forma, self.trozo(desde, struct.calcsize(forma)))

    def donde(self, direccion):
        """De la dirección en memoria al lugar en el archivo."""
        for empieza, largo, archivo in self.secciones:
            if empieza <= direccion < empieza + largo:
                return archivo + direccion - empieza
        raise Raro("una dirección no cae en ninguna sección")

    def directorio(self, n):
        """Dónde está en el archivo, o nada si el ejecutable no lo trae."""
        direccion, mide = self.directorios[n] if n < len(self.directorios) else (0, 0)
        return self.donde(direccion) if direccion and mide else None

    def bibliotecas(self):
        """Las DLL que Windows carga por él, en minúsculas: las de siempre y las que espera hasta usarlas."""
        nombres = []
        for directorio, ancho, columna in [(1, 20, 12), (13, 32, 4)]:
            desde = self.directorio(directorio)
            while desde is not None:
                (nombre,) = self.leer("<I", desde + columna)
                if not nombre:
                    break
                lugar = self.donde(nombre)
                nombres.append(self.datos[lugar:lugar + 260].split(b"\0")[0].decode("latin-1").lower())
                desde += ancho
        return nombres

    def carga_desde(self):
        """DependentLoadFlags: en qué carpetas busca Windows esas DLL. Cero es «también donde está el .exe»."""
        desde = self.directorio(10)
        # La estructura creció con los años y empieza diciendo cuánto mide.
        if desde is None or self.leer("<I", desde)[0] < 80:
            return 0
        return self.leer("<H", desde + 78)[0]

    def tiene_recurso(self, tipo):
        desde = self.directorio(2)
        if desde is None:
            return False
        con_nombre, con_numero = self.leer("<HH", desde + 12)
        entradas = range(con_nombre, con_nombre + con_numero)
        return any(self.leer("<I", desde + 16 + 8 * i) == (tipo,) for i in entradas)


def males_de_windows(datos):
    try:
        exe = Ejecutable(datos)
        males = [f"depende de {b}, del redistribuible de Visual C++" for b in exe.bibliotecas() if b.startswith(CRT)]
        if exe.carga_desde() != SOLO_DEL_SISTEMA:
            males.append("cargaría bibliotecas ajenas de la carpeta donde esté (DependentLoadFlags no es 0x800)")
        if not exe.tiene_recurso(MANIFIESTO):
            males.append("no lleva manifiesto")
        return males
    except Raro as e:
        return [str(e)]


def normalizar(datos):
    return datos.lower().replace(b"\\", b"/").replace(b"//", b"/")


def carpetas_de_esta_pc(env=os.environ):
    raiz = Path(__file__).resolve().parent.parent
    hogar = env.get("USERPROFILE") or env.get("HOME")
    vistas = [hogar, str(raiz), env.get("CARGO_HOME"), env.get("RUSTUP_HOME"), env.get("CARGO_TARGET_DIR")]
    apunte = raiz / ".taller"
    if apunte.is_file():
        vistas.append(apunte.read_text(encoding="utf-8").strip())
    # Una ruta de una o dos letras (como "/") saldría en cualquier parte y no delata nada.
    return [v for v in dict.fromkeys(vistas) if v and len(v) > 4]


def hallazgos(datos, carpetas, usuario=None):
    """Lista de (qué se buscaba, un trozo de lo que hay alrededor)."""
    plano = normalizar(datos)
    # UTF-16 de texto latino: un cero detrás de cada letra. Se quitan los ceros de esos tramos y se busca igual.
    anchos = b"\n".join(m.group().replace(b"\0", b"") for m in re.finditer(rb"(?:[\x20-\x7e]\0){4,}", datos))
    textos = [plano, normalizar(anchos)]
    patrones = [(f"la carpeta {c}", re.escape(normalizar(c.encode()).rstrip(b"/"))) for c in carpetas]
    if usuario and len(usuario) >= 3:
        u = re.escape(usuario.lower().encode())
        patrones.append(("la carpeta del usuario", rb"(?:users|home)/" + u + rb"(?![a-z0-9])"))
        if usuario.lower() not in CUENTAS_GENERICAS:
            patrones.append(("el nombre del usuario", rb"(?<![a-z0-9])" + u + rb"(?![a-z0-9])"))
    r = []
    for que, patron in patrones:
        for texto in textos:
            m = re.search(patron, texto)
            if m:
                trozo = texto[max(0, m.start() - 40):m.end() + 60]
                r.append((que, re.sub(rb"[^\x20-\x7e]+", b" ", trozo).decode()))
                break
    return r


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("binario")
    p.add_argument("carpetas", nargs="*", help="además de las de esta computadora")
    p.add_argument("--windows", action="store_true")
    a = p.parse_args()
    datos = Path(a.binario).read_bytes()
    usuario = os.environ.get("USERNAME") or os.environ.get("USER")
    males = [f"{que}: …{trozo}…" for que, trozo in hallazgos(datos, carpetas_de_esta_pc() + a.carpetas, usuario)]
    if a.windows:
        males += males_de_windows(datos)
    for m in males:
        print(f"REVISAR {Path(a.binario).name}: {m}", file=sys.stderr)
    if not males:
        print(f"{Path(a.binario).name}: sin nada que revisar")
    return 1 if males else 0


if __name__ == "__main__":
    sys.exit(main())
