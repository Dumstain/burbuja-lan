"""GameCube y Wii de un toque, con la ventana: dos máquinas, cada una con la Burbuja ya empaquetada y con su Dolphin. Se tocan los botones que ve la
persona, y no se sigue hasta leer en la ventana lo que ella leería. Ana aloja, a Beto le falta el juego, juegan, Ana cierra y aloja Beto.

    python3 ventana.py ana  --enlace enlace.txt
    python3 ventana.py beto --enlace enlace.txt

Lo demás es como en dos.py. Lo que ya se prueba en otro lado (el nombre, agregar un juego, instalar la cápsula) se deja hecho antes por la consola. Las
fotos quedan en la carpeta «ventana».
"""
import argparse, ctypes, os, re, subprocess, sys, threading, time
from pathlib import Path

from comun import cuadros, esperar, jugar, leer_argumentos, resumen
from consola import Fallo, limpiar
from dos import Sistema
from motor import CAPSULA, Dolphin, Mia, acceso_directo, agregar_dolphin, poner_en_casa

SALIDA = Path("ventana").resolve()
JUEGO = "Prueba de red"


class DeWindows:
    """Con ratón y teclado, como en ventana_windows.py."""

    def __init__(self, programa):
        from windows import app, avisos, manos, maquina, ojos, puesto, sistema
        self.app, self.avisos, self.manos, self.ojos, self.sistema, self.descargada = app, avisos, manos, ojos, sistema, puesto.DESCARGADA
        ojos.mundo.empezar(programa, SALIDA)
        ojos.mundo.momento, ojos.mundo.deja_reglas = "Dolphin", True
        sys.stdout = sistema.Diario(SALIDA / "pasos.txt")
        self.contesta, self.frentes = True, []
        # El dedo de una persona no espera a que su PC se desocupe, y en GitHub los guiones corren con prioridad baja.
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x80)
        threading.Thread(target=self.anota_frentes, daemon=True).start()
        maquina.pantalla()
        maquina.descargar(ojos.mundo.programa, self.descargada)

    def abrir(self, datos, enlace):
        self.a = self.app.abrir(self.descargada, f"--datos {datos} {enlace}".strip())

    def anota_frentes(self):
        """Qué ventana va quedando al frente, y desde cuándo."""
        while True:
            titulo = self.sistema.Ventana(self.sistema.u32.GetForegroundWindow()).titulo
            if not self.frentes or self.frentes[-1][1] != titulo:
                self.frentes.append((time.monotonic(), titulo))
                print(f"  (al frente: «{titulo}»)", flush=True)
            time.sleep(0.05)

    def lee(self):
        """Lo que hay en la ventana: (qué dice, si es un botón, si contesta)."""
        self.firewall()
        return [(n.nombre or n.valor, n.papel == "button", n.activo) for n in self.a.mirar().nodos]

    def firewall(self):
        """Quien va a jugar le dice que sí a Windows."""
        if self.contesta:
            self.avisos.atender("permitir")

    def toca(self, boton):
        self.firewall()
        self.a.toca(boton)

    def escapa(self):
        self.a.escapa()

    def portapapeles(self):
        return self.manos.portapapeles()

    def elegir(self, titulo, ruta):
        cuadro = lambda: [v for v in self.sistema.ventanas() if v.clase == "#32770" and v.titulo == titulo]
        esperar(f"el cuadro «{titulo}»", cuadro, 20)
        time.sleep(1.5)
        self.manos.traer_al_frente(cuadro()[0].hwnd)
        try:
            for vez in range(4):
                self.manos.escribir(ruta, 0.03 + 0.04 * vez)
                time.sleep(0.4)
                if (quedo := self.lo_escrito(cuadro()[0].hwnd)) == ruta:
                    break
                print(f"  (en el cuadro quedó {quedo!r}; otra vez)")
                self.manos.tecla("a", "control")
            self.manos.tecla("enter")
            esperar("que se cierre el cuadro", lambda: not cuadro(), 20)
        except Fallo:
            self.ojos.foto("cuadro", pantalla=True)
            raise

    def lo_escrito(self, cuadro):
        """Su renglón está muy adentro."""
        u32, renglones, dice = ctypes.windll.user32, [], ctypes.create_unicode_buffer(4000)

        @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
        def uno(h, _):
            u32.GetClassNameW(ctypes.c_void_p(h), dice, len(dice))
            if dice.value == "Edit" and u32.IsWindowVisible(ctypes.c_void_p(h)):
                renglones.append(h)
            return 1

        u32.EnumChildWindows(ctypes.c_void_p(cuadro), uno, None)
        if not renglones:
            return None
        u32.SendMessageW(ctypes.c_void_p(renglones[0]), 0x000D, len(dice), dice)  # WM_GETTEXT
        return dice.value

    def foto(self, nombre):
        self.a.al_frente()
        time.sleep(0.6)
        self.ojos.foto(nombre, self.a)

    def pantalla(self, nombre):
        """Entera, como esté."""
        self.ojos.foto(nombre, pantalla=True)


