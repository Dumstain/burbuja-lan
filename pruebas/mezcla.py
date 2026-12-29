"""Versiones distintas de Burbuja en una misma burbuja de verdad, cada una en su máquina, manejando `burbuja --consola`.

    python mezcla.py reparto --nueva 0.1.3 --media 0.1.2 --vieja 0.1.1
    python mezcla.py estar --escena abre-nueva --soy vieja --gente abre=0.1.3,nueva=0.1.3,media=0.1.2,vieja=0.1.1 \\
        --programa burbuja --datos d1 --enlace enlace.txt --informe informe.json
    python mezcla.py juntar informes/*.json --esperados abre-nueva-abre abre-nueva-vieja --salida informe.json

Todos hacen las mismas partes en el mismo orden y en cada una se esperan, hablándose por los dichos de la sala. Lo que se espera de cada
quien sale de su versión y de la de quien abrió: desde la 0.1.3 cualquiera aloja la partida y la cápsula se comparte; en la burbuja de una
más vieja, o para ella, todo sigue como antes. Lo que una versión todavía no sabe hacer queda como «no toca» y se cuenta aparte.
Ningún informe lleva direcciones de internet ni el enlace. Solo usa la biblioteca estándar.
"""
import argparse, contextlib, json, os, shutil, socket, struct, subprocess, sys, time
from pathlib import Path

from consola import ENTORNO, PLAZOS, Consola, Fallo, limpiar, orden_para
from red_real import FUERA, INFORME_MAXIMO, JUEGO, PUERTOS, Informe

# Desde esta versión cualquiera aloja la partida y la cápsula activa se comparte.
CUALQUIERA_ALOJA = (0, 1, 3)
ABRE, NUEVA, MEDIA, VIEJA = "abre", "nueva", "media", "vieja"
# En cada escena, quién está: con cuál de los tres programas y en qué sistema. `abre` es quien abre la burbuja.
ESCENAS = {
    "abre-nueva": {ABRE: (NUEVA, "windows"), NUEVA: (NUEVA, "linux"), MEDIA: (MEDIA, "windows"), VIEJA: (VIEJA, "linux")},
    "abre-media": {ABRE: (MEDIA, "windows"), NUEVA: (NUEVA, "windows"), VIEJA: (VIEJA, "linux")},
    "abre-vieja": {ABRE: (VIEJA, "windows"), NUEVA: (NUEVA, "linux"), MEDIA: (MEDIA, "windows")},
}
# Lo que se espera a que los demás acaben una parte, y a que quien abrió sepa con quién no puede compartir.
JUNTARSE, REPARTIR = 240, 60
PLAZOS["invitados"] = 1800  # Las máquinas de GitHub no siempre llegan juntas.
BUSCAR, PARTIDA, ECO = 28301, 28302, 28304

ID = "partida-de-prueba"
CAPSULA = f"""format = 1
id = "{ID}"
name = "{JUEGO}"
author = "Burbuja"
version = "1.0.0"
license = "MIT"
kind = "recipe"
[summary]
en = "For mezcla.py"
es = "Para mezcla.py"
[game]
executables = ["partida.exe", "partida"]
[network]
ports = ["udp/{BUSCAR}", "tcp/{PARTIDA}", "udp/{ECO}"]
[launch]
host = ["juego_lan.py", "anfitrion", "--segundos", "900", "--ip", "{{my_ip}}"]
guest = ["juego_lan.py", "entrar", "--anfitrion", "{{host_ip}}"]
[[steps]]
who = "guest"
en = "Join {{host}} at this address."
es = "Entra con {{host}} en esta dirección."
copy = "{{host_ip}}"
"""
# La misma, en el formato que leía la 0.1.1.
CAPSULA_VIEJA = f"""formato = 1
id = "{ID}"
nombre = "{JUEGO}"
autor = "Burbuja"
version = "1.0.0"
licencia = "MIT"
clase = "receta"
[resumen]
es = "Para mezcla.py"
en = "For mezcla.py"
[juego]
ejecutables = ["partida.exe", "partida"]
[red]
puertos = ["udp/{BUSCAR}", "tcp/{PARTIDA}", "udp/{ECO}"]
[lanzar]
anfitrion = ["juego_lan.py", "anfitrion", "--segundos", "900", "--ip", "{{mi_ip}}"]
invitado = ["juego_lan.py", "entrar", "--anfitrion", "{{ip_anfitrion}}"]
[[pasos]]
quien = "invitado"
es = "Entra con {{anfitrion}} en esta dirección."
en = "Join {{anfitrion}} at this address."
copiar = "{{ip_anfitrion}}"
"""
# Lo corre Python al arrancar, dentro del juego de prueba.
AL_ABRIR = '''import json, os, sys, threading, time
if os.path.basename(sys.executable).lower().startswith("partida"):
    anotado = os.environ["MEZCLA_ABIERTOS"]
    with open(anotado, "a", encoding="utf-8") as f:
        f.write(json.dumps(sys.orig_argv[1:]) + "\\n")

    def hasta_que_lo_cierren():
        while not os.path.exists(anotado + ".cierra"):
            time.sleep(0.2)
        os._exit(0)

    threading.Thread(target=hasta_que_lo_cierren, daemon=True).start()
    if not sys.orig_argv[1:]:
        time.sleep(8)  # Sin argumentos no hay partida a la que ir: se queda un rato en su menú.
        os._exit(0)
'''


