"""Contesta como `burbuja --consola` y como juego_lan.py, sin red ni tarjetas, para probar pruebas/red_real.py.

Varios procesos forman una «sala» con archivos en la carpeta de la variable FALSA_SALA. Lo de cada computadora (quién es, su juego, su
cápsula y dónde escucha el juego) queda en la de FALSA_PC, la misma de --datos: al volver a abrirse sigue siendo la misma. La variable
FALSA_FALLO pide un mal comportamiento: sintarjeta, mudo, muere, basura, rechaza. No es parte de Burbuja.
"""
import contextlib, json, math, os, subprocess, sys, threading, time
from pathlib import Path

# Direcciones de ejemplo (RFC 5737 y 3849): sirven para comprobar que el informe las tapa.
AJENA, AJENA6 = "203.0.113.7", "2001:db8::7"
# Donde escucha el anfitrión de juego_lan.py: (puerto, es UDP).
PUERTOS = ((28301, True), (28302, False), (28304, True))
# Segundos sin latido para ver perdido al anfitrión, y para dar la sala por cerrada.
CALLADO, SIN_LATIDO = 1, 3
IP_ANFITRION = "192.168.77.1"


def escribir(archivo, texto):
    provisional = archivo.with_suffix(".parte")
    provisional.write_text(texto, encoding="utf-8")
    hasta = time.monotonic() + 5
    while True:
        try:
            provisional.replace(archivo)
            return
        except PermissionError:  # Windows no deja cambiar un archivo que otro está leyendo.
            if time.monotonic() > hasta:
                raise
            time.sleep(0.01)


def crear(archivo, texto=""):
    """Falso si ya existía: gana el primero."""
    try:
        with open(archivo, "x", encoding="utf-8") as f:
            f.write(texto)
        return True
    except FileExistsError:
        return False


def leer(archivo):
    hasta = time.monotonic() + 5
    while True:
        try:
            return json.loads(archivo.read_text(encoding="utf-8"))
        except PermissionError:  # Windows tampoco deja leerlo mientras otro lo cambia: no es que no esté.
            if time.monotonic() > hasta:
                return None
            time.sleep(0.01)
        except (OSError, ValueError):
            return None


def leer_capsula(texto):
    """De capsule.toml, lo que hace falta: en esos renglones, TOML y JSON se escriben igual."""
    pares = (x.split(" = ", 1) for x in texto.splitlines() if " = " in x)
    return {k: json.loads(v) for k, v in pares if k in ("id", "name", "version", "host", "guest")}


def juego(papel):
    if papel == "anfitrion":
        # Con el nombre de Python es una herramienta de trabajo para el Escudo; con otro, un juego.
        programa = Path(sys.executable).stem
        es_juego = programa == "partida"
        propuesto = "juego" in (leer(Path(os.environ["FALSA_SALA"]) / "sala.json") or {})
        puertas = [{"puerto": p, "udp": udp, "programa": programa, "abierta": es_juego,
                    "motivo": ("Sala" if propuesto else "Programa") if es_juego else "Trabajo", "tocada": False} for p, udp in PUERTOS]
        escucha = Path(os.environ["FALSA_PC"], "puertas.json")
        escribir(escucha, json.dumps(puertas))
        print("listo", file=sys.stderr, flush=True)
        if "--cierra" in sys.argv:
            hasta, cierra = time.monotonic() + 60, Path(sys.argv[sys.argv.index("--cierra") + 1])
            while not cierra.exists() and time.monotonic() < hasta:
                time.sleep(0.05)
        else:
            sys.stdin.read()
        escribir(escucha, "[]")
        print(json.dumps({"preguntas": 4, "conexiones": 2, "ecos": 600, "quienes": ["192.168.77.2", AJENA]}))
    elif papel == "entrar":
        escribir(Path(__file__).with_name("entro.json"), json.dumps({"bien": True, "directo": {"ok": True, "de": sys.argv[3]}}))
        time.sleep(1)
    else:
        time.sleep(0.3)
        eco = {"mediana_ms": 1.2, "p99_ms": 3.0, "perdida": 0.0}
        print(json.dumps({"bien": os.environ.get("FALSA_FALLO") != "nojuega", "directo": {"ok": True, "de": IP_ANFITRION},
                          "eco_chico": eco, "eco_grande": eco}))


