"""Windows por dentro, para la prueba de la ventana: los textos del programa, lo que se anota, los procesos y las ventanas."""
import ctypes, ipaddress, re, subprocess, sys, threading, time, winreg
from ctypes import byref, sizeof, wintypes as w
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]


class NoEsta(Exception):
    """Algo que hacía falta no apareció."""


# --- Lo que se dice ---

def textos():
    """Los textos del programa en sus dos idiomas, leídos de su propia tabla."""
    todo = (RAIZ / "crates" / "textos" / "src" / "tabla.rs").read_text(encoding="utf-8")
    frase = r'"((?:[^"\\]|\\.)*)"'
    return {c: (es, en) for c, es, en in re.findall(rf"(\w+)(?:\([^)]*\))?\s*:\s*{frase}\s*,\s*{frase}\s*;", todo)}


T = textos()


def dichos(clave, **huecos):
    """Las dos formas de decir algo de la tabla; lo que no está en ella vale tal cual."""
    return tuple(x.format(**huecos) for x in T[clave]) if clave in T else (clave,)


V4 = re.compile(r"(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?![\w]|\.\d)")
V6 = re.compile(r"(?<![\w:.])(?=[0-9a-fA-F]*:[0-9a-fA-F]*:)[0-9a-fA-F:]{3,39}(?![\w:])")


def ajena(ip):
    """Una dirección que no se debe enseñar. Las de la burbuja, las de la propia PC y las de difusión no son de nadie."""
    try:
        d = ipaddress.ip_address(ip)
    except ValueError:
        return False
    casa = d.version == 4 and d in ipaddress.ip_network("192.168.0.0/16")
    return not (casa or d.is_loopback or d.is_multicast or d.is_unspecified or d.version == 4 and d.is_reserved)


def tapar(texto):
    texto = re.sub(r"(burbujalan\.com/(?:en/)?|burbuja-lan\.pages\.dev/(?:en/)?|burbuja://)([ua])([#/])[a-z2-7]{20,}[^\s\"'<>]*", r"\1\2\3(…)", str(texto))
    for forma in (V4, V6):
        texto = forma.sub(lambda m: "(ip)" if ajena(m.group(0)) else m.group(0), texto)
    return texto


class Diario:
    """Por aquí pasa todo lo que se imprime: sale sin direcciones ni enlaces de nadie, con su segundo, y se queda en pasos.txt."""

    def __init__(self, ruta):
        self.pantalla, self.archivo = sys.stdout, open(ruta, "a", encoding="utf-8")
        self.nacio, self.candado, self.a_medias = time.perf_counter(), threading.Lock(), {}

    def write(self, texto):
        yo = threading.get_ident()
        *enteros, resto = (self.a_medias.pop(yo, "") + texto).split("\n")
        if resto:
            self.a_medias[yo] = resto
        segundo = f"{time.perf_counter() - self.nacio:6.1f}  "
        with self.candado:
            for renglon in enteros:
                for donde in (self.pantalla, self.archivo):
                    donde.write(segundo + tapar(renglon) + "\n")
                    donde.flush()
        return len(texto)

    def flush(self):
        pass


def correr(orden, plazo=120):
    try:
        p = subprocess.run([str(x) for x in orden], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                           timeout=plazo, creationflags=0x08000000)
    except subprocess.TimeoutExpired:
        return None, f"no terminó en {plazo} s"
    return p.returncode, p.stdout.decode("utf-8", "replace").replace("\r", "").strip()


def ps(orden, plazo=120):
    return correr(["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command",
                   "[Console]::OutputEncoding=[Text.Encoding]::UTF8;$ProgressPreference='SilentlyContinue';" + orden], plazo)[1]


def clave(raiz, ruta, nombre=""):
    """Lo que dice un valor del registro, o nada si no está."""
    try:
        with winreg.OpenKey(raiz, ruta) as k:
            return winreg.QueryValueEx(k, nombre)[0]
    except OSError:
        return None


def hay_clave(raiz, ruta):
    try:
        winreg.OpenKey(raiz, ruta).Close()
        return True
    except OSError:
        return False


# --- Lo que se le pide a Windows ---

