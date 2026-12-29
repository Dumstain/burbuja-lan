"""Puntos 0, 1 y 4: abrirla por primera vez, cada hoja y todo solo con teclado."""
import json, re, shutil, subprocess, time

from PIL import Image, ImageChops, ImageStat

from ventana_comun import anotar, esperar, juzgar, pintada

from windows.app import abrir, casa, cerrar, sala
from windows.manos import clic, escribir, portapapeles, raton, tecla, vaciar_portapapeles
from windows.ojos import boton_de_la_barra, cuadros, foto, hoja_entera, mundo, ojos, recorte
from windows.puesto import DATOS, DESCARGADA, INSTALADA, MENU, carpetas, controlador, en_irse, registro, reglas
from windows.sistema import T, burbujas, u32, ventanas


def cifras(m):
    """El número de 16 cifras que se lea en lo que está a la vista."""
    h = re.search(r"\b\d{4} ?\d{4} ?\d{4} ?\d{4}\b", " ".join(n.nombre for n in m.dentro))
    return h.group(0) if h else None


def sin_grafica():
    t0, antes = time.perf_counter(), DATOS.exists()
    p = subprocess.Popen([str(DESCARGADA)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    suyas = lambda: [v for v in ventanas() if v.pid == p.pid]
    esperar(lambda: p.poll() is not None or suyas(), 60, 0.05)
    tardo = time.perf_counter() - t0
    time.sleep(2)
    vs = suyas()
    dice = ojos.letras(vs[0].hwnd) if vs else []
    foto("sin-opengl", pantalla=True)
    juzgar("0", p.poll() is None and any("OpenGL" in x for x in dice), f"a los {tardo:.1f} s enseña {[str(v) for v in vs]}, que dice: {dice}")
    if vs:
        u32.SetForegroundWindow(vs[0].hwnd)
        time.sleep(0.3)
        clic((vs[0].caja[0] + vs[0].caja[2]) // 2, vs[0].caja[1] + 12)
        tecla("enter")
    try:
        codigo = p.wait(15)
    except subprocess.TimeoutExpired:
        codigo = None
        p.kill()
    juzgar("0", codigo == 1 and not burbujas(), f"al aceptar sale con código {codigo}; procesos que quedan: {[x for x, _ in burbujas()] or 'ninguno'}")
    if not antes and DATOS.exists():
        anotar("0", "DATO", f"deja creada su carpeta de datos con {sorted(x.name for x in DATOS.iterdir())}")
        shutil.rmtree(DATOS)  # para que la siguiente sea de verdad la primera vez


def icono_en_la_barra(a):
    """Con qué icono sale en la barra de tareas. Escondida y vuelta a enseñar, cuando ya tiene el suyo puesto, sirve de comparación."""
    def boton():
        raton(5, 5)
        time.sleep(1.5)
        n = esperar(boton_de_la_barra, 6, 0.5)
        return recorte(n.caja).convert("RGB").resize((200, 200), Image.LANCZOS) if n else None
    puestos = {que: bool(u32.SendMessageW(a.hwnd, 0x7F, cual, 0)) for que, cual in (("grande", 1), ("chico", 0))}
    antes = boton()
    for como in (0, 5):
        u32.ShowWindow(a.hwnd, como)
        time.sleep(1)
    a.al_frente()
    despues = boton()
    if not (antes and despues):
        return anotar("1", "NO SE PUDO", "leer el botón de Burbuja en la barra de tareas")
    juntas = Image.new("RGB", (410, 200), (90, 90, 90))
    juntas.paste(antes, (0, 0))
    juntas.paste(despues, (210, 0))
    nombre, _ = foto("icono-en-la-barra", im=juntas)
    distintas = ImageStat.Stat(ImageChops.difference(antes, despues).convert("L")).mean[0]
    juzgar("1", distintas < 4, f"su icono en la barra de tareas es el mismo desde que aparece: {distintas < 4} (diferencia {distintas:.1f}); iconos que ya tenía la ventana: {puestos}. "
           f"A la izquierda, como salió; a la derecha, escondida y vuelta a enseñar ({nombre})")


def abrir_la_primera():
    juzgar("1", not (DATOS.exists() or INSTALADA.exists() or reglas() or carpetas() or controlador()),
           "máquina donde Burbuja nunca ha estado: sin datos, sin copia instalada, sin reglas y sin controlador")
    a = abrir(DESCARGADA)
    nombre, _ = foto("recien-abierta", pantalla=True)
    juzgar("1", a.tardo["pintada"], f"desde que nace el proceso: a la vista en {a.tardo['a la vista']} s, pintada en {a.tardo['pintada']} s; su registro dice "
           f"primer cuadro a los {a.tardo['primer cuadro según ella (ms)']} ms (dibujando por software); mide {a.medida()} ({nombre})")
    p = a.tardo["preguntas de Windows"]
    anotar("1", "DATO", f"antes de abrir, Windows preguntó {len(p)} veces: {p or 'nada'}")
    campo = a.nodos("nacer_pregunta", "textbox", 30)[0]
    vacio = [x for x in a.mirar().nodos if x.nombre in T["empezar"]]
    juzgar("1", campo.foco and vacio and not vacio[0].activo, f"el campo del nombre ya tiene el foco ({campo.foco}) y «Empezar» está apagado hasta escribirlo")
    foto("nacer-vacio", a)
    escribir("Tomás")
    escrito = esperar(lambda: any(x.valor == "Tomás" for x in a.mirar().busca("nacer_pregunta", "textbox")), 5)
    figuras = [x for x in a.mirar().nodos if x.papel == "radio"]
    juzgar("1", escrito and len(figuras) == 12, f"se escribe el nombre sin tocar antes el campo ({bool(escrito)}); figuras: {[x.nombre for x in figuras]}")
    a.toca(figuras[-1].nombre, "radio")
    juzgar("1", esperar(lambda: a.mirar().busca(figuras[-1].nombre, "radio")[0].elegido, 5), f"figura «{figuras[-1].nombre}» elegida con un clic")
    time.sleep(1)
    foto("nacer-con-nombre-y-figura", a)
    s = a.nodos("menu_inicio", "switch")[0]
    a.toca("menu_inicio", "switch")
    juzgar("1", s.encendido and esperar(lambda: not a.mirar().busca("menu_inicio", "switch")[0].encendido, 5), "el interruptor del menú Inicio viene encendido y se apaga con un clic")
    a.toca("empezar")
    t0 = a.apreto
    a.nodos("abrir_burbuja", plazo=30)
    entro = time.perf_counter() - t0
    datos = json.loads((DATOS / "perfil.json").read_text(encoding="utf-8"))["datos"]
    juzgar("1", datos.get("nombre") == "Tomás" and datos.get("nacido") and not INSTALADA.exists() and not MENU.exists(),
           f"«Empezar» lleva a la casa en {entro:.1f} s, guarda el nombre y, con el interruptor apagado, no instala nada")
    bien, vio = a.sigue(lambda m: m.frase in T["sin_amigos"], 40)
    juzgar("1", bien, f"la frase del techo, con su segundo: {vio}")
    time.sleep(2)
    nombre, n = foto("casa", a)
    otra = recorte(a.caja()).convert("RGB")
    time.sleep(2)
    cambia = sum(ImageChops.difference(otra, recorte(a.caja()).convert("RGB")).convert("L").histogram()[4:])
    fallas = [x for x in registro().splitlines() if re.search(r"escena no se puede|vidrio no compil|OpenGL viejo|panicked", x)]
    juzgar("1", pintada(n) and cambia > 500 and not fallas, f"la casa está pintada y viva: {nombre}, {n}, cambian {cambia} píxeles en 2 s; errores de dibujo: {fallas[:4] or 'ninguno'}")
    anotar("12", "DATO", f"dibujando por software se ven unos {cuadros(a)} cuadros por segundo en la casa")
    en_tu = cifras(a.abre("casa_tu", "casa_tu"))
    foto("tu-en-ingles", a)
    a.escapa()
    a.abre("agregar", "agregar_titulo")
    en_agregar = esperar(lambda: cifras(a.mirar()), 10)
    nombre, _ = foto("agregar-en-ingles", a)
    juzgar("1", en_agregar, f"su número de 16 cifras sale en «Agregar»: {bool(en_agregar)} ({nombre}); en «Tú»: {bool(en_tu)}")
    vaciar_portapapeles()
    a.toca("copiar_numero")
    copiado = (esperar(portapapeles, 3) or "").replace(" ", "")
    juzgar("1", en_agregar and copiado == en_agregar.replace(" ", ""), f"«Copiar número» deja en el portapapeles esas mismas {len(copiado)} cifras")
    a.escapa()
    icono_en_la_barra(a)


def abre_y_cierra(a, boton, titulo, nombre, **huecos):
    """Una hoja con teclado: Tab hasta su botón, Enter, foto, recorrido por dentro, Escape, y el foco de vuelta."""
    n = a.con_tab(boton)
    tecla("enter")
    a.espera_hoja(titulo, **huecos)
    hoja_entera(a, nombre)
    pasos, faltan = a.recorrer()
    m = a.mirar()
    afuera = [x.nombre for x in pasos if all(x.id != y.id for y in m.dentro)]
    juzgar("4", pasos and not faltan and not afuera, f"«{m.titulo}» con Tab: {[x.nombre for x in pasos]}; sin alcanzar: {faltan or 'nada'}; fuera de la hoja: {afuera or 'nada'}")
    cerro = a.escapa()
    vuelve = esperar(lambda: (x := a.enfocado()) and x.nombre == n.nombre, 2)
    juzgar("4", cerro and vuelve, f"«{m.titulo}»: Escape la cierra ({cerro}) y el foco vuelve a «{n.nombre}» ({bool(vuelve)}; está en «{getattr(a.enfocado(), 'nombre', None)}»)")


def con_tab_entera(a, que):
    pasos, faltan = a.recorrer()
    juzgar("4", pasos and not faltan, f"{que} con Tab: {[x.nombre for x in pasos]}; sin alcanzar: {faltan or 'nada'}")


def hojas_de_la_casa():
    a = casa()
    a.abre("casa_tu", "casa_tu")
    a.toca("nombre_es", "radio")
    juzgar("4", esperar(lambda: a.mirar().titulo == T["casa_tu"][0], 5), "cambiar el idioma a Español vale al momento: la hoja ya se llama «Tú»")
    a.toca("noche", "radio")
    time.sleep(2)
    foto("tu-de-noche", a)
    a.toca("dia", "radio")
    time.sleep(2)
    a.toca("mas_ajustes")
    time.sleep(0.8)
    hoja_entera(a, "tu-mas-ajustes")
    a.toca("mas_ajustes")
    a.escapa()
    foto("casa-de-dia", a)
    con_tab_entera(a, "la casa")
    a.con_tab("abrir_burbuja")
    time.sleep(0.4)
    foto("foco-en-abrir", a)
    abre_y_cierra(a, "casa_tu", "casa_tu", "tu")
    abre_y_cierra(a, "agregar", "agregar_titulo", "agregar")
    abre_y_cierra(a, "juegos", "juegos", "juegos-sin-juegos")
    # Las otras dos formas de cerrar una hoja.
    a.abre("juegos", "juegos")
    a.toca("capsulas", "radio")
    a.capsulas()
    hoja_entera(a, "capsulas-en-la-casa")
    a.toca("tus_juegos", "radio")
    a.toca("cerrar")
    juzgar("4", a.sin_hoja(), "el botón de cerrar de la hoja la cierra")
    a.abre("agregar", "agregar_titulo")
    l, t, _, b = a.caja()
    a.apretar(l + round(60 * a.escala()), (t + b) // 2, "fuera de la hoja")
    juzgar("4", a.sin_hoja(), "tocar fuera de la hoja la cierra")
    # Un número mal escrito y el mío propio.
    a.abre("agregar", "agregar_titulo")
    for que, nombre, dice in (("1234", "agregar-mal", "A ese número le falta o le sobra algo."), (cifras(a.mirar()) or "", "agregar-mio", "Ese eres tú.")):
        a.toca("su_numero_o_enlace", "textbox")
        tecla("a", "control")
        escribir(que)
        tecla("enter")
        time.sleep(1.5)
        nombre, _ = foto(nombre, a)
        juzgar("4", dice in a.mirar().parrafos, f"al agregar {'un número incompleto' if que == '1234' else 'mi propio número'} contesta «{dice}» ({nombre})")
    a.toca("su_numero_o_enlace", "textbox")
    tecla("a", "control")
    tecla("suprimir")
    a.escapa()


def hojas_de_la_sala():
    a = sala()
    abre_y_cierra(a, "invitar", "invitar", "invitar-con-tab")
    abre_y_cierra(a, "escudo", "escudo", "escudo-sin-juego")
    con_tab_entera(a, "la sala")
    # Una cápsula de las incluidas, sin juego elegido.
    a.abre("elegir_juego", "juegos")
    a.con_tab("tus_juegos", "radio")
    tecla("derecha")
    juzgar("4", esperar(lambda: any(x.elegido for x in a.mirar().busca("capsulas", "radio")), 3), "en «Juegos» se pasa a «Cápsulas» sin ratón, con la flecha")
    a.toca("capsulas", "radio")
    repisa = a.capsulas()
    hoja_entera(a, "capsulas-en-la-sala")
    juzgar("4", len(repisa) == 5, f"cápsulas incluidas: {repisa}")
    capsula = repisa[-1].split(",")[0]
    a.abre(repisa[-1], capsula)
    hoja_entera(a, "una-capsula-de-cerca")
    juzgar("4", not a.mirar().busca(capsula, "button"), "tocar una cápsula de la repisa solo la enseña: la sala sigue sin ella")
    con_tab_entera(a, "una cápsula de cerca")
    a.usa_capsula()
    juzgar("4", a.sin_hoja(5), "usar una cápsula cierra la hoja")
    time.sleep(1.5)
    foto("sala-con-capsula", a)
    m = a.abre(capsula, "como_jugar", juego=capsula)
    hoja_entera(a, "como-jugar")
    juzgar("4", any(re.match(r"\d+\. ", x) for x in m.parrafos), f"«{m.titulo}» trae los pasos de quien abrió la burbuja: {m.parrafos[:8]}")
    juzgar("4", a.escapa(), "«Cómo jugar» se cierra con Escape")
    a.abre(capsula, "como_jugar", juego=capsula)
    a.toca("soltar_de_burbuja")
    a.sin_hoja(5)
    fuera = esperar(lambda: not a.mirar().busca(capsula), 4)
    nombre, _ = foto("capsula-quitada", a)
    dicen = [x.nombre for x in a.mirar().nodos if capsula in x.nombre]
    juzgar("4", fuera, f"«Quitar de la burbuja» la quita: {'ya no está' if fuera else f'la sala sigue enseñando {dicen}'} ({nombre})")
    # Decir algo: Enter sin nada enfocado.
    l, t, _, b = a.caja()
    clic(l + round(40 * a.escala()), (t + b) // 2)
    tecla("enter")
    campo = esperar(lambda: a.mirar().busca("di_algo", "textbox"), 4)
    escribir("¡Hola a todos!")
    time.sleep(0.4)
    foto("di-algo", a)
    tecla("enter")
    time.sleep(0.8)
    foto("dicho", a)
    juzgar("4", campo and not a.mirar().busca("di_algo", "textbox"), "Enter en la sala abre «Di algo…» y otro Enter lo manda")


def solo_teclado():
    """Otra persona, de principio a fin sin ratón, y dejándola en el menú Inicio."""
    raton(5, u32.GetSystemMetrics(1) // 2)
    a = mundo.app if mundo.app and mundo.app.vive() else None
    if (DATOS / "perfil.json").exists():
        if a:
            cerrar(a)
        shutil.rmtree(DATOS)
        a = None
    a = a or abrir(DESCARGADA)
    a.nodos("nacer_pregunta", "textbox", 30)
    escribir("Inés")
    pasos, faltan = a.recorrer()
    juzgar("4", pasos and not faltan, f"la pantalla del nombre con Tab: {[x.nombre for x in pasos]}; sin alcanzar: {faltan or 'nada'}")
    pez = next(x.nombre for x in a.mirar().nodos if x.papel == "radio" and x.nombre in ("pez", "fish"))
    # Las figuras son un solo alto del tabulador; entre ellas se va con las flechas.
    a.con_tab(next(x.nombre for x in pasos if x.papel == "radio"), "radio")
    for _ in range(12):
        if (n := a.enfocado()) and n.nombre == pez:
            break
        tecla("derecha")
        time.sleep(0.2)
    tecla("espacio")
    time.sleep(0.6)
    foto("nacer-con-teclado", a)
    juzgar("4", a.mirar().busca(pez, "radio")[0].elegido, f"la figura «{pez}» se elige con las flechas y Espacio")
    a.con_tab("empezar")
    tecla("enter")
    a.nodos("abrir_burbuja", plazo=30)
    juzgar("4", esperar(lambda: INSTALADA.exists() and MENU.exists(), 10), "con el interruptor encendido, «Empezar» la deja en el menú Inicio")
    time.sleep(1)
    foto("casa-recien-instalada", a)
    a.con_tab("abrir_burbuja")
    tecla("enter")
    a.espera_hoja("antes_de_empezar")
    a.con_tab("entendido")
    tecla("enter")
    bien, _ = a.sigue(lambda m: m.frase in T["sala_lista"], 60)
    juzgar("4", bien, "solo con teclado se abre la burbuja")
    a.con_tab("salir")
    tecla("enter")
    juzgar("4", esperar(lambda: a.mirar().busca("abrir_burbuja"), 15) and not en_irse(), "y se sale de ella")
    tecla("f4", "alt")
    juzgar("4", a.p.espera(10), f"Alt+F4 la cierra (código {a.p.codigo()})")
    mundo.app = None
