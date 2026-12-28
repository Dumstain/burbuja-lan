"""Burbujas de mentira de varias versiones, para probar pruebas/mezcla.py sin red ni tarjetas.

`Mundo` lleva la sala entera y contesta como dice el diseño: cada versión sabe lo suyo. Lo corre herramientas/probar_mezcla.py. Este mismo
archivo, llamado como `burbuja --consola`, solo pasa renglones entre quien lo abrió y el mundo de la variable FALSA_MUNDO. Cada PC es una
dirección 127.0.x.y, así que los juegos de prueba sí se conectan de verdad. No es parte de Burbuja.
"""
import json, os, secrets, socket, subprocess, sys, threading, time, tomllib
from pathlib import Path

NUEVA = (0, 1, 3)


class Pc:
    """Una computadora con su Burbuja."""

    def __init__(self, hola, archivo):
        self.version, self.datos, self.entorno, self.archivo = tuple(map(int, hola["version"].split("."))), hola["datos"], hola["entorno"], archivo
        self.id, self.nombre, self.juego, self.capsulas, self.mirada = secrets.token_hex(8), "", None, {}, None
        self.lugar = self.proceso = self.problema = self.ultimo = None
        self.entro = 0
        self.vivo = True

    @property
    def sabe(self):
        return self.version >= NUEVA

    @property
    def abierto(self):
        return self.proceso is not None and self.proceso.poll() is None

    def registra(self, texto):
        with open(Path(self.datos, "registro.txt"), "a", encoding="utf-8") as f:
            f.write(texto + "\n")

    def mandar(self, llave, valor):
        try:
            self.archivo.write(json.dumps({llave: valor}) + "\n")
            self.archivo.flush()
        except (OSError, ValueError):
            self.vivo = False


class Mal(Exception):
    """Lo que contesta una orden que no sale: código y dato."""


