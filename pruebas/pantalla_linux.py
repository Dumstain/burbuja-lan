"""La pantalla de mentira donde se abre Burbuja en Linux, y cómo se le manda ratón y teclado. La usa ventana_linux.py."""
import os, re, signal, subprocess, tempfile, time
from pathlib import Path

from PIL import Image, ImageChops

from ventana_comun import anotar, esperar


def correr(orden, env=None, plazo=120):
    with tempfile.TemporaryFile("w+", errors="replace") as f:
        p = subprocess.Popen(orden, env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            codigo = p.wait(plazo)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except PermissionError:
                p.kill()
            p.wait(10)
            codigo = None
        f.seek(0)
        dicho = f.read().strip()
    return codigo, dicho if codigo is not None else f"no terminó en {plazo} s. {dicho}"


def del_grupo(pgid):
    """Procesos vivos (no zombis) de un grupo."""
    _, s = correr(["ps", "-eo", "pid=,pgid=,stat=,args="])
    vivos = []
    for linea in s.splitlines():
        p = linea.split(None, 3)
        if len(p) == 4 and p[1] == str(pgid) and not p[2].startswith("Z"):
            vivos.append(f"{p[0]} {p[3]}")
    return vivos


def burbujas():
    _, s = correr(["pgrep", "-a", "-x", "burbuja"])
    return s.splitlines()


class Pantalla:
    """Un Xvfb, con openbox (X11 como en un escritorio) o con weston dentro (Wayland)."""

    def __init__(self, mundo, numero, ancho, alto, wayland=False):
        self.mundo, self.wayland, self.display = mundo, wayland, f":{numero}"
        self.ancho, self.alto = ancho, alto
        self.procesos = []
        self._lanzar(["Xvfb", self.display, "-screen", "0", f"{ancho}x{alto}x24", "-nolisten", "tcp"], f"xvfb{numero}")
        if not esperar(lambda: correr(["xdotool", "getmouselocation"], self.x_env())[0] == 0, 20):
            raise RuntimeError("Xvfb no arrancó")
        if wayland:
            self._weston()
        else:
            self._lanzar(["openbox"], f"openbox{numero}", self.x_env())
            if not esperar(lambda: correr(["wmctrl", "-m"], self.x_env())[0] == 0, 20):
                raise RuntimeError("openbox no arrancó")

    def x_env(self):
        return {**self.mundo.base, "DISPLAY": self.display}

    def app_env(self, extra):
        e = {**self.mundo.base, **extra}
        if self.wayland:
            e["WAYLAND_DISPLAY"] = "wl-burbuja"  # sin DISPLAY: no puede caer en X11
            e["XDG_SESSION_TYPE"] = "wayland"
        else:
            e["DISPLAY"] = self.display
            e["XDG_SESSION_TYPE"] = "x11"
        return e

    def _lanzar(self, orden, nombre, env=None):
        registro = open(self.mundo.salida / f"{nombre}.log", "w")
        p = subprocess.Popen(orden, env=env or self.mundo.base, stdout=registro, stderr=subprocess.STDOUT, start_new_session=True)
        self.procesos.append(p)
        return p

    def _weston(self):
        _, version = correr(["weston", "--version"])
        mayor = int(re.search(r"(\d+)\.", version).group(1))
        ini = self.mundo.raiz / "weston.ini"
        ini.write_text("[core]\nidle-time=0\n\n[shell]\npanel-position=none\nlocking=false\nanimation=none\n"
                       "startup-animation=none\nbackground-color=0xff606060\n")
        orden = ["weston", f"--config={ini}", "--socket=wl-burbuja", f"--width={self.ancho}", f"--height={self.alto}"]
        orden += ["--backend=x11-backend.so", "--use-pixman"] if mayor < 10 else ["--backend=x11", "--renderer=pixman"]
        p = self._lanzar(orden, "weston", self.x_env())
        anotar("3", "DATO", f"compositor: {version}, backend x11 dentro de Xvfb, pintando con pixman")
        sock = Path(self.mundo.base["XDG_RUNTIME_DIR"]) / "wl-burbuja"
        if not esperar(lambda: sock.exists() or p.poll() is not None, 20) or p.poll() is not None:
            raise RuntimeError("weston no arrancó: " + (self.mundo.salida / "weston.log").read_text()[-1500:])
        time.sleep(3)
        # weston 9 toma el ratón de X por diferencias y puede quedar corrido unos píxeles: llevarlo a las dos esquinas
        # opuestas lo topa contra los bordes y lo vuelve a alinear.
        for x, y in ((0, 0), (self.ancho - 1, self.alto - 1), (0, 0), (5, 5)):
            self.raton(x, y)
            time.sleep(0.5)
        self.vacia = self.foto("wayland-0-compositor-vacio")

    def x(self, *a):
        return correr(["xdotool", *map(str, a)], self.x_env(), 30)

    def raton(self, x, y):
        self.x("mousemove", int(x), int(y))

    def clic(self, x, y):
        self.raton(x, y)
        time.sleep(0.4)
        self.x("mousedown", 1)
        time.sleep(0.15)
        self.x("mouseup", 1)

    def arrastrar(self, x, y, dx, dy):
        self.raton(x, y)
        time.sleep(0.5)
        self.x("mousedown", 1)
        time.sleep(0.2)
        for i in range(1, 13):
            self.raton(x + dx * i / 12, y + dy * i / 12)
            time.sleep(0.08)
        time.sleep(0.3)
        self.x("mouseup", 1)
        time.sleep(1.5)

    def tecla(self, nombre):
        self.x("key", nombre)

    def escribir(self, texto):
        self.x("type", "--delay", 150, texto)

    def foto(self, nombre):
        ruta = self.mundo.fotos / f"{self.mundo.sistema}-{nombre}.png"
        c, s = correr(["import", "-window", "root", str(ruta)], self.x_env(), 40)
        if c != 0:
            raise RuntimeError(f"no salió la foto {nombre}: {s}")
        return ruta

    def ventanas_x(self):
        """Ventanas de Burbuja visibles (solo X11)."""
        _, s = self.x("search", "--onlyvisible", "--name", "^Burbuja LAN$")
        return [int(v) for v in s.split() if v.isdigit()]

    def caja(self, foto=None):
        """(x, y, ancho, alto) de la ventana de Burbuja en la pantalla, o None."""
        if not self.wayland:
            v = self.ventanas_x()
            if not v:
                return None
            _, s = correr(["xwininfo", "-id", str(v[-1])], self.x_env())
            n = [re.search(p + r":\s+(-?\d+)", s) for p in ("Absolute upper-left X", "Absolute upper-left Y", "Width", "Height")]
            return tuple(int(m.group(1)) for m in n) if all(n) else None
        # En Wayland nadie de fuera sabe dónde está la ventana: se ve en la foto, contra el compositor vacío.
        a = Image.open(self.vacia).convert("RGB")
        b = Image.open(foto or self.foto("tmp")).convert("RGB")
        d = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 6 else 0)
        px, (w, h) = d.load(), d.size
        cols = [x for x in range(w) if sum(1 for y in range(0, h, 2) if px[x, y]) > 100]
        filas = [y for y in range(h) if sum(1 for x in range(0, w, 2) if px[x, y]) > 100]
        if not cols or not filas:
            return None
        return (cols[0], filas[0], cols[-1] - cols[0] + 1, filas[-1] - filas[0] + 1)

    def cerrar(self):
        for p in reversed(self.procesos):
            try:
                os.killpg(p.pid, signal.SIGTERM)
                p.wait(10)
            except (ProcessLookupError, subprocess.TimeoutExpired):
                p.kill()


