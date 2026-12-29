"""El piloto contra Dolphin de verdad, los dos en la misma máquina: uno aloja, el otro entra, juegan y luego la revancha. Lo que cambia de un
sistema a otro está en en_linux.py y en en_windows.py, que son los que se corren, ya puesto Dolphin con poner.sh:

    python3 en_linux.py rondas --rondas 20
    python3 en_linux.py tropiezos

Dolphin se abre con lo que le pone Burbuja, y lo toca el piloto con el ejemplo de terminal de crates/piloto. Ese ejemplo y el programa casero de
pruebas/piloto/casero, ya compilados, se esperan en la carpeta «baja». No se usa ningún juego comercial.
"""
import argparse, json, os, queue, re, shutil, socket, statistics, subprocess, sys, threading, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from consola import Fallo

PUERTO = 2626
# Con qué tecla aprieta A cada quien. Dolphin las lee aunque no tenga el foco.
TECLAS = {"ana": "X", "beto": "C"}
# Hasta qué cuadro se compara lo que vieron las consolas.
META = 360


def esperar(que, condicion, plazo=60, cada=0.05):
    hasta = time.monotonic() + plazo
    while not (r := condicion()):
        if time.monotonic() > hasta:
            raise Fallo(f"se acabó el tiempo esperando {que}")
        time.sleep(cada)
    return r


# --- La persona ---

def persona(s, nombre, idioma="", ajustes=""):
    """La carpeta de alguien que ya usaba Dolphin, con su apodo, su lista de juegos y las salas por el servidor de Dolphin. En su registro queda lo que
    dice el programa casero: así se sabe si de verdad corre."""
    casa = s.base / nombre
    shutil.rmtree(casa, ignore_errors=True)
    for carpeta in ("Config", "Logs"):  # la segunda no la crean ni la 2512 ni la 2603a
        (casa / carpeta).mkdir(parents=True)
    for archivo, dice in {
        "Dolphin.ini": f"[General]\nISOPaths = 1\nISOPath0 = {s.base.as_posix()}\n"
                       "[NetPlay]\nNickname = Mi apodo\nTraversalChoice = traversal\nHostPort = 2701\nConnectPort = 2700\nAddress = 192.0.2.7\n"
                       f"[Interface]\nLanguageCode = {idioma}\nConfirmStop = False\n[Core]\nGFXBackend = {s.grafica}\n"
                       f"[DSP]\nBackend = No Audio Output\n[Input]\nBackgroundInput = True\n[Analytics]\nPermissionAsked = True\n{ajustes}",
        "GCPadNew.ini": f"[GCPad1]\nDevice = {s.control}\nButtons/A = `{TECLAS.get(nombre, 'V')}`\n",
        "Logger.ini": "[Options]\nWriteToFile = True\nVerbosity = 3\n[Logs]\nOSREPORT = True\n",
    }.items():
        (casa / "Config" / archivo).write_text(dice, encoding="utf-8")
    return casa


def cuadros(casa):
    """Lo que ha escrito el programa casero en cada partida: {cuadro: (a qué hora en ms, los cuatro controles)}. Escribe uno de cada 60, y
    cuando cambia un botón."""
    try:
        texto = (casa / "Logs/dolphin.log").read_text(encoding="utf-8", errors="replace")
    except OSError:
        return []
    partidas, antes = [], None
    for m in re.finditer(r"(\d+):(\d+):(\d+) [^\n]*PRUEBA cuadro=(\d+) ([^\n]*)\n", texto):
        cuadro = int(m[4])
        if antes is None or cuadro < antes:
            partidas.append({})
        partidas[-1][cuadro] = ((int(m[1]) * 60 + int(m[2])) * 1000 + int(m[3]), m[5])
        antes = cuadro
    return partidas