u32, k32 = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)
dwm, iph, nt = (ctypes.WinDLL(x) for x in ("dwmapi", "iphlpapi", "ntdll"))
adv = ctypes.WinDLL("advapi32", use_last_error=True)
ENUMERA = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
PV, PU, INT = ctypes.c_void_p, ctypes.POINTER(w.UINT), ctypes.c_int
for _b, _n, _r, *_a in [
    (u32, "SetProcessDpiAwarenessContext", w.BOOL, PV), (u32, "GetDpiForWindow", w.UINT, w.HWND),
    (u32, "EnumWindows", w.BOOL, ENUMERA, w.LPARAM), (u32, "FindWindowW", w.HWND, w.LPCWSTR, w.LPCWSTR),
    (u32, "FindWindowExW", w.HWND, w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR),
    (u32, "GetWindowTextW", INT, w.HWND, w.LPWSTR, INT), (u32, "GetClassNameW", INT, w.HWND, w.LPWSTR, INT),
    (u32, "GetWindowRect", w.BOOL, w.HWND, ctypes.POINTER(w.RECT)), (u32, "GetClientRect", w.BOOL, w.HWND, ctypes.POINTER(w.RECT)),
    (u32, "ClientToScreen", w.BOOL, w.HWND, ctypes.POINTER(w.POINT)), (u32, "IsWindow", w.BOOL, w.HWND),
    (u32, "IsWindowVisible", w.BOOL, w.HWND), (u32, "IsIconic", w.BOOL, w.HWND), (u32, "IsZoomed", w.BOOL, w.HWND),
    (u32, "GetWindowThreadProcessId", w.DWORD, w.HWND, ctypes.POINTER(w.DWORD)), (u32, "GetForegroundWindow", w.HWND),
    (u32, "SetForegroundWindow", w.BOOL, w.HWND), (u32, "ShowWindow", w.BOOL, w.HWND, INT),
    (u32, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM), (u32, "WindowFromPoint", w.HWND, w.POINT),
    (u32, "SendMessageW", w.LPARAM, w.HWND, w.UINT, w.WPARAM, w.LPARAM),
    (u32, "SetWindowPos", w.BOOL, w.HWND, w.HWND, INT, INT, INT, INT, w.UINT), (u32, "GetAncestor", w.HWND, w.HWND, w.UINT),
    (u32, "SendInput", w.UINT, w.UINT, PV, INT), (u32, "VkKeyScanW", ctypes.c_short, w.WCHAR),
    (u32, "MapVirtualKeyW", w.UINT, w.UINT, w.UINT), (u32, "GetSystemMetrics", INT, INT),
    (u32, "SystemParametersInfoW", w.BOOL, w.UINT, w.UINT, PV, w.UINT), (u32, "OpenClipboard", w.BOOL, w.HWND),
    (u32, "GetClipboardData", w.HANDLE, w.UINT), (u32, "CloseClipboard", w.BOOL), (u32, "EmptyClipboard", w.BOOL),
    (u32, "ChangeDisplaySettingsExW", w.LONG, w.LPCWSTR, PV, w.HWND, w.DWORD, PV),
    (u32, "EnumDisplaySettingsW", w.BOOL, w.LPCWSTR, w.DWORD, PV),
    (u32, "GetDisplayConfigBufferSizes", w.LONG, w.UINT, PU, PU),
    (u32, "QueryDisplayConfig", w.LONG, w.UINT, PU, PV, PU, PV, PV),
    (u32, "DisplayConfigGetDeviceInfo", w.LONG, PV), (u32, "DisplayConfigSetDeviceInfo", w.LONG, PV),
    (k32, "OpenProcess", w.HANDLE, w.DWORD, w.BOOL, w.DWORD), (k32, "CloseHandle", w.BOOL, w.HANDLE),
    (k32, "WaitForSingleObject", w.DWORD, w.HANDLE, w.DWORD), (k32, "TerminateProcess", w.BOOL, w.HANDLE, w.UINT),
    (k32, "GetExitCodeProcess", w.BOOL, w.HANDLE, ctypes.POINTER(w.DWORD)),
    (k32, "QueryFullProcessImageNameW", w.BOOL, w.HANDLE, w.DWORD, w.LPWSTR, ctypes.POINTER(w.DWORD)),
    (k32, "GetProcessTimes", w.BOOL, w.HANDLE, PV, PV, PV, PV), (k32, "K32GetProcessMemoryInfo", w.BOOL, w.HANDLE, PV, w.DWORD),
    (k32, "K32EnumProcessModulesEx", w.BOOL, w.HANDLE, PV, w.DWORD, ctypes.POINTER(w.DWORD), w.DWORD),
    (k32, "K32GetModuleFileNameExW", w.DWORD, w.HANDLE, PV, w.LPWSTR, w.DWORD),
    (k32, "CreateToolhelp32Snapshot", w.HANDLE, w.DWORD, w.DWORD), (k32, "Process32FirstW", w.BOOL, w.HANDLE, PV),
    (k32, "Process32NextW", w.BOOL, w.HANDLE, PV), (k32, "GlobalLock", PV, w.HANDLE), (k32, "GlobalUnlock", w.BOOL, w.HANDLE),
    (dwm, "DwmGetWindowAttribute", w.LONG, w.HWND, w.DWORD, PV, w.DWORD),
    (adv, "OpenProcessToken", w.BOOL, w.HANDLE, w.DWORD, ctypes.POINTER(w.HANDLE)),
    (adv, "GetTokenInformation", w.BOOL, w.HANDLE, INT, PV, w.DWORD, ctypes.POINTER(w.DWORD)),
    (adv, "SetTokenInformation", w.BOOL, w.HANDLE, INT, PV, w.DWORD),
    (adv, "CreateRestrictedToken", w.BOOL, w.HANDLE, w.DWORD, w.DWORD, PV, w.DWORD, PV, w.DWORD, PV, ctypes.POINTER(w.HANDLE)),
    (adv, "ConvertStringSidToSidW", w.BOOL, w.LPCWSTR, PV), (adv, "ConvertSidToStringSidW", w.BOOL, PV, PV),
    (adv, "ConvertStringSecurityDescriptorToSecurityDescriptorW", w.BOOL, w.LPCWSTR, w.DWORD, PV, PV),
    (adv, "GetSecurityDescriptorDacl", w.BOOL, PV, PV, PV, PV), (k32, "GetCurrentProcess", w.HANDLE),
    (adv, "CreateProcessAsUserW", w.BOOL, w.HANDLE, w.LPCWSTR, w.LPWSTR, PV, PV, w.BOOL, w.DWORD, PV, w.LPCWSTR, PV, PV),
    (iph, "GetAdaptersAddresses", w.ULONG, w.ULONG, w.ULONG, PV, PV, ctypes.POINTER(w.ULONG)),
    (iph, "GetExtendedUdpTable", w.DWORD, PV, ctypes.POINTER(w.DWORD), w.BOOL, w.ULONG, INT, w.ULONG),
    (nt, "NtQueryInformationProcess", w.LONG, w.HANDLE, INT, PV, w.ULONG, PV),
]:
    _f = getattr(_b, _n)
    _f.restype, _f.argtypes = _r, _a
