"""Los ojos de la prueba en Windows: la ventana leída por UI Automation, como un lector de pantalla, y las fotos."""
import io, sys, threading, time
from pathlib import Path

from PIL import Image, ImageDraw, ImageGrab

from ventana_comun import medir_foto

from windows.manos import raton, rueda
from windows.sistema import T, dichos, tapar, u32

TIPOS = {50020: "texto", 50026: "grupo", 50032: "ventana", 50033: "panel", 50025: "otro", 50029: "renglón"}
TOCABLES = {"button", "switch", "radio", "textbox"}


class Mundo:
    """Lo que va cambiando durante la prueba y todas las piezas miran."""

    def __init__(self):
        self.app, self.vigia, self.antes = None, None, None
        self.cuenta, self.perdidos, self.candado = 0, 0, threading.Lock()
        # Las veces que Windows preguntó por el firewall, qué se estaba haciendo, y si se deja lo que escribe al contestar.
        self.firewall, self.momento, self.deja_reglas = [], "", False

    def empezar(self, programa, salida):
        self.programa, self.salida = Path(programa).resolve(), Path(salida).resolve()
        self.fotos, self.arboles = self.salida / "fotos", self.salida / "leido"
        for d in (self.fotos, self.arboles):
            d.mkdir(parents=True, exist_ok=True)
        self.cuenta = max([int(f.name[:3]) for f in self.fotos.glob("[0-9]*.jpg")] or [0])


mundo = Mundo()


# --- Leer ---

class Nodo:
    """Una cosa de la ventana, como la recibe un lector de pantalla."""

    def __init__(self, e):
        lee, r = e.GetCachedPropertyValue, e.CachedBoundingRectangle
        self.e, self.nombre = e, lee(30005) or ""
        self.papel = lee(30101) or TIPOS.get(lee(30003), str(lee(30003)))
        self.foco, self.enfocable, self.activo = bool(lee(30008)), bool(lee(30009)), bool(lee(30010))
        self.encendido, self.elegido = lee(30086) == 1, bool(lee(30079))
        self.valor, self.pid, self.marco = lee(30045) or "", lee(30002), lee(30024) or ""
        self.caja = (r.left, r.top, r.right, r.bottom)
        self.id = tuple(lee(30000) or e.GetRuntimeId() or ())

    @property
    def centro(self):
        l, t, r, b = self.caja
        return (l + r) // 2, (t + b) // 2

    def __str__(self):
        l, t, r, b = self.caja
        como = [x for x, si in (("foco", self.foco), ("apagado", not self.activo), ("sí", self.encendido and self.papel in ("switch", "button")),
                                ("elegido", self.elegido)) if si]
        return f"{self.papel:9} «{self.nombre}»" + (f" = «{self.valor}»" if self.valor and self.valor != self.nombre else "") \
            + f"  {r - l}×{b - t} en ({l},{t})" + (f"  [{', '.join(como)}]" if como else "")


class Ojos:
    def __init__(self):
        sys.coinit_flags = 0  # así UI Automation no necesita que este programa atienda mensajes
        import comtypes.client
        comtypes.client.GetModule("UIAutomationCore.dll")
        from comtypes.gen import UIAutomationClient as uia
        self.falla = comtypes.COMError
        self.u = comtypes.client.CreateObject(uia.CUIAutomation8, interface=uia.IUIAutomation2)
        self.u.AutoSetFocus, self.u.ConnectionTimeout, self.u.TransactionTimeout = False, 5000, 8000
        self.todo, self.pide = self.u.CreateTrueCondition(), self.u.CreateCacheRequest()
        for p in (30000, 30001, 30002, 30003, 30005, 30008, 30009, 30010, 30024, 30045, 30079, 30086, 30101):
            self.pide.AddProperty(p)

    def bajo(self, e):
        a = e.FindAllBuildCache(4, self.todo, self.pide)
        # Windows agrega por su cuenta la barra de título de siempre, que esta ventana no tiene.
        return [n for n in (Nodo(a.GetElement(i)) for i in range(a.Length)) if n.marco != "Win32"]

    def leer(self, hwnd):
        for _ in range(3):
            try:
                return self.bajo(self.u.ElementFromHandle(hwnd))
            except self.falla:
                time.sleep(0.2)
        return []

    def enfocado(self):
        try:
            return Nodo(self.u.GetFocusedElementBuildCache(self.pide))
        except (self.falla, ValueError):
            return None

    def letras(self, hwnd):
        """Lo que dice una ventana cualquiera, también las de Windows."""
        try:
            a = self.u.ElementFromHandle(hwnd).FindAllBuildCache(4, self.todo, self.pide)
            return list(dict.fromkeys(n for n in (a.GetElement(i).GetCachedPropertyValue(30005) for i in range(a.Length)) if n))
        except self.falla:
            return []


