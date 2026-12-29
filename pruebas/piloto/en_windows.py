"""El piloto contra Dolphin de verdad en Windows: ver comun.py. Lo que hace la persona por su cuenta (apretar teclas, cerrar, minimizar, escribir en
otra ventana) va por Win32."""
import ctypes, json, os, re, shutil, subprocess, sys, time, tkinter
from concurrent.futures import ThreadPoolExecutor
from ctypes import wintypes
from pathlib import Path

from comun import Fallo, bien, dice, esperar, main

U = ctypes.WinDLL("user32")
CADA_UNA = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
WM_CLOSE, SW_MINIMIZE, SOLTAR_TECLA, APRETAR_RATON, SOLTAR_RATON = 0x10, 6, 2, 2, 4
SIEMPRE_ENCIMA, YA_NO, SIN_MOVERLA = -1, -2, 0x13


class Windows:
    base, piloto, grafica, control = Path(r"C:\prueba"), "piloto.exe", "D3D", "DInput/0/Keyboard Mouse"
    dice_las_clases, pantalla_fragil = True, False

    def __init__(self):
        self.abiertos = set()
        self.tropiezos = [dolphin_de_administrador, la_persona_escribe, sus_ajustes_quedan_igual, una_ruta_larga]

    def abrir(self, orden, argumentos, ambiente):
        p = subprocess.Popen(f"{orden} {subprocess.list2cmdline(argumentos)}", env={**os.environ, **ambiente}, stdin=subprocess.DEVNULL)
        self.abiertos.add(p.pid)
        return p

    def matar(self, dolphin):
        dolphin.kill()
        dolphin.wait()
        self.abiertos.discard(dolphin.pid)

    def ventanas(self, de=None):
        """{número: título} de las que están a la vista: las de ese Dolphin, o las de todos."""
        vistas, suyas = {}, self.abiertos if de is None else {de.pid}

        def una(ventana, _):
            pid, titulo = wintypes.DWORD(), ctypes.create_unicode_buffer(256)
            U.GetWindowThreadProcessId(ventana, ctypes.byref(pid))
            if pid.value in suyas and U.IsWindowVisible(ventana):
                U.GetWindowTextW(ventana, titulo, len(titulo))
                vistas[ventana] = titulo.value
            return True

        U.EnumWindows(CADA_UNA(una), 0)
        return vistas

    def cerrar(self, ventana):
        """Como tocar la X."""
        U.PostMessageW(ventana, WM_CLOSE, 0, 0)

    def minimizar(self, ventana):
        U.ShowWindowAsync(ventana, SW_MINIMIZE)

    def apretar(self, letra, segundos=0.15):
        for como in (0, SOLTAR_TECLA):
            U.keybd_event(ord(letra), U.MapVirtualKeyW(ord(letra), 0), como, 0)
            time.sleep(segundos)


def dolphin_de_administrador(mesa):
    """Estos tropiezos corren como administrador. El piloto de aquí no: Windows no lo deja tocar a ese Dolphin."""
    x = mesa.aloja()
    bien(x.contesta())
    orden = [sys.executable, Path(__file__).with_name("como_persona.py"), mesa.a.piloto, "sala", "--pid", str(x.dolphin.pid)]
    return dice(json.loads(subprocess.run(orden, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, timeout=30).stdout), "SinPermiso")


def la_persona_escribe(mesa):
    """Dolphin ya abrió y la persona se fue a escribir a otra ventana. Nada de lo que hace el piloto le quita el teclado."""
    suya = tkinter.Tk()
    suya.attributes("-fullscreen", True)
    texto = tkinter.Text(suya)
    texto.pack(fill="both", expand=True)
    suya.update()
    numero, mandadas = int(suya.frame(), 16), 0
    encima = lambda cuanto: U.SetWindowPos(numero, wintypes.HWND(cuanto), 0, 0, 0, 0, SIN_MOVERLA)

    def clic():
        suya.update()
        if U.GetForegroundWindow() == numero:
            return True
        U.SetCursorPos(300, 300)
        U.mouse_event(APRETAR_RATON, 0, 0, 0, 0)
        U.mouse_event(SOLTAR_RATON, 0, 0, 0, 0)

    def a_escribir(dolphin):
        esperar("la ventana de Dolphin", lambda: mesa.s.ventanas(dolphin), 30)
        time.sleep(1)
        encima(SIEMPRE_ENCIMA)
        esperar("tener el teclado", clic, 10, 0.3)
        encima(YA_NO)

    def escribir_mientras(hacer):
        nonlocal mandadas
        tarea = ThreadPoolExecutor(1).submit(hacer)
        while not tarea.done():
            mesa.s.apretar("A", 0.02)
            mandadas += 1
            suya.update()
        return bien(tarea.result())["ms"]

    try:
        x = mesa.aloja(antes=a_escribir)
        medidas = {"alojar": escribir_mientras(x.contesta)}
        y = mesa.entra(antes=a_escribir)
        medidas["entrar"] = escribir_mientras(y.contesta)
        medidas["empezar"] = escribir_mientras(x.empezar)
        suya.update()
        if (llegaron := len(texto.get("1.0", "end-1c"))) != mandadas or U.GetForegroundWindow() != numero:
            raise Fallo(f"le quitó el teclado: escribió {mandadas} letras y le llegaron {llegaron}")
        return {"letras": llegaron, **medidas}
    finally:
        suya.destroy()


def sus_ajustes_quedan_igual(mesa):
    """Lo que pone Burbuja es solo por esa vez. Se cierra como lo haría la persona, que es cuando Dolphin los guarda."""
    x = mesa.aloja()
    ini = x.casa / "Config" / "Dolphin.ini"
    suyos = ini.read_text(encoding="utf-8").splitlines()
    bien(x.contesta())
    x.cerrar_sala()
    mesa.s.cerrar(x.ventana("Dolphin"))
    x.dolphin.wait(20)
    # Los números los escribe en hexadecimal.
    quedan = re.sub("0x[0-9a-f]+", lambda n: str(int(n[0], 16)), ini.read_text(encoding="utf-8")).splitlines()
    if cambiados := [r for r in suyos if r not in quedan]:
        raise Fallo(f"cambiaron {cambiados}")
    return {"renglones": len(suyos)}


def una_ruta_larga(mesa):
    """Windows no abre una de más de 259 letras si no se le escribe completa. En las máquinas de GitHub ese límite viene quitado."""
    subprocess.check_output(r"reg add HKLM\SYSTEM\CurrentControlSet\Control\FileSystem /v LongPathsEnabled /t REG_DWORD /d 0 /f")
    disco = mesa.s.base.joinpath(*["muy, muy honda" * 6] * 4, "Mi canción.iso")
    completa = Path(f"\\\\?\\{disco}")
    completa.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(mesa.a.disco, completa)
    return {"letras": len(str(disco)), "ms": bien(mesa.aloja(disco=disco).contesta())["ms"]}


if __name__ == "__main__":
    main(Windows())