u32.SetProcessDpiAwarenessContext(PV(-4))  # todas las medidas, en píxeles de verdad y no en los de la escala


# --- Procesos ---

class FICHA(ctypes.Structure):
    _fields_ = [("mide", w.DWORD), ("_a", w.DWORD), ("pid", w.DWORD), ("_b", ctypes.c_size_t), ("_c", w.DWORD), ("hilos", w.DWORD),
                ("padre", w.DWORD), ("_d", w.LONG), ("_e", w.DWORD), ("nombre", w.WCHAR * 260)]


class MEMORIA(ctypes.Structure):
    _fields_ = [("mide", w.DWORD), ("_a", w.DWORD), ("pico", ctypes.c_size_t), ("ahora", ctypes.c_size_t),
                *((f"_{i}", ctypes.c_size_t) for i in range(6)), ("suya", ctypes.c_size_t)]


def procesos():
    """(pid, nombre) de todo lo que corre."""
    foto_de, f, lista = k32.CreateToolhelp32Snapshot(2, 0), FICHA(), []
    f.mide = sizeof(f)
    sigue = k32.Process32FirstW(foto_de, byref(f))
    while sigue:
        lista.append((f.pid, f.nombre))
        sigue = k32.Process32NextW(foto_de, byref(f))
    k32.CloseHandle(foto_de)
    return lista


