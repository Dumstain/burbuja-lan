"""Pasar de una Burbuja a otra sin perder los recados ni quedarse sin ninguna: cuando las dos son de este código, cuando la vieja se quedó
sorda, y cuando se abre a mano una más vieja que la del menú Inicio."""
import ctypes, os, re, time
from contextlib import contextmanager
from ctypes import wintypes as w

from ventana_comun import esperar, juzgar

from windows.app import App, abrir, abrir_sala, cerrar, ejecutar, sobran
from windows.manos import clic, traer_al_frente
from windows.maquina import DE_SALA, descargar
from windows.ojos import foto, mundo, ojos
from windows.puesto import DESCARGADA, INSTALADA, registro
from windows.puntos_version import (avisa, de_cero, dos, huella, huella_de, juzgar_copia, juzgar_enlace, juzgar_paso, la_asoma, oido, otra_vez, pasar,
                                    recibe_un_enlace)
from windows.sistema import NoEsta, T, caja_de, k32, principal, u32, ventanas

k32.CreateNamedPipeW.restype, k32.CreateNamedPipeW.argtypes = w.HANDLE, [w.LPCWSTR, *[w.DWORD] * 6, ctypes.c_void_p]
u32.GetDlgItem.restype, u32.GetDlgItem.argtypes = w.HWND, [w.HWND, ctypes.c_int]


def antigua():
    """La de este código que dice ser la 0.0.1."""
    return dos.carpeta / "antigua" / "Burbuja-LAN.exe"


def tuberia():
    """Por la que la Burbuja abierta oye a las demás copias."""
    return next((rf"\\.\pipe\{x}" for x in os.listdir(r"\\.\pipe\\") if re.fullmatch("burbuja-[0-9a-f]{16}", x)), None)


def cuadro():
    """El aviso que Windows enseña por una Burbuja que no tiene ventana."""
    return next((v for v in ventanas() if v.clase == "#32770" and v.titulo == "Burbuja LAN"), None)


