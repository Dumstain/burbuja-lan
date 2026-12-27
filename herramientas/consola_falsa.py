"""Contesta como `burbuja --consola` y como juego_lan.py, sin red ni tarjetas, para probar pruebas/red_real.py.

Varios procesos forman una «sala» con archivos en la carpeta de la variable FALSA_SALA. Quién es cada uno queda en su carpeta de
--datos: al volver a abrirse sigue siendo el mismo. La variable FALSA_FALLO pide un mal comportamiento: sintarjeta, mudo, muere,
basura, rechaza. No es parte de Burbuja.
"""
import json, math, os, subprocess, sys, threading, time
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


def leer(archivo):
    try:
        return json.loads(archivo.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def juego(papel):
    if papel == "anfitrion":
        # Con el nombre de Python es una herramienta de trabajo para el Escudo; con otro, un juego.
        programa = Path(sys.executable).stem
        es_juego = programa == "partida"
        puertas = [{"puerto": p, "udp": udp, "programa": programa, "abierta": es_juego,
                    "motivo": "Programa" if es_juego else "Trabajo", "tocada": False} for p, udp in PUERTOS]
        escribir(Path(os.environ["FALSA_SALA"]) / "puertas.json", json.dumps(puertas))
        print("listo", file=sys.stderr, flush=True)
        sys.stdin.read()
        print(json.dumps({"preguntas": 4, "conexiones": 2, "ecos": 600, "quienes": ["192.168.77.2", AJENA]}))
    elif papel == "entrar":
        escribir(Path(__file__).with_name("entro.json"), json.dumps({"bien": sys.argv[2:] == ["--anfitrion", IP_ANFITRION]}))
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
    # Mi juego, mi cápsula instalada, la que se está mirando y el juego que abrió «Jugar».
    mio = capsula = mirada = abierto = None
    latido = sala_en / "latido"
    # `turno` dice en cuál apertura de la sala estoy; None, en ninguna.
    turno = problema = None
    # `oculto`: si entré a esta sala con mi IP oculta.
    soy_anfitrion = oculto = False
    candado = threading.Lock()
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

    def lo_que_se_juega():
        """El juego propuesto y su cápsula, vistos desde aquí."""
        sala = leer(sala_en / "sala.json") or {}
        if "juego" not in sala:
            return {"juego": None, "capsula": None}
        entrada = "PorPasos" if soy_anfitrion else "Directa" if capsula and capsula["id"] == sala["capsula"] else "FaltaCapsula"
        return {"juego": {"nombre": sala["juego"], "mio": mio["id"] if mio and mio["nombre"] == sala["juego"] else None,
                          "abierto": abierto is not None and abierto.poll() is None},
                "capsula": {"id": sala["capsula"], "entrada": entrada}}

    def estado():
        sala, en = None, turno
        if en:
            jefe = jefe_de_la_sala().get("id")
            perdido = not soy_anfitrion and sin_latido() > CALLADO

            def camino(m):
                return "Perdido" if perdido and m.get("id") == jefe else "Puente" if oculto or m.get("oculto") else "Directo"

            sala = {"anfitrion": jefe, "soy_anfitrion": soy_anfitrion, "ocultando_ip": oculto, **lo_que_se_juega(),
                    "fase": "SinTarjeta" if fallo == "sintarjeta" else "Reconectando" if perdido else "Abierta",
                    "mi_ip": IP_ANFITRION if soy_anfitrion else "192.168.77.2",
                    "enlace": "https://ejemplo.invalid/u#secreto" if soy_anfitrion else None,
                    "escudo": {"puertas": leer(sala_en / "puertas.json") or []},
                    "gente": [{"id": m.get("id"), "nombre": m.get("nombre"), "numero": f"num-{m.get('id')}", "ip": IP_ANFITRION,
                               "anfitrion": m.get("id") == jefe, "camino": camino(m), "ms": 3,
                               "con_tarjeta": fallo != "sintarjeta"} for m in los_demas(en)]}
        pedidas = [p for p, a in amistades("pide") if a == yo["id"] and not (sala_en / f"{p}+{a}.si").exists()]
        return {"yo": yo, "red": red[0], "sala": sala, "problema": problema, "amigos": amigos(), "ajustes": ajustes,
                "juegos": [mio] if mio else [],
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
                decir("estado", estado())
            time.sleep(0.05)

    def llegar(a):
        """Entro a la apertura `a`: lo que se dijo antes de estar no me llega."""
        nonlocal turno, problema
        vistos.update(x.name for x in sala_en.glob("*.dicho"))
        turno, problema = a, None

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
            escribir(sala_en / "sala.json", json.dumps({"jefe": yo, "turno": apertura}))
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
            escribir(sala_en / f"{yo['id']}.gente", json.dumps({**yo, "turno": sala["turno"], "oculto": oculto}))
            llegar(sala["turno"])
        elif nombre == "Ajustar":
            ajustes = dato
        elif nombre == "AgregarJuego":
            mio = {"id": "mano:1", "nombre": dato["nombre"], "ruta": dato["programa"]}
        elif nombre == "MirarCapsula":
            mirada = dato
        elif nombre == "InstalarCapsula":
            if dato != mirada:
                decir("respuesta", {"Err": {"codigo": "CapsulaNoSirve", "dato": None}})
                continue
            lineas = (Path(dato) / "capsula.toml").read_text(encoding="utf-8").splitlines()
            # En esos dos renglones, TOML y JSON se escriben igual.
            capsula = {k: json.loads(v) for k, v in (x.split(" = ", 1) for x in lineas if " = " in x) if k in ("id", "invitado")}
        elif nombre == "ElegirJuego":
            escribir(sala_en / "sala.json", json.dumps({**leer(sala_en / "sala.json"), "juego": mio["nombre"], "capsula": capsula["id"]}))
        elif nombre == "Jugar":
            abierto = subprocess.Popen([mio["ruta"], *(x.replace("{ip_anfitrion}", IP_ANFITRION) for x in capsula["invitado"])],
                                       cwd=Path(mio["ruta"]).parent, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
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
