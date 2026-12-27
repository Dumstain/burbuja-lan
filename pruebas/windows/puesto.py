"""Lo que Burbuja deja en la PC, preguntado a Windows: la tarjeta, las reglas, el controlador, el programa instalado y sus datos."""
import ctypes, glob, ipaddress, os, re, threading, time, winreg
from ctypes import byref, wintypes as w
from pathlib import Path

from ventana_comun import anotar

from windows.ojos import mundo
from windows.sistema import PV, V4, V6, ajena, burbujas, clave, correr, hay_clave, iph, tapar

HKCU, HKLM = winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE
DATOS = Path(os.environ["APPDATA"]) / "Burbuja LAN"
DESCARGADA = Path(os.environ["USERPROFILE"]) / "Downloads" / "Burbuja-LAN.exe"
INSTALADA = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Burbuja LAN" / "Burbuja LAN.exe"
MENU = Path(os.environ["APPDATA"]) / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Burbuja LAN.lnk"
FIREWALL = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules"


# --- Mientras hay sala ---

def hay_tarjeta():
    n, b, r = w.ULONG(60000), None, 111
    while r == 111:
        b = ctypes.create_string_buffer(n.value)
        r = iph.GetAdaptersAddresses(0, 0x10E, None, b, byref(n))
    p = ctypes.addressof(b) if r == 0 else None
    while p:
        if ctypes.wstring_at(PV.from_address(p + 72).value) == "Burbuja LAN":
            return True
        p = PV.from_address(p + 8).value
    return False


def puertos_udp(pid):
    """Los puertos UDP que ese proceso tiene abiertos hacia afuera, sin decir en qué dirección."""
    r, suyo = set(), pid.to_bytes(4, "little")
    for familia, largo, puerto, de in ((2, 12, 4, 8), (23, 28, 20, 24)):
        n = w.DWORD(0)
        iph.GetExtendedUdpTable(None, byref(n), False, familia, 1, 0)
        b = ctypes.create_string_buffer(n.value + 8192)
        n.value = len(b)
        if iph.GetExtendedUdpTable(b, byref(n), False, familia, 1, 0) != 0:
            continue
        todo = b.raw
        for i in range(4, 4 + largo * int.from_bytes(todo[:4], "little"), largo):
            if todo[i + de:i + de + 4] != suyo:
                continue
            d = ipaddress.ip_address(todo[i:i + (4 if familia == 2 else 16)])
            if not d.is_loopback:
                donde = "todas" if d.is_unspecified else "la tarjeta" if str(d).startswith("192.168.") else "otra"
                r.add(f"{donde} {'v4' if familia == 2 else 'v6'}:{int.from_bytes(todo[i + puerto:i + puerto + 2], 'big')}")
    return r


def direccion():
    s = correr(["netsh", "interface", "ipv4", "show", "addresses", "name=Burbuja LAN"])[1]
    m = re.search(r"\b192\.168\.\d{1,3}\.\d{1,3}\b", s)
    return m.group(0) if m else None


def todas_las_reglas():
    """Las del firewall, como las guarda Windows: con qué nombre las apunta y qué dicen."""
    for _ in range(5):
        try:
            with winreg.OpenKey(HKLM, FIREWALL) as k:
                return {n: str(v) for n, v, _ in (winreg.EnumValue(k, i) for i in range(winreg.QueryInfoKey(k)[1]))}
        except OSError:  # cambiaron mientras se leían
            time.sleep(0.05)
    return {}


def reglas():
    """Las que pone la sala."""
    return {n: v for n, v in todas_las_reglas().items() if "|Name=Burbuja LAN-sala|" in v}


def reglas_de_windows():
    """Las que Windows escribe por su cuenta cuando pregunta por Burbuja."""
    return [v for v in todas_las_reglas().values() if re.search(r"\|App=[^|]*burbuja[^|\\]*\.exe\|", v, re.I) and "|Name=Burbuja LAN-sala|" not in v]


def olvidar_reglas():
    """Como si la persona nunca hubiera contestado."""
    for r in reglas_de_windows():
        nombre, programa = re.search(r"\|Name=([^|]*)\|", r).group(1), re.search(r"\|App=([^|]*)\|", r).group(1)
        correr(["netsh", "advfirewall", "firewall", "delete", "rule", f"name={nombre}", f"program={os.path.expandvars(programa)}"])


