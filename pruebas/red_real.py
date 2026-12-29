"""Abre una burbuja de verdad entre varias máquinas manejando `burbuja --consola` (órdenes JSON por línea, ver docs/motor.md).

    python red_real.py anfitrion --programa burbuja --datos d1 --enlace enlace.txt --invitados 2 --informe informe-anfitrion.json
    python red_real.py invitado  --programa burbuja --datos d2 --enlace enlace.txt --nombre "Invitado" --informe informe-invitado.json
    python red_real.py juntar informe-*.json --esperados anfitrion invitado-linux --salida informe.json

El anfitrión escribe el enlace de su sala en --enlace y alguien se lo lleva a los invitados. Cuando están dentro les comparte la cápsula
del juego: cada uno la mira y la instala, o le dice «Ahora no» (--ahora-no) y la acepta más tarde. Quien la tiene entra a la partida de
un toque: su juego se abre ya adentro. Primero aloja el anfitrión y todos corren juego_lan.py sobre la burbuja; luego aloja cada
invitado, por turnos, y los demás entran con esa persona. Después los invitados agregan al anfitrión por su número, su proceso se mata de
golpe, vuelve a abrir, ellos entran otra vez como amigos (el que lleve --ocultar-ip, por el puente), la cápsula les llega al entrar y se
juega de nuevo. Los avisos entre máquinas («empieza», «terminado», «corte») son dichos de la sala. Todo tiene límite de tiempo y ningún
informe lleva direcciones de internet ni el enlace. Solo usa la biblioteca estándar.
"""
import argparse, calendar, contextlib, json, os, platform, queue, shutil, subprocess, sys, threading, time
from pathlib import Path

from consola import ENTORNO, PLAZOS, Consola, Fallo, limpiar

INFORME_MAXIMO = 2_000_000
FUERA = ("SinTarjeta", "Abierta")
# Donde escucha el anfitrión de juego_lan.py: (puerto, es UDP).
PUERTOS = {(28301, True), (28302, False), (28304, True)}
JUEGO = "Partida de prueba"
ID_CAPSULA = "partida-de-prueba"
CAPSULA = """format = 1
id = "partida-de-prueba"
name = "Partida de prueba"
author = "Burbuja"
version = "1.0.0"
license = "MIT"
kind = "recipe"
[summary]
en = "For red_real.py"
es = "Para red_real.py"
[game]
executables = ["partida.exe", "partida"]
[network]
ports = ["udp/28301", "tcp/28302", "udp/28304"]
[launch]
host = ["juego_lan.py", "anfitrion", "--ip", "{my_ip}", "--segundos", "900", "--cierra", "cerrar"]
guest = ["juego_lan.py", "entrar", "--anfitrion", "{host_ip}"]
"""
# De este lado del corte se tiene que notar antes de que la red dé el enlace por muerto, que son unos 20 s.
SE_NOTA = 6


class Informe:
    def __init__(self, maquina):
        self.maquina, self.pasos = maquina, []

    def paso(self, nombre, bien, detalle=None):
        p = limpiar({"paso": nombre, "bien": bool(bien), "detalle": detalle})
        self.pasos.append(p)
        print(f"{'BIEN ' if bien else 'FALLO'} {nombre}: {json.dumps(p['detalle'], ensure_ascii=False)}", flush=True)
        return bool(bien)

    @contextlib.contextmanager
    def intento(self, nombre, c):
        """Un paso que, si falla, se apunta y la prueba sigue. Lo que se ponga en el diccionario que da sale en el informe."""
        detalle = {}
        try:
            yield detalle
        except (Fallo, ValueError) as e:
            detalle.update(bien=False, porque=str(e), se_ve=la_partida(c))
        self.paso(nombre, detalle.pop("bien", True), detalle or None)

    def guardar(self, archivo):
        bien = bool(self.pasos) and all(p["bien"] for p in self.pasos)
        todo = {"maquina": self.maquina, "sistema": platform.system(), "bien": bien, "pasos": self.pasos}
        Path(archivo).write_text(json.dumps(todo, ensure_ascii=False, indent=1), encoding="utf-8")
        return bien


def abierto(c):
    """Tengo abierto el juego de la sala."""
    return (c.sala().get("juego") or {}).get("abierto") is True


def quien_aloja(c):
    return (c.sala().get("aloja") or {}).get("quien")