ojos = Ojos()


class Mirada:
    """Lo que la ventana publica en un instante. `dentro` es lo de la hoja abierta, o todo si no hay."""

    def __init__(self, app):
        self.app, self.nodos = app, ojos.leer(app.hwnd)
        self.techo = app.caja()[1] + 64 * app.escala()
        hojas = [n for n in self.nodos if n.papel == "dialog"]
        self.hoja, self.dentro = (hojas[-1] if hojas else None), self.nodos
        if self.hoja:
            try:
                self.dentro = ojos.bajo(self.hoja.e)
            except ojos.falla:  # se cerró entre las dos lecturas
                self.hoja = None
        # La hoja se publica sin caja. Si no cabe entera trae una barra, y la caja de la barra es justo lo que se ve de ella.
        self.barra = next((n for n in self.dentro if n.papel == "scrollbar" and n.caja[3] > n.caja[1]), None) if self.hoja else None

    @property
    def titulo(self):
        return self.hoja.nombre if self.hoja else None

    @property
    def frase(self):
        return next((n.nombre for n in self.nodos if n.papel == "status" and n.caja[1] < self.techo), "")

    @property
    def avisos(self):
        return [n.nombre for n in self.nodos if n.papel in ("status", "alert") and n.caja[1] >= self.techo]

    @property
    def parrafos(self):
        return [n.nombre for n in self.dentro if n.papel == "texto"]

    def busca(self, clave, papel=None, **huecos):
        """Los que se llaman así en cualquiera de los dos idiomas: primero los de la hoja, si hay una."""
        nombres = dichos(clave, **huecos)

        def si(n):
            return n.nombre in nombres and (n.papel == papel if papel else n.papel in TOCABLES)
        return [n for n in self.dentro if si(n)] or [n for n in self.nodos if si(n)]

    def dice(self, clave, **huecos):
        return any(n.nombre in dichos(clave, **huecos) for n in self.dentro)

    def zona(self):
        """De dónde a dónde se ve el contenido de la hoja."""
        e, (_, t, _, b) = self.app.escala(), self.app.caja()
        return (self.barra.caja[1] + 10 * e, self.barra.caja[3] - 22 * e) if self.barra else (t, b)

    def medio(self):
        """Un punto adentro de la hoja, para la rueda del ratón."""
        (l, _, r, _), (arriba, abajo) = self.app.caja(), self.zona()
        return (l + r) // 2, round((arriba + abajo) / 2)


def boton_de_la_barra():
    """El botón de Burbuja en la barra de tareas, si está."""
    return next((n for n in ojos.leer(u32.FindWindowW("Shell_TrayWnd", None)) if n.nombre.startswith("Burbuja") and n.caja[2] > n.caja[0]), None)


# --- Fotos ---

def medir(im):
    """Como `medir_foto`, de una imagen que no está en el disco."""
    b = io.BytesIO()
    im.convert("RGB").resize((236, 152), Image.NEAREST).save(b, "BMP")
    return medir_foto(b, (0, 0, 236, 152))


def recorte(caja=None):
    im = ImageGrab.grab()
    if not caja:
        return im
    l, t, r, b = max(0, caja[0]), max(0, caja[1]), min(im.width, caja[2]), min(im.height, caja[3])
    return im.crop((l, t, r, b)) if r > l and b > t else im