class App:
    def __init__(self, pantalla, nombre, programa, args, extra, datos):
        self.pantalla, self.nombre, self.datos = pantalla, nombre, Path(datos)
        m = pantalla.mundo
        self.salidas = m.salida / f"proceso-{nombre}.log"
        self.desde = time.monotonic()
        self.p = subprocess.Popen([programa, *args], env=pantalla.app_env(extra), stdout=open(self.salidas, "w"),
                                  stderr=subprocess.STDOUT, start_new_session=True)
        m.apps.append(self)

    def esperar_ventana(self, plazo=60):
        """Segundos hasta que hay ventana a la vista."""
        def hay():
            if self.p.poll() is not None:
                raise RuntimeError(f"{self.nombre}: terminó solo con código {self.p.returncode}: {self.salidas.read_text()[-800:]}")
            return self.pantalla.caja()
        if not esperar(hay, plazo, 0.2):
            raise RuntimeError(f"{self.nombre}: no apareció ninguna ventana en {plazo} s")
        return time.monotonic() - self.desde

    def registro(self):
        t = ""
        for n in ("registro.anterior.txt", "registro.txt"):
            f = self.datos / n
            if f.is_file():
                t += f.read_text(errors="replace")
        return t

    def terminar_a_la_fuerza(self):
        if self.p.poll() is None:
            os.killpg(self.p.pid, signal.SIGKILL)
            self.p.wait(10)


class Mundo:
    def __init__(self, salida):
        self.salida = Path(salida).resolve()
        self.fotos = self.salida / "fotos"
        self.fotos.mkdir(parents=True, exist_ok=True)
        self.raiz = Path(tempfile.mkdtemp(prefix="vl-", dir="/tmp"))
        self.apps = []
        info = dict(l.split("=", 1) for l in Path("/etc/os-release").read_text().splitlines() if "=" in l)
        self.sistema = "ubuntu" + info["VERSION_ID"].strip('"').replace(".", "")
        for d in ("casa", "run", "tmp"):
            (self.raiz / d).mkdir(mode=0o700)
        # Ambiente desde cero: las máquinas de GitHub traen puesto XDG_CONFIG_HOME y otras cosas que un escritorio no.
        self.base = {
            "PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(self.raiz / "casa"), "TMPDIR": str(self.raiz / "tmp"),
            "XDG_RUNTIME_DIR": str(self.raiz / "run"), "XDG_DATA_DIRS": "/usr/local/share:/usr/share",
            "LANG": "es_MX.UTF-8", "LIBGL_ALWAYS_SOFTWARE": "1", "USER": os.environ.get("USER", "runner"),
        }
        self.base["TZ"] = f"PRU{time.gmtime().tm_hour - 12:+d}"  # mediodía: la luz «Auto» queda de día
        if bus := os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
            self.base["DBUS_SESSION_BUS_ADDRESS"] = bus