def se_puede_entrar(c, quien):
    return c.sala().get("aloja") == {"quien": quien, "lista": True}


def capsula(c):
    return c.sala().get("capsula") or {}


def reparto(c):
    return capsula(c).get("reparto") or {}


def oferta(c):
    return c.sala().get("oferta") or {}


def dicen(c, texto):
    return {de for de, t in c.dichos if t == texto}


def la_partida(c):
    """Lo que enseña la pantalla alrededor del botón de jugar."""
    s, quien = c.sala(), quien_aloja(c)
    return {"aloja": quien and (c.miembro(quien) or {"nombre": "yo"})["nombre"], "lista": (s.get("aloja") or {}).get("lista"),
            "puedo_alojar": s.get("puedo_alojar"), "juego": s.get("juego"), "entrada": capsula(c).get("entrada"),
            "la_aparte": oferta(c).get("apartada"), "tienen": len(reparto(c).get("tienen", [])), "problema": (c.estado or {}).get("problema")}


def con_nombre_de_juego(a):
    """Una copia de Python que se llama como un juego: para el Escudo, `python` es una herramienta de trabajo y no la enseña."""
    carpeta = Path(a.datos, "juego").resolve()
    partida = carpeta / ("partida.exe" if os.name == "nt" else "partida")
    if partida.exists():
        return str(partida)
    carpeta.mkdir(parents=True, exist_ok=True)
    shutil.copy(a.juego, carpeta / "juego_lan.py")
    if os.name == "nt":
        for x in Path(sys.base_prefix).glob("*.dll"):
            shutil.copy(x, carpeta)
    shutil.copy(Path(sys.base_prefix, "python.exe") if os.name == "nt" else os.path.realpath(sys.executable), partida)
    return str(partida)


def junto_al_juego(a, nombre):
    return Path(con_nombre_de_juego(a)).with_name(nombre)


def agregar_juego(a, c):
    """El juego de prueba, puesto a mano como lo haría la persona."""
    c.mandar({"AgregarJuego": {"programa": con_nombre_de_juego(a), "nombre": JUEGO, "linea": None}})


def instalar_capsula(a, c):
    carpeta = Path(a.datos, "capsula-de-prueba").resolve()
    carpeta.mkdir(parents=True, exist_ok=True)
    (carpeta / "capsule.toml").write_text(CAPSULA, encoding="utf-8")
    # Solo se instala lo que se miró.
    c.mandar({"MirarCapsula": str(carpeta)})
    c.mandar({"InstalarCapsula": str(carpeta)})


def compartir_la_capsula(c):
    """La cápsula se pone sola al proponer su juego, y se les ofrece a todos."""
    juego = c.esperar("el juego en mi lista", lambda: next((j["id"] for j in c.estado["juegos"] if j["nombre"] == JUEGO), None), PLAZOS["orden"])
    c.mandar({"ElegirJuego": juego})
    c.esperar("que la cápsula se ponga sola", lambda: capsula(c).get("reparto"), PLAZOS["orden"])
    c.mandar("CompartirCapsula")
    c.esperar("que quede compartida", lambda: reparto(c).get("ofrecida"), PLAZOS["orden"])


def la_tienen(c, informe, paso, quienes):
    with informe.intento(paso, c) as d:
        d["cuantos"] = len(quienes)
        c.esperar("que la tengan", lambda: set(reparto(c).get("tienen", [])) == quienes, PLAZOS["orden"])


def correr_juego(a, papel, extra, plazo, programa):
    """Arranca juego_lan.py; el anfitrión avisa «listo» por su salida de errores antes de que se le pueda buscar."""
    p = subprocess.Popen([programa, a.juego, papel, *extra], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         encoding="utf-8", errors="replace", env=ENTORNO)
    if papel == "anfitrion":
        dicho = queue.Queue()
        threading.Thread(target=lambda: dicho.put(p.stderr.readline()), daemon=True).start()
        try:
            listo = dicho.get(timeout=plazo)
        except queue.Empty:
            listo = ""
        if "listo" not in listo:
            try:
                p.wait(2)  # si se cayó, que alcance a decir por qué
            except subprocess.TimeoutExpired:
                p.kill()
            raise Fallo(f"el juego de prueba no arrancó: {(listo + p.communicate()[1])[-900:]}")
    return p


