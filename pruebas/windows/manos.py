"""Las manos de la prueba en Windows: ratón, teclado y portapapeles de verdad."""
import ctypes, math, time
from ctypes import byref, sizeof, wintypes as w

from ventana_comun import esperar

from windows.sistema import NoEsta, k32, u32


class RATON(ctypes.Structure):
    _fields_ = [("x", w.LONG), ("y", w.LONG), ("dato", w.DWORD), ("banderas", w.DWORD), ("hora", w.DWORD), ("extra", ctypes.c_size_t)]


class TECLA(ctypes.Structure):
    _fields_ = [("vk", w.WORD), ("codigo", w.WORD), ("banderas", w.DWORD), ("hora", w.DWORD), ("extra", ctypes.c_size_t)]


class CUAL(ctypes.Union):
    _fields_ = [("raton", RATON), ("tecla", TECLA)]


class ENTRADA(ctypes.Structure):
    _fields_ = [("clase", w.DWORD), ("cual", CUAL)]


VK = dict(enter=0x0D, escape=0x1B, tab=0x09, espacio=0x20, derecha=0x27, suprimir=0x2E, win=0x5B, alt=0x12, control=0x11, f4=0x73)
EXTENDIDAS = {0x27, 0x2E, 0x5B}


def mandar(e):
    if u32.SendInput(1, byref(e), sizeof(e)) != 1:
        raise ctypes.WinError(ctypes.get_last_error())


def de_raton(banderas, x=0, y=0, dato=0):
    mandar(ENTRADA(0, CUAL(raton=RATON(x, y, dato & 0xFFFFFFFF, banderas, 0, 0))))


def raton(x, y):
    ancho, alto = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)
    de_raton(0x8001, math.ceil(x * 65536 / ancho), math.ceil(y * 65536 / alto))


def apuntar(x, y):
    raton(x - 6, y - 4)
    time.sleep(0.08)
    raton(x, y)
    time.sleep(0.25)


def apretar():
    de_raton(2)
    time.sleep(0.05)
    de_raton(4)
    time.sleep(0.12)


def clic(x, y):
    apuntar(x, y)
    apretar()


def arrastrar(x, y, dx, dy):
    raton(x, y)
    time.sleep(0.5)
    de_raton(2)
    time.sleep(0.25)
    for i in range(1, 13):
        raton(round(x + dx * i / 12), round(y + dy * i / 12))
        time.sleep(0.08)
    time.sleep(0.4)
    de_raton(4)
    time.sleep(1.2)


def rueda(pasos):
    """Positivo sube. Cada paso son 40 puntos de la hoja."""
    for _ in range(abs(pasos)):
        de_raton(0x0800, dato=120 if pasos > 0 else -120)
        time.sleep(0.03)
    time.sleep(0.45)


def _tecla(vk, arriba=False):
    mandar(ENTRADA(1, CUAL(tecla=TECLA(vk, u32.MapVirtualKeyW(vk, 0), (2 if arriba else 0) | (vk in EXTENDIDAS), 0, 0))))


def tecla(nombre, *con):
    codigos = [VK.get(c) or ord(c.upper()) for c in (*con, nombre)]
    for c in codigos:
        _tecla(c)
        time.sleep(0.03)
    for c in reversed(codigos):
        _tecla(c, True)
    time.sleep(0.05)


def escribir(texto, espera=0.02):
    """Letra por letra. `espera`, tras cada una: más larga donde Windows no alcanza."""
    for ch in texto:
        v = u32.VkKeyScanW(ch)
        if 0 <= v < 0x200:
            if v >> 8:
                _tecla(0x10)
            _tecla(v & 0xFF)
            _tecla(v & 0xFF, True)
            if v >> 8:
                _tecla(0x10, True)
        else:  # lo que este teclado no tiene, como los acentos
            for sube in (0, 2):
                mandar(ENTRADA(1, CUAL(tecla=TECLA(0, ord(ch), 4 | sube, 0, 0))))
        time.sleep(espera)


def traer_al_frente(hwnd):
    """Windows no deja que un programa cualquiera ponga una ventana al frente, salvo con Alt apretada."""
    _tecla(0x12)
    u32.SetForegroundWindow(hwnd)
    _tecla(0x12, True)
    return bool(esperar(lambda: u32.GetForegroundWindow() == hwnd, 1.5))


def portapapeles():
    if not esperar(lambda: u32.OpenClipboard(None), 3):
        raise NoEsta("el portapapeles está ocupado")
    try:
        h = u32.GetClipboardData(13)
        p = k32.GlobalLock(h) if h else None
        texto = ctypes.wstring_at(p) if p else ""
        if p:
            k32.GlobalUnlock(h)
        return texto
    finally:
        u32.CloseClipboard()


def vaciar_portapapeles():
    if esperar(lambda: u32.OpenClipboard(None), 3):
        u32.EmptyClipboard()
        u32.CloseClipboard()