def numero(version):
    return tuple(int(x) for x in version.split("."))


def exige(cierto, porque):
    if not cierto:
        raise Fallo(porque)


def copia_de_python(datos, nombre, juego):
    """Python con otro nombre y en su propia carpeta: con el suyo, para el Escudo es una herramienta de trabajo; y para Burbuja es del juego
    todo lo que corra desde la carpeta del juego."""
    carpeta = Path(datos, nombre).resolve()
    programa = carpeta / (nombre + (".exe" if os.name == "nt" else ""))
    if not programa.exists():
        carpeta.mkdir(parents=True, exist_ok=True)
        shutil.copy(juego, carpeta / "juego_lan.py")
        if os.name == "nt":
            for x in Path(sys.base_prefix).glob("*.dll"):
                shutil.copy(x, carpeta)
        shutil.copy(Path(sys.base_prefix, "python.exe") if os.name == "nt" else os.path.realpath(sys.executable), programa)
    return programa


def alcanzar(ip):
    """Como un juego que ya sabe la dirección: pregunta por UDP, manda paquetes grandes y pasa datos por TCP."""
    r = {"udp": False, "ecos": 0, "tcp": False}
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.settimeout(0.5)
        hasta = time.monotonic() + 20
        while not r["udp"] and time.monotonic() < hasta:
            try:
                s.sendto(b"HAY PARTIDA?", (ip, BUSCAR))
                datos, de = s.recvfrom(2000)
                r["udp"] = datos.startswith(b"PARTIDA") and de[0] == ip
            except socket.timeout:
                pass
            except OSError:
                time.sleep(0.3)  # En Windows un rechazo llega como error de lectura, y enseguida.
        for i in range(20):
            s.sendto(struct.pack("!I", i) + bytes(1200), (ip, ECO))
            time.sleep(0.03)
        with contextlib.suppress(OSError):
            while r["ecos"] < 20:
                s.settimeout(2)
                r["ecos"] += s.recvfrom(2000)[0][4:] == bytes(1200)
    datos, vuelve = os.urandom(64 << 10), bytearray()
    try:
        with socket.create_connection((ip, PARTIDA), 15) as c:
            c.settimeout(30)
            c.sendall(datos)
            while len(vuelve) < len(datos) and (trozo := c.recv(65536)):
                vuelve += trozo
        r["tcp"] = vuelve == datos
    except OSError as e:
        r["tcp"] = f"{type(e).__name__}"
    r["bien"] = r["udp"] and r["ecos"] >= 15 and r["tcp"] is True
    return r