class DeLinux:
    """Por AT-SPI, como un lector de pantalla."""

    def __init__(self, programa):
        self.programa, self.cuantas = programa, 0
        SALIDA.mkdir(exist_ok=True)
        # Los programas solo se dejan leer si alguien lo pide.
        subprocess.run(["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method",
                        "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", "<true>"], check=True, stdout=subprocess.DEVNULL)
        import pyatspi
        self.atspi = pyatspi

    def abrir(self, datos, enlace):
        self.p = subprocess.Popen([self.programa, "--datos", datos, *([enlace] if enlace else [])], start_new_session=True)
        esperar("la ventana", lambda: self.p.poll() is None and self.ventana(), 60)
        time.sleep(3)

    def ventana(self):
        return subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^Burbuja LAN$"], capture_output=True, text=True).stdout.split()

    def cosas(self):
        """(qué dice, si es un botón, si contesta, de dónde se le agarra)"""
        from gi.repository import GLib
        todas = []

        def bajar(de):
            for i in range(de.childCount):
                if not (h := de.getChildAtIndex(i)):
                    continue
                estado = h.getState()
                todas.append((h.name, h.getRole() == self.atspi.ROLE_PUSH_BUTTON, estado.contains(self.atspi.STATE_ENABLED), h))
                bajar(h)

        for programa in self.atspi.Registry.getDesktop(0):
            try:
                if programa and programa.get_process_id() == self.p.pid:
                    bajar(programa)
            except GLib.Error:  # cambió mientras se leía
                return []
        return todas

    def lee(self):
        return [c[:3] for c in self.cosas()]

    def toca(self, boton):
        """Otra vez si no cambió nada, como haría cualquiera."""
        from gi.repository import GLib

        def tocable():
            for n, es, si, h in self.cosas():
                if es and si and n == boton:
                    try:
                        return h.queryAction()
                    except (NotImplementedError, GLib.Error):  # se acaba de encender
                        h.clear_cache()
            return None

        for vez in range(3):
            este = esperar(f"el botón «{boton}»", tocable, 20)
            antes, hasta = self.lee(), time.monotonic() + 3
            try:
                este.doAction(0)
            except GLib.Error:  # cambió entre que se halló y se tocó
                continue
            while time.monotonic() < hasta:
                if (ve := self.lee()) and ve != antes:
                    return
                time.sleep(0.1)
            print(f"  (el toque {vez + 1} en «{boton}» no hizo nada)", flush=True)

    def xdotool(self, *orden):
        subprocess.run(["xdotool", *map(str, orden)], check=True)

    def escapa(self):
        self.xdotool("windowactivate", "--sync", self.ventana()[-1], "key", "Escape")

    def portapapeles(self):
        return subprocess.run(["xclip", "-selection", "clipboard", "-o"], capture_output=True, text=True, timeout=10).stdout

    def elegir(self, titulo, ruta):
        """El del portal de GTK: con «/» deja escribir la ruta."""
        cuadro = lambda: subprocess.run(["xdotool", "search", "--onlyvisible", "--name", re.escape(titulo)], capture_output=True, text=True).stdout.split()
        esperar(f"el cuadro «{titulo}»", cuadro, 20)
        time.sleep(1.5)
        self.xdotool("windowactivate", "--sync", cuadro()[-1])
        self.xdotool("type", "--delay", 60, ruta)
        time.sleep(0.6)
        self.xdotool("key", "Return")
        esperar("que se cierre el cuadro", lambda: not cuadro(), 20)

    def foto(self, nombre):
        self.cuantas += 1
        self.xdotool("windowactivate", "--sync", self.ventana()[-1])
        time.sleep(0.8)
        subprocess.run(["import", "-window", self.ventana()[-1], str(SALIDA / f"{self.cuantas:02}-{nombre}.jpg")], check=True)