def jugar(s, casas, partida):
    """Espera a que el programa corra, aprieta los botones y da lo que vio cada consola, y a cuántos cuadros por segundo."""
    van = lambda: [max(p[partida]) if len(p) > partida else -1 for p in map(cuadros, casas)]
    try:
        esperar("que el programa corra", lambda: min(van()) >= 60)
        for casa in casas * 3:
            s.apretar(TECLAS[casa.name])
        esperar("que siga corriendo", lambda: min(van()) >= META + 60)
    except Fallo as e:
        raise Fallo(f"{e}: van en el cuadro {van()}") from None
    partidas = [cuadros(casa)[partida] for casa in casas]
    vistos = [{c: botones for c, (_, botones) in p.items() if c <= META} for p in partidas]
    if faltan := [i for i in (1, 2) if not any(f"c{i}=0100" in b for b in vistos[0].values())]:
        raise Fallo(f"no se vieron los botones de los controles {faltan}")
    tardo = (partidas[0][META][0] - partidas[0][60][0]) % 3_600_000
    return vistos, round((META - 60) * 1000 / (tardo or 1), 1)


# --- Sus Dolphin ---

def preparar(a, casa, yo, disco, *mas):
    """Lo que hace Burbuja antes de abrirlo: le deja listo el juego, y dice con qué se abre."""
    datos = ["--juego", disco, "--carpeta", casa / "Burbuja de Iñaki", "--yo", yo, "--puerto", PUERTO, *mas]
    return json.loads(subprocess.check_output([a.piloto, "argumentos", *map(str, datos)], encoding="utf-8"))