def resultado_del_juego(consola, p, plazo):
    """Espera al juego sin dejar de atender a Burbuja, que si no se le llena la salida."""
    try:
        consola.esperar("que termine el juego de prueba", lambda: p.poll() is not None or None, plazo)
        salida, errores = p.communicate(timeout=10)
        return json.loads(salida)
    except ValueError:
        raise Fallo(f"el juego de prueba no dio un informe (código {p.returncode}): {errores[-500:]}") from None
    finally:
        if p.poll() is None:
            p.kill()


def cerrar_juego(c, p):
    p.stdin.close()
    p.stdin = None
    return resultado_del_juego(c, p, PLAZOS["orden"])


def gente(consola):
    return [{k: m.get(k) for k in ("nombre", "camino", "ms", "con_tarjeta")} for m in consola.sala().get("gente", [])]


def para_servir(a, c):
    return ["--hasta-cerrar", "--segundos", str(a.segundos_juego), "--ip", c.sala()["mi_ip"]]


def se_ven(c, informe, paso, abiertas, motivos):
    def esas():
        return {(p["puerto"], p["udp"]) for p in c.sala()["escudo"]["puertas"] if p["abierta"] is abiertas and p["motivo"] in motivos}
    try:
        c.esperar("que el Escudo vea al programa", lambda: PUERTOS <= esas(), PLAZOS["orden"])
        informe.paso(paso, True)
    except Fallo as e:
        informe.paso(paso, False, {"porque": str(e), "puertas": c.sala()["escudo"]["puertas"]})


def revisar_el_escudo(a, c, informe):
    """Todavía sin juego propuesto ni cápsula: lo que decide solo."""
    for programa, paso, abiertas, motivo in (
            (sys.executable, "el Escudo no enseña una herramienta de trabajo", False, "Trabajo"),
            (con_nombre_de_juego(a), "el Escudo enseña el juego sin que nadie se lo pida", True, "Programa")):
        juego = correr_juego(a, "anfitrion", para_servir(a, c), PLAZOS["orden"] * c.plazo, programa)
        se_ven(c, informe, paso, abiertas, (motivo,))
        cerrar_juego(c, juego)


def servir_partida(a, c, informe, ids, vez=""):
    """Tiene la partida abierta hasta que todos los de `ids` digan que terminaron."""
    juego = correr_juego(a, "anfitrion", para_servir(a, c), PLAZOS["orden"] * c.plazo, con_nombre_de_juego(a))
    try:
        se_ven(c, informe, "el Escudo enseña el juego de la sala" + vez, True, ("Sala",))
        with informe.intento("los invitados terminan" + vez, c):
            c.esperar("que los invitados terminen", lambda: ids <= dicen(c, "terminado"), PLAZOS["juego"],
                      cada=(5, lambda: c.enviar({"Decir": "empieza"})))
        # Antes de cerrar: quien dijo «Ahora no» la acepta al acabar esta partida.
        la_tienen(c, informe, "tienen la cápsula los que la aceptaron" + vez, ids - dicen(c, "ahora no"))
        r = cerrar_juego(c, juego)
    finally:
        if juego.poll() is None:
            juego.kill()
    informe.paso("el juego de prueba recibe a los invitados" + vez,
                 r.get("preguntas", 0) > 0 and r.get("conexiones", 0) >= len(ids) and r.get("ecos", 0) > 0, r)