class Persona:
    """Alguien de la prueba, con su Burbuja. Cada parte la hacen todos; lo que a cada quien le toca sale de `soy` y de las versiones."""

    def __init__(self, a, c, informe):
        self.a, self.c, self.informe, self.soy = a, c, informe, a.soy
        self.gente = dict(x.split("=") for x in a.gente.split(","))
        self.demas = [q for q in self.gente if q != self.soy]
        self.abro = self.soy == ABRE
        self.ids, self.ausentes, self.fases = {}, set(), []
        self.partida = copia_de_python(a.datos, "partida", a.juego)
        c.testigos.append(self.mirar)

    # --- Quién es quién ---

    def nombre(self, quien):
        return f"{quien} {self.gente[quien]}"

    def sabe(self, quien=None):
        """Su versión ya deja que aloje cualquiera, y comparte cápsulas."""
        return numero(self.gente[quien or self.soy]) >= CUALQUIERA_ALOJA

    def mirar(self, estado):
        """Con cada foto: apunta quién es quién y por qué fases pasa la sala."""
        sala = estado.get("sala") or {}
        self.ids[self.soy] = estado["yo"]["id"]
        for m in sala.get("gente", []):
            for q in self.demas:
                if m["nombre"] == self.nombre(q):
                    self.ids[q] = m["id"]
        fase = sala.get("fase", "fuera")
        if self.fases[-1:] != [fase]:
            self.fases.append(fase)

    def quien(self, id):
        return next((q for q, x in self.ids.items() if x == id), None if id is None else "alguien más")

    def ip(self, quien):
        if quien == self.soy:
            return self.c.sala()["mi_ip"]
        m = self.c.miembro(self.ids.get(quien))
        exige(m, f"no veo a {quien}")
        return m["ip"]

    # --- Lo que se ve ahora ---

    def aloja(self):
        """(quién, ya contesta), o nada."""
        x = self.c.sala().get("aloja")
        return (self.quien(x["quien"]), x["lista"]) if x else None

    def capsula(self):
        return self.c.sala().get("capsula") or {}

    def pasos(self):
        """Con quién dicen los pasos que entre: el que la nombra y da su dirección. Puede no ser el primero."""
        pasos = self.capsula().get("pasos", [])
        dice = lambda q: any(self.nombre(q) in p.get("texto", "") and p.get("copiar") == self.ip(q) for p in pasos)
        return next((q for q in self.gente if self.ids.get(q) and dice(q)), None)

    def reparto(self, cual):
        """A quién le llegó la cápsula que comparto (`tienen`), o a quién no le puede llegar (`no_pueden`)."""
        return sorted(self.quien(x) for x in (self.capsula().get("reparto") or {}).get(cual, []))

    def en_marcha(self):
        return (self.c.sala().get("juego") or {}).get("en_marcha")

    def tengo(self):
        return ID in [x["id"] for x in self.c.estado.get("capsulas", [])]

    def quieto(self):
        """Lo que no tiene por qué moverse mientras a mí no me toca nada."""
        e, s = self.c.estado, self.c.sala()
        gente = sorted([self.quien(m["id"]), m["ip"], m["con_tarjeta"], m["listo"], m["jugando"]] for m in s.get("gente", []))
        return {"fase": s.get("fase"), "mi_ip": s.get("mi_ip"), "gente": gente, "juego": s.get("juego"), "capsula": s.get("capsula"),
                "listo": s.get("listo"), "problema": e.get("problema"), "capsulas": sorted(x["id"] for x in e.get("capsulas", []))}

    def resumen(self):
        s = self.c.sala()
        cap = {k: v for k, v in self.capsula().items() if k != "registro"}
        gente = [{"quien": self.quien(m["id"]), **{k: m[k] for k in ("ip", "camino", "ms", "con_tarjeta", "jugando")}} for m in s.get("gente", [])]
        return {"fase": s.get("fase"), "juego": s.get("juego"), "capsula": cap, "aloja": self.aloja(), "puedo_alojar": s.get("puedo_alojar"),
                "oferta": s.get("oferta"), "gente": gente, "problema": (self.c.estado or {}).get("problema")}

    # --- Contarlo y esperarse ---

    @contextlib.contextmanager
    def paso(self, nombre):
        """Lo que falle queda en el informe y la prueba sigue: los demás no se quedan esperando."""
        detalle = {}
        try:
            yield detalle
        except (Fallo, OSError, ValueError, KeyError, TypeError, AttributeError, IndexError, subprocess.SubprocessError) as e:
            porque = str(e) if isinstance(e, Fallo) else f"{type(e).__name__}: {e}"
            self.informe.paso(nombre, False, {"porque": porque, **detalle, "veo": self.con_nombres(self.resumen())})
        else:
            self.informe.paso(nombre, True, self.con_nombres(detalle) or None)

    def con_nombres(self, cosa):
        texto = json.dumps(cosa, ensure_ascii=False)
        for q, id in self.ids.items():
            texto = texto.replace(id, q)
        return json.loads(texto)

    def no_toca(self, nombre, porque):
        self.informe.paso(nombre, True, {"no_toca": porque})

    def decir(self, texto):
        self.c.enviar({"Decir": texto})

    def juntos(self, donde):
        """Nadie sigue hasta que todos lleguen aquí. A quien no llegó a tiempo ya no se le vuelve a esperar."""
        marca = f"en: {donde}"

        def faltan():
            return [q for q in self.demas if q not in self.ausentes and (self.ids.get(q), marca) not in self.c.dichos]

        try:
            self.c.esperar(f"a todos en «{donde}»", lambda: not faltan() or None, JUNTARSE, cada=(5, lambda: self.decir(marca)))
        except Fallo as e:
            self.informe.paso(f"llegan todos a «{donde}»", False, {"porque": str(e), "faltan": faltan()})
            self.ausentes.update(faltan())
        # Otra vez, para quien haya entrado después de la última.
        self.decir(marca)

    def falla(self, orden):
        """El error que contesta una orden que no tiene que salir."""
        cual = self.c.enviar(orden)
        r = self.c.esperar(f"la respuesta a {orden}", lambda: next((v for n, v in self.c.respuestas if n == cual), None), PLAZOS["orden"])
        exige("Err" in r, f"{orden} salió, y no debía: {r}")
        return r["Err"]

    def dejar_pasar(self, segundos):
        hasta = time.monotonic() + segundos * self.c.plazo
        while time.monotonic() < hasta:
            self.c.atender(hasta)

    # --- El juego ---

    def abiertos(self):
        """Con qué argumentos se ha abierto mi juego, cada vez."""
        try:
            return [json.loads(x) for x in Path(ENTORNO["MEZCLA_ABIERTOS"]).read_text(encoding="utf-8").splitlines()]
        except FileNotFoundError:
            return []

    def pedir(self, orden):
        """Pide abrir mi juego y devuelve con qué argumentos se abrió."""
        self.c.esperar("que se cierre el que tenía", lambda: not self.c.sala()["juego"]["abierto"] or None, PLAZOS["orden"])
        antes = len(self.abiertos())
        self.c.mandar(orden)
        self.c.esperar("que mi juego se abra", lambda: len(self.abiertos()) > antes or None, PLAZOS["orden"])
        return self.abiertos()[antes]

    def cerrar_mi_juego(self):
        cierra = Path(ENTORNO["MEZCLA_ABIERTOS"] + ".cierra")
        cierra.touch()
        with contextlib.suppress(Fallo):  # Si no se ve, lo dicen los pasos que siguen.
            self.c.esperar("que mi juego se cierre", lambda: not self.c.sala()["juego"]["abierto"] or None, PLAZOS["orden"])
        cierra.unlink(missing_ok=True)

    def alojar(self, orden, detalle):
        """Mi juego se abre como anfitrión, y los demás ya pueden entrar."""
        args = self.pedir(orden)
        exige(args[:2] == ["juego_lan.py", "anfitrion"] and args[-1] == self.ip(self.soy), f"mi juego se abrió con {args}")
        self.c.esperar("ver mi juego abierto", lambda: self.c.sala()["juego"]["abierto"] or None, PLAZOS["orden"])
        if self.sabe() and self.sabe(ABRE):
            self.c.esperar("que se vea que alojo yo y que ya se puede entrar", lambda: self.aloja() == (self.soy, True) or None, PLAZOS["toque"])
        detalle["argumentos"] = args

    def entrar_con(self, quien, detalle):
        """«Entrar a la partida»: mi juego se abre ya conectado con esa persona, y con nadie más."""
        entro = self.partida.with_name("entro.json")
        entro.unlink(missing_ok=True)
        args = self.pedir("Jugar")
        exige(args == ["juego_lan.py", "entrar", "--anfitrion", self.ip(quien)], f"mi juego se abrió con {args}")
        r = self.c.esperar("que mi juego entre a la partida", lambda: json.loads(entro.read_text(encoding="utf-8")) if entro.exists() else None,
                           PLAZOS["toque"])
        exige(r.get("bien") is True, f"no se pudo jugar: {r}")
        detalle["entro_con"] = quien

    # --- Las partes ---

    def entrar(self):
        c = self.c
        with self.paso("abrir la burbuja" if self.abro else "entrar a la burbuja") as d:
            c.nacer(self.nombre(self.soy))
            c.mandar({"AgregarJuego": {"programa": str(self.partida), "nombre": JUEGO, "linea": None}})
            mio = c.esperar("el juego en mi lista", lambda: next((j["id"] for j in c.estado["juegos"] if j["nombre"] == JUEGO), None), PLAZOS["orden"])
            c.mandar("AbrirSala" if self.abro else {"AbrirEnlace": Path(self.a.enlace).read_text(encoding="utf-8").strip()[:2000]})
            c.esperar("estar dentro", lambda: c.sala().get("fase") in FUERA or None, PLAZOS["sala"])
            exige(c.sala()["fase"] == "Abierta", "sin tarjeta de red no hay nada que probar")
            if self.abro:
                self.instalar()
                c.mandar({"ElegirJuego": mio})
                c.esperar("que la cápsula se ponga sola", lambda: self.capsula().get("id") == ID or None, PLAZOS["orden"])
                enlace = c.esperar("el enlace", lambda: c.sala().get("enlace"), PLAZOS["orden"])
                provisional = Path(self.a.enlace + ".parte")
                provisional.write_text(enlace, encoding="utf-8")
                provisional.replace(self.a.enlace)
            d["mi_ip"] = c.sala()["mi_ip"]
        exige(self.informe.pasos[-1]["bien"], "sin entrar no hay nada más que probar")
        with self.paso("estamos todos, cada quien con su versión y su tarjeta") as d:
            con_tarjeta = lambda: {m["nombre"] for m in c.sala().get("gente", []) if m["con_tarjeta"]}
            todos = {self.nombre(q) for q in self.demas}
            c.esperar("a los demás", lambda: todos <= con_tarjeta() or None, PLAZOS["invitados"])
            exige(con_tarjeta() == todos, f"sobra alguien: {con_tarjeta()}")
        self.juntos("dentro")
        self.fases = self.fases[-1:]
        if self.abro:
            # El enlace viajó por un artefacto que otros podrían bajar: ya entraron los que iban a entrar, así que deja de servir.
            c.mandar("RenovarEnlace")

    def instalar(self):
        """A mano, desde una carpeta, cada versión en el formato que lee."""
        carpeta = Path(self.a.datos, "capsula-de-prueba").resolve()
        carpeta.mkdir(parents=True, exist_ok=True)
        (carpeta / "capsule.toml").write_text(CAPSULA, encoding="utf-8")
        (carpeta / "capsula.toml").write_text(CAPSULA_VIEJA, encoding="utf-8")
        self.c.mandar({"MirarCapsula": str(carpeta)})
        self.c.mandar({"InstalarCapsula": str(carpeta)})

    def alcanzarse(self):
        """Todos con un servidor abierto a la vez, y cada quien llega al de los demás. No es el juego de la sala: nadie aloja nada."""
        c, mi_ip = self.c, self.ip(self.soy)
        servidor = subprocess.Popen([copia_de_python(self.a.datos, "eco", self.a.juego), self.a.juego, "anfitrion", "--hasta-cerrar", "--segundos",
                                     "900", "--ip", mi_ip], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=ENTORNO)
        try:
            with self.paso("el Escudo enseña lo que abrí en la burbuja"):
                abiertas = lambda: {(p["puerto"], p["udp"]) for p in c.sala()["escudo"]["puertas"] if p["abierta"]}
                c.esperar("que el Escudo lo vea", lambda: PUERTOS <= abiertas() or None, PLAZOS["orden"])
            self.juntos("con algo abierto")
            with self.paso("llego a cada quien por la red de la burbuja") as d:
                for q in self.demas:
                    d[self.nombre(q)] = {**alcanzar(self.ip(q)), "camino": c.miembro(self.ids[q])["camino"]}
                exige(all(x["bien"] for x in d.values()), "a alguien no le llego")
            with self.paso("mi saludo llega a todos"):
                oyeron = lambda: sorted(self.quien(x) for x in c.mandar("ProbarRed")["Oyeron"])
                exige(oyeron() == sorted(self.demas) or oyeron() == sorted(self.demas), "alguien no lo oyó")
            self.juntos("ya nos alcanzamos")
        finally:
            servidor.kill()
            servidor.wait(10)

    def compartir(self):
        """Quien abrió comparte su cápsula: a la nueva le llega y la acepta, y a las viejas no les pasa nada."""
        c, que = self.c, "compartir la cápsula"
        self.juntos("antes de compartir")
        antes = self.quieto()
        c.sucesos.clear()
        if not self.sabe(NUEVA):
            self.no_toca(que, "la que hace de nueva todavía no sabe")
        elif self.abro and self.sabe():
            with self.paso("comparto la cápsula y se me dice con quién no se pudo") as d:
                c.mandar("CompartirCapsula")
                esperado = {"tienen": [NUEVA], "no_pueden": sorted(q for q in self.demas if not self.sabe(q))}
                try:
                    c.esperar("saber quién la tiene y quién no puede", lambda: all(self.reparto(k) == v for k, v in esperado.items()) or None, REPARTIR)
                finally:
                    d["reparto"] = {k: self.reparto(k) for k in esperado}
                exige(self.capsula()["reparto"]["ofrecida"], "no dice que ya la compartí")
        elif self.soy == NUEVA and self.sabe(ABRE):
            with self.paso("me comparten la cápsula, la miro y la acepto"):
                o = c.esperar("la cápsula que me comparten", lambda: c.sala().get("oferta"), REPARTIR)
                exige((self.quien(o["de"]), o["id"], o["nombre"], o["tengo_otra"]) == (ABRE, ID, JUEGO, False), f"me llegó {self.con_nombres(o)}")
                vista = c.mandar("MirarOferta")["Capsula"]
                exige(vista["capsula"]["id"] == ID and not vista["ya_la_tengo"], f"al mirarla veo {vista}")
                self.dejar_pasar(3)  # Con solo mirarla no se instala nada, tampoco un rato después.
                exige(not self.tengo(), "se instaló antes de que yo la aceptara")
                c.mandar("InstalarOferta")
                c.esperar("tenerla", lambda: self.tengo() or None, PLAZOS["orden"])
                c.esperar("poder entrar de un toque", lambda: self.capsula().get("entrada") == "Directa" or None, PLAZOS["orden"])
                exige(c.sala().get("oferta") is None, "ya la tengo y me la siguen ofreciendo")
        elif self.soy == NUEVA:
            with self.paso("en la burbuja de una versión vieja, una invitada no comparte") as d:
                d["contesta"] = self.falla("CompartirCapsula")["codigo"]
        self.juntos("después de compartir")
        if self.sabe(NUEVA) and not self.sabe():
            with self.paso("a una versión vieja no le pasa nada cuando se comparte"):
                self.dejar_pasar(3)
                ahora = self.quieto()
                exige(ahora == antes, f"cambió: {self.con_nombres({k: [antes[k], ahora[k]] for k in antes if antes[k] != ahora[k]})}")
                exige(not c.sucesos, f"le pasó: {self.con_nombres(list(c.sucesos))}")

    def tener_la_capsula(self):
        with self.paso("con la cápsula instalada se entra de un toque"):
            if not self.tengo():
                self.instalar()
            if not self.abro:
                self.c.esperar("que se pueda entrar directo", lambda: self.capsula().get("entrada") == "Directa" or None, PLAZOS["orden"])
        self.juntos("con la cápsula")

    def aloja_quien_abrio(self, vez=""):
        c = self.c
        if self.abro:
            with self.paso("quien abrió aloja la partida" + vez) as d:
                self.alojar("Alojar" if self.sabe() else "Jugar", d)
        else:
            with self.paso("entro a la partida de quien abrió" + vez) as d:
                c.esperar("que empiece la partida", lambda: self.en_marcha() or None, PLAZOS["toque"])
                if self.sabe():
                    c.esperar("ver que aloja quien abrió y que ya contesta", lambda: self.aloja() == (ABRE, True) or None, PLAZOS["toque"])
                    antes, e = len(self.abiertos()), self.falla("Alojar")
                    d["si pido alojar"] = e["codigo"]
                    if self.sabe(ABRE):
                        exige((e["codigo"], e["dato"]) == ("YaAlojan", self.nombre(ABRE)), f"al querer alojar yo, contesta {e}")
                    exige(len(self.abiertos()) == antes, "abrió mi juego aunque ya aloja otra persona")
                self.entrar_con(ABRE, d)
        self.juntos("jugamos con quien abrió" + vez)
        self.se_acaba(ABRE, vez)

    def se_acaba(self, quien, vez=""):
        """Quien aloja cierra su juego: la partida queda libre para todos, y otra vez manda la cápsula de quien abrió."""
        c = self.c
        if self.soy == quien:
            self.cerrar_mi_juego()
        with self.paso(f"se nota que {'quien abrió' if quien == ABRE else 'la invitada'} dejó de alojar" + vez):
            c.esperar("que nadie aloje", lambda: (not self.en_marcha() and self.aloja() is None) or None, PLAZOS["toque"])
            c.esperar("que todos hayan cerrado su juego", lambda: not any(x["jugando"] for x in c.sala()["gente"]) or None, PLAZOS["orden"])
            c.esperar("que se cierre el mío", lambda: not c.sala()["juego"]["abierto"] or None, PLAZOS["orden"])
            if self.sabe():
                puede = self.abro or self.sabe(ABRE)
                c.esperar("que se sepa si puedo alojar", lambda: c.sala()["puedo_alojar"] is puede or None, PLAZOS["orden"])
            if not self.abro:
                bien = lambda: self.capsula().get("id") == ID and self.capsula().get("entrada") == "Directa" and self.pasos() == ABRE
                c.esperar("la cápsula, con la dirección de quien abrió", lambda: bien() or None, PLAZOS["orden"])
        self.juntos("libre otra vez" + vez + (" con la invitada" if quien != ABRE else ""))

    def aloja_la_invitada(self):
        c = self.c
        if not self.sabe(NUEVA):
            return self.no_toca("una invitada aloja la partida", "la que hace de nueva todavía no sabe")
        if not self.sabe(ABRE):
            return self.no_se_puede_alojar()
        if self.soy == NUEVA:
            with self.paso("una invitada aloja la partida") as d:
                self.alojar("Alojar", d)
        elif self.sabe():
            with self.paso("entro a la partida de la invitada") as d:
                c.esperar("ver que aloja la invitada y que ya contesta", lambda: self.aloja() == (NUEVA, True) or None, PLAZOS["toque"])
                c.esperar("los pasos para entrar con ella", lambda: self.pasos() == NUEVA or None, PLAZOS["orden"])
                self.entrar_con(NUEVA, d)
        else:
            with self.paso("una versión vieja ve la partida de la invitada y su juego no se va a la de quien abrió") as d:
                self.ver_a_la_invitada(d)
                args = self.pedir("Jugar")
                exige(args == [], f"mi juego se abrió con {args}")
                d["siguiendo los pasos"] = alcanzar(self.ip(NUEVA))
                exige(d["siguiendo los pasos"]["bien"], "con la dirección de los pasos no se llega")
        self.juntos("jugamos con la invitada")
        self.llegar_tarde()
        self.se_acaba(NUEVA)
        # Después de la invitada, las viejas vuelven a entrar de un toque con quien abrió.
        self.aloja_quien_abrio(" otra vez")

    def ver_a_la_invitada(self, detalle):
        """Lo que ve una versión vieja: que ya empezó y los pasos con la dirección de la invitada, sin nada que su Burbuja le pase al juego."""
        c = self.c
        c.esperar("que empiece la partida", lambda: self.en_marcha() or None, PLAZOS["toque"])
        c.esperar("los pasos para entrar con la invitada", lambda: self.pasos() == NUEVA or None, PLAZOS["orden"])
        cap = self.capsula()
        exige((cap["id"], cap["entrada"]) == ("", "PorPasos"), f"su cápsula dice {cap['id']!r}, {cap['entrada']}")
        exige(cap["pasos"][0]["copiar"] is None, "antes de la dirección no le explica que entre a mano")
        detalle["pasos"] = [p["texto"] for p in cap["pasos"]]

    def no_se_puede_alojar(self):
        """En la burbuja de una versión vieja solo aloja quien la abrió, como siempre."""
        antes = self.quieto()
        if self.soy == NUEVA:
            with self.paso("en la burbuja de una versión vieja, una invitada no aloja") as d:
                exige(self.c.sala()["puedo_alojar"] is False, "le ofrece alojar")
                n = len(self.abiertos())
                d["si lo pide"] = self.falla("Alojar")["codigo"]
                self.dejar_pasar(6)
                exige(len(self.abiertos()) == n, "abrió su juego")
        self.juntos("nadie más alojó")
        with self.paso("nadie ve una partida que no hay"):
            exige(self.aloja() is None and not self.en_marcha(), "se ve una partida en marcha")
            exige(self.quieto() == antes, "algo cambió")

    def llegar_tarde(self):
        """Una vieja entra cuando ya aloja la invitada. Quien abrió todavía no sabe de qué versión es, y aun así no puede darle la dirección
        equivocada. El enlace nuevo le llega por la sala, en pedazos: por fuera lo podría leer cualquiera."""
        c, largo = self.c, 150
        if VIEJA not in self.gente:
            return
        if self.abro:
            entero = c.sala()["enlace"]
            for i in range(0, len(entero), largo):
                self.decir(f"enlace {i} {len(entero)} {entero[i:i + largo]}")
        elif self.soy == VIEJA:
            def enlace():
                trozos = sorted((int(i), int(n), t) for _, i, n, t in (t.split(" ", 3) for de, t in c.dichos if t.startswith("enlace ")))
                junto = "".join(t for _, _, t in trozos)
                return junto if trozos and len(junto) == trozos[0][1] else None

            c.esperar("el enlace nuevo", enlace, PLAZOS["orden"])
        self.juntos("con el enlace nuevo")
        if self.soy == VIEJA:
            with self.paso("una versión vieja entra cuando ya aloja la invitada") as d:
                c.mandar("Salir")
                c.esperar("salir", lambda: not c.sala() or None, PLAZOS["orden"])
                self.dejar_pasar(3)
                vistas = []

                def apuntar(estado):
                    cap = (estado.get("sala") or {}).get("capsula")
                    if cap and vistas[-1:] != [cap["id"]]:
                        vistas.append(cap["id"])

                c.testigos.append(apuntar)
                c.mandar({"AbrirEnlace": enlace()})
                c.esperar("estar dentro otra vez", lambda: c.sala().get("fase") == "Abierta" or None, PLAZOS["sala"])
                self.ver_a_la_invitada(d)
                self.dejar_pasar(12)
                self.ver_a_la_invitada(d)
                c.testigos.remove(apuntar)
                exige(vistas == [""], f"mientras entraba vio la cápsula como {vistas}: con id, su juego se iría a la dirección de quien abrió")
            self.fases = self.fases[-1:]
        else:
            with self.paso("vuelve la que entró tarde"):
                c.esperar("que salga", lambda: c.miembro(self.ids[VIEJA]) is None or None, PLAZOS["sala"])
                c.esperar("que vuelva con su tarjeta", lambda: (c.miembro(self.ids[VIEJA]) or {}).get("con_tarjeta"), PLAZOS["sala"])
                if self.abro:
                    c.esperar("que se me diga que a ella tampoco le llega", lambda: VIEJA in self.reparto("no_pueden") or None, REPARTIR)
        self.juntos("ya volvió")

    def despedirse(self):
        c = self.c
        with self.paso("nadie se desconectó en toda la prueba") as d:
            d["fases"], d["caminos"] = self.fases, {q: c.caminos[self.ids[q]] for q in self.demas}
            exige(self.fases == ["Abierta"], "la sala se cortó")
        self.juntos("adiós")
        if self.abro:
            self.dejar_pasar(3)
            c.mandar("Salir")
        else:
            with self.paso("se nota que quien abrió cerró"):
                c.esperar("que cierre", lambda: not c.sala() or None, PLAZOS["juego"])
                exige((c.estado["problema"] or {}).get("codigo") == "SalaCerrada", f"dice {c.estado['problema']}")

    def lo_que_dejo_escrito(self):
        """El registro de Burbuja: no se cayó nada, y cuántos mensajes no entendió."""
        try:
            lineas = Path(self.a.datos, "registro.txt").read_text(encoding="utf-8", errors="replace").splitlines()
        except OSError:
            lineas = []
        caidas = [x for x in [*lineas, *(q for q in self.c.quejas if q)] if "panicked" in x or " ERROR " in x]
        nuevos = sum("un mensaje de la sala que no se entiende" in x or "dijo algo que no se entiende" in x for x in lineas)
        # Una versión no conoce los mensajes que llegaron después. Los de la sala pasan todos por quien abrió.
        mas_nueva = lambda q: numero(self.gente[q]) > numero(self.gente[self.soy])
        with self.paso("su registro no cuenta ninguna caída") as d:
            d["renglones"], d["mensajes que no entendió"] = len(lineas), nuevos
            exige(lineas, "no hay registro que mirar")
            exige(not caidas, f"cuenta {caidas[:3]}")
            exige(any(map(mas_nueva, self.demas)) or nuevos == 0, "nadie trae una versión más nueva que la suya: tiene que entender todo")
        if any(map(mas_nueva, self.demas if self.abro else [ABRE])):
            with self.paso("le llegaron mensajes que su versión no conoce, y siguió igual") as d:
                d["cuántos"] = nuevos
                exige(nuevos > 0, "no le llegó ninguno: así, que no le pasara nada no prueba nada")