class Piloto:
    """Un Dolphin abierto con lo que le pone Burbuja, y el piloto que lo toca. Contesta un renglón JSON por cada cosa que se le pide."""

    def __init__(self, s, a, casa, yo, anfitrion=None, ms=20, disco=None, orden=None, ambiente={}, del_piloto={}):
        self.s, self.casa, self.piloto, self.p = s, casa, a.piloto, None
        con = preparar(a, casa, yo, disco or a.disco, "--ms", ms, *(["--anfitrion", anfitrion] if anfitrion else []))
        self.dolphin = s.abrir(orden or a.dolphin, [*con["argumentos"], "-u", str(casa)], {**con["ambiente"], **ambiente})
        pedido = ["entrar"] if anfitrion else ["alojar", "--juego", con["nombre"], "--puerto", str(PUERTO)]
        self.pedido = [a.piloto, *pedido, "--pid", str(self.dolphin.pid)]
        self.ambiente = {**os.environ, **del_piloto}

    def tocar(self):
        self.p = subprocess.Popen(self.pedido, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", env=self.ambiente)
        self.dichos = queue.Queue()
        threading.Thread(target=lambda: [self.dichos.put(json.loads(r)) for r in self.p.stdout], daemon=True).start()

    def contesta(self, plazo=90):
        try:
            return self.dichos.get(timeout=plazo)
        except queue.Empty:
            raise Fallo(f"el piloto no contestó en {plazo} s") from None

    def manda(self, que):
        self.p.stdin.write(que + "\n")
        self.p.stdin.flush()

    def pide(self, que, plazo=90):
        self.manda(que)
        return self.contesta(plazo)

    def sala(self):
        """Vacía si en ese momento Dolphin está ocupado, o si no hay."""
        return {"personas": [], "jugando": None, **self.pide("sala", 15)}

    def sin_sala(self):
        r = self.pide("sala", 15)
        return r["bien"] and "personas" not in r

    def dicen(self, *juegos):
        """Espera a que la tabla diga eso del juego de cada quien."""
        esperar(f"que diga {juegos}", lambda: [p["juego"] for p in self.sala()["personas"]] == [*juegos], 20)

    def lee(self):
        """Todo lo que hay en sus ventanas."""
        return subprocess.run([self.piloto, "mirar", "--pid", str(self.dolphin.pid)], stdout=subprocess.PIPE, encoding="utf-8").stdout

    def empezar(self):
        self.dicen("Bien", "Bien")
        return bien(self.pide("empezar --cuantos 2"))

    # Lo que hace la persona por su cuenta.

    def aprieta(self, *camino):
        """Un botón, o un menú y su opción."""
        como = ["--boton", *camino] if len(camino) == 1 else ["--menu", camino[0], "--opcion", camino[1]]
        r = subprocess.check_output([self.piloto, "apretar", "--pid", str(self.dolphin.pid), *como], encoding="utf-8", timeout=60).strip()
        if r != "Ok(true)":
            raise Fallo(f"no se pudo apretar {camino}: {r}")

    def ventana(self, dice, plazo=10):
        """La que lleva eso en el título."""
        una = lambda: next((v for v, titulo in self.s.ventanas(self.dolphin).items() if dice in titulo), None)
        return esperar(f"la ventana «{dice}»", una, plazo)

    def cerrar_juego(self):
        """Con la X. La sala sigue."""
        self.s.cerrar(self.ventana(" | "))

    def cerrar_sala(self):
        """Con la X, y diciéndole a Dolphin que sí. Está en inglés."""
        sala = self.ventana("NetPlay")
        self.s.cerrar(sala)
        self.ventana("Confirmation")
        self.aprieta("Yes")
        esperar("que se cierre la sala", lambda: sala not in self.s.ventanas(self.dolphin), 20)

    def cerrar(self):
        if self.p:
            self.p.kill()
            self.p.wait()
        self.s.matar(self.dolphin)


class Mesa:
    """Los Dolphin de una prueba. Ana aloja y Beto entra."""

    def __init__(self, s, a):
        self.s, self.a, self.abiertos = s, a, []

    def aloja(self, idioma="", **como):
        return self._abrir("ana", idioma, "Ana", **como)

    def entra(self, anfitrion="127.0.0.1", idioma="", **como):
        return self._abrir("beto", idioma, "Beto Ñandú", anfitrion, **como)

    def _abrir(self, nombre, idioma, *datos, ajustes="", de_nuevo=False, antes=lambda dolphin: None, **como):
        """`antes`: lo que hace la persona con su Dolphin ya abierto, antes de que lo toque el piloto."""
        casa = self.s.base / nombre if de_nuevo else persona(self.s, nombre, idioma, ajustes)
        este = Piloto(self.s, self.a, casa, *datos, **como)
        self.abiertos.append(este)
        antes(este.dolphin)
        este.tocar()
        return este

    def juntos(self, idioma=""):
        x = self.aloja(idioma)
        bien(x.contesta())
        y = self.entra(idioma=idioma)
        bien(y.contesta())
        x.dicen("Bien", "Bien")
        return x, y

    def cerrar(self):
        while self.abiertos:
            self.abiertos.pop().cerrar()
        esperar("que se cierren los Dolphin", lambda: not self.s.ventanas(), 10)


def bien(r):
    if not r["bien"]:
        raise Fallo(json.dumps(r, ensure_ascii=False))
    return r


def probar(s, a, hacer):
    """Da lo que regresó y, si falló, por qué y qué ventanas había. Todo lo que el piloto lee en ellas va al registro."""
    mesa = Mesa(s, a)
    try:
        return hacer(mesa), None
    except (Fallo, KeyError, ValueError, OSError) as e:
        for x in mesa.abiertos:
            print(x.lee(), flush=True)
        return None, {"error": f"{type(e).__name__}: {e}", "ventanas": [*s.ventanas().values()]}
    finally:
        mesa.cerrar()


# --- Las rondas ---

def ronda(mesa, idioma):
    x = mesa.aloja(idioma)
    r = bien(x.contesta())
    # Lo primero que dice el piloto es en qué idioma está: hasta ahí es lo que tarda Dolphin en abrir.
    medidas = {"abrir": next(iter(r["pasos"].values())), "alojar": r["ms"]}
    y = mesa.entra(idioma=idioma)
    medidas["entrar"] = bien(y.contesta())["ms"]
    x.dicen("Bien", "Bien")
    medidas["retraso"] = bien(x.pide("retraso --bufer 9"))["ms"]
    if not idioma:
        # A cada quien se lo escribe Dolphin en el chat: ya lo saben las dos consolas.
        esperar("que cambie el retraso de las dos", lambda: all("Buffer size changed to 9" in q.lee() for q in (x, y)), 20, 1)
    for partida, vez in enumerate(("", " otra vez")):
        if partida:
            x.cerrar_juego()
            esperar("que se note que acabó", lambda: x.sala()["jugando"] is y.sala()["jugando"] is False, 20)
        medidas["empezar" + vez] = x.empezar()["ms"]
        vistos, medidas["cuadros por segundo" + vez] = jugar(mesa.s, [x.casa, y.casa], partida)
        if vistos[0] != vistos[1]:
            raise Fallo(f"las consolas no vieron lo mismo: {vistos}")
        for sala in (x.sala(), y.sala()):
            if not sala["jugando"] or [p["juego"] for p in sala["personas"]] != ["Bien", "Bien"]:
                raise Fallo(f"hay partida, y el piloto lee {sala}")
    return medidas


def rondas(s, a):
    filas = []
    for n in range(a.rondas):
        idioma = a.idiomas[n % len(a.idiomas)]
        medidas, falla = probar(s, a, lambda mesa: ronda(mesa, idioma))
        filas.append({"ronda": n + 1, "idioma": idioma or "en", **(falla or medidas)})
        print(json.dumps(filas[-1], ensure_ascii=False), flush=True)
    buenas = [f for f in filas if "error" not in f]
    columnas = ["abrir", "alojar", "entrar", "empezar", "empezar otra vez"]
    medio = lambda k: f"{statistics.median(f[k] for f in buenas) / 1000:.1f} s (la peor, {max(f[k] for f in buenas) / 1000:.1f})" if buenas else "-"
    resumen("| Dónde | Rondas | " + " | ".join(columnas) + " |", "|---" * (len(columnas) + 2) + "|",
            f"| {a.donde} | {len(buenas)} de {len(filas)} | " + " | ".join(map(medio, columnas)) + " |",
            *(f"- ronda {f['ronda']} ({f['idioma']}): {f['error']}" for f in filas if "error" in f))
    return len(buenas) == len(filas)


# --- Los tropiezos: cada uno dice qué tiene que contestar el piloto ---

def dice(r, tropiezo, con=""):
    if r["bien"] or r["tropiezo"] != tropiezo or con not in r["dice"]:
        raise Fallo(f"debía contestar {tropiezo} «{con}», y dijo {json.dumps(r, ensure_ascii=False)}")
    return {"dijo": f"{tropiezo}: {r['dice'][:200]}", "ms": r["ms"]}


def puerto_ocupado(mesa, **como):
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as otro:
        otro.bind(("0.0.0.0", PUERTO))
        return dice(mesa.aloja(**como).contesta(), "Pregunta", str(PUERTO))


def nadie_aloja(mesa):
    return dice(mesa.entra().contesta(), "Pregunta")


def un_idioma_que_no_tiene(mesa):
    """Lo dice al abrir, antes de que haya nada que tocar."""
    return dice(mesa.aloja("tlh").contesta(), "Pregunta", "language")


def otro_disco(mesa):
    """El mismo programa con otro nombre: para Dolphin es otro juego."""
    otro, datos = mesa.s.base / "otro.iso", bytearray(Path(mesa.a.disco).read_bytes())
    datos[:6], datos[0x20:0x40] = b"DBVEBL", b"OTRO JUEGO".ljust(0x20, b"\0")
    otro.write_bytes(datos)
    return otro


def a_uno_le_falta_el_juego(mesa):
    """Dolphin preguntaría si de verdad se quiere empezar: el piloto ni toca el botón."""
    x = mesa.aloja(mesa.a.idiomas[0])
    bien(x.contesta())
    bien(mesa.entra(disco=otro_disco(mesa)).contesta())
    x.dicen("Bien", "Falta")
    return dice(x.pide("empezar --cuantos 2"), "Tardo", "el juego")


def la_vez_siguiente_otro_juego(mesa):
    """Dolphin recuerda lo que leyó de cada archivo de su lista, y no lo vuelve a mirar. Prepararlo no le hace nada a la sala que sigue
    abierta."""
    x = mesa.aloja()
    bien(x.contesta())
    otro = otro_disco(mesa)
    preparar(mesa.a, x.casa, "Ana", otro, "--ms", 20)
    time.sleep(3)
    x.dicen("Bien")
    mesa.cerrar()
    return {"ms": bien(mesa.aloja(disco=otro, de_nuevo=True).contesta())["ms"]}


def quien_aloja_la_cierra(mesa):
    """A Beto no se le cierra la ventana: Ana desaparece de la tabla, y ya. Mientras la tenga abierta no puede entrar a la nueva, y decir que
    sí sería mentira."""
    x, y = mesa.juntos()
    x.cerrar_sala()
    desde = time.monotonic()
    esperar("que se note", lambda: y.sin_sala(), 10)
    paso = time.monotonic() - desde
    bien(x.pide(f"alojar --juego DBUEBL --puerto {PUERTO}"))
    dice(y.pide("entrar"), "SalaDeAntes")
    dice(x.pide("empezar --cuantos 2"), "Tardo", "todos")
    y.cerrar_sala()
    ms = bien(y.pide("entrar"))["ms"]
    x.dicen("Bien", "Bien")
    return {"segundos en notarlo": round(paso, 1), "ms en volver a entrar": ms}


def a_quien_aloja_se_le_cae(mesa):
    """Dolphin se da cuenta a los 45 segundos, y solo lo escribe en el chat, en su idioma. Con otro Dolphin se entra a la nueva."""
    x, y = mesa.juntos(mesa.a.idiomas[0])
    mesa.s.matar(x.dolphin)
    desde = time.monotonic()
    esperar("que se note", lambda: y.sin_sala(), 70, 1)
    paso = time.monotonic() - desde
    dice(y.pide("entrar"), "SalaDeAntes")
    mesa.cerrar()
    mesa.juntos()
    return {"segundos en notarlo": round(paso)}


def lo_que_abre_en_la_sala(mesa):
    """Quien aloja reparte los controles, o compara los archivos de todos, que le abre una ventana a cada quien. Se ve quién está, pero no se
    empieza hasta que cierre la suya."""
    if mesa.s.pantalla_fragil:
        return "aquí no se prueba"
    x, y = mesa.juntos()
    for camino, titulo in ((["Assign Controller Ports"], "Assign Controllers"), (["Checksum", "Current game"], "SHA1")):
        x.aprieta(*camino)
        suya = x.ventana(titulo)
        for quien in (x, y):
            quien.dicen("Bien", "Bien")
        if mesa.s.dice_las_clases:
            dice(x.pide("empezar --cuantos 2"), "Tardo", "otra ventana")
        mesa.s.cerrar(suya)
        esperar("que se cierre", lambda: suya not in mesa.s.ventanas(x.dolphin), 10)
    return {"ms": x.empezar()["ms"]}


def detener_cuando_sea(mesa):
    """Y luego se puede pedir otra vez: sigue donde iba."""
    tardo = []
    for ms in range(0, 1600, 200):
        x = mesa.aloja()
        time.sleep(ms / 1000)
        x.manda("detener")
        r = x.contesta()
        if not r["bien"]:
            dice(r, "Detenido")
            tardo.append(r["detenido_en"])
            bien(x.pide(f"alojar --juego DBUEBL --puerto {PUERTO}"))
        mesa.cerrar()
    if max(tardo) > 500:
        raise Fallo(f"tardó en detenerse: {tardo}")
    return {"ms en detenerse": tardo}


def detener_si_no_contesta(mesa):
    """Buscando a quien aloja, Dolphin se queda trabado varios segundos."""
    y = mesa.entra()
    time.sleep(4)
    y.manda("detener")
    r = y.contesta()
    if r.get("detenido_en", 501) > 500:
        raise Fallo(f"tardó en detenerse: {r}")
    return {**dice(r, "Detenido"), "ms en detenerse": r["detenido_en"]}


def lo_cierran(mesa):
    y = mesa.entra()
    esperar("la segunda ventana", lambda: len(mesa.s.ventanas(y.dolphin)) > 1, 30, 0.01)
    mesa.s.matar(y.dolphin)
    return dice(y.contesta(), "SeCerro")


def no_llega_a_abrir(mesa):
    return dice(mesa.aloja(orden=f'"{sys.executable}" -c pass').contesta(), "SeCerro")


def otro_dolphin_abierto(mesa):
    """El que ya tenía la persona ni se toca."""
    a_la_vista = {"QT_LINUX_ACCESSIBILITY_ALWAYS_ON": "1"}
    otro = mesa.s.abrir(mesa.a.dolphin, ["-u", str(persona(mesa.s, "otro"))], a_la_vista)
    try:
        suyas = esperar("su ventana", lambda: mesa.s.ventanas(otro), 30)
        r = bien(mesa.aloja().contesta())
        if otro.poll() is not None or (ahora := mesa.s.ventanas(otro)) != suyas:
            raise Fallo(f"tocó el otro: tenía {suyas} y ahora {ahora}")
        return {"ms": r["ms"]}
    finally:
        mesa.s.matar(otro)


def minimizado(mesa):
    """En cuanto sale."""
    x = mesa.aloja()
    for v in esperar("la ventana", lambda: mesa.s.ventanas(x.dolphin), 30, 0.01):
        mesa.s.minimizar(v)
    r = bien(x.contesta())
    if len(x.sala()["personas"]) != 1:
        raise Fallo("no lee la sala")
    return {"ms": r["ms"]}


def el_juego_en_la_principal(mesa):
    """Hay quien le pide a Dolphin que no le abra otra ventana para jugar. A quien entra así, el piloto se lo nota en el título."""
    x = mesa.aloja()
    bien(x.contesta())
    y = mesa.entra(ajustes="[Display]\nRenderToMain = True\n")
    bien(y.contesta())
    x.empezar()
    esperar("que se note que juega", lambda: y.sala()["jugando"], 20)
    if len(mesa.s.ventanas(y.dolphin)) != 2:
        raise Fallo("le salió otra ventana")
    # Que lo jueguen antes: parado en el primer segundo, en Windows ese Dolphin a veces se traba solo, sin que lo toque nadie.
    jugar(mesa.s, [x.casa, y.casa], 0)
    x.cerrar_juego()
    esperar("que se note que acabó", lambda: y.sala()["jugando"] is False, 20)


def un_programa_suelto(mesa):
    """Un .dol no lleva escrito qué juego es. Dolphin lo enseña por el nombre del archivo, o por el de la ficha que tenga al lado; y si le ponen otro
    encima, cree que es el de antes. Cómo se llama el de cada quien no lo ve nadie más."""
    suelto = mesa.s.base / "apps" / "mi programa" / "boot.dol"
    suelto.parent.mkdir(parents=True, exist_ok=True)
    suelto.with_name("meta.xml").write_text("<app><name>Mi programa</name></app>", encoding="utf-8")
    shutil.copy(mesa.a.suelto, suelto)
    ms = bien(mesa.aloja(disco=suelto).contesta())["ms"]
    mesa.cerrar()
    suelto.write_bytes(suelto.read_bytes() + bytes(4096))
    x = mesa.aloja(disco=suelto, de_nuevo=True)
    bien(x.contesta())
    otro = suelto.with_name("el de Beto.DOL")
    shutil.copy(suelto, otro)
    y = mesa.entra(disco=otro)
    bien(y.contesta())
    x.dicen("Bien", "Bien")
    if "juego.dol" not in y.lee() or "boot" in y.lee():
        raise Fallo("en la sala se ve el nombre del archivo de Ana")
    return {"ms": ms}


def maquina_ocupada(mesa):
    """El doble de programas, todos a lo más que dan, que procesadores."""
    ocupan = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(2 * os.cpu_count())]
    try:
        x = mesa.aloja()
        medidas = {"alojar": bien(x.contesta())["ms"]}
        medidas["entrar"] = bien(mesa.entra().contesta())["ms"]
        return {**medidas, "empezar": x.empezar()["ms"]}
    finally:
        for p in ocupan:
            p.kill()


