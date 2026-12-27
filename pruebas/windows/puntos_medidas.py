"""Puntos 11 y 12: que nada se corte a ninguna medida, y cuánto gasta sin hacer nada."""
import os, shutil, subprocess, time

from ventana_comun import anotar, esperar, juzgar

from windows.app import (abrir, abrir_sala, casa, cerrar, en_mas_ajustes, instalar, no_se_cierra, otra_copia, quitar_notas, sala,
                         tapar_con_otra)
from windows.manos import arrastrar, escribir, raton
from windows.maquina import DE_SALA, area_libre, escala, pantalla
from windows.ojos import cuadros, encimados, foto, hoja_entera, mundo
from windows.puesto import DATOS, DESCARGADA
from windows.sistema import T, barra_de_tareas, burbujas, u32


def pasear(a, que, todas=True):
    """Las hojas a la medida que tenga la ventana, con foto, y lo que se pise o se salga. Sin `todas`, solo la casa, «Tú», la sala y
    el Escudo: agrandada dibuja tan despacio que cada hoja tarda un minuto."""
    malos = {}

    def mira(nombre):
        hoja_entera(a, f"{que}-{nombre}")
        if x := encimados(a):
            malos[nombre] = x
    a.al_frente()
    time.sleep(1)
    mira("casa")
    for boton, titulo in (("casa_tu", "casa_tu"), ("agregar", "agregar_titulo"), ("juegos", "juegos"))[:3 if todas else 1]:
        a.abre(boton, titulo)
        mira(titulo)
        a.escapa()
    if todas:
        en_mas_ajustes(a)
        a.abre("quitar_burbuja", "quitar_burbuja")
        a.toca("borrar_tambien", "switch")
        time.sleep(1)
        mira("quitar")
        a.escapa()
        # Como estaba: la próxima vez «Tú» sale sin lo de abajo.
        a.abre("casa_tu", "casa_tu")
        if a.mirar().busca("quitar_burbuja"):
            a.toca("mas_ajustes")
        a.escapa()
        otra_copia(a, DE_SALA)
        a.espera_hoja("enlace_burbuja_titulo", 60)
        mira("enlace")
        if dicen := no_se_cierra(a):
            anotar("6", "FALLA", f"{que}: la segunda copia, que solo trae un enlace, no se cierra y dice {dicen}")
        a.escapa()
    abrir_sala(a)
    time.sleep(1.5)
    mira("sala")
    for hoja in ("escudo", "invitar")[:2 if todas else 1]:
        a.abre(hoja, hoja)
        mira(hoja)
        a.escapa()
    if todas:
        a.abre("elegir_juego", "juegos")
        a.toca("capsulas", "radio")
        a.nodos("usar_capsula")
        mira("capsulas")
        # La segunda, que es la de nombre más largo.
        capsula = [x for x in a.mirar().dentro if x.papel == "row"][1].nombre.split(",")[0]
        a.toca("usar_capsula", cual=1)
        a.sin_hoja()
        a.abre(capsula, "como_jugar", juego=capsula)
        mira("como-jugar")
        a.escapa()
        mira("sala-con-capsula")
    casa()
    juzgar("11", not malos, f"{que}, ventana de {a.medida()}: {malos or 'nada se pisa ni se sale'}; las fotos, a ojo")


def nacimiento(que, a, preparar_medida=lambda otra: None):
    """La pantalla del nombre a otra medida, con una carpeta de datos aparte. `a` se guarda mientras: dibujando por software, dos
    ventanas a la vez se quitan el procesador."""
    a.guardar()
    datos = mundo.salida / "otra-persona"
    shutil.rmtree(datos, ignore_errors=True)
    datos.mkdir()
    shutil.copy(DATOS / "ajustes.json", datos)  # el idioma y la luz de la otra
    otra = abrir(DESCARGADA, f"--datos {datos}", lambda: subprocess.Popen([str(DESCARGADA), "--datos", str(datos)]))
    try:
        otra.nodos("nacer_pregunta", "textbox", 30)
        preparar_medida(otra)
        otra.al_frente()
        escribir("Valentina Montserrat")
        time.sleep(1.5)
        nombre, _ = foto(f"{que}-nacer", otra)
        x = encimados(otra)
        juzgar("11", not x, f"{que}, la pantalla del nombre en {otra.medida()}: {x or 'nada se pisa ni se sale'} ({nombre})")
    finally:
        cerrar(otra)
        mundo.app = a
        shutil.rmtree(datos, ignore_errors=True)
        a.al_frente()


