"""Una Burbuja publicable se entera de otra más nueva, se toca «Actualizar» y la nueva toma su lugar. Y lo que no debe pasar."""
import hashlib, json, os, re, shutil, subprocess, threading, time, winreg
from contextlib import contextmanager
from pathlib import Path

from ventana_comun import anotar, esperar, juzgar

from windows.app import App, abrir, abrir_sala, casa, cerrar, ejecutar, en_mas_ajustes, nacer, no_se_cierra, sobran
from windows.avisos import atender, contestar, pregunta_en
from windows.manos import clic as clic_en
from windows.maquina import DE_SALA, DEL_JUEGO, JUEGO, LLAVE, cerrar_juego, descargar, explorador, firewall_del_juego
from windows.ojos import boton_de_la_barra, foto, mundo, ojos, quieta
from windows.puesto import DATOS, DESCARGADA, HKCU, HKLM, INSTALADA, MENU, en_aplicaciones, en_irse, lo_suyo, olvidar_reglas, registro
from windows.puntos_hojas import cifras
from windows.sistema import RAIZ, NoEsta, Proceso, T, Ventana, abrir_sin_permisos, burbujas, clave, correr, principal, procesos, ps, tapar, u32, ventanas

BAJADAS = DATOS / "version-nueva"
NAVEGADORES = {"msedge.exe", "chrome.exe", "firefox.exe", "iexplore.exe"}
# Salió con un error que ya no se puede corregir en ella: quien llega a ella con un clic se queda con la copia vieja del menú Inicio, y
# ella lo pregunta. Cuando la última publicada es esta, eso se anota y no se juzga.
CON_ERROR = "0.1.1"
AMIGO = "Beto"


def huella(ruta):
    return hashlib.sha256(ruta.read_bytes()).hexdigest() if ruta.is_file() else None


class Dos:
    """La vieja y la nueva, como las deja pruebas/dos_versiones.py, y el GitHub que las sirve."""

    def preparar(self, carpeta, github):
        self.carpeta, self.github, self.programa = carpeta, github, carpeta / "vieja" / "Burbuja-LAN.exe"
        release = json.loads((carpeta / "nueva" / "release.json").read_text(encoding="utf-8"))
        self.nueva, self.de_la_nueva = release["version"], next(a["sha256"] for a in release["archivos"] if a["sistema"] == "windows")
        self.vieja, self.de_la_vieja = correr([self.programa, "--version"])[1].split()[-1], huella(self.programa)


dos = Dos()


# --- Lo que se repite ---

def apuntar_registro():
    if texto := registro():
        with open(mundo.salida / "registro-de-burbuja.txt", "a", encoding="utf-8") as g:
            g.write(f"--- {mundo.momento}\n{tapar(texto)}\n")


def abrirla(desde):
    """Con Win+R, que la abre con los permisos del Explorador. Con el de una casa no sale: se abre sin permisos y ya."""
    if explorador().elevado():
        return abrir(desde)
    return abrir(desde, como=lambda: abrir_sin_permisos(INSTALADA if desde == MENU else desde))


def de_cero(sirve="nueva", dano="", segundos=8, programa=None, menu=True):
    """Una PC donde Burbuja nunca ha estado y alguien que baja la vieja, pone su nombre y la deja en el menú Inicio, o no. En
    `mundo.en_casa` queda cuándo entró."""
    for _, p in burbujas():
        p.matar()
    for c in (DATOS, INSTALADA.parent):
        esperar(lambda: shutil.rmtree(c, ignore_errors=True) or not c.exists(), 15, 0.5)
    MENU.unlink(missing_ok=True)
    for c in (r"Classes\burbuja", r"Microsoft\Windows\CurrentVersion\Uninstall\Burbuja LAN"):
        correr(["reg", "delete", rf"HKCU\Software\{c}", "/f"])
    olvidar_reglas()
    dos.github.servir(dos.carpeta / sirve, dano, segundos)
    descargar(programa or dos.programa, DESCARGADA)
    a = abrirla(DESCARGADA)
    a.nodos("nacer_pregunta", "textbox", 30)
    a.toca([n for n in a.mirar().nodos if n.papel == "radio"][7].nombre, "radio")
    a.toca("nacer_pregunta", "textbox")
    nacer(a, menu=menu)
    mundo.en_casa = time.perf_counter()
    if menu and not esperar(lambda: huella(INSTALADA) == huella(DESCARGADA) and MENU.exists(), 15):
        raise NoEsta("no quedó en el menú Inicio")
    return a


def otra_vez(desde=MENU):
    """La cierra y la abre como quien la busca en el menú Inicio, o en otro lado."""
    if mundo.app:
        cerrar(mundo.app)
        mundo.app = None
    a = abrirla(desde)
    a.nodos("abrir_burbuja", plazo=30)
    mundo.en_casa = time.perf_counter()
    return a


def guardado(tema):
    return json.loads((DATOS / f"{tema}.json").read_text(encoding="utf-8"))["datos"]


def guardar(tema, datos):
    (DATOS / f"{tema}.json").write_text(json.dumps({"version": 1, "datos": datos}), encoding="utf-8")


def al_otro_dia():
    """La cierra, y es como si ya fuera otro día: vuelve a preguntar, y se le olvida que le dijeron que ahora no."""
    if mundo.app:
        cerrar(mundo.app)
        mundo.app = None
    visto = BAJADAS / "visto.json"
    v = json.loads(visto.read_text(encoding="utf-8"))
    visto.write_text(json.dumps(v | {"pregunto": v["pregunto"] - 90_000, "despues": None}), encoding="utf-8")


def ofrece(a):
    return bool(a.mirar().busca("actualizar", "button"))


