"""El piloto contra Dolphin de verdad en Linux: ver comun.py. Lo que hace la persona por su cuenta (apretar botones, cerrar, minimizar) va por
X11, que también en Wayland es por donde sale Dolphin."""
import contextlib, os, shlex, signal, subprocess, time
from pathlib import Path

from Xlib import X, XK, display, error, protocol
from Xlib.ext import res, xtest

from comun import bien, dice, esperar, main, puerto_ocupado


class Linux:
    base, piloto, grafica, control = Path("/tmp/prueba"), "piloto", "OGL", "XInput2/0/Virtual core pointer"

    def __init__(self):
        self.x = display.Display()
        # El Qt del AppImage es viejo: no dice qué es cada ventana, y el piloto no sabe cuál tapa a la sala.
        self.dice_las_clases = "AppImage" not in os.environ["DOLPHIN"]
        # Weston truena con las ventanas que cuelgan de la sala, y con él se cierra todo.
        self.pantalla_fragil = "WAYLAND_DISPLAY" in os.environ
        self.tropiezos = [puerto_ocupado_en_kde, menu_global, sin_pedir_la_accesibilidad, sin_el_canal]

    def abrir(self, orden, argumentos, ambiente):
        """En un grupo propio, como Burbuja."""
        ambiente = {k: v for k, v in {**os.environ, **ambiente}.items() if v is not None}
        nada = dict.fromkeys(("stdin", "stdout", "stderr"), subprocess.DEVNULL)
        return subprocess.Popen([*shlex.split(orden), *argumentos], process_group=0, env=ambiente, **nada)

    def matar(self, dolphin):
        with contextlib.suppress(ProcessLookupError):
            os.killpg(dolphin.pid, signal.SIGKILL)
        dolphin.wait()

    def ventanas(self, de=None):
        """{número: título} de las que están a la vista: las de ese Dolphin, o las de todos."""
        vistas = {}

        def mirar(v, hondo):
            for h in v.query_tree().children:
                with contextlib.suppress(error.XError, IndexError, ProcessLookupError):  # se cerró mientras se miraba
                    clase = h.get_wm_class()
                    if not clase or "dolphin" not in clase[1].lower() or h.get_attributes().map_state != X.IsViewable:
                        if hondo:
                            mirar(h, hondo - 1)
                    elif de is None or self._grupo(h) == de.pid:
                        titulo = h.get_full_property(self.x.intern_atom("_NET_WM_NAME"), X.AnyPropertyType)
                        vistas[h.id] = titulo.value.decode("utf-8", "replace") if titulo else ""

        mirar(self.x.screen().root, 3)
        return vistas

    def _grupo(self, ventana):
        """El servidor X sabe qué proceso la hizo, aunque viva dentro de un Flatpak."""
        r = self.x.res_query_client_ids([{"client": ventana.id, "mask": res.LocalClientPIDMask}])
        return os.getpgid(r.ids[0].value[0])

    def _mensaje(self, a_quien, ventana, tipo, dato, mascara=0):
        m = protocol.event.ClientMessage(window=ventana, client_type=self.x.intern_atom(tipo), data=(32, [dato, 0, 0, 0, 0]))
        a_quien.send_event(m, event_mask=mascara)
        self.x.flush()

    def cerrar(self, numero):
        """Como tocar la X."""
        v = self.x.create_resource_object("window", numero)
        self._mensaje(v, v, "WM_PROTOCOLS", self.x.intern_atom("WM_DELETE_WINDOW"))

    def minimizar(self, numero):
        v, raiz = self.x.create_resource_object("window", numero), self.x.screen().root
        self._mensaje(raiz, v, "WM_CHANGE_STATE", 3, X.SubstructureRedirectMask | X.SubstructureNotifyMask)

    def apretar(self, letra):
        codigo = self.x.keysym_to_keycode(XK.string_to_keysym(letra.lower()))
        for que in (X.KeyPress, X.KeyRelease):
            xtest.fake_input(self.x, que, codigo)
            self.x.sync()
            time.sleep(0.15)


def puerto_ocupado_en_kde(mesa):
    """KDE pone sus propias ventanas en lugar de los avisos de Qt."""
    return puerto_ocupado(mesa, ambiente={"XDG_CURRENT_DESKTOP": "KDE", "KDE_FULL_SESSION": "true", "KDE_SESSION_VERSION": "6"})


def menu_global(mesa):
    """En KDE los menús pueden ir arriba en la pantalla: Qt lo sabe porque alguien tiene este nombre, y no los enseña en la ventana."""
    nombre = "com.canonical.AppMenu.Registrar"
    menu = subprocess.Popen(["dbus-test-tool", "echo", f"--name={nombre}"])
    try:
        saludo = ["dbus-send", "--print-reply", f"--dest={nombre}", "/", "org.freedesktop.DBus.Peer.Ping"]
        esperar("que conteste", lambda: subprocess.run(saludo, capture_output=True).returncode == 0, 10)
        return {"ms": bien(mesa.aloja().contesta())["ms"]}
    finally:
        menu.kill()
        menu.wait()


def sin_pedir_la_accesibilidad(mesa):
    """Quien lo abre no la pidió. Según el escritorio, puede que Qt la dé de todos modos."""
    r = mesa.aloja(ambiente={"QT_LINUX_ACCESSIBILITY_ALWAYS_ON": None}).contesta()
    return {"ms": r["ms"]} if r["bien"] else dice(r, "SinPermiso")


def sin_el_canal(mesa):
    """Un sistema sin AT-SPI, o Burbuja abierta fuera del escritorio."""
    return dice(mesa.aloja(del_piloto={"DBUS_SESSION_BUS_ADDRESS": "unix:path=/tmp/no-hay"}).contesta(), "SinPermiso")


if __name__ == "__main__":
    main(Linux())