def cierran_la_sala(mesa):
    x = mesa.aloja()
    antes = esperar("la ventana", lambda: mesa.s.ventanas(x.dolphin), 30)
    bien(x.contesta())
    for v in mesa.s.ventanas(x.dolphin).keys() - antes.keys():
        mesa.s.cerrar(v)
    return dice(esperar("la pregunta", lambda: (r := x.sala()) and not r["bien"] and r, 10), "Pregunta")


TROPIEZOS = [puerto_ocupado, nadie_aloja, un_idioma_que_no_tiene, a_uno_le_falta_el_juego, la_vez_siguiente_otro_juego, un_programa_suelto,
             quien_aloja_la_cierra, a_quien_aloja_se_le_cae, lo_que_abre_en_la_sala, detener_cuando_sea, detener_si_no_contesta, lo_cierran,
             no_llega_a_abrir, otro_dolphin_abierto, minimizado, maquina_ocupada, el_juego_en_la_principal, cierran_la_sala]


def tropiezos(s, a):
    tabla, todo_bien = [f"| {a.donde} | Salió | Qué pasó |", "|---|---|---|"], True
    for hacer in TROPIEZOS + s.tropiezos:
        salio, falla = probar(s, a, hacer)
        todo_bien &= not falla
        como = json.dumps(falla or salio, ensure_ascii=False).replace("|", "\\|")
        tabla.append(f"| {hacer.__name__.replace('_', ' ')} | {'MAL' if falla else 'bien'} | `{como}` |")
        print(tabla[-1], flush=True)
    resumen(*tabla)
    return todo_bien