def carpetas():
    return glob.glob(r"C:\Program Files\Burbuja LAN-adaptador-*")


def puesto():
    """Lo que una sala deja puesto en la PC."""
    return {"ayudantes": len(burbujas("ayudante")), "tarjeta": hay_tarjeta(), "reglas": len(reglas()), "carpetas": len(carpetas())}


class Cronista(threading.Thread):
    """Apunta en qué segundo se va cada cosa que la sala tiene puesta. Es un solo hilo y ya sabe qué mirar: busca antes al ayudante,
    sus reglas y su carpeta. Buscarlo todo en cada vuelta se atrasaba diez segundos mientras Burbuja dibuja por software."""

    def __init__(self, pid):
        super().__init__(daemon=True)
        ayudantes, nombres, suyas = [p for _, p in burbujas("ayudante")], list(reglas()), carpetas()
        self.mira = {
            "ayudante": lambda: sum(p.vive() for p in ayudantes),
            "tarjeta": lambda: int(hay_tarjeta()),
            "reglas": lambda: sum(clave(HKLM, FIREWALL, n) is not None for n in nombres),
            "carpeta": lambda: sum(os.path.isdir(c) for c in suyas),
            "puertos UDP": lambda: len(puertos_udp(pid)),
        }
        self.habia, self.vio, self.fin = {que: cuantas() for que, cuantas in self.mira.items()}, [], threading.Event()
        self.start()

    def run(self):
        ahora = dict(self.habia)
        while any(ahora.values()) and not self.fin.wait(0.01):
            for que, cuantas in self.mira.items():
                n = cuantas()
                if n != ahora[que]:
                    self.vio.append((time.perf_counter(), que, ahora[que], n))
                    ahora[que] = n

    def cuenta(self, desde, plazo=30):
        """Espera a que se vaya todo. Dice cuántos segundos tardó, qué se queda y en qué orden pasó."""
        self.join(max(0, desde + plazo - time.perf_counter()))
        self.fin.set()
        orden = [(round(t - desde, 2), f"{que}: {antes} → {n}") for t, que, antes, n in self.vio if t >= desde]
        quedan = puesto() | {"puertos UDP": self.mira["puertos UDP"]()}
        return orden[-1][0] if orden else None, {que: n for que, n in quedan.items() if n}, orden


def en_irse(plazo=30):
    """Espera a que se vaya lo que puso la sala. Devuelve lo que se queda."""
    hasta = time.monotonic() + plazo
    while (quedan := {que: n for que, n in puesto().items() if n}) and time.monotonic() < hasta:
        time.sleep(0.1)
    return quedan


# --- Lo demás ---

def controlador():
    """Los paquetes del controlador Wintun que Windows tiene guardados."""
    partes = re.split(r"\n\s*\n", correr(["pnputil", "/enum-drivers"])[1])
    return [re.search(r"oem\d+\.inf", p).group(0) for p in partes if "wintun" in p.lower() and re.search(r"oem\d+\.inf", p)]


