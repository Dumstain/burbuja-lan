"""Maneja una `burbuja --consola`: le manda órdenes y sigue su estado. Lo usa red_real.py."""
import collections, ipaddress, json, os, queue, re, subprocess, sys, threading, time
from pathlib import Path

# Segundos que se le da a cada cosa; --plazo los multiplica.
PLAZOS = {"arranque": 60, "orden": 30, "red": 90, "sala": 180, "invitados": 900, "camino": 45, "toque": 90, "juego": 300, "amigos": 180,
          "corte": 60, "volver": 240, "salir": 20}
LINEA_MAXIMA = 4_000_000


class Fallo(Exception):
    pass


def limpiar(cosa):
    """Deja las direcciones de la burbuja y las de difusión; cualquier otra se tapa antes de que llegue a un informe."""
    if isinstance(cosa, dict):
        return {limpiar(k): limpiar(v) for k, v in cosa.items()}
    if isinstance(cosa, list):
        return [limpiar(x) for x in cosa]
    if not isinstance(cosa, str):
        return cosa

    def tapar(m):
        try:
            ip = ipaddress.ip_address(m.group())
        except ValueError:
            return m.group()
        propia = ip.version == 4 and ip in ipaddress.ip_network("192.168.0.0/16")
        return m.group() if propia or ip.is_loopback or ip.is_multicast or ip.is_unspecified or str(ip) == "255.255.255.255" else "[ip]"

    cosa = re.sub(r"(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?![\w]|\.\d)", tapar, cosa)
    return re.sub(r"(?<![\w:.])(?=[0-9a-fA-F]*:[0-9a-fA-F]*:)[0-9a-fA-F:]{3,39}(?![\w:])", tapar, cosa)


# Lo necesita la copia de Python que hace de juego, también cuando la abre Burbuja.
ENTORNO = {**os.environ, "PYTHONHOME": sys.base_prefix}


def orden_para(programa):
    return [sys.executable, programa] if programa.endswith(".py") else [str(Path(programa).resolve())]


class Consola:
    """Una Burbuja sin ventana. `estado` es la última foto; `dichos` junta lo que dijo cada quien, y `sucesos`, lo demás que pasó."""

    def __init__(self, programa, datos, plazo):
        self.plazo = plazo
        self.orden = [*orden_para(programa), "--consola", "--datos", datos]
        self.quejas = collections.deque(maxlen=30)
        # A quienes se les enseña cada foto nueva.
        self.testigos = []
        self.encender()

    def encender(self):
        self.estado = None
        self.dichos = collections.deque(maxlen=200)
        self.sucesos = collections.deque(maxlen=200)
        self.respuestas = collections.deque(maxlen=50)
        self.enviadas = self.contestadas = 0
        # Los distintos caminos que tuvo cada quien, en orden.
        self.caminos = collections.defaultdict(list)
        self.lineas = queue.Queue(maxsize=10_000)
        self.proceso = subprocess.Popen(self.orden, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                        encoding="utf-8", errors="replace", env=ENTORNO)
        for flujo, hacer in ((self.proceso.stdout, self.lineas.put), (self.proceso.stderr, self.quejas.append)):
            threading.Thread(target=self._leer, args=(flujo, hacer), daemon=True).start()

    @staticmethod
    def _leer(flujo, hacer):
        while linea := flujo.readline(LINEA_MAXIMA):
            hacer(linea.rstrip("\n"))
        hacer(None)

    def atender(self, hasta):
        """Procesa una línea que llegue antes de `hasta`."""
        try:
            linea = self.lineas.get(timeout=max(0.01, min(0.2, hasta - time.monotonic())))
        except queue.Empty:
            return
        if linea is None:
            self.lineas.put(None)  # Quien vuelva a preguntar oye lo mismo enseguida.
            try:
                codigo = self.proceso.wait(5)
            except subprocess.TimeoutExpired:
                codigo = "ninguno: cerró la salida y sigue abierta"
            raise Fallo(f"Burbuja se cerró (código {codigo})")
        try:
            dato = json.loads(linea)
            (llave, valor), = dato.items()
        except (ValueError, AttributeError):
            return
        if llave == "estado" and isinstance(valor, dict):
            self.estado = valor
            for m in self.sala().get("gente", []):
                vistos = self.caminos[m.get("id")]
                if vistos[-1:] != [m.get("camino")] and len(vistos) < 50:
                    vistos.append(m.get("camino"))
            for mira in self.testigos:
                mira(valor)
        elif llave == "respuesta":
            self.contestadas += 1
            self.respuestas.append((self.contestadas, valor))
        elif llave == "suceso":
            if isinstance(valor, dict) and isinstance(valor.get("Dijo"), dict):
                self.dichos.append((valor["Dijo"].get("de"), valor["Dijo"].get("texto")))
            else:
                self.sucesos.append(valor)
        elif llave == "error":
            raise Fallo(f"Burbuja no entendió una orden: {str(valor)[:200]}")

    def esperar(self, que, condicion, plazo, cada=None):
        """Atiende hasta que `condicion()` dé algo que valga. `cada`: (segundos, algo que repetir mientras tanto)."""
        hasta = time.monotonic() + plazo * self.plazo
        toca = 0
        while True:
            if (r := condicion()) not in (None, False):
                return r
            if time.monotonic() >= hasta:
                problema = (self.estado or {}).get("problema")
                raise Fallo(f"se acabó el tiempo esperando {que}" + (f"; problema: {problema}" if problema else ""))
            if cada and time.monotonic() >= toca:
                toca = time.monotonic() + cada[0]
                cada[1]()
            self.atender(hasta)

    def enviar(self, orden):
        try:
            self.proceso.stdin.write(json.dumps(orden) + "\n")
            self.proceso.stdin.flush()
        except OSError:
            raise Fallo("Burbuja ya no recibe órdenes") from None
        self.enviadas += 1
        return self.enviadas

    def mandar(self, orden):
        """Manda una orden y devuelve lo que vino en `Ok`."""
        cual = self.enviar(orden)
        nombre = orden if isinstance(orden, str) else next(iter(orden))
        r = self.esperar(f"la respuesta a {nombre}", lambda: next((v for n, v in self.respuestas if n == cual), None), PLAZOS["orden"])
        if not isinstance(r, dict) or "Ok" not in r:
            raise Fallo(f"{nombre} no salió: {r.get('Err') if isinstance(r, dict) else r}")
        return r["Ok"]

    def sala(self):
        return (self.estado or {}).get("sala") or {}

    def miembro(self, id):
        return next((m for m in self.sala().get("gente", []) if m.get("id") == id), None)

    def oir(self, que, de, texto, plazo):
        self.esperar(que, lambda: (de, texto) in self.dichos, plazo)

    def nacer(self, nombre=None):
        self.esperar("el primer estado", lambda: self.estado, PLAZOS["arranque"])
        if nombre:
            self.mandar({"PonerNombre": nombre})
        self.esperar("que la red esté lista", lambda: self.estado.get("red") == "Lista", PLAZOS["red"])

    def cortar(self):
        """La mata sin avisarle, como un apagón."""
        self.proceso.kill()
        self.proceso.wait(10)

    def cerrar(self):
        """Cierra la entrada, que es como se le pide salir. Falso si hubo que matarla."""
        try:
            self.proceso.stdin.close()
        except OSError:
            pass
        try:
            return self.proceso.wait(PLAZOS["salir"] * self.plazo) == 0
        except subprocess.TimeoutExpired:
            self.proceso.kill()
            self.proceso.wait(10)
            return False