class Persona:
    """Lo que hace alguien con su ventana, y cuánto espera."""

    def __init__(self, v, s, a, casa):
        self.v, self.s, self.a, self.casa, self.tardo = v, s, a, casa, {}

    def lee(self, *dichos, plazo=60, foto=None):
        """No sigue hasta leer todo eso junto."""
        desde = time.monotonic()
        esta = lambda: (ve := self.v.lee()) and all(any(d in n for n, *_ in ve) for d in dichos)
        self.esperar(f"leer {dichos}", esta, plazo)
        self.tardo[dichos[0]] = round(time.monotonic() - desde, 1)
        print(f"  lee {dichos} a los {self.tardo[dichos[0]]} s", flush=True)
        if foto:
            self.v.foto(foto)

    def se_enciende(self, boton, plazo=60):
        self.esperar(f"que se encienda «{boton}»", lambda: any(n == boton and es and si for n, es, si in self.v.lee()), plazo)

    def esperar(self, que, condicion, plazo):
        try:
            return esperar(que, condicion, plazo, 0.2)
        except Fallo as e:
            raise Fallo(f"{e}; se lee {[n for n, *_ in self.v.lee() if n]}") from None

    def toca(self, boton, plazo=60):
        self.se_enciende(boton, plazo)
        print(f"  toca «{boton}»", flush=True)
        self.v.toca(boton)

    def al_frente(self, quien, desde, plazo=15):
        """Que haya salido al frente desde entonces sin que nadie la traiga, y cuándo. En Linux lo decide el escritorio."""
        if os.name != "nt":
            return desde
        es = {"la partida": lambda t: " | " in t, "Burbuja": lambda t: t == "Burbuja LAN"}[quien]

        def cuando():
            van = list(self.v.frentes)
            hasta = [t for t, _ in van[1:]] + [float("inf")]
            return next((max(t, desde) for (t, titulo), fin in zip(van, hasta) if fin > desde and es(titulo)), None)

        salio = self.esperar(f"que {quien} salga al frente", cuando, plazo)
        print(f"  {quien} salió al frente a los {salio - desde:.1f} s", flush=True)
        return salio

    def el_que_dice(self, empieza):
        """Hay botones que dicen más que su nombre."""
        return self.esperar(f"un botón «{empieza}…»", lambda: next((n for n, es, si in self.v.lee() if es and si and n.startswith(empieza)), None), 20)

    # Con Dolphin

    def dolphin(self):
        return Dolphin(self.s, self.a, self.casa)

    def cierra_dolphin(self):
        """Como la persona: primero la sala, si la tiene abierta, y luego la ventana."""
        suyo = self.dolphin()
        if any("NetPlay" in t for t in self.s.ventanas().values()):
            suyo.cerrar_sala()
        antes = suyo.dolphin.pid
        for v, t in self.s.ventanas().items():
            if t.startswith("Dolphin"):
                self.s.cerrar(v)
        self.se_cerro(antes)

    def se_cerro(self, pid):
        """Burbuja puede abrir otro en cuanto se cierra."""
        def ya():
            try:
                return self.dolphin().dolphin.pid != pid
            except Fallo:
                return True
        esperar("que se cierre Dolphin", ya, 30)
        if os.name == "nt":
            self.s.abiertos.discard(pid)

    def juega(self, alojo, otra=False):
        """Una partida, y la cierra quien aloja."""
        van, desde = len(cuadros(self.casa)), time.monotonic()
        if alojo:
            self.toca("Empezar otra vez" if otra else "Empezar", 90)
        self.lee(f"Jugando {JUEGO}", plazo=90)
        # Atrás de Burbuja no le haría caso a sus botones.
        salio = self.al_frente("la partida", desde)
        _, cuantos = jugar(self.s, [self.casa], van)
        self.tardo[f"cuadros por segundo {van + 1}"] = cuantos
        if os.name == "nt":
            self.v.pantalla(f"jugando-{van + 1}")
        if alojo:
            self.dolphin().cerrar_juego()
        self.al_frente("Burbuja", salio)

    def aloja(self, otro, vez):
        self.al_frente("Burbuja", time.monotonic())
        self.lee("2 de 2 listos.", "Tus botones van a tardar unas ", plazo=240, foto=f"{vez}-listos")
        self.juega(True)
        self.se_enciende("Empezar otra vez")
        self.v.foto(f"{vez}-otra-vez")
        self.juega(True, otra=True)
        self.se_enciende("Empezar otra vez")
        self.cierra_dolphin()
        self.lee("Alojar")

    def entra(self, otro, vez):
        self.lee(f"Esperando a que {otro} empiece…", "Tus botones van a tardar unas ", plazo=120)
        self.al_frente("Burbuja", time.monotonic())
        self.v.foto(f"{vez}-dentro")
        self.juega(False)
        self.juega(False, otra=True)
        self.lee(f"{otro} cerró la partida.", plazo=90, foto=f"{vez}-la-cerro")