def foto(nombre, app=None, pantalla=False, im=None):
    """Guarda la foto de la ventana (o de toda la pantalla, o la que se le dé) y, al lado, lo que se podía leer en ese momento."""
    with mundo.candado:
        mundo.cuenta += 1
        n = mundo.cuenta
    im = im or recorte(None if pantalla or not app else app.caja()).convert("RGB")
    ruta = mundo.fotos / f"{n:03d}-{nombre}.jpg"
    im.save(ruta, quality=90, subsampling=0)
    if app:
        try:
            (mundo.arboles / f"{n:03d}-{nombre}.txt").write_text(tapar("\n".join(map(str, app.mirar().nodos))), encoding="utf-8")
        except Exception as e:  # la foto vale aunque no se pueda leer
            print("  (sin leer:", e, ")")
    print(f"  foto {ruta.name}")
    return ruta.name, medir(im)


def hoja_entera(app, nombre):
    """La hoja abierta en cuantas fotos haga falta, bajando con la rueda. Vuelve a subir al terminar."""
    foto(nombre, app)
    k = 1
    while k < 6:
        m = app.mirar()
        if not m.barra or max((n.caja[3] for n in m.dentro if n.papel not in ("grupo", "scrollbar")), default=0) <= m.barra.caja[3]:
            break
        raton(*m.medio())
        rueda(-max(3, int((m.zona()[1] - m.zona()[0]) / app.escala() / 40 * 0.8)))
        k += 1
        foto(f"{nombre}-{k}", app)
    if k > 1:
        rueda(25)


def cuadros(a, segundos=4):
    """Cuántos cuadros por segundo se ven: las veces que cambia un pedazo de agua."""
    l, _, _, b = a.caja()
    antes, cambios, t0 = None, 0, time.perf_counter()
    while (paso := time.perf_counter() - t0) < segundos:
        ahora = hash(ImageGrab.grab((l + 40, b - 190, l + 200, b - 150)).tobytes())
        cambios += antes is not None and ahora != antes
        antes = ahora
    return round(cambios / paso, 1)


def quieta(a, hasta):
    """Lo más que ese pedazo de agua estuvo sin moverse, en segundos, mientras `hasta()` no diga que ya."""
    l, _, _, b = a.caja()
    antes, desde, mayor = None, time.perf_counter(), 0
    while not hasta():
        ahora, t = hash(ImageGrab.grab((l + 40, b - 190, l + 200, b - 150)).tobytes()), time.perf_counter()
        mayor = max(mayor, t - desde)
        if ahora != antes:
            antes, desde = ahora, t
    return round(mayor, 1)


def encimados(app):
    """Lo que se puede tocar y se pisa con otro, o se sale de la ventana."""
    m, (l, t, r, b) = app.mirar(), app.caja()
    ns = [n for n in m.dentro if n.papel in TOCABLES and n.caja[2] > n.caja[0]]
    if m.barra:
        arriba, abajo = m.zona()
        ns = [n for n in ns if arriba <= n.centro[1] <= abajo or n.nombre in T["cerrar"]]
    malos = [f"«{n.nombre}» se sale de la ventana" for n in ns
             if n.caja[0] < l - 2 or n.caja[1] < t - 2 or n.caja[2] > r + 2 or n.caja[3] > b + 2]
    for i, a in enumerate(ns):
        for c in ns[i + 1:]:
            ancho = min(a.caja[2], c.caja[2]) - max(a.caja[0], c.caja[0])
            alto = min(a.caja[3], c.caja[3]) - max(a.caja[1], c.caja[1])
            chico = min((x.caja[2] - x.caja[0]) * (x.caja[3] - x.caja[1]) for x in (a, c))
            if ancho > 0 and alto > 0 and ancho * alto > 0.25 * chico:
                malos.append(f"«{a.nombre}» y «{c.nombre}» se pisan")
    return malos


def laminas():
    """Seis fotos por lámina, para mirarlas de corrido."""
    fotos, carpeta = sorted(mundo.fotos.glob("*.jpg")), mundo.salida / "laminas"
    carpeta.mkdir(exist_ok=True)
    for i in range(0, len(fotos), 6):
        lamina = Image.new("RGB", (1480, 1530), (40, 40, 40))
        for k, f in enumerate(fotos[i:i + 6]):
            im = Image.open(f)
            im.thumbnail((730, 485), Image.LANCZOS)
            x, y = 5 + (k % 2) * 740, 5 + (k // 2) * 508
            lamina.paste(im, (x, y + 16))
            ImageDraw.Draw(lamina).text((x, y), f.stem, fill=(255, 255, 255))
        lamina.save(carpeta / f"{i // 6 + 1:02d}.jpg", quality=86)