def version_de(programa):
    r = subprocess.run([*orden_para(programa), "--version"], capture_output=True, encoding="utf-8", errors="replace", timeout=60, stdin=subprocess.DEVNULL,
                       env=ENTORNO)
    return (r.stdout.split() or ["ninguna"])[-1]


def estar(a):
    datos = Path(a.datos).resolve()
    sitio = datos / "sitio"
    sitio.mkdir(parents=True, exist_ok=True)
    (sitio / "sitecustomize.py").write_text(AL_ABRIR, encoding="utf-8")
    ENTORNO.update(PYTHONPATH=str(sitio), MEZCLA_ABIERTOS=str(datos / "abiertos.txt"), BURBUJA_REGISTRO="debug")
    informe, c, p = Informe(f"{a.escena}-{a.soy}"), None, None
    try:
        dice = version_de(a.programa)
        esperada = dict(x.split("=") for x in a.gente.split(","))[a.soy]
        if informe.paso("es la versión que toca", dice == esperada, {"dice": dice, "toca": esperada}):
            c = Consola(a.programa, a.datos, a.plazo)
            p = Persona(a, c, informe)
            for parte in (p.entrar, p.alcanzarse, p.compartir, p.tener_la_capsula, p.aloja_quien_abrio, p.aloja_la_invitada, p.despedirse):
                parte()
    except (Fallo, OSError, KeyError, TypeError, AttributeError, ValueError, IndexError, subprocess.SubprocessError) as e:
        # Los que no son Fallo: el estado de Burbuja no tenía la forma que se esperaba.
        informe.paso("terminar la prueba", False, str(e) if isinstance(e, Fallo) else f"{type(e).__name__}: {e}")
    finally:
        if c:
            informe.paso("salir y cerrarse sola", c.cerrar())
        if p:
            p.lo_que_dejo_escrito()
        if any(not x["bien"] for x in informe.pasos):
            with contextlib.suppress(OSError):
                for linea in (datos / "registro.txt").read_text(encoding="utf-8", errors="replace").splitlines()[-60:]:
                    print(f"  burbuja: {limpiar(linea)[:300]}", flush=True)
    return 0 if informe.guardar(a.informe) else 1