def avisa(a, plazo=40):
    """A los cuántos segundos de estar en la casa sale el aviso, o nada."""
    if esperar(lambda: ofrece(a), mundo.en_casa + plazo - time.perf_counter(), 0.2):
        return round(time.perf_counter() - mundo.en_casa, 1)


def calla(a, segundos):
    """Que en ese rato no avise."""
    return not esperar(lambda: ofrece(a), segundos, 0.3)


def retrato(a):
    """Quién soy, mis amigos y cómo tengo mis ajustes, leído de la ventana y del disco."""
    amigo = any(AMIGO in n.nombre for n in a.mirar().nodos)
    a.abre("casa_tu", "casa_tu")
    m = a.mirar()
    ve = {"su amigo a la vista": amigo, "nombre": [n.valor for n in m.dentro if n.papel == "textbox"],
          "elegido": [i for i, n in enumerate(x for x in m.dentro if x.papel == "radio") if n.elegido], "encendido": [n.nombre for n in m.dentro if n.papel == "switch" and n.encendido]}
    a.escapa()
    a.abre("agregar", "agregar_titulo")
    ve["número"] = esperar(lambda: cifras(a.mirar()), 10)
    a.escapa()
    return ve | {"guardado": guardado("perfil") | guardado("ajustes") | {"amigos": [(x["id"], x["nombre"]) for x in guardado("amigos")]}}


def dice_su_version(a, version, nombre):
    """«Tú», hasta abajo, con su foto."""
    a.abre("casa_tu", "casa_tu")
    try:
        a.hallar("version", "texto", 5, v=version)
        return True
    except NoEsta:
        return False
    finally:
        time.sleep(0.5)
        foto(nombre, a)
        a.escapa()