def anfitrion(a, c, informe):
    c.nacer(a.nombre or "Anfitrion")
    informe.paso("encender y tener internet", True)
    c.mandar("AbrirSala")
    c.esperar("que abra la sala", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
    fase = c.sala()["fase"]
    if not informe.paso("abrir la sala con tarjeta de red", fase == "Abierta", {"fase": fase, "problema": c.estado.get("problema")}):
        raise Fallo("sin tarjeta no hay nada que probar")
    enlace = c.esperar("el enlace de la sala", lambda: c.sala().get("enlace"), PLAZOS["orden"])
    provisional = Path(a.enlace + ".parte")
    provisional.write_text(enlace, encoding="utf-8")
    provisional.replace(a.enlace)

    try:
        c.esperar("a los invitados", lambda: sum(m.get("con_tarjeta") is True for m in c.sala().get("gente", [])) >= a.invitados,
                  PLAZOS["invitados"])
    except Fallo as e:
        informe.paso("entran todos los invitados", False, {"porque": str(e), "gente": gente(c)})
        if not c.sala().get("gente"):
            raise
    else:
        informe.paso("entran todos los invitados", len(c.sala()["gente"]) == a.invitados, gente(c))
    # El enlace viajó por un artefacto que otros podrían bajar: ya entraron los que iban a entrar, así que deja de servir.
    c.mandar("RenovarEnlace")
    cuantos = len(c.sala()["gente"])
    oyeron = c.mandar("ProbarRed").get("Oyeron", [])
    informe.paso("el saludo de la red llega a todos", len(oyeron) == cuantos, {"oyeron": len(oyeron), "de": cuantos})
    revisar_el_escudo(a, c, informe)
    with informe.intento("proponer el juego y compartir su cápsula", c):
        agregar_juego(a, c)
        instalar_capsula(a, c)
        compartir_la_capsula(c)
    ids = {m.get("id") for m in c.sala()["gente"]}
    servir_partida(a, c, informe, ids)
    por_turnos(a, c, informe)
    la_tienen(c, informe, "al final la cápsula la tienen todos", ids)

    amigos = lambda: {x["id"] for x in c.estado.get("amigos", [])}
    ids &= {m.get("id") for m in c.sala()["gente"]}

    def aceptar():
        for x in c.estado.get("solicitudes", []):
            if x["de"] in ids:
                c.enviar({"ContestarSolicitud": {"de": x["de"], "acepta": True}})

    try:
        c.esperar("las solicitudes de amistad", lambda: ids <= amigos(), PLAZOS["amigos"], cada=(2, aceptar))
        c.esperar("que se vean amigos", lambda: ids <= dicen(c, "amigos"), PLAZOS["amigos"])
    except Fallo as e:
        informe.paso("los invitados me agregan por mi número", False, str(e))
        c.mandar("Salir")
        return
    if not informe.paso("los invitados me agregan por mi número", len(ids) == a.invitados, {"amigos": len(ids)}):
        c.mandar("Salir")
        return
    volver_del_corte(a, c, informe, ids)


def por_turnos(a, c, informe):
    """Cada invitado aloja una vez, y los demás entran con esa persona: también quien abrió la burbuja."""
    yo, sala = c.estado["yo"]["id"], c.sala()
    ips = {m["id"]: m["ip"] for m in sala["gente"]} | {yo: sala["mi_ip"]}
    # Todos ven las mismas direcciones: con eso acuerdan el orden.
    for quien in sorted(ips.keys() - {sala["anfitrion"]}, key=ips.get):
        dentro = "ya entré con " + ips[quien]
        if quien == yo:
            alojar(a, c, informe, yo, lambda: ips.keys() - {yo} <= dicen(c, dentro))
        else:
            nombre = c.miembro(quien)["nombre"]
            entrar_con(a, c, informe, quien)
            with informe.intento(f"{nombre} cierra su juego y ya no aloja", c):
                c.esperar("que deje de alojar", lambda: quien_aloja(c) != quien, PLAZOS["juego"], cada=(3, lambda: c.enviar({"Decir": dentro})))
    with informe.intento("al terminar puede alojar cualquiera", c):
        c.esperar("poder alojar", lambda: c.sala().get("puedo_alojar"), PLAZOS["orden"])


def alojar(a, c, informe, yo, entraron):
    """La partida es mía hasta que los demás ya entraron: entonces el juego se cierra."""
    cierra = junto_al_juego(a, "cerrar")
    cierra.unlink(missing_ok=True)
    with informe.intento("alojar la partida", c) as d:
        c.esperar("poder alojar", lambda: c.sala().get("puedo_alojar") and not abierto(c), PLAZOS["juego"])
        desde = time.monotonic()
        c.mandar("Alojar")
        c.esperar("que mi juego conteste", lambda: se_puede_entrar(c, yo), PLAZOS["toque"])
        d["segundos"] = round(time.monotonic() - desde, 1)
        c.esperar("que entren los demás", entraron, PLAZOS["juego"])
    cierra.touch()
    with informe.intento("al cerrar mi juego ya no alojo", c):
        c.esperar("dejar de alojar", lambda: quien_aloja(c) != yo, PLAZOS["orden"])


def volver_del_corte(a, c, informe, ids):
    c.mandar({"Decir": "corte"})
    hasta = time.monotonic() + 2 * c.plazo
    while time.monotonic() < hasta:
        c.atender(hasta)
    c.cortar()
    # Que alcancen a notarlo antes de que vuelva.
    time.sleep(PLAZOS["corte"] / 2 * c.plazo)
    c.encender()
    c.nacer()
    c.mandar("AbrirSala")
    c.esperar("que abra la sala otra vez", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
    informe.paso("abrir otra vez después de un corte", c.sala()["fase"] == "Abierta" and not c.estado.get("restos"),
                 {"fase": c.sala()["fase"], "restos": c.estado.get("restos"), "problema": c.estado.get("problema")})
    with informe.intento("compartir la cápsula antes de que entre alguien", c):
        compartir_la_capsula(c)

    def dejar_pasar():
        for x in c.sala().get("tocando", []):
            if x["de"] in ids:
                c.enviar({"ContestarToque": {"de": x["de"], "pasa": True}})

    try:
        c.esperar("que vuelvan los invitados", lambda: ids <= {m["id"] for m in c.sala().get("gente", []) if m.get("con_tarjeta")},
                  PLAZOS["volver"], cada=(1, dejar_pasar))
        informe.paso("vuelven todos los invitados", True, gente(c))
    except Fallo as e:
        informe.paso("vuelven todos los invitados", False, {"porque": str(e), "gente": gente(c)})
    servir_partida(a, c, informe, ids, " otra vez")
    ocultos = dicen(c, "oculto")
    if ocultos:
        # Los otros caminos llevarían su IP.
        vistos = [c.caminos[x] for x in ocultos]
        informe.paso("a quien oculta su IP solo se llega por el puente", all(set(v) <= {"Buscando", "Puente", "Perdido"} for v in vistos), vistos)
    c.mandar("Salir")


def invitado(a, c, informe):
    c.nacer(a.nombre or "Invitado")
    informe.paso("encender y tener internet", True)
    enlace = Path(a.enlace).read_text(encoding="utf-8").strip()[:2000]
    c.mandar({"AbrirEnlace": enlace})
    c.esperar("que me dejen entrar", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
    fase = c.sala()["fase"]
    informe.paso("entrar a la sala con tarjeta de red", fase == "Abierta", {"fase": fase, "problema": c.estado.get("problema")})
    jefe = c.sala().get("anfitrion")
    try:
        c.oir("la señal del anfitrión", jefe, "empieza", PLAZOS["invitados"])
        if fase == "Abierta":
            agregar_juego(a, c)
            me_la_comparten(c, informe)
            if a.ahora_no:
                decir_ahora_no(c, informe)
            else:
                aceptar_la_capsula(c, informe)
                entrar_con(a, c, informe, jefe)
            jugar(a, c, informe)
    finally:
        # Aunque algo saliera mal, el anfitrión no tiene que quedarse esperando.
        insistir(c, "terminado")
    if fase == "Abierta":
        if a.ahora_no:
            c.esperar("que acabe la partida del anfitrión", lambda: quien_aloja(c) != jefe, PLAZOS["juego"])
            aceptar_la_capsula(c, informe, " después de decirle que no")
        por_turnos(a, c, informe)
    volver_a_entrar(a, c, informe, jefe)


def me_la_comparten(c, informe, vez=""):
    """Sin la cápsula, Burbuja avisa que falta. La que comparte el anfitrión llega como una invitación."""
    with informe.intento("me comparten la cápsula que me falta" + vez, c):
        c.esperar("que avise que falta la cápsula", lambda: capsula(c).get("entrada") == "FaltaCapsula", PLAZOS["orden"])
        c.esperar("la que comparte el anfitrión", lambda: oferta(c).get("id") == ID_CAPSULA, PLAZOS["orden"])


def decir_ahora_no(c, informe):
    with informe.intento("decirle «Ahora no» a la cápsula", c):
        c.mandar("RechazarOferta")
        c.esperar("que quede a la mano, sin preguntar", lambda: oferta(c).get("apartada"), PLAZOS["orden"])
        insistir(c, "ahora no")


def aceptar_la_capsula(c, informe, vez=""):
    """Verla no la instala. Con ella, el juego se abre ya en la partida."""
    tengo = lambda: ID_CAPSULA in {x["id"] for x in c.estado["capsulas"]}
    with informe.intento("instalar la cápsula que me comparten" + vez, c) as d:
        vista = c.mandar("MirarOferta")["Capsula"]
        d["bien"] = vista["capsula"]["nombre"] == JUEGO and not vista["ya_la_tengo"] and not tengo()
        c.mandar("InstalarOferta")
        c.esperar("entrar directo", lambda: tengo() and capsula(c).get("entrada") == "Directa", PLAZOS["orden"])


def entrar_con(a, c, informe, quien):
    """Abrir el juego lo deja en la partida de quien la aloja. Mientras, nadie más la puede alojar."""
    persona, archivo, visto = c.miembro(quien), junto_al_juego(a, "entro.json"), []
    archivo.unlink(missing_ok=True)

    def entro():
        if abierto(c):
            visto.append(True)
        return json.loads(archivo.read_text(encoding="utf-8")) if archivo.exists() else None

    with informe.intento(f"entrar a la partida de {persona['nombre']} de un toque", c) as d:
        c.esperar("que ya se pueda entrar", lambda: se_puede_entrar(c, quien) and not abierto(c), PLAZOS["juego"])
        d["si_toco_alojar"] = c.pedir("Alojar").get("Err")
        desde = time.monotonic()
        c.mandar("Jugar")
        r = c.esperar("que el juego entre a la partida", entro, PLAZOS["toque"])
        d.update(segundos=round(time.monotonic() - desde, 1), **r)
        c.esperar("ver el juego abierto", lambda: bool(visto) or abierto(c), PLAZOS["orden"])
        c.esperar("que el juego se cierre", lambda: not abierto(c), PLAZOS["orden"])
        con_esa_persona = r["directo"].get("de") == persona["ip"]
        d["bien"] = r["bien"] and con_esa_persona and d["si_toco_alojar"] == {"codigo": "YaAlojan", "dato": persona["nombre"]}


def insistir(c, texto):
    for _ in range(3):
        c.enviar({"Decir": texto})
        hasta = time.monotonic() + 1.5 * c.plazo
        while time.monotonic() < hasta:
            c.atender(hasta)


def volver_a_entrar(a, c, informe, jefe):
    amigo = lambda: next((x for x in c.estado.get("amigos", []) if x["id"] == jefe), None)
    numero = c.esperar("su número", lambda: (c.miembro(jefe) or {}).get("numero"), PLAZOS["orden"])
    desde = time.monotonic()
    c.mandar({"AbrirEnlace": numero})
    try:
        c.esperar("que me acepte", amigo, PLAZOS["amigos"])
    except Fallo as e:
        informe.paso("agregar al anfitrión por su número", False, {"porque": str(e), "enviadas": [x.get("paso") for x in c.estado.get("enviadas", [])]})
        c.mandar("Salir")
        return
    informe.paso("agregar al anfitrión por su número", True, {"segundos": round(time.monotonic() - desde, 1)})
    insistir(c, "amigos")

    c.oir("el aviso del corte", jefe, "corte", PLAZOS["juego"])
    notar_el_corte(a, c, informe, jefe)
    if a.ocultar_ip:
        c.mandar({"Ajustar": {**c.estado["ajustes"], "ocultar_ip": True}})
    # Sin ella, le tiene que llegar otra vez al entrar.
    c.pedir({"QuitarCapsula": ID_CAPSULA})

    c.esperar("que el anfitrión vuelva a abrir", lambda: "Anfitrion" in ((amigo() or {}).get("presencia") or {}), PLAZOS["volver"])
    c.dichos.clear()
    c.caminos.clear()
    c.mandar({"Entrar": jefe})
    c.esperar("que me deje entrar otra vez", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
    informe.paso("entrar otra vez, ahora como amigo", c.sala()["fase"] == "Abierta", {"fase": c.sala()["fase"], "gente": gente(c)})
    c.esperar("que esté la tarjeta del anfitrión", lambda: (c.miembro(jefe) or {}).get("con_tarjeta"), PLAZOS["orden"])
    oyeron = c.mandar("ProbarRed").get("Oyeron", [])
    informe.paso("la red de la burbuja nueva funciona", jefe in oyeron, {"oyeron": len(oyeron)})
    me_la_comparten(c, informe, " al entrar")
    aceptar_la_capsula(c, informe, " al entrar")
    try:
        c.oir("la señal del anfitrión", jefe, "empieza", PLAZOS["volver"])
        jugar(a, c, informe, " otra vez")
        if a.ocultar_ip:
            vistos = list(c.caminos.values())
            por_puente = (c.miembro(jefe) or {}).get("camino") == "Puente" and all("Directo" not in v for v in vistos)
            informe.paso("con mi IP oculta todo va por el puente", c.sala().get("ocultando_ip") is True and por_puente,
                         {"ocultando_ip": c.sala().get("ocultando_ip"), "caminos": vistos})
            insistir(c, "oculto")
    finally:
        insistir(c, "terminado")
    c.esperar("que el anfitrión cierre", lambda: not c.sala(), PLAZOS["juego"])
    informe.paso("se nota que el anfitrión cerró", (c.estado.get("problema") or {}).get("codigo") == "SalaCerrada", c.estado.get("problema"))


def notar_el_corte(a, c, informe, jefe):
    """Cuándo se ve perdido al anfitrión, y cuándo da su enlace por muerto la red: hasta entonces puede volver solo."""
    # El anfitrión se mata 2 s después de avisar.
    corte, reloj = time.monotonic() + 2 * c.plazo, time.time() + 2 * c.plazo

    def se_ve():
        return not c.sala() or (c.sala().get("fase") == "Reconectando" and (c.miembro(jefe) or {}).get("camino") == "Perdido")

    paso = "se nota que el anfitrión se cayó"
    try:
        c.esperar("notar el corte", se_ve, PLAZOS["corte"])
        tardo = round(time.monotonic() - corte, 1)
        informe.paso(paso, tardo <= SE_NOTA, {"segundos": tardo, "fase": c.sala().get("fase")})
    except Fallo as e:
        informe.paso(paso, False, str(e))
    c.esperar("que la burbuja de antes se dé por cerrada", lambda: not c.sala(), PLAZOS["volver"])
    tardo, problema = round(time.monotonic() - corte, 1), c.estado.get("problema") or {}
    informe.paso("la burbuja de antes se da por cerrada", problema.get("codigo") == "SalaCerrada",
                 {"segundos": tardo, "enlace_cortado_a_los": cuando_se_corto(a, jefe, reloj), **problema})


def cuando_se_corto(a, jefe, reloj):
    """Los segundos que tardó la red en cortar el enlace. Solo lo cuenta el registro, con la hora en punto de segundo."""
    try:
        lineas = Path(a.datos, "registro.txt").read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return None
    for linea in lineas:
        if f"se cortó el enlace con {jefe[:8]}" in linea:
            try:
                hora = calendar.timegm(time.strptime(linea[:19], "%Y-%m-%d %H:%M:%S"))
            except ValueError:
                continue
            if hora >= reloj - 1:
                return round(hora - reloj)
    return None


def jugar(a, c, informe, vez=""):
    def al_anfitrion():
        return next((m for m in c.sala().get("gente", []) if m.get("anfitrion")), None)

    try:
        c.esperar("el camino al anfitrión", lambda: (al_anfitrion() or {}).get("camino") not in (None, "Buscando"), PLAZOS["camino"])
    except Fallo:
        pass  # Se ve en el paso de abajo.
    jefe = al_anfitrion() or {}
    informe.paso("hay camino al anfitrión" + vez, jefe.get("camino") in ("Directo", "Puente", "Anfitrion"),
                 {"camino": jefe.get("camino"), "ms": jefe.get("ms")})
    mia, suya = c.sala().get("mi_ip"), jefe.get("ip")
    if not mia or not suya:
        raise Fallo("el estado no dice mi dirección o la del anfitrión")
    megas = "4" if jefe.get("camino") == "Directo" else "0.5"  # el puente público pasa unos 45 KB por segundo
    juego = correr_juego(a, "invitado", ["--red", mia.rsplit(".", 1)[0], "--ip", mia, "--anfitrion", suya, "--megas", megas], 0, con_nombre_de_juego(a))
    r = resultado_del_juego(c, juego, PLAZOS["juego"])
    informe.paso("jugar por la burbuja" + vez, r.get("bien") is True, r)
    # Lo que ve la Burbuja y lo que midió el juego, con paquetes de 100 y de 1372 bytes.
    ecos = {k: {n: r.get(k, {}).get(n) for n in ("mediana_ms", "p99_ms", "perdida")} for k in ("eco_chico", "eco_grande")}
    informe.paso("medir el camino" + vez, all(e["mediana_ms"] is not None for e in ecos.values()),
                 {"camino": c.caminos[jefe.get("id")], "ms": (al_anfitrion() or {}).get("ms"), **ecos, "gente": gente(c)})


def juntar(archivos, esperados, salida):
    informes, males = {}, []
    for a in map(Path, archivos):
        nombre = a.stem.removeprefix("informe-")
        try:
            if a.stat().st_size > INFORME_MAXIMO:
                raise ValueError("demasiado grande")
            d = json.loads(a.read_text(encoding="utf-8"))
            pasos = [{"paso": str(p["paso"])[:200], "bien": p["bien"] is True, "detalle": p.get("detalle")} for p in d["pasos"]]
            informes[nombre] = {"bien": d["bien"] is True and bool(pasos) and all(p["bien"] for p in pasos), "pasos": pasos}
        except (OSError, ValueError, KeyError, TypeError) as e:
            males.append(f"{a.name}: informe ilegible ({type(e).__name__})")
    males += [f"{n}: no dejó informe" for n in esperados if n not in informes]
    bien = bool(informes) and not males and all(i["bien"] for i in informes.values())
    lineas = ["## Red de verdad: " + ("todo bien" if bien else "hubo fallos"), ""]
    for nombre, i in sorted(informes.items()):
        lineas.append(f"- **{nombre}**: {'bien' if i['bien'] else 'FALLO'} ({sum(p['bien'] for p in i['pasos'])}/{len(i['pasos'])} pasos)")
        lineas += [f"  - camino al anfitrión: {json.dumps(p['detalle'], ensure_ascii=False)[:900]}" for p in i["pasos"] if p["paso"].startswith("medir el camino")]
        lineas += [f"  - FALLO {p['paso']}: {json.dumps(p['detalle'], ensure_ascii=False)[:300]}" for p in i["pasos"] if not p["bien"]]
    lineas += [f"- {m}" for m in males]
    texto = limpiar("\n".join(lineas))
    print(texto)
    if resumen := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(resumen, "a", encoding="utf-8") as f:
            f.write(texto + "\n")
    if salida:
        todo = limpiar({"bien": bien, "maquinas": informes, "faltan": males})
        Path(salida).write_text(json.dumps(todo, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0 if bien else 1


def main():
    for flujo in (sys.stdout, sys.stderr):
        flujo.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    papeles = p.add_subparsers(dest="papel", required=True)
    for papel in ("anfitrion", "invitado"):
        s = papeles.add_parser(papel)
        s.add_argument("--programa", required=True, help="el ejecutable de Burbuja")
        s.add_argument("--datos", required=True)
        s.add_argument("--enlace", required=True, help="archivo donde va (o está) el enlace de la sala")
        s.add_argument("--informe", required=True)
        s.add_argument("--nombre")
        s.add_argument("--juego", default=str(Path(__file__).with_name("juego_lan.py")))
        s.add_argument("--plazo", type=float, default=1.0, help="multiplica todos los límites de tiempo")
    papeles.choices["invitado"].add_argument("--ocultar-ip", action="store_true", help="la segunda vez entra con la conexión en Oculta")
    papeles.choices["invitado"].add_argument("--ahora-no", action="store_true", help="a la cápsula que le comparten le dice primero que no")
    papeles.choices["anfitrion"].add_argument("--invitados", type=int, default=2)
    papeles.choices["anfitrion"].add_argument("--segundos-juego", type=int, default=240)
    s = papeles.add_parser("juntar")
    s.add_argument("archivos", nargs="*")
    s.add_argument("--esperados", nargs="*", default=[])
    s.add_argument("--salida")
    a = p.parse_args()
    if a.papel == "juntar":
        return juntar(a.archivos, a.esperados, a.salida)

    informe = Informe(a.nombre or a.papel)
    consola = None
    try:
        consola = Consola(a.programa, a.datos, a.plazo)
        (anfitrion if a.papel == "anfitrion" else invitado)(a, consola, informe)
    except (Fallo, OSError, KeyError, TypeError, AttributeError) as e:
        # Los tres últimos: el estado de Burbuja no tenía la forma que se esperaba.
        informe.paso("terminar la prueba", False, str(e) if isinstance(e, Fallo) else f"{type(e).__name__}: {e}")
    finally:
        if consola:
            informe.paso("salir y cerrarse sola", consola.cerrar())
            if any(not x["bien"] for x in informe.pasos):
                try:
                    registro = Path(a.datos, "registro.txt").read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    registro = ["sin registro.txt"]
                for linea in [q for q in consola.quejas if q][-15:] + registro[-40:]:
                    print(f"  burbuja: {limpiar(linea)[:300]}", flush=True)
    return 0 if informe.guardar(a.informe) else 1


if __name__ == "__main__":
    sys.exit(main())