def resumen(*renglones):
    print(*renglones, sep="\n", flush=True)
    if donde := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(donde, "a", encoding="utf-8") as f:
            f.write("\n".join(renglones) + "\n\n")


def leer_argumentos(s, p):
    """Los de `p`, y lo que necesitan todas las pruebas."""
    a = p.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("Cierra Dolphin a la fuerza: solo corre en una máquina desechable de GitHub.")
    s.base.mkdir(parents=True, exist_ok=True)
    baja = Path("baja").resolve()
    a.dolphin, a.idiomas, a.piloto = os.environ["DOLPHIN"], os.environ["IDIOMAS"].split(","), str(baja / s.piloto)
    # Como los tendría cualquiera: con espacios y acentos.
    a.disco, a.suelto = (str(shutil.copy(baja / f"prueba{de}", s.base / f"Mi canción nº 1{de}")) for de in (".iso", ".dol"))
    return a


def main(s):
    p = argparse.ArgumentParser()
    p.add_argument("que", choices=["rondas", "tropiezos"])
    p.add_argument("--rondas", type=int, default=2)
    p.add_argument("--donde", default="aquí", help="cómo le dice el resumen a esta máquina")
    a = leer_argumentos(s, p)
    sys.exit(0 if {"rondas": rondas, "tropiezos": tropiezos}[a.que](s, a) else 1)