def agrandar(a):
    a.del_techo("agrandar", a.agrandada)
    time.sleep(2)


def con_mas_texto():
    """La casa con lo que más espacio pide: en español, y ya instalada para que «Tú» ofrezca quitarla."""
    a = casa()
    if a.mirar().busca("casa_tu")[0].nombre != T["casa_tu"][0]:
        a.abre("casa_tu", "casa_tu")
        a.toca("nombre_es", "radio")
        esperar(lambda: a.mirar().titulo == T["casa_tu"][0], 5)
        a.escapa()
    instalar(a)
    return a


def tamanos():
    a = con_mas_texto()
    # A la más chica estirando la esquina con el ratón, como una persona.
    a.poner_medida(1180, 760)
    _, _, r, b = a.caja()
    arrastrar(r - 3, b - 3, -420, -260)
    l, t, r, b = a.caja()
    juzgar("11", (r - l, b - t) == (900, 600), f"estirando la esquina con el ratón se queda en {a.medida()}; lo más chico es 900×600")
    a.poner_medida(900, 600)
    pasear(a, "chica")
    nacimiento("chica", a, lambda otra: otra.poner_medida(900, 600))
    # Agrandada con su botón.
    agrandar(a)
    nombre, _ = foto("agrandada", pantalla=True)
    juzgar("11", a.agrandada() and a.adentro() == area_libre(), f"agrandada pinta en {a.adentro()}; la pantalla sin la barra de tareas es {area_libre()} ({nombre})")
    pasear(a, "agrandada", todas=False)
    nacimiento("agrandada", a, agrandar)
    a.del_techo("restaurar", lambda: not a.agrandada())
    time.sleep(1.5)
    juzgar("11", not a.agrandada(), f"el botón de restaurar la regresa a {a.medida()}")


def recien_abierta(que, primera=True):
    """Con Burbuja cerrada: la abre, sin recordar dónde estaba si es la `primera` vez. ¿Cabe arriba de la barra de tareas?"""
    if primera:
        (DATOS / "ventana.json").unlink(missing_ok=True)
    a = casa()
    time.sleep(1)
    nombre, _ = foto(f"recien-abierta-{que}", pantalla=True)
    (l, t, r, b), (izquierda, arriba, derecha, abajo) = a.caja(), area_libre()
    cabe = l >= izquierda and t >= arriba and r <= derecha and b <= abajo
    juzgar("11", cabe, f"recién abierta en {que} queda en {a.medida()}: {'cabe entera' if cabe else f'la barra de tareas le tapa {b - abajo} píxeles de abajo'}; "
           f"la barra está en {barra_de_tareas()} ({nombre})")
    return a


def como_estaba():
    """La pantalla como en el resto de la prueba, y Burbuja cerrada y sin recordar su lugar."""
    if mundo.app and mundo.app.vive():
        cerrar(casa())
    escala(100)
    if u32.GetSystemMetrics(0) != 1920:
        pantalla()
    (DATOS / "ventana.json").unlink(missing_ok=True)