@contextmanager
def permiso_como_en_casa():
    """Esta máquina da los permisos de administrador sin preguntar. Mientras tanto pregunta, como un Windows recién instalado, pero
    sin oscurecer la pantalla: así sale en las fotos."""
    casa = {"ConsentPromptBehaviorAdmin": 5, "ConsentPromptBehaviorUser": 3, "PromptOnSecureDesktop": 0}
    with winreg.OpenKey(HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", 0, winreg.KEY_READ | winreg.KEY_WRITE) as k:
        antes = {n: winreg.QueryValueEx(k, n)[0] for n in casa}
        print("  permisos de administrador, antes:", antes)
        poner = lambda valores: [winreg.SetValueEx(k, n, 0, winreg.REG_DWORD, v) for n, v in valores.items()]
        poner(casa)
        try:
            yield
        finally:
            poner(antes)


def pide_permiso(menos=()):
    """Si Windows pregunta por permisos de administrador, o si ya hay un ayudante con ellos."""
    return any(n.lower() == "consent.exe" for _, n in procesos()) or any(p.pid not in menos for _, p in burbujas("ayudante"))


def pasar(a, boton="actualizar", rato=8, ya="abrir_burbuja"):
    """Toca «Actualizar», o «Cerrar y pasar», espera a que la nueva esté lista, que es cuando ya se puede tocar `ya`, y se le queda viendo un
    rato, por si pregunta algo. Devuelve su ventana y lo que se vio desde el clic."""
    if mundo.vigia.pregunta:
        atender()
    ajenas, firewall, vio, retratada = len(mundo.vigia.nuevas), len(mundo.firewall), [], False
    ayudantes = {p.pid for _, p in burbujas("ayudante")}
    r = {"boton": boton, "vio": vio, "era": a.p.elevado(), "preguntas": [], "permiso": False, "firewall": False, "Burbuja": []}

    def mira():
        contestar(r["preguntas"])
        r["permiso"] |= pide_permiso(ayudantes)
        r["firewall"] |= bool(mundo.vigia.pregunta) or len(mundo.firewall) > firewall

    with permiso_como_en_casa():
        a.toca(boton, "button")
        t0, v, se_ve = a.apreto, None, time.perf_counter()
        while not v and time.perf_counter() - t0 < 150:
            if u32.IsWindowVisible(a.hwnd):
                se_ve = time.perf_counter()
                m = a.mirar()
                dice = [x for x in (m.titulo, *m.avisos) if x]
                if dice and (not vio or vio[-1][1] != dice):
                    vio.append((round(se_ve - t0, 1), dice))
                if not retratada and re.search(r"\b[3-8]\d ?%", " ".join(dice)):
                    retratada = bool(foto("bajando", a))
                if any(x in T["no_se_actualizo"] for x in dice):
                    break
            mira()
            v = principal(menos={a.p.pid})
            time.sleep(0.03)
        if not v:
            foto("no-pasa", pantalla=True)
            raise NoEsta(f"la nueva no abrió; lo que se vio: {vio}; procesos: {[(x, p.orden()) for x, p in burbujas()]}")
        b, a_la_vista = App(v), time.perf_counter()
        mundo.app = b
        b.nodos(ya, plazo=60)
        mundo.en_casa = lista = time.perf_counter()
        a.p.espera(20)
        while time.perf_counter() < lista + rato:
            mira()
            m = b.mirar()
            ofrece = [n.nombre for c in ("actualizar", "actualizar_copia", "abrir_la_pagina") for n in m.busca(c, "button")]
            r["Burbuja"] += [x for x in (m.titulo, *m.avisos, *ofrece) if x and x not in r["Burbuja"]]
            time.sleep(0.1)
    # Esta es de la vieja, y solo toca si hay una burbuja abierta.
    if boton == "actualizar":
        r["Burbuja"] += [x for _, dice in vio for x in dice if x in T["ya_esta_lista"] + T["version_nueva"]]
    return b, r | {"lista": round(lista - t0, 1), "sin ventana": round(a_la_vista - se_ve, 1), "ajenas": mundo.vigia.nuevas[ajenas:], "es": b.p.elevado()}


def vuelve_de_la_barra(b):
    """Que tenga su botón en la barra de tareas y que, guardada, regrese al tocarlo. Dice lo que falte."""
    if not esperar(boton_de_la_barra, 6, 0.5):
        return "no está"
    b.guardar()
    time.sleep(1)
    n = boton_de_la_barra()
    if not n:
        return "guardada, ya no está"
    clic_en(*n.centro)
    return "" if esperar(b.es_la_del_frente, 5) else "tocarlo no la regresa"


def juzgar_paso(punto, a, b, r, de_donde, debe=None, con_error=False, dice=None, con_permisos=False):
    """`dice`: lo único que la nueva sí tiene que decir. `con_permisos`: si todo corre como administrador, que no es lo de una casa."""
    nombre, _ = foto("la-nueva", pantalla=True)
    if r["boton"] == "actualizar":
        juzgar(punto, any(re.search(r"\d ?%", " ".join(x)) for _, x in r["vio"]), f"mientras baja se ve el porcentaje; lo que fue diciendo: {r['vio']}")
    juzgar(punto, not a.p.vive() and a.p.codigo() == 0 and huella_de(b) == (debe or dos.de_la_nueva),
           f"{de_donde}: la vieja se cierra sola (código {a.p.codigo()}) y queda abierta la nueva: del clic a lista, {r['lista']} s, y {r['sin ventana']} s sin ninguna ventana ({nombre})")
    juzgar(punto, not (r["preguntas"] or r["firewall"] or r["ajenas"]),
           f"Windows no pregunta nada, ni unos segundos después: al abrirla, {r['preguntas'] or 'nada'}; por el firewall, {'sí' if r['firewall'] else 'nada'}; otras ventanas, {r['ajenas'] or 'ninguna'}")
    suyo = explorador().elevado()
    juzgar(punto, not r["permiso"] and r["era"] is r["es"] is suyo is con_permisos,
           f"no pide permisos de administrador ({r['permiso']}); corrían con ellos: la vieja {r['era']}, la nueva {r['es']} y el Explorador {suyo}")
    if con_error:
        anotar(punto, "DATO", f"la {CON_ERROR}, que ya no se puede cambiar, pregunta: {r['Burbuja'] or 'nada'}")
    elif dice:
        juzgar(punto, r["Burbuja"] and set(r["Burbuja"]) <= set(T[dice]), f"en sus primeros segundos la nueva solo dice «{T[dice][0]}»: {r['Burbuja'] or 'nada'} ({nombre})")
    else:
        juzgar(punto, not r["Burbuja"], f"la nueva no pregunta ni avisa nada en sus primeros segundos: {r['Burbuja'] or 'nada'} ({nombre})")
    frente = b.es_la_del_frente() or str(Ventana(u32.GetForegroundWindow()))
    juzgar(punto, frente is True, f"la nueva queda al frente: {frente}")
    falta = vuelve_de_la_barra(b)
    juzgar(punto, not falta, f"tiene su botón en la barra de tareas y, guardada, regresa al tocarlo: {falta or 'sí'} ({nombre})")


def huella_de(a):
    return huella(Path(a.p.ruta()))


def recien_actualizada():
    """La nueva abierta después del clic; si ninguna sección lo ha hecho, lo hace."""
    a = mundo.app
    if a and a.vive() and huella_de(a) == dos.de_la_nueva:
        return a
    a = de_cero()
    avisa(a)
    return pasar(a)[0]


# --- 1, 2 y 3: el camino de siempre ---

def clic():
    de_cero()
    # Alguien que ya la usaba: con un amigo, y con la conexión oculta desde la 0.1.1, que no decía que puede ser más lenta. Todavía no le contesta
    # a la nueva cuando se lo dice.
    cerrar(mundo.app)
    guardar("amigos", [{"id": LLAVE(1), "nombre": AMIGO}])
    ajustes = guardado("ajustes") if (DATOS / "ajustes.json").exists() else {}
    guardar("ajustes", {k: v for k, v in ajustes.items() if k != "conoce_oculta"} | {"ocultar_ip": True})
    a = otra_vez(DESCARGADA)
    tardo = avisa(a)
    time.sleep(1)
    nombre, _ = foto("hay-una-nueva", a)
    juzgar("1", tardo and any(x in T["hay_version"] for x in a.mirar().avisos), f"sin tocar nada, a los {tardo} s de estar en la casa dice {a.mirar().avisos} ({nombre})")
    if not tardo:
        raise NoEsta(f"no avisó; el servidor vio {[(p['ruta'], p['contesto']) for p in dos.github.peticiones]}, {dos.github.tropiezos}")
    # Ajustes que no son los de siempre, para ver que pasen a la nueva.
    a.abre("casa_tu", "casa_tu")
    a.toca("noche", "radio")
    a.toca("nombre_es", "radio")
    a.escapa()
    mundo.era = retrato(a)
    a.nodos("actualizar", "button")
    time.sleep(1)
    foto("hay-una-nueva-de-noche", a)
    b, r = pasar(a)
    juzgar_paso("1", a, b, r, "abierta desde Descargas", dice="vas_oculta", con_permisos=True)


def juzgar_copia(punto="2"):
    puesta = esperar(lambda: huella(INSTALADA) == dos.de_la_nueva, 20)
    de_mas = lambda: sorted({x.name for x in INSTALADA.parent.iterdir()} - {INSTALADA.name})
    # La anterior no se deja borrar mientras algo de la vieja siga abierto: se intenta otra vez a los 20 segundos de abrir.
    habia = de_mas()
    esperar(lambda: not de_mas(), max(10, mundo.en_casa + 45 - time.perf_counter()))
    juzgar(punto, puesta and not de_mas(), f"la copia del menú Inicio es, byte por byte, la nueva: {bool(puesta)}; en su carpeta sobraba {habia or 'nada'} y se queda {de_mas() or 'nada'}")


def queda():
    b = recien_actualizada()
    juzgar_copia()
    abiertas = burbujas()
    juzgar("2", len(abiertas) == 1, f"procesos de Burbuja: {[x for x, _ in abiertas]}")
    e = en_aplicaciones()
    kb = -(-INSTALADA.stat().st_size // 1024)
    juzgar("2", e.get("DisplayVersion") == dos.nueva and e.get("EstimatedSize") == kb, f"Aplicaciones instaladas dice la versión {e.get('DisplayVersion')}, de {e.get('EstimatedSize')} KB")
    juzgar("2", dice_su_version(b, dos.nueva, "tu-en-la-nueva"), f"«{T['casa_tu'][0]}» dice la versión {dos.nueva}")
    if era := getattr(mundo, "era", None):
        es = retrato(b)
        otros = [k for k in era if k != "guardado" and era[k] != es[k]] + [k for k, v in era["guardado"].items() if es["guardado"].get(k) != v]
        juzgar("2", era["número"] and not otros, f"el nombre, la figura, el número, los ajustes y su amigo son los mismos; cambió: {otros or 'nada'}")
        juzgar("2", era["su amigo a la vista"] and era["guardado"]["ocultar_ip"], "el amigo estaba a la vista y la conexión seguía oculta desde antes")
    falla = la_asoma(b, MENU)
    juzgar("2", not falla, f"recién actualizada y guardada en la barra, abrirla otra vez desde el menú Inicio la asoma: {falla or 'sí'}")
    bajada = BAJADAS / dos.nueva
    corria = b.p.ruta()
    b = otra_vez()
    p = b.tardo["preguntas de Windows"]
    juzgar("2", b.p.ruta().lower() == str(INSTALADA).lower() and huella_de(b) == dos.de_la_nueva and not p,
           f"el acceso del menú Inicio abre la nueva, ya la instalada (la de antes corría desde {corria.replace(str(DATOS), 'sus datos')}); Windows preguntó: {p or 'nada'}")
    se_fue = esperar(lambda: not bajada.exists(), 40)
    juzgar("2", se_fue and calla(b, 5), f"lo que se bajó se borra solo a los {time.perf_counter() - mundo.en_casa:.0f} s; quedan {sorted(x.name for x in BAJADAS.iterdir())}")
    orden = clave(HKCU, r"Software\Classes\burbuja\shell\open\command")
    cerrar(b)
    b = abrir(INSTALADA, como=lambda: ejecutar(DE_SALA) or os.startfile(DE_SALA))
    m = b.espera_hoja("enlace_burbuja_titulo", 30)
    nombre, _ = foto("enlace-abre-la-nueva", b)
    juzgar("2", huella_de(b) == dos.de_la_nueva and str(INSTALADA).lower() in orden.lower(), f"un enlace burbuja:// abre la nueva y pregunta «{m.titulo}» ({nombre})")
    b.escapa()
    b.nodos("abrir_burbuja", plazo=30)
    el_de_descargas(b)


def la_asoma(b, programa):
    """Guardada en la barra, abrir otra copia la trae al frente, y esa copia se cierra. Dice lo que falle, con su foto."""
    b.guardar()
    ejecutar(f'"{programa}"')
    if esperar(lambda: contestar([]) or b.es_la_del_frente(), 25) and esperar(lambda: not sobran(b), 12):
        return ""
    dice = [x for v in ventanas() if v.pid in {p.pid for p in sobran(b)} for x in ojos.letras(v.hwnd)]
    nombre, _ = foto("no-la-asoma", pantalla=True)
    for p in sobran(b):
        p.matar()
    b.al_frente()
    return f"no; la otra copia dice {dice or 'nada'} ({nombre})"


def recibe_un_enlace(punto, b, cuando):
    """Una que se quedó sorda no se entera de los enlaces de sus amigos, ni la copia que los trae sabe qué hacer."""
    ejecutar(DE_SALA) or os.startfile(DE_SALA)
    juzgar_enlace(punto, b, cuando)


def juzgar_enlace(punto, b, cuando):
    esperar(lambda: b.mirar().titulo in T["enlace_burbuja_titulo"], 25)
    dicen, titulo, frente = no_se_cierra(b), b.mirar().titulo, b.es_la_del_frente()
    nombre, _ = foto("llega-un-enlace", pantalla=True)
    juzgar(punto, titulo in T["enlace_burbuja_titulo"] and frente and not dicen,
           f"{cuando}, un enlace burbuja:// le llega: pregunta «{titulo}» y queda al frente ({frente}); la otra copia {f'dice {dicen}' if dicen else 'se cierra sola'} ({nombre})")
    b.escapa()


def oido():
    """Lo que Burbuja apuntó de cuándo pudo empezar a oír a las demás copias."""
    return [x[-150:] for x in registro().splitlines() if "enlaces de otra copia" in x]


def el_de_descargas(b):
    """El archivo que se bajó la primera vez sigue siendo el viejo, y habrá quien lo vuelva a abrir."""
    falla = la_asoma(b, DESCARGADA)
    juzgar("2", not falla, f"con la nueva abierta y guardada, abrir el archivo viejo de Descargas la asoma y nada más: {falla or 'sí'}")
    a = otra_vez(DESCARGADA)
    es = "la vieja" if huella_de(a) == dos.de_la_vieja else "la nueva"
    antes, tardo = a.mirar().avisos, avisa(a)
    nombre, _ = foto("otra-vez-desde-descargas", a)
    anotar("2", "DATO", f"con todo cerrado, el archivo de Descargas abre {es}; recién abierta avisa {antes or 'nada'} y a los {tardo} s vuelve a ofrecer la misma versión: {a.mirar().avisos} ({nombre})")
    juzgar("2", huella(INSTALADA) == dos.de_la_nueva, "y la copia del menú Inicio sigue siendo la nueva")
    otra_vez()


def callada():
    recien_actualizada()
    al_otro_dia()
    antes = len(dos.github.pidieron("/release.json.firma"))
    a = otra_vez()
    pregunto = esperar(lambda: len(dos.github.pidieron("/release.json.firma")) >= antes + 3, 40)
    juzgar("3", pregunto and calla(a, 10), f"al otro día vuelve a preguntar ({bool(pregunto)}) y, como ya la tiene, no avisa ({foto('ya-la-tiene', a)[0]})")


def sin_menu():
    """Quien no la dejó en el menú Inicio tiene un archivo suyo, y Burbuja no se lo cambia: el clic solo le abre la descarga."""
    a = de_cero(menu=False)
    if not juzgar("9", avisa(a), "sin estar en el menú Inicio también avisa"):
        return
    a.toca("actualizar", "button")
    abre_la_pagina("9", "actualizar")
    a.al_frente()
    callo, nombre = calla(a, 5), foto("sin-menu", a)[0]
    igual = huella(DESCARGADA) == dos.de_la_vieja and not INSTALADA.exists() and not dos.github.pidieron("/Burbuja-LAN.exe")
    juzgar("9", a.vive() and igual and callo and dice_su_version(a, dos.vieja, "la-vieja-sigue"),
           f"no baja nada ni cambia el archivo de la persona ({igual}), la vieja sigue sirviendo y ya no insiste ({callo}) ({nombre})")


def quitar_todo(a, de_donde):
    apuntar_registro()  # se va con todo lo demás
    en_mas_ajustes(a)
    a.abre("quitar_burbuja", "quitar_burbuja")
    a.toca("borrar_tambien", "switch")
    time.sleep(0.6)
    foto("quitar", a)
    a.toca("quitar")
    mundo.app = None
    salio = a.p.espera(60)
    esperar(lambda: not INSTALADA.parent.exists() and not DATOS.exists(), 40)
    queda = lo_suyo()
    carpetas = sorted(str(x.relative_to(DATOS.parent)) for x in DATOS.rglob("*")) if DATOS.exists() else []
    juzgar("2", salio and a.p.codigo() == 0 and not queda and not DATOS.exists(),
           f"Quitar Burbuja, {de_donde}: termina con código {a.p.codigo()} y se queda {queda or 'nada'}; su carpeta de datos: {carpetas or DATOS.exists() and 'vacía' or 'ya no está'}")


def quitar():
    a = recien_actualizada()
    if a.p.ruta().lower() != str(INSTALADA).lower():
        a = otra_vez()
    quitar_todo(a, "ya abierta desde el menú Inicio")


def recien():
    """Lo más común: la vieja se abre desde el menú Inicio. Y quien la quita en cuanto pasa a la nueva."""
    de_cero()
    a = otra_vez()
    if not juzgar("1", avisa(a), "abierta desde el menú Inicio también avisa"):
        return
    b, r = pasar(a)
    juzgar_paso("1", a, b, r, "abierta desde el menú Inicio")
    juzgar_copia()
    quitar_todo(b, "recién actualizada, sin haberla cerrado")


# --- 4: lo que no debe pasar ---

def intacta(a):
    """La vieja sigue sirviendo, con su copia igual y sin restos de lo que se bajó. Devuelve lo que esté mal."""
    mal = [] if a.vive() else ["se cerró"]
    if not mal and not dice_su_version(a, dos.vieja, "la-vieja-sigue"):
        mal.append("no dice su versión")
    if huella(INSTALADA) != dos.de_la_vieja:
        mal.append("cambió la copia del menú Inicio")
    if restos := [str(x.relative_to(BAJADAS)) for x in BAJADAS.rglob("*") if x.is_dir() or x.suffix == ".exe"]:
        mal.append(f"dejó {restos}")
    return mal + ([f"procesos: {len(burbujas())}"] if len(burbujas()) != 1 else [])


def no_la_cree(sirve, que):
    a = de_cero(sirve)
    llego = esperar(lambda: any(p["contesto"] == 200 for p in dos.github.pidieron("/release.json.firma")), 45)
    callo = calla(a, 10)
    nombre, _ = foto(f"no-avisa-{sirve}", a)
    mal = intacta(a)
    juzgar("4", llego and callo and not mal, f"{que}: la pide y la recibe ({bool(llego)}), no avisa ({callo}), y la vieja sigue igual: {mal or 'sí'} ({nombre})")
    anotar("4", "DATO", f"en su registro: {[x[-160:] for x in registro().splitlines() if 'versión nueva' in x] or 'nada'}")


def no_pasa(dano, que):
    a = de_cero(dano=dano, segundos=4)
    if not avisa(a):
        raise NoEsta("no avisó")
    a.toca("actualizar", "button")
    fallo = esperar(lambda: any(x in T["no_se_actualizo"] for x in a.mirar().avisos), 60)
    time.sleep(0.6)
    nombre, _ = foto(f"no-se-pudo-{dano}", a)
    juzgar("4", fallo and a.mirar().busca("abrir_la_pagina", "button"), f"{que}: dice {a.mirar().avisos} y ofrece abrir la página ({nombre})")
    mal = intacta(a)
    juzgar("4", not mal, f"{que}: la vieja sigue sirviendo, con su copia intacta y sin restos: {mal or 'sí'}")
    return a


def abre_la_pagina(punto, boton):
    """Después de tocar ese botón: que el navegador se abra en la descarga. Lo cierra."""
    suyos = lambda: [p for pid, n in procesos() if n.lower() in NAVEGADORES and "#descargar" in (p := Proceso(pid)).orden()]
    abrio = esperar(suyos, 25)
    time.sleep(3)
    nombre, _ = foto("abrio-la-pagina", pantalla=True)
    juzgar(punto, abrio, f"«{T[boton][0]}» abre el navegador en la descarga: {bool(abrio)} ({nombre})")
    for p in suyos():
        p.matar()


def cambiado():
    a = no_pasa("cambiado", "el programa llega con un byte cambiado")
    a.toca("abrir_la_pagina", "button")
    abre_la_pagina("4", "abrir_la_pagina")


def mudo():
    a = de_cero(dano="mudo")
    time.sleep(3)
    antes = quieta(a, lambda: time.perf_counter() > mundo.en_casa + 15)
    # Desde antes de que pregunte hasta después de que se canse de esperar, que son 20 segundos.
    pidio = lambda: dos.github.peticiones
    mientras = quieta(a, lambda: time.time() > pidio()[0]["hora"] + 23 if pidio() else time.perf_counter() > mundo.en_casa + 45)
    callo = calla(a, 5)
    nombre, _ = foto("no-contesta", a)
    mal, avisos = intacta(a), a.mirar().avisos
    juzgar("4", pidio() and callo and not avisos and not mal, f"el servidor no contesta: no avisa ({callo}), no dice nada ({avisos or 'nada'}) y la vieja sigue igual: {mal or 'sí'} ({nombre})")
    # Dibujando por software todo es lento: se compara consigo misma.
    juzgar("4", pidio() and mientras < antes + 1, f"y la ventana no se traba: lo más que se queda quieta son {antes} s antes de preguntar y {mientras} s mientras espera la respuesta")


# --- 5 y 6: cuándo pregunta ---

def interruptor():
    a = de_cero()
    a.abre("casa_tu", "casa_tu")
    a.toca("avisar_versiones", "switch")
    time.sleep(0.5)
    nombre, _ = foto("interruptor-apagado", a)
    a.escapa()
    a = otra_vez()
    time.sleep(max(0, mundo.en_casa + 62 - time.perf_counter()))
    n = len(dos.github.peticiones)
    juzgar("5", n == 0 and not ofrece(a), f"apagado, también al cerrar y abrir: {n} peticiones en un minuto ({nombre})")
    a.abre("casa_tu", "casa_tu")
    a.toca("avisar_versiones", "switch")
    a.escapa()
    mundo.en_casa = time.perf_counter()
    juzgar("5", avisa(a), "al encenderlo otra vez, pregunta y avisa sin tener que cerrarla")


def una_al_dia():
    a, vio = de_cero(), []
    for vez in range(3):
        vio.append(avisa(a))
        if vez < 2:
            a = otra_vez()
    n = [p for p in dos.github.peticiones if p["ruta"].endswith("/latest/download/release.json")]
    juzgar("5", len(n) == 1 and all(vio), f"abierta tres veces: {len(n)} pregunta al servidor, y avisa las tres, a los {vio} s")


def frases(vio):
    """Lo que fue diciendo el techo mientras abría una burbuja."""
    return [(t, dice) for t, (dice, *_) in vio]


def abrir_mi_burbuja(a):
    """Si se queda sin red, toca «Activar la red», como cualquiera."""
    bien, _, vio, _ = abrir_sala(a, 25)
    if not bien and a.mirar().busca("activar_red"):  # por corregir: al volver a abrirla, a veces la tarjeta se muere recién puesta
        nombre, _ = foto("sin-red", a)
        a.toca("activar_red")
        bien = bool(esperar(lambda: a.mirar().frase in T["sala_lista"], 40))
        anotar("6", "DATO", f"POR CORREGIR en Burbuja: se abrió sin red ({nombre}); con «{T['activar_red'][0]}» queda lista: {bien}")
    return bien, frases(vio)


def con_burbuja():
    a = de_cero(segundos=45)
    bien, _, vio, _ = abrir_sala(a)
    if not bien:
        raise NoEsta(f"la burbuja no abrió: {vio}")
    pidio = esperar(lambda: dos.github.pidieron("/release.json.firma"), 45)
    callo = calla(a, 10)
    nombre, _ = foto("con-burbuja", a)
    juzgar("6", pidio and callo, f"con la burbuja abierta ya lo sabe ({bool(pidio)}) y no avisa ({callo}) ({nombre})")
    a.toca("salir")
    a.nodos("abrir_burbuja", plazo=20)
    mundo.en_casa = time.perf_counter()
    tardo = avisa(a, 15)
    juzgar("6", tardo, f"al salir de ella, avisa a los {tardo} s ({foto('al-salir', a)[0]})")
    # Mientras baja, abre otra burbuja: pasar a la nueva la cerraría, así que se pregunta.
    a.toca("actualizar", "button")
    bien, dijo = abrir_mi_burbuja(a)
    m = a.espera_hoja("ya_esta_lista", 90)
    time.sleep(1)
    nombre, _ = foto("pregunta-con-burbuja", a)
    juzgar("6", bien and m.dice("pasar_a_ella"), f"si mientras baja se abre una burbuja, pregunta antes de cerrarla: «{m.titulo}» ({nombre}); al abrirla: {dijo}")
    a.toca("ahora_no", "button")
    sola = esperar(lambda: len(burbujas("ventana")) == 1, 20)
    juzgar("6", sola and a.vive() and a.mirar().busca("salir"), "con «Ahora no» la burbuja sigue abierta y la nueva se cierra")
    # Otro día dice que sí. Esta PC ya jugó: tiene puesto el controlador de red.
    casa()
    al_otro_dia()
    a = otra_vez()
    if not juzgar("6", avisa(a), "al otro día vuelve a avisar"):
        return
    a.toca("actualizar", "button")
    bien, dijo = abrir_mi_burbuja(a)
    a.espera_hoja("ya_esta_lista", 90)
    otras, esperaban = [], []

    def insiste():
        """En una PC lenta tarda en salir de la burbuja, ya sin ventana: la persona cree que se cerró y abre tres veces la que tiene, la vieja."""
        esperar(lambda: not u32.IsWindowVisible(a.hwnd), 20, 0.005)
        a.p.detener()
        otras.extend(Proceso(subprocess.Popen([str(INSTALADA)]).pid) for _ in range(3))
        time.sleep(3)
        esperaban.append(not principal(menos={a.p.pid}) and all(p.vive() for p in otras))
        a.p.seguir()

    aparte = threading.Thread(target=insiste)
    aparte.start()
    b, r = pasar(a, "cerrar_y_pasar")
    juzgar_paso("6", a, b, r, "con «Cerrar y pasar» y una burbuja abierta", con_permisos=True)
    aparte.join()
    salen = [p.codigo() if p.espera(20) else "sigue abierta" for p in otras]
    juzgar("6", esperaban == [True] and salen == [0, 0, 0],
           f"otras tres viejas, que esperaban a que terminara la primera ({esperaban}), no le quitan el lugar a la nueva: se cierran solas (códigos {salen})")
    anotar("6", "DATO", f"la vieja suelta su tubería al morir, después que el lugar; lo que apuntó la nueva: {oido() or 'nada'}")
    recibe_un_enlace("6", b, "recién pasada con «Cerrar y pasar»")
    juzgar_copia("6")
    restos = en_irse()
    juzgar("6", bien and not restos, f"de la burbuja que se cerró se queda {restos or 'nada'}; al abrirla: {dijo}")
    falla = la_asoma(b, MENU)
    juzgar("6", not falla, f"guardada en la barra, abrirla otra vez desde el menú Inicio la asoma: {falla or 'sí'}")
    bien, dijo = abrir_mi_burbuja(b)
    juzgar("6", bien, f"y la nueva abre una burbuja: {dijo} ({foto('burbuja-en-la-nueva', b)[0]})")
    casa()
    quitar_todo(otra_vez(), "en una PC que ya jugó, con la vieja y con la nueva")


# --- El GitHub de verdad ---

@contextmanager
def github_de_verdad():
    with dos.github.el_de_verdad():
        yield
        juzgar("8", not dos.github.peticiones, f"al de mentira no le llegó nada: {[p['ruta'] for p in dos.github.peticiones] or 'nada'}")


def su_registro():
    return [x[-160:] for x in registro().splitlines() if "versión nueva" in x]


def a_la_ultima(a, quien):
    """Que avise de la última publicada, y pasar a ella."""
    tardo = avisa(a, 60)
    nombre, _ = foto("github-de-verdad", a)
    if not juzgar("8", tardo, f"{quien} le pregunta a GitHub y avisa a los {tardo} s ({nombre})"):
        anotar("8", "DATO", f"en su registro: {su_registro() or 'nada'}")
        return
    publicada = json.loads((BAJADAS / "release.json").read_text(encoding="utf-8"))
    version, debe = publicada["version"], next(x["sha256"] for x in publicada["archivos"] if x["sistema"] == "windows")
    b, r = pasar(a)
    juzgar_paso("8", a, b, r, f"{quien} pasa a la {version}, la última publicada", debe, version == CON_ERROR)
    puesta = bool(esperar(lambda: huella(INSTALADA) == debe, 20))
    if version == CON_ERROR:
        anotar("8", "DATO", f"la {version}, que ya no se puede cambiar, se pone en el menú Inicio: {puesta}")
    else:
        juzgar("8", puesta, f"la copia del menú Inicio es, byte por byte, la {version}: {puesta}")


def de_verdad():
    """Una muy antigua, que solo cree en la firma de verdad, pasa a la última publicada."""
    with github_de_verdad():
        a_la_ultima(de_cero(programa=dos.carpeta / "antigua" / "Burbuja-LAN.exe"), "una 0.0.1")


def la_publicada():
    """El archivo que tiene la gente, sin cambiarle nada. Si ya se publicó otra más nueva, es el mismo clic que va a dar la gente."""
    baja = lambda de, a: correr(["curl.exe", "-fsSL", "--retry", "3", "-o", a, de])[1]
    suya = json.loads((RAIZ / "pagina" / "src" / "datos" / "release.json").read_text(encoding="utf-8"))
    ficha, exe, ultima = next(x for x in suya["archivos"] if x["sistema"] == "windows"), dos.carpeta / "publicada.exe", dos.carpeta / "ultima.json"
    with github_de_verdad():
        tropiezos = baja(ficha["url"], exe) + baja("https://github.com/Dumstain/burbuja-lan/releases/latest/download/release.json", ultima)
        if not juzgar("8", huella(exe) == ficha["sha256"] and ultima.is_file(), f"el programa publicado de la {suya['version']} se baja y su huella es la que se publicó: {tropiezos or 'sí'}"):
            return
        a, quien = de_cero(programa=exe), f"la {suya['version']} publicada"
        if json.loads(ultima.read_text(encoding="utf-8"))["version"] != suya["version"]:
            a_la_ultima(otra_vez(), f"{quien}, abierta desde el menú Inicio,")
            return
        guardo = esperar(lambda: all((BAJADAS / x).is_file() for x in ("release.json", "release.json.firma")), 45)
        callo = calla(a, 10)
        nombre, _ = foto("la-publicada", a)
        juzgar("8", guardo and callo and huella(BAJADAS / "release.json") == huella(ultima) and not su_registro(),
               f"{quien} le pregunta a GitHub, cree en su firma y la guarda ({bool(guardo)}); como es la última, no avisa ({callo}) ({nombre}); en su registro: {su_registro() or 'nada'}")


# --- Lo que la prueba dice que no salió, provocado ---

def testigos():
    """Que las preguntas de Windows que nunca salen al actualizar sí se verían."""
    de_cero()
    cerrar(mundo.app)
    a = abrir(INSTALADA, como=lambda: abrir_sin_permisos(INSTALADA))
    a.nodos("abrir_burbuja", plazo=30)
    with permiso_como_en_casa():
        a.abre("abrir_burbuja", "antes_de_empezar")
        a.toca("entendido")
        pidio = esperar(pide_permiso, 40)
        time.sleep(1.5)
        nombre, _ = foto("pide-permiso", pantalla=True)
        juzgar("10", pidio and not burbujas("ayudante"), f"abrir una burbuja sí pide permisos de administrador, y se nota: {bool(pidio)} ({nombre})")
        correr(["taskkill", "/f", "/im", "consent.exe"])
        esperar(lambda: not pide_permiso(), 130)
    a.p.matar()
    mundo.app = None
    correr(["netsh", "advfirewall", "firewall", "delete", "rule", f"name={JUEGO}"])
    t0 = time.perf_counter()
    subprocess.Popen([str(DEL_JUEGO)])
    pregunto = pregunta_en(20, t0)
    juzgar("10", pregunto, f"un programa que abre un puerto sí hace que Windows pregunte por el firewall, y se nota a los {pregunto} s ({foto('pide-firewall', pantalla=True)[0]})")
    atender()
    cerrar_juego()
    firewall_del_juego("allow")


# --- En toda la prueba ---

def peticiones():
    """Que solo pida lo que debe y no diga quién es."""
    g = dos.github
    g.todas += g.peticiones
    g.peticiones = []
    (mundo.salida / "peticiones.txt").write_text("\n".join(f"{time.strftime('%H:%M:%S', time.gmtime(p['hora']))} {p['de']}{p['ruta']} → {p['contesto']}  {p['cabeceras']}" for p in g.todas), encoding="utf-8")
    dicen = {(k.lower(), v if k.lower() != "host" else "") for p in g.todas for k, v in p["cabeceras"].items()}
    raras = {k for k, _ in dicen} - {"host", "user-agent", "accept", "accept-encoding"}
    juzgar("5", g.todas and not raras and {v for k, v in dicen if k == "user-agent"} == {"Burbuja-LAN"}, f"{len(g.todas)} peticiones, y lo único que llevan: {sorted(dicen)}")


def poner_defender():
    """Como en una PC de casa: esta máquina lo trae apagado y sin mirar ningún disco."""
    ps("$p=Get-MpPreference; foreach($x in 'ExclusionPath','ExclusionProcess','ExclusionExtension'){ if($p.$x){ $q=@{$x=$p.$x}; Remove-MpPreference @q -Force } }; "
       "foreach($x in 'DisableRealtimeMonitoring','DisableBehaviorMonitoring','DisableIOAVProtection','DisableScriptScanning','DisableArchiveScanning','DisableBlockAtFirstSeen')"
       "{ $q=@{$x=$false}; Set-MpPreference @q -Force }; Set-MpPreference -MAPSReporting Advanced -PUAProtection Enabled -Force")
    mundo.defender = ps("(Get-Date).ToString('o')")
    return esperar(lambda: defender()[0], 90, 3)


def defender():
    """Si está mirando, y con qué."""
    dice = ps("$s=Get-MpComputerStatus; $p=Get-MpPreference; \"$($s.RealTimeProtectionEnabled -and $s.OnAccessProtectionEnabled)|$($s.AMRunningMode), al vuelo $($s.RealTimeProtectionEnabled), "
              "al abrir $($s.OnAccessProtectionEnabled), descargas $($s.IoavProtectionEnabled), firmas del $($s.AntivirusSignatureLastUpdated), excluye '$($p.ExclusionPath)'\"")
    si, _, como = dice.partition("|")
    return si == "True", como


def detecciones():
    """Defender se actualiza cuando quiere, y entonces se apaga un momento: se le espera, y se apunta lo que él dice que le pasó."""
    antes = defender()
    si, como = esperar(lambda: (d := defender())[0] and d, 120, 5) or defender()
    diario = "Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-Windows Defender/Operational'; Id=1006,1015,1116,2000,2002,2014,3002,5000,5001,5008,5010,5012; " \
             f"StartTime=[datetime]'{mundo.defender}'}} -ErrorAction SilentlyContinue | sort TimeCreated | % {{ $_.TimeCreated.ToString('HH:mm:ss') + ' ' + $_.Id + ' ' + ($_.Message -split '\\r?\\n')[0] }}"
    anotar("7", "DATO", f"al terminar: {antes[1]}; desde el principio, en su diario: {ps(diario).splitlines()[-12:] or 'nada'}")
    dice = ps("Get-MpThreatDetection | % { \"$($_.ThreatID): $($_.Resources -join ', ')\" }")
    juzgar("7", si, f"Defender está encendido al terminar: {como}")
    juzgar("7", not dice, f"detecciones de Defender: {dice or 'ninguna'}")