def en_aplicaciones():
    """Los valores de nuestra entrada de Aplicaciones instaladas, o nada."""
    try:
        with winreg.OpenKey(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Burbuja LAN") as k:
            return {n: v for n, v, _ in (winreg.EnumValue(k, i) for i in range(winreg.QueryInfoKey(k)[1]))}
    except OSError:
        return {}


def desinstaladores():
    """Lo que saldría en Aplicaciones instaladas."""
    r = []
    for raiz, donde in ((HKCU, "HKCU"), (HKLM, "HKLM")):
        base = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
        try:
            with winreg.OpenKey(raiz, base) as k:
                nombres = [winreg.EnumKey(k, i) for i in range(winreg.QueryInfoKey(k)[0])]
        except OSError:
            continue
        r += [f"{donde}\\{n}" for n in nombres if "burbuja" in f"{n} {clave(raiz, base + chr(92) + n, 'DisplayName')}".lower()]
    return r


def lo_suyo():
    """De lo que «Quitar» promete llevarse, lo que está."""
    hay = {"programa": INSTALADA.exists(), "carpeta del programa": INSTALADA.parent.exists(), "menú Inicio": MENU.exists(),
           "burbuja://": hay_clave(HKCU, r"Software\Classes\burbuja"), "Aplicaciones instaladas": desinstaladores(),
           "tarjeta": hay_tarjeta(), "reglas": len(reglas()), "carpeta del controlador": carpetas(), "controlador": controlador(),
           "apunte del controlador": hay_clave(HKLM, r"SOFTWARE\Burbuja LAN-controlador"), "procesos": [x for x, _ in burbujas()],
           "datos": sorted(x.name for x in DATOS.iterdir()) if DATOS.exists() else []}
    return {k: v for k, v in hay.items() if v}


BUSCA = re.compile(r"burbuja|wintun|3f0f6f0e-7c1b", re.I)


def inventario():
    """Todo lo que en el registro y en el disco nombra a Burbuja, a Wintun o a su tarjeta."""
    t0, halladas = time.perf_counter(), set()

    def baja(raiz, etiqueta, ruta):
        try:
            k = winreg.OpenKey(raiz, ruta, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY)
        except OSError:
            return
        hijas = []
        with k:
            cuantas, valores, _ = winreg.QueryInfoKey(k)
            for i in range(valores):
                try:
                    nombre, dato, _ = winreg.EnumValue(k, i)
                except OSError:
                    break
                if isinstance(dato, bytes):
                    dato = dato[:4000].decode("utf-16-le", "ignore")
                if BUSCA.search(f"{nombre}={dato}"):
                    halladas.add(f"{etiqueta}\\{ruta} → {nombre or '(principal)'}")
            for i in range(cuantas):
                try:
                    hijas.append(winreg.EnumKey(k, i))
                except OSError:
                    break
        for h in hijas:
            if BUSCA.search(h):
                halladas.add(f"{etiqueta}\\{ruta}\\{h}")
            baja(raiz, etiqueta, f"{ruta}\\{h}")

    baja(HKCU, "HKCU", "Software")
    for r in (r"SYSTEM\CurrentControlSet", r"SYSTEM\DriverDatabase", r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\NetworkList",
              r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Setup",
              r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags"):
        baja(HKLM, "HKLM", r)

    def mira(carpeta, hondo):
        try:
            for f in os.scandir(carpeta):
                if BUSCA.search(f.name):
                    halladas.add(f.path)
                elif hondo and f.is_dir(follow_symlinks=False):
                    mira(f.path, hondo - 1)
        except OSError:
            pass
    for c, hondo in ((r"C:\Program Files", 0), (os.environ["APPDATA"], 5), (os.environ["LOCALAPPDATA"], 3), (os.environ["TEMP"], 1),
                     (r"C:\ProgramData", 2), (r"C:\Windows\INF", 0), (r"C:\Windows\System32\drivers", 0), (r"C:\Windows\Prefetch", 0),
                     (r"C:\Windows\System32\DriverStore\FileRepository", 0), (os.environ["USERPROFILE"], 1)):
        mira(c, hondo)
    # Los paquetes de controladores tienen nombres propios: se miran por dentro.
    halladas |= {f"controlador {x}" for x in controlador()}
    print(f"  (inventario: {len(halladas)} cosas en {time.perf_counter() - t0:.0f} s)")
    return halladas


def registro():
    """Lo que Burbuja escribió de sí misma."""
    return "".join(f.read_text(encoding="utf-8", errors="replace") for f in (DATOS / "registro.anterior.txt", DATOS / "registro.txt") if f.is_file())


def guardar_registro():
    """Una copia de lo que Burbuja escribió, y que no lleve direcciones."""
    texto = registro()
    if texto:
        malas = [x for forma in (V4, V6) for x in forma.findall(texto) if ajena(x)]
        anotar("1", "FALLA" if malas else "PASA", f"su registro, de {len(texto.splitlines())} renglones, enseña {len(malas)} direcciones IP")
        with open(mundo.salida / "registro-de-burbuja.txt", "a", encoding="utf-8") as g:
            g.write(f"--- {time.strftime('%H:%M:%S')}\n{tapar(texto)}\n")