def pantallas():
    """Recién abierta en las pantallas de las laptops de siempre: con el lugar guardado en la pantalla de antes, sin nada guardado y otra vez.
    Al 150 % la mira `al_150`."""
    try:
        cerrar(casa())
        recien_abierta("1920x1080")
        for ancho, alto, pct in ((1366, 768, 100), (1366, 768, 125), (1920, 1080, 125)):
            cerrar(casa())  # antes de cambiar la pantalla: después, su X puede quedar afuera
            # Hay controladores que en vez de 1366 dan 1360.
            if any(pantalla(x, alto) for x in (ancho, ancho // 8 * 8)) and escala(pct):
                cerrar(recien_abierta(f"{ancho}x{alto}-al-{pct}-viene-de-otra", primera=False))
                cerrar(recien_abierta(f"{ancho}x{alto}-al-{pct}"))
                recien_abierta(f"{ancho}x{alto}-al-{pct}-otra-vez", primera=False)
            else:
                anotar("11", "NO SE PUDO", f"Windows no dejó poner {ancho}×{alto} al {pct} % en esta máquina")
    finally:
        como_estaba()


def cerrar_guardada(a, como):
    """Al 100 % se acomoda, se agranda o se guarda, cambia la escala y así se cierra: recuerda su lugar con una pantalla que ya no es."""
    a.poner_medida(1180, 760)
    como(a)
    cambio = escala(150)
    time.sleep(2)
    # Guardada no tiene techo: se cierra como desde la barra de tareas.
    u32.PostMessageW(a.hwnd, 0x10, 0, 0)
    if not esperar(lambda: not a.vive(), 20):
        cerrar(a)
    return cambio


def al_150():
    """Con la escala del 150 %: primero en vivo, luego recién abierta con su tamaño de siempre, agrandada y a la más chica. Al final, con la
    escala cambiada mientras estaba agrandada o guardada, sin olvidar su lugar."""
    a = con_mas_texto()
    a.poner_medida(1180, 760)
    if not escala(150):
        return anotar("11", "NO SE PUDO", "Windows no dejó poner la escala al 150 % en esta pantalla")
    try:
        time.sleep(2)
        nombre, _ = foto("150-en-vivo", pantalla=True)
        juzgar("11", round(a.escala() * 100) == 150, f"al cambiar la escala con la ventana abierta queda en {a.medida()} ({nombre})")
        cerrar(a)
        a = recien_abierta("1920x1080-al-150")
        # Como haría quien la ve cortada. Así dibuja despacio: solo la casa y su hoja más larga.
        agrandar(a)
        nombre, _ = foto("150-agrandada", pantalla=True)
        malos = encimados(a)
        juzgar("11", a.adentro() == area_libre() and not malos, f"agrandada al 150 % pinta en {a.adentro()}, y lo libre es {area_libre()}: {malos or 'nada se pisa ni se sale'} ({nombre})")
        a.abre("casa_tu", "casa_tu")
        hoja_entera(a, "150-agrandada-tu")
        a.escapa()
        a.del_techo("restaurar", lambda: not a.agrandada())
        time.sleep(1)
        a.poner_medida(900, 600)
        pasear(a, "150-chica")
        nacimiento("150-chica", a, lambda otra: otra.poner_medida(900, 600))
        for que, como in (("agrandada", agrandar), ("guardada", lambda a: a.guardar())):
            cerrar(casa())
            escala(100)
            if not cerrar_guardada(casa(), como):
                return anotar("11", "NO SE PUDO", "Windows no dejó volver a poner la escala al 150 %")
            a = casa()
            if a.agrandada():  # abre como se cerró; lo que se mira es a dónde la regresa su botón
                a.del_techo("restaurar", lambda: not a.agrandada())
            recien_abierta(f"1920x1080-al-150-cerrada-{que}", primera=False)
    finally:
        como_estaba()


def gasto():
    a = casa()
    a.poner_medida(1180, 760)

    def mide(que, segundos=20):
        yo = [("ventana", a.p)] + burbujas("ayudante")
        antes, t0 = [p.procesador() for _, p in yo], time.perf_counter()
        time.sleep(segundos)
        paso = time.perf_counter() - t0
        for (papel, p), x in zip(yo, antes):
            suya, ahora, pico = p.memoria()
            anotar("12", "DATO", f"{que}, {papel}: {100 * (p.procesador() - x) / paso:.1f} % de un núcleo en {paso:.0f} s; memoria propia {suya} MB, en uso {ahora} MB, pico {pico} MB")
    dibuja = [os.path.basename(b) for b in a.p.bibliotecas() if "mesadrv" in b.lower()]
    anotar("12", "DATO", f"dibuja por software ({dibuja}, {os.cpu_count()} núcleos): a la vista no se compara con una PC de verdad; guardada sí")
    raton(5, 5)
    time.sleep(15)
    mide("la casa al frente y quieta")
    anotar("12", "DATO", f"y dibuja unos {cuadros(a)} cuadros por segundo")
    tapar_con_otra()
    time.sleep(3)
    mide("la casa tapada por otra ventana")
    quitar_notas()
    a.guardar()
    time.sleep(5)
    mide("la casa guardada")
    a = sala()
    raton(5, 5)
    time.sleep(12)
    mide("la sala abierta, al frente y quieta")
    a.guardar()
    time.sleep(5)
    mide("la sala abierta y guardada")
    # Burbuja se queda abierta toda la tarde mientras se juega: lo que use no puede ir subiendo.
    a.al_frente()
    raton(5, 5)
    time.sleep(15)
    antes = a.p.memoria()[0]
    time.sleep(300)
    ahora = a.p.memoria()[0]
    juzgar("12", ahora - antes < 10, f"cinco minutos con la sala abierta y al frente: la memoria propia pasa de {antes} a {ahora} MB; lo más que puede crecer son 10")
    casa()
