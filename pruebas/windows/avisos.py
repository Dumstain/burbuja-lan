"""Las ventanas que Windows pone por su cuenta: SmartScreen, el firewall y cualquier otra que nadie pidió."""
import re, threading, time
from ctypes import wintypes as w

from ventana_comun import esperar

from windows.manos import clic, tecla
from windows.ojos import foto, mundo, ojos
from windows.puesto import olvidar_reglas, reglas_de_windows
from windows.sistema import EJECUTABLES, Proceso, Ventana, procesos, u32, ventanas


# --- El firewall ---

def del_firewall():
    """Las ventanas del cuadro con el que Windows 11 pregunta por el firewall. Oscurece toda la pantalla y vive por encima de
    las demás: EnumWindows no lo da, hay que ir de una en una."""
    h, r = None, []
    for _ in range(5000):
        h = u32.FindWindowExW(None, h, None, None)
        if not h:
            break
        if u32.IsWindowVisible(h):
            v = Ventana(h)
            if v.programa.lower() == "pickerhost.exe":
                r.append(v)
    return r


def sin_pregunta():
    """Dos veces seguidas: si una ventana cualquiera se cierra a media lista, la lista queda corta."""
    return not del_firewall() and (time.sleep(0.15) or not del_firewall())


def atender(responde="cancelar"):
    """Si Windows pregunta por el firewall, le toma foto, apunta lo que dice y lo que deja escrito, y contesta. Dice si había."""
    vs = del_firewall()
    if not vs:
        return False
    time.sleep(0.7)
    vs = del_firewall() or vs
    medio = w.POINT(u32.GetSystemMetrics(0) // 2, u32.GetSystemMetrics(1) // 2)
    chicas = [v for v in vs if v.caja[2] - v.caja[0] < medio.x * 1.6 and v.caja[0] < medio.x < v.caja[2] and v.caja[1] < medio.y < v.caja[3]]
    cuadro = chicas[0] if chicas else Ventana(u32.GetAncestor(u32.WindowFromPoint(medio), 2))
    dice = ojos.letras(cuadro.hwnd)
    if len(mundo.firewall) < 8:
        foto("windows-pregunta-por-el-firewall", pantalla=True)
    si = responde == "permitir"
    boton = next((n for n in ojos.leer(cuadro.hwnd) if n.nombre in (("Allow", "Permitir") if si else ("Cancel", "Cancelar")) and n.caja[2] > n.caja[0]), None)
    l, t, r, b = cuadro.caja
    e = u32.GetDpiForWindow(cuadro.hwnd) / 96 or 1
    clic(*(boton.centro if boton else (round(l + (r - l) * (0.27 if si else 0.73)), round(b - 40 * e))))
    if not esperar(sin_pregunta, 5):
        tecla("escape")
        if not esperar(sin_pregunta, 3):
            for pid, n in procesos():
                if n.lower() == "pickerhost.exe":
                    Proceso(pid).matar()
    time.sleep(1)
    quedan = reglas_de_windows()
    mundo.firewall.append({"hora": time.strftime("%H:%M:%S"), "cuando": mundo.momento, "dice": dice, "contesto": responde, "reglas": quedan})
    print(f"  Windows pregunta por el firewall ({mundo.momento}): {dice}; se contesta «{responde}»; deja escrito: {quedan or 'nada'}")
    if mundo.vigia:
        mundo.vigia.pregunta = None
    if not mundo.deja_reglas:
        olvidar_reglas()
    return True


def pregunta_en(plazo, desde):
    """Espera a ver si Windows pregunta. Devuelve a los cuántos segundos de `desde`, o nada."""
    vio = esperar(lambda: mundo.vigia.pregunta, plazo)
    return round(vio - desde, 1) if vio else None


# --- Al abrir algo bajado de internet ---

def preguntas_de_windows():
    """El cuadro de SmartScreen y el de siempre."""
    r = []
    for v in ventanas():
        if re.search(r"Security Warning|Advertencia de seguridad", v.titulo):
            r.append((v, False))
        elif v.clase == "ApplicationFrameWindow" and re.search(r"protected your PC|protegi", " ".join(ojos.letras(v.hwnd))):
            r.append((v, True))
    return r


def contestar(cuenta):
    """Les dice que sí, como quien quiere abrir el programa. `cuenta` junta lo que decían."""
    for v, smartscreen in preguntas_de_windows():
        time.sleep(0.8)
        dice = " | ".join(ojos.letras(v.hwnd))
        foto("windows-pregunta", pantalla=True)
        if smartscreen:
            for palabras, x, y in ((("More info", "Más información"), 60, 130), (("Run anyway", "Ejecutar de todas formas"), 354, 457)):
                n = esperar(lambda: [n for n in ojos.leer(v.hwnd) if n.nombre in palabras], 3)
                clic(*(n[0].centro if n else (v.caja[0] + x, v.caja[1] + y)))
                if x == 60:
                    time.sleep(1)
                    dice = " | ".join(ojos.letras(v.hwnd))
                    foto("windows-pregunta-mas", pantalla=True)
        else:
            u32.SetForegroundWindow(v.hwnd)
            time.sleep(0.3)
            tecla("r", "alt")
        cuenta.append(f"{'SmartScreen' if smartscreen else v.titulo}: {dice[:500]}")
        print(f"  Windows pregunta: {cuenta[-1]}")
        esperar(lambda: not u32.IsWindow(v.hwnd) or not u32.IsWindowVisible(v.hwnd) or v.hwnd not in {x.hwnd for x in ventanas()}, 6)


# --- Todas las demás ---

class Vigia(threading.Thread):
    """Anota cada ventana ajena que aparece, y le toma una foto. También avisa si Windows pregunta por el firewall."""
    CONOCIDAS = {*EJECUTABLES, "carreralunar.exe", "python.exe", "notepad.exe"}

    def __init__(self):
        super().__init__(daemon=True)
        self.vistas, self.nuevas, self.fin = {v.hwnd for v in ventanas()}, [], threading.Event()
        self.fotos, self.pregunta = 0, None
        self.gastaban, self.miro = {}, time.perf_counter()

    def quien_trabaja(self):
        """Cada diez segundos apunta quién usó el procesador: para saber después por qué algo tardó."""
        paso = time.perf_counter() - self.miro
        if paso < 10:
            return
        self.miro, gastan = time.perf_counter(), {(pid, n): p.procesador() for pid, n in procesos() if (p := Proceso(pid)).asa}
        usan = sorted(((100 * (v - self.gastaban.get(k, v)) / paso, k[1]) for k, v in gastan.items()), reverse=True)
        self.gastaban = gastan
        with open(mundo.salida / "procesador.txt", "a", encoding="utf-8") as f:
            f.write(f"{time.strftime('%H:%M:%S')} {mundo.momento[:34]:34} {sum(x for x, _ in usan):4.0f} %: "
                    + ", ".join(f"{n} {x:.0f}" for x, n in usan[:6] if x >= 1) + "\n")

    def run(self):
        while not self.fin.wait(0.2):
            try:
                self.quien_trabaja()
                if sin_pregunta():
                    self.pregunta = None
                elif not self.pregunta:
                    self.pregunta = time.perf_counter()
                for v in ventanas():
                    if v.hwnd in self.vistas:
                        continue
                    self.vistas.add(v.hwnd)
                    dice = str(v)
                    if v.programa.lower() in self.CONOCIDAS or v.titulo == "Run" or v.clase == "Auto-Suggest Dropdown" or "Security Warning" in v.titulo:
                        continue
                    self.nuevas.append(dice)
                    print(f"  (ventana ajena: {dice})")
                    if self.fotos < 20:
                        self.fotos += 1
                        time.sleep(0.6)
                        foto("ajena", pantalla=True)
            except Exception as e:
                print("  (vigía:", e, ")")