def ana(yo, a):
    yo.toca("Abrir mi burbuja")
    yo.lee("Tu burbuja está lista", plazo=120)
    yo.toca("Invitar")
    yo.toca("Copiar invitación")
    enlace = esperar("la invitación", lambda: re.search(r"https://\S+/u#(\S+)", yo.v.portapapeles()), 20)[1]
    nuevo = a.enlace.with_suffix(".parte")
    nuevo.write_text(f"burbuja://u/{enlace}", encoding="utf-8")
    nuevo.replace(a.enlace)
    yo.lee("Beto", plazo=900)
    yo.toca("Cambiar enlace")  # Viajó por donde otros lo podrían leer.
    yo.v.escapa()
    yo.toca("Elegir juego")
    yo.v.toca(yo.el_que_dice("Dolphin"))
    yo.toca("Alojar")
    yo.v.contesta = False
    yo.v.elegir("¿Cuál es tu juego?", a.elegido)
    if os.name == "nt":
        # Mientras no le digan que sí a Windows, nadie podría entrar.
        yo.lee("El Firewall de Windows bloquea Dolphin.exe", plazo=90)
    yo.v.contesta = True
    yo.lee("Empezar", plazo=90)
    yo.al_frente("Burbuja", time.monotonic())
    yo.v.foto("1-alojo")
    yo.lee("En este Dolphin solo se ve el juego de la partida.")
    yo.toca("Entendido")
    yo.lee("1 de 2 listos.", "A Beto le falta el juego.", plazo=240, foto="1-le-falta")
    yo.aloja("Beto", 1)
    yo.toca("Entrar a la partida de Beto", 240)
    yo.entra("Beto", 2)