def aceptar(suyo):
    """Con un clic: traerlo al frente aprieta Alt, y después de Alt las teclas son del menú de la ventana. Si es su único botón, es el 2."""
    traer_al_frente(suyo.hwnd)
    l, t, r, b = caja_de(u32.GetDlgItem(suyo.hwnd, 1) or u32.GetDlgItem(suyo.hwnd, 2))
    clic((l + r) // 2, (t + b) // 2)


@contextmanager
def ocupada(nombre):
    """Mientras tanto nadie más puede poner una tubería con ese nombre, como cuando la vieja no termina de cerrarse."""
    asa = k32.CreateNamedPipeW(nombre, 0x80003, 0, 1, 16, 4096, 0, None)  # de ida y vuelta, y solo si es la primera
    if asa == w.HANDLE(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        yield
    finally:
        k32.CloseHandle(asa)


def de_los_dos_lados():
    """Lo que va a pasar desde la siguiente versión: la vieja también es de este código, y suelta su tubería antes que el lugar."""
    a = de_cero(programa=antigua())
    bien, _, vio, _ = abrir_sala(a)
    if not bien:
        raise NoEsta(f"la burbuja no abrió: {vio}")
    ejecutar(f'"{dos.carpeta / "nueva" / "Burbuja-LAN.exe"}"')
    m = a.espera_hoja("version_nueva", 60)
    nombre, _ = foto("abrio-una-mas-nueva", a)
    juzgar("6", m.dice("pasar_a_ella"), f"con una burbuja abierta, abrir a mano una más nueva pregunta: «{m.titulo}» {m.parrafos} ({nombre})")
    # Mientras decide le llega el enlace de un amigo, por la copia del menú Inicio, que es igual a la vieja.
    ejecutar(DE_SALA)
    esperar(lambda: len(sobran(a)) == 2 and a.es_la_del_frente(), 15)
    time.sleep(3)
    esperan, frente = len(sobran(a)), a.es_la_del_frente()
    nombre, _ = foto("un-enlace-con-la-pregunta-puesta", pantalla=True)
    juzgar("6", esperan == 2 and frente, f"un enlace que llega con la pregunta puesta es para la que se quede: esperan {esperan} copias, la nueva y la del enlace, y la pregunta queda al frente ({frente}) ({nombre})")
    # Se fue a otra cosa, y toca el botón sin volver antes a la ventana.
    izquierda, _, _, abajo = a.caja()
    clic(izquierda // 2, abajo - 40)
    if not esperar(lambda: not a.es_la_del_frente(), 3):
        raise NoEsta("un clic en el escritorio no le quitó el frente a la vieja")
    a.al_frente = lambda: True
    b, r = pasar(a, "cerrar_y_pasar", ya="entrar")
    juzgar_paso("6", a, b, r, "con este código de los dos lados, y el clic desde otra ventana", dice="enlace_burbuja_titulo", con_permisos=True)
    b.escapa()
    juzgar("6", not oido(), f"la nueva pone su tubería a la primera: {oido() or 'sí'}")
    recibe_un_enlace("6", b, "con este código de los dos lados")
    juzgar_copia("6")


def sorda():
    """Una Burbuja abierta que no les contesta a las demás: la nueva dice qué hacer, y en cuanto la cierran sigue sola."""
    a = de_cero()
    nombre = tuberia()
    cerrar(a)
    # La 0.1.2 se quedaba sorda para siempre. Desde la 0.1.3 se le quita en cuanto su tubería está libre: por eso aquí no lo está.
    with ocupada(nombre):
        a = otra_vez()
        apunto = oido()
        if not juzgar("11", bool(apunto) and avisa(a), f"la {dos.vieja}, sin su tubería, también avisa de la nueva; lo que apuntó: {apunto}"):
            return
        a.toca("actualizar", "button")
        suyo = esperar(cuadro, 60)
        if not suyo:
            raise NoEsta(f"la nueva no dijo nada; la vieja: {a.mirar().avisos}")
        time.sleep(1)
        retrato, _ = foto("la-vieja-no-contesta", pantalla=True)
        dice, frente = ojos.letras(suyo.hwnd), u32.GetForegroundWindow() == suyo.hwnd
        juzgar("11", all(x in " ".join(dice) for x in T["abierta_sin_contestar"]) and frente, f"la nueva dice qué hacer, en los dos idiomas y al frente ({frente}): {dice} ({retrato})")
        time.sleep(8)
        avisos = a.mirar().avisos
        juzgar("11", not any(x in T["no_se_actualizo"] for x in avisos), f"mientras, la vieja no dice que falló: {avisos}")
        cerrar(a)
    aceptar(suyo)
    v = esperar(lambda: principal(menos={a.p.pid}), 60)
    if not v:
        raise NoEsta("después de Aceptar no abrió")
    b = mundo.app = App(v)
    b.nodos("abrir_burbuja", plazo=60)
    mundo.en_casa = time.perf_counter()
    juzgar("11", huella_de(b) == dos.de_la_nueva and not sobran(b) and b.es_la_del_frente(), f"cerrada la vieja, con Aceptar se abre la nueva y queda al frente ({foto('abrio-la-nueva', b)[0]})")
    juzgar_copia("11")
    # La nueva no se da por vencida, y quien le trae un enlace mientras tanto, tampoco.
    cerrar(b)
    with ocupada(nombre):
        b = otra_vez()
        ejecutar(DE_SALA)
        esperar(lambda: sobran(b), 5)
        time.sleep(2)
    juzgar_enlace("11", b, f"abierta con su tubería ocupada, y libre después ({oido()[-2:]})")


def vieja_a_mano():
    """El archivo que se quedó en Descargas, cuando la del menú Inicio ya es más nueva."""
    de_cero(programa=dos.carpeta / "nueva" / "Burbuja-LAN.exe")
    a = otra_vez()
    descargar(antigua(), DESCARGADA)
    es_la_instalada = lambda a: a.p.ruta().lower() == str(INSTALADA).lower() and huella_de(a) == dos.de_la_nueva
    falla = la_asoma(a, DESCARGADA)
    juzgar("12", not falla, f"con la nueva abierta y guardada, abrir la de Descargas la asoma: {falla or 'sí'}")
    a = otra_vez(DESCARGADA)
    frente = a.es_la_del_frente()
    solas = esperar(lambda: not sobran(a), 10)
    nombre, _ = foto("pasa-a-la-instalada", pantalla=True)
    juzgar("12", es_la_instalada(a) and frente and solas, f"con todo cerrado, la de Descargas abre la del menú Inicio, que es más nueva, y nada más: corre {a.p.ruta()}, al frente {frente} ({nombre})")
    cerrar(a)
    a = abrir(DESCARGADA, DE_SALA)
    m = a.espera_hoja("enlace_burbuja_titulo", 30)
    juzgar("12", es_la_instalada(a), f"con un enlace, también, y la del menú Inicio pregunta «{m.titulo}» ({foto('pasa-con-su-enlace', a)[0]})")
    a.escapa()
    cerrar(a)
    # Sin su biblioteca de gráficos abre y falla: enseña su aviso, y sigue viva hasta que la persona lo cierra.
    nueva = INSTALADA.read_bytes()
    INSTALADA.write_bytes(nueva.replace(b"opengl32.dll", b"opengl3x.dll"))
    ejecutar(f'"{DESCARGADA}" {DE_SALA}')
    suyo = esperar(cuadro, 60)
    if not suyo:
        raise NoEsta("sin su biblioteca de gráficos, la del menú Inicio no dijo nada")
    time.sleep(5)
    dice, (nombre, _) = ojos.letras(suyo.hwnd), foto("la-instalada-falla", pantalla=True)
    aceptar(suyo)
    v = esperar(principal, 30)
    if juzgar("12", v, f"si la del menú Inicio falla, y su aviso se queda 5 s puesto, al cerrarlo se abre la de Descargas; dijo {dice} ({nombre})"):
        a = mundo.app = App(v)
        m = a.espera_hoja("enlace_burbuja_titulo", 30)
        juzgar("12", huella_de(a) == huella(antigua()), f"y con su enlace: «{m.titulo}» ({foto('sigue-la-de-descargas', a)[0]})")
        a.escapa()
        cerrar(a)
    # Marcada como biblioteca: dice su versión y no se puede abrir.
    programa = bytearray(nueva)
    programa[int.from_bytes(programa[0x3C:0x40], "little") + 23] |= 0x20
    INSTALADA.write_bytes(programa)
    a = otra_vez(DESCARGADA)
    apunto = [x[-160:] for x in registro().splitlines() if "más nueva" in x]
    juzgar("12", huella_de(a) == huella(antigua()), f"si la del menú Inicio no se puede abrir, sigue la de Descargas ({foto('sigue-la-vieja', a)[0]}); lo que apuntó: {apunto}")