def consola():
    sala_en = Path(os.environ["FALSA_SALA"])
    fallo = os.environ.get("FALSA_FALLO", "")
    datos = Path(sys.argv[sys.argv.index("--datos") + 1])
    datos.mkdir(parents=True, exist_ok=True)
    yo = leer(datos / "yo.json") or {"id": f"id-{os.getpid()}", "nombre": "", "listo": False}
    ajustes = {"ocultar_ip": False}
    mio, capsula = leer(datos / "mio.json"), leer(datos / "capsula.json")
    # La cápsula que se está mirando, y el juego que abrió Burbuja.
    mirada = abierto = None
    latido, partida = sala_en / "latido", sala_en / "partida.json"
    # `turno` dice en cuál apertura de la sala estoy; None, en ninguna.
    turno = problema = mi_ip = None
    # `oculto`: si entré a esta sala con mi IP oculta. `apartada`: a la cápsula que me comparten le dije «Ahora no».
    soy_anfitrion = oculto = apartada = False
    candado, alojar = threading.Lock(), threading.Lock()
    vistos, red = set(), ["Buscando"]

    def decir(llave, valor):
        with candado:
            print(json.dumps({llave: valor}), flush=True)

    def sin_latido():
        """Segundos desde la última señal del anfitrión."""
        try:
            return time.time() - latido.stat().st_mtime
        except OSError:
            return math.inf

    def abierta():
        """La sala, si su anfitrión sigue ahí."""
        return leer(sala_en / "sala.json") if sin_latido() < SIN_LATIDO else None

    def jefe_de_la_sala():
        return (leer(sala_en / "sala.json") or {}).get("jefe", {})

    def los_demas(en):
        otros = [m for a in sorted(sala_en.glob("*.gente")) if (m := leer(a)) and m["id"] != yo["id"] and m["turno"] == en]
        return otros if soy_anfitrion else [jefe_de_la_sala(), *otros]

    def amistades(cual):
        """Los pares (quién pidió, a quién) de las solicitudes («pide») o de las aceptadas («si»)."""
        return [a.stem.split("+") for a in sorted(sala_en.glob(f"*.{cual}"))]

    def amigos():
        hay, sala = [], abierta()
        for pidio, a_quien in amistades("si"):
            if a_quien == yo["id"]:
                hay.append({"id": pidio, "presencia": None})
            elif pidio == yo["id"]:
                alli = sala is not None and sala["jefe"]["id"] == a_quien
                hay.append({"id": a_quien, "presencia": {"Anfitrion": {}} if alli else None})
        return hay

    def presentarme():
        """Mi parte de la lista de la sala."""
        escribir(sala_en / f"{yo['id']}.gente", json.dumps({**yo, "ip": mi_ip, "turno": turno, "oculto": oculto, "tiene": capsula}))

    def puertas():
        return leer(datos / "puertas.json") or []

    def jugando():
        return any(p["abierta"] for p in puertas()) or (abierto is not None and abierto.poll() is None)

    def revisar_si_alojo():
        """Alojo mientras mi juego esté abierto, y se puede entrar cuando escucha. Quien abrió la burbuja aloja con solo abrirlo."""
        with alojar:
            a, escucha = leer(partida), any(p["abierta"] for p in puertas())
            mia = a is not None and a["quien"] == yo["id"]
            if escucha and (mia and not a["lista"] or a is None and soy_anfitrion and "juego" in (leer(sala_en / "sala.json") or {})):
                escribir(partida, json.dumps({"quien": yo["id"], "lista": True}))
            elif mia and not jugando():
                with contextlib.suppress(PermissionError):  # Otro la está leyendo: será en la siguiente vuelta.
                    # Borrarla no deja libre su nombre enseguida en Windows; cambiárselo, sí.
                    partida.replace(partida.with_suffix(".antes"))

    def abrir_el_mio(argumentos):
        nonlocal abierto
        aloja = (leer(partida) or {}).get("quien")
        ips = {"{my_ip}": mi_ip, "{host_ip}": next((m["ip"] for m in los_demas(turno) if m["id"] == aloja), mi_ip)}
        abierto = subprocess.Popen([mio["ruta"], *(ips.get(x, x) for x in argumentos)], cwd=Path(mio["ruta"]).parent,
                                   stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)

    def lo_que_se_juega():
        """El juego propuesto y su cápsula, vistos desde aquí."""
        sala, aloja = leer(sala_en / "sala.json") or {}, leer(partida)
        if "juego" not in sala:
            return {"juego": None, "capsula": None, "oferta": None, "aloja": None, "puedo_alojar": False}
        suya, la_tengo, ofrecida = sala["capsula"], capsula == sala["capsula"], sala.get("ofrecida", False)
        la_creo_yo = aloja["quien"] == yo["id"] if aloja else soy_anfitrion
        tienen = [m["id"] for m in los_demas(turno) if m.get("tiene") == suya]
        return {"juego": {"nombre": sala["juego"], "mio": mio["id"] if mio and mio["nombre"] == sala["juego"] else None, "abierto": jugando()},
                "capsula": {"id": suya["id"], "entrada": "FaltaCapsula" if not la_tengo else "PorPasos" if la_creo_yo else "Directa",
                            "reparto": {"tienen": tienen, "ofrecida": ofrecida, "no_pueden": []} if soy_anfitrion else None},
                "oferta": {"id": suya["id"], "nombre": suya["name"], "apartada": apartada} if ofrecida and not la_tengo else None,
                "aloja": aloja, "puedo_alojar": aloja is None and mio is not None}

    def estado():
        sala, en = None, turno
        if en:
            jefe = jefe_de_la_sala().get("id")
            perdido = not soy_anfitrion and sin_latido() > CALLADO

            def camino(m):
                return "Perdido" if perdido and m.get("id") == jefe else "Puente" if oculto or m.get("oculto") else "Directo"

            sala = {"anfitrion": jefe, "soy_anfitrion": soy_anfitrion, "ocultando_ip": oculto, **lo_que_se_juega(),
                    "fase": "SinTarjeta" if fallo == "sintarjeta" else "Reconectando" if perdido else "Abierta",
                    "mi_ip": mi_ip, "enlace": "https://ejemplo.invalid/u#secreto" if soy_anfitrion else None,
                    "escudo": {"puertas": puertas()},
                    "gente": [{"id": m.get("id"), "nombre": m.get("nombre"), "numero": f"num-{m.get('id')}", "ip": m.get("ip"),
                               "anfitrion": m.get("id") == jefe, "camino": camino(m), "ms": 3,
                               "con_tarjeta": fallo != "sintarjeta"} for m in los_demas(en)]}
        pedidas = [p for p, a in amistades("pide") if a == yo["id"] and not (sala_en / f"{p}+{a}.si").exists()]
        return {"yo": yo, "red": red[0], "sala": sala, "problema": problema, "amigos": amigos(), "ajustes": ajustes,
                "juegos": [mio] if mio else [], "capsulas": [{"id": capsula["id"]}] if capsula else [],
                "solicitudes": [{"de": p} for p in pedidas]}

    def vigilar():
        nonlocal turno, problema
        while True:
            if yo["nombre"]:
                red[0] = "Lista"
                for a in sorted(sala_en.glob("*.dicho")):
                    if a.name not in vistos and (d := leer(a)):
                        vistos.add(a.name)
                        if turno and d["de"] != yo["id"]:
                            decir("suceso", {"Dijo": d})
                if turno and soy_anfitrion:
                    latido.touch()
                elif turno and (abierta() or {}).get("turno") != turno:
                    turno, problema = None, {"codigo": "SalaCerrada", "dato": None}
                if turno:
                    revisar_si_alojo()
                decir("estado", estado())
            time.sleep(0.05)

    def llegar(a):
        """Entro a la apertura `a` con la primera dirección libre. Lo que se dijo antes de estar no me llega."""
        nonlocal turno, problema, mi_ip, apartada
        vistos.update(x.name for x in sala_en.glob("*.dicho"))
        n = 1
        while not crear(sala_en / f"{a}.{n}.ip"):
            n += 1
        turno, problema, mi_ip, apartada = a, None, f"192.168.77.{n}", False

    if fallo == "mudo":
        sys.stdin.read()
        return
    if fallo == "basura":
        print("esto no es JSON", flush=True)
        print("[1, 2]", flush=True)
        print(f"no llego a {AJENA} ni a [{AJENA6}]:443", file=sys.stderr, flush=True)
    decir("estado", estado())
    threading.Thread(target=vigilar, daemon=True).start()
    dichos = 0
    for linea in sys.stdin:
        orden = json.loads(linea)
        nombre, dato = (orden, None) if isinstance(orden, str) else next(iter(orden.items()))
        ok = "Hecho"
        if nombre == "PonerNombre":
            yo["nombre"] = dato
            escribir(datos / "yo.json", json.dumps(yo))
            if fallo == "muere":
                decir("respuesta", {"Ok": ok})
                sys.exit(3)
        elif nombre == "AbrirSala":
            soy_anfitrion = True
            apertura = f"{os.getpid()}-{time.time_ns()}"
            escribir(sala_en / "sala.json", json.dumps({"jefe": {**yo, "ip": IP_ANFITRION}, "turno": apertura}))
            latido.touch()
            llegar(apertura)
        elif nombre == "AbrirEnlace" and dato.startswith("num-"):
            escribir(sala_en / f"{yo['id']}+{dato.removeprefix('num-')}.pide", "")
        elif nombre in ("AbrirEnlace", "Entrar"):
            sala = abierta()
            if sala is None or (nombre == "AbrirEnlace" and (fallo == "rechaza" or not dato.endswith("#secreto"))):
                decir("respuesta", {"Err": {"codigo": "EnlaceNoSirve", "dato": f"desde {AJENA}"}})
                continue
            soy_anfitrion, oculto = False, ajustes["ocultar_ip"]
            llegar(sala["turno"])
            presentarme()
        elif nombre == "Ajustar":
            ajustes = dato
        elif nombre == "AgregarJuego":
            mio = {"id": "mano:1", "nombre": dato["nombre"], "ruta": dato["programa"]}
            escribir(datos / "mio.json", json.dumps(mio))
        elif nombre in ("MirarCapsula", "MirarOferta"):
            ficha = leer_capsula(Path(dato, "capsule.toml").read_text(encoding="utf-8")) if dato else leer(sala_en / "sala.json")["capsula"]
            mirada = dato, ficha
            ok = {"Capsula": {"capsula": {"id": ficha["id"], "nombre": ficha["name"]}, "ya_la_tengo": ficha == capsula}}
        elif nombre in ("InstalarCapsula", "InstalarOferta"):
            if mirada is None or mirada[0] != dato:
                decir("respuesta", {"Err": {"codigo": "CapsulaNoSirve", "dato": None}})
                continue
            capsula = mirada[1]
            escribir(datos / "capsula.json", json.dumps(capsula))
            if turno and not soy_anfitrion:
                presentarme()
        elif nombre == "QuitarCapsula":
            capsula = None
            escribir(datos / "capsula.json", "null")
        elif nombre == "ElegirJuego":
            escribir(sala_en / "sala.json", json.dumps({**leer(sala_en / "sala.json"), "juego": mio["nombre"], "capsula": capsula}))
        elif nombre == "CompartirCapsula":
            escribir(sala_en / "sala.json", json.dumps({**leer(sala_en / "sala.json"), "ofrecida": True}))
        elif nombre == "RechazarOferta":
            apartada = True
        elif nombre == "Alojar":
            with alojar:
                gano = crear(partida, json.dumps({"quien": yo["id"], "lista": False}))
                if gano:
                    abrir_el_mio(capsula["host"])
            if not gano:
                nombres = {m["id"]: m["nombre"] for m in los_demas(turno)}
                decir("respuesta", {"Err": {"codigo": "YaAlojan", "dato": nombres.get(leer(partida)["quien"])}})
                continue
        elif nombre == "Jugar":
            abrir_el_mio(capsula["guest"])
        elif nombre == "ContestarSolicitud" and dato["acepta"]:
            escribir(sala_en / f"{dato['de']}+{yo['id']}.si", "")
        elif nombre == "Decir":
            dichos += 1
            escribir(sala_en / f"{yo['id']}-{os.getpid()}-{dichos}.dicho", json.dumps({"de": yo["id"], "texto": dato}))
        elif nombre == "ProbarRed":
            ok = {"Oyeron": [m.get("id") for m in los_demas(turno)]}
        elif nombre == "Salir":
            turno = None
        decir("respuesta", {"Ok": ok})


if __name__ == "__main__":
    if sys.argv[1] in ("anfitrion", "invitado", "entrar"):
        juego(sys.argv[1])
    else:
        consola()