def beto(yo, a):
    yo.toca("Entrar", 90)
    yo.lee("Ana", plazo=120)
    yo.se_enciende("Entrar a la partida de Ana", 300)
    yo.v.foto("1-entrar")
    yo.toca("Entrar a la partida de Ana")
    yo.lee("Te falta el juego de esta partida.", plazo=90, foto="1-me-falta")
    yo.toca("Elegir mi juego")
    yo.v.elegir("¿Cuál es tu juego?", a.elegido)
    yo.lee("Cierra el Dolphin que tienes abierto y Burbuja sigue sola.", "Entrando a la partida de Ana…", foto="1-el-de-antes")
    yo.cierra_dolphin()
    # Entró con su lista, y desde aquí con la de un solo juego.
    yo.lee("En este Dolphin solo se ve el juego de la partida.", plazo=120)
    yo.toca("Entendido")
    yo.entra("Ana", 1)
    yo.toca("Alojar")
    yo.lee("Cierra el Dolphin que tienes abierto y Burbuja sigue sola.", "Abriendo la sala en Dolphin…", foto="2-el-de-antes")
    yo.cierra_dolphin()
    yo.aloja("Ana", 2)


def ya_nacio(s, a, casa, datos):
    """Lo que la persona hizo otro día."""
    b = Mia(os.environ["BURBUJA"], datos, 1)
    try:
        b.nacer(a.quien.capitalize())
        b.mandar({"Ajustar": {**b.estado["ajustes"], "idioma": "Es", "leyo_confianza": True}})
        agregar_dolphin(b, acceso_directo(s, a, casa))
        for orden in ("MirarCapsula", "InstalarCapsula"):
            b.mandar({orden: str(CAPSULA)})
    finally:
        b.cerrar()


def con_su_dolphin(s, a):
    """Como sale de fábrica: solo oye los botones con la partida al frente. En la lista de Beto no está el juego."""
    casa = poner_en_casa(s, a, a.quien)
    ajustes = (Path.home() / ".var/app/org.DolphinEmu.dolphin-emu/config/dolphin-emu" if a.flatpak else casa / "Config") / "Dolphin.ini"
    dice = ajustes.read_text(encoding="utf-8").replace("BackgroundInput = True", "BackgroundInput = False")
    if a.quien == "beto":
        (s.base / "vacia").mkdir(exist_ok=True)
        dice = re.sub("(?m)^ISOPath0 = .*", f"ISOPath0 = {(s.base / 'vacia').as_posix()}", dice)
    ajustes.write_text(dice, encoding="utf-8")
    return casa


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("quien", choices=["ana", "beto"])
    p.add_argument("--enlace", required=True, type=Path)
    s = Sistema()
    a = leer_argumentos(s, p)
    a.flatpak = "flatpak" in a.dolphin
    a.elegido = str(Path(a.disco).rename(s.base / "Juego de prueba.iso"))
    casa, datos, bien = con_su_dolphin(s, a), str(s.base / "burbuja"), False
    ya_nacio(s, a, casa, datos)
    v = (DeWindows if os.name == "nt" else DeLinux)(os.environ["BURBUJA"])
    yo = Persona(v, s, a, casa)
    try:
        v.abrir(datos, a.enlace.read_text(encoding="utf-8").strip() if a.quien == "beto" else "")
        (ana if a.quien == "ana" else beto)(yo, a)
        bien = True
    except Exception as e:
        resumen(f"- {a.quien}: MAL `{limpiar(f'{type(e).__name__}: {e}')[:3000]}`")
        try:
            v.foto("tropiezo")
            print(yo.dolphin().lee(), flush=True)
        except Exception as sin:
            print(sin)
    resumen(f"- {a.quien}, segundos hasta leer cada cosa: `{yo.tardo}`")
    registro = "".join(r.read_text(encoding="utf-8", errors="replace") for r in Path(datos).glob("registro*.txt"))
    for nunca in (Path(a.elegido).stem, s.base.name + "/", s.base.name + "\\"):
        if nunca in registro:
            bien = False
            resumen(f"- {a.quien}: MAL: el registro dice «{nunca}»")
    print(limpiar(registro))
    raise SystemExit(0 if bien else 1)
