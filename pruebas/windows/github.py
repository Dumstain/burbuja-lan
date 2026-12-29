"""Un GitHub de mentira en esta misma máquina, con su autoridad inventada, para bajar versiones que nadie ha publicado.

Contesta como el de verdad: «la última» manda a su versión, y esa a otro servidor. Mientras está puesto, los navegadores y los
programas de esta máquina llegan aquí en vez de a github.com.
"""
import hashlib, json, re, shutil, ssl, sys, tempfile, threading, time
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from windows.sistema import correr

ARCHIVOS, SITIOS = "release-assets.githubusercontent.com", ("github.com", "release-assets.githubusercontent.com")
HOSTS = Path(r"C:\Windows\System32\drivers\etc\hosts")
DE_AQUI = "/Dumstain/burbuja-lan/releases/"
CONF = """[req]
distinguished_name = quien
prompt = no
[quien]
CN = {quien}
[autoridad]
basicConstraints = critical, CA:TRUE
keyUsage = critical, keyCertSign
subjectKeyIdentifier = hash
[servidor]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = serverAuth
subjectAltName = DNS:github.com, DNS:*.githubusercontent.com
"""


def openssl(*orden):
    codigo, dice = correr(["openssl", *orden])
    if codigo != 0:
        raise RuntimeError(f"openssl {orden[0]}: {dice}")


class Atiende(BaseHTTPRequestHandler):
    protocol_version, timeout = "HTTP/1.1", 90

    def log_message(self, *_):
        pass

    def contesta(self, codigo, a=None, largo=0):
        self.apunte["contesto"] = codigo
        self.send_response(codigo)
        if a:
            self.send_header("Location", a)
        self.send_header("Content-Length", str(largo))
        self.end_headers()

    def do_GET(self):
        s, donde, ruta = self.server.dueno, self.headers.get("Host", ""), self.path.partition("?")[0]
        self.apunte = {"hora": time.time(), "de": donde, "ruta": ruta, "cabeceras": dict(self.headers), "contesto": None}
        s.peticiones.append(self.apunte)
        if s.dano == "mudo":
            s.habla.wait(80)
            self.close_connection = True
            return
        version, nombre = json.loads((s.carpeta / "release.json").read_text(encoding="utf-8"))["version"], ruta.rpartition("/")[2]
        archivo = s.carpeta / nombre
        if not re.fullmatch(r"[A-Za-z][\w.-]*", nombre) or not archivo.is_file():
            self.contesta(404)
        elif donde == "github.com" and ruta == f"{DE_AQUI}latest/download/{nombre}":
            self.contesta(302, f"https://github.com{DE_AQUI}download/v{version}/{nombre}")
        elif donde == "github.com" and ruta == f"{DE_AQUI}download/v{version}/{nombre}":
            self.contesta(302, f"https://{ARCHIVOS}/github-production-release-asset/1/{nombre}?sp=r&sig=de-mentira")
        elif donde == ARCHIVOS:
            self.manda(s, archivo)
        else:
            self.contesta(404)

    def manda(self, s, archivo):
        todo = bytearray(archivo.read_bytes())
        es_el_programa = archivo.suffix == ".exe"
        if es_el_programa and s.dano == "cambiado":
            todo[len(todo) // 2] ^= 1
        self.contesta(200, largo=len(todo))
        if not es_el_programa:
            self.wfile.write(todo)
            return
        partes = 100
        for i in range(partes):
            if s.dano == "cortado" and i == partes // 2:
                self.close_connection = True
                return
            self.wfile.write(todo[len(todo) * i // partes:len(todo) * (i + 1) // partes])
            time.sleep(s.segundos / partes)


class Servidor(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, _, quien):
        self.dueno.tropiezos.append(repr(sys.exc_info()[1]))


class GitHub:
    """`dano`: qué le pasa a lo que se pide: nada, «cambiado» y «cortado» al programa, o «mudo», que no contesta."""

    def __init__(self):
        self.taller, self.antes = Path(tempfile.mkdtemp()), HOSTS.read_bytes()
        self.peticiones, self.todas, self.tropiezos, self.habla = [], [], [], threading.Event()
        en = lambda x: str(self.taller / x)
        for quien in ("Autoridad de mentira", "github.com"):
            (self.taller / f"{quien}.cnf").write_text(CONF.format(quien=quien), encoding="ascii")
        nueva = ("-newkey", "rsa:2048", "-nodes", "-sha256")
        openssl("req", "-x509", *nueva, "-days", "2", "-config", en("Autoridad de mentira.cnf"), "-extensions", "autoridad", "-keyout", en("ca.key"), "-out", en("ca.crt"))
        openssl("req", *nueva, "-config", en("github.com.cnf"), "-keyout", en("suya.key"), "-out", en("suya.csr"))
        openssl("x509", "-req", "-sha256", "-days", "2", "-in", en("suya.csr"), "-CA", en("ca.crt"), "-CAkey", en("ca.key"), "-set_serial", "7",
                "-extfile", en("github.com.cnf"), "-extensions", "servidor", "-out", en("suya.crt"))
        self.marca = hashlib.sha1(ssl.PEM_cert_to_DER_cert((self.taller / "ca.crt").read_text())).hexdigest()
        cifra = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        cifra.load_cert_chain(en("suya.crt"), en("suya.key"))
        self.servidor = Servidor(("127.0.0.1", 443), Atiende)
        self.servidor.dueno = self
        # El saludo lo hace el hilo de cada quien, no el que recibe a todos.
        self.servidor.socket = cifra.wrap_socket(self.servidor.socket, server_side=True, do_handshake_on_connect=False)
        threading.Thread(target=self.servidor.serve_forever, daemon=True).start()

    def servir(self, carpeta, dano="", segundos=8):
        """Lo que hay publicado desde ahora. Empieza otra cuenta de peticiones."""
        self.habla.set()
        self.habla = threading.Event()
        self.carpeta, self.dano, self.segundos = Path(carpeta), dano, segundos
        self.todas += self.peticiones
        self.peticiones = []

    def pidieron(self, fin):
        return [p for p in self.peticiones if p["ruta"].endswith(fin)]

    def poner(self):
        codigo, dice = correr(["certutil", "-f", "-addstore", "Root", self.taller / "ca.crt"])
        if codigo != 0:
            raise RuntimeError(f"no se pudo confiar en la autoridad de mentira: {dice}")
        HOSTS.write_bytes(self.antes.rstrip() + "".join(f"\r\n127.0.0.1 {x}" for x in SITIOS).encode() + b"\r\n")
        correr(["ipconfig", "/flushdns"])

    def quitar(self):
        """Deja la máquina como estaba. Dice si lo logró."""
        HOSTS.write_bytes(self.antes)
        correr(["certutil", "-delstore", "Root", self.marca])
        correr(["ipconfig", "/flushdns"])
        return HOSTS.read_bytes() == self.antes and correr(["certutil", "-store", "Root", self.marca])[0] != 0

    @contextmanager
    def el_de_verdad(self):
        if not self.quitar():
            raise RuntimeError("no se pudo quitar el GitHub de mentira")
        try:
            yield
        finally:
            self.poner()

    def terminar(self):
        self.habla.set()
        self.servidor.shutdown()
        shutil.rmtree(self.taller, ignore_errors=True)
        return self.quitar()