def reparto(a):
    """Quién va en qué máquina, para la matriz del flujo."""
    versiones = {NUEVA: a.nueva, MEDIA: a.media, VIEJA: a.vieja}
    if not numero(a.vieja) < numero(a.media) <= numero(a.nueva):
        raise SystemExit("las versiones van de la más vieja a la más nueva")
    abren, entran = [], []
    for escena, quienes in ESCENAS.items():
        gente = ",".join(f"{q}={versiones[cual]}" for q, (cual, _) in quienes.items())
        for q, (cual, sistema) in quienes.items():
            fila = {"escena": escena, "soy": q, "programa": f"{cual}-{sistema}", "sistema": sistema, "version": versiones[cual], "gente": gente}
            (abren if q == ABRE else entran).append(fila)
    todos = " ".join(f"{x['escena']}-{x['soy']}" for x in abren + entran)
    for k, v in (("abren", json.dumps(abren)), ("entran", json.dumps(entran)), ("esperados", todos)):
        print(f"{k}={v}")
    return 0


def juntar(a):
    informes, males = {}, []
    for f in map(Path, a.archivos):
        nombre = f.stem.removeprefix("informe-")
        try:
            exige(f.stat().st_size <= INFORME_MAXIMO, "demasiado grande")
            d = json.loads(f.read_text(encoding="utf-8"))
            pasos = [{"paso": str(p["paso"])[:200], "bien": p["bien"] is True, "detalle": p.get("detalle")} for p in d["pasos"]]
            informes[nombre] = {"bien": d["bien"] is True and bool(pasos) and all(p["bien"] for p in pasos), "sistema": str(d["sistema"])[:20], "pasos": pasos}
        except (Fallo, OSError, ValueError, KeyError, TypeError) as e:
            males.append(f"{f.name}: informe ilegible ({type(e).__name__})")
    males += [f"{n}: no dejó informe" for n in a.esperados if n not in informes]
    bien = bool(informes) and not males and all(i["bien"] for i in informes.values())
    no_toca = lambda p: isinstance(p["detalle"], dict) and "no_toca" in p["detalle"]
    lineas = ["## Versiones mezcladas: " + ("todo bien" if bien else "hubo fallos"), "", a.titulo or "", "", "| Quién | Sistema | Pasos | |", "|---|---|---|---|"]
    detalles = []
    for nombre, i in sorted(informes.items()):
        hechos = [p for p in i["pasos"] if not no_toca(p)]
        lineas.append(f"| {nombre} | {i['sistema']} | {sum(p['bien'] for p in hechos)} de {len(hechos)} | {'bien' if i['bien'] else '**FALLO**'} |")
        detalles += [f"- FALLO {nombre}, {p['paso']}: {json.dumps(p['detalle'], ensure_ascii=False)[:700]}" for p in i["pasos"] if not p["bien"]]
    faltan = sorted({p["paso"] for i in informes.values() for p in i["pasos"] if no_toca(p)})
    detalles += [f"- {m}" for m in males] + [f"- Todavía no se prueba: {p}" for p in faltan]
    texto = limpiar("\n".join([*lineas, "", *detalles]))
    print(texto)
    if resumen := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(resumen, "a", encoding="utf-8") as f:
            f.write(texto + "\n")
    if a.salida:
        todo = limpiar({"bien": bien, "todavia_no": faltan, "maquinas": informes, "faltan": males})
        Path(a.salida).write_text(json.dumps(todo, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0 if bien else 1


def main():
    for flujo in (sys.stdout, sys.stderr):
        flujo.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    papeles = p.add_subparsers(dest="papel", required=True)
    s = papeles.add_parser("reparto")
    for cual in (NUEVA, MEDIA, VIEJA):
        s.add_argument(f"--{cual}", required=True)
    s = papeles.add_parser("estar")
    for obligatorio in ("escena", "soy", "gente", "programa", "datos", "enlace", "informe"):
        s.add_argument(f"--{obligatorio}", required=True)
    s.add_argument("--juego", default=str(Path(__file__).with_name("juego_lan.py")))
    s.add_argument("--plazo", type=float, default=1.0, help="multiplica todos los límites de tiempo")
    s = papeles.add_parser("juntar")
    s.add_argument("archivos", nargs="*")
    s.add_argument("--esperados", nargs="*", default=[])
    s.add_argument("--titulo")
    s.add_argument("--salida")
    a = p.parse_args()
    return {"reparto": reparto, "estar": estar, "juntar": juntar}[a.papel](a)


if __name__ == "__main__":
    sys.exit(main())