class Mundo:
    """La sala y quién está en ella. `falla` pide que algo salga mal, para ver que la prueba lo nota."""

    def __init__(self, red, falla=""):
        self.red, self.falla = red, falla
        self.pcs, self.dentro, self.juegos, self.jefe, self.pase = [], [], [], None, ""
        self.juego = self.capsula = self.aloja = None
        self.en_marcha = self.compartida = False
        self.apartadas = set()
        self.candado, self.sigue = threading.RLock(), True
        self.oye = socket.create_server(("127.0.0.1", 0))
        self.puerto = self.oye.getsockname()[1]
        threading.Thread(target=self.recibir, daemon=True).start()
        threading.Thread(target=self.latir, daemon=True).start()

    def cerrar(self):
        """Se acabó: que no quede ningún juego de prueba corriendo."""
        self.sigue = False
        self.oye.close()
        for juego in self.juegos:
            if juego.poll() is None:
                juego.kill()
            juego.wait(10)

    def recibir(self):
        while True:
            try:
                c, _ = self.oye.accept()
            except OSError:
                return
            threading.Thread(target=self.atender, args=(c,), daemon=True).start()

    def atender(self, c):
        archivo = c.makefile("rw", encoding="utf-8", newline="\n")
        pc = Pc(json.loads(archivo.readline()), archivo)
        with self.candado:
            self.pcs.append(pc)
        try:
            for linea in archivo:
                orden = json.loads(linea)
                nombre, dato = (orden, None) if isinstance(orden, str) else next(iter(orden.items()))
                with self.candado:
                    try:
                        r = {"Ok": self.hacer(pc, nombre, dato) or "Hecho"}
                    except Mal as e:
                        r = {"Err": {"codigo": e.args[0], "dato": (e.args[1:] or (None,))[0]}}
                    pc.mandar("respuesta", r)
                    pc.mandar("estado", self.estado(pc))
        except OSError:
            pass
        with self.candado:
            self.sacar(pc)
            self.pcs.remove(pc)
        c.close()

    def latir(self):
        while self.sigue:
            time.sleep(0.05)
            with self.candado:
                self.pulso()
                for pc in self.pcs:
                    if (e := self.estado(pc)) != pc.ultimo:
                        pc.ultimo = e
                        pc.mandar("estado", e)

    def pulso(self):
        a = self.aloja
        if a and not a["pc"].abierto and time.monotonic() - a["desde"] > 1:
            self.aloja, self.en_marcha = None, False
        elif a and not a["lista"]:
            a["lista"] = self.contesta(self.ip(a["pc"]))
        if self.jefe and not self.jefe.sabe and self.en_marcha and not self.jefe.abierto:
            self.en_marcha = False

    @staticmethod
    def contesta(ip):
        with socket.socket() as s:
            s.settimeout(0.05)
            return s.connect_ex((ip, 28302)) == 0

    # --- La sala ---

    def ip(self, pc):
        return f"127.0.{self.red}.{pc.lugar}"

    def sacar(self, pc):
        if pc not in self.dentro:
            return
        if pc is self.jefe:
            for x in [x for x in self.dentro if x is not pc]:
                self.dentro.remove(x)
                x.problema = {"codigo": "SalaCerrada", "dato": None}
                x.mandar("suceso", {"Revento": {"por": "SalaCerrada"}})
            self.jefe = self.juego = self.capsula = None
        if self.aloja and self.aloja["pc"] is pc:
            self.aloja, self.en_marcha = None, False
        self.dentro.remove(pc)

    def quien_aloja(self):
        return self.aloja["pc"] if self.aloja else self.jefe

    def entiende(self, pc):
        """Quien abrió ya sabe que esa persona entiende lo nuevo: tardó un poco en contestar."""
        return pc.sabe and time.monotonic() - pc.entro > 0.3

    def pone(self, pc):
        """La cápsula que recibe esa persona."""
        if not self.capsula:
            return None
        h, cap, mia = self.quien_aloja(), self.capsula, pc is self.jefe
        ajena = self.jefe.sabe and h is not self.jefe and not mia and not self.entiende(pc)
        if self.falla == "completa-a-la-vieja":
            ajena = False
        if self.falla == "completa-al-entrar" and time.monotonic() - pc.entro < 4:
            ajena, h = False, self.jefe
        if self.falla == "sin-regreso" and self.aloja is None and not pc.sabe and getattr(pc, "vacia", False):
            ajena = True
        pc.vacia = getattr(pc, "vacia", False) or ajena
        paso = {"texto": cap["paso"].replace("{host}", h.nombre), "copiar": self.ip(h)}
        directa = pc is not h and not ajena and (mia or cap["id"] in pc.capsulas)
        r = {"id": "" if ajena else cap["id"], "nombre": cap["nombre"], "pasos": [] if pc is h else [paso], "servidor": None, "registro": [],
             "entrada": "PorPasos" if pc is h or ajena else "Directa" if directa else "FaltaCapsula"}
        if pc.sabe:
            r["reparto"] = None
            if mia and self.falla != "sin-reparto":
                demas = [x for x in self.dentro if x is not pc]
                r["reparto"] = {"tienen": [x.id for x in demas if x.sabe and cap["id"] in x.capsulas], "ofrecida": self.compartida,
                                "no_pueden": [x.id for x in demas if not x.sabe and time.monotonic() - x.entro > 1]}
        return r

    def sala(self, pc):
        if pc not in self.dentro:
            return None
        tocada = self.falla == "corta-a-la-vieja" and self.compartida and not pc.sabe
        gente = [{"id": x.id, "nombre": x.nombre, "ip": self.ip(x), "anfitrion": x is self.jefe, "camino": "Directo", "ms": 3, "con_tarjeta": True,
                  "listo": False, "jugando": x.abierto} for x in self.dentro if x is not pc]
        s = {"anfitrion": self.jefe.id, "nombre_anfitrion": self.jefe.nombre, "soy_anfitrion": pc is self.jefe, "mi_ip": self.ip(pc), "gente": gente,
             "fase": "Reconectando" if tocada else "Abierta", "enlace": f"https://ejemplo.invalid/u#{'x' * 200}.{self.pase}" if pc is self.jefe else None,
             "listo": False, "capsula": self.pone(pc), "juego": None,
             "escudo": {"puertas": [{"puerto": p, "udp": u, "abierta": True} for p, u in ((28301, True), (28302, False), (28304, True))]}}
        if self.juego:
            s["juego"] = {"nombre": self.juego, "mio": pc.juego and pc.juego["id"], "en_marcha": self.en_marcha, "abierto": pc.abierto}
        if pc.sabe:
            a = self.aloja and {"quien": self.aloja["pc"].id, "lista": self.aloja["lista"]}
            if not self.jefe.sabe:
                a = {"quien": self.jefe.id, "lista": self.jefe.abierto} if self.en_marcha else None
            s |= {"aloja": a or None, "puedo_alojar": bool(self.juego and not a and (pc is self.jefe or self.jefe.sabe)), "oferta": self.oferta(pc)}
        return s

    def oferta(self, pc):
        if not (self.compartida and self.capsula and pc is not self.jefe and self.entiende(pc)) or self.capsula["id"] in pc.capsulas:
            return None
        return {"de": self.jefe.id, "id": self.capsula["id"], "nombre": self.capsula["nombre"], "version": "1.0.0", "tengo_otra": False, "apartada": False}

    def estado(self, pc):
        return {"yo": {"id": pc.id, "nombre": pc.nombre}, "red": "Lista" if pc.nombre else "Buscando", "sala": self.sala(pc), "problema": pc.problema,
                "juegos": [pc.juego] if pc.juego else [], "capsulas": [{"id": x} for x in ["blur", *pc.capsulas]]}

    # --- Las órdenes ---

    def abrir(self, pc, como_anfitrion):
        """El juego de esa PC, con los argumentos de su cápsula, si la tiene y es la de la sala."""
        cap = self.pone(pc)
        lineas = self.capsula if pc is self.jefe else pc.capsulas.get(cap["id"])
        args = (lineas["host"] if como_anfitrion else lineas["guest"]) if lineas else []
        ip = {"{host_ip}": self.ip(self.quien_aloja()), "{my_ip}": self.ip(pc)}
        if self.falla == "alojar-en-la-vieja-abre" and not self.jefe.sabe:
            como_anfitrion = True
        pc.proceso = subprocess.Popen([pc.juego["ruta"], *(ip.get(x, x) for x in args)], cwd=Path(pc.juego["ruta"]).parent, env=pc.entorno,
                                      stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.juegos.append(pc.proceso)

    def leer(self, pc, carpeta):
        """Cada versión, su formato."""
        if pc.version < (0, 1, 2):
            d = tomllib.loads((Path(carpeta) / "capsula.toml").read_text(encoding="utf-8"))
            cambia = {"{ip_anfitrion}": "{host_ip}", "{mi_ip}": "{my_ip}"}
            cap = {"id": d["id"], "nombre": d["nombre"], "host": d["lanzar"]["anfitrion"], "guest": d["lanzar"]["invitado"],
                   "paso": d["pasos"][0]["es"].replace("{anfitrion}", "{host}"), "copiar": d["pasos"][0]["copiar"]}
        else:
            d = tomllib.loads((Path(carpeta) / "capsule.toml").read_text(encoding="utf-8"))
            cambia = {}
            cap = {"id": d["id"], "nombre": d["name"], "host": d["launch"]["host"], "guest": d["launch"]["guest"], "paso": d["steps"][0]["es"],
                   "copiar": d["steps"][0]["copy"]}
        return cap | {k: [cambia.get(x, x) for x in cap[k]] for k in ("host", "guest")}

    def hacer(self, pc, nombre, dato):
        dentro = pc in self.dentro
        if nombre in ("Alojar", "CompartirCapsula", "MirarOferta", "InstalarOferta") and not pc.sabe:
            pc.mandar("error", nombre)
            raise Mal("Interno")
        if nombre == "PonerNombre":
            pc.nombre = dato
            pc.registra("empieza")
        elif nombre == "AgregarJuego":
            pc.juego = {"id": "mano:1", "nombre": dato["nombre"], "ruta": dato["programa"]}
        elif nombre == "AbrirSala":
            self.jefe, self.dentro, self.pase, pc.lugar = pc, [pc], secrets.token_hex(4), 1
        elif nombre == "AbrirEnlace":
            if not self.jefe or not dato.endswith("." + self.pase):
                raise Mal("EnlaceNoSirve")
            pc.lugar, pc.problema, pc.entro, pc.vacia = pc.lugar or max(x.lugar for x in self.dentro) + 1, None, time.monotonic(), False
            self.dentro.append(pc)
            if self.jefe.sabe and self.falla != "callada-con-la-vieja":
                pc.registra("quien abrió dice quién aloja" if pc.sabe else "un mensaje de la sala que no se entiende")
        elif nombre == "RenovarEnlace":
            self.pase = secrets.token_hex(4)
        elif nombre == "Salir":
            self.sacar(pc)
        elif nombre == "MirarCapsula":
            pc.mirada = self.leer(pc, dato)
            return {"Capsula": {"capsula": {"id": pc.mirada["id"]}, "ya_la_tengo": False}}
        elif nombre == "InstalarCapsula":
            pc.capsulas[pc.mirada["id"]] = pc.mirada
        elif nombre == "ElegirJuego":
            self.juego, self.capsula = pc.juego["nombre"], next(iter(pc.capsulas.values()), None)
        elif nombre == "Decir":
            for x in self.dentro:
                x.mandar("suceso", {"Dijo": {"de": pc.id, "texto": dato}})
        elif nombre == "ProbarRed":
            return {"Oyeron": [x.id for x in self.dentro if x is not pc]}
        elif nombre == "CompartirCapsula":
            if pc is not self.jefe or not self.capsula:
                raise Mal("Interno", "la cápsula la comparte quien abrió la burbuja")
            self.compartida = True
        elif nombre == "MirarOferta":
            if not self.oferta(pc):
                raise Mal("CapsulaNoSirve")
            pc.mirada = dict(self.capsula)
            if self.falla == "se-instala-sola":
                pc.capsulas[pc.mirada["id"]] = pc.mirada
            return {"Capsula": {"capsula": {"id": pc.mirada["id"]}, "ya_la_tengo": False}}
        elif nombre == "InstalarOferta":
            pc.capsulas[pc.mirada["id"]] = pc.mirada
        elif nombre == "Alojar" and dentro and not self.jefe.sabe and pc is not self.jefe:
            if self.falla == "alojar-en-la-vieja-abre":
                self.abrir(pc, True)
            raise Mal("Interno", "en esta burbuja aloja quien la abrió")
        elif nombre == "Alojar" and dentro and self.aloja and self.aloja["pc"] is not pc:
            raise Mal("YaAlojan", self.aloja["pc"].nombre)
        elif nombre in ("Alojar", "Jugar") and dentro:
            alojo = nombre == "Alojar" or (pc is self.jefe and not self.aloja)
            if alojo:
                self.en_marcha = True
                if self.jefe.sabe:
                    self.aloja = {"pc": pc, "lista": False, "desde": time.monotonic()}
                for x in self.dentro:
                    x.mandar("suceso", "AJugar")
            self.abrir(pc, alojo)
        else:
            raise Mal("Interno", f"{nombre} aquí no")
        return None


def consola():
    """Los renglones van y vienen del mundo tal cual."""
    s = socket.create_connection(("127.0.0.1", int(os.environ["FALSA_MUNDO"])))
    archivo = s.makefile("rw", encoding="utf-8", newline="\n")
    archivo.write(json.dumps({"version": os.environ["FALSA_VERSION"], "datos": sys.argv[sys.argv.index("--datos") + 1], "entorno": dict(os.environ)}) + "\n")
    archivo.flush()

    def vuelta():
        for linea in archivo:
            sys.stdout.write(linea)
            sys.stdout.flush()

    threading.Thread(target=vuelta, daemon=True).start()
    for linea in sys.stdin:
        archivo.write(linea)
        archivo.flush()
    time.sleep(0.2)


if __name__ == "__main__":
    for flujo in (sys.stdin, sys.stdout):
        flujo.reconfigure(encoding="utf-8")
    if "--version" in sys.argv:
        print(f"Burbuja LAN {os.environ['FALSA_VERSION']}")
    else:
        consola()