class Proceso:
    """Un proceso abierto: aunque termine, dice con qué código, cuándo nació y cuánto gastó."""

    def __init__(self, pid):
        self.pid = pid
        self.asa = k32.OpenProcess(0x101C11, False, pid) or k32.OpenProcess(0x101000, False, pid)

    def __del__(self):
        if self.asa:
            k32.CloseHandle(self.asa)

    def espera(self, segundos):
        return k32.WaitForSingleObject(self.asa, int(segundos * 1000)) == 0

    def vive(self):
        return bool(self.asa) and not self.espera(0)

    def codigo(self):
        n = w.DWORD()
        return n.value if not self.vive() and k32.GetExitCodeProcess(self.asa, byref(n)) else None

    def ruta(self):
        n, b = w.DWORD(1024), ctypes.create_unicode_buffer(1024)
        return b.value if k32.QueryFullProcessImageNameW(self.asa, 0, b, byref(n)) else ""

    def orden(self):
        b, n = ctypes.create_string_buffer(66000), w.ULONG()
        if nt.NtQueryInformationProcess(self.asa, 60, b, len(b), byref(n)) != 0:
            return ""
        largo, donde = ctypes.c_ushort.from_buffer(b).value, ctypes.c_size_t.from_buffer(b, 8).value
        return ctypes.wstring_at(donde, largo // 2)

    def elevado(self):
        """Si corre como administrador; nada si no se puede saber."""
        ficha, si, n = w.HANDLE(), w.DWORD(), w.DWORD()
        if not adv.OpenProcessToken(self.asa, 8, byref(ficha)):
            return None
        bien = adv.GetTokenInformation(ficha, 20, byref(si), 4, byref(n))
        k32.CloseHandle(ficha)
        return bool(si.value) if bien else None

    def _tiempos(self):
        t = (ctypes.c_uint64 * 4)()
        k32.GetProcessTimes(self.asa, *(byref(t, 8 * i) for i in range(4)))
        return t

    def nacio(self):
        return self._tiempos()[0] / 1e7 - 11644473600

    def procesador(self):
        return sum(self._tiempos()[2:4]) / 1e7

    def memoria(self):
        """MB suyos, en uso, y lo más que tuvo en uso."""
        m = MEMORIA()
        m.mide = sizeof(m)
        k32.K32GetProcessMemoryInfo(self.asa, byref(m), m.mide)
        return m.suya >> 20, m.ahora >> 20, m.pico >> 20

    def bibliotecas(self):
        todas, n, b = (PV * 1024)(), w.DWORD(), ctypes.create_unicode_buffer(1024)
        if not k32.K32EnumProcessModulesEx(self.asa, todas, sizeof(todas), byref(n), 3):
            return []
        return [b.value for h in todas[:n.value // 8] if k32.K32GetModuleFileNameExW(self.asa, h, b, 1024)]

    def detener(self):
        nt.NtSuspendProcess(self.asa)

    def seguir(self):
        nt.NtResumeProcess(self.asa)

    def matar(self):
        k32.TerminateProcess(self.asa, 1)
        self.espera(10)


def abrir_sin_permisos(programa):
    """Lo abre como cualquier persona, sin permisos de administrador. En la máquina de GitHub el Explorador los tiene, y con él todo lo
    que abre: ahí Windows nunca pregunta."""
    def bien(r):
        if not r:
            raise ctypes.WinError(ctypes.get_last_error())
    mia, suya, n = w.HANDLE(), w.HANDLE(), w.DWORD()
    bien(adv.OpenProcessToken(k32.GetCurrentProcess(), 0xF01FF, byref(mia)))
    bien(adv.CreateRestrictedToken(mia, 4, 0, None, 0, None, 0, None, byref(suya)))  # 4: como la que da Windows a un administrador
    # Lo que abra es de la persona y no de los administradores, y corre con la confianza de siempre.
    persona, letras, media, permisos, lista = ctypes.create_string_buffer(256), w.LPWSTR(), PV(), PV(), PV()
    bien(adv.GetTokenInformation(mia, 1, persona, 256, byref(n)))
    quien = PV.from_buffer(persona)
    bien(adv.ConvertSidToStringSidW(quien, byref(letras)))
    bien(adv.ConvertStringSidToSidW("S-1-16-8192", byref(media)))
    bien(adv.ConvertStringSecurityDescriptorToSecurityDescriptorW(f"D:(A;;GA;;;{letras.value})(A;;GA;;;BA)(A;;GA;;;SY)", 1, byref(permisos), None))
    bien(adv.GetSecurityDescriptorDacl(permisos, byref(w.BOOL()), byref(lista), byref(w.BOOL())))
    for cual, dato in ((4, (PV * 1)(quien.value)), (6, (PV * 1)(lista.value)), (25, (PV * 2)(media.value, 0x20))):
        bien(adv.SetTokenInformation(suya, cual, dato, sizeof(dato)))
    arranque, salio = ctypes.create_string_buffer(104), (w.HANDLE * 3)()
    arranque[0] = 104
    bien(adv.CreateProcessAsUserW(suya, None, ctypes.create_unicode_buffer(f'"{programa}"'), None, None, False, 0, None, str(Path(programa).parent), arranque, salio))
    for asa in (mia, suya, *salio[:2]):
        k32.CloseHandle(asa)


# Compilada, descargada e instalada.
EJECUTABLES = ("burbuja.exe", "burbuja-lan.exe", "burbuja lan.exe")


def burbujas(papel=None):
    """Los procesos de Burbuja vivos, con su papel según cómo los llamaron."""
    r = []
    for pid, nombre in procesos():
        if nombre.lower() in EJECUTABLES:
            p = Proceso(pid)
            o = p.orden()
            suyo = next((v for k, v in (("--adaptador", "ayudante"), ("--capsula", "cápsula"), ("--consola", "consola")) if k in o), "ventana")
            if p.vive() and papel in (None, suyo):
                r.append((suyo, p))
    return r


# --- Ventanas ---

def caja_de(hwnd):
    r = w.RECT()
    u32.GetWindowRect(hwnd, byref(r))
    return r.left, r.top, r.right, r.bottom


def adentro_de(hwnd):
    """Lo que la ventana pinta, sin los bordes que Windows no enseña: agrandada, el marco se sale 8 píxeles de la pantalla."""
    r, p = w.RECT(), w.POINT()
    u32.GetClientRect(hwnd, byref(r))
    u32.ClientToScreen(hwnd, byref(p))
    return p.x, p.y, p.x + r.right, p.y + r.bottom


class Ventana:
    def __init__(self, hwnd):
        b, pid = ctypes.create_unicode_buffer(400), w.DWORD()
        u32.GetWindowTextW(hwnd, b, 400)
        self.hwnd, self.titulo = hwnd, b.value
        u32.GetClassNameW(hwnd, b, 400)
        u32.GetWindowThreadProcessId(hwnd, byref(pid))
        self.clase, self.pid, self.caja = b.value, pid.value, caja_de(hwnd)

    @property
    def programa(self):
        return Path(Proceso(self.pid).ruta()).name

    def __str__(self):
        l, t, r, b = self.caja
        return f"«{self.titulo}» [{self.clase}] de {self.programa}, {r - l}×{b - t} en ({l},{t})"


def ventanas():
    """Las que se ven o están en la barra de tareas, de adelante hacia atrás."""
    r = []

    def mira(h, _):
        oculta = w.DWORD()
        dwm.DwmGetWindowAttribute(h, 14, byref(oculta), 4)
        if u32.IsWindowVisible(h) and not oculta.value:
            v = Ventana(h)
            if v.caja[2] - v.caja[0] > 1 and v.caja[3] - v.caja[1] > 1:
                r.append(v)
        return True
    u32.EnumWindows(ENUMERA(mira), 0)
    return r


def principal(menos=()):
    """La ventana de Burbuja, si hay una."""
    for v in ventanas():
        if v.titulo == "Burbuja LAN" and v.clase != "#32770" and v.pid not in menos and v.programa.lower() in EJECUTABLES:
            return v
    return None


def barra_de_tareas():
    h = u32.FindWindowW("Shell_TrayWnd", None)
    return caja_de(h) if h else None
